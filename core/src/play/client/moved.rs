//! The operations of a frame that draw the units and features the scripts move (`specs/client-lua.md`, section 4.14).
use super::api::{feature_at, feature_file, unit_rows};
use crate::play::fx::{Build, FxGround, Gust, Lift, Topple, Wind};
use crate::play::host::{Host, VIEW_BASE};
use crate::play::layout_gen as L;
use crate::play::present::display::LiveOp;
use crate::play::view::layout::{PlayerView as PV, ViewFeature, ViewUnit};
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::ops::Range;

type Ops = Vec<(usize, usize)>;

/// Of each key the last thing asked for.
fn last_of<T, K: Hash + Eq>(asked: Vec<T>, key: impl Fn(&T) -> K) -> HashMap<K, T> {
    asked.into_iter().map(|t| (key(&t), t)).collect()
}

/// The things that have operations, in the order these come, and the operations.
fn found<T: Copy, K: Hash + Eq>(asked: &HashMap<K, T>, items: impl Iterator<Item = (usize, K)>) -> (Vec<T>, Ops) {
    let (mut things, mut ops, mut place) = (Vec::new(), Vec::new(), HashMap::new());
    for (i, k) in items {
        let Some(t) = asked.get(&k) else { continue };
        let at = *place.entry(k).or_insert_with(|| {
            things.push(*t);
            things.len() - 1
        });
        ops.push((i, at));
    }
    (things, ops)
}

fn lines(ops: &[LiveOp], within: Range<usize>) -> impl Iterator<Item = (usize, &str)> {
    within.filter_map(|i| match &ops[i] {
        LiveOp::Line(l) => Some((i, l.as_str())),
        _ => None,
    })
}

/// The key of a `model` item: a unit's number, or `f` and a feature's spot.
fn model_key(line: &str) -> Option<&str> {
    item_key(line, "model ")
}

fn item_key<'a>(line: &'a str, kind: &str) -> Option<&'a str> {
    line.strip_prefix(kind)?.split(' ').nth(19)
}

pub fn lifts(ops: &[LiveOp], within: Range<usize>, asked: Vec<Lift>) -> (Vec<Lift>, Ops) {
    if asked.is_empty() {
        return Default::default();
    }
    let asked = last_of(asked, |l| l.unit);
    let mut carrier = None;
    let items = lines(ops, within).filter_map(|(i, l)| {
        if l.starts_with("model ") {
            carrier = model_key(l).and_then(|k| k.parse::<i32>().ok());
        } else if !l.starts_with("cargo ") {
            return None;
        }
        Some((i, carrier?))
    });
    found(&asked, items)
}

/// What tells the items of a feature: the spot of its model, or the place and the file of its pictures.
#[derive(PartialEq, Eq, Hash)]
enum Item {
    Model(i32),
    Picture(i32, i32, Vec<u8>),
}

/// The file of a picture's name or of a feature's key `filename`: without its folder and ending, in lower case.
fn file_of(name: &[u8]) -> Vec<u8> {
    let name = name.split(|b| *b == b':').next().unwrap_or_default();
    let name = name.rsplit(|b| *b == b'/').next().unwrap_or_default();
    let stem = name.iter().rposition(|b| *b == b'.').map_or(name, |i| &name[..i]);
    let mut out = Vec::new();
    let mut i = 0;
    while i < stem.len() {
        let escaped = (stem[i] == b'%').then(|| stem.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(escaped.unwrap_or(stem[i]).to_ascii_lowercase());
        i += if escaped.is_some() { 3 } else { 1 };
    }
    out
}

/// The pictures among the operations that are of a feature that blows up (`blasts`, `<file>:<entry>` in lower case), and the light of
/// explosions on what is under them (`specs/presentation-battle.md`, 4.D.6.4).
pub fn bursts(blasts: &HashSet<Vec<u8>>, ops: &[LiveOp], within: Range<usize>) -> Vec<usize> {
    let is = |l: &str| {
        if let Some(shadow) = l.strip_prefix("sprite_shadow screen ") {
            return shadow.split(' ').nth(4)?.starts_with("@ExplosionFrame:").then_some(());
        }
        let mut w = l.strip_prefix("sprite screen ").or_else(|| l.strip_prefix("sprite_blend screen "))?.split(' ').skip(4);
        let name = w.next()?;
        // the explosions of `anims/fx.gaf` are told by their places
        let entry = name.split(':').nth(1).filter(|_| !name.starts_with("anims/fx."))?;
        blasts.contains(&[file_of(name.as_bytes()), file_of(entry.as_bytes())].join(&b':')).then_some(())
    };
    lines(ops, within).filter_map(|(i, l)| is(l).map(|_| i)).collect()
}

/// The items of a frame that can be a feature's.
fn feature_item(line: &str) -> Option<Item> {
    if let Some(k) = model_key(line) {
        return Some(Item::Model(k.strip_prefix('f')?.parse().ok()?));
    }
    let mut w = line.strip_prefix("sprite ").or_else(|| line.strip_prefix("sprite_blend "))?.split(' ').skip(5);
    let name = w.next()?;
    Some(Item::Picture(w.next()?.parse().ok()?, w.next()?.parse().ok()?, file_of(name.as_bytes())))
}

/// A feature of the view that is drawn, by its items (`specs/presentation-battle.md`, 4.B.4 and 4.B.8).
struct Stand {
    cell: (i32, i32),
    /// Its type's record.
    def: u32,
    /// The place of its foot in the frame.
    foot: (i32, i32),
    /// The spot of its model.
    model: Option<i32>,
}

fn stands(h: &Host, keep: impl Fn((i32, i32)) -> bool, camera: (i32, i32), g: &FxGround) -> Vec<Stand> {
    use ViewFeature as F;
    let m = h.mem;
    let n = (m.r32(VIEW_BASE + PV::featureCount as u32) as usize).min(PV::features_N);
    let height = |cell: u32| g.heights.get(cell as usize).map_or(0, |v| *v as i32);
    let mut out = Vec::new();
    for r in (0..n).map(|i| VIEW_BASE + (PV::features + F::SIZE * i) as u32) {
        let half = |f: usize| m.r16(r + f as u32) as i32;
        let (cx, cz) = (half(F::cellX), half(F::cellZ));
        if m.r8(r + F::drawn as u32) != 1 || !keep((cx, cz)) {
            continue;
        }
        let Some(def) = feature_at(h, half(F::featureIndex)) else { continue };
        let (fx, fz) = (m.r16(def + L::Feature::footprintX) as i16 as i32, m.r16(def + L::Feature::footprintZ) as i16 as i32);
        let c = cz as u32 * g.width + cx as u32;
        let shade = [c, c + 1, c + g.width, c + g.width + 1].into_iter().map(height).sum::<i32>() >> 3;
        let foot = (fx * 8 + (cx + 8) * 16 - camera.0, fz * 8 - shade + (cz + 2) * 16 - camera.1);
        let model = (m.r8(r + F::model as u32) == 1).then(|| half(F::spot) & 0x7ff);
        out.push(Stand { cell: (cx, cz), def, foot, model });
    }
    out
}

impl Stand {
    fn item(&self, pictures: &[u8]) -> Item {
        self.model.map_or_else(|| Item::Picture(self.foot.0, self.foot.1, file_of(pictures)), Item::Model)
    }
}

pub fn topples(h: &mut Host, ops: &[LiveOp], within: Range<usize>, asked: Vec<Topple>, camera: (i32, i32), g: &FxGround) -> (Vec<Topple>, Ops) {
    if asked.is_empty() {
        return Default::default();
    }
    let asked = last_of(asked, |t| (t.cx, t.cz));
    let mut standing = HashMap::new();
    for s in stands(h, |cell| asked.contains_key(&cell), camera, g) {
        let pictures = feature_file(h, s.def).pictures;
        standing.insert(s.item(&pictures), asked[&s.cell]);
    }
    if standing.is_empty() {
        return Default::default();
    }
    found(&standing, lines(ops, within).filter_map(|(i, l)| Some((i, feature_item(l)?))))
}

/// The units among those asked for that are under construction, with how far they are built.
pub fn builds(h: &Host, ops: &[LiveOp], within: Range<usize>, asked: Vec<Build>) -> (Vec<Build>, Ops) {
    if asked.is_empty() {
        return Default::default();
    }
    let mut asked = last_of(asked, |b| b.unit);
    let left: HashMap<i32, f32> = unit_rows(&h.mem).into_iter().map(|r| (h.mem.r16(r + ViewUnit::id as u32) as i32, h.mem.rf32(r + ViewUnit::buildLeft as u32))).collect();
    asked.retain(|unit, b| {
        let left = left.get(unit).copied().unwrap_or(0.0);
        b.progress = (1.0 - left).clamp(0.0, 1.0);
        left > 0.0
    });
    // a unit that another carries, as one in a factory, has a `cargo` item in place of a `model`
    let key = |l: &str| item_key(l, "model ").or_else(|| item_key(l, "cargo "))?.parse().ok();
    found(&asked, lines(ops, within).filter_map(|(i, l)| Some((i, key(l)?))))
}

/// The most that a plant's top is moved, in pixels.
const MOST: f32 = 48.0;

/// How far the top of a plant `height` high, whose foot is at `foot` in the frame, is moved to the right.
fn sway(cell: (i32, i32), foot: (i32, i32), height: f32, (time, wind, gusts): (f32, Option<Wind>, &[Gust])) -> f32 {
    let mut to = 0.0;
    if let Some(w) = wind {
        // each has a time of its own, and the wind's waves pass over the ground
        let own = (cell.0 as u32).wrapping_mul(0x9e37_79b1).wrapping_add((cell.1 as u32).wrapping_mul(0x85eb_ca77));
        let own = (own ^ own >> 15) % 1024;
        let phase = own as f32 / 1024.0 * std::f32::consts::TAU;
        let (sin, cos) = w.heading.sin_cos();
        let wave = (foot.0 as f32 * cos + foot.1 as f32 * sin) / 160.0;
        // a wind up or down the screen moves the tops to the sides too, but less
        let side = if cos < 0.0 { cos.min(-0.3) } else { cos.max(0.3) };
        let t = time * (1.0 + own as f32 / 8192.0);
        to += w.strength * height * 0.08 * side * (0.4 + 0.6 * (1.7 * t - wave + 0.5 * phase).sin() + 0.3 * (4.1 * t + phase).sin());
    }
    for g in gusts {
        let (dx, dy) = (foot.0 as f32 - g.x, foot.1 as f32 - g.y);
        let away = dx.hypot(dy);
        let near = 1.0 - (away - g.radius).abs() / g.width.max(1.0);
        if near > 0.0 {
            to += g.strength * height * 0.5 * near * near * (3.0 - 2.0 * near) * dx / away.max(1.0);
        }
    }
    to.clamp(-MOST, MOST)
}

/// The operations of the trees and other plants that the wind and the gusts move, without those of the cells `still`.
pub fn sways(h: &mut Host, ops: &[LiveOp], within: Range<usize>, still: &HashSet<(i32, i32)>, air: (f32, Option<Wind>, &[Gust]), camera: (i32, i32), g: &FxGround) -> Vec<(usize, f32)> {
    if air.1.is_none() && air.2.is_empty() {
        return Vec::new();
    }
    // by type: its pictures and height, when it is a plant
    let mut types: HashMap<u32, Option<(Vec<u8>, f32)>> = HashMap::new();
    let mut plants: HashMap<Item, f32> = HashMap::new();
    for s in stands(h, |cell| !still.contains(&cell), camera, g) {
        let plant = types.entry(s.def).or_insert_with(|| {
            let f = feature_file(h, s.def);
            let is = f.category.split(|b| b.is_ascii_whitespace()).any(|w| w == b"trees" || w == b"foliage");
            is.then(|| (f.pictures, (h.mem.r8(s.def + L::Feature::height) as f32).clamp(12.0, 96.0)))
        });
        if let Some((pictures, height)) = plant {
            plants.insert(s.item(pictures), sway(s.cell, s.foot, *height, air));
        }
    }
    // a shadow comes before its picture, and lies still
    let mut last: HashMap<Item, usize> = HashMap::new();
    for (i, l) in lines(ops, within) {
        if let Some(item) = feature_item(l).filter(|item| plants.contains_key(item)) {
            last.insert(item, i);
        }
    }
    let mut out: Vec<(usize, f32)> = last.into_iter().map(|(item, i)| (i, plants[&item])).filter(|(_, to)| to.abs() >= 0.05).collect();
    out.sort_by_key(|o| o.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lifted_unit_takes_its_cargo_along() {
        let model = |kind: &str, key: &str| LiveOp::Line(format!("{kind} screen 0 0 9 9 armpw armpw 1 2 3 4 5 0 0 0 1 00000000 0 bf4ccccd,3f800000,3e800000 {key} k t -"));
        let ops = [model("model", "7"), model("model", "9"), model("cargo", "12"), LiveOp::Line("line screen 0 0 1 1 0 0 1 1 5".into()), model("cargo", "7"), model("model", "f9"), model("model", "12")];
        let lift = |unit, up| Lift { unit, up };
        let (lifts, of) = lifts(&ops, 1..7, vec![lift(9, 5.0), lift(7, 1.0), lift(9, 6.0), lift(12, 2.0)]);
        assert_eq!((lifts, of), (vec![lift(9, 6.0), lift(12, 2.0)], vec![(1, 0), (2, 0), (4, 0), (6, 1)]));
    }

    #[test]
    fn a_pictures_file_is_told_as_the_definition_names_it() {
        assert_eq!(file_of(b"anims/Green%20World.gaf:Tree1:0"), b"green world");
        assert_eq!(file_of(b"GreenWorld.GAF"), b"greenworld");
    }
}
