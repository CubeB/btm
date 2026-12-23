//! The shape of what a frame shows, for the effects pass: made beside the colours only while `Renderer::surface` is there. Not
//! part of the frame, and nothing that is judged reads it.

use crate::formats::Model;
use crate::raster::Clip;

/// One entry for each pixel of the screen, `w` to a row. The entry of a pixel is that of the last model (or part of one) drawn on
/// it: a `model` item with its cargo, or a `projectile`, `debris` or `shard`. A pixel that none was drawn on has a normal of
/// [0, 0, 0] and an old height.
///
/// Whatever else is drawn over a model afterwards (an explosion's picture, a line, the fog, the interface) leaves the model's entry
/// there: a reader that wants what shows needs its own account of what covers it. A model drawn on another target than `screen`
/// gives nothing.
///
/// The map's point (x, y, z) shows at the column x and the row z - y/2 of the view, so a pixel at (column, row) with a height of
/// `y` pixels is the map's point (column, y, row + y/2).
#[derive(Clone, Debug, Default)]
pub struct Surface {
    pub w: i32,
    pub h: i32,
    /// The surface's normal times 127, in map axes: x to the right, y up, z down the screen (south), and last the `mark`. Its length is a
    /// little under 127 where it is interpolated over a face or averaged: a reader makes it 1 again.
    pub normals: Vec<[i8; 4]>,
    /// Its height on the map's scale, as a unit's `y` is, in sixteenths of a pixel. Of no use where the normal is [0, 0, 0].
    pub heights: Vec<u16>,
    /// The number, of the caller's choice, that the items drawn from now on give their pixels as the last of `normals` (as a u8), where
    /// they have a normal. A carried unit's pixels keep one of their own (`Renderer::cargo_marks`). So it is that of the last model drawn there. `clear` makes it 0.
    pub mark: u8,
}

fn mark(row: &mut [[i8; 4]], drawn: impl Iterator<Item = bool>, mark: u8) {
    for (n, drawn) in row.iter_mut().zip(drawn) {
        if drawn && *n != [0; 4] && n[3] == 0 {
            n[3] = mark as i8;
        }
    }
}

impl Surface {
    /// Without a model, at this size.
    pub fn clear(&mut self, w: i32, h: i32) {
        let n = w.max(0) as usize * h.max(0) as usize;
        (self.w, self.h) = (w, h);
        self.normals.clear();
        self.normals.resize(n, [0; 4]);
        self.heights.resize(n, 0);
        self.mark = 0;
    }

    /// As `place`, with a picture's normals and heights as they are kept for a finer detail.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn place_fine(&mut self, clip: &Clip, c: &[u8], normals: &[[i8; 4]], heights: &[i16], (w, h): (i32, i32), (ox, oy): (i32, i32), up: i32) {
        let (x0, x1) = (clip.l.max(ox).max(0), clip.r.saturating_add(1).min(ox + w).min(self.w));
        for y in clip.t.max(oy).max(0)..clip.b.saturating_add(1).min(oy + h).min(self.h) {
            if x0 >= x1 {
                return;
            }
            let (n, from, to) = ((x1 - x0) as usize, ((y - oy) * w + x0 - ox) as usize, (y * self.w + x0) as usize);
            let cells = c[from..from + n].iter().zip(&normals[from..from + n]).zip(&heights[from..from + n]);
            for (((c, sn), sh), (tn, th)) in cells.zip(self.normals[to..to + n].iter_mut().zip(&mut self.heights[to..to + n])) {
                if *c != 1 {
                    *tn = *sn;
                    *th = (*sh as i32 + up).clamp(0, 0xFFFF) as u16;
                }
            }
            if self.mark != 0 {
                mark(&mut self.normals[to..to + n], c[from..from + n].iter().map(|c| *c != 1), self.mark);
            }
        }
    }

    /// The entry of a pixel; `height` in sixteenths of a pixel.
    pub(crate) fn set(&mut self, x: i32, y: i32, normal: [i8; 4], height: i32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (y * self.w + x) as usize;
            self.normals[i] = normal;
            mark(&mut self.normals[i..=i], std::iter::once(true), self.mark);
            self.heights[i] = height.clamp(0, 0xFFFF) as u16;
        }
    }

    /// A picture's shape, where the picture draws: its origin at `x`, `y`, and `up` added to its heights.
    pub(crate) fn place(&mut self, clip: &Clip, c: &[u8], shape: &Plane, w: i32, h: i32, (ox, oy): (i32, i32), up: i32) {
        let (x0, x1) = (clip.l.max(ox).max(0), clip.r.wrapping_add(1).min(ox.wrapping_add(w)).min(self.w));
        let (y0, y1) = (clip.t.max(oy).max(0), clip.b.wrapping_add(1).min(oy.wrapping_add(h)).min(self.h));
        if x0 >= x1 {
            return;
        }
        let n = (x1 - x0) as usize;
        for y in y0..y1 {
            let (from, to) = (((y - oy) * w + x0 - ox) as usize, (y * self.w + x0) as usize);
            let (c, sn, sh) = (&c[from..from + n], &shape.normals[from..from + n], &shape.heights[from..from + n]);
            let (tn, th) = (&mut self.normals[to..to + n], &mut self.heights[to..to + n]);
            for i in 0..n {
                if c[i] != 1 {
                    tn[i] = sn[i];
                    th[i] = (sh[i] as i32 + up).clamp(0, 0xFFFF) as u16;
                }
            }
            if self.mark != 0 {
                mark(tn, c.iter().map(|c| *c != 1), self.mark);
            }
        }
    }
}

/// The shape of a picture of a model, its heights from the model's own `y`.
#[derive(Clone, Debug, Default)]
pub struct Plane {
    pub normals: Vec<[i8; 4]>,
    pub heights: Vec<i16>,
}

impl Plane {
    pub(crate) fn new(n: usize) -> Plane {
        Plane { normals: vec![[0; 4]; n], heights: vec![0; n] }
    }

    /// Empty, of `n` pixels.
    pub(crate) fn clear(&mut self, n: usize) {
        self.normals.clear();
        self.normals.resize(n, [0; 4]);
        self.heights.clear();
        self.heights.resize(n, 0);
    }

    pub(crate) fn copy(&mut self, of: &Plane) {
        self.normals.clone_from(&of.normals);
        self.heights.clone_from(&of.heights);
    }

    /// The shape of a picture of twice the size, shrunk to `w` by `h`: the average of the pixels that a face drew.
    pub(crate) fn shrink(&mut self, big: &Plane, w: usize, h: usize) {
        for y in 0..h {
            for x in 0..w {
                let at = 4 * y * w + 2 * x;
                let (mut n, mut up, mut of) = ([0i32; 3], 0i32, 0i32);
                for i in [at, at + 1, at + 2 * w, at + 2 * w + 1] {
                    let b = big.normals[i];
                    if b != [0; 4] {
                        for k in 0..3 {
                            n[k] += b[k] as i32;
                        }
                        up += big.heights[i] as i32;
                        of += 1;
                    }
                }
                if of > 0 {
                    self.normals[y * w + x] = [(n[0] / of) as i8, (n[1] / of) as i8, (n[2] / of) as i8, 0];
                    self.heights[y * w + x] = (up / of) as i16;
                }
            }
        }
    }
}

/// The normals of a model's faces, by piece, face and corner, in the model's own axes (whose z is north).
pub type Normals = Vec<Vec<Vec<[f32; 3]>>>;

/// Faces that meet at less than this angle look like one round surface. A little over 45 degrees, for the eight-sided barrels.
const SMOOTH: f32 = 0.69;

/// Each corner has the average of the normals of the piece's faces that meet there, but only of those that turn little from the
/// face itself: a hard edge stays one. Each counts the same, so that a narrow bevel rounds the wide plate beside it.
pub fn corner_normals(m: &Model) -> Normals {
    m.pieces
        .iter()
        .map(|p| {
            // the first face of a piece that has a selection face is never drawn
            let start = if p.selection != -1 { 1 } else { 0 };
            let units: Vec<[f32; 3]> = p
                .prims
                .iter()
                .map(|f| unit(area(&f.idx.iter().filter_map(|&i| p.verts.get(i as usize)).copied().collect::<Vec<_>>())))
                .collect();
            let mut at: std::collections::HashMap<[i32; 3], Vec<usize>> = Default::default();
            for (f, face) in p.prims.iter().enumerate().skip(start) {
                for v in face.idx.iter().filter_map(|&i| p.verts.get(i as usize)) {
                    let faces = at.entry(*v).or_default();
                    if faces.last() != Some(&f) {
                        faces.push(f);
                    }
                }
            }
            p.prims
                .iter()
                .enumerate()
                .map(|(f, face)| {
                    let own = units[f];
                    face.idx
                        .iter()
                        .map(|&i| {
                            let mut sum = [0f32; 3];
                            for &g in p.verts.get(i as usize).and_then(|v| at.get(v)).into_iter().flatten() {
                                if dot(units[g], own) > SMOOTH {
                                    for k in 0..3 {
                                        sum[k] += units[g][k];
                                    }
                                }
                            }
                            if sum == [0.0; 3] { own } else { unit(sum) }
                        })
                        .collect()
                })
                .collect()
        })
        .collect()
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Up when it has no length.
pub(crate) fn unit(v: [f32; 3]) -> [f32; 3] {
    let l = dot(v, v).sqrt();
    if l > 0.0 { v.map(|c| c / l) } else { [0.0, 1.0, 0.0] }
}

/// The normal of a polygon with its area as its length, on the side from which it is drawn (the fill draws a polygon only when its
/// corners go clockwise on the screen).
pub(crate) fn area(v: &[[i32; 3]]) -> [f32; 3] {
    let mut n = [0f64; 3];
    let from = |i: usize, k: usize| v[i][k] as f64 - v[0][k] as f64;
    for i in 1..v.len().saturating_sub(1) {
        for k in 0..3 {
            let (a, b) = ((k + 1) % 3, (k + 2) % 3);
            n[k] += from(i, a) * from(i + 1, b) - from(i, b) * from(i + 1, a);
        }
    }
    // in pixels
    n.map(|c| (c / 8_589_934_592.0) as f32)
}

/// A turn of a normal, by rows.
pub type Turn = [[f32; 3]; 3];

pub const NO_TURN: Turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The turn of a rotation step, from the sines and cosines of its three angles: x and y, then y and z, then x and z.
pub fn turn(t: &[(f64, f64); 3]) -> Turn {
    let [(s0, c0), (s1, c1), (s2, c2)] = t.map(|(s, c)| (s as f32, c as f32));
    let xy = [[c0, -s0, 0.0], [s0, c0, 0.0], [0.0, 0.0, 1.0]];
    let yz = [[1.0, 0.0, 0.0], [0.0, c2, -s2], [0.0, s2, c2]];
    let xz = [[c1, 0.0, -s1], [0.0, 1.0, 0.0], [s1, 0.0, c1]];
    compose(&xz, &compose(&yz, &xy))
}

/// `b`, then `a`.
pub fn compose(a: &Turn, b: &Turn) -> Turn {
    std::array::from_fn(|r| std::array::from_fn(|c| a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c]))
}

pub fn apply(t: &Turn, v: [f32; 3]) -> [f32; 3] {
    t.map(|r| dot(r, v))
}

/// A posed normal in the model's axes as a value that the fills interpolate: in map axes, times 127 * 64.
pub fn to_fill(n: [f32; 3]) -> [i32; 3] {
    let of = |v: f32| (v * 8128.0).round() as i32;
    [of(n[0]), of(n[1]), of(-n[2])]
}

/// An interpolated value (16.16) as an entry.
#[inline]
pub fn from_fill(a: [i32; 3]) -> [i8; 4] {
    let of = |v: i32| (v.wrapping_add(1 << 21) >> 22) as i8;
    [of(a[0]), of(a[1]), of(a[2]), 0]
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::raster::Renderer;
    use std::rc::Rc;

    pub type Face = (i32, Vec<u16>);

    const F: i32 = 1 << 16;
    /// Half the box's width, its height, half its depth.
    const BOX: [f64; 3] = [30.0, 24.0, 18.0];

    /// The corners and the six faces of a box that stands on its origin, each face in a colour of its own.
    pub fn a_box([x, y, z]: [i32; 3]) -> (Vec<[i32; 3]>, Vec<Face>) {
        let v = (0..8).map(|i| [if i & 1 == 0 { -x } else { x } * F, if i & 2 == 0 { 0 } else { y * F }, if i & 4 == 0 { -z } else { z } * F]).collect::<Vec<_>>();
        let faces = [[0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6], [0, 4, 6, 2], [1, 3, 7, 5]];
        let out = |f: &[u16; 4]| {
            let n = area(&f.map(|i| v[i as usize]));
            let mid = |k: usize| f.iter().map(|&i| v[i as usize][k] as f32).sum::<f32>() / 4.0 - if k == 1 { (y * F / 2) as f32 } else { 0.0 };
            dot(n, [mid(0), mid(1), mid(2)]) > 0.0
        };
        let faces = faces.iter().enumerate().map(|(c, f)| {
            let mut f = f.to_vec();
            if !out(&[f[0], f[1], f[2], f[3]]) {
                f.reverse();
            }
            (100 + c as i32, f)
        });
        (v.clone(), faces.collect())
    }

    pub fn renderer(surface: bool) -> Renderer {
        let pal = (0..=255u8).flat_map(|i| [i, i.wrapping_mul(7), i.wrapping_mul(31), 0]).collect();
        let mut r = Renderer::new(crate::vfs::Vfs::mount(std::path::Path::new("no such directory")), crate::tables::Tables::new(pal));
        let (v, f) = a_box(BOX.map(|v| v as i32));
        let (tv, tf) = a_box([10, 8, 10]);
        let turret = |parent| ("turret", [0, 24 * F, 0], tv.clone(), tf.clone(), Some(parent));
        r.models.insert("box".into(), Some(Rc::new(Model::made(vec![("base", [0; 3], v.clone(), f.clone(), None)]))));
        r.models.insert("tank".into(), Some(Rc::new(Model::made(vec![("base", [0; 3], v, f, None), turret(0)]))));
        if surface {
            r.surface = Some(Surface::default());
            r.begin_surface();
        }
        r
    }

    /// A `model` line of a unit at `at` (whole map pixels), the view's scroll being 0.
    pub fn line(model: &str, at: [i32; 3], turn: [i32; 3], build: f32, cloak: u8, key: &str, cache: &str, draw: &str, pieces: &str) -> String {
        let [x, y, z] = at;
        format!(
            "model screen 0 0 640 480 - {model} {} {} {} {} {} {} {} {} 0 {:08x} {cloak} 0,3f800000,0 {key} {cache} {draw} {pieces}",
            x + 128, z - (y >> 1) + 32, x * F, y * F, z * F, turn[0], turn[1], turn[2], build.to_bits()
        )
    }

    pub fn draw(r: &mut Renderer, l: &str, cargo: &[String]) {
        let cargo: Vec<Vec<&str>> = cargo.iter().map(|c| c.split(' ').collect()).collect();
        r.item_with_cargo(&l.split(' ').collect::<Vec<_>>(), 7, &cargo);
    }

    pub const BASE: &str = "base,3,0,0,0,0,0,0";

    /// Whether every entry of the screen is the box's: its point of the map on the box, its normal that face's.
    fn check(r: &Renderer, at: [i32; 3], turn: [i32; 3], off: f64) -> usize {
        let s = r.surface.as_ref().unwrap();
        // the box's own axes in the map's
        let t = super::turn(&turn.map(|a| (a as i16 as f64 * std::f64::consts::PI / 32768.0).sin_cos()));
        let axes: [[f64; 3]; 3] = std::array::from_fn(|k| {
            let v = apply(&t, std::array::from_fn(|i| (i == k) as i32 as f32));
            [v[0] as f64, v[1] as f64, -v[2] as f64]
        });
        let (mut seen, mut mixed) = (0, 0);
        for y in 0..s.h {
            for x in 0..s.w {
                let i = (y * s.w + x) as usize;
                let n = s.normals[i];
                if n == [0; 4] {
                    continue;
                }
                seen += 1;
                let up = s.heights[i] as f64 / 16.0;
                let p = [(x - 128 - at[0]) as f64 + 0.5, up - at[1] as f64, (y - 32 - at[2]) as f64 + 0.5 + up / 2.0];
                let own: [f64; 3] = std::array::from_fn(|k| (0..3).map(|j| p[j] * axes[k][j]).sum::<f64>());
                let turned: [f64; 3] = std::array::from_fn(|k| (0..3).map(|j| n[j] as f64 / 127.0 * axes[k][j]).sum::<f64>());
                let k = (0..3).max_by(|&a, &b| turned[a].abs().total_cmp(&turned[b].abs())).unwrap();
                // the corners are drawn at whole pixels, so a face seen edge-on may show
                assert!(n[1] as i32 * 2 + n[2] as i32 > -12, "{turn:?} {x},{y}: {n:?} faces away");
                if turned[k].abs() < 0.98 {
                    // the average of two faces, at an edge of a shrunk picture
                    mixed += 1;
                    continue;
                }
                let face = match (k, turned[k] > 0.0) {
                    (1, true) => BOX[1],
                    (1, false) => 0.0,
                    (_, out) => if out { BOX[k] } else { -BOX[k] },
                };
                assert!((own[k] - face).abs() < off, "{turn:?} {x},{y}: {own:?} is not on the face {k} at {face}");
            }
        }
        assert!(mixed * 12 < seen, "{turn:?}: {mixed} of {seen} are of no face");
        seen
    }

    #[test]
    fn a_marked_item_has_its_mark_until_another_is_drawn_over_it() {
        for (k, how, cache) in [(1, "z", "n"), (1, "-", "-"), (1, "sz", "n"), (2, "z", "n"), (3, "-", "-")] {
            let mut r = renderer(true);
            r.set_detail(k);
            r.begin_surface();
            let mut at = |mark: u8| {
                r.surface.as_mut().unwrap().mark = mark;
                draw(&mut r, &line("box", [200, 60, 200], [0; 3], 0.0, 0, "1", cache, how, BASE), &[]);
                let normals = &r.surface.as_ref().unwrap().normals;
                let of = |m: u8| normals.iter().filter(|n| **n != [0; 4] && n[3] as u8 == m).count();
                assert!(normals.iter().all(|n| n[..3] != [0; 3] || n[3] == 0));
                (of(0), of(200))
            };
            let marked = at(200);
            assert!(marked.0 == 0 && marked.1 > 2000, "{how} at {k}: {marked:?}");
            assert_eq!(at(0), (marked.1, 0), "{how} at {k}");
        }
    }

    #[test]
    fn a_unit_being_built_is_drawn_whole_on_request_and_the_same_at_every_detail() {
        // a unit by itself, and one that another carries
        let own = |r: &mut Renderer, b: f32, cache: &str| draw(r, &line("box", [200, 60, 200], [0, 5000, 0], b, 0, "1", cache, "z", BASE), &[]);
        let carried = |r: &mut Renderer, b: f32, cache: &str| {
            let c = line("box", [200, 90, 200], [0, 5000, 0], b, 0, "2", "n", "z", BASE).replace("model ", "cargo ");
            draw(r, &line("box", [200, 60, 200], [0; 3], 0.0, 0, "1", cache, "z", BASE), &[c]);
        };
        for (way, item) in [&own as &dyn Fn(&mut Renderer, f32, &str), &carried].iter().enumerate() {
            // here the effect is an outline on the one, a pixel wide at every detail, and all of the other
            let mut shares = Vec::new();
            for k in 1..=3u32 {
                let mut r = renderer(true);
                r.flat_shadows = false;
                r.set_detail(k);
                let mut at = |build: f32, whole: bool, cache: &str| {
                    r.begin_surface();
                    r.item(&["fill", "screen", "0", "0", "640", "480", "200"]);
                    r.whole = whole;
                    item(&mut r, build, cache);
                    r.fine_frame().2
                };
                let done = at(0.0, false, "n");
                let half = at(0.5, false, "n");
                assert!(half != done, "{way} at {k}");
                assert!(at(0.5, true, "k") == done, "{way} at {k}: whole");
                assert!(at(0.5, false, "k") == half, "{way} at {k}: half built again");
                shares.push(half.iter().zip(&done).filter(|(a, b)| a != b).count() as f64 / k.pow(1 + way as u32) as f64);
            }
            assert!(shares.iter().all(|s| (s / shares[0] - 1.0).abs() < 0.25), "{way}: {shares:?}");
        }
    }

    #[test]
    fn a_carried_unit_has_its_own_mark_and_is_drawn_whole_with_it() {
        for k in 1..=3u32 {
            let mut r = renderer(true);
            r.set_detail(k);
            let mut at = |build: f32, own: u8, marks: &[u8]| {
                let c = line("box", [200, 100, 200], [0; 3], build, 0, "2", "n", "z", BASE).replace("model ", "cargo ");
                r.begin_surface();
                r.surface.as_mut().unwrap().mark = own;
                r.cargo_marks = marks.to_vec();
                r.item(&["fill", "screen", "0", "0", "640", "480", "200"]);
                draw(&mut r, &line("box", [200, 60, 200], [0; 3], 0.0, 0, "1", "n", "z", BASE), &[c]);
                let of = |m: u8| r.surface.as_ref().unwrap().normals.iter().filter(|n| **n != [0; 4] && n[3] as u8 == m).count();
                (r.fine_frame().2, of(0), of(200), of(7))
            };
            let done = at(0.0, 0, &[]);
            let half = at(0.5, 0, &[]);
            assert!(done.0 != half.0 && done.2 + done.3 == 0);
            let marked = at(0.5, 0, &[200]);
            assert!(marked.0 == done.0 && marked.2 > 2000 && marked.1 + marked.2 == done.1, "at {k}");
            // the carrier's own is on the rest of it
            let both = at(0.5, 7, &[200]);
            assert_eq!((both.1, both.2, both.3), (0, marked.2, marked.1), "at {k}");
            // the next has none, and no kept picture has one
            assert!(at(0.5, 0, &[]) == half, "at {k}");
        }
    }

    #[test]
    fn a_models_span_is_from_its_lowest_corner_to_its_highest() {
        let mut r = renderer(false);
        assert_eq!(r.model_span("tank"), Some((0.0, 32.0)));
        assert_eq!(r.model_span("no such model"), None);
    }

    #[test]
    fn a_box_has_its_faces_normals_and_heights_at_every_turn() {
        for (draw_as, off) in [("z", 3.0), ("sz", 3.5), ("saz", 3.0)] {
            for a in 0..32 {
                for tilt in [[0, 0], [2000, -3000], [-4000, 1500]] {
                    let mut r = renderer(true);
                    let (at, turn) = ([200, 60, 200], [tilt[0], a * 2048, tilt[1]]);
                    draw(&mut r, &line("box", at, turn, 0.0, 0, "1", "n", draw_as, BASE), &[]);
                    let seen = check(&r, at, turn, off);
                    assert!(seen > 2000, "{seen}");
                    let drawn = r.targets["screen"].pix.iter().zip(&r.surface.as_ref().unwrap().normals).filter(|(p, n)| (**p >= 100) != (**n != [0; 4])).count();
                    assert!(drawn == 0 || draw_as == "sz", "{drawn} pixels of the box without its shape, or the reverse");
                }
            }
        }
    }

    #[test]
    fn live_pieces_a_projectile_and_a_shard_have_theirs() {
        let (at, turn) = ([200, 60, 200], [1000, 9000, -2000]);
        for draw_as in ["-", "z"] {
            let mut r = renderer(true);
            let cache = if draw_as == "-" { "-" } else { "n" };
            draw(&mut r, &line("box", at, turn, 0.0, 0, "1", cache, draw_as, "base,1,0,0,0,0,0,0"), &[]);
            assert!(check(&r, at, turn, 3.0) > 2000);
        }
        let place = format!("{} {} {} {} {} {}", at[0] * F, at[1] * F, at[2] * F, turn[0], turn[1], turn[2]);
        let mut r = renderer(true);
        r.item(&format!("projectile screen 0 0 640 480 box:base {place}").split(' ').collect::<Vec<_>>());
        assert!(check(&r, at, turn, 3.0) > 2000);
    }

    #[test]
    fn a_kept_picture_has_the_height_of_where_it_is_drawn() {
        for draw_as in ["z", "sz", "-"] {
            let mut r = renderer(true);
            let first = [200, 60, 200];
            draw(&mut r, &line("box", first, [0, 5000, 0], 0.0, 0, "1", "n", draw_as, BASE), &[]);
            let seen = check(&r, first, [0, 5000, 0], 3.5);
            for at in [[210, 90, 180], [190, 0, 260], [300, 40, 100]] {
                r.begin_surface();
                draw(&mut r, &line("box", at, [0, 5000, 0], 0.0, 0, "1", "k", draw_as, BASE), &[]);
                assert_eq!(check(&r, at, [0, 5000, 0], 3.5), seen);
            }
        }
    }

    #[test]
    fn a_cargo_a_turret_a_cloak_and_a_building_unit_have_a_shape_where_they_draw() {
        let tank = "base,3,0,0,0,0,0,0 turret,1,0,3000,0,0,0,0";
        let cargo = line("box", [200, 90, 200], [0; 3], 0.0, 0, "2", "n", "z", BASE).replace("model ", "cargo ");
        for (l, cargo) in [
            (line("tank", [200, 60, 200], [0, 3000, 0], 0.0, 1, "1", "n", "z", tank), vec![]),
            (line("tank", [200, 60, 200], [0, 3000, 0], 0.0, 0, "1", "n", "z", tank), vec![cargo]),
            (line("tank", [200, 60, 200], [0, 3000, 0], 0.5, 0, "1", "n", "z", tank), vec![]),
            (line("tank", [200, 60, 200], [0, 3000, 0], 0.1, 0, "1", "n", "sz", tank), vec![]),
        ] {
            let mut r = renderer(true);
            r.flat_shadows = false;
            r.item(&["fill", "screen", "0", "0", "640", "480", "50"]);
            draw(&mut r, &l, &cargo);
            let s = r.surface.as_ref().unwrap();
            let t = &r.targets["screen"].pix;
            let (mut both, mut bare) = (0, 0);
            for i in 0..t.len() {
                match (t[i] != 50, s.normals[i] != [0; 4]) {
                    (true, true) => both += 1,
                    (true, false) => bare += 1,
                    _ => {}
                }
            }
            assert!(both > 1500 && bare == 0, "{l}: {both} with a shape, {bare} without");
        }
    }

    /// Items of every path, each kept picture drawn again.
    fn all_kinds() -> Vec<String> {
        let mut v = Vec::new();
        let tank = "base,3,0,0,0,0,0,0 turret,1,0,3000,0,0,0,0";
        for (i, draw_as) in ["z", "sz", "saz", "slz", "-", "s", "m", "hz"].iter().enumerate() {
            for (j, (build, cloak)) in [(0.0, 0), (0.0, 1), (0.6, 0), (0.05, 0)].iter().enumerate() {
                for cache in ["n", "k"] {
                    let at = [40 + 60 * i as i32, 20 * j as i32, 60 + 90 * j as i32 + if cache == "k" { 20 } else { 0 }];
                    v.push(line("tank", at, [500, 7000 * i as i32, 300], *build, *cloak, &format!("{}", 1 + i * 4 + j), cache, draw_as, tank));
                }
            }
        }
        v.push(line("tank", [400, 0, 300], [0; 3], 0.0, 0, "90", "-", "-", tank));
        v
    }

    #[test]
    fn the_shape_changes_no_pixel_and_can_come_later() {
        let (mut with, mut without) = (renderer(true), renderer(false));
        let mut late = renderer(false);
        for (n, l) in all_kinds().iter().enumerate() {
            if n == 33 {
                late.surface = Some(Surface::default());
                late.begin_surface();
            }
            for r in [&mut with, &mut without, &mut late] {
                draw(r, l, &[]);
            }
            assert!(with.targets["screen"].pix == without.targets["screen"].pix, "{l}");
            assert!(late.targets["screen"].pix == without.targets["screen"].pix, "{l}");
        }
        // a picture that was kept without a shape has the one it would have had
        let again = line("box", [300, 10, 200], [0, 5000, 0], 0.0, 0, "99", "n", "sz", BASE);
        for r in [&mut with, &mut without] {
            draw(r, &again, &[]);
        }
        without.surface = Some(Surface::default());
        for r in [&mut with, &mut without] {
            r.begin_surface();
            draw(r, &again.replace(" 99 n ", " 99 k "), &[]);
        }
        let of = |r: &Renderer| r.surface.as_ref().map(|s| (s.normals.clone(), s.heights.clone()));
        assert!(of(&with).unwrap().0 == of(&without).unwrap().0);
        assert!(check(&without, [300, 10, 200], [0, 5000, 0], 3.5) > 2000);
    }

    #[test]
    fn without_flat_shadows_only_the_shadows_are_missing() {
        for draw_as in ["z", "sz"] {
            let l = line("box", [200, 60, 200], [0, 5000, 0], 0.0, 0, "1", "n", draw_as, BASE);
            let (mut on, mut off, mut none) = (renderer(true), renderer(true), renderer(true));
            off.flat_shadows = false;
            for r in [&mut on, &mut off, &mut none] {
                r.item(&["fill", "screen", "0", "0", "640", "480", "200"]);
            }
            for r in [&mut on, &mut off] {
                draw(r, &l, &[]);
            }
            draw(&mut none, &l.replace(&format!(" {draw_as} base"), &format!(" {draw_as}n base")), &[]);
            assert!(on.targets["screen"].pix != off.targets["screen"].pix);
            assert!(off.targets["screen"].pix == none.targets["screen"].pix);
            // drawn again when they are back
            off.flat_shadows = true;
            for r in [&mut on, &mut off] {
                r.item(&["fill", "screen", "0", "0", "640", "480", "200"]);
                draw(r, &l.replace(" 1 n ", " 1 k "), &[]);
            }
            assert!(on.targets["screen"].pix == off.targets["screen"].pix);
        }
    }

    #[test]
    fn round_parts_are_smooth_and_edges_stay() {
        // an eight-sided barrel along z, with its ends
        let ring = |z: i32| (0..8).map(move |i| {
            let a = i as f64 * std::f64::consts::PI / 4.0;
            [(a.cos() * 10.0 * F as f64) as i32, (a.sin() * 10.0 * F as f64) as i32, z * F]
        });
        let v: Vec<[i32; 3]> = ring(-20).chain(ring(20)).collect();
        let mut f: Vec<(i32, Vec<u16>)> = (0..8u16).map(|i| (1, vec![i, (i + 1) % 8, 8 + (i + 1) % 8, 8 + i])).collect();
        f.push((1, (0..8).collect()));
        f.push((1, (8..16).rev().collect()));
        let m = Model::made(vec![("barrel", [0; 3], v.clone(), f.clone(), None)]);
        let n = &corner_normals(&m)[0];
        for (face, (_, idx)) in f.iter().enumerate() {
            for (k, &i) in idx.iter().enumerate() {
                let c = v[i as usize].map(|c| c as f32 / F as f32);
                let want = if face < 8 { [c[0] / 10.0, c[1] / 10.0, 0.0] } else { [0.0, 0.0, c[2].signum()] };
                assert!(dot(n[face][k], want).abs() > 0.99, "{face} {k}: {:?} for {want:?}", n[face][k]);
            }
        }
    }
}
