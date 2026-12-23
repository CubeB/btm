//! The explosions of the view (`specs/client-lua.md`, section 4.5, `View.explosions`).
use super::api::point_seen;
use super::running;
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::mem::Mem;
use crate::play::view::layout::{PlayerView as PV, ViewDebris};

/// The numbers of the view's explosions. The view has none: an explosion is the row of the tick before with the same picture and
/// place, since a row keeps its place in the order and doesn't move.
#[derive(Default)]
pub struct Blasts {
    tick: Option<i32>,
    last: i32,
    known: Vec<Blast>,
}

#[derive(Clone, Copy)]
struct Blast {
    row: u32,
    sprite: u16,
    frame: u16,
    place: [i32; 3],
    /// 0 until the player sees it: a number tells nothing of the explosions that were never seen.
    id: i32,
    seen: bool,
}

const NO_SPRITE: u16 = 0xffff;

/// The debris rows of the view that have a picture.
fn blast_rows(m: &Mem) -> Vec<Blast> {
    use ViewDebris as D;
    let n = (m.r32(VIEW_BASE + PV::debrisCount as u32) as usize).min(PV::debris_N);
    let word = |r: u32, f: usize| m.r32(r + f as u32) as i32;
    (0..n)
        .map(|i| VIEW_BASE + (PV::debris + D::SIZE * i) as u32)
        .filter(|r| m.r16(r + D::sprite as u32) != NO_SPRITE)
        .map(|r| {
            let place = [word(r, D::x), word(r, D::y), word(r, D::z)];
            Blast { row: r, sprite: m.r16(r + D::sprite as u32), frame: m.r16(r + D::frame as u32), place, id: 0, seen: point_seen(m, place) }
        })
        .collect()
}

impl Blasts {
    pub fn update(&mut self, m: &Mem) {
        let tick = m.r32(VIEW_BASE + PV::tick as u32) as i32;
        if self.tick == Some(tick) {
            return;
        }
        // a picture goes on by a frame a tick at the most
        let passed = self.tick.map_or(0, |t| tick.saturating_sub(t).max(0));
        let mut now = blast_rows(m);
        let mut from = 0;
        for b in now.iter_mut() {
            let same = |k: &Blast| (k.sprite, k.place) == (b.sprite, b.place) && (0..=passed).contains(&(b.frame as i32 - k.frame as i32));
            if let Some(i) = self.known[from..].iter().position(same) {
                b.id = self.known[from + i].id;
                from += i + 1;
            }
            if b.id == 0 && b.seen {
                self.last += 1;
                b.id = self.last;
            }
        }
        (self.known, self.tick) = (now, Some(tick));
    }
}

/// The rows of `View.explosions`, with their numbers.
pub fn explosions(h: &mut Host) -> Vec<(u32, i32)> {
    let m = h.mem;
    let b = &mut running(h).0.blasts;
    b.update(&m);
    b.known.iter().filter(|b| b.seen).map(|b| (b.row, b.id)).collect()
}

/// Whether the picture of the catalogue (`specs/presentation-battle.md`, 4.D.6.1) is a splash of water.
pub fn is_splash(sprite: u16, lava: bool) -> bool {
    sprite == 0 || !lava && sprite != NO_SPRITE && sprite >= 9 && (sprite - 9) % 2 == 0
}

/// The sequence the match has loaded for a picture of the catalogue, or 0.
fn sequence(h: &Host, sprite: u16) -> u32 {
    use L::WeaponDef as W;
    let weapon = |i: u16| h.game + L::Game::weapons + W::SIZE * (i as u32 / 2);
    match sprite {
        0..=8 => h.g32(L::Game::src1 + 4 * sprite as u32),
        9..=520 if sprite % 2 == 1 => h.mem.r32(weapon(sprite - 9) + W::splash),
        9..=520 => h.mem.r32(weapon(sprite - 10) + W::explosionSeq),
        _ => 0,
    }
}

/// The longer side in pixels of a frame of a picture of the catalogue.
pub fn picture_size(h: &Host, sprite: u16, frame: u16) -> i32 {
    let sequence = sequence(h, sprite);
    if sequence == 0 || frame >= h.mem.r16(sequence) {
        return 0;
    }
    let picture = h.mem.r32(sequence + 40 + 8 * frame as u32);
    if picture == 0 {
        return 0;
    }
    h.mem.r16(picture + L::GafFrame::width).max(h.mem.r16(picture + L::GafFrame::height)) as i32
}

/// Whether the map's sea is lava.
pub fn lava(h: &Host) -> bool {
    h.mem.r32(h.blk(h.g32(L::Game::net)) + L::Mission::lavaWorld) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_splashes_are_told_from_explosions() {
        assert_eq!([0, 1, 2, 9, 10, 11, NO_SPRITE].map(|s| is_splash(s, false)), [true, false, false, true, false, true, false]);
        assert_eq!([0, 1, 9, 10].map(|s| is_splash(s, true)), [true, false, false, false]);
    }
}
