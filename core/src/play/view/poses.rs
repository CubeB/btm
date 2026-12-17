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

#[derive(Default, Clone)]
pub(super) struct Baselines {
    v: Vec<Base>,
}

impl Baselines {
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
            let b = &mut self.v[slot];
            let state = {
                let r = rd.r32(u + G::Unit::state);
                if r == 0 {
                    0
                } else {
                    crate::play::host::BLOCK_BASE + r
                }
            };
            if ub == 0 || rd.r16(u + G::Unit::unitDefIndex) == 0 || state == 0 {
                b.valid = false;
                continue;
            }
            let id = rd.r16(u + G::Unit::id);
            let (bank, heading, pitch) = (rd.i16(state + G::ModelState::pos), rd.i16(state + G::ModelState::pos + 2), rd.i16(state + G::ModelState::pos + 4));
            let kept = rd.r32(state + G::ModelState::cacheDrawCount) != 0;
            let prev = if b.valid && b.id == id { *b } else { Base { valid: true, id, ..Base::default() } };
            if let Some(o) = out.as_deref_mut() {
                let lost = prev.kept && !kept;
                if bank != prev.bank || heading != prev.heading || pitch != prev.pitch || lost {
                    o.push(FPose { tick: tick as i32, unit: slot as i32, bank, heading, pitch, dropped: lost as i16 });
                }
            }
            *b = Base { valid: true, id, bank, heading, pitch, kept };
        }
        // slots past the pool have no baseline
        for b in self.v.iter_mut().skip(pool) {
            b.valid = false;
        }
    }
}
