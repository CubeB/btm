//! The pose rule (specs/scripts.md, section 4): where each piece's vertices lie, from the pieces' angles and deltas.

use super::math::{Rot3, TrigCache};

/// The shared memory, as the pose reads and writes it.
pub trait Mem {
    fn r16(&self, a: u32) -> u16;
    fn r32(&self, a: u32) -> u32;
    fn w16(&mut self, a: u32, v: u16);
    fn w32(&mut self, a: u32, v: u32);
    fn copy(&mut self, dst: u32, src: u32, n: u32);
    /// The address of a `Ref` that isn't null.
    fn block_base(&self) -> u32;
}

// ModelState
pub const M_COUNT: u32 = 0;
pub const M_POS: u32 = 24;
pub const M_ROOT: u32 = 30;
pub const M_PIECES: u32 = 34;
// ModelPiece
pub const MP_SIZE: u32 = 54;
pub const MP_TRANS: u32 = 4;
pub const MP_ROT: u32 = 16; // short_10, short_12, short_14: axis 0, 1, 2
pub const MP_OFFSET: u32 = 22;
pub const MP_POINTS: u32 = 34;
pub const MP_MODIFIED: u32 = 38;
pub const MP_SIBLING: u32 = 42;
pub const MP_CHILD: u32 = 46;
// Object3do
pub const O_VERTEX_COUNT: u32 = 4;
pub const O_BOX: u32 = 16;
pub const O_VERTICES: u32 = 36;

#[inline(always)]
fn mp(state: u32, piece: i32) -> u32 {
    state + M_PIECES + (piece as u32).wrapping_mul(MP_SIZE)
}

#[inline(always)]
fn rf<M: Mem>(w: &M, a: u32) -> u32 {
    let o = w.r32(a);
    if o == 0 { 0 } else { w.block_base().wrapping_add(o) }
}

#[inline(always)]
fn vec3<M: Mem>(w: &M, a: u32) -> [i32; 3] {
    [w.r32(a) as i32, w.r32(a + 4) as i32, w.r32(a + 8) as i32]
}

#[inline(always)]
fn put3<M: Mem>(w: &mut M, a: u32, v: [i32; 3]) {
    w.w32(a, v[0] as u32);
    w.w32(a + 4, v[1] as u32);
    w.w32(a + 8, v[2] as u32);
}

#[inline(always)]
fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0].wrapping_add(b[0]), a[1].wrapping_add(b[1]), a[2].wrapping_add(b[2])]
}

const PAR_TAB: usize = 64;

/// The record `m` descends from: the one whose `child` chain (the child and its siblings) holds it,
/// the first such record in piece order. The pose reads no `parent` field, as the recordings of the
/// pose hold none. `tab` holds the answer for every record, filled once per pose by `par_table`
/// when the model has at most `PAR_TAB` pieces; larger models scan.
fn par<M: Mem>(w: &M, state: u32, n: i32, tab: &[u32; PAR_TAB], m: u32) -> u32 {
    if n as usize <= PAR_TAB {
        let k = m.wrapping_sub(mp(state, 0)) / MP_SIZE;
        return if (k as i32) < n && mp(state, k as i32) == m { tab[k as usize] } else { 0 };
    }
    let mut j = 0;
    while j < n {
        let x = mp(state, j);
        let mut c = rf(w, x + MP_CHILD);
        while c != 0 {
            if c == m {
                return x;
            }
            c = rf(w, c + MP_SIBLING);
        }
        j += 1;
    }
    0
}

/// One pass over the child chains: the parent of each record, the first in piece order winning.
fn par_table<M: Mem>(w: &M, state: u32, n: i32) -> [u32; PAR_TAB] {
    let mut tab = [0u32; PAR_TAB];
    if n as usize > PAR_TAB {
        return tab;
    }
    let base = mp(state, 0);
    let mut j = 0;
    while j < n {
        let x = mp(state, j);
        let mut c = rf(w, x + MP_CHILD);
        while c != 0 {
            let k = c.wrapping_sub(base) / MP_SIZE;
            if (k as i32) < n && mp(state, k as i32) == c && tab[k as usize] == 0 {
                tab[k as usize] = x;
            }
            c = rf(w, c + MP_SIBLING);
        }
        j += 1;
    }
    tab
}

/// What a piece turns and shifts the points it visits by: bank, heading and pitch, and the delta.
struct Visit {
    turn: [u16; 3],
    shift: [i32; 3],
}

/// Restores the pieces and applies each piece's own and its ancestors' angles and deltas. The spec restores every piece and
/// then poses them. A piece's points depend on no other piece's, and a restored piece stays so, so each piece is done in
/// one go here: a posed piece turns its object's vertices, not a copy of them. The visits that turn nothing only shift,
/// and are added up (the additions wrap, so their order doesn't matter) into the pass of a visit that turns.
pub fn pose_model<M: Mem>(w: &mut M, state: u32, tc: &mut TrigCache) {
    let n = w.r32(state + M_COUNT) as i32;
    let tab = par_table(w, state, n);
    let root = rf(w, state + M_ROOT);
    let visit = |w: &M, v: u32| {
        let up = par(w, state, n, &tab, v);
        let mut turn = [w.r16(v + MP_ROT + 4), w.r16(v + MP_ROT + 2), w.r16(v + MP_ROT)];
        if up == 0 && v == root {
            for (k, a) in turn.iter_mut().enumerate() {
                *a = a.wrapping_add(w.r16(state + M_POS + 2 * k as u32));
            }
        }
        (up, Visit { turn, shift: add(vec3(w, v + MP_TRANS), vec3(w, w.r32(v) + O_BOX)) })
    };
    let mut i = 0;
    while i < n {
        let m = mp(state, i);
        i += 1;
        // restored when it or an ancestor has `modified` 0
        let mut top = m;
        let mut restore = false;
        loop {
            restore |= w.r16(top + MP_MODIFIED) == 0;
            let up = par(w, state, n, &tab, top);
            if up == 0 {
                break;
            }
            top = up;
        }
        if !restore {
            continue;
        }
        w.w16(m + MP_MODIFIED, 0);
        let o = w.r32(m);
        let size = w.r32(o + O_VERTEX_COUNT).wrapping_mul(12);
        let pts = rf(w, m + MP_POINTS);
        let mut src = w.r32(o + O_VERTICES);
        let mut offset = [0; 3];
        if top != root {
            // a top-level piece that isn't the root, or one below it: not posed
            w.copy(pts, src, size);
            put3(w, m + MP_OFFSET, offset);
            continue;
        }
        let (mut up, mut at) = visit(w, m);
        let mut before = [0; 3];
        while at.turn == [0; 3] && up != 0 {
            before = add(before, at.shift);
            (up, at) = visit(w, up);
        }
        loop {
            let rot = Rot3::new(tc, at.turn[0], at.turn[1], at.turn[2]);
            let mut after = at.shift;
            let mut next = None;
            while up != 0 {
                let (above, v) = visit(w, up);
                up = above;
                if v.turn != [0; 3] {
                    next = Some(v);
                    break;
                }
                after = add(after, v.shift);
            }
            let mut k = 0;
            while k != size {
                let p = add(rot.apply(add(vec3(w, src + k), before)), after);
                put3(w, pts + k, p);
                k += 12;
            }
            offset = add(rot.apply(add(offset, before)), after);
            src = pts;
            before = [0; 3];
            match next {
                Some(v) => at = v,
                None => break,
            }
        }
        put3(w, m + MP_OFFSET, offset);
    }
}
