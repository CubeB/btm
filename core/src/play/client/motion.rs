//! How fast the units of the view move (`specs/client-lua.md`, section 4.5, the column `speed`), told by their places in the last two views.
use super::api::unit_rows;
use crate::play::host::{Host, VIEW_BASE};
use crate::play::view::layout::{PlayerView as PV, ViewUnit as U};
use std::collections::HashMap;

struct Shown {
    ty: u16,
    /// 16.16
    x: i32,
    z: i32,
    /// Pixels a second over the ground.
    speed: i32,
}

#[derive(Default)]
pub struct Motion {
    /// A script asks for the speeds: nothing is watched before.
    watched: bool,
    tick: Option<i32>,
    shown: HashMap<u16, Shown>,
}

impl Motion {
    pub fn speed(&self, id: u16) -> i32 {
        self.shown.get(&id).map_or(0, |s| s.speed)
    }
}

/// A script asks for the speeds: the places of this frame are the first it is told by.
pub fn watch(h: &mut Host) {
    if let Some(cl) = h.client.as_deref_mut() {
        cl.motion.watched = true;
    }
    update(h);
}

/// A frame starts.
pub fn update(h: &mut Host) {
    let m = h.mem;
    let tick = m.r32(VIEW_BASE + PV::tick as u32) as i32;
    let Some(w) = h.client.as_deref_mut().map(|cl| &mut cl.motion).filter(|w| w.watched && w.tick != Some(tick)) else { return };
    let passed = w.tick.map_or(0, |t| tick.saturating_sub(t).max(0));
    let mut shown = HashMap::new();
    for r in unit_rows(&m) {
        let half = |f: usize| m.r16(r + f as u32);
        let (id, ty) = (half(U::id), half(U::unitDefIndex));
        let (x, z) = (m.r32(r + U::x as u32) as i32, m.r32(r + U::z as u32) as i32);
        let speed = w.shown.get(&id).filter(|s| s.ty == ty && passed > 0).map_or(0, |s| {
            let moved = |a: i32, b: i32| a.wrapping_sub(b) as f64 / 65536.0;
            (moved(x, s.x).hypot(moved(z, s.z)) * 30.0 / passed as f64).round() as i32
        });
        shown.insert(id, Shown { ty, x, z, speed });
    }
    (w.shown, w.tick) = (shown, Some(tick));
}
