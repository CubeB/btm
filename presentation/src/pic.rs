//! Chapter 4.C.6a: the picture memory. The kept pictures of the units and of the features drawn as models, and the shadow pictures of
//! the structures among them, lie in one memory of `M` bytes, a row of stretches that cover it, each holding one picture or none, with
//! a position `c`. Only where each picture lies matters to the items: a picture lost to a later one reads `n` at its next item.

use crate::formats::{walk_parents, Tdo};
use crate::math::{s16, turn3, whole};
use crate::mem::*;

const CAP: usize = 1 << 16;
const NONE: u32 = u32::MAX;

// the state, in the header of chapter C's region
const P: usize = R_C + 0x40;
const P_ARR: usize = P; // the stretches: start, length, owner (u32 each)
const P_CNT: usize = P + 4;
const P_C: usize = P + 8;
const P_M: usize = P + 12;
const P_SHADOWS_OFF: usize = P + 16;
const P_TSHADOWS_OFF: usize = P + 24;
const P_TEX: usize = P + 20; // the texture names looked up: (hash, 1 found / 2 missing) in 4096 slots
const TEX_SLOTS: usize = 4096;

#[inline]
unsafe fn ent(i: usize) -> usize {
    r32(P_ARR) as usize + i * 12
}
#[inline]
unsafe fn cnt() -> usize {
    r32(P_CNT) as usize
}
#[inline]
unsafe fn start(i: usize) -> u32 {
    r32(ent(i))
}
#[inline]
unsafe fn len(i: usize) -> u32 {
    r32(ent(i) + 4)
}
#[inline]
unsafe fn own(i: usize) -> u32 {
    r32(ent(i) + 8)
}
unsafe fn set_own(i: usize, o: u32) {
    w32(ent(i) + 8, o);
}

/// The memory's size for a display of `w` by `h`: `trunc(w * h * 2 * 1.3)` times the factor 5 of a machine with 80 MB or more,
/// rounded up to a multiple of 4096.
pub fn memory_size(w: i32, h: i32) -> u32 {
    let b = (w as f64 * h as f64 * 2.0 * 1.3) as u64 * 5;
    (((b + 4095) / 4096) * 4096) as u32
}

/// The memory as a match starts (or as the console lines of 4.C.9 leave it): one stretch holding none, `c` 0.
#[inline(never)]
pub unsafe fn reset() {
    w32(ent(0), 0);
    w32(ent(0) + 4, r32(P_M));
    w32(ent(0) + 8, 0);
    w32(P_CNT, 1);
    w32(P_C, 0);
}

/// A match is set up: the memory is made anew from the display size the match is shown at.
#[inline(never)]
pub unsafe fn match_start() {
    crate::rast::reset();
    w32(P_M, memory_size(crate::screen::w(), crate::screen::h()));
    w32(P_ARR, alloc(CAP * 12) as u32);
    w32(P_TEX, alloc(TEX_SLOTS * 8) as u32);
    reset();
}

pub unsafe fn shadows_on() -> bool {
    r32(P_SHADOWS_OFF) == 0
}
pub unsafe fn set_shadows(on: bool) {
    w32(P_SHADOWS_OFF, !on as u32);
}

/// The option unit shadows (4.C.9).
pub unsafe fn tshadows_on() -> bool {
    r32(P_TSHADOWS_OFF) == 0
}
pub unsafe fn set_tshadows(on: bool) {
    w32(P_TSHADOWS_OFF, !on as u32);
}

/// Whether a shadow picture of `n` bytes, made now for `rec`, would take the room of `rec`'s own kept picture (4.C.6a, "Placing
/// it, and losing it"): the same steps 2 and 3 as `make`, with nothing changed.
#[inline(never)]
pub unsafe fn shadow_takes_own(rec: usize, n: u32) -> bool {
    let m = r32(P_M);
    let p = r32(rec + crate::c::R_PIC);
    if n == 0 || n > m || p == 0 {
        return false;
    }
    let mine = owner_of(rec, false);
    let c = r32(P_C);
    let mut s = c;
    if c + n > m {
        if let Some(i0) = find(c) {
            for i in i0..cnt() {
                if own(i) == mine {
                    return true;
                }
            }
        }
        s = 0;
    }
    let mut t = 0u32;
    if let Some(mut j) = find(s) {
        while t < n && j < cnt() {
            if own(j) == mine {
                return true;
            }
            t += len(j);
            j += 1;
        }
    }
    false
}

/// The index of the stretch that starts at `s`.
#[inline(never)]
unsafe fn find(s: u32) -> Option<usize> {
    let (mut lo, mut hi) = (0usize, cnt());
    while lo < hi {
        let mid = (lo + hi) / 2;
        let st = start(mid);
        if st == s {
            return Some(mid);
        }
        if st < s {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

/// The owner word of a picture of the memory record `rec`: its record number, doubled, plus 1 for a shadow, plus 1 again.
#[inline]
unsafe fn owner_of(rec: usize, shadow: bool) -> u32 {
    (((rec - crate::c::urecs()) / crate::c::REC) as u32) * 2 + shadow as u32 + 1
}

/// The stretch that holds the picture of `rec` goes on holding none (the unit's picture went some other way than by a later one).
#[inline(never)]
pub unsafe fn free(rec: usize, shadow: bool) {
    let at = if shadow { crate::c::R_SHAD } else { crate::c::R_PIC };
    let p = r32(rec + at);
    if p != 0 {
        if let Some(i) = find(p - 1) {
            set_own(i, 0);
        }
        w32(rec + at, 0);
    }
}

/// Makes a picture of `n` bytes for the record `rec` (4.C.6a, "Making a picture"): a kept picture, or its shadow picture.
#[inline(never)]
pub unsafe fn make(rec: usize, n: u32, shadow: bool) {
    let m = r32(P_M);
    if n == 0 || n > m {
        return;
    }
    let me = owner_of(rec, shadow);
    // 1. a kept picture that already has a stretch of at least `n` bytes keeps it
    if !shadow {
        let p = r32(rec + crate::c::R_PIC);
        if p != 0 {
            if let Some(i) = find(p - 1) {
                if len(i) >= n {
                    return;
                }
                // 2. the stretch that held it holds none from now on
                set_own(i, 0);
            }
            w32(rec + crate::c::R_PIC, 0);
        }
    }
    let mut c = r32(P_C);
    let s;
    if c + n > m {
        // every picture in the stretches from `c` to the end of the memory is lost
        if let Some(i0) = find(c) {
            for i in i0..cnt() {
                lose(i);
            }
        }
        s = 0;
    } else {
        s = c;
    }
    // 3. the stretches from `s` on are taken until their lengths add up to `T >= n`, and every picture in them is lost
    let i0 = match find(s) {
        Some(i) => i,
        None => {
            // `c` is always the start of a stretch; recover by emptying the memory
            reset();
            0
        }
    };
    let mut t = 0u32;
    let mut j = i0;
    while t < n && j < cnt() {
        lose(j);
        t += len(j);
        j += 1;
    }
    let taken = j - i0;
    let at = if shadow { crate::c::R_SHAD } else { crate::c::R_PIC };
    if t - n > 8 {
        replace(i0, taken, &[(s, n, me), (s + n, t - n, 0)]);
        c = s + n;
    } else {
        replace(i0, taken, &[(s, t, me)]);
        c = s + t;
        if c == m {
            c = 0;
        }
    }
    w32(P_C, c);
    w32(rec + at, s + 1);
}

/// The picture in stretch `i` is lost (the stretch keeps its length and holds none).
#[inline(never)]
unsafe fn lose(i: usize) {
    let o = own(i);
    if o != 0 {
        crate::c::pic_lost((o - 1) >> 1, (o - 1) & 1 != 0);
        set_own(i, 0);
    }
}

/// Replaces `taken` stretches from index `i0` by the `new` ones.
#[inline(never)]
unsafe fn replace(i0: usize, taken: usize, new: &[(u32, u32, u32)]) {
    let n = cnt();
    let delta = new.len() as isize - taken as isize;
    let tail = n - (i0 + taken);
    if delta != 0 && tail > 0 {
        copy(ent((i0 as isize + new.len() as isize) as usize), ent(i0 + taken), tail * 12);
    }
    for (k, e) in new.iter().enumerate() {
        w32(ent(i0 + k), e.0);
        w32(ent(i0 + k) + 4, e.1);
        w32(ent(i0 + k) + 8, e.2);
    }
    w32(P_CNT, (n as isize + delta) as u32);
}

// ---------------------------------------------------------------------------------------------------------------------
// The sizes of the pictures.

/// A posed model item as chapter C writes it for the `Model` call: pieces at `it + 88`, 60 bytes each, the pose angles `ax ay az` at
/// `it + 28`; `pose[i]` is the file offset of the item's piece `i`.
pub struct Posed {
    pub it: usize,
    pub tdo: Tdo,
    pub pose: usize,
    pub n: usize,
}

const PC: usize = 60;
const I_SIZE: usize = 88;

/// For each piece of the pose list, its parent's pose list position (or `NONE`).
#[inline(never)]
unsafe fn parents(p: &Posed, out: usize) {
    for i in 0..p.n {
        w32(out + i * 4, NONE);
    }
    walk_parents(&p.tdo, &mut |off, par| {
        let mut me = NONE;
        let mut pr = NONE;
        for i in 0..p.n {
            let o = r32(p.pose + i * 4) as usize;
            if o == off {
                me = i as u32;
            }
            if par != usize::MAX && o == par {
                pr = i as u32;
            }
        }
        if me != NONE {
            w32(out + me as usize * 4, pr);
        }
    });
}

/// The posed vertex `v` of the item's piece `q`: `(whole(p.x), whole(p.y), whole(-p.z))` after the turns and moves of the piece and of
/// every piece above it (4.C.6a, "The size of a kept picture"); `par` holds each piece's parent.
unsafe fn pose_point(p: &Posed, par: usize, q: usize, v: usize) -> (i32, i32, i32) {
    let pt = pose_full(p, par, q, v);
    (whole(pt.0), whole(pt.1), whole(pt.2.wrapping_neg()))
}

/// The posed vertex `v` of the item's piece `q` as the 16.16 words the pose gives (x, y, z).
#[inline(never)]
unsafe fn pose_full(p: &Posed, par: usize, q: usize, v: usize) -> (i32, i32, i32) {
    let (ax, ay, az) = (ri32(p.it + 28), ri32(p.it + 32), ri32(p.it + 36));
    let piece = crate::formats::Piece { off: r32(p.pose + q * 4) as usize, tdo: p.tdo };
    let (x, y, z) = piece.vertex(v);
    let mut pt = (x.wrapping_neg(), y, z.wrapping_neg());
    let mut cur = q as u32;
    let mut guard = 0;
    loop {
        let ec = p.it + I_SIZE + cur as usize * PC;
        let (tx, ty, tz) = (ri32(ec + 36), ri32(ec + 40), ri32(ec + 44));
        let parent = r32(par + cur as usize * 4);
        let (bank, heading, pitch) = if parent == NONE {
            (s16(tz.wrapping_add(ax)), s16(ty.wrapping_add(ay)), s16(tx.wrapping_add(az)))
        } else {
            (tz, ty, tx)
        };
        pt = turn3(pt, bank, heading, pitch);
        let o = crate::formats::Piece { off: r32(p.pose + cur as usize * 4) as usize, tdo: p.tdo }.offset();
        let (mx, my, mz) = (ri32(ec + 48), ri32(ec + 52), ri32(ec + 56));
        pt = (
            pt.0.wrapping_add(mx.wrapping_sub(o.0)),
            pt.1.wrapping_add(my.wrapping_add(o.1)),
            pt.2.wrapping_add(mz.wrapping_sub(o.2)),
        );
        if parent == NONE {
            break;
        }
        cur = parent;
        guard += 1;
        if guard > 64 {
            break;
        }
    }
    pt
}

/// The extent of the picture points of every shown piece's vertices, starting from 0: `(min x, min y, max x, max y)`. The picture
/// point is `(px, pz - (py >> 1))` of the kept picture, `(px + (py >> 2), pz - (py >> 2))` of the shadow measure.
#[inline(never)]
unsafe fn extent(p: &Posed, par: usize, shadow: bool) -> (i32, i32, i32, i32) {
    let mut min = (0i32, 0i32);
    let mut max = (0i32, 0i32);
    for q in 0..p.n {
        if r32(p.it + I_SIZE + q * PC + 32) & 1 == 0 {
            continue;
        }
        let piece = crate::formats::Piece { off: r32(p.pose + q * 4) as usize, tdo: p.tdo };
        for v in 0..piece.vertex_count().max(0) as usize {
            let (px, py, pz) = pose_point(p, par, q, v);
            let (qx, qy) = if shadow { (px + (py >> 2), pz - (py >> 2)) } else { (px, pz - (py >> 1)) };
            min.0 = min.0.min(qx);
            min.1 = min.1.min(qy);
            max.0 = max.0.max(qx);
            max.1 = max.1.max(qy);
        }
    }
    (min.0, min.1, max.0, max.1)
}

/// The bounds `(w, h)` of the picture of a posed model, 4 more than the extent: for the kept picture, or for the shadow measure.
#[inline(never)]
pub unsafe fn measure(p: &Posed, shadow: bool) -> (i32, i32) {
    let tm = tmp_mark();
    let par = tmp_alloc(p.n * 4 + 4);
    parents(p, par);
    let (x0, y0, x1, y1) = extent(p, par, shadow);
    tmp_release(tm);
    (x1 - x0 + 4, y1 - y0 + 4)
}

// ---------------------------------------------------------------------------------------------------------------------
// The shadow picture's length (4.C.6a, "Its size"): the pixels of `specs/host-display.md`, "Drawing a `model` item", step 1, made
// from the pose of the item and cut by the kept picture, then compressed row by row.

/// Fills the convex polygon `(xs, ys)` into the mask `w` by `h` (`specs/host-display.md`, "The picture rasterisers": the edges and
/// the spans of the flat fill; the depth test passes the first face and the mask only says where a face wrote).
#[inline(never)]
unsafe fn fill_mask(mask: usize, w: i32, h: i32, xs: &[i32], ys: &[i32]) {
    let n = xs.len();
    if n < 3 {
        return;
    }
    let (mut ymin, mut ymax, mut imin, mut imax) = (i32::MAX, i32::MIN, 0usize, 0usize);
    let (mut xmin, mut xmax) = (i32::MAX, i32::MIN);
    for i in 0..n {
        if ys[i] < ymin {
            ymin = ys[i];
            imin = i;
        }
        if ys[i] > ymax {
            ymax = ys[i];
            imax = i;
        }
        xmin = xmin.min(xs[i]);
        xmax = xmax.max(xs[i]);
    }
    if xmin > w - 1 || xmax < 0 || ymax < 0 || ymin > h - 1 {
        return;
    }
    let y0 = ymin.max(0);
    let y1 = ymax.min(h - 1);
    if y0 >= y1 {
        return;
    }
    let edge_x = |i: usize, j: usize, r: i32| -> i32 {
        let dy = ys[j].wrapping_sub(ys[i]);
        let dx = (xs[j].wrapping_sub(xs[i]).wrapping_shl(16)) / dy;
        (xs[i].wrapping_shl(16).wrapping_add(0xFFFF).wrapping_add((r - ys[i]).wrapping_mul(dx))) >> 16
    };
    let side = |left: bool, r: i32| -> Option<i32> {
        let mut i = imin;
        let mut guard = 0;
        loop {
            let j = if left { (i + n - 1) % n } else { (i + 1) % n };
            if ys[i] < ys[j] && ys[i] <= r && r < ys[j] {
                return Some(edge_x(i, j, r));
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
    };
    for r in y0..y1 {
        let (lx, rx) = match (side(true, r), side(false, r)) {
            (Some(l), Some(rr)) => (l, rr),
            _ => continue,
        };
        if rx - lx > 0 {
            let a = lx.max(0);
            let b = rx.min(w - 1);
            let mut c = a;
            while c < b {
                w8(mask + (r * w + c) as usize, 1);
                c += 1;
            }
        }
    }
}

/// True when a texture of this name is in one of the GAF files of `textures` (a face with a missing texture is flat).
#[inline(never)]
unsafe fn texture_found(name: &[u8]) -> bool {
    let mut h: u32 = 2166136261;
    for &c in name {
        h = (h ^ lc(c) as u32).wrapping_mul(16777619);
    }
    if h == 0 {
        h = 1;
    }
    let tab = r32(P_TEX) as usize;
    let mut k = (h as usize ^ (h >> 12) as usize) & (TEX_SLOTS - 1);
    let mut full = true;
    for _ in 0..TEX_SLOTS {
        let e = tab + k * 8;
        if r32(e) == h {
            return r32(e + 4) == 1;
        }
        if r32(e) == 0 {
            full = false;
            break;
        }
        k = (k + 1) & (TEX_SLOTS - 1);
    }
    let found = texture_scan(name);
    if !full {
        w32(tab + k * 8, h);
        w32(tab + k * 8 + 4, if found { 1 } else { 2 });
    }
    found
}

#[inline(never)]
unsafe fn texture_scan(name: &[u8]) -> bool {
    let (arr, n) = crate::fs::list(b"textures\\*.gaf");
    for i in 0..n {
        let mut pb = Sb::new();
        pb.s(b"textures\\").s(crate::fs::list_name(arr, i));
        if let Some(g) = crate::formats::Gaf::open(pb.bytes()) {
            if g.entry(name).is_some() {
                return true;
            }
        }
    }
    false
}

/// Draws the faces of the item's pieces into `mask`: those pieces whose flags have all the bits of `need`, polygon corners made by
/// `corner(px, py, pz)`.
#[inline(never)]
unsafe fn draw_faces(p: &Posed, par: usize, need: u32, any_visible: bool, mask: usize, w: i32, h: i32, corner: &dyn Fn(i32, i32, i32) -> (i32, i32)) {
    for q in 0..p.n {
        let fl = r32(p.it + I_SIZE + q * PC + 32);
        let ok = if any_visible { fl & 1 != 0 } else { fl & need == need };
        if !ok {
            continue;
        }
        let piece = crate::formats::Piece { off: r32(p.pose + q * 4) as usize, tdo: p.tdo };
        let vc = piece.vertex_count().max(0) as usize;
        if vc == 0 {
            continue;
        }
        let pv = tmp_alloc(vc * 8);
        for v in 0..vc {
            let (px, py, pz) = pose_point(p, par, q, v);
            let (x, y) = corner(px, py, pz);
            wi32(pv + v * 8, x);
            wi32(pv + v * 8 + 4, y);
        }
        let np = piece.prim_count().max(0) as usize;
        let sel = piece.selection();
        for k in 0..np {
            if sel != -1 && k as i32 == sel {
                continue;
            }
            let (n, idx, tex) = piece.prim(k);
            if n < 3 || idx == 0 || n > 16 {
                continue;
            }
            let textured = tex != 0 && {
                let name = cstr_at(p.tdo.buf + tex);
                texture_found(name)
            };
            if textured && n != 4 {
                continue;
            }
            let mut xs = [0i32; 16];
            let mut ys = [0i32; 16];
            let mut good = true;
            for c in 0..n as usize {
                if idx + c * 2 + 2 > p.tdo.buf + p.tdo.len {
                    good = false;
                    break;
                }
                let vi = r16(idx + c * 2) as usize;
                if vi >= vc {
                    good = false;
                    break;
                }
                xs[c] = ri32(pv + vi * 8);
                ys[c] = ri32(pv + vi * 8 + 4);
            }
            if good {
                fill_mask(mask, w, h, &xs[..n as usize], &ys[..n as usize]);
            }
        }
    }
}


/// The pixels of the kept picture (lit mode) of a posed structure that are not the key: the big picture at twice the size drawn with
/// the shaded and lit textured fills, shrunk with the blend table (4.7, "The picture of a model"). `wk` by `hk` bytes in the temporary
/// arena, 1 where the pixel is not the key; None when the palette's tables are not there.
#[inline(never)]
unsafe fn kept_nonkey(p: &Posed, par: usize, wk: i32, hk: i32, xo_k: i32, yo_k: i32, build: bool) -> Option<usize> {
    use crate::rast::{fill_poly, order_prims, texture, vertex_rows, Fill, Pic, Tex};
    let (blend, shade) = crate::rast::tables()?;
    let (bw, bh) = (2 * wk, 2 * hk);
    let col = tmp_alloc((bw * bh) as usize);
    let dep = tmp_alloc((bw * bh) as usize);
    for i in 0..(bw * bh) as usize {
        w8(col + i, crate::rast::KEY);
        w8(dep + i, 0);
    }
    let pic = Pic { w: bw, h: bh, col, dep };
    let colour = ri32(p.it + 40);
    let light = (
        f32::from_bits(r32(p.it + 52)),
        f32::from_bits(r32(p.it + 56)),
        f32::from_bits(r32(p.it + 60)),
    );
    for q in (0..p.n).rev() {
        let fl = r32(p.it + I_SIZE + q * PC + 32);
        let ok = if build { fl & 1 != 0 } else { fl & 3 == 3 };
        if !ok {
            continue;
        }
        let piece = crate::formats::Piece { off: r32(p.pose + q * 4) as usize, tdo: p.tdo };
        let vc = piece.vertex_count().max(0) as usize;
        let np = piece.prim_count().max(0) as usize;
        if vc == 0 || np == 0 {
            continue;
        }
        let tm = tmp_mark();
        let pvf = tmp_alloc(vc * 12);
        let pvw = tmp_alloc(vc * 12);
        for v in 0..vc {
            let f = pose_full(p, par, q, v);
            wi32(pvf + v * 12, f.0);
            wi32(pvf + v * 12 + 4, f.1);
            wi32(pvf + v * 12 + 8, f.2);
            wi32(pvw + v * 12, whole(f.0));
            wi32(pvw + v * 12 + 4, whole(f.1));
            wi32(pvw + v * 12 + 8, whole(f.2.wrapping_neg()));
        }
        let ord = tmp_alloc(np * 2 + 2);
        let nf = order_prims(&piece, ord);
        let skip = piece.selection() != -1;
        let rows = tmp_alloc(vc + 1);
        if fl & 4 != 0 {
            let t = tmp_alloc(vc * 16 + 16);
            vertex_rows(&piece, vc, pvf, ord, nf, skip, light, rows, t);
        } else {
            for v in 0..vc {
                w8(rows + v, 15);
            }
        }
        for fi in (if skip { 1 } else { 0 })..nf {
            let k = r16(ord + fi * 2) as usize;
            let (n, idx, tex) = piece.prim(k);
            if n < 3 || idx == 0 || n > 16 {
                continue;
            }
            let n = n as usize;
            if idx + n * 2 > p.tdo.buf + p.tdo.len {
                continue;
            }
            let fill = if tex != 0 {
                match texture(cstr_at(p.tdo.buf + tex), colour) {
                    Err(()) => Fill::Shaded(209),
                    Ok(None) => continue,
                    Ok(Some(t)) => {
                        if n != 4 {
                            continue;
                        }
                        Fill::Lit(t)
                    }
                }
            } else {
                Fill::Shaded((piece.prim_colour(k) & 255) as u32)
            };
            let (mut x, mut y, mut z, mut s, mut u, mut v) = ([0i32; 16], [0i32; 16], [0i32; 16], [0i32; 16], [0i32; 16], [0i32; 16]);
            let mut good = true;
            for c in 0..n {
                let vi = r16(idx + c * 2) as usize;
                if vi >= vc {
                    good = false;
                    break;
                }
                let (px, py, pz) = (ri32(pvw + vi * 12), ri32(pvw + vi * 12 + 4), ri32(pvw + vi * 12 + 8));
                x[c] = 2 * px + 2 * xo_k;
                y[c] = 2 * pz - ((2 * py) >> 1) + 2 * yo_k;
                z[c] = py + 50;
                s[c] = r8(rows + vi) as i32;
                if let Fill::Lit(Tex { tw, th, .. }) = fill {
                    let (tu, tv) = match c {
                        0 => (0, 0),
                        1 => (tw - 1, 0),
                        2 => (tw - 1, th - 1),
                        _ => (0, th - 1),
                    };
                    u[c] = tu;
                    v[c] = tv;
                }
            }
            if good {
                fill_poly(&pic, n, &x, &y, &z, &s, &u, &v, fill, shade);
            }
        }
        tmp_release(tm);
    }
    // the shrink
    let mask = tmp_alloc((wk * hk) as usize);
    let bl = |a: u32, b: u32| r8(blend + (a * 256 + b) as usize);
    for y in 0..hk {
        for x in 0..wk {
            let at = |dx: i32, dy: i32| r8(col + ((2 * y + dy) * bw + 2 * x + dx) as usize);
            let p1 = bl(at(0, 0), at(1, 0));
            let p2 = bl(at(0, 1), at(1, 1));
            let res = bl(p1, p2);
            w8(mask + (y * wk + x) as usize, (res != crate::rast::KEY) as u32);
        }
    }
    Some(mask)
}

/// The block of a structure's kept picture: its size and origin and one bit for each pixel that is not the key (4.C.6a: the shadow
/// picture is cut by the kept picture as it is when the shadow is made, which has the pixels of the item that made it). The
/// permanent arena holds it; 0 when the picture is too large for the exact rasteriser.
pub unsafe fn kept_mask(p: &Posed) -> usize {
    mask_make(p)
}

/// Blocks of dropped masks, kept for the next mask that fits (the permanent arena has no free).
static mut FREE_MASKS: [usize; 256] = [0; 256];

fn mask_bytes(w: i32, h: i32) -> usize {
    ((w as usize) * (h as usize) + 7) / 8
}

/// A mask block is no longer used by its record.
#[inline(never)]
pub unsafe fn release_mask(blk: usize) {
    if blk == 0 {
        return;
    }
    let mut i = 0;
    while i < FREE_MASKS.len() {
        if FREE_MASKS[i] == 0 {
            FREE_MASKS[i] = blk;
            return;
        }
        i += 1;
    }
}

pub unsafe fn mask_reset() {
    FREE_MASKS = [0; 256];
}

#[inline(never)]
unsafe fn mask_block(w: i32, h: i32) -> usize {
    let need = mask_bytes(w, h);
    let mut i = 0;
    while i < FREE_MASKS.len() {
        let b = FREE_MASKS[i];
        if b != 0 && mask_bytes(ri32(b), ri32(b + 4)) >= need {
            FREE_MASKS[i] = 0;
            // the block's header still has its last size, which is what its bytes hold
            zero(b + 16, mask_bytes(ri32(b), ri32(b + 4)));
            return b;
        }
        i += 1;
    }
    alloc(16 + need)
}

#[inline(never)]
unsafe fn mask_make(p: &Posed) -> usize {
    let tm = tmp_mark();
    let par = tmp_alloc(p.n * 4 + 4);
    parents(p, par);
    let build = r32(p.it + 44) != 0;
    let (kx0, ky0, kx1, ky1) = extent(p, par, false);
    let (wk, hk) = (kx1 - kx0 + 4, ky1 - ky0 + 4);
    let mut blk = 0usize;
    if wk > 0 && hk > 0 && (wk as i64) * (hk as i64) <= 300_000 {
        if let Some(m) = kept_nonkey(p, par, wk, hk, 2 - kx0, 2 - ky0, build) {
            let n = (wk * hk) as usize;
            blk = mask_block(wk, hk);
            wi32(blk, wk);
            wi32(blk + 4, hk);
            wi32(blk + 8, 2 - kx0);
            wi32(blk + 12, 2 - ky0);
            for i in 0..n {
                if r8(m + i) != 0 {
                    let b = blk + 16 + (i >> 3);
                    w8(b, r8(b) | (1 << (i & 7)));
                }
            }
        }
    }
    tmp_release(tm);
    blk
}

/// `L` of a shadow picture: the bytes its pixels take compressed row by row; `blk` is the kept picture's block (`kept_mask`), 0 for none.
#[inline(never)]
pub unsafe fn shadow_len(p: &Posed, blk: usize) -> u32 {
    let tm = tmp_mark();
    let par = tmp_alloc(p.n * 4 + 4);
    parents(p, par);
    let build = r32(p.it + 44) != 0;
    // the kept picture's size and origin, and the shadow measure
    let (kx0, ky0, kx1, ky1) = extent(p, par, false);
    let (mut wk, mut hk) = (kx1 - kx0 + 4, ky1 - ky0 + 4);
    let (mut xo_k, mut yo_k) = (2 - kx0, 2 - ky0);
    if blk != 0 {
        wk = ri32(blk);
        hk = ri32(blk + 4);
        xo_k = ri32(blk + 8);
        yo_k = ri32(blk + 12);
    }
    let (sx0, sy0, sx1, sy1) = extent(p, par, true);
    let (ws, hs) = (sx1 - sx0 + 4, sy1 - sy0 + 4);
    let (xo_s, yo_s) = (2 - sx0, 2 - sy0);
    if ws <= 0 || hs <= 0 || wk <= 0 || hk <= 0 || (ws as i64 * hs as i64) > 4_000_000 || (wk as i64 * hk as i64) > 1_000_000 {
        tmp_release(tm);
        return 0;
    }
    // the shadow: every face of the pieces that are visible and kept, flat, into the picture of the shadow measure
    let sm = tmp_alloc((ws * hs) as usize);
    zero(sm, (ws * hs) as usize);
    draw_faces(p, par, 3, false, sm, ws, hs, &|px, py, pz| (px + (py >> 2) + xo_s, pz - (py >> 2) + yo_s));
    // the kept picture, at twice the size and shrunk: from the colours when the palette's tables are there, else a pixel is not the key
    // where any of its four big pixels was written
    let exact = if blk != 0 {
        None
    } else if (wk as i64) * (hk as i64) <= 300_000 {
        kept_nonkey(p, par, wk, hk, xo_k, yo_k, build)
    } else {
        None
    };
    let (bw, bh) = (2 * wk, 2 * hk);
    let bm = if exact.is_none() && blk == 0 { tmp_alloc((bw * bh) as usize) } else { 0 };
    if exact.is_none() && blk == 0 {
        zero(bm, (bw * bh) as usize);
        draw_faces(p, par, 3, build, bm, bw, bh, &|px, py, pz| (2 * px + 2 * xo_k, 2 * pz - ((2 * py) >> 1) + 2 * yo_k));
    }
    // the cut
    let dx = 5 + xo_k - xo_s;
    let dy = yo_s - yo_k;
    let (sr, dr) = if dy < 0 { (-dy, 0) } else { (0, dy) };
    let (sc, dc) = if dx > 0 { (dx, 0) } else { (0, -dx) };
    let n = (wk - sc).min(ws - dc);
    let total = ws * hs;
    let mut r = sr;
    while r < hk {
        let drow = dr + (r - sr);
        if drow >= hs {
            break;
        }
        for i in 0..n.max(0) {
            let (x, y) = (sc + i, r);
            let covered = if blk != 0 {
                let i = (y * wk + x) as usize;
                r8(blk + 16 + (i >> 3)) & (1 << (i & 7)) != 0
            } else {
                match exact {
                Some(m) => r8(m + (y * wk + x) as usize) != 0,
                None => {
                    r8(bm + ((2 * y) * bw + 2 * x) as usize) != 0
                        || r8(bm + ((2 * y) * bw + 2 * x + 1) as usize) != 0
                        || r8(bm + ((2 * y + 1) * bw + 2 * x) as usize) != 0
                        || r8(bm + ((2 * y + 1) * bw + 2 * x + 1) as usize) != 0
                }
                }
            };
            if covered {
                let idx = drow * ws + dc + i;
                if idx >= 0 && idx < total {
                    w8(sm + idx as usize, 0);
                }
            }
        }
        r += 1;
    }
    // L: 2 bytes a row; a row with a pixel that is not the key adds its runs
    let mut l = 0u32;
    for row in 0..hs {
        l += 2;
        let base = sm + (row * ws) as usize;
        let mut any = false;
        for c in 0..ws {
            if r8(base + c as usize) != 0 {
                any = true;
                break;
            }
        }
        if !any {
            continue;
        }
        let mut c = 0;
        while c < ws {
            let v = r8(base + c as usize) != 0;
            let mut m = 0;
            while c < ws && (r8(base + c as usize) != 0) == v {
                m += 1;
                c += 1;
            }
            if v {
                l += 2 * ((m as u32 + 63) / 64);
            } else {
                l += 2 * (m as u32 / 128) + (m % 128 != 0) as u32;
            }
        }
    }
    tmp_release(tm);
    l
}

/// The bytes of a kept picture: `w * h + 32`, twice the pixels for a full one.
#[inline(never)]
pub fn kept_bytes(w: i32, h: i32, full: bool) -> u32 {
    let px = (w as i64 * h as i64) as u32;
    if full {
        2u32.wrapping_mul(px).wrapping_add(32)
    } else {
        px.wrapping_add(32)
    }
}
