//! The pose baseline of the frame input (specs/engine-play.md, 4.6 "poses"; docs/presentation-recordings.md, "The poses").
//!
//! A unit's model state (`Unit.state`, a `ModelState`) holds the turn the model was last posed at (`pos`: bank, heading, pitch as three
//! signed 16-bit values, scripts.md "PoseUnitModel") and `cacheDrawCount`, which is not 0 while the model has a kept picture (the simulation
//! writes 0 when a pose drops it; the drawing raises it).
use super::rd::Rd;
use crate::play::frame_types::FPose;
use crate::play::layout_gen as G;

#[derive(Clone, Copy, Default)]
struct Base {
    valid: bool,
    id: u16,
    bank: i16,
    heading: i16,
    pitch: i16,
    kept: bool,
}

/// The turn a unit's kept picture was made at.
#[derive(Clone, Copy, Default)]
struct Picture {
    made: bool,
    id: u16,
    turn: [i16; 3],
    /// The module has been told that it is out of date, and has not drawn the unit since.
    told: bool,
}

/// Two turns differ by 8 or more about an axis, the difference at which a draw turns the model.
fn apart(a: [i16; 3], b: [i16; 3]) -> bool {
    a.iter().zip(b).any(|(p, q)| p.wrapping_sub(q).unsigned_abs() >= 8)
}

#[derive(Default, Clone)]
pub(super) struct Baselines {
    v: Vec<Base>,
    /// In a live session, the kept picture of each unit slot (specs/engine-play.md, 4.11 "Kept pictures"). None: a scripted run, whose
    /// poses are the recordings'.
    pictures: Option<Vec<Picture>>,
}

impl Baselines {
    pub(super) fn follow_pictures(&mut self) {
        self.pictures = Some(Vec::new());
    }

    /// The model of `slot` was drawn at `turn`; `fresh`: the draw found no picture to reuse.
    pub(super) fn drawn(&mut self, slot: usize, id: u16, turn: [i16; 3], fresh: bool) {
        let Some(pictures) = self.pictures.as_mut() else { return };
        if pictures.len() <= slot {
            pictures.resize(slot + 1, Picture::default());
        }
        let p = &mut pictures[slot];
        if fresh || p.told || !p.made || p.id != id {
            *p = Picture { made: true, id, turn, told: false };
        }
    }

    /// Whether the kept picture of `slot` shows another turn than `turn`; true once until the unit is drawn again.
    fn outdated(&mut self, slot: usize, id: u16, turn: [i16; 3]) -> bool {
        let Some(p) = self.pictures.as_mut().and_then(|v| v.get_mut(slot)) else { return false };
        let out = p.made && p.id == id && !p.told && apart(p.turn, turn);
        p.told |= out;
        out
    }

    /// One scan of the unit slots. With `out`, a pose is listed for each slot whose turn differs from the baseline, or whose kept picture is
    /// gone; the baseline then moves to what the scan finds (with no `out` it moves and lists nothing: the scan after a draw).
    pub(super) fn scan(&mut self, rd: &Rd, game: u32, tick: u32, mut out: Option<&mut Vec<FPose>>) {
        let ub = {
            let r = rd.r32(game + G::Game::units);
            if r == 0 {
                0
            } else {
                crate::play::host::BLOCK_BASE + r
            }
        };
        let pool = rd.r16(game + G::Game::poolCount) as usize;
        if self.v.len() < pool {
            self.v.resize(pool, Base::default());
        }
        for slot in 0..pool {
            let u = ub + slot as u32 * G::Unit::SIZE;
            let state = {
                let r = rd.r32(u + G::Unit::state);
                if r == 0 {
                    0
                } else {
                    crate::play::host::BLOCK_BASE + r
                }
            };
            if ub == 0 || rd.r16(u + G::Unit::unitDefIndex) == 0 || state == 0 {
                self.v[slot].valid = false;
                continue;
            }
            let id = rd.r16(u + G::Unit::id);
            let (bank, heading, pitch) = (rd.i16(state + G::ModelState::pos), rd.i16(state + G::ModelState::pos + 2), rd.i16(state + G::ModelState::pos + 4));
            let kept = rd.r32(state + G::ModelState::cacheDrawCount) != 0;
            let b = self.v[slot];
            let prev = if b.valid && b.id == id { b } else { Base { valid: true, id, ..Base::default() } };
            if let Some(o) = out.as_deref_mut() {
                // the simulation poses a unit that is aimed at and leaves its picture: only a root piece that is in the picture counts
                let root = rd.r32(state + G::ModelState::root);
                let in_picture = root != 0 && rd.r16(crate::play::host::BLOCK_BASE + root + G::ModelPiece::flags) & 2 != 0;
                let lost = (prev.kept && !kept) || (kept && in_picture && self.outdated(slot, id, [bank, heading, pitch]));
                if bank != prev.bank || heading != prev.heading || pitch != prev.pitch || lost {
                    o.push(FPose { tick: tick as i32, unit: slot as i32, bank, heading, pitch, dropped: lost as i16 });
                }
            }
            self.v[slot] = Base { valid: true, id, bank, heading, pitch, kept };
        }
        // slots past the pool have no baseline
        for b in self.v.iter_mut().skip(pool) {
            b.valid = false;
        }
    }
}
