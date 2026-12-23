//! Drawing a unit above its place, or a feature falling over: for the effects of the play-test, by `Renderer::pose`. Nothing that is
//! judged sets it.

use crate::formats::Picture;
use crate::raster::*;
use crate::surface::{self, Turn};
use std::f32::consts::FRAC_PI_2;

/// How the next item is drawn; the item takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    /// A `model` item with its cargo, this many pixels of height higher. Its flat shadow stays on the ground.
    Lift(i32),
    /// A feature's `sprite`, `sprite_blend` or `model` item.
    Fall(Fall),
    /// A plant's `sprite`, `sprite_blend` or `model` item, its top this many pixels of the frame to the right and its foot in place.
    Sway(f32),
}

/// `angle` from upright (0) to lying (a quarter turn), towards `heading` on the map (0 to the right, a quarter turn to the south), in
/// radians. `burnt` is 0 to 1; `ground` the ground's height at the foot, for `Renderer::surface`; `shadow` says that the item is a
/// sprite's shadow, whose picture lies on the ground. `sway` moves the top of a model as `Pose::Sway` does, which `model` items take
/// as this.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fall {
    pub angle: f32,
    pub heading: f32,
    pub burnt: f32,
    pub ground: f32,
    pub shadow: bool,
    pub sway: f32,
}

/// How far the height `h` is moved, of 1 for the top: a little more than evenly, as a trunk bends.
fn bend(h: f32) -> f32 {
    h * (0.7 + 0.3 * h)
}

/// How far a lying tree reaches, for one drawn upright as 1. The view shows heights at half their size, so a pole would be 2; but the
/// trees are painted from well above, and at 2 one would grow as it falls.
const LYING: f32 = 1.3;
/// The least length of one that falls towards the viewer: its crown is as thick as this.
const THICK: f32 = 0.5;
/// Takes a picture's cells, from its foot, to the screen: `from` and its right-hand side go to `to` and its right-hand side.
#[derive(Clone, Copy)]
struct Map {
    from: [f32; 2],
    to: [f32; 2],
    length: f32,
}

impl Map {
    fn new(fall: &Fall) -> Map {
        let ((s, c), (ey, ex)) = (fall.lean(), fall.heading().sin_cos());
        // straight at the viewer the picture would turn over at once: it goes by one side
        let ex = if ex.abs() < 0.12 { 0.12f32.copysign(ex) } else { ex };
        let up = [LYING * s * ex, LYING * s * ey - c];
        // the top's shadow falls as far to the right and up as half its drawn height (`Renderer::make_shadow`)
        let (from, v) = if fall.shadow {
            let r = std::f32::consts::FRAC_1_SQRT_2;
            ([r, -r], [(up[0] + c * 0.5) / r, (LYING * s * ey - c * 0.5) / r])
        } else {
            ([0.0, -1.0], up)
        };
        let l = v[0].hypot(v[1]);
        Map { from, to: [v[0] / l.max(1e-6), v[1] / l.max(1e-6)], length: l.max(THICK) }
    }

    fn to_screen(self, [u, v]: [f32; 2]) -> [f32; 2] {
        let (f, t) = (self.from, self.to);
        let (along, across) = ((u * f[0] + v * f[1]) * self.length, -u * f[1] + v * f[0]);
        [along * t[0] - across * t[1], along * t[1] + across * t[0]]
    }

    fn to_picture(self, [x, y]: [f32; 2]) -> [f32; 2] {
        let (f, t) = (self.from, self.to);
        let (along, across) = ((x * t[0] + y * t[1]) / self.length, -x * t[1] + y * t[0]);
        [along * f[0] - across * f[1], along * f[1] + across * f[0]]
    }
}

// `clamp` would keep a NaN
#[allow(clippy::manual_clamp)]
impl Fall {
    /// The sine and cosine of the angle.
    fn lean(&self) -> (f32, f32) {
        // a number that isn't one is 0
        self.angle.max(0.0).min(FRAC_PI_2).sin_cos()
    }

    fn heading(&self) -> f32 {
        if self.heading.is_finite() { self.heading } else { 0.0 }
    }

    /// Where the shade table has the colours of something burnt; row 15 is about as bright as they were.
    fn burn_row(&self) -> Option<usize> {
        let burnt = self.burnt.max(0.0).min(1.0);
        (burnt > 0.0 && !self.shadow).then(|| (15 - (11.0 * burnt).round() as usize) * 256)
    }

    /// The posed corners of a model, and its normals' turns, fallen over about its origin.
    pub(crate) fn turn(&self, verts: &mut [Vec<[i32; 3]>], turns: &mut [Turn]) {
        if self.sway != 0.0 {
            let top = verts.iter().flatten().map(|v| v[1]).max().unwrap_or(0);
            let far = if self.sway.is_nan() { 0.0 } else { self.sway.clamp(-256.0, 256.0) * 65536.0 };
            for v in verts.iter_mut().flatten().filter(|v| v[1] > 0) {
                v[0] = v[0].wrapping_add((far * bend(v[1] as f32 / top as f32)) as i32);
            }
            return;
        }
        let ((s, c), (hs, hc)) = (self.lean(), self.heading().sin_cos());
        // the model's z is north
        let (e, n) = (hc, -hs);
        let t: Turn = [
            [e * e * c + n * n, e * s, e * n * (c - 1.0)],
            [-e * s, c, -n * s],
            [e * n * (c - 1.0), n * s, n * n * c + e * e],
        ];
        for v in verts.iter_mut().flatten() {
            *v = std::array::from_fn(|r| (0..3).map(|k| t[r][k] as f64 * v[k] as f64).sum::<f64>().round() as i32);
        }
        for of in turns {
            *of = surface::compose(&t, of);
        }
    }

    /// Darkens a model's picture, whose key is 1.
    pub(crate) fn burn(&self, shade: &[u8], pix: &mut [u8]) {
        if let Some(row) = self.burn_row() {
            for p in pix.iter_mut().filter(|p| **p != 1) {
                *p = match shade[row + *p as usize] {
                    1 => 0,
                    c => c,
                };
            }
        }
    }
}

/// The normals and heights of a fallen picture, as of a round body about the line from the foot to the top.
struct Round {
    /// By the picture's column: the normal, and what the body's thickness adds to the height.
    columns: Vec<([i8; 4], i32)>,
    /// The height of a row over the foot, by its distance from it. Heights are in sixteenths of a pixel.
    rise: f32,
    foot: i32,
}

impl Round {
    fn new(p: &Picture, map: &Map, fall: &Fall) -> Round {
        let ((s, c), half) = (fall.lean(), (p.w as f32 / 2.0).max(1.0));
        let column = |x: i32| {
            let side = ((x as f32 + 0.5 - half) / half).clamp(-0.95, 0.95);
            let round = (1.0 - side * side).sqrt();
            // upright it faces south as much as up
            let n = [-map.to[1] * side, round * (0.5 + 0.5 * s), map.to[0] * side + round * 0.5 * c];
            let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 127.0;
            ([(n[0] / l) as i8, (n[1] / l) as i8, (n[2] / l) as i8, 0], (half * 0.6 * round * s * 16.0) as i32)
        };
        // the view shows heights at half their size
        Round { columns: (0..p.w).map(column).collect(), rise: 2.0 * c * 16.0, foot: (fall.ground * 16.0) as i32 }
    }
}

impl Renderer {
    /// Draws a feature's item in its pose, on the screen. False: it is another item, or as good as upright, and is drawn as it is.
    pub(crate) fn posed_item(&mut self, tk: &[&str]) -> bool {
        match self.pose.take() {
            Some(Pose::Fall(fall)) => self.fallen_item(tk, fall),
            Some(Pose::Sway(shift)) => self.swayed_item(tk, shift),
            _ => false,
        }
    }

    /// Each fine row is moved by whole fine pixels, more the higher it is, so that a row stays as it is and is copied.
    fn swayed_item(&mut self, tk: &[&str], shift: f32) -> bool {
        let k = self.detail as i32;
        // less than half a pixel shows nothing; nor does what is no number
        let far = shift.clamp(-256.0, 256.0) * k as f32;
        if far.is_nan() || far.abs() < 0.5 || !matches!(tk[0], "sprite" | "sprite_blend") || tk.len() < 9 || tk[1] != "screen" {
            return false;
        }
        let n = |i: usize| pnum(tk[i]);
        let clip = self.view.unwrap_or(Clip { l: n(2), t: n(3), r: n(4).wrapping_sub(1), b: n(5).wrapping_sub(1) });
        let Some(p) = self.picture(tk[6]) else { return false };
        let layered = !p.layers.is_empty();
        let layers = if layered { &p.layers[..] } else { std::slice::from_ref(&*p) };
        let top = layers.iter().map(|l| l.yo).max().unwrap_or(0) * k;
        if top <= 0 || top > 4096 * k {
            return false;
        }
        // by the fine rows over the foot
        let moved: Vec<i32> = (0..top)
            .map(|r| {
                let h = (r as f32 + 0.5) / top as f32;
                (far * bend(h)).round() as i32
            })
            .collect();
        let tab = self.tab.clone();
        let mut planes = self.fine_planes();
        for l in layers {
            let through = tk[0] == "sprite_blend" || layered && l.blend != 0;
            let blend = through.then_some(&tab.blend[..]);
            for (i, t) in planes.p.iter_mut().enumerate() {
                let (i, j) = (i as i32 % k, i as i32 / k);
                // by the picture's row, how many whole cells this sub-pixel sees to the left of its own
                let cells = |row: i32| {
                    let over = (l.yo - row) * k - 1 - j;
                    if over < 0 { 0 } else { -(i - moved[over as usize]).div_euclid(k) }
                };
                sheared(t, &clip, l, (n(7), n(8)), cells, blend);
            }
        }
        self.put_planes(planes);
        true
    }

    fn fallen_item(&mut self, tk: &[&str], fall: Fall) -> bool {
        if !matches!(tk[0], "sprite" | "sprite_blend") || tk.len() < 9 || tk[1] != "screen" {
            return false;
        }
        let n = |i: usize| pnum(tk[i]);
        let clip = self.view.unwrap_or(Clip { l: n(2), t: n(3), r: n(4).wrapping_sub(1), b: n(5).wrapping_sub(1) });
        let burn = fall.burn_row();
        if fall.lean().0 <= 0.0 && burn.is_none() {
            return false;
        }
        let Some(p) = self.picture(tk[6]) else { return false };
        let (map, tab) = (Map::new(&fall), self.tab.clone());
        let colours: [u8; 256] = std::array::from_fn(|c| burn.map_or(c as u8, |row| tab.shade[row + c]));
        let mut planes = self.fine_planes();
        let mut surface = self.surface.as_mut().filter(|_| !fall.shadow);
        let layered = !p.layers.is_empty();
        for l in if layered { &p.layers[..] } else { std::slice::from_ref(&*p) } {
            let round = surface.is_some().then(|| Round::new(l, &map, &fall));
            let through = tk[0] == "sprite_blend" || layered && l.blend != 0;
            turned(l, &map, (n(7), n(8)), &clip, (planes.w, planes.h, planes.k), |x, y, u, v| {
                let c = colours[l.pix[(v * l.w + u) as usize] as usize];
                let d = if planes.k == 1 { &mut planes.p[0].pix[(y * planes.w + x) as usize] } else { planes.at(x, y) };
                *d = if through { tab.blend[c as usize * 256 + *d as usize] } else { c };
                if let (Some(s), Some(r)) = (&mut surface, &round) {
                    let (n, thick) = r.columns[u as usize];
                    s.set(x, y, n, r.foot + thick + ((l.yo - v).max(0) as f32 * r.rise) as i32);
                }
            });
        }
        self.put_planes(planes);
        true
    }
}

/// Draws a picture at `at` with each of its rows moved to the right by `by(row)`.
fn sheared(t: &mut Target, clip: &Clip, p: &Picture, at: (i32, i32), by: impl Fn(i32) -> i32, blend: Option<&[u8]>) {
    let cells = p.w.max(0) as usize * p.h.max(0) as usize;
    if p.pix.len() < cells || p.compressed != 0 && p.mask.len() < cells || t.pix.len() < t.w.max(0) as usize * t.h.max(0) as usize {
        return;
    }
    let (ox, oy) = (at.0.saturating_sub(p.xo), at.1.saturating_sub(p.yo));
    let end = |clip: i32, own: i32, size: i32, of: i32| clip.saturating_add(1).min(own.saturating_add(size)).min(of);
    for y in clip.t.max(oy).max(0)..end(clip.b, oy, p.h, t.h) {
        let ox = ox.saturating_add(by(y - oy));
        let (x0, x1) = (clip.l.max(ox).max(0), end(clip.r, ox, p.w, t.w));
        if x0 >= x1 {
            continue;
        }
        let (from, n) = (((y - oy) * p.w + x0 - ox) as usize, (x1 - x0) as usize);
        let to = (y * t.w + x0) as usize;
        let (row, src) = (&mut t.pix[to..to + n], &p.pix[from..from + n]);
        let mut put = |shows: &dyn Fn(usize) -> bool| {
            for (i, (d, &s)) in row.iter_mut().zip(src).enumerate() {
                if shows(i) {
                    *d = blend.map_or(s, |b| b[s as usize * 256 + *d as usize]);
                }
            }
        };
        match (p.compressed != 0, blend) {
            (true, None) => {
                for ((d, &s), &m) in row.iter_mut().zip(src).zip(&p.mask[from..from + n]) {
                    *d = if m != 0 { s } else { *d };
                }
            }
            (false, None) => {
                for (d, &s) in row.iter_mut().zip(src) {
                    *d = if s != p.transparent { s } else { *d };
                }
            }
            (true, _) => put(&|i| p.mask[from + i] != 0),
            (false, _) => put(&|i| src[i] != p.transparent),
        }
    }
}

/// Goes over the pixels of a picture that is drawn at `at` through `map`, on a screen of a width, a height and a detail:
/// `f(x, y, column, row)`, in fine pixels, for each that shows a cell. Each pixel looks its cell up, so that none is missed.
fn turned(p: &Picture, map: &Map, at: (i32, i32), clip: &Clip, (sw, sh, k): (i32, i32, i32), mut f: impl FnMut(i32, i32, i32, i32)) {
    let fine = |v: i32| v.clamp(-1 << 24, 1 << 24) * k;
    let at = (fine(at.0), fine(at.1));
    let clip = Clip { l: fine(clip.l), t: fine(clip.t), r: fine(clip.r.saturating_add(1)) - 1, b: fine(clip.b.saturating_add(1)) - 1 };
    let size = (sw * k, sh * k);
    let scale = k as f32;
    let (x0, y0, w, h) = (-p.xo as f32, -p.yo as f32, p.w as f32, p.h as f32);
    let corners = [[x0, y0], [x0 + w, y0], [x0, y0 + h], [x0 + w, y0 + h]].map(|c| map.to_screen(c).map(|v| v * scale));
    let rows = corners.iter().map(|c| c[1]);
    let (top, bottom) = (rows.clone().fold(f32::MAX, f32::min).floor() as i32, rows.fold(f32::MIN, f32::max).ceil() as i32);
    if p.w <= 0 || p.h <= 0 || p.w > 4096 || p.h > 4096 {
        return;
    }
    // a step to the right in the picture
    let (o, r) = (map.to_picture([0.0, 0.0]), map.to_picture([1.0, 0.0]));
    let step = [(r[0] - o[0]) / scale, (r[1] - o[1]) / scale];
    for y in clip.t.max(at.1.saturating_add(top)).max(0)..clip.b.saturating_add(1).min(at.1.saturating_add(bottom)).min(size.1) {
        let from = map.to_picture([0.5 / scale, ((y - at.1) as f32 + 0.5) / scale]);
        let from = [from[0] - x0, from[1] - y0];
        // the columns whose cells are inside the picture
        let (mut a, mut b) = (-1e5f32, 1e5f32);
        for (from, step, size) in [(from[0], step[0], w), (from[1], step[1], h)] {
            if step.abs() > 1e-6 {
                let (p, q) = (-from / step, (size - from) / step);
                (a, b) = (a.max(p.min(q)), b.min(p.max(q)));
            } else if from < 0.0 || from >= size {
                b = a;
            }
        }
        if a >= b {
            continue;
        }
        let first = clip.l.max(at.0.saturating_add(a.floor() as i32)).max(0);
        let end = clip.r.saturating_add(1).min(at.0.saturating_add(b.ceil() as i32 + 1)).min(size.0);
        let fixed = |v: f32| (v * 65536.0) as i32;
        let n = (first - at.0) as f32;
        let (mut u, mut v) = (fixed(from[0] + n * step[0]), fixed(from[1] + n * step[1]));
        let (du, dv) = (fixed(step[0]), fixed(step[1]));
        for x in first..end {
            let (cu, cv) = (u >> 16, v >> 16);
            if cu >= 0 && cv >= 0 && cu < p.w && cv < p.h && p.present((cv * p.w + cu) as usize) {
                f(x, y, cu, cv);
            }
            (u, v) = (u.wrapping_add(du), v.wrapping_add(dv));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;
    use std::rc::Rc;
    use crate::surface::tests::{draw, line, renderer, BASE};

    const TANK: &str = "base,3,0,0,0,0,0,0 turret,1,0,3000,0,0,0,0";

    fn sea(r: &mut Renderer) {
        r.item(&["fill", "screen", "0", "0", "640", "480", "200"]);
        r.begin_surface();
    }

    fn seen(r: &Renderer) -> (Vec<u8>, Vec<[i8; 4]>, Vec<u16>) {
        let s = r.surface.as_ref().unwrap();
        let up = s.heights.iter().zip(&s.normals).map(|(h, n)| if *n == [0; 4] { 0 } else { *h }).collect();
        (r.targets["screen"].pix.clone(), s.normals.clone(), up)
    }

    #[test]
    fn a_lifted_unit_is_drawn_as_a_higher_one_from_its_kept_picture() {
        for (draw_as, cache) in [("z", "k"), ("sz", "k"), ("-", "k"), ("-", "-")] {
            let cargo = |y| vec![line("box", [200, y + 20, 200], [0; 3], 0.0, 0, "2", "n", "z", BASE).replace("model ", "cargo ")];
            let at = |y| line("tank", [200, y, 200], [0, 3000, 0], 0.0, 0, "1", cache, draw_as, TANK);
            let mut r = renderer(true);
            draw(&mut r, &at(10).replace(" 1 k ", " 1 n "), &cargo(10));
            r.flat_shadows = false;
            sea(&mut r);
            draw(&mut r, &at(91), &cargo(91));
            let high = seen(&r);
            sea(&mut r);
            r.pose = Some(Pose::Lift(81));
            // another turn: the kept picture is what is drawn
            draw(&mut r, &if cache == "k" { at(10).replace(" 0 3000 0 0 ", " 0 9000 0 0 ") } else { at(10) }, &cargo(10));
            assert!(r.pose.is_none());
            let lifted = seen(&r);
            if draw_as == "sz" {
                // the cargo is by the item's pose
                assert!(lifted.0.iter().filter(|p| **p != 200).count() > 1000);
            }
            assert!(high.1.iter().filter(|n| **n != [0; 4]).count() > 2000);
            assert!(lifted == high, "{draw_as} {cache}");
        }
    }

    #[test]
    fn a_lifted_units_shadow_stays() {
        let l = line("box", [200, 0, 200], [0, 3000, 0], 0.0, 0, "1", "n", "z", BASE);
        let mut r = renderer(true);
        sea(&mut r);
        draw(&mut r, &l, &[]);
        let low = seen(&r);
        sea(&mut r);
        r.pose = Some(Pose::Lift(200));
        draw(&mut r, &l, &[]);
        let high = seen(&r);
        let i = |x: usize, y: usize| y * 640 + x;
        // under the unit, 100 rows down, is its shadow
        let (x, y) = (328, 220);
        assert!(low.1[i(x, y)] != [0; 4] && high.1[i(x, y)] == [0; 4]);
        assert!(high.0[i(x, y)] != 200 && high.1[i(x, y - 100)] != [0; 4]);
    }

    #[test]
    fn a_plant_sways_about_its_foot_row_by_row() {
        let item = ["sprite", "screen", "0", "0", "640", "480", "?tree", "300", "200"];
        for k in 1..=4 {
            let mut r = pole();
            r.set_detail(k);
            let mut at = |shift: f32| {
                r.item(&["fill", "screen", "0", "0", "640", "480", "200"]);
                r.pose = Some(Pose::Sway(shift));
                r.item(&item);
                assert!(r.pose.is_none());
                r.fine_frame()
            };
            let plain = at(0.0);
            assert!(at(0.49 / k as f32) == plain && at(f32::NAN) == plain);
            assert!(at(0.6 / k as f32) != plain);
            for shift in [0.6 / k as f32, 3.3, -7.75, 20.0, -400.0, f32::INFINITY] {
                let (w, h, p) = at(shift);
                let far = shift.clamp(-256.0, 256.0) * k as f32;
                let mut last = None;
                for y in 0..h {
                    let row = &p[(y * w) as usize..((y + 1) * w) as usize];
                    let on: Vec<i32> = (0..w).filter(|x| row[*x as usize] == 90).collect();
                    let k = k as i32;
                    if !((141 * k)..(201 * k)).contains(&y) {
                        assert!(on.is_empty());
                        continue;
                    }
                    assert_eq!(on.len() as i32, 11 * k, "{shift} at {k}: row {y}");
                    assert_eq!(on[on.len() - 1] - on[0], 11 * k - 1, "{shift} at {k}: a hole in row {y}");
                    let by = on[0] - 295 * k;
                    if y == 141 * k {
                        assert!((by as f32 - far).abs() <= 0.5 + far.abs() * 0.02, "{shift} at {k}: the top moved {by}");
                    }
                    if y >= 200 * k {
                        assert_eq!(by, 0);
                    }
                    assert!(last.is_none_or(|l: i32| (by - l) * -far.signum() as i32 >= 0), "{shift} at {k}: row {y} is back");
                    last = Some(by);
                }
            }
        }
    }

    #[test]
    fn a_plants_model_sways_and_its_key_keeps_its_own_picture() {
        for k in [1, 2] {
            let mut r = renderer(true);
            r.set_detail(k);
            r.flat_shadows = false;
            let mut at = |sway: Option<f32>, cache: &str| {
                r.begin_surface();
                r.item(&["fill", "screen", "0", "0", "640", "480", "200"]);
                r.pose = sway.map(Pose::Sway);
                draw(&mut r, &line("box", [200, 0, 200], [0; 3], 0.0, 0, "1", cache, "z", BASE), &[]);
                r.fine_frame()
            };
            let ends = |(w, h, p): &(i32, i32, Vec<u8>)| {
                let rows: Vec<Vec<i32>> = (0..*h).map(|y| (0..*w).filter(|x| p[(y * w + x) as usize] != 200).collect()).filter(|r: &Vec<i32>| !r.is_empty()).collect();
                (rows[0][0], rows[rows.len() - 1][0])
            };
            let plain = at(None, "n");
            let bent = at(Some(9.0), "k");
            let (a, b) = (ends(&plain), ends(&bent));
            assert!((b.0 - a.0 - 9 * k as i32).abs() <= 1 && (b.1 - a.1).abs() <= 1, "{a:?} {b:?}");
            assert!(at(None, "k") == plain && at(Some(0.0), "k") == plain && at(Some(f32::NAN), "k") == plain);
        }
    }

    /// `cargo test --release -- --ignored --nocapture swaying_time`
    #[test]
    #[ignore]
    fn swaying_time() {
        for (k, w, h) in [(1, 1920, 1080), (2, 960, 540)] {
            let mut r = pole();
            r.resize_screen(w, h);
            r.set_detail(k);
            let p = Picture { w: 45, h: 60, xo: 22, yo: 59, transparent: 1, pix: vec![90; 45 * 60], ..Default::default() };
            r.pics.insert("?tree".into(), Rc::new(p));
            // the planes apart, as with units in view
            let p = r.fine_planes();
            r.put_planes(p);
            for shift in [0.0f32, 2.6] {
                let mut all: Vec<f64> = (0..60).map(|_| {
                    let t = std::time::Instant::now();
                    for i in 0..500 {
                        r.pose = Some(Pose::Sway(shift));
                        let (x, y) = ((i * 53 % (w - 60) + 30).to_string(), (i * 71 % (h - 70) + 65).to_string());
                        r.item(&["sprite", "screen", "0", "0", "1920", "1080", "?tree", &x, &y]);
                    }
                    t.elapsed().as_secs_f64() * 1000.0
                }).collect();
                all.sort_by(f64::total_cmp);
                println!("500 plants at {k}, moved {shift}: median {:.2} ms", all[30]);
            }
        }
    }

    /// A renderer with the picture `tree.gaf:t:0`, a solid 11 by 60 pole of the colour 90 with its foot at its anchor.
    fn pole() -> Renderer {
        let mut r = renderer(true);
        let p = Picture { w: 11, h: 60, xo: 5, yo: 59, transparent: 1, pix: vec![90; 660], ..Default::default() };
        r.pics.insert("?tree".into(), Rc::new(p));
        r
    }

    fn drawn(r: &Renderer) -> Vec<(i32, i32)> {
        let pix = &r.targets["screen"].pix;
        (0..pix.len() as i32).filter(|i| pix[*i as usize] != 200).map(|i| (i % 640, i / 640)).collect()
    }

    #[test]
    fn a_tree_falls_without_holes_about_its_foot() {
        let item = ["sprite", "screen", "0", "0", "640", "480", "?tree", "300", "200"];
        for h in 0..24 {
            for a in 0..=12 {
                let (heading, angle) = (h as f32 * TAU / 24.0, a as f32 * FRAC_PI_2 / 12.0);
                let mut r = pole();
                sea(&mut r);
                r.pose = Some(Pose::Fall(Fall { angle, heading, ground: 50.0, ..Default::default() }));
                r.item(&item);
                let cells = drawn(&r);
                for y in 0..480 {
                    let row: Vec<i32> = cells.iter().filter(|c| c.1 == y).map(|c| c.0).collect();
                    assert!(row.windows(2).all(|w| w[1] == w[0] + 1), "{heading} {angle}: a hole in row {y}");
                }
                assert!(cells.len() >= 300, "{heading} {angle}: {}", cells.len());
                assert!(cells.iter().any(|c| (c.0 - 300).abs() < 5 && (c.1 - 200).abs() < 5), "{heading} {angle}: the foot moved");
                if a == 12 {
                    let (n, mx, my) = cells.iter().fold((0, 0, 0), |s, c| (s.0 + 1, s.1 + c.0 - 300, s.2 + c.1 - 200));
                    let (mx, my) = (mx as f32 / n as f32, my as f32 / n as f32);
                    assert!(mx * heading.cos() + my * heading.sin() > 12.0, "{heading}: lies to {mx},{my}");
                    let s = r.surface.as_ref().unwrap();
                    let most = s.heights.iter().zip(&s.normals).filter(|(_, n)| **n != [0; 4]).map(|(h, _)| *h).max();
                    assert!((800..800 + 16 * 8).contains(&most.unwrap()), "{most:?}");
                }
                assert!(r.pose.is_none() && r.surface.as_ref().unwrap().normals.iter().all(|n| n[1] >= 0));
            }
        }
    }

    #[test]
    fn an_upright_tree_is_the_plain_picture_and_a_burnt_one_darker() {
        let item = ["sprite", "screen", "0", "0", "640", "480", "?tree", "300", "200"];
        let mut r = pole();
        sea(&mut r);
        r.item(&item);
        let plain = seen(&r);
        sea(&mut r);
        r.pose = Some(Pose::Fall(Fall::default()));
        r.item(&item);
        assert!(seen(&r) == plain);
        r.pose = Some(Pose::Fall(Fall { burnt: 1.0, ..Default::default() }));
        r.item(&item);
        let (was, now) = (90, r.targets["screen"].pix[190 * 640 + 300] as usize);
        let bright = |c: usize| (0..3).map(|k| r.tab.pal[4 * c + k] as i32).sum::<i32>();
        assert!(bright(now) < bright(was) / 2, "{now}");
        // bad numbers draw something and do no harm
        r.pose = Some(Pose::Fall(Fall { angle: f32::NAN, heading: f32::INFINITY, burnt: 9.0, ground: f32::NAN, shadow: true, sway: 0.0 }));
        r.item(&item);
    }

    #[test]
    fn a_model_falls_onto_the_ground_and_its_key_keeps_its_own_picture() {
        let l = |c: &str| line("tank", [200, 40, 200], [0; 3], 0.0, 0, "f3", c, "sz", TANK);
        let mut r = renderer(true);
        r.flat_shadows = false;
        sea(&mut r);
        draw(&mut r, &l("n"), &[]);
        let up = seen(&r);
        for (heading, dx) in [(0.0, 1.0), (std::f32::consts::PI, -1.0)] {
            sea(&mut r);
            r.pose = Some(Pose::Fall(Fall { angle: FRAC_PI_2, heading, ..Default::default() }));
            draw(&mut r, &l("k"), &[]);
            let s = r.surface.as_ref().unwrap();
            let on: Vec<i32> = (0..s.normals.len() as i32).filter(|i| s.normals[*i as usize] != [0; 4]).collect();
            let mean = on.iter().map(|i| (i % 640 - 328) as f32).sum::<f32>() / on.len() as f32;
            assert!(on.len() > 1000 && mean * dx > 8.0, "{heading}: {mean} of {}", on.len());
        }
        sea(&mut r);
        draw(&mut r, &l("k"), &[]);
        assert!(seen(&r) == up);
    }

    #[test]
    fn a_crisp_structure_is_drawn_as_with_the_letter_a_and_follows_the_switch() {
        let l = |draw_as: &str, c: &str| line("tank", [200, 40, 200], [0, 5000, 0], 0.0, 0, "1", c, draw_as, TANK);
        let one = |draw_as: &str| {
            let mut r = renderer(true);
            sea(&mut r);
            draw(&mut r, &l(draw_as, "n"), &[]);
            seen(&r)
        };
        let (smooth, crisp) = (one("sz"), one("saz"));
        assert!(smooth != crisp);
        let mut r = renderer(true);
        for (on, cache) in [(false, "n"), (true, "k"), (true, "k"), (false, "k"), (true, "n"), (false, "k")] {
            r.crisp = on;
            sea(&mut r);
            draw(&mut r, &l("sz", cache), &[]);
            assert!(seen(&r) == if on { crisp.clone() } else { smooth.clone() }, "{on} {cache}");
        }
    }

    /// `cargo test --release -- --ignored --nocapture falling_time`
    #[test]
    #[ignore]
    fn falling_time() {
        let mut r = pole();
        r.resize_screen(1920, 1080);
        let p = Picture { w: 45, h: 60, xo: 22, yo: 59, transparent: 1, pix: vec![90; 45 * 60], ..Default::default() };
        r.pics.insert("?tree".into(), Rc::new(p));
        for (what, k) in [("upright", 0.0), ("falling", 0.02), ("lying", 0.0)] {
            let mut all: Vec<f64> = (0..40).map(|n| {
                r.tick += 1;
                r.begin_surface();
                let t = std::time::Instant::now();
                for i in 0..1024 {
                    let angle = if what == "upright" { 0.0 } else if what == "lying" { FRAC_PI_2 } else { n as f32 * k + (i % 7) as f32 * 0.1 };
                    r.pose = Some(Pose::Fall(Fall { angle, heading: i as f32 * 0.37, burnt: 0.3 * (angle > 0.0) as i32 as f32, ..Default::default() }));
                    let (x, y) = ((i * 53 % 1800).to_string(), (i * 71 % 950).to_string());
                    r.item(&["sprite", "screen", "0", "0", "1920", "1080", "?tree", &x, &y]);
                }
                t.elapsed().as_secs_f64() * 1000.0
            }).collect();
            all.sort_by(f64::total_cmp);
            println!("1024 trees {what}: median {:.2} ms, most {:.2} ms", all[20], all[39]);
        }
    }
}
