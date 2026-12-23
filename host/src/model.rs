//! The 3D items: model, cargo, projectile, debris and shard.

use crate::formats::{Model, Picture};
use crate::pose::{Fall, Pose};
use crate::raster::*;
use crate::surface::{self, Plane, Surface};
use std::rc::Rc;

#[path = "fine.rs"]
mod fine;
use crate::stamps::Stamp;
pub(crate) use fine::Pic;
pub use fine::{FineKept, Pool, Table, textures_of};

const K_TURN: f64 = f64::from_bits(0x3F1921FB54442C5A);

#[inline]
fn whole(v: i32) -> i32 {
    (v >> 16) as i16 as i32
}

fn rot2(u: i32, w: i32, a: i32) -> (i32, i32) {
    if a == 0 {
        return (u, w);
    }
    let t = (a as i16 as f64) * K_TURN;
    let (s, c) = (t.sin(), t.cos());
    let (uf, wf) = (u as f64, w as f64);
    let r0 = (uf * c - wf * s).round_ties_even();
    let r1 = (uf * s + wf * c).round_ties_even();
    (r0 as i32, r1 as i32)
}

/// The sine and cosine of the three turns of a rotation step, taken once for many vertices.
type Trig = [(f64, f64); 3];

fn trig(a: [i32; 3]) -> Trig {
    let mut r = [(0.0, 1.0); 3];
    for i in 0..3 {
        let t = (a[i] as i16 as f64) * K_TURN;
        r[i] = (t.sin(), t.cos());
    }
    r
}

fn rot2t(u: i32, w: i32, a: i32, sc: (f64, f64)) -> (i32, i32) {
    if a == 0 {
        return (u, w);
    }
    let (s, c) = sc;
    let (uf, wf) = (u as f64, w as f64);
    let r0 = (uf * c - wf * s).round_ties_even();
    let r1 = (uf * s + wf * c).round_ties_even();
    (r0 as i32, r1 as i32)
}

fn rot_t(v: [i32; 3], a: [i32; 3], tr: &Trig) -> [i32; 3] {
    let (x1, y1) = rot2t(v[0], v[1], a[0], tr[0]);
    let (y2, z2) = rot2t(y1, v[2], a[2], tr[2]);
    let (x3, z3) = rot2t(x1, z2, a[1], tr[1]);
    [x3, y2, z3]
}

pub fn rot(v: [i32; 3], a0: i32, a1: i32, a2: i32) -> [i32; 3] {
    let (x1, y1) = rot2(v[0], v[1], a0);
    let (y2, z2) = rot2(y1, v[2], a2);
    let (x3, z3) = rot2(x1, z2, a1);
    [x3, y2, z3]
}

pub struct Pic2 {
    pub w: i32,
    pub h: i32,
    pub xo: i32,
    pub yo: i32,
    pub c: Vec<u8>,
    pub d: Vec<u8>,
    /// The picture's shape, of the size of `c`, when it is wanted.
    pub shape: Option<Plane>,
}

impl Pic2 {
    fn new(w: i32, h: i32, xo: i32, yo: i32, fill: u8) -> Pic2 {
        let (w, h) = if (w.max(0) as i64) * (h.max(0) as i64) > (1 << 26) { (0, 0) } else { (w, h) };
        let n = (w.max(0) * h.max(0)) as usize;
        Pic2 { w, h, xo, yo, c: vec![fill; n], d: vec![0u8; n], shape: None }
    }
}

#[derive(Clone)]
pub struct PField {
    pub name: String,
    pub flags: i32,
    pub t: [i32; 3],
    pub m: [i32; 3],
}

pub struct MItem {
    pub model: String,
    pub x: i32,
    pub y: i32,
    pub w: [i32; 3],
    pub a: [i32; 3],
    pub colour: i32,
    pub build: f32,
    pub cloak: bool,
    pub light: [f32; 3],
    pub key: String,
    pub cache: u8,
    pub draw: String,
    pub pieces: Vec<PField>,
}

impl MItem {
    fn has(&self, c: char) -> bool {
        self.draw.contains(c)
    }
    fn id(&self) -> u32 {
        if self.key.starts_with('f') {
            0
        } else {
            self.key.parse::<i64>().map(|v| v as u32).unwrap_or(0)
        }
    }
}

/// A name of an item, decoded.
fn name_of(s: &str) -> String {
    if s.is_ascii() && !s.contains('%') { s.to_string() } else { name_str(&decode_name(s)) }
}

pub fn parse_mitem(f: &[&str]) -> Option<MItem> {
    if f.len() < 17 {
        return None;
    }
    let hex = |s: &str| u32::from_str_radix(s, 16).unwrap_or(0);
    let lt: Vec<f32> = f[13].split(',').map(|s| f32::from_bits(hex(s))).collect();
    if lt.len() < 3 {
        return None;
    }
    let mut pieces = Vec::with_capacity(f.len() - 17);
    for p in &f[17..] {
        let mut q = [""; 8];
        let mut n = 0;
        for (to, of) in q.iter_mut().zip(p.split(',')) {
            *to = of;
            n += 1;
        }
        if n < 8 {
            continue;
        }
        pieces.push(PField {
            name: name_of(q[0]),
            flags: pnum(q[1]),
            t: [pnum(q[2]), pnum(q[3]), pnum(q[4])],
            m: [pnum(q[5]), pnum(q[6]), pnum(q[7])],
        });
    }
    Some(MItem {
        model: name_str(&decode_name(f[1])).to_ascii_lowercase(),
        x: pnum(f[2]),
        y: pnum(f[3]),
        w: [pnum(f[4]), pnum(f[5]), pnum(f[6])],
        a: [pnum(f[7]), pnum(f[8]), pnum(f[9])],
        colour: pnum(f[10]),
        build: f32::from_bits(hex(f[11])),
        cloak: f[12] == "1",
        light: [lt[0], lt[1], lt[2]],
        key: f[14].to_string(),
        cache: f[15].bytes().next().unwrap_or(b'n'),
        draw: f[16].to_string(),
        pieces,
    })
}

/// A piece of the item, in drawing order (last field first).
#[derive(Clone, Copy)]
struct PI {
    mi: usize,
    flags: i32,
}

impl PI {
    fn visible(&self) -> bool {
        self.flags & 1 != 0
    }
    fn kept(&self) -> bool {
        self.flags & 2 != 0
    }
}

struct Posed {
    verts: Vec<Vec<[i32; 3]>>,
    order: Vec<PI>,
    /// The turn of each piece's normals; empty when the shape is not wanted.
    turns: Vec<surface::Turn>,
}

fn pose(m: &Model, it: &MItem, shape: bool) -> Posed {
    let n = m.pieces.len();
    let mut fld: Vec<Option<&PField>> = vec![None; n];
    for f in &it.pieces {
        if let Some(i) = m.find(&f.name) {
            if fld[i].is_none() {
                fld[i] = Some(f);
            }
        }
    }
    // per piece: the three angles of its step and their sines and cosines
    let steps: Vec<([i32; 3], Trig)> = (0..n)
        .map(|qi| {
            let (t, _) = match fld[qi] {
                Some(f) => (f.t, f.m),
                None => ([0; 3], [0; 3]),
            };
            let (mut a0, mut a1, mut a2) = (t[2], t[1], t[0]);
            if m.pieces[qi].parent.is_none() {
                a0 = (a0.wrapping_add(it.a[0])) as i16 as i32;
                a1 = (a1.wrapping_add(it.a[1])) as i16 as i32;
                a2 = (a2.wrapping_add(it.a[2])) as i16 as i32;
            }
            ([a0, a1, a2], trig([a0, a1, a2]))
        })
        .collect();
    let mut verts = Vec::with_capacity(n);
    for p in 0..n {
        let mut out = Vec::with_capacity(m.pieces[p].verts.len());
        for v in &m.pieces[p].verts {
            let mut cur = *v;
            let mut q = Some(p);
            while let Some(qi) = q {
                let piece = &m.pieces[qi];
                if piece.parent.is_none() && qi != 0 {
                    // the siblings of the root are not stepped
                    break;
                }
                let mv = match fld[qi] {
                    Some(f) => f.m,
                    None => [0; 3],
                };
                let r = rot_t(cur, steps[qi].0, &steps[qi].1);
                cur = [
                    r[0].wrapping_add(mv[0]).wrapping_add(piece.offset[0]),
                    r[1].wrapping_add(mv[1]).wrapping_add(piece.offset[1]),
                    r[2].wrapping_add(mv[2]).wrapping_add(piece.offset[2]),
                ];
                q = piece.parent;
            }
            out.push(cur);
        }
        verts.push(out);
    }
    let mut order = Vec::new();
    for f in it.pieces.iter().rev() {
        if let Some(i) = m.find(&f.name) {
            order.push(PI { mi: i, flags: f.flags });
        }
    }
    let mut turns: Vec<surface::Turn> = Vec::new();
    if shape {
        for (i, p) in m.pieces.iter().enumerate() {
            // a piece comes after its parent
            turns.push(match p.parent {
                None if i != 0 => surface::NO_TURN,
                None => surface::turn(&steps[i].1),
                Some(q) => surface::compose(&turns[q], &surface::turn(&steps[i].1)),
            });
        }
    }
    Posed { verts, order, turns }
}

#[inline]
fn proj(v: &[i32; 3]) -> (i32, i32, i32) {
    let px = whole(v[0]);
    let py = whole(v[1]);
    let pz = whole(v[2].wrapping_neg());
    (px, py, pz)
}

fn bounds(p: &Posed, pred: impl Fn(&PI) -> bool, f: impl Fn(i32, i32, i32) -> (i32, i32)) -> (i32, i32, i32, i32) {
    let (mut x0, mut x1, mut y0, mut y1) = (0, 0, 0, 0);
    for pi in &p.order {
        if !pred(pi) {
            continue;
        }
        for v in &p.verts[pi.mi] {
            let (px, py, pz) = proj(v);
            let (qx, qy) = f(px, py, pz);
            x0 = x0.min(qx);
            x1 = x1.max(qx);
            y0 = y0.min(qy);
            y1 = y1.max(qy);
        }
    }
    (x0, y0, x1, y1)
}

/// The row of the shade table for each corner of a piece.
fn shade_of(piece: &crate::formats::Piece, pv: &[[i32; 3]], flags: i32, light: [f32; 3]) -> Vec<u8> {
    let nv = piece.verts.len();
    if flags & 4 == 0 {
        return vec![15u8; nv];
    }
    let start = if piece.selection != -1 { 1 } else { 0 };
    let mut sum = vec![[0f32; 3]; nv];
    let mut cnt = vec![0u32; nv];
    for prim in piece.prims.iter().skip(start) {
        let n = face_normal(pv, &prim.idx, &prim.ext);
        for &i in &prim.idx {
            let i = i as usize;
            if i < nv {
                for k in 0..3 {
                    sum[i][k] += n[k];
                }
                cnt[i] += 1;
            }
        }
    }
    let mut rows = vec![0u8; nv];
    for i in 0..nv {
        let nrm = if cnt[i] > 0 {
            let c = cnt[i] as f32;
            [sum[i][0] / c, sum[i][1] / c, sum[i][2] / c]
        } else {
            [0.0; 3]
        };
        let d = (nrm[0] as f64 * light[0] as f64 + nrm[1] as f64 * light[1] as f64) + nrm[2] as f64 * light[2] as f64;
        rows[i] = (trunc_i32(5.0 * d) & 31) as u8;
    }
    rows
}

#[derive(Clone)]
enum Mode {
    Flat(u8),
    Shaded(u8),
    Tex(Rc<Picture>),
    LitTex(Rc<Picture>),
}

/// A face's paint and whether that is without a texture. Err: draws nothing (a textured face whose frame is missing).
type Painted = Result<(Mode, bool), ()>;

#[derive(Clone, Copy)]
struct FV {
    x: i32,
    y: i32,
    z: i32,
    s: i32,
    /// The normal as `surface::to_fill` gives it.
    n: [i32; 3],
}

fn tex_index(tw: i32, u: i32, v: i32) -> i64 {
    let t = match tw {
        8 | 16 | 32 | 64 | 128 => {
            let lg = tw.trailing_zeros() as i32;
            (v >> (16 - lg)) & !(tw - 1)
        }
        _ => (v >> 16).wrapping_mul(tw),
    };
    ((u >> 16).wrapping_add(t)) as i64
}

/// The normals of a face's corners after the pose, by the corner's place in the face; zero when the shape is not wanted.
fn corners<'a>(m: &'a Model, ps: &'a Posed, piece: usize, face: usize) -> impl Fn(usize) -> [i32; 3] + 'a {
    let of = ps.turns.get(piece).map(|t| (t, m.normals.get_or_init(|| surface::corner_normals(m))));
    move |i| match of {
        Some((t, n)) => surface::to_fill(surface::apply(t, n[piece][face][i])),
        None => [0; 3],
    }
}

/// Whether a face of a piece surely draws nothing in a picture of `f` times the size, whatever its paint.
fn hidden(idx: &[u16], pv: &[[i32; 3]], f: i32) -> bool {
    let mut at = [(0, 0, 0); 8];
    let mut n = 0;
    for v in idx.iter().filter_map(|&i| pv.get(i as usize)) {
        let (px, py, pz) = proj(v);
        let Some(to) = at.get_mut(n) else { return false };
        *to = (f.wrapping_mul(px), f.wrapping_mul(pz).wrapping_sub(f.wrapping_mul(py) >> 1), 0);
        n += 1;
    }
    fine::behind(&at[..n])
}

/// The paint of the last textured face: the next one often has the same.
#[derive(Default)]
struct LastMode<'a>(Option<(&'a String, Painted)>);

impl<'a> LastMode<'a> {
    fn mode(&mut self, r: &mut Renderer, f: &'a crate::formats::Prim, colour: i32, live: bool) -> Painted {
        let Some(name) = &f.tex else { return Ok((Mode::Flat(f.colour as u8), true)) };
        match &self.0 {
            Some((n, m)) if *n == name => m.clone(),
            _ => {
                let m = r.face_mode(&f.tex, f.colour, colour, live);
                self.0 = Some((name, m.clone()));
                m
            }
        }
    }
}

fn fill_face(pic: &mut Pic2, fv: &[FV], mode: &Mode, shade: &[u8], nodepth: bool, bias: i32) {
    if pic.shape.is_some() {
        fill_face_n::<8>(pic, fv, mode, shade, nodepth, bias)
    } else {
        fill_face_n::<4>(pic, fv, mode, shade, nodepth, bias)
    }
}

/// `N` is 4 for the colours alone, or 8 to fill `pic.shape` too.
fn fill_face_n<const N: usize>(pic: &mut Pic2, fv: &[FV], mode: &Mode, shade: &[u8], nodepth: bool, bias: i32) {
    let n = fv.len();
    let tex = match mode {
        Mode::Tex(t) | Mode::LitTex(t) => Some(t.clone()),
        _ => None,
    };
    let mut ev: Vec<EV<N>> = Vec::with_capacity(n);
    for (i, v) in fv.iter().enumerate() {
        let (u, w) = match &tex {
            Some(t) => match i & 3 {
                0 => (0, 0),
                1 => (t.w - 1, 0),
                2 => (t.w - 1, t.h - 1),
                _ => (0, t.h - 1),
            },
            None => (0, 0),
        };
        let all = [v.z, v.s, u, w, v.n[0], v.n[1], v.n[2], 0];
        ev.push(EV { x: v.x, y: v.y, a: std::array::from_fn(|k| all[k]) });
    }
    let clip = Clip { l: 0, t: 0, r: pic.w - 1, b: pic.h - 1 };
    let w = pic.w;
    let (c, d) = (&mut pic.c, &mut pic.d);
    let (normals, heights): (&mut [[i8; 4]], &mut [i16]) = match &mut pic.shape {
        Some(s) if N == 8 => (&mut s.normals, &mut s.heights),
        _ => (&mut [], &mut []),
    };
    // a texture 128 wide into a picture with no depth plane: every span twice, the second time 64 wide (Q5.6)
    let passes: &[i32] = match &tex {
        Some(t) if nodepth && t.w == 128 => &[128, 64],
        _ => &[0],
    };
    for &tw_over in passes {
        fill_spans(&ev, &clip, |x, y, a| {
            let idx = (y * w + x) as usize;
            let zb = (a[0] >> 16) as u8;
            if nodepth || zb >= d[idx] {
                if !nodepth {
                    d[idx] = zb;
                }
                if N == 8 {
                    normals[idx] = surface::from_fill([a[4], a[5], a[6]]);
                    heights[idx] = ((a[0] >> 12) - bias * 16) as i16;
                }
                c[idx] = match mode {
                    Mode::Flat(col) => *col,
                    Mode::Shaded(col) => shade[((((a[1] >> 16) << 8) + *col as i32) as usize) & 8191],
                    Mode::Tex(t) => {
                        let i = tex_index(if tw_over != 0 { tw_over } else { t.w }, a[2], a[3]);
                        if i >= 0 { t.pix.get(i as usize).copied().unwrap_or(0) } else { 0 }
                    }
                    Mode::LitTex(t) => {
                        let i = tex_index(if tw_over != 0 { tw_over } else { t.w }, a[2], a[3]);
                        let texel = if i >= 0 { t.pix.get(i as usize).copied().unwrap_or(0) } else { 0 };
                        if nodepth { texel } else { shade[(texel as i32 + (a[1] >> 16) * 256) as usize & 8191] }
                    }
                };
            }
        });
    }
}


/// What the build effect does to a pixel by its depth.
struct BuildLevels {
    level: u8,
    low: u8,
    /// -2 key, -1 unchanged, else a colour.
    above: i32,
    below: i32,
    between: i32,
    edge: u8,
}

impl BuildLevels {
    #[inline]
    fn of(&self, depth: u8) -> i32 {
        if depth < self.low {
            self.below
        } else if depth >= self.level {
            self.above
        } else {
            self.between
        }
    }
}

fn trunc_i32(v: f64) -> i32 {
    if v.is_nan() || v >= 2147483648.0 || v <= -2147483649.0 {
        i32::MIN
    } else {
        v as i32
    }
}

fn face_normal(p: &[[i32; 3]], own: &[u16], ext: &[u16]) -> [f32; 3] {
    let mut it = own.iter().chain(ext.iter()).copied();
    let (Some(w0), Some(w1), Some(w2)) = (it.next(), it.next(), it.next()) else {
        return [0.0, 1.0, 0.0];
    };
    let (i0, i1, i2) = (w0 as usize, w1 as usize, w2 as usize);
    if i0 == i1 || i0 == i2 || i1 == i2 || i0 >= p.len() || i1 >= p.len() || i2 >= p.len() {
        return [0.0, 1.0, 0.0];
    }
    let mut a = [0f32; 3];
    let mut b = [0f32; 3];
    for k in 0..3 {
        a[k] = p[i0][k].wrapping_sub(p[i1][k]) as f32;
        b[k] = p[i2][k].wrapping_sub(p[i1][k]) as f32;
    }
    let m = |x: f32, y: f32, z: f32, w: f32| -> f32 { ((x as f64) * (y as f64) - (z as f64) * (w as f64)) as f32 };
    let c = [m(a[1], b[2], a[2], b[1]), m(a[2], b[0], a[0], b[2]), m(a[0], b[1], a[1], b[0])];
    let len = ((c[0] as f64) * (c[0] as f64) + (c[1] as f64) * (c[1] as f64) + (c[2] as f64) * (c[2] as f64)).sqrt();
    [(c[0] as f64 / len) as f32, (c[1] as f64 / len) as f32, (c[2] as f64 / len) as f32]
}

impl Renderer {
    /// What a face's texture name stands for, kept by the name as the face gives it.
    fn tex_name(&mut self, name: &str) -> Option<&TexName> {
        if !self.tex_names.contains_key(name) {
            let t = self.tex_lookup(name).map(|(file, entry)| {
                let gaf = self.gaf(&file);
                let n = gaf.as_ref().map(|g| g.entries[entry].frames.len()).unwrap_or(0);
                TexName { file: file.into(), entry, gaf, frames: vec![None; n] }
            });
            self.tex_names.insert(name.to_string(), t);
        }
        self.tex_names.get(name)?.as_ref()
    }

    fn tex_lookup(&mut self, name: &str) -> Option<(String, usize)> {
        if self.tex_index.is_none() {
            let files = self.vfs.list_files("textures");
            let idx = crate::ahead::index(files, |path| self.gaf(path));
            self.tex_index = Some(idx);
        }
        self.tex_index.as_ref().unwrap().get(&name.to_ascii_lowercase()).cloned()
    }

    /// The frame of an animated texture at the clock; None once a non-looping entry has ended.
    fn anim_frame(&mut self, file: &str, entry: usize) -> Option<usize> {
        let g = self.gaf(file)?;
        let e = &g.entries[entry];
        let key = (file.to_string(), entry);
        let st = self.anim.entry(key.clone()).or_insert_with(|| AnimState {
            at: 0,
            frame: 0,
            left: e.frames.first().map(|f| f.1).unwrap_or(0),
            ended: false,
        });
        // advance to the clock lazily: `ended`/`frame`/`left` hold the state at `at`
        let cycle: u64 = e.frames.iter().map(|f| (f.1 as u64).max(1)).sum::<u64>().max(1);
        let mut rem = self.clock.saturating_sub(st.at);
        st.at = st.at.max(self.clock);
        while rem > 0 && !st.ended {
            let cost = (st.left as u64).max(1);
            if rem < cost {
                st.left -= rem as u16;
                break;
            }
            rem -= cost;
            if st.frame + 1 < e.frames.len() {
                st.frame += 1;
                st.left = e.frames[st.frame].1;
            } else if e.looping != 0 {
                st.frame = 0;
                st.left = e.frames[0].1;
                rem %= cycle;
            } else {
                st.ended = true;
            }
        }
        if st.ended {
            None
        } else {
            Some(st.frame)
        }
    }

    /// The texture picture of a face's texture name; None when the face is flat.
    fn texture(&mut self, name: &str, colour: i32, live: bool) -> Option<Rc<Picture>> {
        let t = self.tex_name(name)?;
        let (file, entry, g) = (t.file.clone(), t.entry, t.gaf.clone()?);
        let nf = g.entries[entry].frames.len();
        let frame = if nf == 1 {
            0
        } else if nf == 10 && file.ends_with("/logos.gaf") {
            if colour < 0 || colour >= 10 {
                return None;
            }
            colour as usize
        } else if nf >= 2 {
            if live {
                self.anim_frame(&file, entry)?
            } else {
                0
            }
        } else {
            return None;
        };
        if let Some(Some(p)) = self.tex_names.get(name).and_then(|t| t.as_ref()?.frames.get(frame)) {
            return p.clone();
        }
        let ename = g.entries[entry].name.clone();
        let p = self.gaf_frame(&file, &ename, frame, None);
        if let Some(Some(t)) = self.tex_names.get_mut(name) {
            if let Some(slot) = t.frames.get_mut(frame) {
                *slot = Some(p.clone());
            }
        }
        p
    }

    fn face_mode(&mut self, tex: &Option<String>, colour_word: i32, colour: i32, live: bool) -> Painted {
        // Ok((mode, flat)); Err: draws nothing (a textured face whose frame is missing)
        match tex {
            None => Ok((Mode::Flat(colour_word as u8), true)),
            Some(name) => {
                if self.tex_name(name).is_none() {
                    return Ok((Mode::Flat(209), true));
                }
                match self.texture(name, colour, live) {
                    Some(p) => Ok((Mode::Tex(p), false)),
                    None => Err(()),
                }
            }
        }
    }

    /// Draw faces of the selected pieces, plain mode, into `pic` (origin taken from the picture).
    fn draw_plain(&mut self, pic: &mut Pic2, m: &Model, ps: &Posed, sel: &dyn Fn(&PI) -> bool, bias: i32, colour: i32, live: bool, nodepth: bool) {
        let (xo, yo) = (pic.xo, pic.yo);
        let mut last = LastMode::default();
        for pi in ps.order.iter() {
            if !sel(pi) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            for (pn, prim) in piece.prims.iter().enumerate().skip(start) {
                if hidden(&prim.idx, &ps.verts[pi.mi], 1) {
                    continue;
                }
                let (mode, flat) = match last.mode(self, prim, colour, live) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if !flat && prim.idx.len() != 4 {
                    continue;
                }
                let pv = &ps.verts[pi.mi];
                let normal = corners(m, ps, pi.mi, pn);
                let mut fv = Vec::with_capacity(prim.idx.len());
                for (k, &i) in prim.idx.iter().enumerate() {
                    let v = match pv.get(i as usize) {
                        Some(v) => v,
                        None => continue,
                    };
                    let (px, py, pz) = proj(v);
                    fv.push(FV { x: px + xo, y: pz - (py >> 1) + yo, z: py + bias, s: 0, n: normal(k) });
                }
                fill_face(pic, &fv, &mode, &self.tab.shade, nodepth, bias);
            }
        }
    }

    fn shade_rows(&self, m: &Model, ps: &Posed, pi: &PI, light: [f32; 3]) -> Vec<u8> {
        shade_of(&m.pieces[pi.mi], &ps.verts[pi.mi], pi.flags, light)
    }

    /// An empty shape for a picture of this pose, when it is wanted.
    fn shape_for(ps: &Posed, pic: &Pic2) -> Option<Plane> {
        (!ps.turns.is_empty()).then(|| Plane::new(pic.c.len()))
    }

    /// The picture becomes the kept one of its key.
    fn keep(&mut self, key: &str, pic: Pic2, has_depth: bool, shadow: Option<Shadow>) {
        let k = Kept { w: pic.w, h: pic.h, xo: pic.xo, yo: pic.yo, color: pic.c, depth: pic.d, has_depth, shadow, crisp: self.crisp, shape: pic.shape };
        self.kept.insert(key.to_string(), k);
    }

    /// The shape of a kept picture that was made while none was wanted: this item's, whose pose is the picture's or close to it.
    fn late_shape(&mut self, key: &str, pic: Pic2) {
        let (Some(k), Some(of)) = (self.kept.get(key), pic.shape) else { return };
        let (w, h, dx, dy) = (k.w, k.h, pic.xo - k.xo, pic.yo - k.yo);
        let mut s = Plane::new(k.color.len());
        for y in dy.max(0).min(pic.h)..(h.saturating_add(dy)).min(pic.h) {
            for x in dx.max(0).min(pic.w)..(w.saturating_add(dx)).min(pic.w) {
                let (from, to) = ((y * pic.w + x) as usize, ((y - dy) * w + x - dx) as usize);
                s.normals[to] = of.normals[from];
                s.heights[to] = of.heights[from];
            }
        }
        if let Some(k) = self.kept.get_mut(key) {
            k.shape = Some(s);
        }
    }

    /// The kept picture of an item: lit or plain fills (`l`), doubled and shrunk or at its own size (`a`).
    fn build_kept(&mut self, m: &Model, ps: &Posed, it: &MItem, bias: i32, only_kept: bool, nodepth: bool) -> Pic2 {
        let b = bounds(ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
        let (x0, y0) = (b.0 - 2, b.1 - 2);
        let w = b.2 - x0 + 2;
        let h = b.3 - y0 + 2;
        let (xo, yo) = (-x0, -y0);
        let structure = it.has('s');
        let lit = structure && !it.has('l');
        let doubled = structure && !it.has('a') && !self.crisp;
        // a picture over the plane limit (a doubled picture is built four times as large) is empty
        let scale = if doubled { 4 } else { 1 };
        if (w.max(0) as i64) * (h.max(0) as i64) * scale > (1 << 26) {
            return Pic2::new(0, 0, 0, 0, 1);
        }
        let sel = move |p: &PI| p.visible() && (!only_kept || p.kept());
        if !lit && !doubled {
            let mut pic = Pic2::new(w, h, xo, yo, 1);
            pic.shape = Self::shape_for(ps, &pic);
            self.draw_plain(&mut pic, m, ps, &sel, bias, it.colour, false, nodepth);
            return pic;
        }
        // the fills are lit or plain (`l`), the picture is built at twice the size and shrunk or at its own size (`a`)
        let f = if doubled { 2 } else { 1 };
        let mut big = Pic2::new(f * w, f * h, f * xo, f * yo, 1);
        big.shape = if !doubled {
            Self::shape_for(ps, &big)
        } else if !ps.turns.is_empty() {
            let mut s = std::mem::take(&mut self.scratch[0]);
            s.clear(big.c.len());
            Some(s)
        } else {
            None
        };
        let mut last = LastMode::default();
        for pi in ps.order.iter() {
            if !sel(pi) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let rows = if lit { self.shade_rows(m, ps, pi, it.light) } else { Vec::new() };
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for (pn, prim) in piece.prims.iter().enumerate().skip(start) {
                if hidden(&prim.idx, pv, f) {
                    continue;
                }
                let (mode, flat) = match last.mode(self, prim, it.colour, false) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if !flat && prim.idx.len() != 4 {
                    continue;
                }
                let normal = corners(m, ps, pi.mi, pn);
                let mut fv = Vec::with_capacity(prim.idx.len());
                for (k, &i) in prim.idx.iter().enumerate() {
                    let v = match pv.get(i as usize) {
                        Some(v) => v,
                        None => continue,
                    };
                    let (px, py, pz) = proj(v);
                    let s = rows.get(i as usize).copied().unwrap_or(15) as i32;
                    fv.push(FV {
                        x: f * px + f * xo,
                        y: f * pz - ((f * py) >> 1) + f * yo,
                        z: py + bias,
                        s,
                        n: normal(k),
                    });
                }
                let mode = match mode {
                    Mode::Flat(c) if lit => Mode::Shaded(c),
                    Mode::Tex(t) if lit => Mode::LitTex(t),
                    o => o,
                };
                // an own-size picture without a depth plane is filled with no depth test
                fill_face(&mut big, &fv, &mode, &self.tab.shade, nodepth && !doubled, bias);
            }
        }
        if !doubled {
            return big;
        }
        let mut pic = Pic2::new(w, h, xo, yo, 1);
        let bw = big.w;
        for y in 0..h {
            for x in 0..w {
                let a = big.c[((2 * y) * bw + 2 * x) as usize] as usize;
                let b2 = big.c[((2 * y) * bw + 2 * x + 1) as usize] as usize;
                let c = big.c[((2 * y + 1) * bw + 2 * x) as usize] as usize;
                let d = big.c[((2 * y + 1) * bw + 2 * x + 1) as usize] as usize;
                let p1 = self.tab.blend[256 * a + b2] as usize;
                let p2 = self.tab.blend[256 * c + d] as usize;
                pic.c[(y * w + x) as usize] = self.tab.blend[256 * p1 + p2];
                pic.d[(y * w + x) as usize] = big.d[((2 * y) * bw + 2 * x) as usize];
            }
        }
        if let Some(b) = big.shape.take() {
            let mut s = Plane::new(pic.c.len());
            s.shrink(&b, w as usize, h as usize);
            self.scratch[0] = b;
            pic.shape = Some(s);
        }
        pic
    }

    fn make_shadow(m: &Model, ps: &Posed, kept: &Kept) -> Shadow {
        let b = bounds(ps, |p| p.visible(), |px, py, pz| (px + (py >> 2), pz - (py >> 2)));
        let (x0, y0) = (b.0 - 2, b.1 - 2);
        let w = b.2 - x0 + 2;
        let h = b.3 - y0 + 2;
        let (xo, yo) = (-x0, -y0);
        let mut pic = Pic2::new(w, h, xo, yo, 1);
        let (w, h) = (pic.w, pic.h);
        for pi in ps.order.iter() {
            if !(pi.visible() && pi.kept()) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for prim in piece.prims.iter().skip(start) {
                let mut fv = Vec::with_capacity(prim.idx.len());
                for &i in &prim.idx {
                    if let Some(v) = pv.get(i as usize) {
                        let (px, py, pz) = proj(v);
                        fv.push(FV { x: px + (py >> 2) + xo, y: pz - (py >> 2) + yo, z: py + 25, s: 0, n: [0; 3] });
                    }
                }
                fill_face(&mut pic, &fv, &Mode::Flat(0), &[], false, 25);
            }
        }
        // the kept picture cuts the shadow out
        let dx = 5 + kept.xo - xo;
        let dy = yo - kept.yo;
        let (sr, dr) = if dy < 0 { (-dy, 0) } else { (0, dy) };
        let (sc, dc) = if dx > 0 { (dx, 0) } else { (0, -dx) };
        let n = (kept.w - sc).min(w);
        let mut row = dr;
        let mut r = sr;
        while r < kept.h && row < h {
            for i in 0..n.max(0) {
                if r >= 0 && sc + i >= 0 && sc + i < kept.w {
                    if kept.color[(r * kept.w + sc + i) as usize] != 1 {
                        let lin = row as i64 * w as i64 + dc as i64 + i as i64;
                        if lin >= 0 && (lin as usize) < pic.c.len() {
                            pic.c[lin as usize] = 1;
                        }
                    }
                }
            }
            row += 1;
            r += 1;
        }
        Shadow { w, h, xo, yo, color: pic.c }
    }

    fn build_levels(&self, it: &MItem) -> BuildLevels {
        let ticks = self.tick as u32;
        let id = it.id();
        let a = (id ^ 5).wrapping_add(ticks.wrapping_mul(33) / 30);
        let b = (id ^ 9).wrapping_add(ticks.wrapping_mul(57) / 30);
        let cc = |v: u32| -> u8 {
            if v & 16 != 0 {
                (0xAF - (v & 15)) as u8
            } else {
                (0xA0 + (v & 15)) as u8
            }
        };
        let (c1, c2) = (cc(a), cc(b));
        let alpha = trunc_i32((it.build * 255.0f32) as f64);
        // actions: -2 key, -1 unchanged
        let (level, above, below, between): (u8, i32, i32, i32) = if alpha > 235 {
            ((((alpha - 235) * 255) / 20) as u8, -2, -2, c1 as i32)
        } else if alpha > 200 {
            ((((alpha - 200) * 255) / 35) as u8, -2, -2, c1 as i32)
        } else if alpha > 115 {
            (((((115 - alpha) * 255) / 85) - 1) as u8, -2, c1 as i32, c2 as i32)
        } else if alpha > 30 {
            (((((30 - alpha) * 255) / 85) - 1) as u8, c1 as i32, -1, c2 as i32)
        } else {
            (((alpha * 255) / 30) as u8, -1, -1, c1 as i32)
        };
        BuildLevels { level, low: if level < 4 { 0 } else { level - 4 }, above, below, between, edge: c2 }
    }

    fn build_effect(&self, pic: &mut Pic2, m: &Model, ps: &Posed, it: &MItem, bias: i32) {
        let e = self.build_levels(it);
        let c2 = e.edge;
        for i in 0..pic.c.len() {
            if pic.c[i] == 1 {
                continue;
            }
            let dp = pic.d[i];
            let act = e.of(dp);
            if act == -2 {
                pic.c[i] = 1;
            } else if act >= 0 {
                pic.c[i] = act as u8;
            }
        }
        // the outline
        let (xo, yo) = (pic.xo, pic.yo);
        for pi in ps.order.iter() {
            if !pi.visible() {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for (pn, prim) in piece.prims.iter().enumerate().skip(start) {
                let mut ev: Vec<EV> = Vec::new();
                for &i in prim.idx.iter() {
                    if let Some(v) = pv.get(i as usize) {
                        let (px, py, pz) = proj(v);
                        ev.push(EV { x: px + xo, y: pz - (py >> 1) + yo, a: [py + bias, 0, 0, 0] });
                    }
                }
                if ev.is_empty() {
                    continue;
                }
                let first = ev[0];
                ev.push(first);
                let normal = surface::from_fill(corners(m, ps, pi.mi, pn)(0).map(|v| v << 16));
                edge_walk(&ev, |y, lx, lz, rx, rz| {
                    if lx < rx {
                        for &(x, z) in &[(lx, lz), (rx, rz)] {
                            if x >= 0 && x < pic.w && y >= 0 && y < pic.h {
                                let idx = (y * pic.w + x) as usize;
                                let zb = (z >> 16) as u8;
                                if pic.d[idx] <= zb {
                                    pic.c[idx] = c2;
                                    pic.d[idx] = zb;
                                    if let Some(s) = &mut pic.shape {
                                        s.normals[idx] = normal;
                                        s.heights[idx] = ((z >> 12) - bias * 16) as i16;
                                    }
                                }
                            }
                        }
                    }
                });
            }
        }
    }

    pub fn model_item(&mut self, tname: &str, clip: &Clip, f: &[&str], tick: i32, cargos: &[Vec<&str>]) {
        let (lift, fall) = match self.pose.take() {
            Some(Pose::Lift(up)) => (up, None),
            Some(Pose::Fall(f)) => (0, Some(f)),
            Some(Pose::Sway(s)) if s.abs() >= 0.5 / self.detail as f32 => (0, Some(Fall { sway: s, ..Default::default() })),
            Some(Pose::Sway(_)) | None => (0, None),
        };
        let marks = std::mem::take(&mut self.cargo_marks);
        let clip = if lift != 0 || fall.is_some() { &self.view.unwrap_or(*clip) } else { clip };
        let mut it = match parse_mitem(f) {
            Some(i) => i,
            None => return,
        };
        let m = match self.model(&it.model) {
            Some(m) => m,
            None => {
                self.fake_fill(tname, it.x.wrapping_sub(90), it.y.wrapping_sub(90), it.x.wrapping_add(90), it.y.wrapping_add(90));
                return;
            }
        };
        self.tick = tick;
        if self.detail > 1 && tname == "screen" {
            let shape = self.surface.is_some();
            return self.fine_model(clip, it, &m, shape, lift, fall, (cargos, &marks));
        }
        let bias = if it.has('h') { 125 } else { 50 };
        let shape = self.surface.is_some() && tname == "screen";
        let mut ps = pose(&m, &it, shape);
        if let Some(f) = &fall {
            f.turn(&mut ps.verts, &mut ps.turns);
            if it.cache == b'n' {
                // the picture its key holds is of an earlier item
                self.kept.remove(&it.key);
            }
        }
        let ps = ps;
        let structure = it.has('s');
        let build = it.build.to_bits() != 0;
        // `cache` `-` with neither `s` nor `z`: no picture, so no shadow, and every visible piece of the item is drawn live
        let nokept = it.cache == b'-' && !structure && !it.has('z');
        let own_noz = (!it.has('z') && !build) || nokept;
        // a `k` item, or one with `p`, takes the path of the picture the key holds before it
        let noz = match self.kept.get(&it.key) {
            Some(k) if fall.is_none() && !nokept && it.cache != b'n' && it.cache != b'-' => !k.has_depth,
            _ => own_noz,
        };
        let key = if it.cache == b'-' || fall.is_some() { "\u{0}-".to_string() } else { it.key.clone() };
        let other = structure && !it.has('a') && self.kept.get(&key).is_some_and(|k| k.crisp != self.crisp);
        if !nokept && (other || it.cache == b'n' || it.cache == b'-' || fall.is_some() || !self.kept.contains_key(&key)) {
            let mut pic = self.build_kept(&m, &ps, &it, bias, !build, noz);
            if let Some(f) = &fall {
                f.burn(&self.tab.shade, &mut pic.c);
            }
            self.keep(&key, pic, !noz, None);
        } else if shape && !nokept && self.kept.get(&key).is_some_and(|k| k.shape.is_none()) {
            let pic = self.build_kept(&m, &ps, &it, bias, !build, noz);
            self.late_shape(&key, pic);
        }
        let wy = whole(it.w[1]);
        let sea = match self.cur_map.clone() {
            Some(mn) => self.map(&mn).map(|mp| mp.sea).unwrap_or(0),
            None => 0,
        };
        let tab = self.tab.clone();
        let (blend, tint) = (&tab.blend, &tab.tint);
        self.with_target(tname, |this, mut t| {
        // 1. the shadow
        if !it.has('n') && !nokept && !this.flat_shadows {
            // one kept from before could be out of date when they are drawn again
            if let Some(k) = this.kept.get_mut(&key) {
                k.shadow = None;
            }
        } else if !it.has('n') && !nokept {
            let g = match &this.cur_map {
                Some(mn) => {
                    let mn = mn.clone();
                    this.map(&mn).map(|mp| mp.ground(it.w[0], it.w[2])).unwrap_or(-1)
                }
                // no `terrain` item: the stored frames of the made lists put the shadow as if `G >> 1` were 0, not -1 (SPEC-QUESTIONS.md)
                None => 0,
            };
            let sx = it.x.wrapping_add(5);
            let sy = it.y.wrapping_add(wy >> 1).wrapping_sub(g >> 1);
            if it.has('h') && !noz {
                let k = &this.kept[&key];
                let mut c = vec![1u8; k.color.len()];
                for i in 0..k.color.len() {
                    if k.color[i] != 1 && k.depth[i] > 125 {
                        c[i] = 0;
                    }
                }
                blit_plane_blend(&mut t, clip, blend, &c, k.w, k.h, k.xo, k.yo, sx, sy);
            } else if structure && !(noz && it.has('h')) {
                if it.has('u') || wy >= sea {
                    if it.has('r') || this.kept[&key].shadow.is_none() {
                        let sh = {
                            let k = &this.kept[&key];
                            Self::make_shadow(&m, &ps, k)
                        };
                        this.kept.get_mut(&key).unwrap().shadow = Some(sh);
                    }
                    let k = &this.kept[&key];
                    let sh = k.shadow.as_ref().unwrap();
                    blit_plane_blend(&mut t, clip, blend, &sh.color, sh.w, sh.h, sh.xo, sh.yo, sx, sy);
                }
            } else if !it.has('v') {
                let k = &this.kept[&key];
                let d = sea - wy;
                let mut c = vec![1u8; k.color.len()];
                for i in 0..k.color.len() {
                    if k.color[i] != 1 {
                        c[i] = 0;
                        if !noz && d > 0 && k.depth[i] <= ((d + bias) as u8) {
                            c[i] = 1;
                        }
                    }
                }
                blit_plane_blend(&mut t, clip, blend, &c, k.w, k.h, k.xo, k.yo, sx, sy);
            }
        }
        // the rest is drawn higher
        it.w[1] = it.w[1].wrapping_add(lift.wrapping_shl(16));
        it.y = it.y.wrapping_add(wy >> 1).wrapping_sub(whole(it.w[1]) >> 1);
        let wy = whole(it.w[1]);
        // `p`: the kept picture of the key is made again from this item, the shadow picture is kept
        if it.has('p') && !nokept && fall.is_none() {
            let pic = this.build_kept(&m, &ps, &it, bias, !build, noz);
            let shadow = this.kept.get_mut(&key).and_then(|k| k.shadow.take());
            this.keep(&key, pic, !noz, shadow);
        }
        // cargo items
        struct Cg {
            it: MItem,
            ps: Posed,
            m: Rc<Model>,
            mark: u8,
        }
        let mut cgs: Vec<Cg> = Vec::new();
        for (i, c) in cargos.iter().enumerate() {
            if c.len() < 6 {
                continue;
            }
            if nokept {
                continue;
            }
            if let Some(mut ci) = parse_mitem(&c[6..]) {
                ci.w[1] = ci.w[1].wrapping_add(lift.wrapping_shl(16));
                if let Some(cm) = this.model(&ci.model) {
                    let cps = pose(&cm, &ci, shape);
                    cgs.push(Cg { it: ci, ps: cps, m: cm, mark: marks.get(i).copied().unwrap_or(0) });
                }
            }
        }
        if noz {
            // a model without `z` and with `build` 00000000: the kept picture, then the live pieces straight on the target
            if !nokept {
                let k = &this.kept[&key];
                if it.cloak {
                    blit_plane_blend(&mut t, clip, blend, &k.color, k.w, k.h, k.xo, k.yo, it.x, it.y);
                } else {
                    blit_plane_copy(&mut t, clip, &k.color, k.w, k.h, k.xo, k.yo, it.x, it.y);
                }
                if let (true, Some(s), Some(p)) = (shape, &mut this.surface, &k.shape) {
                    s.place(clip, &k.color, p, k.w, k.h, (it.x.wrapping_sub(k.xo), it.y.wrapping_sub(k.yo)), it.w[1] >> 12);
                }
            }
            let (sx, sy) = this.scroll;
            this.draw_live_noz(&mut t, clip, &m, &ps, &it, sx, sy, nokept);
            for cg in &cgs {
                let own = this.surface.as_mut().map(|s| {
                    let own = s.mark;
                    s.mark = if cg.mark != 0 { cg.mark } else { own };
                    own
                });
                this.draw_live_noz(&mut t, clip, &cg.m, &cg.ps, &cg.it, sx, sy, true);
                if let (Some(s), Some(own)) = (&mut this.surface, own) {
                    s.mark = own;
                }
            }
            return;
        }
        // 2. the composite
        let k = &this.kept[&key];
        let mb = bounds(&ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
        let mut rect = (-k.xo, -k.yo, -k.xo + k.w, -k.yo + k.h);
        let mrect = (mb.0 - 2, mb.1 - 2, mb.2 + 2, mb.3 + 2);
        rect = (rect.0.min(mrect.0), rect.1.min(mrect.1), rect.2.max(mrect.2), rect.3.max(mrect.3));
        for cg in &cgs {
            let cb = bounds(&cg.ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
            let d = [cg.it.w[0].wrapping_sub(it.w[0]), cg.it.w[1].wrapping_sub(it.w[1]), cg.it.w[2].wrapping_sub(it.w[2])];
            let (mx, my) = (whole(d[0]), whole(d[2]) - (whole(d[1]) >> 1));
            let r = (cb.0 - 2 + mx, cb.1 - 2 + my, cb.2 + 2 + mx, cb.3 + 2 + my);
            rect = (rect.0.min(r.0), rect.1.min(r.1), rect.2.max(r.2), rect.3.max(r.3));
        }
        let cw = rect.2 - rect.0;
        let ch = rect.3 - rect.1;
        if (cw.max(0) as i64) * (ch.max(0) as i64) > (1 << 26) {
            return;
        }
        let mut comp = Pic2::new(cw, ch, -rect.0, -rect.1, 1);
        // with nothing to add to the kept picture, its own shape is the composite's
        let same = cw == k.w && ch == k.h;
        let alone = same && !build && cgs.is_empty() && ps.order.iter().all(|p| !p.visible() || p.kept());
        if shape && !(alone && k.shape.is_some()) {
            let mut s = std::mem::take(&mut this.scratch[1]);
            match &k.shape {
                Some(of) if same => s.copy(of),
                _ => s.clear(comp.c.len()),
            }
            comp.shape = Some(s);
        }
        {
            let (kx, ky) = (comp.xo - k.xo, comp.yo - k.yo);
            if cw == k.w && ch == k.h {
                comp.c.copy_from_slice(&k.color);
                comp.d.copy_from_slice(&k.depth);
            } else {
                for y in 0..k.h {
                    for x in 0..k.w {
                        let (dx, dy) = (x + kx, y + ky);
                        if dx < 0 || dy < 0 || dx >= cw || dy >= ch {
                            continue;
                        }
                        let (si, di) = ((y * k.w + x) as usize, (dy * cw + dx) as usize);
                        if k.color[si] != 1 {
                            comp.c[di] = k.color[si];
                            if let (Some(to), Some(of)) = (&mut comp.shape, &k.shape) {
                                to.normals[di] = of.normals[si];
                                to.heights[di] = of.heights[si];
                            }
                        }
                        if k.depth[si] != 1 {
                            comp.d[di] = k.depth[si];
                        }
                    }
                }
            }
        }
        // 3. the build effect
        if build && !this.whole {
            this.build_effect(&mut comp, &m, &ps, &it, bias);
        }
        // 4. the live pieces
        if !structure || !build {
            let sel = move |p: &PI| p.visible() && (build || !p.kept());
            this.draw_plain(&mut comp, &m, &ps, &sel, bias, it.colour, true, false);
        }
        // 5. the cargo
        for cg in &cgs {
            let cb = bounds(&cg.ps, |p| p.visible(), |px, py, pz| (px, pz - (py >> 1)));
            let (x0, y0) = (cb.0 - 2, cb.1 - 2);
            let (w, h) = (cb.2 - x0 + 2, cb.3 - y0 + 2);
            if (w.max(0) as i64) * (h.max(0) as i64) > (1 << 26) {
                // over the plane limit the picture is empty, and still replaces the one of its key (Q5.2)
                this.keep(&cg.it.key, Pic2::new(0, 0, 0, 0, 1), true, None);
                continue;
            }
            let mut cp = Pic2::new(w, h, -x0, -y0, 1);
            cp.shape = Self::shape_for(&cg.ps, &cp);
            let sel = |p: &PI| p.visible();
            let cbias = if cg.it.has('h') { 125 } else { 50 };
            this.draw_plain(&mut cp, &cg.m, &cg.ps, &sel, cbias, cg.it.colour, false, false);
            if cg.it.build.to_bits() != 0 && !this.whole && cg.mark == 0 {
                this.build_effect(&mut cp, &cg.m, &cg.ps, &cg.it, cbias);
            }
            let d = [cg.it.w[0].wrapping_sub(it.w[0]), cg.it.w[1].wrapping_sub(it.w[1]), cg.it.w[2].wrapping_sub(it.w[2])];
            let (ddx, ddy, ddz) = (whole(d[0]), whole(d[1]), whole(d[2]));
            let ex = comp.xo - cp.xo + ddx;
            let ey = comp.yo - cp.yo + (ddz - (ddy >> 1));
            let skip = ex < 0 || ey < 0;
            for j in 0..if skip { 0 } else { cp.h } {
                for i in 0..cp.w {
                    let si = (j * cp.w + i) as usize;
                    if cp.c[si] == 1 {
                        continue;
                    }
                    let (dx, dy) = (i + ex, j + ey);
                    if dx >= comp.w || dy >= comp.h {
                        continue;
                    }
                    let di = (dy * comp.w + dx) as usize;
                    let sum = cp.d[si] as i32 + ddy;
                    if comp.d[di] as i32 <= sum {
                        comp.c[di] = cp.c[si];
                        comp.d[di] = sum as u8;
                        if let (Some(to), Some(of)) = (&mut comp.shape, &cp.shape) {
                            to.normals[di] = of.normals[si];
                            if cg.mark != 0 && of.normals[si] != [0; 4] {
                                to.normals[di][3] = cg.mark as i8;
                            }
                            to.heights[di] = (of.heights[si] as i32 + (d[1] >> 12)) as i16;
                        }
                    }
                }
            }
            // the cargo's picture becomes the kept picture of its key, drawn or not (Q5.2)
            this.keep(&cg.it.key, cp, true, None);
        }
        // 6. the water
        let d = sea - wy;
        if d > 0 {
            let level = (d + bias) as u8;
            for i in 0..comp.c.len() {
                if comp.d[i] <= level {
                    if it.has('t') {
                        if comp.c[i] != 1 {
                            comp.c[i] = tint[comp.c[i] as usize];
                        }
                    } else {
                        comp.c[i] = 1;
                    }
                }
            }
        }
        if it.has('h') {
            for i in 0..comp.c.len() {
                if comp.d[i] <= 125 {
                    comp.c[i] = 1;
                }
            }
        }
        // 7. the picture is drawn
        if it.cloak {
            blit_plane_blend(&mut t, clip, blend, &comp.c, comp.w, comp.h, comp.xo, comp.yo, it.x, it.y);
        } else {
            blit_plane_copy(&mut t, clip, &comp.c, comp.w, comp.h, comp.xo, comp.yo, it.x, it.y);
        }
        if let (true, Some(s)) = (shape, &mut this.surface) {
            if let Some(p) = comp.shape.as_ref().or(this.kept[&key].shape.as_ref()) {
                s.place(clip, &comp.c, p, comp.w, comp.h, (it.x.wrapping_sub(comp.xo), it.y.wrapping_sub(comp.yo)), it.w[1] >> 12);
            }
            if let Some(p) = comp.shape {
                this.scratch[1] = p;
            }
        }
        });
    }

    /// The visible live pieces (all visible pieces of a cargo) of a model without `z`, drawn on the target.
    fn draw_live_noz(&mut self, t: &mut Target, clip: &Clip, m: &Model, ps: &Posed, it: &MItem, sx: i32, sy: i32, all: bool) {
        let (wx, wy, wz) = (it.w[0], it.w[1], it.w[2]);
        let live = it.has('m');
        for pi in ps.order.iter() {
            if !pi.visible() || (!all && pi.kept()) {
                continue;
            }
            let piece = &m.pieces[pi.mi];
            let start = if piece.selection != -1 { 1 } else { 0 };
            let pv = &ps.verts[pi.mi];
            for (pn, prim) in piece.prims.iter().enumerate().skip(start) {
                let pts: Vec<(i32, i32)> = prim
                    .idx
                    .iter()
                    .filter_map(|&i| pv.get(i as usize))
                    .map(|v| {
                        (
                            128 + whole(v[0].wrapping_add(wx).wrapping_sub(sx.wrapping_shl(16))),
                            32 + whole(wz.wrapping_sub(v[2]).wrapping_sub(sy.wrapping_shl(16)))
                                - (whole(v[1].wrapping_add(wy)) >> 1),
                        )
                    })
                    .collect();
                let (flat, tex) = match &prim.tex {
                    None => (Some(prim.colour as u8), None),
                    Some(name) => {
                        if self.tex_name(name).is_none() {
                            (Some(209u8), None)
                        } else {
                            match self.texture(name, it.colour, live) {
                                Some(p) => (None, Some(p)),
                                None => continue,
                            }
                        }
                    }
                };
                if flat.is_none() && pts.len() != 4 {
                    continue;
                }
                draw_screen_face(t, clip, &pts, flat, tex.as_deref());
                if let (false, Some(s)) = (ps.turns.is_empty(), &mut self.surface) {
                    let normal = corners(m, ps, pi.mi, pn);
                    let of = prim.idx.iter().enumerate().filter_map(|(k, &i)| Some((normal(k), pv.get(i as usize)?[1].wrapping_add(wy))));
                    shape_screen_face(s, (t.w, t.h), clip, &pts, of);
                }
            }
        }
    }

    pub fn fly_item(&mut self, kind: &str, tname: &str, clip: &Clip, f: &[&str]) {
        let a = |i: usize| -> i32 { f.get(i).map(|s| pnum(s)).unwrap_or(0) };
        // returns (piece spec, colour, offset, turn, extra start)
        let (pspec, colour, o, turn, vstart) = match kind {
            "projectile" => {
                if f.len() < 7 || f[4] == "-" {
                    return;
                }
                (f[0], 0, [a(1), a(2), a(3)], [a(4), a(5), a(6)], 7)
            }
            "debris" => {
                if f.len() < 8 {
                    return;
                }
                (f[0], a(1), [a(2), a(3), a(4)], [a(5), a(6), a(7)], 8)
            }
            _ => {
                if f.len() < 7 + 8 {
                    return;
                }
                (f[0], 0, [a(1), a(2), a(3)], [a(4), a(5), a(6)], 7)
            }
        };
        let point = |v: [i32; 3]| -> (i32, i32) {
            let r = rot(v, turn[0], turn[1], turn[2]);
            (
                whole(r[0].wrapping_add(o[0])) + 128,
                whole(o[2].wrapping_sub(r[2])) - (whole(r[1].wrapping_add(o[1])) >> 1) + 32,
            )
        };
        let shape = self.surface.is_some() && tname == "screen";
        let fine = self.detail > 1 && tname == "screen";
        // a corner of a face drawn at the finer detail
        let corner = |v: [i32; 3], n: [i32; 3]| {
            let r = rot(v, turn[0], turn[1], turn[2]);
            ([r[0].wrapping_add(o[0]), r[1].wrapping_add(o[1]), o[2].wrapping_sub(r[2])], n)
        };
        let turned = surface::turn(&trig(turn));
        let up = |v: [i32; 3]| rot(v, turn[0], turn[1], turn[2])[1].wrapping_add(o[1]);
        // at the finer detail the screen is not drawn on as a target
        self.with_target(if fine { "\u{0}fine" } else { tname }, |this, mut t| {
        if kind == "shard" {
            let verts: Vec<[i32; 3]> = (0..8)
                .map(|i| {
                    let p: Vec<i32> = f[vstart + i].split(',').map(pnum).collect();
                    [p.get(0).copied().unwrap_or(0), p.get(1).copied().unwrap_or(0), p.get(2).copied().unwrap_or(0)]
                })
                .collect();
            let faces: [[usize; 4]; 6] = [[1, 2, 3, 4], [3, 2, 7, 6], [1, 4, 5, 8], [2, 1, 8, 7], [4, 3, 6, 5], [5, 6, 7, 8]];
            let flat = pspec.strip_prefix('#').or_else(|| pspec.strip_prefix("%23")).map(|s| pnum(s) as u8);
            let tex = if flat.is_none() { this.picture(pspec) } else { None };
            #[cfg(feature = "testhooks")]
            let flat = if flat.is_none() && tex.is_none() && this.fake.is_some() {
                Some(std::env::var("RASTER_MARK").ok().and_then(|s| s.parse().ok()).unwrap_or(254u8))
            } else {
                flat
            };
            if flat.is_none() && tex.is_none() {
                return;
            }
            let mut cells = Vec::new();
            for fc in faces.iter() {
                if fine {
                    let v = fc.map(|i| verts[i - 1]);
                    let n = surface::to_fill(surface::apply(&turned, surface::unit(surface::area(&v))));
                    let mode = match (flat, &tex) {
                        (None, Some(p)) => fine::Paint::Tex(p),
                        _ => fine::Paint::Flat(flat.unwrap_or(0)),
                    };
                    this.fine_flying(clip, &v.map(|v| corner(v, n)), &mode, &mut cells);
                    continue;
                }
                let pts: Vec<(i32, i32)> = fc.iter().map(|&i| point(verts[i - 1])).collect();
                #[cfg(feature = "testhooks")]
                if std::env::var_os("RASTER_SHARDDBG").is_some() {
                    eprintln!("shard {} face {:?} pts {:?}", pspec, fc, pts);
                }
                draw_screen_face(&mut t, clip, &pts, flat, tex.as_deref());
                if let (true, Some(s)) = (shape, &mut this.surface) {
                    let v = fc.map(|i| verts[i - 1]);
                    let n = surface::to_fill(surface::apply(&turned, surface::unit(surface::area(&v))));
                    shape_screen_face(s, (t.w, t.h), clip, &pts, v.iter().map(|v| (n, up(*v))));
                }
            }
            if !cells.is_empty() {
                let mark = this.surface.as_ref().map_or(0, |s| s.mark);
                this.stamp(Stamp::Cells { of: cells, mark });
            }
            return;
        }
        // projectile / debris: <model>:<piece>
        let (mname, pname) = match pspec.rsplit_once(':') {
            Some(v) => v,
            None => {
                return;
            }
        };
        let mname = name_str(&decode_name(mname)).to_ascii_lowercase();
        let pname = name_str(&decode_name(pname));
        let model = match this.model(&mname) {
            Some(m) => m,
            None => {
                return;
            }
        };
        let pi = match model.find(&pname) {
            Some(i) => i,
            None => {
                return;
            }
        };
        if fine {
            return this.fine_piece(clip, &model, pi, colour, turn, o);
        }
        let piece = &model.pieces[pi];
        let start = if piece.selection != -1 { 1 } else { 0 };
        for (pn, prim) in piece.prims.iter().enumerate().skip(start) {
            let pts: Vec<(i32, i32)> = prim
                .idx
                .iter()
                .filter_map(|&i| piece.verts.get(i as usize))
                .map(|v| point(*v))
                .collect();
            let (flat, tex) = match &prim.tex {
                None => (Some(prim.colour as u8), None),
                Some(name) => {
                    if this.tex_name(name).is_none() {
                        (Some(209u8), None)
                    } else {
                        match this.texture(name, colour, true) {
                            Some(p) => (None, Some(p)),
                            None => continue,
                        }
                    }
                }
            };
            if flat.is_none() && pts.len() != 4 {
                continue;
            }
            draw_screen_face(&mut t, clip, &pts, flat, tex.as_deref());
            if let (true, Some(s)) = (shape, &mut this.surface) {
                let normals = &model.normals.get_or_init(|| surface::corner_normals(&model))[pi][pn];
                let of = prim.idx.iter().zip(normals).filter_map(|(&i, n)| {
                    let v = piece.verts.get(i as usize)?;
                    Some((surface::to_fill(surface::apply(&turned, *n)), up(*v)))
                });
                shape_screen_face(s, (t.w, t.h), clip, &pts, of);
            }
        }
        });
    }
}

fn draw_screen_face(t: &mut Target, clip: &Clip, pts: &[(i32, i32)], flat: Option<u8>, tex: Option<&Picture>) {
    // Pixels off the plane are not in the frame: cut the area to it only to bound the work.
    let rows = clip.b.wrapping_sub(clip.t);
    let full = clip;
    let clip = &Clip { l: clip.l.max(0), t: clip.t.max(0), r: clip.r.min(t.w), b: clip.b.min(t.h) };
    match (flat, tex) {
        (Some(c), _) => {
            let ev: Vec<EV> = pts.iter().map(|&(x, y)| EV { x, y, a: [0; 4] }).collect();
            fill_spans_x(&ev, if (0..=1 << 16).contains(&rows) { full } else { clip }, clip.l, clip.r, |x, y, _| t.set(x, y, c));
        }
        (None, Some(p)) => {
            let ev: Vec<EV> = pts
                .iter()
                .enumerate()
                .map(|(i, &(x, y))| {
                    let (u, v) = match i & 3 {
                        0 => (0, 0),
                        1 => (p.w - 1, 0),
                        2 => (p.w - 1, p.h - 1),
                        _ => (0, p.h - 1),
                    };
                    EV { x, y, a: [0, 0, u, v] }
                })
                .collect();
            fill_spans_x(&ev, if (0..=1 << 16).contains(&rows) { full } else { clip }, clip.l, clip.r, |x, y, a| {
                let i = tex_index(p.w, a[2], a[3]);
                if i >= 0 {
                    if let Some(&b) = p.pix.get(i as usize) {
                        t.set(x, y, b);
                    }
                }
            });
        }
        _ => {}
    }
}

/// The shape of a face that `draw_screen_face` drew on the screen (of `size`): each corner's normal and height (16.16).
fn shape_screen_face(s: &mut Surface, size: (i32, i32), clip: &Clip, pts: &[(i32, i32)], of: impl Iterator<Item = ([i32; 3], i32)>) {
    let ev: Vec<EV> = pts.iter().zip(of).map(|(&(x, y), (n, up))| EV { x, y, a: [n[0], n[1], n[2], (up >> 12).clamp(-16000, 16000)] }).collect();
    // the rows and columns as `draw_screen_face` cuts them
    let rows = clip.b.wrapping_sub(clip.t);
    let cut = Clip { l: clip.l.max(0), t: clip.t.max(0), r: clip.r.min(size.0), b: clip.b.min(size.1) };
    fill_spans_x(&ev, if (0..=1 << 16).contains(&rows) { clip } else { &cut }, cut.l, cut.r, |x, y, a| {
        s.set(x, y, surface::from_fill([a[0], a[1], a[2]]), a[3] >> 16);
    });
}

/// The left/right edge walk of the outline: all rows from the least y to the greatest y exclusive, no clipping.
fn edge_walk<F: FnMut(i32, i32, i32, i32, i32)>(v: &[EV], mut f: F) {
    if v.len() < 2 {
        return;
    }
    let (mut ymin, mut ymax) = (v[0].y, v[0].y);
    let (mut imin, mut imax) = (0, 0);
    for (i, p) in v.iter().enumerate() {
        if p.y < ymin {
            ymin = p.y;
            imin = i;
        }
        if p.y > ymax {
            ymax = p.y;
            imax = i;
        }
    }
    if ymax <= ymin {
        return;
    }
    // the rows are bounded: a polygon taller than this is not a thing the frame can show
    let n = (ymax.checked_sub(ymin).unwrap_or(1 << 20) as usize).min(1 << 20);
    let mut left: Vec<Option<(i32, i32)>> = vec![None; n];
    let mut right: Vec<Option<(i32, i32)>> = vec![None; n];
    for side in 0..2 {
        let rows = if side == 0 { &mut left } else { &mut right };
        let step: isize = if side == 0 { -1 } else { 1 };
        let mut i = imin;
        let mut cnt = 0usize;
        while i != imax {
            let j = ((i as isize + step).rem_euclid(v.len() as isize)) as usize;
            let (p, q) = (&v[i], &v[j]);
            if p.y < q.y {
                let dy = q.y.wrapping_sub(p.y);
                let dx = (q.x.wrapping_sub(p.x).wrapping_shl(16)).wrapping_div(dy);
                let dz = (q.a[0].wrapping_shl(16).wrapping_sub(p.a[0].wrapping_shl(16))).wrapping_div(dy);
                for k in 0..q.y.wrapping_sub(p.y) {
                    if cnt >= n {
                        break;
                    }
                    let x = (p.x.wrapping_shl(16).wrapping_add(0xFFFF).wrapping_add(k.wrapping_mul(dx))) >> 16;
                    let z = p.a[0].wrapping_shl(16).wrapping_add(k.wrapping_mul(dz));
                    rows[cnt] = Some((x, z));
                    cnt += 1;
                }
            }
            if cnt >= n {
                break;
            }
            i = j;
        }
    }
    for r in 0..n {
        if let (Some((lx, lz)), Some((rx, rz))) = (left[r], right[r]) {
            f(ymin + r as i32, lx, lz, rx, rz);
        }
    }
}

/// A plane drawn as a `sprite_blend` of key 1.
fn blit_plane_blend(t: &mut Target, clip: &Clip, blend: &[u8], c: &[u8], w: i32, h: i32, xo: i32, yo: i32, x: i32, y: i32) {
    let ox = x.wrapping_sub(xo);
    let oy = y.wrapping_sub(yo);
    for ty in clip.t.max(oy).max(0)..(clip.b.wrapping_add(1)).min(oy.wrapping_add(h)).min(t.h) {
        for tx in clip.l.max(ox).max(0)..(clip.r.wrapping_add(1)).min(ox.wrapping_add(w)).min(t.w) {
            let s = c[((ty - oy) * w + (tx - ox)) as usize];
            if s != 1 {
                let di = (ty * t.w + tx) as usize;
                t.pix[di] = blend[s as usize * 256 + t.pix[di] as usize];
            }
        }
    }
}

/// A plane drawn as a `sprite` of key 1.
fn blit_plane_copy(t: &mut Target, clip: &Clip, c: &[u8], w: i32, h: i32, xo: i32, yo: i32, x: i32, y: i32) {
    let ox = x.wrapping_sub(xo);
    let oy = y.wrapping_sub(yo);
    for ty in clip.t.max(oy).max(0)..(clip.b.wrapping_add(1)).min(oy.wrapping_add(h)).min(t.h) {
        for tx in clip.l.max(ox).max(0)..(clip.r.wrapping_add(1)).min(ox.wrapping_add(w)).min(t.w) {
            let s = c[((ty - oy) * w + (tx - ox)) as usize];
            if s != 1 {
                t.pix[(ty * t.w + tx) as usize] = s;
            }
        }
    }
}

