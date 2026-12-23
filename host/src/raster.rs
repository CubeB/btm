//! Targets, the 2D drawing rules, pictures, text and terrain.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use crate::formats::{Font, Gaf, Model, Picture, Tnt};
use crate::pose::Pose;
use crate::surface::{Plane, Surface};
use crate::tables::Tables;
use crate::vfs::Vfs;

#[derive(Clone, Copy, Debug)]
pub struct Clip {
    pub l: i32,
    pub t: i32,
    pub r: i32, // inclusive
    pub b: i32, // inclusive
}

pub struct Target {
    pub w: i32,
    pub h: i32,
    pub pix: Vec<u8>,
    /// Extent of the one `pixels` item that wrote the target from 0,0.
    pub ext: Option<(i32, i32)>,
}

impl Target {
    pub fn new(w: i32, h: i32) -> Target {
        Target { w, h, pix: vec![0u8; (w * h) as usize], ext: None }
    }
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.pix[(y * self.w + x) as usize] = c;
        }
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.pix[(y * self.w + x) as usize]
        } else {
            0
        }
    }
}

// ---------------------------------------------------------------- lines

pub fn clip_line(ax: i32, ay: i32, bx: i32, by: i32, c: &Clip) -> Option<(i32, i32, i32, i32)> {
    let to_right = ax <= bx;
    let down = ay <= by;
    let dx = bx.wrapping_sub(ax);
    let dy = by.wrapping_sub(ay);
    let (mut x0, mut y0, mut x1, mut y1) = (ax, ay, bx, by);
    let mul = |a: i32, b: i32| a.wrapping_mul(b);
    if x0 < c.l {
        if !to_right || dx == 0 {
            return None;
        }
        y0 = y0.wrapping_add(mul(c.l.wrapping_sub(x0), dy).wrapping_div(dx));
        x0 = c.l;
    }
    if y0 < c.t {
        if !down || dy == 0 {
            return None;
        }
        x0 = x0.wrapping_add(mul(c.t.wrapping_sub(y0), dx).wrapping_div(dy));
        y0 = c.t;
    }
    if x0 > c.r {
        if to_right || dx == 0 {
            return None;
        }
        y0 = y0.wrapping_add(mul(c.r.wrapping_sub(x0), dy).wrapping_div(dx));
        x0 = c.r;
    }
    if y0 > c.b {
        if down || dy == 0 {
            return None;
        }
        x0 = x0.wrapping_add(mul(c.b.wrapping_sub(y0), dx).wrapping_div(dy));
        y0 = c.b;
    }
    if x1 < c.l {
        if to_right || dx == 0 {
            return None;
        }
        y1 = y1.wrapping_add(mul(c.l.wrapping_sub(x1), dy).wrapping_div(dx));
        x1 = c.l;
    }
    if y1 < c.t {
        if down || dy == 0 {
            return None;
        }
        x1 = x1.wrapping_add(mul(c.t.wrapping_sub(y1), dx).wrapping_div(dy));
        y1 = c.t;
    }
    if x1 > c.r {
        if !to_right || dx == 0 {
            return None;
        }
        y1 = y1.wrapping_add(mul(c.r.wrapping_sub(x1), dy).wrapping_div(dx));
        x1 = c.r;
    }
    if y1 > c.b {
        if !down || dy == 0 {
            return None;
        }
        x1 = x1.wrapping_add(mul(c.b.wrapping_sub(y1), dx).wrapping_div(dy));
        y1 = c.b;
    }
    // an end still outside the clip is not defined: draw nothing
    for &(x, y) in &[(x0, y0), (x1, y1)] {
        if x < c.l || x > c.r || y < c.t || y > c.b {
            return None;
        }
    }
    Some((x0, y0, x1, y1))
}

pub fn draw_line<F: FnMut(&mut Target, i32, i32)>(t: &mut Target, c: &Clip, ax: i32, ay: i32, bx: i32, by: i32, mut f: F) {
    let (x0, y0, x1, y1) = match clip_line(ax, ay, bx, by, c) {
        Some(v) => v,
        None => return,
    };
    let (ax, ay, bx, by) = if x0 > x1 { (x1, y1, x0, y0) } else { (x0, y0, x1, y1) };
    let dx = bx.wrapping_sub(ax);
    let dy = by.wrapping_sub(ay);
    if dx == 0 {
        if ax >= 0 && ax < t.w {
            for y in ay.min(by).max(0)..=ay.max(by).min(t.h - 1) {
                f(t, ax, y);
            }
        }
    } else if dy == 0 {
        if ay >= 0 && ay < t.h {
            for x in ax.max(0)..=bx.min(t.w - 1) {
                f(t, x, ay);
            }
        }
    } else {
        let sy = if dy > 0 { 1 } else { -1 };
        let m = dy.wrapping_abs();
        let (mut x, mut y) = (ax, ay);
        if m <= dx {
            let mut e = m.wrapping_mul(2).wrapping_sub(dx);
            for _ in 0..=dx {
                f(t, x, y);
                x = x.wrapping_add(1);
                if e < 0 {
                    e = e.wrapping_add(m.wrapping_mul(2));
                } else {
                    e = e.wrapping_add(m.wrapping_mul(2).wrapping_sub(dx.wrapping_mul(2)));
                    y = y.wrapping_add(sy);
                }
            }
        } else {
            let mut e = dx.wrapping_mul(2).wrapping_sub(m);
            for _ in 0..=m {
                f(t, x, y);
                y = y.wrapping_add(sy);
                if e < 0 {
                    e = e.wrapping_add(dx.wrapping_mul(2));
                } else {
                    e = e.wrapping_add(dx.wrapping_mul(2).wrapping_sub(m.wrapping_mul(2)));
                    x = x.wrapping_add(1);
                }
            }
        }
    }
}

pub fn sin_table() -> Vec<i32> {
    (0..512).map(|k| (8192.0 * (2.0 * std::f64::consts::PI * k as f64 / 512.0).sin()).round() as i32).collect()
}

pub fn circ_sin(st: &[i32], angle: i32, scale: i32) -> i32 {
    ((st[(((angle.wrapping_add(32)) >> 7) & 511) as usize] as i64 * scale as i64 + 4096) >> 13) as i32
}
pub fn circ_cos(st: &[i32], angle: i32, scale: i32) -> i32 {
    ((st[(((angle.wrapping_add(16416)) >> 7) & 511) as usize] as i64 * scale as i64 + 4096) >> 13) as i32
}

// ---------------------------------------------------------------- polygon scan conversion

/// A corner of a filled polygon, with the `N` values that the fill interpolates.
#[derive(Clone, Copy)]
pub struct EV<const N: usize = 4> {
    pub x: i32,
    pub y: i32,
    pub a: [i32; N],
}

#[derive(Clone, Copy)]
pub(crate) struct Side<const N: usize> {
    pub x: i32,
    pub a: [i32; N],
    pub ok: bool,
}

pub(crate) fn walk_side<const N: usize>(v: &[EV<N>], imin: usize, imax: usize, step: isize, ys: i32, ye: i32, rows: &mut [Side<N>]) {
    let n = v.len();
    let mut i = imin;
    let mut cnt = 0usize;
    while i != imax {
        let j = ((i as isize + step).rem_euclid(n as isize)) as usize;
        let (p, q) = (&v[i], &v[j]);
        if p.y < q.y {
            let dy = q.y.wrapping_sub(p.y);
            let dx = (q.x.wrapping_sub(p.x).wrapping_shl(16)).wrapping_div(dy);
            let mut da = [0i32; N];
            for k in 0..N {
                da[k] = (q.a[k].wrapping_shl(16).wrapping_sub(p.a[k].wrapping_shl(16))).wrapping_div(dy);
            }
            let r0 = p.y.max(ys);
            let r1 = q.y.min(ye);
            for r in r0..r1 {
                if cnt >= rows.len() {
                    return;
                }
                let k = r.wrapping_sub(p.y);
                let x = (p.x.wrapping_shl(16).wrapping_add(0xFFFF).wrapping_add(k.wrapping_mul(dx))) >> 16;
                let mut a = [0i32; N];
                for m in 0..N {
                    a[m] = p.a[m].wrapping_shl(16).wrapping_add(k.wrapping_mul(da[m]));
                }
                rows[cnt] = Side { x, a, ok: true };
                cnt += 1;
            }
        }
        i = j;
    }
}

/// Fill the rows of a convex polygon; `f(x, y, attrs)` is called for each pixel (attributes interpolated, 16.16).
pub fn fill_spans<const N: usize, F: FnMut(i32, i32, &[i32; N])>(v: &[EV<N>], c: &Clip, f: F) {
    fill_spans_x(v, c, c.l, c.r, f)
}

/// As `fill_spans`; the rows are cut by `c`, the columns drawn only from `xl` (inclusive) to `xr` (exclusive end bound as `c.r`).
pub fn fill_spans_x<const N: usize, F: FnMut(i32, i32, &[i32; N])>(v: &[EV<N>], c: &Clip, xl: i32, xr: i32, mut f: F) {
    if v.len() < 2 {
        return;
    }
    let mut ymin = v[0].y;
    let mut ymax = v[0].y;
    let mut xmin = v[0].x;
    let mut xmax = v[0].x;
    let mut imin = 0;
    let mut imax = 0;
    for (i, p) in v.iter().enumerate() {
        if p.y < ymin {
            ymin = p.y;
            imin = i;
        }
        if p.y > ymax {
            ymax = p.y;
            imax = i;
        }
        xmin = xmin.min(p.x);
        xmax = xmax.max(p.x);
    }
    if xmax < c.l || xmin > c.r || ymax < c.t || ymin > c.b {
        return;
    }
    let ys = ymin.max(c.t);
    let ye = ymax.min(c.b);
    if ys >= ye {
        return;
    }
    let nrows = (ye - ys) as usize;
    let none = Side { x: 0, a: [0; N], ok: false };
    let mut left = vec![none; nrows];
    let mut right = vec![none; nrows];
    walk_side(v, imin, imax, -1, ys, ye, &mut left);
    walk_side(v, imin, imax, 1, ys, ye, &mut right);
    for r in 0..nrows {
        let (l, rr) = (left[r], right[r]);
        if !l.ok || !rr.ok {
            continue;
        }
        let n0 = rr.x.wrapping_sub(l.x);
        if n0 <= 0 {
            continue;
        }
        let mut step = [0i32; N];
        for k in 0..N {
            step[k] = rr.a[k].wrapping_sub(l.a[k]).wrapping_div(n0);
        }
        let mut start = l.a;
        let mut lx = l.x;
        if lx < xl {
            let m = xl.wrapping_sub(lx);
            for k in 0..N {
                start[k] = start[k].wrapping_add(step[k].wrapping_mul(m));
            }
            lx = xl;
        }
        let rx = rr.x.min(xr);
        let y = ys + r as i32;
        let mut cur = start;
        let mut x = lx;
        while x < rx {
            f(x, y, &cur);
            for k in 0..N {
                cur[k] = cur[k].wrapping_add(step[k]);
            }
            x += 1;
        }
    }
}

/// The planes of the screen, taken out of the renderer.
pub(crate) struct Planes {
    pub k: i32,
    /// The size of each, which is the frame's.
    pub w: i32,
    pub h: i32,
    pub p: Vec<Target>,
}

impl Planes {
    /// The pixel at a place in fine pixels, which is on the screen.
    #[inline]
    pub fn at(&mut self, x: i32, y: i32) -> &mut u8 {
        let k = self.k;
        &mut self.p[(y % k * k + x % k) as usize].pix[(y / k * self.w + x / k) as usize]
    }
}

// ---------------------------------------------------------------- the renderer

/// A quick hash for the maps an item looks its names up in a few times (FxHash: not proof against chosen keys, which the
/// names of a display list need not be).
#[derive(Default, Clone, Copy)]
pub struct NameHasher(u64);

impl NameHasher {
    #[inline]
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

impl Hasher for NameHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut c = bytes.chunks_exact(8);
        for w in &mut c {
            self.add(u64::from_le_bytes(w.try_into().unwrap_or_default()));
        }
        let mut last = [0u8; 8];
        let rest = c.remainder();
        last[..rest.len()].copy_from_slice(rest);
        self.add(u64::from_le_bytes(last) ^ ((rest.len() as u64) << 56));
    }
    #[inline]
    fn write_u8(&mut self, v: u8) {
        self.add(v as u64);
    }
    #[inline]
    fn write_usize(&mut self, v: usize) {
        self.add(v as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

/// A map by name with the quick hash.
pub type NameMap<V> = HashMap<String, V, BuildHasherDefault<NameHasher>>;

pub struct Kept {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    pub color: Vec<u8>,
    pub depth: Vec<u8>,
    /// The picture was made on the depth-plane path (a `cargo` picture always was).
    pub has_depth: bool,
    pub shadow: Option<Shadow>,
    /// `Renderer::crisp` as the picture was made.
    pub crisp: bool,
    /// The picture's shape, while `Renderer::surface` is there. Its heights are from the unit's own `y`, as the picture is drawn
    /// again while the unit moves.
    pub shape: Option<Plane>,
}

pub struct Shadow {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    pub color: Vec<u8>,
}

#[cfg(feature = "testhooks")]
fn fake_seed() -> Option<u64> {
    std::env::var("RASTER_FAKE").ok().and_then(|s| s.parse().ok())
}
#[cfg(not(feature = "testhooks"))]
fn fake_seed() -> Option<u64> {
    None
}

pub struct Renderer {
    /// The size of the screen, and of a target that an item names first.
    pub frame: (i32, i32),
    pub tab: Rc<Tables>,
    pub cur_map: Option<String>,
    pub vfs: Vfs,
    pub targets: NameMap<Target>,
    pub pics: NameMap<Rc<Picture>>,
    pub gafs: HashMap<String, Option<Arc<Gaf>>>,
    pub gaf_pics: HashMap<String, Option<Rc<Picture>>>,
    /// `picture` by the name as the item gives it (a GAF frame's name: a name of a made picture is not kept here).
    pub named_pics: NameMap<Option<Rc<Picture>>>,
    pub fonts: HashMap<String, Option<Rc<Font>>>,
    pub maps: HashMap<String, Option<Rc<Tnt>>>,
    pub models: HashMap<String, Option<Rc<Model>>>,
    pub(crate) stamps: Vec<crate::stamps::Stamp>,
    pub(crate) gathers: bool,
    pub(crate) ahead: Option<std::sync::mpsc::Receiver<crate::ahead::Loaded>>,
    pub tex_index: Option<HashMap<String, (String, usize)>>,
    /// A face's texture name as `tex_index` resolves it, by the name as the face gives it.
    pub tex_names: NameMap<Option<TexName>>,
    pub kept: HashMap<String, Kept>,
    pub sin_t: Vec<i32>,
    pub fake: Option<u64>,
    pub clock: u64,
    pub tick: i32,
    pub scroll: (i32, i32),
    pub anim: HashMap<(String, usize), AnimState>,
    /// The shape of the models drawn on the screen; None (the default) makes none. Whoever sets it calls `begin_surface` at each
    /// frame's start. It never changes a pixel of the frame.
    pub surface: Option<Surface>,
    /// Whether `model` items draw their own flat shadows (the default, and what the specs describe). The shadows that are items
    /// of their own (a shot's `sprite_blend`) are drawn in either case.
    pub flat_shadows: bool,
    /// The 3D items are drawn at this many times the frame's detail in each direction (`set_detail`); 1 is the frame's own.
    pub(crate) detail: u32,
    /// The screen's planes after the first, which is the target `screen`: plane `j * detail + i` holds the sub-pixel (i, j) of each pixel.
    pub(crate) planes: Vec<Target>,
    /// Whether the planes may differ. If not, `screen` stands for them all.
    pub(crate) split: bool,
    pub(crate) fine: HashMap<String, crate::model::FineKept>,
    pub(crate) pool: crate::model::Pool,
    /// Draws structures' pictures at their own size, as the letter `a` does, and not from ones of twice the size. The kept pictures
    /// follow when it changes.
    pub crisp: bool,
    /// Draws units that are being built as if they were finished. No kept picture has the effect, so none needs to follow.
    pub whole: bool,
    /// A mark, as `Surface::mark`, for each cargo of the next item with any, which takes them; 0 for none. A cargo with one is drawn as if it
    /// were finished, and its pixels have its mark and not its carrier's.
    pub cargo_marks: Vec<u8>,
    /// How the next item is drawn, when not as it says. The item takes it.
    pub pose: Option<Pose>,
    /// The area of the last `terrain` item on the screen: where a posed item may draw, as its own area is that of its picture in place.
    pub(crate) view: Option<Clip>,
    /// The shapes of a doubled picture and of a composite, to use their memory again.
    pub(crate) scratch: [Plane; 2],
}

/// A texture name of a model's face: its GAF file and entry, and the frames of the entry as `gaf_frame` gives them by the
/// entry's name (filled as they are asked for).
pub struct TexName {
    pub file: Rc<str>,
    pub entry: usize,
    pub gaf: Option<Arc<Gaf>>,
    pub frames: Vec<Option<Option<Rc<Picture>>>>,
}

#[derive(Clone)]
pub struct AnimState {
    pub at: u64,
    pub frame: usize,
    pub left: u16,
    pub ended: bool,
}

pub fn decode_name(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(x), Some(y)) = (h(b[i + 1]), h(b[i + 2])) {
                out.push(x * 16 + y);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// A name of raw bytes as a string of one char a byte (Latin-1), so that no byte is lost.
pub fn name_str(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

pub fn pnum(s: &str) -> i32 {
    s.parse::<i64>().map(|v| v as i32).unwrap_or(0)
}

impl Renderer {
    /// The screen takes another size and is blank; a target made before holds at least a frame of that size.
    pub fn resize_screen(&mut self, w: i32, h: i32) {
        self.settle();
        self.frame = (w, h);
        for t in self.targets.values_mut().filter(|t| t.w < w || t.h < h) {
            let mut n = Target::new(t.w.max(w), t.h.max(h));
            for y in 0..t.h {
                let (from, to) = ((y * t.w) as usize, (y * n.w) as usize);
                n.pix[to..to + t.w as usize].copy_from_slice(&t.pix[from..from + t.w as usize]);
            }
            n.ext = t.ext;
            *t = n;
        }
        self.targets.insert("screen".to_string(), Target::new(w, h));
        self.split = false;
        self.begin_surface();
    }

    /// Draws the 3D items at `k` (1 to 4) times the frame's detail in each direction, from the next frame on. Everything else keeps
    /// to the frame's pixels, and so do all places in items. `fine_frame` gives the picture; `surface` has its size.
    pub fn set_detail(&mut self, k: u32) {
        self.settle();
        let k = k.clamp(1, 4);
        if k != self.detail {
            self.detail = k;
            self.split = false;
            self.planes.clear();
            self.fine.clear();
            self.pool.clear();
            // the pictures of the other detail are of older poses
            self.kept.clear();
        }
    }

    pub fn detail(&self) -> u32 {
        self.detail
    }

    /// The planes of the screen, `detail` squared: plane `j * detail + i` holds the sub-pixel (i, j) of each pixel of the frame. Only
    /// `model`, `projectile`, `debris` and `shard` items, and features that fall over, draw differently on them.
    pub fn screen_planes(&self) -> impl Iterator<Item = &Target> {
        let first = &self.targets["screen"];
        let rest = (1..(self.detail * self.detail) as usize).map(move |i| if self.split { &self.planes[i - 1] } else { first });
        std::iter::once(first).chain(rest)
    }

    /// The planes there are, to write on: one alone, of the target `screen`, stands for all while they don't differ.
    pub fn screen_planes_mut(&mut self) -> impl Iterator<Item = &mut Target> {
        let rest = if self.split { &mut self.planes[..] } else { &mut [] };
        self.targets.get_mut("screen").into_iter().chain(rest)
    }

    /// The screen at its full detail: its width, its height and its pixels.
    pub fn fine_frame(&self) -> (i32, i32, Vec<u8>) {
        let (k, s) = (self.detail as usize, &self.targets["screen"]);
        let (w, h) = (s.w as usize, s.h as usize);
        let mut out = vec![0u8; w * h * k * k];
        let planes: Vec<&Target> = self.screen_planes().collect();
        if w * k > 0 {
            for (y, rows) in out.chunks_exact_mut(w * k * k).enumerate() {
                for (row, of) in rows.chunks_exact_mut(w * k).zip(planes.chunks_exact(k)) {
                    let line = |i: usize| &of[i].pix[y * w..(y + 1) * w];
                    if k == 2 {
                        for ((o, a), b) in row.chunks_exact_mut(2).zip(line(0)).zip(line(1)) {
                            (o[0], o[1]) = (*a, *b);
                        }
                    } else {
                        for i in 0..k {
                            for (o, a) in row.iter_mut().skip(i).step_by(k).zip(line(i)) {
                                *o = *a;
                            }
                        }
                    }
                }
            }
        }
        (s.w * k as i32, s.h * k as i32, out)
    }

    /// The planes, to draw on at the full detail; `put_planes` gives them back.
    pub(crate) fn fine_planes(&mut self) -> Planes {
        self.settle();
        let first = self.targets.remove("screen").unwrap_or_else(|| Target::new(self.frame.0, self.frame.1));
        let mut p = std::mem::take(&mut self.planes);
        // an item that failed half-way may have lost them
        if !self.split || p.len() + 1 != (self.detail * self.detail) as usize {
            self.split = true;
            p.resize_with((self.detail * self.detail) as usize - 1, || Target::new(0, 0));
            for t in &mut p {
                (t.w, t.h, t.ext) = (first.w, first.h, first.ext);
                t.pix.clone_from(&first.pix);
            }
        }
        let (w, h) = (first.w, first.h);
        p.insert(0, first);
        Planes { k: self.detail as i32, w, h, p }
    }

    pub(crate) fn put_planes(&mut self, mut p: Planes) {
        let first = p.p.remove(0);
        self.targets.insert("screen".to_string(), first);
        self.planes = p.p;
    }

    /// Draws a 2D item on every plane of the screen where they may differ.
    pub(crate) fn on_planes(&mut self, mut draw: impl FnMut(&mut Renderer)) {
        self.settle();
        for i in 0..if self.split { self.planes.len() } else { 0 } {
            let swap = |r: &mut Renderer| {
                if let (Some(s), Some(p)) = (r.targets.get_mut("screen"), r.planes.get_mut(i)) {
                    std::mem::swap(s, p);
                }
            };
            swap(self);
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw(self)));
            swap(self);
            if let Err(e) = res {
                std::panic::resume_unwind(e);
            }
        }
        draw(self);
    }

    pub fn new(vfs: Vfs, tab: Tables) -> Renderer {
        let mut targets = NameMap::default();
        targets.insert("screen".to_string(), Target::new(640, 480));
        Renderer {
            tab: Rc::new(tab),
            cur_map: None,
            vfs,
            targets,
            frame: (640, 480),
            pics: NameMap::default(),
            gafs: HashMap::new(),
            gaf_pics: HashMap::new(),
            named_pics: NameMap::default(),
            fonts: HashMap::new(),
            maps: HashMap::new(),
            models: HashMap::new(),
            stamps: Vec::new(),
            gathers: false,
            ahead: None,
            tex_index: None,
            tex_names: NameMap::default(),
            kept: HashMap::new(),
            sin_t: sin_table(),
            fake: fake_seed(),
            clock: 0,
            tick: 0,
            scroll: (0, 0),
            anim: HashMap::new(),
            surface: None,
            flat_shadows: true,
            crisp: false,
            whole: false,
            cargo_marks: Vec::new(),
            detail: 1,
            planes: Vec::new(),
            split: false,
            fine: HashMap::new(),
            pool: Default::default(),
            pose: None,
            view: None,
            scratch: Default::default(),
        }
    }

    /// Clears `surface`, when there is one, and gives it the screen's size: to be called before a frame's first item.
    pub fn begin_surface(&mut self) {
        self.take_ahead();
        self.pool.next_frame();
        if let Some(s) = &mut self.surface {
            let k = self.detail as i32;
            s.clear(self.frame.0 * k, self.frame.1 * k);
        }
    }

    #[cfg(feature = "testhooks")]
    pub fn rnd(&mut self) -> u8 {
        let s = self.fake.get_or_insert(1);
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        (*s >> 24) as u8
    }

    /// Run `f` on the target `tname`, taken out of the map; it is put back also when `f` panics.
    pub fn with_target<F: FnOnce(&mut Renderer, &mut Target)>(&mut self, tname: &str, f: F) {
        let mut t = self.targets.remove(tname).unwrap_or_else(|| Target::new(self.frame.0, self.frame.1));
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self, &mut t)));
        self.targets.insert(tname.to_string(), t);
        if let Err(e) = res {
            std::panic::resume_unwind(e);
        }
    }

    #[cfg(not(feature = "testhooks"))]
    pub fn fake_fill(&mut self, _tname: &str, _x0: i32, _y0: i32, _x1: i32, _y1: i32) {}

    /// Unknown content (a file the host could not read): only used by the tests that make the data up.
    #[cfg(feature = "testhooks")]
    pub fn fake_fill(&mut self, tname: &str, x0: i32, y0: i32, x1: i32, y1: i32) {
        if self.fake.is_none() {
            return;
        }
        let mut t = self.targets.remove(tname).unwrap_or_else(|| Target::new(self.frame.0, self.frame.1));
        for y in y0.max(0)..y1.min(t.h) {
            for x in x0.max(0)..x1.min(t.w) {
                let v = self.rnd();
                t.pix[(y * t.w + x) as usize] = v;
            }
        }
        self.targets.insert(tname.to_string(), t);
    }

    pub fn gaf(&mut self, file: &str) -> Option<Arc<Gaf>> {
        if let Some(g) = self.gafs.get(file) {
            return g.clone();
        }
        let g = self.vfs.read(file).and_then(Gaf::parse).map(Arc::new);
        self.gafs.insert(file.to_string(), g.clone());
        g
    }

    /// A GAF frame by file, entry and frame, with the offsets of the name when given.
    pub fn gaf_frame(&mut self, file: &str, entry: &str, frame: usize, offs: Option<(i32, i32)>) -> Option<Rc<Picture>> {
        let key = crate::ahead::frame_key(file, entry, frame, offs);
        if let Some(p) = self.gaf_pics.get(&key) {
            return p.clone();
        }
        let r = (|| {
            let g = self.gaf(file)?;
            let e = g.find(entry)?;
            let mut p = g.frame(e, frame)?;
            if let Some((xo, yo)) = offs {
                p.xo = xo;
                p.yo = yo;
            }
            Some(Rc::new(p))
        })();
        self.gaf_pics.insert(key, r.clone());
        r
    }

    /// The picture a name stands for (not a target picture).
    pub fn picture(&mut self, raw: &str) -> Option<Rc<Picture>> {
        if raw.starts_with('@') || raw.starts_with('?') {
            return self.pics.get(raw).cloned();
        }
        if let Some(p) = self.named_pics.get(raw) {
            return p.clone();
        }
        let p = self.gaf_picture(raw);
        self.named_pics.insert(raw.to_string(), p.clone());
        p
    }

    fn gaf_picture(&mut self, raw: &str) -> Option<Rc<Picture>> {
        // <file>:<entry>:<frame>[:<xo>,<yo>] split from the right
        let mut parts: Vec<&str> = raw.rsplitn(2, ':').collect(); // [last, rest]
        if parts.len() < 2 {
            return None;
        }
        let mut offs = None;
        let mut rest = parts.pop().unwrap();
        let last = parts.pop().unwrap();
        let frame_s;
        if last.contains(',') {
            let mut it = last.splitn(2, ',');
            let xo = pnum(it.next()?);
            let yo = pnum(it.next()?);
            offs = Some((xo, yo));
            let mut p2: Vec<&str> = rest.rsplitn(2, ':').collect();
            if p2.len() < 2 {
                return None;
            }
            rest = p2.pop().unwrap();
            frame_s = p2.pop().unwrap();
        } else {
            frame_s = last;
        }
        let frame: usize = frame_s.parse().ok()?;
        let mut p3: Vec<&str> = rest.rsplitn(2, ':').collect();
        if p3.len() < 2 {
            return None;
        }
        let file = p3.pop().unwrap();
        let entry = p3.pop().unwrap();
        let file = name_str(&decode_name(file));
        let entry = name_str(&decode_name(entry));
        self.gaf_frame(&file, &entry, frame, offs)
    }

    pub fn target_mut(&mut self, name: &str) -> &mut Target {
        if !self.targets.contains_key(name) {
            let (w, h) = self.frame;
            self.targets.insert(name.to_string(), Target::new(w, h));
        }
        self.targets.get_mut(name).expect("the target was just made")
    }

    pub fn font(&mut self, name: &str) -> Option<Rc<Font>> {
        if let Some(f) = self.fonts.get(name) {
            return f.clone();
        }
        let lname = name.to_ascii_lowercase();
        let f = self.vfs.read(&format!("fonts/{}.fnt", lname)).and_then(Font::parse).map(Rc::new);
        self.fonts.insert(name.to_string(), f.clone());
        f
    }

    pub fn map(&mut self, name: &str) -> Option<Rc<Tnt>> {
        if let Some(f) = self.maps.get(name) {
            return f.clone();
        }
        let f = self.vfs.read(&format!("maps/{}.tnt", name)).and_then(Tnt::parse).map(Rc::new);
        self.maps.insert(name.to_string(), f.clone());
        f
    }

    /// The lowest and the highest corner of a model at rest, in pixels of height over its origin; the name is as in an item, in small letters.
    pub fn model_span(&mut self, name: &str) -> Option<(f32, f32)> {
        self.model(name).map(|m| m.span())
    }

    pub fn model(&mut self, name: &str) -> Option<Rc<Model>> {
        if let Some(f) = self.models.get(name) {
            return f.clone();
        }
        let f = self.vfs.read(&format!("objects3d/{}.3do", name)).and_then(|d| Model::parse(&d)).map(Rc::new);
        self.models.insert(name.to_string(), f.clone());
        f
    }
}

// ---------------------------------------------------------------- picture drawing

/// Draw a one-piece picture: for each present cell inside the clip, `f(dst, src)`.
pub fn draw_cells<F: FnMut(&mut u8, u8)>(t: &mut Target, c: &Clip, p: &Picture, x: i32, y: i32, mut f: F) {
    let tr = p.transparent;
    let rows = cell_rows(t, c, p, x, y, |dst, src, mask| match mask {
        Some(mask) => {
            for ((d, &s), &m) in dst.iter_mut().zip(src).zip(mask) {
                if m != 0 {
                    f(d, s);
                }
            }
        }
        None => {
            for (d, &s) in dst.iter_mut().zip(src) {
                if s != tr {
                    f(d, s);
                }
            }
        }
    });
    if let Some((x0, x1, y0, y1, ox, oy)) = rows {
        for ty in y0..y1 {
            let py = (ty - oy) as usize;
            for tx in x0..x1 {
                let px = (tx - ox) as usize;
                let i = py * p.w as usize + px;
                if p.present(i) {
                    f(&mut t.pix[(ty * t.w + tx) as usize], p.pix[i]);
                }
            }
        }
    }
}

/// `draw_cells` with `*dst = src`, which the rows take as a whole.
pub fn copy_cells(t: &mut Target, c: &Clip, p: &Picture, x: i32, y: i32) {
    let tr = p.transparent;
    let rows = cell_rows(t, c, p, x, y, |dst, src, mask| match mask {
        Some(mask) => {
            for ((d, &s), &m) in dst.iter_mut().zip(src).zip(mask) {
                *d = if m != 0 { s } else { *d };
            }
        }
        None => {
            for (d, &s) in dst.iter_mut().zip(src) {
                *d = if s != tr { s } else { *d };
            }
        }
    });
    if rows.is_some() {
        draw_cells(t, c, p, x, y, |d, s| *d = s);
    }
}

/// The rows of a picture inside the clip, each as `row(target cells, picture cells, present mask of a compressed picture)`.
/// A picture or target that holds fewer cells than its size is not drawn: its bounds are given back (x0, x1, y0, y1, and the
/// picture's origin on the target) for a drawing a cell at a time.
fn cell_rows<F: FnMut(&mut [u8], &[u8], Option<&[u8]>)>(t: &mut Target, c: &Clip, p: &Picture, x: i32, y: i32, mut row: F) -> Option<(i32, i32, i32, i32, i32, i32)> {
    let ox = x.wrapping_sub(p.xo);
    let oy = y.wrapping_sub(p.yo);
    let x0 = c.l.max(ox).max(0);
    let x1 = (c.r.wrapping_add(1)).min(ox.wrapping_add(p.w)).min(t.w);
    let y0 = c.t.max(oy).max(0);
    let y1 = (c.b.wrapping_add(1)).min(oy.wrapping_add(p.h)).min(t.h);
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let cells = p.w as i64 * p.h as i64;
    let whole = (p.pix.len() as i64) >= cells && (p.compressed == 0 || p.mask.len() as i64 >= cells) && t.pix.len() as i64 >= t.w as i64 * t.h as i64;
    if !whole {
        return Some((x0, x1, y0, y1, ox, oy));
    }
    let n = (x1 - x0) as usize;
    for ty in y0..y1 {
        let from = (ty - oy) as usize * p.w as usize + (x0 - ox) as usize;
        let dst = &mut t.pix[(ty * t.w + x0) as usize..][..n];
        let mask = if p.compressed != 0 { Some(&p.mask[from..from + n]) } else { None };
        row(dst, &p.pix[from..from + n], mask);
    }
    None
}
