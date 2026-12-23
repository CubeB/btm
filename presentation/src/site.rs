//! Placing a build site (interface spec 4.4.7): the site's cell, its height and its validity, and the click that places it.

use crate::defs;
use crate::mem::*;
use crate::ordercur::class_int;
use crate::ui::u;
use crate::view::*;
use crate::send;

fn s16(v: i32) -> i32 {
    v as i16 as i32
}

/// The yard map of the type (`fx * fz` bytes, row by row) from its FBI key `YardMap`; None when no yard map is defined.
#[inline(never)]
unsafe fn yard(d: &defs::UnitDef, fx: i32, fz: i32, out: &mut [u8; 400]) -> bool {
    let total = (fx * fz).max(0) as usize;
    if total == 0 || total > 400 {
        return false;
    }
    let text = d.key(b"yardmap").unwrap_or(b"");
    let mut n = 0usize;
    let mut last = None;
    for &ch in text {
        if n >= total {
            break;
        }
        let code: Option<u8> = match ch {
            b'.' => Some(0x00),
            b'f' => Some(0x6f),
            b'o' => Some(0x2f),
            b'c' => Some(0x2d),
            b'O' => Some(0x2b),
            b'w' => Some(0x37),
            b'C' => Some(0x35),
            b'y' => Some(0x29),
            b'Y' => Some(0x31),
            b'G' => Some(0x8f),
            _ => None,
        };
        if let Some(c) = code {
            out[n] = c;
            n += 1;
            last = Some(c);
        } else {
            last = None;
        }
    }
    if n < total {
        match last {
            Some(c) => {
                while n < total {
                    out[n] = c;
                    n += 1;
                }
            }
            None => return false,
        }
    }
    true
}

unsafe fn hc(x: i32, y: i32) -> i32 {
    defs::cell_h(x, y)
}
unsafe fn low(x: i32, y: i32) -> i32 {
    hc(x, y).min(hc(x + 1, y)).min(hc(x, y + 1)).min(hc(x + 1, y + 1))
}
unsafe fn high(x: i32, y: i32) -> i32 {
    hc(x, y).max(hc(x + 1, y)).max(hc(x, y + 1)).max(hc(x + 1, y + 1))
}

/// The feature definition index of the feature the number `o` stands for at the cell, and whether the cell is blocking.
#[inline(never)]
unsafe fn cell_feature(x: i32, y: i32, mw: i32, mh: i32) -> (bool, Option<u32>) {
    let o = crate::a_dbg::feature_number(x, y, mw, mh);
    if (0xfffb..=0xfffd).contains(&o) {
        return (true, None);
    }
    if o == 0xfffe {
        let v = g().view;
        let nf = r32(v + V_FEATURE_COUNT) as usize;
        for i in 0..nf {
            let f = v + V_FEATURES + i * F_SIZE;
            let idx = r16(f + F_FEATURE_INDEX);
            let (fx, fz) = crate::b::footprint(idx);
            let (ax, az) = (r16(f + F_CELL_X) as i32, r16(f + F_CELL_Z) as i32);
            if x >= ax && x < ax + fx && y >= az && y < az + fz {
                let blk = crate::b::feature_int(idx, b"blocking") & 1 != 0;
                return (blk, Some(idx));
            }
        }
        return (false, None);
    }
    if o < 0xfffb {
        let blk = crate::b::feature_int(o, b"blocking") & 1 != 0;
        return (blk, Some(o));
    }
    (false, None)
}

/// The build site test at the cell for the definition: (valid, the height `h`).
#[inline(never)]
pub unsafe fn test(def: u32, cx: i32, cz: i32) -> (bool, i32) {
    let v = g().view;
    let d = match defs::unit(def) {
        Some(d) => d,
        None => return (false, 0),
    };
    let (fx, fz) = (s16(d.int(b"footprintx")), s16(d.int(b"footprintz")));
    let mw = ri32(v + V_MAP_WIDTH);
    let mh = ri32(v + V_MAP_HEIGHT);
    // 1. bounds
    if cx < 1 || cz < 1 || cx + fx >= mw || cz + fz >= mh {
        return (false, 0);
    }
    let mut ym = [0u8; 400];
    let have_yard = yard(d, fx, fz, &mut ym);
    let sea = ri32(v + V_SEA_LEVEL);
    let maxwd = class_int(d, b"maxwaterdepth", 10000) as i16 as i32;
    let minwd = class_int(d, b"minwaterdepth", -10000) as i16 as i32;
    let mut maxslope = class_int(d, b"maxslope", 255) & 255;
    let maxwslope = class_int(d, b"maxwaterslope", 255) & 255;
    if maxwslope < maxslope {
        maxslope = maxwslope;
    }
    let draft = d.int(b"waterline") & 255;
    // the ground level (step 4's G) does not depend on the other steps
    let (mut l, mut hh, mut k) = (255, 0, 0);
    if have_yard {
        for r in 0..fz {
            for c in 0..fx {
                let m = ym[(r * fx + c) as usize];
                if m & 0x08 != 0 {
                    l = l.min(low(cx + c, cz + r));
                    hh = hh.max(high(cx + c, cz + r));
                }
                if m & 0x10 != 0 {
                    k = k.max(high(cx + c, cz + r));
                }
            }
        }
    }
    let gl = if hh < l { (sea - draft) & 255 } else { l };
    let mut valid = true;
    // 2. sight
    let tx = (8 * (fx + 2 * cx)) >> 5;
    let ty = (8 * (fz + 2 * cz) - (hc(cx, cz) >> 1)) >> 5;
    let gw = ri32(v + V_GRID_WIDTH);
    let gh = ri32(v + V_GRID_HEIGHT);
    let mut sv = 0u32;
    let mut sbyte = 0u32;
    if tx < 0 || ty < 0 || tx >= gw || ty >= gh {
        valid = false;
    } else {
        let idx = (gw * ty + tx) as usize;
        sbyte = if idx < 1 << 20 { r8(v + V_SIGHT + idx) } else { 0 };
        sv = sbyte & 3;
        if sv == 0 {
            valid = false;
        }
    }
    let sflag = if r16(v + V_SIGHT_OPTIONS) & 2 == 0 {
        true
    } else if r8(v + V_CONTROLLER) == r8(v + V_VIEWER) {
        sv == 2
    } else {
        sbyte & 0x80 != 0
    };
    let eye_s = sflag as i32;
    // 3. cells
    if valid && have_yard {
        let cell_count = r32(v + V_CELL_COUNT) as i64;
        'outer: for r in 0..fz {
            for c in 0..fx {
                let m = ym[(r * fx + c) as usize];
                let (x, y) = (cx + c, cz + r);
                let idx = mw as i64 * y as i64 + x as i64;
                let entry = if idx >= 0 && idx < cell_count { r16(v + V_CELLS + idx as usize * 2) } else { 0 };
                let unit = entry & 0x7fff;
                let flag = entry & 0x8000 != 0;
                if m & 0x01 != 0 && flag && eye_s == 1 {
                    valid = false;
                    break 'outer;
                }
                if m & 0x06 != 0 && unit != 0 && eye_s == 1 {
                    valid = false;
                    break 'outer;
                }
                if m & 0x60 != 0 {
                    let (blocking, fdef) = cell_feature(x, y, mw, mh);
                    if m & 0x20 != 0 && blocking {
                        valid = false;
                        break 'outer;
                    }
                    if m & 0x40 != 0 {
                        if let Some(fd) = fdef {
                            if crate::b::feature_int(fd, b"indestructible") & 1 != 0 {
                                valid = false;
                                break 'outer;
                            }
                        }
                    }
                }
            }
        }
    }
    // 4. the site
    if valid {
        if have_yard {
            let mut vent = false;
            let mut geo = false;
            for r in 0..fz {
                for c in 0..fx {
                    if ym[(r * fx + c) as usize] & 0x80 != 0 {
                        vent = true;
                        let (_, fdef) = cell_feature(cx + c, cz + r, mw, mh);
                        if let Some(fd) = fdef {
                            if crate::b::feature_int(fd, b"geothermal") & 1 != 0 {
                                geo = true;
                            }
                        }
                    }
                }
            }
            if vent && !geo {
                valid = false;
            }
        }
        if hh >= l && hh - l > maxslope {
            valid = false;
        }
        if k > gl {
            valid = false;
        }
        if l < sea - maxwd {
            valid = false;
        }
        if hh.max(k) > sea - minwd {
            valid = false;
        }
    }
    (valid, gl)
}

/// The cell of the site whose middle is at the ground point.
#[inline(always)]
fn cell_at(p: (i32, i32, i32), fx: i32, fz: i32) -> (i32, i32) {
    let cx = s16(p.0.wrapping_sub(fx.wrapping_mul(524288)).wrapping_add(524288) >> 20);
    let cz = s16(p.2.wrapping_sub(fz.wrapping_mul(524288)).wrapping_add(524288) >> 20);
    (cx, cz)
}

/// The site values of a pass (4.4.7), made right after the cursor's ground point P (16.16).
#[inline(never)]
pub unsafe fn values(p: (i32, i32, i32)) {
    let s = u();
    let def = s.build_def as u32;
    let d = match defs::unit(def) {
        Some(d) => d,
        None => return,
    };
    let (fx, fz) = (s16(d.int(b"footprintx")), s16(d.int(b"footprintz")));
    let (cx, cz) = cell_at(p, fx, fz);
    #[cfg(feature = "mods")]
    let (cx, cz) = crate::mods::build_site(def, cx, cz);
    let (valid, h) = test(def, cx, cz);
    s.box_start = [16 * cx, 16 * cz, h];
    s.box_end = [16 * (cx + fx), 16 * (cz + fz), h];
    s.site_valid = valid as i32;
    s.site_h = h;
    s.site_cell = [cx, cz];
}

/// The site of a click whose pass made no site values (a click off the battle view): its cell is the click's own, its validity and
/// height those the last preview left (4.4.7), unless a mod moves it.
#[cfg(feature = "mods")]
unsafe fn click_site(def: u32, d: &defs::UnitDef) {
    if crate::mods::SITE_FRESH {
        return;
    }
    let s = u();
    let from = cell_at(crate::e::cursor_world16(), s16(d.int(b"footprintx")), s16(d.int(b"footprintz")));
    let to = crate::mods::build_site(def, from.0, from.1);
    if to != from {
        let (valid, h) = test(def, to.0, to.1);
        s.site_valid = valid as i32;
        s.site_h = h;
    }
    s.site_cell = [to.0, to.1];
}

/// A left button-down in order mode 14 (4.4.7).
#[inline(never)]
pub unsafe fn click(shift: bool) {
    let s = u();
    let def = s.build_def as u32;
    let d = match defs::unit(def) {
        Some(d) => d,
        None => return,
    };
    #[cfg(feature = "mods")]
    click_site(def, d);
    if s.site_valid != 0 {
        let (fx, fz) = (s16(d.int(b"footprintx")), s16(d.int(b"footprintz")));
        #[cfg(not(feature = "mods"))]
        let (cx, cz) = cell_at(crate::e::cursor_world16(), fx, fz);
        #[cfg(feature = "mods")]
        let [cx, cz] = s.site_cell;
        let pos = [(fx + 2 * cx).wrapping_mul(524288), s.site_h.wrapping_mul(65536), (fz + 2 * cz).wrapping_mul(524288)];
        send::group_command(send::ORDERS_GROUP_BUILD, 0, 0, shift as i32, None, Some(pos), def as i32, 0);
        crate::request_named(b"oktobuild", -585);
        if shift {
            s.ret_shift = 1;
        } else {
            s.omode = 1;
            crate::gui_in::release_order_buttons();
        }
    } else {
        crate::request_named(b"notoktobuild", -585);
    }
}
