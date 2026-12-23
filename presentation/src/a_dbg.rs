//! Chapter 4.A.4: the map debug overlay (map overlay mode other than 0) and the cursor cross.

use crate::a::{st, UI};
use crate::defs;
use crate::display;
use crate::e;
use crate::mem::*;
use crate::view::*;

/// The feature number `o` of a cell (4.A.4 step 2): 0xffff for none.
#[inline(never)]
pub unsafe fn feature_number(x: i32, y: i32, mw: i32, mh: i32) -> u32 {
    let v = view();
    let nf = r32(v + V_FEATURE_COUNT) as usize;
    // the anchor cell of a row
    for i in 0..nf {
        let f = v + V_FEATURES + i * F_SIZE;
        if r16(f + F_CELL_X) as i32 == x && r16(f + F_CELL_Z) as i32 == y {
            return r16(f + F_FEATURE_INDEX);
        }
    }
    // the feature the map file places
    let dd = defs::d();
    if dd.map_ok != 0 && x >= 0 && y >= 0 && x < mw && y < mh {
        let id = r16(dd.fids as usize + ((y * mw + x) as usize) * 2);
        if id == 0xfffc {
            return 0xfffc;
        }
    }
    // a border cell at which no row of `features` has been anchored in an earlier frame
    if !crate::a::was_anchored(x, y, mw, mh) {
        if x >= mw - 2 {
            return 0xfffd;
        }
        {
            let mut yy = 0;
            while yy < mh && 16 * yy - (defs::cell_h(x, yy) >> 1) < 0 {
                if yy == y {
                    return 0xfffd;
                }
                yy += 1;
            }
            let mut yy = mh - 1;
            while yy >= 0 && 16 * yy - (defs::cell_h(x, yy) >> 1) > 16 * mh - 128 {
                if yy - 1 == y {
                    return 0xfffd;
                }
                yy -= 1;
            }
        }
        if defs::lavaworld() != 0 {
            let (a, b, c, d) = (defs::cell_h(x, y), defs::cell_h(x + 1, y), defs::cell_h(x, y + 1), defs::cell_h(x + 1, y + 1));
            if a.min(b).min(c).min(d) <= ri32(view() + V_SEA_LEVEL) {
                return 0xfffd;
            }
        }
    }
    // another cell of the footprint of a row
    for i in 0..nf {
        let f = v + V_FEATURES + i * F_SIZE;
        let (fx, fz) = crate::b::footprint(r16(f + F_FEATURE_INDEX));
        let ax = r16(f + F_CELL_X) as i32;
        let az = r16(f + F_CELL_Z) as i32;
        if x >= ax && x < ax + fx && y >= az && y < az + fz {
            return 0xfffe;
        }
    }
    0xffff
}

/// The `id` of the lowest unit in the air that holds cell `(x, y)` (mode 2, step 3), 0 for none: `ground` 0 and `carrier` 0, holding
/// the cells of its footprint from its origin cell.
#[inline(never)]
unsafe fn air_unit_at(x: i32, y: i32, mw: i32, mh: i32) -> u32 {
    let v = view();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut best = 0u32;
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_GROUND) != 0 || r16(u + U_CARRIER) != 0 {
            continue;
        }
        let (fx, fz, _) = crate::c::bounds(r16(u + U_UNIT_DEF_INDEX));
        let ax = ri32(u + U_X).wrapping_sub(fx.wrapping_mul(0x80000)).wrapping_add(0x80000) >> 20;
        let az = ri32(u + U_Z).wrapping_sub(fz.wrapping_mul(0x80000)).wrapping_add(0x80000) >> 20;
        if ax < 0 || az < 0 || ax + fx >= mw || az + fz >= mh {
            continue;
        }
        if x >= ax && x < ax + fx && y >= az && y < az + fz {
            let id = r16(u + U_ID);
            if best == 0 || id < best {
                best = id;
            }
        }
    }
    best
}

unsafe fn polygon(col: u32, p: &[(i32, i32); 4]) {
    let a = tmp_alloc(32);
    for k in 0..4 {
        wi32(a + k * 8, p[k].0);
        wi32(a + k * 8 + 4, p[k].1);
    }
    display::Polygon(col as i32, a as i32, 4);
}

/// Stages 2 and 3: the overlay of the map overlay mode, and the cursor cross of mode 2.
#[inline(never)]
pub unsafe fn draw_overlay() {
    let mode = st().overlay as i32;
    if mode == 1 {
        return;
    }
    let v = view();
    let mw = r32(v + V_MAP_WIDTH) as i32;
    let mh = r32(v + V_MAP_HEIGHT) as i32;
    let sea = ri32(v + V_SEA_LEVEL);
    let sx = e::scroll_x();
    let sy = e::scroll_y();
    let cx0 = sx / 16;
    let cy0 = sy / 16;
    let cx1 = (crate::screen::vw() / 16 + cx0 + 1).min(mw - 1);
    let cy1 = mh - 1;
    let cell_count = r32(v + V_CELL_COUNT) as i32;
    let sgw = r32(v + V_GRID_WIDTH) as i32;
    let tm = tmp_mark();
    let mut y = cy0;
    while y < cy1 {
        let mut any = false;
        let mut x = cx0;
        while x < cx1 {
            let h = |xx: i32, yy: i32| defs::cell_h(xx, yy);
            let pt = |xx: i32, yy: i32| -> (i32, i32) { (16 * (xx + 8) - sx, 16 * (yy + 2) - (h(xx, yy) >> 1) - sy) };
            let p0 = pt(x, y);
            let p1 = pt(x + 1, y);
            let p2 = pt(x + 1, y + 1);
            let p3 = pt(x, y + 1);
            if p0.1 < crate::screen::bh() {
                any = true;
            }
            if mode == 3 {
                let c = if h(x, y) > sea { UI[15] } else { UI[13] } as i32;
                display::Line(p0.0, p0.1, p1.0, p1.1, c);
                display::Line(p0.0, p0.1, p3.0, p3.1, c);
                let mut t = Sb::new();
                t.i(crate::a::cell_metal(x, y, mw, mh) as i32);
                display::Text(cs(b"smlfont"), UI[15] as i32, 254, 254, p0.0 + 2, p0.1 + 2, t.ptr());
            } else if mode == 2 {
                let c = if h(x, y) > sea { UI[15] } else { UI[13] } as i32;
                display::Line(p0.0, p0.1, p1.0, p1.1, c);
                display::Line(p0.0, p0.1, p3.0, p3.1, c);
                let idx = y * mw + x;
                let cell = if idx < cell_count { r16(v + V_CELLS + idx as usize * 2) } else { 0 };
                let u = cell & 0x7fff;
                let pts = [p0, p1, p2, p3];
                if u != 0 {
                    polygon(u & 255, &pts);
                } else {
                    let o = feature_number(x, y, mw, mh);
                    if o != 0xffff {
                        polygon((o.wrapping_sub(56)) & 255, &pts);
                    }
                }
                let q = air_unit_at(x, y, mw, mh);
                if q != 0 {
                    display::Line(p0.0, p0.1, p2.0, p2.1, (q & 255) as i32);
                    display::Line(p1.0, p1.1, p3.0, p3.1, (q & 255) as i32);
                }
                if cell & 0x8000 != 0 {
                    let mid = |a: (i32, i32), b: (i32, i32)| ((a.0 + b.0) / 2, (a.1 + b.1) / 2);
                    let m01 = mid(p0, p1);
                    let m12 = mid(p1, p2);
                    let m23 = mid(p2, p3);
                    let m30 = mid(p3, p0);
                    let c = UI[15] as i32;
                    display::Line(m01.0, m01.1 + 2, m12.0 - 2, m12.1, c);
                    display::Line(m12.0 - 2, m12.1, m23.0, m23.1 - 2, c);
                    display::Line(m23.0, m23.1 - 2, m30.0 + 2, m30.1, c);
                    display::Line(m30.0 + 2, m30.1, m01.0, m01.1 + 2, c);
                }
            } else if mode == 4 {
                display::Line(p0.0, p0.1, p1.0, p1.1, UI[0] as i32);
                display::Line(p0.0, p0.1, p3.0, p3.1, UI[0] as i32);
                let sgi = (y / 2) * sgw + x / 2;
                if sgi >= 0 && r8(v + V_SIGHT + sgi as usize) & 3 == 2 {
                    display::Fill(p0.0 - 5, p0.1 - 5, p0.0 + 6, p0.1 + 6, UI[15] as i32);
                }
            }
            x += 1;
        }
        if !any {
            break;
        }
        y += 1;
    }
    tmp_release(tm);
    if mode == 2 {
        let (cx, cz, ch) = e::cursor_world();
        let x = cx - sx + 128;
        let yy = cz - (ch >> 1) - sy + 32;
        let c = UI[15] as i32;
        display::Line(x - 2, yy, x + 2, yy, c);
        display::Line(x, yy - 2, x, yy + 2, c);
    }
}
