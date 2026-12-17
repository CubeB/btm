//! The view of a frame: the `PlayerView` of `interfaces/view.h` (docs/view.md) filled from the state, the events judged per kind, the radar
//! snapshots and the poses of a frame (specs/engine-play.md, 4.6), and the hash of the `view` row of the trace.
//!
//! Layout: `view/layout.rs` is generated (`tools/gen_view_layout.py`) from the header, `view/fill.rs` fills the block, `view/ser.rs` is the
//! serialisation S and its hash, `view/events.rs` judges events, `view/poses.rs` keeps the pose baseline.
//!
//! What this module cannot source from the state block, and so takes from its owner: the camera's follow point (`ViewCtl::follow`, set by
//! whoever steps the camera: nothing in the state block holds the hold counter), the model-texture GAF files a face may name
//! (`ViewCtl::set_texture_gafs`), the unit's `cacheDrawCount` that a drawn model raises (`ViewCtl::note_model_drawn`).
pub mod layout;
mod events;
mod fill;
mod poses;
mod rd;
pub mod ser;

use crate::events::Rec;
use crate::play::frame_types::{FEvent, FPose, FRadar, FrameParts};
use crate::play::host::{Host, VIEW_BASE, VIEW_SIZE};
use crate::play::layout_gen as G;
use crate::play::machine::host;
use crate::play::mem::Mem;
use crate::play::routes::Module;
use rd::Rd;
use wasmi::AsContextMut;

/// The camera's follow point (docs/view.md, "The world"): the five fields of the view that the camera's step of a tick leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Follow {
    /// 1 while a shot is followed.
    pub shot: bool,
    /// The ticks of the hold left after this tick's camera step.
    pub hold: u16,
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

/// How an event pushed outside a tick is judged.
thread_local! {
    /// Diagnostic: the stored view of the scenario to compare with (its tick and bytes), and what the comparison found.
    pub static REF_VIEW: std::cell::Cell<Option<(u32, &'static [u8])>> = std::cell::Cell::new(None);
    pub static VIEW_DIAG: std::cell::RefCell<String> = Default::default();
    pub static ECON_PROBE: std::cell::RefCell<String> = Default::default();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside {
    /// Raised between two frames: judged at the end of the next tick, and ahead of that tick's events.
    Deferred,
    /// The match load's events: judged when raised, in the first frame after the load, and in the messages of the first view.
    Load,
    /// The removal's events (the match has ended): judged when raised, with kind 1 reaching for the viewer's units dead or alive.
    Removal,
}

struct Pending {
    rec: Rec,
    radar: Option<Vec<u8>>,
}

#[derive(Clone, Copy, Default)]
struct ExpDef {
    block: u32,
    unit: u32,
    index: u32,
    def: u16,
}

pub struct ViewCtl {
    poses: poses::Baselines,
    pending: Vec<Pending>,
    frame_events: Vec<FEvent>,
    frame_radar: Vec<FRadar>,
    frame_poses: Vec<FPose>,
    /// The messages of the view of the last tick.
    cur_msgs: Vec<[u8; 28]>,
    /// The messages of the load's events, which the view of the first tick holds.
    carry_msgs: Vec<[u8; 28]>,
    /// No tick has ended since the last frame was taken.
    first_tick: bool,
    last_verdict: bool,
    exp_def: [ExpDef; 100],
    /// The last nonzero `unitDefIndex` each unit slot held at the end of a tick (a dying unit's record is cleared before its pieces are seen).
    last_def: Vec<u16>,
    /// The camera's follow state: the shot tracked at the end of the tick before, and the ticks of the hold still to take.
    prev_tracked: u32,
    hold: u16,
    tex: fill::TexTab,
    pics: fill::PicMap,
    tex_gafs: Vec<u32>,
    pub follow: Follow,
}

impl Default for ViewCtl {
    fn default() -> Self {
        ViewCtl::new()
    }
}

fn low<'a>(mem: &'a Mem) -> Rd<'a> {
    let all = mem.all();
    Rd { b: &all[..all.len().min(VIEW_BASE as usize)] }
}

impl ViewCtl {
    pub fn new() -> ViewCtl {
        ViewCtl {
            poses: poses::Baselines::default(),
            pending: Vec::new(),
            frame_events: Vec::new(),
            frame_radar: Vec::new(),
            frame_poses: Vec::new(),
            cur_msgs: Vec::new(),
            carry_msgs: Vec::new(),
            first_tick: true,
            last_verdict: true,
            exp_def: [ExpDef::default(); 100],
            last_def: Vec::new(),
            prev_tracked: 0,
            hold: 0,
            tex: fill::TexTab::default(),
            pics: fill::PicMap::empty(),
            tex_gafs: Vec::new(),
            follow: Follow::default(),
        }
    }

    /// The addresses of the loaded GAF files that hold the textures of the models, in load order (the side logos' file, `Game.logos`, is
    /// searched after them): a debris face that names a frame by itself finds its animation there.
    pub fn set_texture_gafs(&mut self, bases: &[u32]) {
        self.tex_gafs = bases.to_vec();
    }

    /// The drawing of a model raises its kept picture's count: call it for each unit slot a frame drew (the pose scan reads the count).
    pub fn note_model_drawn<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, slot: u32) {
        let h = host(c);
        let u = h.blk(h.g32(G::Game::units)) + slot * G::Unit::SIZE;
        let st = h.blk(h.mem.r32(u + G::Unit::state));
        if st != 0 {
            // the draw poses the model first (scripts.md, "UpdateObjectState"), then raises the count
            let _ = crate::play::machine::call_void(c, crate::play::routes::Module::Scripts, "UpdateObjectState", &[u as i32]);
            let h = host(c);
            let n = h.mem.r32(st + G::ModelState::cacheDrawCount);
            h.mem.w32(st + G::ModelState::cacheDrawCount, n.wrapping_add(1));
        }
    }

    fn accept(&mut self, rd: &Rd, game: u32, viewer: u8, controller: u8, rec: &Rec, radar: Option<Vec<u8>>, removal: bool, msgs: Option<&mut Vec<[u8; 28]>>) {
        let verdict = if rec.flags & 0x8000 != 0 { self.last_verdict } else { events::judge(rd, game, viewer, controller, rec, removal) };
        self.last_verdict = verdict;
        if !verdict {
            return;
        }
        let mut r = *rec;
        if rec.kind == events::KIND_RADAR_UNITS || rec.kind == events::KIND_RADAR_MAPPED {
            let idx = self.frame_radar.len() as u32;
            self.frame_radar.push(FRadar { tick: rec.tick as i32, kind: rec.kind as i32, bytes: radar.unwrap_or_default() });
            r.args = [idx, 0, 0, 0, 0, 0];
        }
        let msg = events::message_bytes(&r);
        self.frame_events.push(FEvent { tick: rec.tick as i32, msg });
        if events::is_message_kind(rec.kind) {
            if let Some(m) = msgs {
                m.push(msg);
            }
        }
    }

    /// The camera's step of a tick for the shot it follows (presentation-interface.md, 4.10): a shot untracked in this tick starts the
    /// hold of its weapon, the step takes one tick of it, and the view shows the held place while the hold is not over, else the
    /// shot's position while a shot is tracked.
    fn update_follow(&mut self, rd: &Rd, game: u32) {
        let tracked = rd.r32(game + G::Game::tracked);
        if self.prev_tracked != 0 && tracked == 0 {
            self.hold = rd.r16(game + G::Game::value_1434b);
        }
        self.prev_tracked = tracked;
        if self.hold > 0 {
            self.hold -= 1;
        }
        let at = |a: u32| (rd.r32(a) as i32, rd.r32(a + 4) as i32, rd.r32(a + 8) as i32);
        self.follow = if self.hold != 0 {
            let (x, y, z) = at(game + G::Game::trackedPos);
            Follow { shot: false, hold: self.hold, x, y, z }
        } else if tracked != 0 {
            let (x, y, z) = at(fill::blk(tracked) + G::Projectile::position);
            Follow { shot: true, hold: 0, x, y, z }
        } else {
            Follow::default()
        };
    }

    /// Keeps the unit type each exploded piece broke off (docs/view.md, version 2.3): taken when the piece's block is first seen.
    fn stash_exploded(&mut self, rd: &Rd, game: u32, sim: u32) {
        let ub = fill::blk(rd.r32(game + G::Game::units));
        let pool = rd.r16(game + G::Game::poolCount) as u32;
        if self.last_def.len() < pool as usize {
            self.last_def.resize(pool as usize, 0);
        }
        if ub != 0 {
            let seen: Vec<(usize, u16)> = (0..pool).map(|k| (k as usize, rd.r16(ub + k * G::Unit::SIZE + G::Unit::unitDefIndex))).collect();
            // slots seen with a definition now are kept after the pieces below have been taken from the previous ones
            for s in 0..100u32 {
                let b = fill::blk(rd.r32(sim + G::SimGlobals::g_explodedPieces + 4 * s));
                if b == 0 || self.exp_def[s as usize].block == b {
                    continue;
                }
                let u = fill::blk(rd.r32(b + G::ExplodedPiece::unit));
                if u >= ub && (u - ub) % G::Unit::SIZE == 0 && (u - ub) / G::Unit::SIZE < pool.max(1) {
                    let k = ((u - ub) / G::Unit::SIZE) as usize;
                    if seen[k].1 == 0 {
                        let e = &mut self.exp_def[s as usize];
                        let index = rd.r32(b + G::ExplodedPiece::index);
                        *e = ExpDef { block: b, unit: rd.r32(b + G::ExplodedPiece::unit), index, def: self.last_def[k] };
                    }
                }
            }
            for (k, d) in seen {
                if d != 0 {
                    self.last_def[k] = d;
                }
            }
        }
        for s in 0..100u32 {
            let b = fill::blk(rd.r32(sim + G::SimGlobals::g_explodedPieces + 4 * s));
            let e = &mut self.exp_def[s as usize];
            if b == 0 {
                *e = ExpDef::default();
                continue;
            }
            let (unit_ref, index) = (rd.r32(b + G::ExplodedPiece::unit), rd.r32(b + G::ExplodedPiece::index));
            if e.block == b && e.unit == unit_ref && e.index == index {
                continue;
            }
            let u = fill::blk(unit_ref);
            let def = if ub != 0 && u >= ub && (u - ub) % G::Unit::SIZE == 0 && (u - ub) / G::Unit::SIZE < pool.max(1) {
                rd.r16(u + G::Unit::unitDefIndex)
            } else {
                0
            };
            *e = ExpDef { block: b, unit: unit_ref, index, def };
        }
    }

    /// Called after every tick of a pass has run (the state is the end of that tick) with the sim events the tick recorded, in queue order,
    /// and the resolver of the radar arena: judges the events by the state (docs of `events.rs`), takes the pose scan and keeps the messages
    /// of this tick's view.
    pub fn end_of_tick<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, tick: u32, recs: &[Rec], radar: &dyn Fn(u32, u16) -> Vec<u8>) {
        let h = host(c);
        let (mem, game, sim) = (h.mem, h.game, h.sim);
        let rd = low(&mem);
        let viewer = rd.r8(game + G::Game::playerIndex);
        let controller = rd.r8(game + G::Game::localPlayer);
        let mut msgs = std::mem::take(&mut self.cur_msgs);
        msgs.clear();
        if self.first_tick {
            msgs.append(&mut self.carry_msgs);
            self.first_tick = false;
        }
        for p in std::mem::take(&mut self.pending) {
            self.accept(&rd, game, viewer, controller, &p.rec, p.radar, false, Some(&mut msgs));
        }
        for r in recs {
            let bytes = if r.kind == events::KIND_RADAR_UNITS || r.kind == events::KIND_RADAR_MAPPED { Some(radar(r.args[0], r.kind)) } else { None };
            self.accept(&rd, game, viewer, controller, r, bytes, false, Some(&mut msgs));
        }
        self.cur_msgs = msgs;
        self.stash_exploded(&rd, game, sim);
        self.update_follow(&rd, game);
        let mut poses = std::mem::take(&mut self.frame_poses);
        self.poses.scan(&rd, game, tick, Some(&mut poses));
        self.frame_poses = poses;
    }

    /// Events raised outside a tick: the match load's and the removal's, and those raised between two frames (see `Outside`). The radar
    /// snapshots of their radar events are taken now through `radar` (the arena is emptied by the next drain).
    pub fn push_outside_events<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, recs: &[Rec], radar: &dyn Fn(u32, u16) -> Vec<u8>, mode: Outside) {
        let h = host(c);
        let (mem, game) = (h.mem, h.game);
        let rd = low(&mem);
        let viewer = rd.r8(game + G::Game::playerIndex);
        let controller = rd.r8(game + G::Game::localPlayer);
        for r in recs {
            let bytes = if r.kind == events::KIND_RADAR_UNITS || r.kind == events::KIND_RADAR_MAPPED { Some(radar(r.args[0], r.kind)) } else { None };
            match mode {
                Outside::Deferred => self.pending.push(Pending { rec: *r, radar: bytes }),
                Outside::Load => {
                    let mut carry = std::mem::take(&mut self.carry_msgs);
                    self.accept(&rd, game, viewer, controller, r, bytes, false, Some(&mut carry));
                    self.carry_msgs = carry;
                }
                Outside::Removal => self.accept(&rd, game, viewer, controller, r, bytes, true, None),
            }
        }
    }

    /// Fills the `PlayerView` in the view region from the state (the view of the end of the last tick that ended: its messages are the ones
    /// `end_of_tick` kept). The trace's `view` row of every tick is `view_row_hash` of this.
    pub fn fill_view<C: AsContextMut<Data = Host>>(&mut self, c: &mut C) -> Result<(), String> {
        let h = host(c);
        if (h.mem.len() as u64) < VIEW_BASE as u64 + layout::PlayerView::SIZE as u64 || VIEW_SIZE < layout::PlayerView::SIZE as u32 {
            return Err("the view region is not in the memory".to_string());
        }
        let mem = h.mem;
        let econ_region = h.mods.get(Module::Economy as usize).map_or(0, |m| m.region);
        self.tex_gafs = h.tex_gafs.clone();
        let env = fill::Env { game: h.game, sim: h.sim, econ_region };
        {
            let rd = low(&mem);
            self.stash_exploded(&rd, env.game, env.sim);
        }
        self.fill_region(mem, &env);
        let tick = host(c).tick;
        if let Some((t, bin)) = REF_VIEW.with(|r| r.get()) {
            if t == tick {
                let mine = view_bytes(&mem);
                let want = &bin[8..];
                let mut runs: Vec<(usize, usize)> = Vec::new();
                let mut diff = 0usize;
                for i in 0..mine.len().min(want.len()) {
                    if mine[i] != want[i] {
                        diff += 1;
                        match runs.last_mut() {
                            Some(r) if r.0 + r.1 + 8 >= i => r.1 = i - r.0 + 1,
                            _ => runs.push((i, 1)),
                        }
                    }
                }
                let mut text = String::new();
                {
                    let all = mem.all();
                    let base = VIEW_BASE as usize;
                    let pc = u32::from_le_bytes(all[base + layout::PlayerView::projectileCount..base + layout::PlayerView::projectileCount + 4].try_into().unwrap());
                    text.push_str(&format!("P{pc}:"));
                    for k in 0..pc.min(0) as usize {
                        let o = base + layout::PlayerView::projectiles + k * layout::ViewProjectile::SIZE;
                        let r32 = |a: usize| u32::from_le_bytes(all[o + a..o + a + 4].try_into().unwrap());
                        text.push_str(&format!(" w{} s{} t{} y{} g{} x{}", u16::from_le_bytes([all[o], all[o + 1]]), r32(layout::ViewProjectile::spawnTick), r32(layout::ViewProjectile::time), (r32(layout::ViewProjectile::y) as i32) >> 16, r32(layout::ViewProjectile::groundY) as i32, (r32(layout::ViewProjectile::x) as i32) >> 16));
                    }
                    {
                        // the weapon the first projectile names, as the core's tables hold it
                        let h = host(c);
                        use crate::play::layout_gen::{Game as GG, WeaponDef as W};
                        let widx = if pc > 0 { u16::from_le_bytes([all[base + layout::PlayerView::projectiles], all[base + layout::PlayerView::projectiles + 1]]) as u32 } else { 1 };
                        let wd = h.game + GG::weapons + W::SIZE * widx;
                        let pt = h.blk(h.g32(crate::play::layout_gen::Game::projectiles));
                        for k in 0..2u32 {
                            let a = pt + k * crate::play::layout_gen::Projectile::SIZE;
                            use crate::play::layout_gen::Projectile as PJ;
                            text.push_str(&format!(" J{k}[an{:x},{:x},{:x} ac{} ty{:x} d{:x},{:x},{:x} s{:x} p{:x},{:x},{:x}]", h.mem.r16(a + PJ::angles), h.mem.r16(a + PJ::angles + 2), h.mem.r16(a + PJ::angles + 4), h.mem.r8(a + PJ::active), h.mem.r32(a + PJ::type_), h.mem.r32(a + PJ::direction), h.mem.r32(a + PJ::direction + 4), h.mem.r32(a + PJ::direction + 8), h.mem.r32(a + PJ::speed), h.mem.r32(a + PJ::position) >> 16, h.mem.r32(a + PJ::position + 4) >> 16, h.mem.r32(a + PJ::position + 8) >> 16));
                        }
                        let ub = h.blk(h.g32(GG::units));
                        for k in 2..3u32 {
                            let u = ub + k * crate::play::layout_gen::Unit::SIZE;
                            use crate::play::layout_gen::{Unit as UU, UnitWeaponSlot as WS};
                            let sl = u + UU::weapons;
                            text.push_str(&format!(" U{k}[wp{:x} hd{:x} fh{:x} fp{:x} mz{:x} sf{:x} rt{}]", h.mem.r32(sl + WS::weapon), h.mem.r16(u + UU::heading), h.mem.r16(sl + WS::fireHeading), h.mem.r16(sl + WS::firePitch), h.mem.r32(sl + WS::muzzleAimFromDeltaZ), h.mem.r8(sl + WS::flags), h.mem.r16(sl + WS::reloadTimer)));
                        }
                        text.push_str(&format!(" B{:x} W{}:{} fl{:x} sp{:x} lt{} ft{} rg{}", h.game + GG::weapons, widx, String::from_utf8_lossy(&h.mem.field_str(wd, 12)), h.mem.r32(wd + W::flags), h.mem.r32(wd + W::speed), h.mem.r16(wd + W::lifetime), h.mem.r16(wd + W::flightTime), h.mem.r32(wd + W::range)));
                    }
                    text.push_str(" |");
                }
                text.push_str(&format!(" VC t{} len {}/{} diff {} runs", tick, mine.len(), want.len(), diff));
                for (a, n) in runs.iter().take(7) {
                    let k = (*n).min(4);
                    text.push_str(&format!(" {}+{}:{}/{}", a, n, mine[*a..*a + k].iter().map(|b| format!("{:02x}", b)).collect::<String>(), want[*a..*a + k].iter().map(|b| format!("{:02x}", b)).collect::<String>()));
                }
                // the runs near the end (the tail of the view: wind, gravity, speeds, follow) are named apart
                let tail_from = mine.len().saturating_sub(24000);
                let mut shown = 0;
                for (a, n) in runs.iter().filter(|r| r.0 >= tail_from && r.0 + 4000 >= mine.len()).take(6) {
                    let k = (*n).min(4);
                    text.push_str(&format!(" T{}+{}:{}/{}", a, n, mine[*a..*a + k].iter().map(|b| format!("{:02x}", b)).collect::<String>(), want.get(*a..*a + k).map(|w| w.iter().map(|b| format!("{:02x}", b)).collect::<String>()).unwrap_or_default()));
                    shown += 1;
                }
                let _ = shown;
                VIEW_DIAG.with(|d| *d.borrow_mut() = text);
            }
        }
        Ok(())
    }

    /// Fills the view for the frame at the end of the pass (`tick` the counter after it, `steps` the ticks it ran) and returns the frame's
    /// pieces: the events judged since the last frame, the radar snapshots and the poses.
    pub fn fill_frame<C: AsContextMut<Data = Host>>(&mut self, c: &mut C, tick: u32, steps: u32) -> Result<FrameParts, String> {
        let _ = (tick, steps);
        self.fill_view(c)?;
        Ok(self.take_parts())
    }

    /// The pieces of a frame that has no view (the load's frame, the frames after the end of the match): the events, radar snapshots and
    /// poses gathered since the last frame.
    pub fn take_parts(&mut self) -> FrameParts {
        self.first_tick = true;
        FrameParts { events: std::mem::take(&mut self.frame_events), radar: std::mem::take(&mut self.frame_radar), poses: std::mem::take(&mut self.frame_poses) }
    }

    /// The scan after a frame is drawn: the pose baseline moves to what the draw left (nothing is listed).
    pub fn after_draw<C: AsContextMut<Data = Host>>(&mut self, c: &mut C) {
        let h = host(c);
        let (mem, game) = (h.mem, h.game);
        let rd = low(&mem);
        self.poses.scan(&rd, game, 0, None);
    }
}

/// The `view` row of the trace: the hash of the serialisation S of the view in the view region (docs/view.md, "The recorded view").
pub fn view_row_hash(mem: &Mem) -> u64 {
    let all = mem.all();
    let v = all.get(VIEW_BASE as usize..).unwrap_or(&[]);
    ser::hash_region(&v[..v.len().min(VIEW_SIZE as usize)])
}

/// The serialisation S of the view in the view region (a `views/<tick>.bin` file is `BTVW`, 1, 0, 0 and these bytes).
pub fn view_bytes(mem: &Mem) -> Vec<u8> {
    let all = mem.all();
    let v = all.get(VIEW_BASE as usize..).unwrap_or(&[]);
    ser::serialise(&v[..v.len().min(VIEW_SIZE as usize)])
}

#[cfg(test)]
mod tests;
