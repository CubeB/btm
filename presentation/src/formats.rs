//! The binary game files the battle view reads: GAF animations (entries and frame tables), 3DO models (piece trees) and COB
//! scripts (piece names), as `docs/files-gate.md` describes them. Each is read whole and kept for the match.

use crate::fs;
use crate::mem::*;

// ---------------------------------------------------------------------------------------------------------------------
// GAF

#[derive(Clone, Copy)]
pub struct Gaf {
    pub buf: usize,
    pub len: usize,
    /// The number of entries (the low 16 bits of the count word, as a signed number, negative as 0).
    pub n: usize,
}

#[derive(Clone, Copy)]
pub struct GafEntry {
    /// The entry's record.
    pub rec: usize,
    pub frames: usize,
    /// The kind byte: 1 loops, 0 plays once.
    pub kind: u32,
}

/// Whether `n` bytes at `off` lie inside a file of `len` bytes (no wrapping of the 32-bit sum).
#[inline]
pub fn fits(off: usize, n: usize, len: usize) -> bool {
    off <= len && n <= len - off
}

impl GafEntry {
    /// The entry's name as the file spells it.
    pub unsafe fn name(&self) -> &'static [u8] {
        let p = self.rec + 8;
        let mut n = 0;
        while n < 32 && r8(p + n) != 0 {
            n += 1;
        }
        bytes(p, n)
    }
    /// The low 16 bits of frame `i`'s duration word.
    pub unsafe fn duration(&self, i: usize) -> u32 {
        r16(self.rec + 40 + i * 8 + 4)
    }
    /// The duration of frame `i`, 0 when the entry has no such frame or its table is not inside the file.
    pub unsafe fn duration_in(&self, g: &Gaf, i: usize) -> u32 {
        let table = (self.rec + 40).wrapping_sub(g.buf);
        if i >= self.frames || !fits(table, (i + 1) * 8, g.len) {
            return 0;
        }
        self.duration(i)
    }
    /// The frame record `i`: (width, height, x offset, y offset).
    pub unsafe fn frame(&self, g: &Gaf, i: usize) -> Option<(i32, i32, i32, i32)> {
        // the frame table lies in the file, and `i` is one of the entry's frames
        let table = (self.rec + 40).wrapping_sub(g.buf);
        if i >= self.frames || !fits(table, (i + 1) * 8, g.len) {
            return None;
        }
        let off = r32(self.rec + 40 + i * 8) as usize;
        if !fits(off, 24, g.len) {
            return None;
        }
        let f = g.buf + off;
        Some((r16(f) as i32, r16(f + 2) as i32, ri16(f + 4), ri16(f + 6)))
    }
}

impl GafEntry {
    /// Whether frame `i` is stored compressed (its `compressed` byte is not 0).
    pub unsafe fn compressed(&self, g: &Gaf, i: usize) -> bool {
        let table = (self.rec + 40).wrapping_sub(g.buf);
        if i >= self.frames || !fits(table, (i + 1) * 8, g.len) {
            return false;
        }
        let off = r32(self.rec + 40 + i * 8) as usize;
        if !fits(off, 24, g.len) {
            return false;
        }
        r8(g.buf + off + 9) != 0
    }
    /// Decodes frame `i` (`docs/files-gate.md`, "GAF") into `dst` (width x height bytes): a pixel the frame leaves transparent
    /// keeps the byte that was there. Subframes are not drawn. False when the frame is missing.
    pub unsafe fn decode(&self, g: &Gaf, i: usize, dst: usize) -> bool {
        let (w, h) = match self.frame(g, i) {
            Some(f) => (f.0 as usize, f.1 as usize),
            None => return false,
        };
        let off = r32(self.rec + 40 + i * 8) as usize;
        let f = g.buf + off;
        let data = r32(f + 16) as usize;
        let compressed = r8(f + 9) != 0;
        let subs = r8(f + 10);
        if subs != 0 {
            return false;
        }
        if !compressed {
            if !fits(data, w * h, g.len) {
                return false;
            }
            copy(dst, g.buf + data, w * h);
            return true;
        }
        let mut p = data;
        for row in 0..h {
            if !fits(p, 2, g.len) {
                return true;
            }
            let cnt = r16(g.buf + p) as usize;
            if cnt == 0 {
                p += 2;
                continue;
            }
            let mut q = p + 2;
            let end = q + cnt;
            let mut x = 0usize;
            while x < w && fits(q, 1, g.len) {
                let b = r8(g.buf + q) as usize;
                q += 1;
                if b & 1 != 0 {
                    x += b >> 1;
                } else if b & 2 != 0 {
                    let n = (b >> 2) + 1;
                    let v = if fits(q, 1, g.len) { r8(g.buf + q) } else { 0 };
                    q += 1;
                    for k in 0..n.min(w - x) {
                        w8(dst + row * w + x + k, v);
                    }
                    x += n;
                } else {
                    let n = (b >> 2) + 1;
                    for k in 0..n.min(w - x) {
                        if fits(q + k, 1, g.len) {
                            w8(dst + row * w + x + k, r8(g.buf + q + k));
                        }
                    }
                    q += n;
                    x += n;
                }
            }
            p = if x >= w { end } else { q };
        }
        true
    }
}

impl Gaf {
    /// The file `path`, read once.
    pub unsafe fn open(path: &[u8]) -> Option<Gaf> {
        let d = fs::cached(path)?;
        if d.len() < 12 {
            return None;
        }
        let buf = d.as_ptr() as usize;
        let n = ri16(buf + 4);
        Some(Gaf { buf, len: d.len(), n: if n < 0 { 0 } else { n as usize } })
    }
    pub unsafe fn entry_at(&self, i: usize) -> Option<GafEntry> {
        if !fits(12 + i * 4, 4, self.len) {
            return None;
        }
        let off = r32(self.buf + 12 + i * 4) as usize;
        if !fits(off, 40, self.len) {
            return None;
        }
        let rec = self.buf + off;
        Some(GafEntry { rec, frames: r16(rec) as usize, kind: r8(rec + 2) })
    }
    /// The first entry of this name (without regard to case).
    pub unsafe fn entry(&self, name: &[u8]) -> Option<GafEntry> {
        for i in 0..self.n {
            if let Some(e) = self.entry_at(i) {
                if eq_ci(e.name(), name) {
                    return Some(e);
                }
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// 3DO

#[derive(Clone, Copy)]
pub struct Tdo {
    pub buf: usize,
    pub len: usize,
}

#[derive(Clone, Copy)]
pub struct Piece {
    /// The piece's offset in the file.
    pub off: usize,
    pub tdo: Tdo,
}

impl Tdo {
    pub unsafe fn open(path: &[u8]) -> Option<Tdo> {
        let d = fs::cached(path)?;
        if d.len() < 52 {
            return None;
        }
        Some(Tdo { buf: d.as_ptr() as usize, len: d.len() })
    }
    pub fn root(&self) -> Piece {
        Piece { off: 0, tdo: *self }
    }
    fn ok(&self, off: usize) -> bool {
        off != 0 && fits(off, 52, self.len)
    }
}

impl Piece {
    #[inline]
    unsafe fn w(&self, i: usize) -> u32 {
        r32(self.tdo.buf + self.off + i * 4)
    }
    pub unsafe fn vertex_count(&self) -> i32 {
        // no more vertices than the file has room for
        (self.w(1) as i32).clamp(0, (self.tdo.len / 12) as i32)
    }
    /// The offset from the parent piece (x, y, z) as the file holds it.
    pub unsafe fn offset(&self) -> (i32, i32, i32) {
        (self.w(4) as i32, self.w(5) as i32, self.w(6) as i32)
    }
    pub unsafe fn name(&self) -> &'static [u8] {
        let o = self.w(7) as usize;
        if o == 0 || o >= self.tdo.len {
            return b"";
        }
        let mut n = 0;
        while o + n < self.tdo.len && r8(self.tdo.buf + o + n) != 0 {
            n += 1;
        }
        bytes(self.tdo.buf + o, n)
    }
    /// The vertex `i` (x, y, z), as the file holds it.
    pub unsafe fn vertex(&self, i: usize) -> (i32, i32, i32) {
        let vo = (self.w(9) as usize).wrapping_add(i.wrapping_mul(12));
        if i > self.tdo.len || !fits(vo, 12, self.tdo.len) {
            return (0, 0, 0);
        }
        let a = self.tdo.buf + vo;
        (ri32(a), ri32(a + 4), ri32(a + 8))
    }
    pub unsafe fn prim_count(&self) -> i32 {
        (self.w(2) as i32).clamp(0, (self.tdo.len / 32) as i32)
    }
    /// The selection primitive (-1 for none), before the file's reordering moves it to the front.
    pub unsafe fn selection(&self) -> i32 {
        self.w(3) as i32
    }
    /// Primitive `i` as the file holds it: (vertex count, address of its 16-bit vertex indices, offset of its texture name or 0).
    pub unsafe fn prim(&self, i: usize) -> (i32, usize, usize) {
        let base = (self.w(10) as usize).wrapping_add(i.wrapping_mul(32));
        if i > self.tdo.len || !fits(base, 32, self.tdo.len) {
            return (0, 0, 0);
        }
        let a = self.tdo.buf + base;
        let idx = r32(a + 12) as usize;
        (ri32(a + 4), if idx == 0 || idx >= self.tdo.len { 0 } else { self.tdo.buf + idx }, r32(a + 16) as usize)
    }
    /// The colour word of primitive `i` as the file holds it.
    pub unsafe fn prim_colour(&self, i: usize) -> i32 {
        let base = (self.w(10) as usize).wrapping_add(i.wrapping_mul(32));
        if i > self.tdo.len || !fits(base, 32, self.tdo.len) {
            return 0;
        }
        ri32(self.tdo.buf + base)
    }
    pub unsafe fn sibling(&self) -> Option<Piece> {
        let o = self.w(11) as usize;
        if self.tdo.ok(o) {
            Some(Piece { off: o, tdo: self.tdo })
        } else {
            None
        }
    }
    pub unsafe fn child(&self) -> Option<Piece> {
        let o = self.w(12) as usize;
        if self.tdo.ok(o) {
            Some(Piece { off: o, tdo: self.tdo })
        } else {
            None
        }
    }
}

/// Visits the pieces of a model in the walk order of the spec (a piece, then its children each with its later siblings, then
/// the piece's later siblings) with each piece's accumulated offset (its own and its ancestors') as `(x, y, z)`; `f` returns
/// false to stop. The depth is limited to 24.
#[inline(never)]
pub unsafe fn walk(t: &Tdo, f: &mut dyn FnMut(Piece, (i32, i32, i32)) -> bool) {
    if t.len < 52 {
        return;
    }
    // stack of (the next sibling to visit, the accumulated offset of that level's parent)
    let mut sib = [0usize; 24];
    let mut acc = [(0i32, 0i32, 0i32); 24];
    let mut depth = 0usize;
    let mut cur = Some(t.root());
    let mut count = 0usize;
    while let Some(p) = cur {
        count += 1;
        if count > 4096 {
            return;
        }
        let o = p.offset();
        let base = acc[depth];
        let here = (base.0.wrapping_add(o.0), base.1.wrapping_add(o.1), base.2.wrapping_add(o.2));
        if !f(p, here) {
            return;
        }
        let nxt = p.sibling().map(|s| s.off).unwrap_or(0);
        match p.child() {
            Some(c) if depth + 1 < 24 => {
                sib[depth] = nxt;
                depth += 1;
                acc[depth] = here;
                cur = Some(c);
            }
            _ => {
                // go to the next sibling, popping the levels that have none
                let mut n = nxt;
                loop {
                    if n != 0 {
                        cur = Some(Piece { off: n, tdo: *t });
                        break;
                    }
                    if depth == 0 {
                        cur = None;
                        break;
                    }
                    depth -= 1;
                    n = sib[depth];
                }
            }
        }
    }
}

/// The parent of each piece of the file: `f(offset, parent offset)` in walk order, `usize::MAX` for the first piece.
#[inline(never)]
pub unsafe fn walk_parents(t: &Tdo, f: &mut dyn FnMut(usize, usize)) {
    if t.len < 52 {
        return;
    }
    let mut sib = [0usize; 24];
    let mut par = [usize::MAX; 25];
    let mut depth = 0usize;
    let mut cur = Some(t.root());
    let mut count = 0usize;
    while let Some(p) = cur {
        count += 1;
        if count > 4096 {
            return;
        }
        f(p.off, par[depth]);
        let nxt = p.sibling().map(|s| s.off).unwrap_or(0);
        match p.child() {
            Some(c) if depth + 1 < 24 => {
                sib[depth] = nxt;
                depth += 1;
                par[depth] = p.off;
                cur = Some(c);
            }
            _ => {
                let mut n = nxt;
                loop {
                    if n != 0 {
                        cur = Some(Piece { off: n, tdo: *t });
                        break;
                    }
                    if depth == 0 {
                        cur = None;
                        break;
                    }
                    depth -= 1;
                    n = sib[depth];
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// COB

#[derive(Clone, Copy)]
pub struct Cob {
    pub buf: usize,
    pub len: usize,
}

impl Cob {
    pub unsafe fn open(path: &[u8]) -> Option<Cob> {
        let d = fs::cached(path)?;
        if d.len() < 44 {
            return None;
        }
        Some(Cob { buf: d.as_ptr() as usize, len: d.len() })
    }
    pub unsafe fn piece_count(&self) -> usize {
        let n = ri32(self.buf + 8);
        if n < 0 {
            0
        } else {
            (n as usize).min(self.len / 4)
        }
    }
    /// The name of piece `i`.
    pub unsafe fn piece_name(&self, i: usize) -> &'static [u8] {
        let tbl = r32(self.buf + 32) as usize;
        let at = tbl.wrapping_add(i.wrapping_mul(4));
        if i > self.len || !fits(at, 4, self.len) {
            return b"";
        }
        let o = r32(self.buf + at) as usize;
        if o >= self.len {
            return b"";
        }
        let mut n = 0;
        while o + n < self.len && r8(self.buf + o + n) != 0 {
            n += 1;
        }
        bytes(self.buf + o, n)
    }
}
