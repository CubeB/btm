//! The units that the player sees blow up (`specs/client-lua.md`, section 4.5, `View.deaths`), told by what the player's view shows alone:
//! a unit is gone from a place in sight, and an explosion that its type dies with began there.
use super::api::{point_seen, unit_rows};
use super::fx::sequence;
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::view::layout::{PlayerView as PV, ViewUnit as U};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
pub struct Death {
    pub id: i32,
    pub ty: i32,
    pub owner: i32,
    /// Where it was last seen, 16.16.
    pub place: [i32; 3],
    /// Pixels a second over the ground, by its places in the last two ticks shown.
    pub speed: i32,
}

#[derive(Default)]
pub struct Deaths {
    /// A script asks for them: nothing is watched before.
    pub watched: bool,
    tick: Option<i32>,
    shown: HashMap<i32, Death>,
    /// Those of this frame.
    pub now: Vec<Death>,
}

/// How far in pixels an explosion may be from where its unit was last seen, and how much farther for each tick since.
const NEAR: i32 = 24;
const A_TICK: i32 = 16;

/// Whether the interface shows no other player this type's health.
pub fn hides_damage(h: &Host, ty: i32) -> bool {
    const HIDE_DAMAGE: u32 = 1 << 14;
    super::api::is_type(h, ty) && h.mem.r32(super::api::def_at(h, ty) + L::UnitDef::flags1) & HIDE_DAMAGE != 0
}

impl Deaths {
    pub fn speed(&self, id: i32) -> i32 {
        self.shown.get(&id).map_or(0, |d| d.speed)
    }
}

/// The pictures that the type's two death weapons explode with, on land and on water.
fn pictures(h: &Host, ty: i32) -> Vec<u32> {
    let d = h.blk(h.g32(L::Game::defs)) + L::UnitDef::SIZE * ty as u32;
    let weapons = [L::UnitDef::explodeas, L::UnitDef::selfdestructas].map(|f| h.mem.r32(d + f));
    let of = |w: u32| [L::WeaponDef::explosionSeq, L::WeaponDef::splash].map(|f| h.mem.r32(h.blk(w) + f));
    weapons.into_iter().filter(|w| *w != 0).flat_map(of).filter(|s| *s != 0).collect()
}

/// A frame starts.
pub fn update(h: &mut Host) {
    let m = h.mem;
    let tick = m.r32(VIEW_BASE + PV::tick as u32) as i32;
    let Some(fx) = h.client.as_deref_mut().map(|cl| &mut cl.fx).filter(|fx| fx.deaths.watched) else { return };
    fx.deaths.now.clear();
    fx.hits.now.clear();
    if fx.deaths.tick == Some(tick) {
        return;
    }
    let passed = fx.deaths.tick.map_or(0, |t| tick.saturating_sub(t).max(0));
    let last = fx.blasts.last;
    fx.blasts.update(&m);
    let began: Vec<(u16, [i32; 3])> = fx.blasts.new_since(last, passed).collect();
    let mut shown = HashMap::new();
    for r in unit_rows(&m) {
        let half = |f: usize| m.r16(r + f as u32) as i32;
        let place = [U::x, U::y, U::z].map(|f| m.r32(r + f as u32) as i32);
        let (id, ty) = (half(U::id), half(U::unitDefIndex));
        let speed = fx.deaths.shown.get(&id).filter(|d| d.ty == ty && passed > 0).map_or(0, |d| {
            let moved = |i: usize| (place[i].wrapping_sub(d.place[i])) as f64 / 65536.0;
            (moved(0).hypot(moved(2)) * 30.0 / passed as f64).round() as i32
        });
        shown.insert(id, Death { id, ty, owner: m.r8(r + U::owner as u32) as i32, place, speed });
    }
    let before = std::mem::replace(&mut fx.deaths.shown, shown);
    fx.deaths.tick = Some(tick);
    let mut gone: Vec<Death> = before.into_values().filter(|d| fx.deaths.shown.get(&d.id).is_none_or(|n| n.ty != d.ty)).collect();
    gone.sort_by_key(|d| d.id);
    let reach = NEAR.saturating_add(A_TICK.saturating_mul(passed));
    gone.retain(|d| {
        let near = |p: &[i32; 3]| (0..3).all(|i| ((p[i] >> 16) - (d.place[i] >> 16)).abs() <= reach);
        let mut there = began.iter().filter(|(_, p)| near(p)).peekable();
        if there.peek().is_none() || !point_seen(&m, d.place) {
            return false;
        }
        let own = pictures(h, d.ty);
        there.any(|(sprite, _)| own.contains(&sequence(h, *sprite)))
    });
    if let Some(cl) = h.client.as_deref_mut() {
        cl.fx.deaths.now = gone.clone();
    }
    super::hits::update(h, tick, passed, &began, &gone);
}
