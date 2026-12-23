//! The 3D items at `Renderer::detail` times the frame's detail in each direction: the same rules as at the frame's own
//! (specs/host-display.md, "Drawing a `model` item"), with the vertices, the textures and the depths at the finer step and without the
//! doubled pictures. Where a model's origin falls is still a whole pixel of the frame, so that it does not slide on the ground.

use super::*;
use crate::formats::Piece;
use crate::stamps::{Cell, Stamp};
use crate::surface::Surface;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

static NOTHING: Posed = Posed { verts: Vec::new(), order: Vec::new(), turns: Vec::new() };

/// A picture that nothing was drawn on is this deep.
const FAR: i16 = i16::MIN;
/// Faces that lie this close to each other (sixteenths of a pixel of height) are drawn in their order.
const SAME: i32 = 3;

/// A picture of a model in fine pixels, its key 1. Depths are heights over the model's origin in sixteenths of a pixel of the frame.
#[derive(Default)]
pub struct Pic {
    w: i32,
    h: i32,
    xo: i32,
    yo: i32,
    c: Vec<u8>,
    d: Vec<i16>,
    /// Normals, or empty.
    n: Vec<[i8; 4]>,
}

impl Pic {
    fn new(r: (i32, i32, i32, i32), normals: bool) -> Pic {
        let (w, h) = (r.2 - r.0, r.3 - r.1);
        if w <= 0 || h <= 0 || w as i64 * h as i64 > 1 << 26 {
            return Pic::default();
        }
        let n = (w * h) as usize;
        Pic { w, h, xo: -r.0, yo: -r.1, c: vec![1; n], d: vec![FAR; n], n: if normals { vec![[0; 4]; n] } else { Vec::new() } }
    }

    fn bytes(&self) -> usize {
        self.c.len() + 2 * self.d.len() + 4 * self.n.len()
    }

    fn rect(&self) -> (i32, i32, i32, i32) {
        (-self.xo, -self.yo, self.w - self.xo, self.h - self.yo)
    }

    /// Puts another picture on this one, which holds it whole.
    fn lay(&mut self, of: &Pic) {
        let (dx, dy, n) = (self.xo - of.xo, self.yo - of.yo, of.w as usize);
        for y in 0..of.h {
            let (from, to) = ((y * of.w) as usize, ((y + dy) * self.w + dx) as usize);
            self.c[to..to + n].copy_from_slice(&of.c[from..from + n]);
            self.d[to..to + n].copy_from_slice(&of.d[from..from + n]);
            if !self.n.is_empty() && !of.n.is_empty() {
                self.n[to..to + n].copy_from_slice(&of.n[from..from + n]);
            }
        }
    }

    /// Draws another picture, moved by `off` (fine pixels, and sixteenths of height), where it is nearer or `deep` is false.
    fn merge(&mut self, of: &Pic, off: (i32, i32, i32), deep: bool) {
        for y in 0..of.h {
            for x in 0..of.w {
                let from = (y * of.w + x) as usize;
                let (tx, ty) = (x - of.xo + off.0 + self.xo, y - of.yo + off.1 + self.yo);
                if of.c[from] == 1 || tx < 0 || ty < 0 || tx >= self.w || ty >= self.h {
                    continue;
                }
                let (to, z) = ((ty * self.w + tx) as usize, of.d[from] as i32 + off.2);
                if !deep || z + SAME >= self.d[to] as i32 {
                    (self.c[to], self.d[to]) = (of.c[from], z as i16);
                    if let (Some(n), Some(of)) = (self.n.get_mut(to), of.n.get(from)) {
                        *n = *of;
                    }
                }
            }
        }
    }
}

/// A carried unit: its item, pose, model, place from its carrier and mark.
type Carried = (MItem, Posed, Rc<Model>, (i32, i32, i32), u8);

/// The kept picture of a unit. Units in the same pose have the same one (`Pool`).
#[derive(Clone)]
pub struct FineKept {
    pic: Arc<Pic>,
    /// Made with a depth plane.
    deep: bool,
    shadow: Option<Arc<Pic>>,
    /// `look` of the item that it was made for; 0 is none's.
    look: u64,
    parts: Parts,
}

/// What a picture of the same unit in its next pose can take over.
#[derive(Clone, Default)]
struct Parts {
    /// For each piece, its place, turn and paint as a number; 0 when the picture is without it.
    marks: Vec<u64>,
    still: Option<Arc<Still>>,
}

/// The pieces of a unit that did not move from one pose to the next, drawn alone.
struct Still {
    /// As `Parts::marks`, with 0 for the pieces that are not on it.
    marks: Vec<u64>,
    pic: Pic,
}

/// The pictures of the poses seen lately, by `look`.
#[derive(Default)]
pub struct Pool {
    of: HashMap<u64, (FineKept, u32)>,
    frame: u32,
    bytes: usize,
}

/// The pool gives up what was not drawn lately when it holds more than this.
const MOST_BYTES: usize = 160 << 20;

impl Pool {
    pub fn clear(&mut self) {
        *self = Pool::default();
    }

    pub fn next_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        if self.bytes <= MOST_BYTES {
            return;
        }
        let now = self.frame;
        let mut old: Vec<(u32, u64)> = self.of.iter().map(|(look, (_, seen))| (now.wrapping_sub(*seen), *look)).filter(|o| o.0 > 1).collect();
        old.sort_unstable_by(|a, b| b.cmp(a));
        let mut gone = Vec::new();
        for (_, look) in old {
            if self.bytes <= MOST_BYTES / 8 * 7 {
                break;
            }
            if let Some((f, _)) = self.of.remove(&look) {
                self.bytes -= f.bytes().min(self.bytes);
                gone.push(f);
            }
        }
        // giving the memory back takes longer than a frame has
        if !gone.is_empty() {
            let _ = std::thread::Builder::new().spawn(move || drop(gone));
        }
    }

    fn get(&mut self, look: u64) -> Option<FineKept> {
        let (f, seen) = self.of.get_mut(&look)?;
        *seen = self.frame;
        Some(f.clone())
    }

    fn put(&mut self, f: &FineKept) {
        self.bytes += f.bytes();
        if let Some((was, _)) = self.of.insert(f.look, (f.clone(), self.frame)) {
            self.bytes -= was.bytes().min(self.bytes);
        }
    }
}

impl FineKept {
    fn bytes(&self) -> usize {
        self.pic.bytes() + self.shadow.as_ref().map_or(0, |s| s.bytes()) + self.parts.still.as_ref().map_or(0, |s| s.pic.bytes()) + 512
    }
}

/// A model's faces, each with all that a picture of it needs.
pub struct Table {
    /// The names of the textures.
    tex: Vec<String>,
    pieces: Vec<Vec<Face>>,
}

/// The names of a model's textures; makes all that is made once of a model.
pub fn textures_of(m: &Model) -> &[String] {
    &table(m).tex
}

/// No texture.
const PLAIN: u16 = u16::MAX;

struct Face {
    /// How many corners it has: 3 or 4, or 0 for a face of another kind, which is read from the piece.
    n: u8,
    colour: u8,
    /// The texture's place in `Table::tex`, or `PLAIN`.
    tex: u16,
    idx: [u16; 4],
    /// The place in the piece's list.
    prim: u32,
    /// The corners have the same normal.
    even: bool,
    normals: [[f32; 3]; 4],
}

fn table(m: &Model) -> &Table {
    m.table.get_or_init(|| {
        let mut tex: Vec<String> = Vec::new();
        let normals = m.normals.get_or_init(|| surface::corner_normals(m));
        let pieces = m.pieces.iter().zip(normals).map(|(p, normals)| {
            let faces = p.prims.iter().enumerate().skip((p.selection != -1) as usize);
            faces
                .filter(|(_, f)| f.idx.len() > 2)
                .map(|(pn, f)| {
                    let n = f.idx.len();
                    let plain = n <= 4 && f.idx.iter().all(|&i| (i as usize) < p.verts.len());
                    let of = |i: usize| normals[pn].get(i).copied().unwrap_or_default();
                    let name = f.tex.as_ref().map(|name| {
                        tex.iter().position(|t| t == name).unwrap_or_else(|| {
                            tex.push(name.clone());
                            tex.len() - 1
                        })
                    });
                    Face {
                        n: if plain { n as u8 } else { 0 },
                        colour: f.colour as u8,
                        tex: name.map_or(PLAIN, |i| i.min(PLAIN as usize - 1) as u16),
                        idx: std::array::from_fn(|i| f.idx.get(i).copied().unwrap_or(0)),
                        prim: pn as u32,
                        even: (1..n).all(|i| of(i) == of(0)),
                        normals: std::array::from_fn(of),
                    }
                })
                .collect()
        });
        let pieces = pieces.collect();
        Table { tex, pieces }
    })
}

/// How a face is painted.
#[derive(Clone, Copy)]
pub(super) enum Paint<'a> {
    Flat(u8),
    Shaded(u8),
    Tex(&'a Picture),
    LitTex(&'a Picture),
}

/// All that the threads which make pictures read: of the model, its pose and the paint of its textures.
struct Work<'a> {
    pieces: &'a [Piece],
    table: &'a Table,
    normals: &'a surface::Normals,
    /// For each texture: how it is painted, or that its faces are not drawn.
    paints: Vec<Option<Paint<'a>>>,
    shade: &'a [u8],
    k: i32,
}

/// How an item has its faces drawn.
#[derive(Clone, Copy)]
struct How {
    light: Option<[f32; 3]>,
    /// Whether nearer faces stay.
    deep: bool,
    /// Moves the faces, in fine pixels and sixteenths of height.
    off: (i32, i32, i32),
}

impl How {
    fn of(it: &MItem, deep: bool) -> How {
        How { light: (it.has('s') && !it.has('l')).then_some(it.light), deep, off: (0, 0, 0) }
    }
}

/// All that the kept picture of an item and its shadow depend on, as a number.
fn look(it: &MItem, deep: bool, shape: bool) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&it.model, it.a, it.colour, it.build.to_bits() != 0, it.light.map(f32::to_bits), it.has('s'), it.has('l'), deep, shape).hash(&mut h);
    for p in &it.pieces {
        (&p.name, p.flags, p.t, p.m).hash(&mut h);
    }
    h.finish().max(1)
}

/// `Parts::marks` of an item.
fn marks(all: &[Piece], it: &MItem, how: &How, shape: bool) -> Vec<u64> {
    use std::hash::{Hash, Hasher};
    let of = |h: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| {
        let mut s = std::collections::hash_map::DefaultHasher::new();
        h(&mut s);
        s.finish().max(1)
    };
    let root = of(&|h| (&it.model, it.a, it.colour, how.light.map(|l| l.map(f32::to_bits)), how.deep, shape).hash(h));
    let mut fields: Vec<Option<&PField>> = vec![None; all.len()];
    for f in &it.pieces {
        if let Some(i) = all.iter().position(|p| p.name.eq_ignore_ascii_case(&f.name)) {
            fields[i].get_or_insert(f);
        }
    }
    let mut at: Vec<u64> = Vec::with_capacity(all.len());
    for (p, f) in all.iter().zip(&fields) {
        let above = p.parent.map_or(root, |q| at[q]);
        at.push(of(&|h| (above, f.map(|f| (f.t, f.m, f.flags & 4))).hash(h)));
    }
    let build = it.build.to_bits() != 0;
    let drawn = |f: &Option<&PField>| f.is_some_and(|f| f.flags & 1 != 0 && (build || f.flags & 2 != 0));
    at.iter().zip(&fields).map(|(m, f)| if drawn(f) { *m } else { 0 }).collect()
}

/// `pose`, with each corner turned once and not once for each piece above its own, which gives the same to a small part of a pixel.
pub(super) fn pose_fast(all: &[Piece], it: &MItem, shape: bool) -> Posed {
    pose_but(all, it, shape, |_| false)
}

/// `pose_fast`, without the corners of the pieces for which `no` is true.
fn pose_but(all: &[Piece], it: &MItem, shape: bool, no: impl Fn(usize) -> bool) -> Posed {
    let n = all.len();
    let mut fields: Vec<Option<&PField>> = vec![None; n];
    let mut order = Vec::with_capacity(it.pieces.len());
    for f in &it.pieces {
        if let Some(i) = all.iter().position(|p| p.name.eq_ignore_ascii_case(&f.name)) {
            fields[i].get_or_insert(f);
            order.push(PI { mi: i, flags: f.flags });
        }
    }
    order.reverse();
    let mut turns: Vec<surface::Turn> = Vec::with_capacity(n);
    let mut moves: Vec<[f32; 3]> = Vec::with_capacity(n);
    let mut verts = Vec::with_capacity(n);
    for (i, p) in all.iter().enumerate() {
        let (t, by) = fields[i].map_or(([0; 3], [0; 3]), |f| (f.t, f.m));
        let mut a = [t[2], t[1], t[0]];
        if p.parent.is_none() {
            a = std::array::from_fn(|k| a[k].wrapping_add(it.a[k]) as i16 as i32);
        }
        let step: [f32; 3] = std::array::from_fn(|k| by[k].wrapping_add(p.offset[k]) as f32);
        // a piece comes after its parent; the siblings of the root are not stepped
        let (turn, mv) = match p.parent {
            None if i != 0 => (surface::NO_TURN, [0.0; 3]),
            None => (surface::turn(&trig(a)), step),
            Some(q) => {
                let of = surface::apply(&turns[q], step);
                (surface::compose(&turns[q], &surface::turn(&trig(a))), std::array::from_fn(|k| of[k] + moves[q][k]))
            }
        };
        let of = |v: &[i32; 3]| {
            let v = surface::apply(&turn, v.map(|c| c as f32));
            std::array::from_fn(|k| (v[k] + mv[k]) as i32)
        };
        verts.push(if no(i) { Vec::new() } else { p.verts.iter().map(of).collect() });
        turns.push(turn);
        moves.push(mv);
    }
    if !shape {
        turns.clear();
    }
    Posed { verts, order, turns }
}

fn join(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
}

/// A posed vertex in fine pixels from the model's origin, and its height in sixteenths of a pixel.
#[inline]
fn point(k: i32, v: &[i32; 3]) -> (i32, i32, i32) {
    let of = |v: i32| ((v as i64 * k as i64) >> 16) as i32;
    (of(v[0]), of(v[2].wrapping_neg()) - (of(v[1]) >> 1), (v[1] >> 12).clamp(-16000, 16000))
}

fn extent(k: i32, ps: &Posed, f: impl Fn((i32, i32, i32)) -> (i32, i32)) -> (i32, i32, i32, i32) {
    let mut r = (0, 0, 0, 0);
    for v in ps.order.iter().filter(|p| p.visible()).flat_map(|p| &ps.verts[p.mi]) {
        let (x, y) = f(point(k, v));
        r = join(r, (x, y, x, y));
    }
    (r.0 - 2, r.1 - 2, r.2 + 2, r.3 + 2)
}

/// The pixel of a flying piece's face from the interpolated texture place and shade row.
#[inline]
fn texel(mode: &Paint, shade: &[u8], s: i32, u: i32, v: i32) -> u8 {
    let of = |t: &Picture| {
        let i = tex_index(t.w, u, v);
        if i >= 0 { t.pix.get(i as usize).copied().unwrap_or(0) } else { 0 }
    };
    match mode {
        Paint::Flat(c) => *c,
        Paint::Shaded(c) => shade[(((s >> 16) << 8) + *c as i32) as usize & 8191],
        Paint::Tex(t) => of(t),
        Paint::LitTex(t) => shade[(of(t) as i32 + (s >> 16) * 256) as usize & 8191],
    }
}

/// The corner of the texture of a face's corner.
fn tex_corner(mode: &Paint, i: usize) -> (i32, i32) {
    match mode {
        Paint::Tex(t) | Paint::LitTex(t) => ([0, t.w - 1, t.w - 1, 0][i & 3], [0, 0, t.h - 1, t.h - 1][i & 3]),
        _ => (0, 0),
    }
}

/// Whether a face surely draws nothing: it has no width or no height, or every one of its corners turns the way of a face that is
/// seen from behind.
pub(super) fn behind(at: &[(i32, i32, i32)]) -> bool {
    let n = at.len();
    if n < 3 || at.iter().all(|p| p.0 == at[0].0) || at.iter().all(|p| p.1 == at[0].1) {
        return true;
    }
    (0..n).all(|i| {
        let (a, b, c) = (at[i], at[if i + 1 < n { i + 1 } else { i + 1 - n }], at[if i + 2 < n { i + 2 } else { i + 2 - n }]);
        (b.0 - a.0) as i64 * ((c.1 - b.1) as i64) < (b.1 - a.1) as i64 * ((c.0 - b.0) as i64)
    })
}

/// Faces of up to this many rows and columns are filled by `fill_small`, and those whose values are even up to `EVEN`.
const SMALL: i32 = 16;
const EVEN: i32 = 64;

/// `(x << 16) / y` for the small sides, by y and x + SMALL.
static STEPS: [[i32; 2 * SMALL as usize + 1]; SMALL as usize + 1] = {
    let mut t = [[0; 2 * SMALL as usize + 1]; SMALL as usize + 1];
    let mut y = 1;
    while y <= SMALL as usize {
        let mut x = 0;
        while x <= 2 * SMALL as usize {
            t[y][x] = ((x as i32 - SMALL) << 16) / y as i32;
            x += 1;
        }
        y += 1;
    }
    t
};

/// The columns where a side of the face starts or ends each row, from its top corner to its lowest: as `raster::walk_side`.
fn side(fv: &[FV], top: usize, low: usize, back: bool, rows: &mut [i32]) -> usize {
    let n = fv.len();
    let (mut i, mut row) = (top, 0);
    while i != low {
        let j = if back { if i == 0 { n - 1 } else { i - 1 } } else if i + 1 == n { 0 } else { i + 1 };
        let (p, q) = (&fv[i], &fv[j]);
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        if dy > 0 {
            let step = match STEPS.get(dy as usize).and_then(|s| s.get((dx + SMALL) as usize)) {
                Some(s) => *s,
                None => (dx << 16) / dy,
            };
            let mut x = (p.x << 16) + 0xFFFF;
            for _ in 0..dy {
                let Some(r) = rows.get_mut(row) else { return row };
                *r = x >> 16;
                x += step;
                row += 1;
            }
        }
        i = j;
    }
    row
}

/// As `fill_any`, for a small face, or a larger one over which its values are even: the same pixels, with the values taken as even
/// over the whole face, which saves the divisions for each of its sides and rows. False: the face is another.
fn fill_small<const N: usize>(pic: &mut Pic, fv: &[FV], mode: &Paint, shade: &[u8], deep: bool) -> bool {
    let n = fv.len();
    if n != 3 && n != 4 {
        return false;
    }
    let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
    let (mut top, mut low) = (0, 0);
    for (i, v) in fv.iter().enumerate() {
        (x0, x1) = (x0.min(v.x), x1.max(v.x));
        if v.y < y0 {
            (y0, top) = (v.y, i);
        }
        if v.y > y1 {
            (y1, low) = (v.y, i);
        }
    }
    if x0 < 0 || y0 < 0 || x1 >= pic.w || y1 >= pic.h {
        return false;
    }
    if x1 - x0 > SMALL || y1 - y0 > SMALL {
        // a triangle, or a quadrangle with sides that are as good as parallel
        let even = |of: fn(&FV) -> i32| (of(&fv[0]) - of(&fv[1]) + of(&fv[2]) - of(&fv[3])).abs() <= 1;
        if x1 - x0 > EVEN || y1 - y0 > EVEN || n == 4 && !(even(|v| v.x) && even(|v| v.y)) {
            return false;
        }
    }
    if y1 - y0 <= SMALL {
        fill_even::<N, { SMALL as usize }>(pic, fv, (top, low), mode, shade, deep)
    } else {
        fill_even::<N, { EVEN as usize }>(pic, fv, (top, low), mode, shade, deep)
    }
}

/// `fill_small` for up to `R` rows.
fn fill_even<const N: usize, const R: usize>(pic: &mut Pic, fv: &[FV], (top, low): (usize, usize), mode: &Paint, shade: &[u8], deep: bool) -> bool {
    let (n, y0, y1) = (fv.len(), fv[top].y, fv[low].y);
    // two ways over the face: a quadrangle's diagonals, or two sides
    let (a, b, c, d) = if n == 4 { (0, 2, 1, 3) } else { (0, n / 3, 0, 2 * n / 3) };
    let way = |p: usize, q: usize| ((fv[q].x - fv[p].x) as f32, (fv[q].y - fv[p].y) as f32);
    let ((ux, uy), (vx, vy)) = (way(a, b), way(c, d));
    let det = ux * vy - uy * vx;
    if det.abs() < 0.5 {
        return false;
    }
    let (mut left, mut right) = ([0i32; R], [0i32; R]);
    let rows = (y1 - y0) as usize;
    let rows = side(fv, top, low, true, &mut left[..rows]).min(side(fv, top, low, false, &mut right[..rows]));
    if (0..rows).all(|r| right[r] <= left[r]) {
        return true;
    }

    let mut all = [[0f32; N]; 4];
    for (i, of) in all.iter_mut().enumerate().take(n) {
        *of = corner(fv, mode, i);
    }
    let (mut least, mut most, mut mid) = (all[0], all[0], all[0]);
    for of in &all[1..n] {
        for k in 0..N {
            least[k] = least[k].min(of[k]);
            most[k] = most[k].max(of[k]);
            mid[k] += of[k];
        }
    }
    let (one, part) = (1.0 / det, PARTS[n]);
    let (mut dx, mut dy) = ([0f32; N], [0f32; N]);
    for k in 0..N {
        let (u, v) = (all[b][k] - all[a][k], all[d][k] - all[c][k]);
        dx[k] = (u * vy - v * uy) * one;
        dy[k] = (v * ux - u * vx) * one;
        mid[k] *= part;
    }
    let (mx, my) = fv.iter().fold((0, 0), |s, v| (s.0 + v.x, s.1 + v.y));
    let (mx, my) = (mx as f32 * part, my as f32 * part);
    for r in 0..rows {
        let (l, end) = (left[r], right[r]);
        if end <= l {
            continue;
        }
        let y = y0 + r as i32;
        let (ox, oy) = (l as f32 - mx, y as f32 - my);
        let at = std::array::from_fn(|k| mid[k] + ox * dx[k] + oy * dy[k]);
        row(pic, y, (l, end), at, &dx, (&least, &most), mode, shade, deep);
    }
    true
}

/// A row of a face, from column `l` up to `end`: the values are `at` at first and grow by `dx`, but stay from `least` to `most`.
#[inline(always)]
fn row<const N: usize>(pic: &mut Pic, y: i32, (l, end): (i32, i32), mut at: [f32; N], dx: &[f32; N], (least, most): (&[f32; N], &[f32; N]), mode: &Paint, shade: &[u8], deep: bool) {
    let texel = |t: &Picture, a: &[f32; N]| t.pix.get((a[3] as i32 * t.w + a[2] as i32) as usize).copied().unwrap_or(0);
    let lit = |a: &[f32; N], c: u8| shade.get(((a[1] as i32) << 8) as usize + c as usize).copied().unwrap_or(0);
    let (from, to) = ((y * pic.w + l) as usize, (y * pic.w + end) as usize);
    let (cs, ds) = (&mut pic.c[from..to], &mut pic.d[from..to]);
    let mut ns = if N == 8 { pic.n[from..to].iter_mut() } else { [].iter_mut() };
    for (c, d) in cs.iter_mut().zip(ds) {
        let mut a = [0f32; N];
        for k in 0..N {
            a[k] = at[k].max(least[k]).min(most[k]);
            at[k] += dx[k];
        }
        let (z, n) = (a[0] as i32, ns.next());
        if !deep || z + SAME >= *d as i32 {
            *d = z as i16;
            *c = match mode {
                Paint::Flat(c) => *c,
                Paint::Shaded(c) => lit(&a, *c),
                Paint::Tex(t) => texel(t, &a),
                Paint::LitTex(t) => lit(&a, texel(t, &a)),
            };
            if let Some(n) = n {
                let of = |v: f32| (v * (1.0 / 64.0)) as i8;
                *n = [of(a[4]), of(a[5]), of(a[6]), 0];
            }
        }
    }
}

/// The values at the start or the end of each row, as `side` goes.
fn side_values<const N: usize>(fv: &[FV], all: &[[f32; N]; 8], top: usize, low: usize, back: bool, rows: &mut [[f32; N]]) {
    let n = fv.len();
    let (mut i, mut row) = (top, 0);
    while i != low {
        let j = if back { if i == 0 { n - 1 } else { i - 1 } } else if i + 1 == n { 0 } else { i + 1 };
        let dy = fv[j].y - fv[i].y;
        if dy > 0 {
            let part = 1.0 / dy as f32;
            let step: [f32; N] = std::array::from_fn(|k| (all[j][k] - all[i][k]) * part);
            let mut at = all[i];
            for _ in 0..dy {
                let Some(r) = rows.get_mut(row) else { return };
                *r = at;
                for k in 0..N {
                    at[k] += step[k];
                }
                row += 1;
            }
        }
        i = j;
    }
}

/// As `fill_any`, for a face of up to `EVEN` rows that is inside the picture.
fn fill_rows<const N: usize>(pic: &mut Pic, fv: &[FV], mode: &Paint, shade: &[u8], deep: bool) -> bool {
    let n = fv.len();
    if !(3..=8).contains(&n) {
        return false;
    }
    let (mut top, mut low) = (0, 0);
    for (i, v) in fv.iter().enumerate() {
        if v.x < 0 || v.x >= pic.w {
            return false;
        }
        top = if v.y < fv[top].y { i } else { top };
        low = if v.y > fv[low].y { i } else { low };
    }
    let (y0, y1) = (fv[top].y, fv[low].y);
    if y0 < 0 || y1 >= pic.h || y1 - y0 > EVEN {
        return false;
    }
    if y1 - y0 <= SMALL {
        fill_sides::<N, { SMALL as usize }>(pic, fv, (top, low), mode, shade, deep);
    } else {
        fill_sides::<N, { EVEN as usize }>(pic, fv, (top, low), mode, shade, deep);
    }
    true
}

/// `fill_rows` for up to `R` rows.
fn fill_sides<const N: usize, const R: usize>(pic: &mut Pic, fv: &[FV], (top, low): (usize, usize), mode: &Paint, shade: &[u8], deep: bool) {
    let (n, y0, y1) = (fv.len(), fv[top].y, fv[low].y);
    let (mut left, mut right) = ([0i32; R], [0i32; R]);
    let rows = (y1 - y0) as usize;
    let rows = side(fv, top, low, true, &mut left[..rows]).min(side(fv, top, low, false, &mut right[..rows]));
    let mut all = [[0f32; N]; 8];
    for (i, of) in all.iter_mut().enumerate().take(n) {
        *of = corner(fv, mode, i);
    }
    let (mut least, mut most) = (all[0], all[0]);
    for of in &all[1..n] {
        for k in 0..N {
            least[k] = least[k].min(of[k]);
            most[k] = most[k].max(of[k]);
        }
    }
    let (mut from, mut to) = ([[0f32; N]; R], [[0f32; N]; R]);
    side_values(fv, &all, top, low, true, &mut from[..rows]);
    side_values(fv, &all, top, low, false, &mut to[..rows]);
    for r in 0..rows {
        let (l, end) = (left[r], right[r]);
        if end > l {
            let part = 1.0 / (end - l) as f32;
            let dx = std::array::from_fn(|k| (to[r][k] - from[r][k]) * part);
            row(pic, y0 + r as i32, (l, end), from[r], &dx, (&least, &most), mode, shade, deep);
        }
    }
}

/// The values of a corner of a face.
fn corner<const N: usize>(fv: &[FV], mode: &Paint, i: usize) -> [f32; N] {
    let (v, t) = (&fv[i], tex_corner(mode, i));
    let all = [v.z, v.s, t.0, t.1, v.n[0], v.n[1], v.n[2], 0];
    std::array::from_fn(|k| all[k] as f32)
}

/// `1 / n`.
const PARTS: [f32; 9] = [1.0, 1.0, 0.5, 1.0 / 3.0, 0.25, 0.2, 1.0 / 6.0, 1.0 / 7.0, 0.125];

fn fill<const N: usize>(pic: &mut Pic, fv: &[FV], mode: &Paint, shade: &[u8], deep: bool) {
    if !fill_small::<N>(pic, fv, mode, shade, deep) && !fill_rows::<N>(pic, fv, mode, shade, deep) {
        fill_any::<N>(pic, fv, mode, shade, deep);
    }
}

fn fill_any<const N: usize>(pic: &mut Pic, fv: &[FV], mode: &Paint, shade: &[u8], deep: bool) {
    // one loop for each mode, as each pixel would ask again
    let of = |t: &Picture, u: i32, v: i32| t.pix.get(tex_index(t.w, u, v) as usize).copied().unwrap_or(0);
    let (w, h) = (pic.w, pic.h);
    let ev: Vec<EV<N>> = fv
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let (tu, tv) = tex_corner(mode, i);
            let all = [v.z, v.s, tu, tv, v.n[0], v.n[1], v.n[2], 0];
            EV { x: v.x, y: v.y, a: std::array::from_fn(|k| all[k]) }
        })
        .collect();
    match mode {
        Paint::Flat(c) => fill_with(pic, &ev, (w, h), deep, |_, _, _| *c),
        Paint::Shaded(c) => fill_with(pic, &ev, (w, h), deep, |s, _, _| shade[(((s >> 16) << 8) + *c as i32) as usize & 8191]),
        Paint::Tex(t) => fill_with(pic, &ev, (w, h), deep, |_, u, v| of(t, u, v)),
        Paint::LitTex(t) => fill_with(pic, &ev, (w, h), deep, |s, u, v| shade[(of(t, u, v) as i32 + (s >> 16) * 256) as usize & 8191]),
    }
}

#[inline]
fn fill_with<const N: usize>(pic: &mut Pic, ev: &[EV<N>], (w, h): (i32, i32), deep: bool, colour: impl Fn(i32, i32, i32) -> u8) {
    let (c, d, n) = (&mut pic.c[..], &mut pic.d[..], &mut pic.n[..]);
    fill_spans_x(ev, &Clip { l: 0, t: 0, r: w - 1, b: h - 1 }, 0, w, |x, y, a| {
        let i = (y * w + x) as usize;
        let z = a[0] >> 16;
        if !deep || z + SAME >= d[i] as i32 {
            d[i] = z as i16;
            c[i] = colour(a[1], a[2], a[3]);
            if N == 8 {
                n[i] = surface::from_fill([a[4], a[5], a[6]]);
            }
        }
    });
}

/// Which faces of an item go into a picture, and how.
struct Faces<'a> {
    m: &'a Model,
    ps: &'a Posed,
    colour: i32,
    /// The light, for the shaded faces of structures.
    light: Option<[f32; 3]>,
    /// Animated textures show the clock's frame.
    live: bool,
    /// Whether nearer faces stay.
    deep: bool,
    /// Moves the faces, in fine pixels and sixteenths of height.
    off: (i32, i32, i32),
}

/// A turned normal as `surface::to_fill` gives it.
type Turned = dyn Fn(&surface::Turn, [f32; 3]) -> [i32; 3];

/// `prepare` uses at most this many threads.
const MOST_THREADS: usize = 10;

impl Work<'_> {
    /// The kept picture of an item in a pose.
    fn kept(&self, how: &How, ps: &Posed, it: &MItem) -> Pic {
        let mut pic = Pic::new(extent(self.k, ps, |p| (p.0, p.1)), !ps.turns.is_empty());
        let build = it.build.to_bits() != 0;
        self.faces(how, &mut pic, ps, |p| p.visible() && (build || p.kept()));
        pic
    }

    /// The kept picture of an item, with what its unit's last one has of it.
    fn next(&self, how: &How, it: &MItem, shape: bool, last: Option<&Parts>) -> (Pic, Parts) {
        let marks = marks(self.pieces, it, how, shape);
        let size = |has: &dyn Fn(usize) -> bool| (0..marks.len()).filter(|&i| has(i)).map(|i| self.table.pieces[i].len()).sum::<usize>();
        let last = last.filter(|l| how.deep && l.marks.len() == marks.len());
        let same = last.map_or(0, |l| size(&|i| marks[i] != 0 && l.marks[i] == marks[i]));
        // few faces stayed: all are drawn
        let Some(last) = last.filter(|_| same * 4 > size(&|i| marks[i] != 0)) else {
            return (self.kept(how, &pose_fast(self.pieces, it, shape), it), Parts { marks, still: None });
        };
        let good = |s: &Still| s.marks.iter().zip(&marks).all(|(s, m)| *s == 0 || s == m) && size(&|i| s.marks[i] != 0) * 4 >= same * 3;
        let still = last.still.clone().filter(|s| good(s)).unwrap_or_else(|| {
            let of: Vec<u64> = marks.iter().zip(&last.marks).map(|(m, l)| if m == l { *m } else { 0 }).collect();
            let mut ps = pose_but(self.pieces, it, shape, |i| of[i] == 0);
            ps.order.retain(|p| of[p.mi] != 0);
            let pic = self.kept(how, &ps, it);
            Arc::new(Still { marks: of, pic })
        });
        let ps = pose_but(self.pieces, it, shape, |i| still.marks[i] != 0);
        let r = join(extent(self.k, &ps, |p| (p.0, p.1)), still.pic.rect());
        let mut pic = Pic::new(r, shape);
        if !pic.c.is_empty() && !still.pic.c.is_empty() {
            pic.lay(&still.pic);
        }
        self.faces(how, &mut pic, &ps, |p| marks[p.mi] != 0 && still.marks[p.mi] == 0);
        (pic, Parts { marks, still: Some(still) })
    }

    fn faces(&self, how: &How, pic: &mut Pic, ps: &Posed, sel: impl Fn(&PI) -> bool) {
        if pic.c.is_empty() {
            return;
        }
        let (ox, oy, oz) = (pic.xo + how.off.0, pic.yo + how.off.1, how.off.2);
        let mut points: Vec<(i32, i32, i32)> = Vec::new();
        let to = |t: &surface::Turn, n: [f32; 3]| {
            let n = surface::apply(t, n);
            [(n[0] * 8128.0) as i32, (n[1] * 8128.0) as i32, (n[2] * -8128.0) as i32]
        };
        for pi in ps.order.iter().filter(|p| sel(p)) {
            let piece = &self.pieces[pi.mi];
            let rows = how.light.map(|l| shade_of(piece, &ps.verts[pi.mi], pi.flags, l)).unwrap_or_default();
            points.clear();
            points.extend(ps.verts[pi.mi].iter().map(|v| {
                let (x, y, z) = point(self.k, v);
                (x + ox, y + oy, z + oz)
            }));
            let turn = ps.turns.get(pi.mi);
            for f in &self.table.pieces[pi.mi] {
                if f.n == 0 {
                    self.odd_face(how, pic, pi.mi, f, &points, &rows, turn.map(|t| (t, &to as &Turned)));
                    continue;
                }
                let n = f.n as usize;
                // a triangle has its last corner twice here
                let at: [(i32, i32, i32); 4] = std::array::from_fn(|i| points[f.idx[i.min(n - 1)] as usize]);
                if behind(&at[..n]) {
                    continue;
                }
                let paint = match self.paint(how, f) {
                    Some(p) if n == 4 || matches!(p, Paint::Flat(_) | Paint::Shaded(_)) => p,
                    _ => continue,
                };
                let first = turn.map_or([0; 3], |t| to(t, f.normals[0]));
                let fv: [FV; 4] = std::array::from_fn(|i| FV {
                    x: at[i].0,
                    y: at[i].1,
                    z: at[i].2,
                    s: if rows.is_empty() { 15 } else { rows[f.idx[i.min(n - 1)] as usize] as i32 },
                    n: if i == 0 || f.even { first } else { turn.map_or([0; 3], |t| to(t, f.normals[i.min(n - 1)])) },
                });
                self.fill(how, pic, &fv[..n], &paint);
            }
        }
    }

    fn paint(&self, how: &How, f: &Face) -> Option<Paint<'_>> {
        match f.tex {
            PLAIN if how.light.is_some() => Some(Paint::Shaded(f.colour)),
            PLAIN => Some(Paint::Flat(f.colour)),
            t => self.paints.get(t as usize).copied().flatten().map(|p| match p {
                Paint::Flat(c) if how.light.is_some() => Paint::Shaded(c),
                Paint::Tex(t) if how.light.is_some() => Paint::LitTex(t),
                p => p,
            }),
        }
    }

    fn fill(&self, how: &How, pic: &mut Pic, fv: &[FV], paint: &Paint) {
        if pic.n.is_empty() {
            fill::<4>(pic, fv, paint, self.shade, how.deep);
        } else {
            fill::<8>(pic, fv, paint, self.shade, how.deep);
        }
    }

    /// A face with more than four corners, or with corners that the piece does not have, which are left out.
    fn odd_face(&self, how: &How, pic: &mut Pic, mi: usize, f: &Face, points: &[(i32, i32, i32)], rows: &[u8], turn: Option<(&surface::Turn, &Turned)>) {
        let prim = &self.pieces[mi].prims[f.prim as usize];
        let Some(paint) = self.paint(how, f) else { return };
        if prim.idx.len() != 4 && matches!(paint, Paint::Tex(_) | Paint::LitTex(_)) {
            return;
        }
        let corner = |(i, &v): (usize, &u16)| {
            let (x, y, z) = *points.get(v as usize)?;
            let n = turn.map_or([0; 3], |(t, to)| to(t, self.normals[mi][f.prim as usize][i]));
            Some(FV { x, y, z, s: rows.get(v as usize).copied().unwrap_or(15) as i32, n })
        };
        let fv: Vec<FV> = prim.idx.iter().enumerate().filter_map(corner).collect();
        self.fill(how, pic, &fv, &paint);
    }
}

impl Renderer {
    /// The pictures of a model's textures, or how the faces without one are painted; `paints` makes `Work::paints` of them.
    fn textures(&mut self, m: &Model, colour: i32, live: bool) -> Vec<Painted> {
        table(m).tex.iter().map(|t| self.face_mode(&Some(t.clone()), 0, colour, live)).collect()
    }

    fn work<'a>(&'a self, m: &'a Model, textures: &'a [Painted]) -> Work<'a> {
        let paint = |t: &'a Painted| match t {
            Ok((Mode::Flat(c) | Mode::Shaded(c), _)) => Some(Paint::Flat(*c)),
            Ok((Mode::Tex(p) | Mode::LitTex(p), _)) => Some(Paint::Tex(p)),
            Err(()) => None,
        };
        let normals = m.normals.get_or_init(|| surface::corner_normals(m));
        Work { pieces: &m.pieces, table: table(m), normals, paints: textures.iter().map(paint).collect(), shade: &self.tab.shade, k: self.detail as i32 }
    }

    fn fine_faces(&mut self, pic: &mut Pic, f: &Faces, sel: impl Fn(&PI) -> bool) {
        if !pic.c.is_empty() {
            let t = self.textures(f.m, f.colour, f.live);
            self.work(f.m, &t).faces(&How { light: f.light, deep: f.deep, off: f.off }, pic, f.ps, sel);
        }
    }

    /// Makes the pictures that these items are to have before they are drawn, on several threads: each is a picture of its item
    /// alone, so which one is made first is the same to them. Drawing makes those that are left out here.
    pub fn prepare<'a>(&mut self, lines: impl Iterator<Item = &'a str>) {
        if self.detail < 2 {
            return;
        }
        let shape = self.surface.is_some();
        // the items whose picture is made anew, with the place of their model and colour in `kinds`
        let mut jobs: Vec<(&str, usize)> = Vec::new();
        let mut kinds: Vec<(&str, &str)> = Vec::new();
        for l in lines.filter(|l| l.starts_with("model screen ")) {
            let mut f = l.split(' ').skip(7);
            let (Some(name), Some(colour)) = (f.next(), f.nth(8)) else { continue };
            let (Some(key), Some(cache), Some(draw)) = (f.nth(3), f.next(), f.next()) else { continue };
            let known = self.fine.get(key).is_some_and(|f| !shape || !f.pic.n.is_empty() || f.pic.c.is_empty());
            if cache.starts_with('k') && !draw.contains('p') && known || cache.starts_with('-') && !draw.contains(['s', 'z']) {
                continue;
            }
            let kind = kinds.iter().position(|k| *k == (name, colour)).unwrap_or_else(|| {
                kinds.push((name, colour));
                kinds.len() - 1
            });
            jobs.push((l, kind));
        }
        let most = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2).max(1)).min(MOST_THREADS);
        // for a few it is not worth starting threads
        let threads = most.min(jobs.len() / 3);
        if threads < 2 {
            return;
        }
        let kinds: Vec<Option<(Rc<Model>, Vec<Painted>)>> = kinds
            .iter()
            .map(|(name, colour)| {
                let m = self.model(&name_of(name).to_ascii_lowercase())?;
                let t = self.textures(&m, pnum(colour), false);
                Some((m, t))
            })
            .collect();
        let works: Vec<Option<Work>> = kinds.iter().map(|k| k.as_ref().map(|(m, t)| self.work(m, t))).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let taken = std::sync::Mutex::new(HashSet::new());
        let (pool, fine) = (&self.pool, &self.fine);
        let run = || {
            let mut done = Vec::new();
            while let Some((l, kind)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let Some(w) = &works[*kind] else { continue };
                let Some(it) = parse_mitem(&l.split(' ').skip(6).collect::<Vec<_>>()) else { continue };
                let deep = it.has('z') || it.build.to_bits() != 0;
                let look = look(&it, deep, shape);
                if pool.of.contains_key(&look) || !taken.lock().unwrap_or_else(|e| e.into_inner()).insert(look) {
                    continue;
                }
                let (pic, parts) = w.next(&How::of(&it, deep), &it, shape, fine.get(&it.key).map(|f| &f.parts));
                done.push(FineKept { pic: Arc::new(pic), deep, shadow: None, look, parts });
            }
            done
        };
        let done: Vec<FineKept> = std::thread::scope(|s| {
            let others: Vec<_> = (1..threads).filter_map(|_| std::thread::Builder::new().spawn_scoped(s, run).ok()).collect();
            let mut done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run)).unwrap_or_default();
            done.extend(others.into_iter().filter_map(|t| t.join().ok()).flatten());
            done
        });
        drop(works);
        for f in &done {
            self.pool.put(f);
        }
    }

    fn fine_kept(&mut self, m: &Model, ps: &Posed, it: &MItem, deep: bool, fall: Option<&Fall>) -> Pic {
        let t = self.textures(m, it.colour, false);
        let mut pic = self.work(m, &t).kept(&How::of(it, deep), ps, it);
        if let Some(f) = fall {
            f.burn(&self.tab.shade, &mut pic.c);
        }
        pic
    }

    /// A structure's shadow: the faces laid down to the right and up, less what the structure itself hides.
    fn fine_shadow(&self, m: &Model, ps: &Posed, of: &Pic) -> Pic {
        let k = self.detail as i32;
        let place = |v: &[i32; 3]| {
            let of = |v: i32| ((v as i64 * k as i64) >> 16) as i32;
            (of(v[0]) + (of(v[1]) >> 2), of(v[2].wrapping_neg()) - (of(v[1]) >> 2))
        };
        let mut r = (0, 0, 0, 0);
        for v in ps.order.iter().filter(|p| p.visible()).flat_map(|p| &ps.verts[p.mi]) {
            let (x, y) = place(v);
            r = join(r, (x, y, x, y));
        }
        let mut pic = Pic::new((r.0 - 2, r.1 - 2, r.2 + 2, r.3 + 2), false);
        for pi in ps.order.iter().filter(|p| p.visible() && p.kept()) {
            let piece = &m.pieces[pi.mi];
            for prim in piece.prims.iter().skip((piece.selection != -1) as usize) {
                let fv: Vec<FV> = prim
                    .idx
                    .iter()
                    .filter_map(|&i| {
                        let (x, y) = place(ps.verts[pi.mi].get(i as usize)?);
                        Some(FV { x: x + pic.xo, y: y + pic.yo, z: 0, s: 0, n: [0; 3] })
                    })
                    .collect();
                if !pic.c.is_empty() {
                    fill::<4>(&mut pic, &fv, &Paint::Flat(0), &[], false);
                }
            }
        }
        // the shadow is drawn 5 pixels to the right of the structure
        for y in 0..pic.h {
            for x in 0..pic.w {
                let (u, v) = (x - pic.xo + 5 * k + of.xo, y - pic.yo + of.yo);
                if u >= 0 && v >= 0 && u < of.w && v < of.h && of.c[(v * of.w + u) as usize] != 1 {
                    pic.c[(y * pic.w + x) as usize] = 1;
                }
            }
        }
        pic
    }

    fn fine_build(&self, pic: &mut Pic, m: &Model, ps: &Posed, it: &MItem, bias: i32) {
        let e = self.build_levels(it);
        for (c, d) in pic.c.iter_mut().zip(&pic.d).filter(|(c, _)| **c != 1) {
            match e.of(((*d as i32 >> 4) + bias) as u8) {
                -2 => *c = 1,
                -1 => {}
                a => *c = a as u8,
            }
        }
        let k = self.detail as i32;
        for pi in ps.order.iter().filter(|p| p.visible()) {
            let piece = &m.pieces[pi.mi];
            for (pn, prim) in piece.prims.iter().enumerate().skip((piece.selection != -1) as usize) {
                let mut ev: Vec<EV> = prim
                    .idx
                    .iter()
                    .filter_map(|&i| {
                        let (x, y, z) = point(k, ps.verts[pi.mi].get(i as usize)?);
                        Some(EV { x: x + pic.xo, y: y + pic.yo, a: [z, 0, 0, 0] })
                    })
                    .collect();
                let Some(&first) = ev.first() else { continue };
                ev.push(first);
                let normal = surface::from_fill(corners(m, ps, pi.mi, pn)(0).map(|v| v << 16));
                edge_walk(&ev, |y, lx, lz, rx, rz| {
                    for (x, z) in [(lx, lz), (rx, rz)] {
                        if lx < rx && x >= 0 && x < pic.w && y >= 0 && y < pic.h {
                            let i = (y * pic.w + x) as usize;
                            if pic.d[i] as i32 <= (z >> 16) + SAME {
                                (pic.c[i], pic.d[i]) = (e.edge, (z >> 16) as i16);
                                if let Some(n) = pic.n.get_mut(i) {
                                    *n = normal;
                                }
                            }
                        }
                    }
                });
            }
        }
    }

    pub(super) fn fine_model(&mut self, clip: &Clip, mut it: MItem, m: &Model, shape: bool, lift: i32, fall: Option<Fall>, (cargos, marks): (&[Vec<&str>], &[u8])) {
        let k = self.detail as i32;
        let bias = if it.has('h') { 125 } else { 50 };
        let (structure, build) = (it.has('s'), it.build.to_bits() != 0);
        // made when something needs it: a kept picture does not
        let mut posed: Option<Posed> = None;
        let pose = |posed: &mut Option<Posed>, it: &MItem| {
            if posed.is_none() {
                let mut ps = pose_fast(&m.pieces, it, shape);
                if let Some(f) = &fall {
                    f.turn(&mut ps.verts, &mut ps.turns);
                }
                *posed = Some(ps);
            }
        };
        let bare = it.cache == b'-' && !structure && !it.has('z');
        let mut deep = (it.has('z') || build) && !bare;
        let look = if bare || fall.is_some() { 0 } else { look(&it, deep, shape) };
        if !bare {
            let anew = it.cache != b'k' || it.has('p') || fall.is_some();
            match self.fine.get(&it.key) {
                Some(f) if !anew && (!shape || !f.pic.n.is_empty() || f.pic.c.is_empty()) => deep = f.deep,
                _ => {
                    let known = if look != 0 { self.pool.get(look) } else { None };
                    let kept = known.unwrap_or_else(|| {
                        pose(&mut posed, &it);
                        let pic = self.fine_kept(m, posed.as_ref().unwrap_or(&NOTHING), &it, deep, fall.as_ref());
                        let f = FineKept { pic: Arc::new(pic), deep, shadow: None, look, parts: Parts::default() };
                        if look != 0 {
                            self.pool.put(&f);
                        }
                        f
                    });
                    self.fine.insert(it.key.clone(), kept);
                }
            }
        }
        // taken out while the item is drawn, and put back unless it is to be made again
        let mut kept = self.fine.remove(&it.key).filter(|_| !bare);
        let wy = whole(it.w[1]);
        let map = self.cur_map.clone().and_then(|n| self.map(&n));
        let sea = map.as_ref().map_or(0, |m| m.sea);
        let tab = self.tab.clone();
        if let Some(kp) = kept.as_mut().filter(|_| !it.has('n') && self.flat_shadows) {
            let g = map.as_ref().map_or(0, |m| m.ground(it.w[0], it.w[2]));
            let at = (it.x.wrapping_add(5) * k, it.y.wrapping_add(wy >> 1).wrapping_sub(g >> 1) * k);
            let level = (sea - wy) * 16 + 15;
            // what is drawn of the picture: the cells of at least this depth
            let all = i32::MIN;
            let shade =             if it.has('h') && deep {
                Some((kp.pic.clone(), (126 - bias) * 16))
            } else if structure && !it.has('h') {
                if it.has('u') || wy >= sea {
                    // the shadow is of the pose now, the picture maybe of one before
                    if kp.shadow.is_none() || it.has('r') && kp.look != look {
                        pose(&mut posed, &it);
                        kp.shadow = Some(Arc::new(self.fine_shadow(m, posed.as_ref().unwrap_or(&NOTHING), &kp.pic)));
                        if look != 0 && kp.look == look {
                            self.pool.put(kp);
                        } else {
                            kp.look = 0;
                        }
                    }
                    kp.shadow.clone().map(|s| (s, all))
                } else {
                    None
                }
            } else if !it.has('v') {
                Some((kp.pic.clone(), if !deep || sea <= wy { all } else { level + 1 }))
            } else {
                None
            };
            if let Some((pic, from)) = shade.filter(|(p, _)| !p.c.is_empty()) {
                self.stamp(Stamp::Shade { clip: *clip, pic, at, from });
            }
        }
        // the rest is drawn higher
        it.w[1] = it.w[1].wrapping_add(lift.wrapping_shl(16));
        it.y = it.y.wrapping_add(wy >> 1).wrapping_sub(whole(it.w[1]) >> 1);
        let wy = whole(it.w[1]);
        let mut carried: Vec<Carried> = Vec::new();
        for (i, c) in cargos.iter().enumerate().filter(|(_, c)| c.len() >= 6 && !bare) {
            let Some(mut ci) = parse_mitem(&c[6..]) else { continue };
            ci.w[1] = ci.w[1].wrapping_add(lift.wrapping_shl(16));
            let Some(cm) = self.model(&ci.model) else { continue };
            let cps = pose_fast(&cm.pieces, &ci, shape);
            let d: [i32; 3] = std::array::from_fn(|i| ci.w[i].wrapping_sub(it.w[i]));
            let off = (whole(d[0]) * k, (whole(d[2]) - (whole(d[1]) >> 1)) * k, (d[1] >> 12).clamp(-8000, 8000));
            // a later item of its key makes a picture of its own
            self.fine.remove(&ci.key);
            carried.push((ci, cps, cm, off, marks.get(i).copied().unwrap_or(0)));
        }
        let wet = sea > wy && deep;
        let is_live = |p: &PI| p.visible() && (bare || (if structure && deep { !build && !p.kept() } else { build || !p.kept() }));
        let live = it.pieces.iter().any(|f| m.find(&f.name).is_some_and(|mi| is_live(&PI { mi, flags: f.flags })));
        let mut made = None;
        if live || build || wet || it.has('h') || !carried.is_empty() {
            pose(&mut posed, &it);
            let ps = posed.as_ref().unwrap_or(&NOTHING);
            let mut r = extent(k, ps, |p| (p.0, p.1));
            if let Some(kp) = &kept {
                r = join(r, kp.pic.rect());
            }
            for (_, cps, _, off, _) in &carried {
                let c = extent(k, cps, |p| (p.0, p.1));
                r = join(r, (c.0 + off.0, c.1 + off.1, c.2 + off.0, c.3 + off.1));
            }
            let mut pic = Pic::new(r, shape);
            if pic.c.is_empty() {
                self.fine.extend(kept.map(|f| (it.key.clone(), f)));
                return;
            }
            if let Some(kp) = kept.as_ref().filter(|f| !f.pic.c.is_empty()) {
                pic.lay(&kp.pic);
            }
            if build && deep && !self.whole {
                self.fine_build(&mut pic, m, ps, &it, bias);
            }
            let f = Faces { m, ps, colour: it.colour, light: None, live: deep || it.has('m'), deep, off: (0, 0, 0) };
            self.fine_faces(&mut pic, &f, is_live);
            for (ci, cps, cm, off, mark) in &carried {
                let f = Faces { m: cm, ps: cps, colour: ci.colour, light: None, live: false, deep, off: *off };
                let effect = ci.build.to_bits() != 0 && !self.whole && *mark == 0;
                if effect || *mark != 0 {
                    // the effect, or the mark, is on the carried unit alone
                    let mut own = Pic::new(extent(k, cps, |p| (p.0, p.1)), shape);
                    self.fine_faces(&mut own, &Faces { deep: true, off: (0, 0, 0), ..f }, |p| p.visible());
                    if effect {
                        self.fine_build(&mut own, cm, cps, ci, if ci.has('h') { 125 } else { 50 });
                    }
                    for n in own.n.iter_mut().filter(|n| *mark != 0 && **n != [0; 4]) {
                        n[3] = *mark as i8;
                    }
                    pic.merge(&own, *off, deep);
                    continue;
                }
                self.fine_faces(&mut pic, &f, |p| p.visible());
            }
            let level = (sea - wy) * 16 + 15;
            for (c, d) in pic.c.iter_mut().zip(&pic.d).filter(|(c, _)| **c != 1) {
                if wet && *d as i32 <= level {
                    *c = if it.has('t') { tab.tint[*c as usize] } else { 1 };
                }
                if it.has('h') && deep && (*d as i32 >> 4) + bias <= 125 {
                    *c = 1;
                }
            }
            made = Some(pic);
        }
        if let Some(pic) = made.map(Arc::new).or(kept.as_ref().map(|f| f.pic.clone())).filter(|p| !p.c.is_empty()) {
            let at = (it.x.wrapping_mul(k), it.y.wrapping_mul(k));
            let mark = self.surface.as_ref().map_or(0, |s| s.mark);
            self.stamp(Stamp::Put { clip: *clip, pic, at, mix: it.cloak, up: it.w[1] >> 12, mark });
        }
        if fall.is_none() {
            self.fine.extend(kept.map(|f| (it.key.clone(), f)));
        }
    }

    /// A face of a flying piece: its corners on the view in 16.16 and its normals.
    /// A piece that flies by itself: a shot, or debris. Its faces are drawn in their order.
    pub(super) fn fine_piece(&mut self, clip: &Clip, m: &Model, piece: usize, colour: i32, turn: [i32; 3], o: [i32; 3]) {
        let (k, shape) = (self.detail as i32, self.surface.is_some());
        // the whole pixels of its place, with an even height, are left out of its corners, which changes none of their fine pixels
        let base = [o[0] & !0xFFFF, o[1] & !0x1FFFF, o[2] & !0xFFFF];
        let corner = |v: &[i32; 3]| {
            let r = rot(*v, turn[0], turn[1], turn[2]);
            [r[0].wrapping_add(o[0] - base[0]), r[1].wrapping_add(o[1] - base[1]), r[2].wrapping_sub(o[2] - base[2])]
        };
        let n = m.pieces.len();
        let mut ps = Posed { verts: vec![Vec::new(); n], order: vec![PI { mi: piece, flags: 1 }], turns: Vec::new() };
        ps.verts[piece] = m.pieces[piece].verts.iter().map(corner).collect();
        if shape {
            ps.turns = vec![surface::turn(&trig(turn)); n];
        }
        let mut pic = Pic::new(extent(k, &ps, |p| (p.0, p.1)), shape);
        if pic.c.is_empty() {
            return;
        }
        self.fine_faces(&mut pic, &Faces { m, ps: &ps, colour, light: None, live: true, deep: false, off: (0, 0, 0) }, |_| true);
        let at = (((base[0] >> 16) + 128).wrapping_mul(k), ((base[2] >> 16) - (base[1] >> 17) + 32).wrapping_mul(k));
        let mark = self.surface.as_ref().map_or(0, |s| s.mark);
        self.stamp(Stamp::Put { clip: *clip, pic: Arc::new(pic), at, mix: false, up: base[1] >> 12, mark });
    }

    pub(super) fn fine_flying(&mut self, clip: &Clip, corners: &[([i32; 3], [i32; 3])], mode: &Paint, to: &mut Vec<Cell>) {
        let k = self.detail as i32;
        let of = |v: i32| ((v as i64 * k as i64) >> 16) as i32;
        let ev: Vec<EV<6>> = corners
            .iter()
            .enumerate()
            .map(|(i, (p, n))| {
                let (u, v) = tex_corner(mode, i);
                EV { x: of(p[0]) + 128 * k, y: of(p[2]) - (of(p[1]) >> 1) + 32 * k, a: [(p[1] >> 12).clamp(-16000, 16000), n[0], n[1], n[2], u, v] }
            })
            .collect();
        let Some((w, h)) = self.targets.get("screen").map(|t| (t.w, t.h)) else { return };
        let c = fine_clip(clip, k);
        let c = Clip { l: c.l.max(0), t: c.t.max(0), r: c.r.min(w * k - 1), b: c.b.min(h * k - 1) };
        fill_spans_x(&ev, &Clip { b: c.b + 1, ..c }, c.l, c.r + 1, |x, y, a| {
            to.push(Cell { at: (x, y), c: texel(mode, &self.tab.shade, 0, a[4], a[5]), normal: surface::from_fill([a[1], a[2], a[3]]), height: a[0] >> 16 });
        });
    }
}

fn fine_clip(c: &Clip, k: i32) -> Clip {
    let of = |v: i32| v.clamp(-1 << 24, 1 << 24) * k;
    Clip { l: of(c.l), t: of(c.t), r: of(c.r.saturating_add(1)) - 1, b: of(c.b.saturating_add(1)) - 1 }
}

impl Pic {
    /// Calls `f(pixel, cell)` for each pixel of a plane that the picture at `at` covers; the plane has the sub-pixels `sub`.
    fn over(&self, t: &mut Target, k: i32, (i, j): (i32, i32), clip: &Clip, at: (i32, i32), mut f: impl FnMut(&mut u8, usize)) {
        let (ox, oy) = (at.0.wrapping_sub(self.xo), at.1.wrapping_sub(self.yo));
        // the frame's pixels whose sub-pixel the picture holds
        let first = |lo: i32, o: i32, s: i32| lo.max((o - s).div_euclid(k) + ((o - s).rem_euclid(k) != 0) as i32);
        let end = |hi: i32, o: i32, s: i32, n: i32| hi.min((o + n - 1 - s).div_euclid(k) + 1);
        let (xa, xb) = (first(clip.l.max(0), ox, i), end(clip.r.saturating_add(1).min(t.w), ox, i, self.w));
        let (ya, yb) = (first(clip.t.max(0), oy, j), end(clip.b.saturating_add(1).min(t.h), oy, j, self.h));
        if xa >= xb {
            return;
        }
        for y in ya..yb {
            let cell = ((y * k + j - oy) * self.w + xa * k + i - ox) as usize;
            let row = &mut t.pix[(y * t.w + xa) as usize..(y * t.w + xb) as usize];
            for (n, p) in row.iter_mut().enumerate() {
                f(p, cell + n * k as usize);
            }
        }
    }

    /// Draws it on a plane, mixed with what is there when `mix` is the table for that.
    pub(crate) fn put_on(&self, t: &mut Target, k: i32, sub: (i32, i32), clip: &Clip, at: (i32, i32), mix: Option<&[u8]>) {
        let c = &self.c[..];
        match mix {
            None => self.over(t, k, sub, clip, at, |p, i| *p = if c[i] != 1 { c[i] } else { *p }),
            Some(b) => self.over(t, k, sub, clip, at, |p, i| {
                if c[i] != 1 {
                    *p = b[c[i] as usize * 256 + *p as usize];
                }
            }),
        }
    }

    /// A shadow of the cells that are not below `from`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn shade_on(&self, t: &mut Target, k: i32, sub: (i32, i32), clip: &Clip, blend: &[u8], at: (i32, i32), from: i32) {
        self.over(t, k, sub, clip, at, |p, i| {
            if self.c[i] != 1 && self.d[i] as i32 >= from {
                *p = blend[*p as usize];
            }
        });
    }

    /// Its shape, on a surface.
    pub(crate) fn shape_on(&self, s: &mut Surface, clip: &Clip, k: i32, at: (i32, i32), up: i32) {
        if !self.n.is_empty() {
            s.place_fine(&fine_clip(clip, k), &self.c, &self.n, &self.d, (self.w, self.h), (at.0 - self.xo, at.1 - self.yo), up);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::Picture;
    use std::rc::Rc;
    use crate::surface::tests::{BASE, a_box, draw, line, renderer};

    const FILLS: [&str; 2] = ["fill screen 0 0 640 480 200", "fill screen 300 150 330 300 90"];

    /// A frame at a detail: a ground, a box in one of the ways of drawing, and a bar over it.
    fn frame(r: &mut crate::raster::Renderer, k: u32, how: (&str, u8, f32), cache: &str) -> (i32, i32, Vec<u8>) {
        r.set_detail(k);
        r.begin_surface();
        r.item(&FILLS[0].split(' ').collect::<Vec<_>>());
        draw(r, &line("box", [200, 60, 200], [0, 5000, 0], how.2, how.1, "1", cache, how.0, BASE), &[]);
        r.item(&FILLS[1].split(' ').collect::<Vec<_>>());
        r.fine_frame()
    }

    #[test]
    fn a_model_has_k_times_the_detail_and_the_rest_is_blocks() {
        for how in [("z", 0, 0.0), ("sz", 0, 0.0), ("-", 0, 0.0), ("z", 1, 0.0), ("z", 0, 0.5)] {
            let mut r = renderer(true);
            r.flat_shadows = false;
            r.crisp = true;
            let one = frame(&mut r, 1, how, "n");
            let on = |p: &[u8]| p.iter().filter(|p| **p != 200 && **p != 90).count() as f64;
            assert!(on(&one.2) > 500.0, "{how:?}");
            for k in 2..=4 {
                let (w, h, p) = frame(&mut r, k, how, "n");
                let k = k as i32;
                assert_eq!((w, h), (one.0 * k, one.1 * k));
                let share = on(&p) / on(&one.2) / (k * k) as f64;
                assert!((0.9..1.1).contains(&share), "{how:?} at {k}: {share}");
                for y in 0..h {
                    for x in 0..w {
                        let bar = (300 * k..330 * k).contains(&x) && (150 * k..300 * k).contains(&y);
                        assert_eq!(bar, p[(y * w + x) as usize] == 90, "{how:?} at {k}: {x} {y}");
                    }
                }
                let s = r.surface.as_ref().unwrap();
                assert_eq!((s.w, s.h), (w, h));
                // from the kept picture
                assert!(how.2 != 0.0 || frame(&mut r, k as u32, how, "k").2 == p, "{how:?} at {k}");
            }
            assert!(frame(&mut r, 1, how, "n") == one, "{how:?}: back at 1");
        }
    }

    /// Numbers from 0 up to `n`, the same in each run.
    fn chance(of: &mut u64, n: i32) -> i32 {
        *of = of.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((*of >> 33) % n as u64) as i32
    }

    #[test]
    fn corners_turned_once_are_where_the_steps_put_them() {
        let (v, f) = a_box([10, 8, 10]);
        let piece = |n, at, of| (n, at, v.clone(), f.clone(), of);
        let up = |x: i32, y: i32| [x << 16, y << 16, 5 << 16];
        let m = Model::made(vec![piece("a", up(0, 1), None), piece("b", up(9, 20), Some(0)), piece("c", up(-4, 12), Some(1)), piece("d", up(3, 3), Some(0))]);
        let mut at = 1;
        for _ in 0..200 {
            let mut any = || chance(&mut at, 65536);
            let pieces = ["a", "b", "c", "d"].map(|n| format!("{n},1,{},{},{},{},{},{}", any(), any(), any(), any() * 9, any() * 9, any() * 9)).join(" ");
            let l = line("m", [200, 60, 200], [any(), any(), any()], 0.0, 0, "1", "n", "z", &pieces);
            let it = parse_mitem(&l.split(' ').skip(6).collect::<Vec<_>>()).expect(&l);
            assert_eq!(it.pieces.len(), 4, "{l}");
            let (a, b) = (pose(&m, &it, true), pose_fast(&m.pieces, &it, true));
            for (a, b) in a.verts.iter().flatten().zip(b.verts.iter().flatten()) {
                assert!((0..3).all(|k| a[k].abs_diff(b[k]) < 64), "{a:?} {b:?}: {l}");
            }
            for (a, b) in a.turns.iter().flatten().flatten().zip(b.turns.iter().flatten().flatten()) {
                assert!((a - b).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn a_small_face_has_the_pixels_of_the_plain_fill() {
        let (mut at, mut small, mut drawn) = (7, 0, 0);
        for _ in 0..4000 {
            let mut any = |n| chance(&mut at, n);
            // corners on a plane, in any order and direction: some are seen from behind, some fold
            let (zx, zy) = (any(5) - 2, any(5) - 2);
            let fv: Vec<FV> = (0..3 + any(3)).map(|_| (any(15) + 2, any(15) + 2)).map(|(x, y)| FV { x, y, z: zx * x + zy * y, s: 0, n: [0; 3] }).collect();
            let new = || Pic::new((0, 0, 20, 20), true);
            let (mut a, mut b, mut c) = (new(), new(), new());
            assert!(fill_rows::<4>(&mut c, &fv, &Paint::Flat(9), &[], true));
            fill_any::<4>(&mut a, &fv, &Paint::Flat(9), &[], true);
            assert!(a.c == c.c);
            if !fill_small::<4>(&mut b, &fv, &Paint::Flat(9), &[], true) {
                continue;
            }
            small += 1;
            assert!(a.c == b.c);
            drawn += a.c.contains(&9) as u32;
            if fv.len() == 3 {
                assert!(a.d.iter().zip(&b.d).all(|(a, b)| a.abs_diff(*b) < 6), "heights");
            }
        }
        assert!(small > 2000 && drawn > 1000, "{small} {drawn}");
    }

    #[test]
    fn pictures_made_ahead_are_those_that_drawing_makes() {
        let lines: Vec<String> = (0..40).map(|i| {
            let how = ["z", "uz", "sz", "s", "slz"][i as usize % 5];
            let cache = if i % 7 == 0 { "k" } else { "n" };
            line("box", [30 + i * 10, 60, 50 + i * 9], [0, i / 2 * 700, 0], if i % 11 == 0 { 0.4 } else { 0.0 }, 0, &i.to_string(), cache, how, BASE)
        }).collect();
        for k in [1, 2, 3] {
            for shape in [false, true] {
                let frames = [false, true].map(|ahead| {
                    let mut r = renderer(shape);
                    r.set_detail(k);
                    r.begin_surface();
                    r.item(&FILLS[0].split(' ').collect::<Vec<_>>());
                    if ahead {
                        r.prepare(lines.iter().map(|l| l.as_str()));
                        assert_eq!(r.pool.of.is_empty(), k == 1);
                    }
                    let made = r.pool.of.len();
                    for l in &lines {
                        draw(&mut r, l, &[]);
                    }
                    assert!(!ahead || r.pool.of.len() == made, "all were made ahead");
                    r.fine_frame().2
                });
                assert!(frames[0].iter().any(|c| *c != 200) && frames[0] == frames[1]);
            }
        }
    }

    /// A frame's pixels, normals and heights.
    type Seen = (Vec<u8>, Vec<[i8; 4]>, Vec<u16>);

    /// Frames of units that move a piece at a time, of flying pieces and of sprites, all over each other.
    fn battle(shape: bool, k: u32, gather: bool, kept: bool) -> Vec<Seen> {
        let new = || {
            let mut r = renderer(shape);
            let (v, f) = a_box([6, 5, 6]);
            let piece = |n, x: i32, y: i32| (n, [x << 16, y << 16, 0], v.clone(), f.clone(), (n != "base").then_some(0));
            r.models.insert("tank".into(), Some(Rc::new(Model::made(vec![piece("base", 0, 0), piece("gun", 9, 7), piece("arm", -9, 4)]))));
            let smoke = Picture { w: 20, h: 20, xo: 10, yo: 10, pix: (0..400).map(|i| (i % 256) as u8).collect(), ..Default::default() };
            r.pics.insert("@smoke".into(), Rc::new(smoke));
            r.set_detail(k);
            r
        };
        let mut r = new();
        (0..12)
            .map(|t| {
                if !kept {
                    r = new();
                }
                r.begin_surface();
                let mut lines = vec![FILLS[0].to_string()];
                for i in 0..20 {
                    let pieces = format!("base,3,0,0,0,0,0,0 gun,3,0,0,0,0,{},0 arm,3,0,0,0,{},0,0", t * 700 * (i % 3), t / 5 * 900);
                    let build = if i == 7 { 0.4 } else { 0.0 };
                    lines.push(line("tank", [90 + i * 9, i % 4 * 5, 90 + i * 7], [0, i * 3000, 0], build, (i == 5) as u8, &i.to_string(), "n", ["z", "uz", "sz"][i as usize % 3], &pieces));
                    let at = (120 + i * 8, 100 + i * 6);
                    lines.push(format!("sprite{} screen 0 0 640 480 @smoke {} {}", ["_blend", "", "_shadow"][i as usize % 3], at.0, at.1));
                    let o = [(at.0 - 100) << 16, t << 16, (at.1 + 4) << 16].map(|v| v.to_string()).join(" ");
                    lines.push(format!("debris screen 0 0 640 480 tank:gun 0 {o} {} {} 0", t * 999, i * 777));
                    let ends = "-300000,-300000,-300000 -300000,300000,-300000 300000,300000,-300000 300000,-300000,-300000 300000,-300000,300000 300000,300000,300000 -300000,300000,300000 -300000,-300000,300000";
                    lines.push(format!("shard screen 0 0 640 480 #{} {o} {} 0 {} {ends}", 30 + i, t * 555, i * 333));
                }
                lines.push(FILLS[1].to_string());
                r.prepare(lines.iter().map(|l| l.as_str()));
                for l in &lines {
                    if gather {
                        r.gather();
                    }
                    if l.starts_with("model") { draw(&mut r, l, &[]) } else { r.item(&l.split(' ').collect::<Vec<_>>()) }
                }
                r.paint();
                let s = r.surface.as_ref();
                (r.fine_frame().2, s.map_or(Vec::new(), |s| s.normals.clone()), s.map_or(Vec::new(), |s| s.heights.clone()))
            })
            .collect()
    }

    #[test]
    fn frames_are_the_same_gathered_and_from_the_frames_before() {
        for (shape, k) in [(false, 2), (true, 2), (true, 3)] {
            let plain = battle(shape, k, false, false);
            assert!(plain[3].0 != plain[4].0);
            let seen = |c: u8| plain[4].0.contains(&c);
            assert!(seen(100) && seen(30) && seen(90), "the models, the pieces and the bar are drawn");
            let kept = battle(shape, k, false, true);
            assert!(plain == battle(shape, k, true, false) && kept == battle(shape, k, true, true), "gathered, at {k}");
            for (t, (a, b)) in plain.iter().zip(&kept).enumerate() {
                // where two faces are as high, the one of the piece that moves may win
                let n = a.0.iter().zip(&b.0).filter(|(a, b)| a != b).count();
                let on = a.0.iter().filter(|c| (100..106).contains(*c)).count();
                assert!(n * 200 < on, "{n} of {on} pixels at {t}, detail {k}");
            }
        }
    }

    #[test]
    fn the_pool_gives_up_the_oldest_and_keeps_what_was_drawn_last() {
        let big = |look| FineKept { look, deep: false, pic: Arc::new(Pic::new((0, 0, 4000, 2000), false)), shadow: None, parts: Parts::default() };
        let mut p = Pool::default();
        for look in 1..=20 {
            p.next_frame();
            p.put(&big(look));
        }
        p.next_frame();
        assert!(p.bytes <= MOST_BYTES + big(1).bytes() && p.of.len() < 20);
        assert!(p.get(20).is_some() && p.get(1).is_none());
        assert_eq!(p.bytes, p.of.values().map(|(f, _)| f.bytes()).sum::<usize>());
    }
}
