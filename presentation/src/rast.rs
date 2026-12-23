//! The kept picture of a structure as the host builds it (specs/host-display.md, 4.1 "Palette and tables" and 4.7 "The picture of a
//! model", the lit mode): the big picture at twice the size drawn with the shaded and the lit textured fills, shrunk with the blend
//! table. 4.C.6a needs it for the length of a shadow picture: the kept picture cuts the shadow where its pixel is not the key 1,
//! and whether a shrunk pixel is the key depends on the colours of its four big pixels.

use crate::formats::{Gaf, Piece};
use crate::math::sqrt;
use crate::mem::*;

const ST: usize = R_C + 0x80; // [0] the blend table, [1] the shade table, [2] state (0 not built, 1 ready, 2 failed), [3] texture cache
const TC_SLOTS: usize = 1024;

pub const KEY: u32 = 1;

/// A match start: the permanent arena is gone, so are the tables and the textures found.
pub unsafe fn reset() {
    for i in 0..4 {
        w32(ST + i * 4, 0);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The tables (4.1): the blend table is the file `palettes/palette.alp` (or made as 4.1 says), the shade table is made from the palette.

struct Nt {
    pal: usize,
    ord: usize, // 256 bytes: the palette index of each position of the brightness order
    sum: usize, // 256 i32: the sums
}

#[inline(never)]
unsafe fn nearest(t: &Nt, r: i32, g: i32, b: i32) -> u32 {
    let s = r + g + b;
    let mut best = u32::MAX;
    let mut bd = i32::MAX;
    let mut above = u32::MAX;
    for p in 0..256usize {
        let sm = ri32(t.sum + p * 4);
        let i = r8(t.ord + p);
        if sm > s + 40 {
            if above == u32::MAX {
                above = i;
            }
            break;
        }
        if sm >= s - 40 {
            let dr = r8(t.pal + 4 * i as usize) as i32 - r;
            let dg = r8(t.pal + 4 * i as usize + 1) as i32 - g;
            let db = r8(t.pal + 4 * i as usize + 2) as i32 - b;
            let d = dr * dr + dg * dg + db * db;
            if d < bd {
                bd = d;
                best = i;
            }
        }
    }
    if best == u32::MAX {
        if above == u32::MAX {
            0
        } else {
            above
        }
    } else {
        best
    }
}

#[inline(never)]
unsafe fn build() -> bool {
    let tm = tmp_mark();
    let pal = tmp_alloc(1024);
    if crate::fs::read_range(b"palettes\\palette.pal", 0, pal, 1024) < 1024 {
        tmp_release(tm);
        return false;
    }
    let ord = tmp_alloc(256);
    let sum = tmp_alloc(1024);
    for i in 0..256usize {
        w8(ord + i, i as u32);
        wi32(sum + i * 4, (r8(pal + 4 * i) + r8(pal + 4 * i + 1) + r8(pal + 4 * i + 2)) as i32);
    }
    // the exchange sort of 4.1
    for k in 0..256usize {
        for j in (k + 1)..256usize {
            if ri32(sum + k * 4) > ri32(sum + j * 4) {
                let (a, b) = (r8(ord + k), r8(ord + j));
                w8(ord + k, b);
                w8(ord + j, a);
                let (x, y) = (ri32(sum + k * 4), ri32(sum + j * 4));
                wi32(sum + k * 4, y);
                wi32(sum + j * 4, x);
            }
        }
    }
    let nt = Nt { pal, ord, sum };
    let blend = alloc(65536);
    if crate::fs::read_range(b"palettes\\palette.alp", 0, blend, 65536) < 65536 {
        for a in 0..256usize {
            for b in 0..256usize {
                let v = if a == b {
                    a as u32
                } else {
                    let m = |o: usize| ((r8(pal + 4 * a + o) + r8(pal + 4 * b + o)) / 2) as i32;
                    nearest(&nt, m(0), m(1), m(2))
                };
                w8(blend + a * 256 + b, v);
            }
        }
    }
    let shade = alloc(8192);
    let mut g = 0.0f64;
    for r in 0..32usize {
        for i in 0..256usize {
            let c = |o: usize| {
                let v = (r8(pal + 4 * i + o) as f64 * g) as i32;
                if v > 255 {
                    255
                } else {
                    v
                }
            };
            w8(shade + r * 256 + i, nearest(&nt, c(0), c(1), c(2)));
        }
        g += 0.06875;
    }
    w32(ST, blend as u32);
    w32(ST + 4, shade as u32);
    tmp_release(tm);
    true
}

/// (blend, shade) tables, built on first use; None when the palette is missing.
#[inline(never)]
pub unsafe fn tables() -> Option<(usize, usize)> {
    match r32(ST + 8) {
        1 => Some((r32(ST) as usize, r32(ST + 4) as usize)),
        2 => None,
        _ => {
            if build() {
                w32(ST + 8, 1);
                Some((r32(ST) as usize, r32(ST + 4) as usize))
            } else {
                w32(ST + 8, 2);
                None
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Textures (4.7, "What the host needs besides the item", 2).

/// A texture frame: its pixels (`tw * th` bytes in the file) and size.
#[derive(Clone, Copy)]
pub struct Tex {
    pub pix: usize,
    pub tw: i32,
    pub th: i32,
}

fn hash(name: &[u8]) -> u32 {
    let mut h: u32 = 2166136261;
    for &c in name {
        h = (h ^ lc(c) as u32).wrapping_mul(16777619);
    }
    h | 1
}

/// The entry record a texture name finds, and whether it is in `logos.gaf` alone: (gaf buffer, entry record, logos).
#[inline(never)]
unsafe fn find_entry(name: &[u8]) -> Option<(usize, usize, bool)> {
    let mut tab = r32(ST + 12) as usize;
    if tab == 0 {
        tab = alloc(TC_SLOTS * 16);
        w32(ST + 12, tab as u32);
    }
    let h = hash(name);
    let mut k = (h as usize ^ (h >> 11) as usize) & (TC_SLOTS - 1);
    // a full table is searched once round and then not added to
    let mut full = true;
    for _ in 0..TC_SLOTS {
        let e = tab + k * 16;
        if r32(e) == h {
            return if r32(e + 12) == 0 { None } else { Some((r32(e + 4) as usize, r32(e + 8) as usize, r32(e + 12) == 2)) };
        }
        if r32(e) == 0 {
            full = false;
            break;
        }
        k = (k + 1) & (TC_SLOTS - 1);
    }
    let mut res: Option<(usize, usize, bool)> = None;
    let (arr, n) = crate::fs::list(b"textures\\*.gaf");
    let mut logos: Option<Gaf> = None;
    for i in 0..n {
        let fname = crate::fs::list_name(arr, i);
        let mut pb = Sb::new();
        pb.s(b"textures\\").s(fname);
        if let Some(g) = Gaf::open(pb.bytes()) {
            if eq_ci(fname, b"logos.gaf") {
                logos = Some(g);
                continue;
            }
            if let Some(e) = g.entry(name) {
                res = Some((g.buf, e.rec, false));
                break;
            }
        }
    }
    if res.is_none() {
        if let Some(g) = logos {
            if let Some(e) = g.entry(name) {
                res = Some((g.buf, e.rec, true));
            }
        }
    }
    if full {
        return res;
    }
    let e = tab + k * 16;
    w32(e, h);
    match res {
        Some((b, r, l)) => {
            w32(e + 4, b as u32);
            w32(e + 8, r as u32);
            w32(e + 12, if l { 2 } else { 1 });
        }
        None => w32(e + 12, 0),
    }
    res
}

/// The texture of a face for the kept picture: Err(()) for a texture that is not found (the face is flat, colour 209), Ok(None) for a
/// texture found whose frame is missing (the face draws nothing).
#[inline(never)]
pub unsafe fn texture(name: &[u8], colour: i32) -> Result<Option<Tex>, ()> {
    let (buf, rec, logos) = match find_entry(name) {
        Some(x) => x,
        None => return Err(()),
    };
    let frames = r16(rec) as usize;
    let frame = if frames == 1 {
        0
    } else if frames == 10 && logos {
        if colour < 0 || colour >= 10 {
            return Ok(None);
        }
        colour as usize
    } else {
        0
    };
    if frame >= frames {
        return Ok(None);
    }
    let fo = r32(rec + 40 + frame * 8) as usize;
    let f = buf + fo;
    let (tw, th) = (r16(f) as i32, r16(f + 2) as i32);
    let compressed = r8(f + 9);
    let sub = r8(f + 10);
    if tw <= 0 || th <= 0 || compressed != 0 || sub != 0 {
        return Ok(None);
    }
    let pix = buf + r32(f + 16) as usize;
    Ok(Some(Tex { pix, tw, th }))
}

// ---------------------------------------------------------------------------------------------------------------------
// The fills (4.7, "The picture rasterisers").

#[derive(Clone, Copy)]
pub enum Fill {
    /// A flat face in the lit mode: the shaded fill with this colour.
    Shaded(u32),
    /// A textured face in the lit mode: the lit textured fill.
    Lit(Tex),
}

pub struct Pic {
    pub w: i32,
    pub h: i32,
    pub col: usize,
    pub dep: usize,
}

#[derive(Clone, Copy, Default)]
struct Vals {
    x: i32,
    z: i32,
    s: i32,
    u: i32,
    v: i32,
}

/// The values of one side at row `r` (None when no edge of the side has the row).
#[inline(never)]
unsafe fn side(left: bool, imin: usize, imax: usize, n: usize, r: i32, x: &[i32], y: &[i32], z: &[i32], s: &[i32], u: &[i32], v: &[i32]) -> Option<Vals> {
    let mut i = imin;
    let mut guard = 0;
    loop {
        let j = if left { (i + n - 1) % n } else { (i + 1) % n };
        if y[i] < y[j] && y[i] <= r && r < y[j] {
            let dy = y[j].wrapping_sub(y[i]);
            let dr = r.wrapping_sub(y[i]);
            let dx = (x[j].wrapping_sub(x[i]).wrapping_shl(16)) / dy;
            let q = |a: &[i32]| -> i32 {
                let d = ((a[j].wrapping_shl(16)).wrapping_sub(a[i].wrapping_shl(16))) / dy;
                (a[i].wrapping_shl(16)).wrapping_add(dr.wrapping_mul(d))
            };
            return Some(Vals {
                x: (x[i].wrapping_shl(16).wrapping_add(0xFFFF).wrapping_add(dr.wrapping_mul(dx))) >> 16,
                z: q(z),
                s: q(s),
                u: q(u),
                v: q(v),
            });
        }
        if j == imax {
            return None;
        }
        i = j;
        guard += 1;
        if guard > n {
            return None;
        }
    }
}

/// One convex polygon into the picture (the edges and the spans of 4.7), with the colour of `fill` at each pixel.
#[inline(never)]
pub unsafe fn fill_poly(pic: &Pic, n: usize, x: &[i32], y: &[i32], z: &[i32], s: &[i32], u: &[i32], v: &[i32], fill: Fill, shade: usize) {
    if n < 3 {
        return;
    }
    let (mut ymin, mut ymax, mut imin, mut imax) = (i32::MAX, i32::MIN, 0usize, 0usize);
    let (mut xmin, mut xmax) = (i32::MAX, i32::MIN);
    for i in 0..n {
        if y[i] < ymin {
            ymin = y[i];
            imin = i;
        }
        if y[i] > ymax {
            ymax = y[i];
            imax = i;
        }
        xmin = xmin.min(x[i]);
        xmax = xmax.max(x[i]);
    }
    let (w, h) = (pic.w, pic.h);
    if xmin > w - 1 || xmax < 0 || ymax < 0 || ymin > h - 1 {
        return;
    }
    let y0 = ymin.max(0);
    let y1 = ymax.min(h - 1);
    if y0 >= y1 {
        return;
    }
    for r in y0..y1 {
        let (lv, rv) = match (side(true, imin, imax, n, r, x, y, z, s, u, v), side(false, imin, imax, n, r, x, y, z, s, u, v)) {
            (Some(a), Some(b)) => (a, b),
            _ => continue,
        };
        let cnt = rv.x.wrapping_sub(lv.x);
        if cnt <= 0 {
            continue;
        }
        let dz = rv.z.wrapping_sub(lv.z) / cnt;
        let ds = rv.s.wrapping_sub(lv.s) / cnt;
        let du = rv.u.wrapping_sub(lv.u) / cnt;
        let dv = rv.v.wrapping_sub(lv.v) / cnt;
        let (mut cz, mut cs, mut cu, mut cv) = (lv.z, lv.s, lv.u, lv.v);
        let mut cx = lv.x;
        if cx < 0 {
            let k = -cx;
            cz = cz.wrapping_add(dz.wrapping_mul(k));
            cs = cs.wrapping_add(ds.wrapping_mul(k));
            cu = cu.wrapping_add(du.wrapping_mul(k));
            cv = cv.wrapping_add(dv.wrapping_mul(k));
            cx = 0;
        }
        let end = rv.x.min(w - 1);
        while cx < end {
            let at = (r * w + cx) as usize;
            let zb = ((cz >> 16) & 255) as u32;
            if zb >= r8(pic.dep + at) {
                w8(pic.dep + at, zb);
                let c = match fill {
                    Fill::Shaded(c) => r8(shade + ((((cs >> 16) as u32) << 8).wrapping_add(c)) as usize % 8192),
                    Fill::Lit(t) => {
                        let tv = if t.tw == 8 || t.tw == 16 || t.tw == 32 || t.tw == 64 || t.tw == 128 {
                            let lg = (t.tw as u32).trailing_zeros() as i32;
                            (cv >> (16 - lg)) & !(t.tw - 1)
                        } else {
                            (cv >> 16).wrapping_mul(t.tw)
                        };
                        let ti = (cu >> 16).wrapping_add(tv);
                        let texel = if ti >= 0 && ti < t.tw * t.th { r8(t.pix + ti as usize) } else { 0 };
                        r8(shade + (texel.wrapping_add(((cs >> 16) as u32).wrapping_mul(256))) as usize % 8192)
                    }
                };
                w8(pic.col + at, c);
            }
            cz = cz.wrapping_add(dz);
            cs = cs.wrapping_add(ds);
            cu = cu.wrapping_add(du);
            cv = cv.wrapping_add(dv);
            cx += 1;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The faces of a piece and their shade rows.

/// The primitives of a piece in the order the game keeps them after loading (files-gate.md, "3DO"), into `out` (u16 each); the
/// count. The first is the selection primitive when the piece has one.
#[inline(never)]
pub unsafe fn order_prims(pc: &Piece, out: usize) -> usize {
    let np = pc.prim_count().max(0) as usize;
    if np == 0 {
        return 0;
    }
    for k in 0..np {
        w16(out + k * 2, k as u32);
    }
    let sel = pc.selection();
    if sel != -1 && (sel as usize) < np {
        let a = r16(out);
        let b = r16(out + sel as usize * 2);
        w16(out, b);
        w16(out + sel as usize * 2, a);
    }
    // a place has 16 bits
    if np < 3 || np > 0x10000 {
        return np;
    }
    // heights, by the file's order of primitives
    let height = |k: usize| -> i32 {
        let (n, idx, _) = pc.prim(k);
        if n <= 0 || idx == 0 {
            return 0;
        }
        let mut sum = 0i32;
        for c in 0..n as usize {
            if idx + c * 2 + 2 > pc.tdo.buf + pc.tdo.len {
                return 0;
            }
            let vi = r16(idx + c * 2) as usize;
            sum = sum.wrapping_add(pc.vertex(vi).1);
        }
        sum / n
    };
    // a primitive's key: its height, then its place, which keeps the order of equal heights; each height is worked out once
    let tm = tmp_mark();
    let keys = core::slice::from_raw_parts_mut(tmp_alloc(np * 8) as *mut u64, np - 1);
    for (k, key) in keys.iter_mut().enumerate() {
        let prim = r16(out + (k + 1) * 2);
        *key = ((height(prim as usize) as u32 ^ 0x8000_0000) as u64) << 32 | (k as u64) << 16 | prim as u64;
    }
    sort_keys(keys);
    for (k, key) in keys.iter().enumerate() {
        w16(out + (k + 1) * 2, *key as u32 & 0xffff);
    }
    tmp_release(tm);
    np
}

/// Sorts in place, in the time of n log n for any order and with no memory of its own: a model may have thousands of primitives.
fn sort_keys(keys: &mut [u64]) {
    let n = keys.len();
    for step in 0..n + n / 2 {
        // first a heap is made, from its last parent up; then its largest key goes to the end, one after the other
        let (mut at, end) = if step < n / 2 { (n / 2 - 1 - step, n) } else { (0, n + n / 2 - 1 - step) };
        if step >= n / 2 {
            keys.swap(0, end);
        }
        loop {
            let mut child = 2 * at + 1;
            if child >= end {
                break;
            }
            if child + 1 < end && keys[child + 1] > keys[child] {
                child += 1;
            }
            if keys[at] >= keys[child] {
                break;
            }
            keys.swap(at, child);
            at = child;
        }
    }
}

/// The shade row of every vertex of a piece with the lit bit: `rows` gets one byte for each vertex. `pv` holds the posed vertices as
/// 16.16 words (x, y, z), `faces` the primitive order (u16 each, `nf` of them, the first being the selection primitive when `skip`).
#[inline(never)]
pub unsafe fn vertex_rows(pc: &Piece, vc: usize, pv: usize, faces: usize, nf: usize, skip: bool, light: (f32, f32, f32), rows: usize, tmp: usize) {
    // tmp: vc * 4 f32 (sum x, y, z and the count)
    for i in 0..vc {
        for k in 0..4 {
            w32(tmp + (i * 4 + k) * 4, 0);
        }
    }
    let start = if skip { 1 } else { 0 };
    for fi in start..nf {
        let k = r16(faces + fi * 2) as usize;
        let (n, idx, _) = pc.prim(k);
        if n <= 0 || idx == 0 || n > 64 {
            continue;
        }
        let n = n as usize;
        if idx + n * 2 > pc.tdo.buf + pc.tdo.len {
            continue;
        }
        let ix = |c: usize| r16(idx + c * 2) as usize;
        let mut nrm = (0.0f32, 1.0f32, 0.0f32);
        if n >= 3 {
            let (i0, i1, i2) = (ix(0), ix(1), ix(2));
            if i0 != i1 && i1 != i2 && i0 != i2 && i0 < vc && i1 < vc && i2 < vc {
                let p = |i: usize| (ri32(pv + i * 12), ri32(pv + i * 12 + 4), ri32(pv + i * 12 + 8));
                let (p0, p1, p2) = (p(i0), p(i1), p(i2));
                let a = (p0.0.wrapping_sub(p1.0) as f32, p0.1.wrapping_sub(p1.1) as f32, p0.2.wrapping_sub(p1.2) as f32);
                let b = (p2.0.wrapping_sub(p1.0) as f32, p2.1.wrapping_sub(p1.1) as f32, p2.2.wrapping_sub(p1.2) as f32);
                let cr = |a1: f32, b1: f32, a2: f32, b2: f32| -> f32 { ((a1 as f64) * (b1 as f64) - (a2 as f64) * (b2 as f64)) as f32 };
                let c = (cr(a.1, b.2, a.2, b.1), cr(a.2, b.0, a.0, b.2), cr(a.0, b.1, a.1, b.0));
                let len = sqrt((c.0 as f64) * (c.0 as f64) + (c.1 as f64) * (c.1 as f64) + (c.2 as f64) * (c.2 as f64));
                nrm = ((c.0 as f64 / len) as f32, (c.1 as f64 / len) as f32, (c.2 as f64 / len) as f32);
            }
        }
        for c in 0..n {
            let v = ix(c);
            if v >= vc {
                continue;
            }
            let at = tmp + v * 16;
            w32(at, (rf32(at) + nrm.0).to_bits());
            w32(at + 4, (rf32(at + 4) + nrm.1).to_bits());
            w32(at + 8, (rf32(at + 8) + nrm.2).to_bits());
            w32(at + 12, r32(at + 12) + 1);
        }
    }
    for v in 0..vc {
        let at = tmp + v * 16;
        let cnt = r32(at + 12);
        let row = if cnt == 0 {
            0
        } else {
            let c = cnt as f32;
            let (nx, ny, nz) = (rf32(at) / c, rf32(at + 4) / c, rf32(at + 8) / c);
            let d = 5.0f64 * (((nx as f64) * (light.0 as f64) + (ny as f64) * (light.1 as f64)) + (nz as f64) * (light.2 as f64));
            (d as i32) & 31
        };
        w8(rows + v, row as u32);
    }
}
