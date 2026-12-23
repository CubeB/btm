//! The player's own shots that hit an enemy (`specs/client-lua.md`, section 4.5, `View.hits`), told by what the player's view shows alone:
//! an own shot is gone, and an enemy unit in sight where it ended was damaged in the same ticks.
use super::api::{footprint, unit_rows, weapon_at};
use super::deaths::{hides_damage, Death};
use super::fx::sequence;
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::mem::Mem;
use crate::play::view::layout::{PlayerView as PV, ViewProjectile as P, ViewUnit as U};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Where, in pixels.
    pub place: [i32; 3],
    pub target: i32,
    pub ty: i32,
    pub weapon: i32,
    pub damage: i32,
    pub kill: bool,
}

#[derive(Clone, Copy, Debug)]
struct Shot {
    weapon: u16,
    born: i32,
    at: [f32; 3],
    /// Pixels a tick.
    speed: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
struct Enemy {
    ty: i32,
    at: [f32; 3],
    /// 0 for one that is dying, and for a type that keeps it to itself (`hidden`).
    health: i32,
    hidden: bool,
    damaged: i32,
}

#[derive(Default)]
pub struct Hits {
    /// A script asks for them: nothing is watched before.
    pub watched: bool,
    shots: Vec<Shot>,
    enemies: HashMap<i32, Enemy>,
    /// When a hit of the player's struck a unit last, by the unit's number.
    struck: HashMap<i32, (i32, i32)>,
    /// Those of this frame.
    pub now: Vec<Hit>,
}

/// How far in pixels beside a unit's own size a shot may end that hit it.
const NEAR: f32 = 16.0;
/// How long in ticks a hit counts for a unit's end.
const RECENT: i32 = 30;

fn pixels(m: &Mem, r: u32, fields: [usize; 3]) -> [f32; 3] {
    fields.map(|f| m.r32(r + f as u32) as i32 as f32 / 65536.0)
}

/// The distance over the ground from `p` to the way from `a` to `b`.
fn beside(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let t = (((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
    (p[0] - a[0] - t * dx).hypot(p[2] - a[2] - t * dz)
}

fn shots(m: &Mem, tick: i32) -> Vec<Shot> {
    let viewer = m.r8(VIEW_BASE + PV::viewer as u32);
    let n = (m.r32(VIEW_BASE + PV::projectileCount as u32) as usize).min(PV::projectiles_N);
    (0..n)
        .map(|i| VIEW_BASE + (PV::projectiles + P::SIZE * i) as u32)
        .filter(|r| m.r8(r + P::owner as u32) == viewer)
        .map(|r| {
            let (at, start) = (pixels(m, r, [P::x, P::y, P::z]), pixels(m, r, [P::startX, P::startY, P::startZ]));
            let born = m.r32(r + P::spawnTick as u32) as i32;
            let age = tick.saturating_sub(born).max(1) as f32;
            Shot { weapon: m.r16(r + P::weaponIndex as u32), born, at, speed: [0, 1, 2].map(|i| (at[i] - start[i]) / age) }
        })
        .collect()
}

/// Those of `before` that are not in `now`, and in `now` the speed of the others. The view gives a shot no number: it is the nearest to
/// where it was going of those of its weapon and tick.
fn ended(before: Vec<Shot>, now: &mut [Shot], passed: i32) -> Vec<Shot> {
    let t = passed.max(1) as f32;
    let mut left: HashMap<(u16, i32), Vec<usize>> = HashMap::new();
    for (i, s) in now.iter().enumerate() {
        left.entry((s.weapon, s.born)).or_default().push(i);
    }
    let mut gone = Vec::new();
    for s in before {
        let away = |i: &usize| (0..3).map(|k| (now[*i].at[k] - s.at[k] - s.speed[k] * t).powi(2)).sum::<f32>();
        let near = left.get_mut(&(s.weapon, s.born)).filter(|l| !l.is_empty());
        let Some(l) = near else {
            gone.push(s);
            continue;
        };
        let k = (0..l.len()).min_by(|a, b| away(&l[*a]).total_cmp(&away(&l[*b]))).unwrap_or(0);
        let i = l.swap_remove(k);
        now[i].speed = [0, 1, 2].map(|k| (now[i].at[k] - s.at[k]) / t);
    }
    gone
}

/// A frame of a new tick: `passed` ticks after the last, with the explosions that began and the units that blew up in them.
pub fn update(h: &mut Host, tick: i32, passed: i32, began: &[(u16, [i32; 3])], died: &[Death]) {
    let m = h.mem;
    let Some(hits) = h.client.as_deref_mut().map(|cl| &mut cl.fx.hits).filter(|x| x.watched) else { return };
    let mut hits = std::mem::take(hits);
    let mut now = shots(&m, tick);
    let gone = ended(std::mem::take(&mut hits.shots), &mut now, passed);
    hits.shots = now;
    let mut enemies = HashMap::new();
    // own, allied and controlled units are no targets
    for r in unit_rows(&m).into_iter().filter(|r| m.r8(r + U::relation as u32) & 7 == 0) {
        let half = |f: usize| m.r16(r + f as u32) as i32;
        let ty = half(U::unitDefIndex);
        let hidden = hides_damage(h, ty);
        let health = if hidden { 0 } else { (half(U::health) as i16 as i32).max(0) };
        enemies.insert(half(U::id), Enemy { ty, at: pixels(&m, r, [U::x, U::y, U::z]), health, hidden, damaged: m.r8(r + U::recentlyDamaged as u32) as i32 });
    }
    let before = std::mem::replace(&mut hits.enemies, enemies);
    // the units that were damaged: the timer runs down by one a tick from the last damage
    let mut struck: Vec<(i32, Enemy, i32, bool)> = Vec::new();
    for (id, was) in &before {
        match hits.enemies.get(id) {
            Some(e) if e.ty == was.ty => {
                if e.damaged > (was.damaged - passed).max(0) {
                    struck.push((*id, *e, (was.health - e.health).max(0), was.health > 0 && e.health == 0));
                }
            }
            _ if died.iter().any(|d| d.id == *id && d.ty == was.ty) => struck.push((*id, *was, was.health, was.health > 0 || was.hidden)),
            _ => {}
        }
    }
    struck.sort_by_key(|s| s.0);
    let mut found: Vec<(usize, u16, [f32; 3])> = Vec::new();
    for s in gone.iter().filter(|_| !struck.is_empty()) {
        let w = weapon_at(h, s.weapon as u32);
        let end = [0, 1, 2].map(|k| s.at[k] + s.speed[k] * passed.max(1) as f32);
        let own = [L::WeaponDef::explosionSeq, L::WeaponDef::splash].map(|f| m.r32(w + f));
        let blast = began
            .iter()
            .filter(|(sprite, _)| own.contains(&sequence(h, *sprite)) && sequence(h, *sprite) != 0)
            .map(|(_, p)| p.map(|v| v as f32 / 65536.0))
            .map(|p| (beside(p, s.at, end), p))
            .filter(|(d, _)| *d <= 2.0 * NEAR)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        // a weapon's area is the width of its blast
        let (a, b, reach) = match blast {
            Some((_, p)) => (p, p, NEAR.max(m.r16(w + L::WeaponDef::areaOfEffect) as f32 / 2.0)),
            None => (s.at, end, NEAR),
        };
        let nearest = struck
            .iter()
            .enumerate()
            .map(|(i, (_, e, _, _))| {
                let (fx, fz) = footprint(h, e.ty);
                (beside(e.at, a, b) - 8.0 * fx.max(fz) as f32, i)
            })
            .filter(|(d, _)| *d <= reach)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, i)) = nearest {
            found.push((i, s.weapon, blast.map_or(struck[i].1.at, |b| b.1)));
        }
    }
    for (k, (i, weapon, at)) in found.iter().enumerate() {
        let (id, e, lost, kill) = struck[*i];
        let of = |f: &&(usize, u16, [f32; 3])| f.0 == *i;
        let (n, nth) = (found.iter().filter(of).count() as i32, found[..k].iter().filter(of).count() as i32);
        let damage = lost / n + (nth < lost % n) as i32;
        hits.now.push(Hit { place: at.map(|v| v as i32), target: id, ty: e.ty, weapon: *weapon as i32, damage, kill: kill && nth == n - 1 });
        hits.struck.insert(id, (e.ty, tick));
    }
    hits.struck.retain(|_, (_, t)| (0..=RECENT).contains(&tick.saturating_sub(*t)));
    if let Some(cl) = h.client.as_deref_mut() {
        cl.fx.hits = hits;
    }
}

impl Hits {
    /// Whether a hit of the player's struck the unit within the last ticks.
    pub fn struck(&self, d: &Death) -> bool {
        self.struck.get(&d.id).is_some_and(|s| s.0 == d.ty)
    }
}
