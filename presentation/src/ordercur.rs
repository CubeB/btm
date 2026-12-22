//! The order cursor of one unit (interface spec 4.7, "The order cursor of one unit"): the cursor mode a unit gives for an order mode,
//! a target unit and the cursor's ground point, with the reach tests of the weapons.

use crate::defs::{self, UnitDef};
use crate::math;
use crate::mem::*;
use crate::tdf::Tdf;
use crate::view::*;

/// The unit definition's integer FBI key (0 when absent).
pub unsafe fn ui(d: &UnitDef, k: &[u8]) -> i32 {
    d.int(k)
}

/// The class section of `gamedata/moveinfo.tdf` the definition's `movementclass` names.
#[inline(never)]
unsafe fn class_sec(d: &UnitDef) -> Option<(Tdf, u32)> {
    let dd = defs::d();
    if dd.moveinfo_ok == 0 {
        return None;
    }
    let mc = d.key(b"movementclass")?;
    let mi = dd.moveinfo;
    for k in 0..32 {
        let mut nb = Sb::new();
        nb.s(b"class").i(k);
        let sec = mi.sec(0, nb.bytes());
        if sec == 0 {
            continue;
        }
        if let Some(nm) = mi.get(sec, b"name") {
            if eq_ci(nm, mc) {
                return Some((mi, sec));
            }
        }
    }
    None
}

/// An integer key of the class of the definition when it has one, else of its FBI (`maxwaterdepth`, `minwaterdepth`, ...).
#[inline(never)]
pub unsafe fn class_int(d: &UnitDef, k: &[u8], default: i32) -> i32 {
    if let Some((t, sec)) = class_sec(d) {
        return match t.get(sec, k) {
            Some(v) => atoi(v),
            None => default,
        };
    }
    match d.key(k) {
        Some(v) => atoi(v),
        None => default,
    }
}

/// The unit definition's first weapon etc.: the weapon record named by `weaponN`.
#[inline(never)]
pub unsafe fn weapon(d: &UnitDef, n: u32) -> Option<(Tdf, u32)> {
    let key: &[u8] = match n {
        1 => b"weapon1",
        2 => b"weapon2",
        _ => b"weapon3",
    };
    let name = d.key(key)?;
    defs::weapon_by_name(trim(name))
}

unsafe fn wi(w: &(Tdf, u32), k: &[u8]) -> i32 {
    w.0.int(w.1, k)
}

/// The row of the unit `id` of the view, or 0.
#[inline(never)]
pub unsafe fn row(id: u32) -> usize {
    let v = g().view;
    if v == 0 {
        return 0;
    }
    let (mut lo, mut hi) = (0usize, r32(v + V_UNIT_COUNT) as usize);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let u = v + V_UNITS + mid * U_SIZE;
        let uid = r16(u + U_ID);
        if uid == id {
            return u;
        }
        if uid < id {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    0
}

pub unsafe fn def_of(u: usize) -> Option<&'static mut UnitDef> {
    defs::unit(r16(u + U_UNIT_DEF_INDEX))
}

/// The model height `H` of the unit's type (16.16).
unsafe fn model_h(u: usize) -> i32 {
    match defs::model(r16(u + U_UNIT_DEF_INDEX)) {
        Some(m) => m.height,
        None => 0,
    }
}

unsafe fn airborne(u: usize) -> bool {
    r32(u + U_FLAGS) & 3 == 2
}

/// The top: uy plus the type's model height (16.16).
unsafe fn top(u: usize) -> i32 {
    ri32(u + U_Y).wrapping_add(model_h(u))
}

/// Friendly: the controller is allied to T's owner.
#[inline(never)]
pub unsafe fn friendly(t: usize) -> bool {
    let v = g().view;
    let ctl = r8(v + V_CONTROLLER) as usize;
    let viewer = r8(v + V_VIEWER) as usize;
    let owner = r8(t + U_OWNER) as usize;
    if owner == ctl {
        return true;
    }
    if owner >= 10 {
        return false;
    }
    let prow = v + V_PLAYERS + owner * P_SIZE;
    // `allied` is the viewer's row; `controllerAllied` lives in the ViewPlayer reserved byte? The view gives it as a field of the
    // row (see the player table); while the controller is the viewer the `allied` byte holds the answer.
    if ctl == viewer {
        r8(prow + P_ALLIED) != 0
    } else {
        r8(prow + P_RESERVED) != 0
    }
}

pub unsafe fn own_selectable(t: usize) -> bool {
    r8(t + U_RELATION) & 12 == 12
}

pub unsafe fn mobile(u: usize) -> bool {
    r8(u + U_IMMOBILE) == 0
}

/// Whole parts of a 16.16 position.
fn wh(v: i32) -> i32 {
    v >> 16
}

/// `(dx * dx >> 32) + (dz * dz >> 32) <= R * R` with 64-bit products (4.7, "Reach to a unit").
fn dist_test(dx: i32, dz: i32, r: i32) -> bool {
    let a = ((dx as i64 * dx as i64) >> 32) as i32;
    let b = ((dz as i64 * dz as i64) >> 32) as i32;
    a.wrapping_add(b) <= r.wrapping_mul(r)
}

unsafe fn range_of(w: &(Tdf, u32)) -> i32 {
    match w.0.get(w.1, b"range") {
        Some(v) => atoi(v),
        None => 32767,
    }
}

/// The launch test of a difference (dx, dy, dz) in 16.16 (4.7, "The launch test").
#[inline(never)]
unsafe fn launch(w: &(Tdf, u32), dx: i32, dy: i32, dz: i32) -> bool {
    let vel = match w.0.get(w.1, b"weaponvelocity") {
        Some(s) => atof(s),
        None => 0.0,
    };
    let vv = (vel * 2184.5333333333333) as i64 as f64;
    let ang = match w.0.get(w.1, b"minbarrelangle") {
        Some(s) => atof(s),
        None => -11.25,
    };
    let a = ((ang * core::f64::consts::PI / 180.0) as f32) as f64;
    let gr = ri32(g().view + V_GRAVITY) as f64;
    let (dxf, dyf, dzf) = (dx as f64, dy as f64, dz as f64);
    let d = math::sqrt(dxf * dxf + dzf * dzf);
    let dd = d * d;
    let s2 = vv * vv;
    let h2 = dyf * dyf;
    let sum = h2 + dd;
    let disc = ((s2 + 2.0 * gr * dyf) * s2 + h2 * gr * gr) * dd * dd - dd * dd * gr * gr * sum;
    if disc < 0.0 {
        return false;
    }
    let e = (s2 + gr * dyf) * dd;
    let sq = math::sqrt(disc);
    let high = (sq + e) / (2.0 * sum);
    let low = (e - sq) / (2.0 * sum);
    let acos = |x: f64| -> f64 { math::acos(x) };
    let ah = if high > 0.0 { acos(math::sqrt(high) / vv) } else { core::f64::consts::FRAC_PI_2 };
    let al = if low > 0.0 { acos(math::sqrt(low) / vv) } else { core::f64::consts::FRAC_PI_2 };
    let q = core::f64::consts::FRAC_PI_4;
    (a < ah && ah <= q) || (a < al && al <= q)
}

/// Whether unit `u`'s weapon `w` reaches the unit `t` (4.7, "Reach to a unit").
#[inline(never)]
unsafe fn reach_unit(u: usize, w: &(Tdf, u32), t: usize) -> bool {
    let v = g().view;
    let sea = ri32(v + V_SEA_LEVEL);
    let dx = ri32(t + U_X).wrapping_sub(ri32(u + U_X));
    let dz = ri32(t + U_Z).wrapping_sub(ri32(u + U_Z));
    let dy = ri32(t + U_Y).wrapping_sub(ri32(u + U_Y));
    let r = range_of(w);
    let td = match def_of(t) {
        Some(d) => d,
        None => return false,
    };
    if wi(w, b"waterweapon") != 0 {
        if ui(td, b"floater") == 0 && wh(ri32(t + U_Y)) > sea {
            return false;
        }
        if ui(td, b"canhover") != 0 && wh(model_h(t)) / 2 + wh(ri32(t + U_Y)) > sea {
            return false;
        }
        return dist_test(dx, dz, r);
    }
    if wh(top(u)) <= sea || wh(top(t)) <= sea {
        return false;
    }
    if wi(w, b"toairweapon") != 0 && !airborne(t) {
        return false;
    }
    if wi(w, b"ballistic") != 0 && !launch(w, dx, dy, dz) {
        return false;
    }
    dist_test(dx, dz, r)
}

/// Whether unit `u`'s weapon `w` reaches the point `p` (16.16).
#[inline(never)]
unsafe fn reach_point(u: usize, w: &(Tdf, u32), p: (i32, i32, i32)) -> bool {
    let v = g().view;
    let sea = ri32(v + V_SEA_LEVEL);
    let dx = p.0.wrapping_sub(ri32(u + U_X));
    let dy = p.1.wrapping_sub(ri32(u + U_Y));
    let dz = p.2.wrapping_sub(ri32(u + U_Z));
    let r = range_of(w);
    if !dist_test(dx, dz, r) {
        return false;
    }
    if wi(w, b"waterweapon") != 0 {
        return true;
    }
    if wh(top(u)) <= sea {
        return false;
    }
    if wi(w, b"ballistic") != 0 && !launch(w, dx, dy, dz) {
        return false;
    }
    true
}

/// The feature under P: (the feature row, reclaimable, in sight) or none.
#[inline(never)]
pub unsafe fn feature_under(p: (i32, i32, i32)) -> Option<(usize, bool, bool)> {
    let v = g().view;
    let (cx, cz) = (p.0 / 65536 / 16, p.2 / 65536 / 16);
    let n = r32(v + V_FEATURE_COUNT) as usize;
    let (mx, mz) = crate::b::footprint_max();
    // rows in map order: only those whose cellZ is in cz - mz + 1 ..= cz can hold the cell
    let (from, to) = if !crate::b::rows_sorted() {
        (0, n)
    } else if cx < 0 || cz < 0 {
        (0, 0)
    } else {
        // the first row whose cellZ is not below z (cellZ is 16 bits)
        let first = |z: i64| if z > 0xffff { n } else { crate::b::first_row(v, n, (z as u32) << 16) };
        (first((cz as i64 - mz as i64 + 1).max(0)), first(cz as i64 + 1))
    };
    for i in from..to {
        let f = v + V_FEATURES + i * F_SIZE;
        let (ax, az) = (r16(f + F_CELL_X) as i32, r16(f + F_CELL_Z) as i32);
        // the footprint is not below 0 cells: a feature whose corner is past the cell cannot hold it; nor can one whose corner
        // is farther from the cell than any footprint reaches
        if cx < ax || cz < az || cx - ax >= mx || cz - az >= mz {
            continue;
        }
        let idx = r16(f + F_FEATURE_INDEX);
        let (fx, fz) = crate::b::footprint(idx);
        if cx >= ax && cx < ax + fx && cz >= az && cz < az + fz {
            let reclaim = crate::b::feature_int(idx, b"reclaimable") & 1 != 0;
            // in sight: the sight cell of (x >> 5, (z - (y >> 1)) >> 5) of P's whole parts (Qi2)
            let (x, y, z) = (p.0 >> 16, p.1 >> 16, p.2 >> 16);
            let sx = x >> 5;
            let sz = (z - (y >> 1)) >> 5;
            let gw = ri32(v + V_GRID_WIDTH);
            let gh = ri32(v + V_GRID_HEIGHT);
            let mut insight = false;
            if sx >= 0 && sz >= 0 && sx < gw && sz < gh {
                let idx2 = (sz * gw + sx) as usize;
                if idx2 < 1 << 20 {
                    insight = r8(v + V_SIGHT + idx2) & 3 != 0;
                }
            }
            return Some((f, reclaim, insight));
        }
    }
    None
}

unsafe fn feature_reclaimable_in_sight(p: (i32, i32, i32)) -> bool {
    match feature_under(p) {
        Some((_, r, s)) => r && s,
        None => false,
    }
}

#[inline(never)]
unsafe fn can_repair(du: &UnitDef, t: usize) -> bool {
    let v = g().view;
    if ui(du, b"canreclamate") == 0 {
        return false;
    }
    let td = match def_of(t) {
        Some(d) => d,
        None => return false,
    };
    if r16(t + U_HEALTH) as i16 as i32 == ui(td, b"maxdamage") {
        return false;
    }
    if airborne(t) {
        return false;
    }
    let sea = ri32(v + V_SEA_LEVEL);
    let tp = wh(top(t));
    if ui(du, b"canfly") != 0 && ui(du, b"amphibious") == 0 {
        if tp < sea {
            return false;
        }
    } else if ui(du, b"canfly") == 0 {
        let mw = class_int(du, b"maxwaterdepth", 10000) as i16 as i32;
        if tp < sea - mw {
            return false;
        }
    }
    true
}

#[inline(never)]
unsafe fn can_reclaim(du: &UnitDef, t: usize) -> bool {
    if ui(du, b"canreclamate") == 0 || airborne(t) {
        return false;
    }
    match def_of(t) {
        Some(td) => ui(td, b"cancapture") == 0,
        None => false,
    }
}

#[inline(never)]
unsafe fn can_load(du: &UnitDef, uid: u32, t: usize) -> bool {
    let v = g().view;
    let td = match def_of(t) {
        Some(d) => d,
        None => return false,
    };
    if ui(td, b"cantbetransported") != 0 || ui(du, b"canload") == 0 {
        return false;
    }
    // fewer units than D's transportcapacity have u's id plus one as their carrier
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut carried = 0;
    for i in 0..n {
        let r = v + V_UNITS + i * U_SIZE;
        if r16(r + U_CARRIER) == uid + 1 {
            carried += 1;
        }
    }
    if carried >= ui(du, b"transportcapacity") {
        return false;
    }
    if !mobile(t) {
        return false;
    }
    let fx = match defs::unit(r16(t + U_UNIT_DEF_INDEX)) {
        Some(d) => d.fx as i32,
        None => 0,
    };
    if fx > ui(du, b"transportsize") {
        return false;
    }
    if airborne(t) {
        return false;
    }
    if ui(du, b"canfly") == 0 && class_int(td, b"minwaterdepth", -10000) as i16 as i32 >= 0 {
        return false;
    }
    let sea = ri32(v + V_SEA_LEVEL);
    if (ri32(t + U_Y) as i64 + model_h(t) as i64) <= sea as i64 * 65536 {
        return false;
    }
    ri32(t + U_BUILD_LEFT) == 0
}

/// The order cursor for unit `u` (a row) in order mode `mode`, with the target `t` (a row, or 0) and the point `p` (4.7).
#[inline(never)]
pub unsafe fn order_cursor(mode: i32, u: usize, t: usize, p: (i32, i32, i32), itype: i32) -> i32 {
    let v = g().view;
    let du = match def_of(u) {
        Some(d) => d,
        None => return 19,
    };
    let uid = r16(u + U_ID);
    let enemy = t != 0 && !friendly(t);
    let fr = t != 0 && friendly(t);
    let mob = mobile(u);
    let mode3 = |du: &UnitDef| -> i32 {
        if ui(du, b"canattack") == 0 {
            return 19;
        }
        let w1 = weapon(du, 1);
        if let Some(w) = &w1 {
            if wi(w, b"dropped") != 0 {
                return 2;
            }
        }
        if mob {
            return 1;
        }
        let w = match w1 {
            Some(w) => w,
            None => return 3,
        };
        if t != 0 {
            if reach_unit(u, &w, t) { 1 } else { 3 }
        } else if !reach_point(u, &w, p) || wi(&w, b"toairweapon") != 0 {
            3
        } else {
            1
        }
    };
    let mode12 = |du: &UnitDef| -> i32 {
        if ui(du, b"canreclamate") != 0 && feature_reclaimable_in_sight(p) {
            return 11;
        }
        if t != 0 && can_reclaim(du, t) {
            return 11;
        }
        19
    };
    match mode {
        3 => mode3(du),
        9 => {
            if ui(du, b"canpatrol") != 0 {
                7
            } else {
                19
            }
        }
        8 => {
            if t != 0 && can_repair(du, t) {
                6
            } else {
                19
            }
        }
        7 => {
            if ui(du, b"canguard") != 0 && fr {
                let tf = match def_of(t) {
                    Some(d) => ui(d, b"canfly") != 0,
                    None => false,
                };
                if ui(du, b"canfly") != 0 || !tf {
                    return 5;
                }
            }
            19
        }
        12 => mode12(du),
        13 => {
            if ui(du, b"cancapture") != 0 && t != 0 && r8(t + U_OWNER) != r8(u + U_OWNER) {
                4
            } else {
                19
            }
        }
        6 => {
            if t != 0 && can_load(du, uid, t) {
                if ui(du, b"canfly") != 0 { 8 } else { 12 }
            } else {
                19
            }
        }
        5 => {
            if ui(du, b"canload") != 0 {
                13
            } else {
                19
            }
        }
        14 => {
            if side_has_menu(u) && mob {
                16
            } else {
                19
            }
        }
        4 => {
            if ui(du, b"candgun") != 0 {
                let w3 = weapon(du, 3);
                let owner = r8(u + U_OWNER) as usize;
                let pr = v + V_PLAYERS + owner.min(9) * P_SIZE;
                let (en, me) = (rf32(pr + P_ENERGY), rf32(pr + P_METAL));
                if let Some(w) = w3 {
                    let eps = atof(w.0.get(w.1, b"energypershot").unwrap_or(b"0")) as f32;
                    let mps = atof(w.0.get(w.1, b"metalpershot").unwrap_or(b"0")) as f32;
                    if en < eps || me < mps {
                        return 3;
                    }
                }
                1
            } else {
                19
            }
        }
        11 => 9,
        2 => {
            if ui(du, b"canmove") == 0 {
                return 19;
            }
            if ui(du, b"canresurrect") != 0 && feature_reclaimable_in_sight(p) {
                return 10;
            }
            if t == 0 || !mob {
                return 14;
            }
            if ui(du, b"cancapture") != 0 && enemy {
                return 4;
            }
            if enemy && can_reclaim(du, t) {
                return 11;
            }
            if fr && can_repair(du, t) {
                return 6;
            }
            if let Some(td) = def_of(t) {
                if ui(du, b"canfly") != 0 && ui(td, b"isairbase") != 0 {
                    return 13;
                }
            }
            if can_load(du, uid, t) {
                return if ui(du, b"canfly") != 0 { 8 } else { 12 };
            }
            if ui(du, b"canguard") != 0 && fr {
                return 5;
            }
            14
        }
        1 => {
            if itype == 1 {
                if t != 0 && own_selectable(t) {
                    return 15;
                }
                if enemy {
                    return 17;
                }
                if fr {
                    return 18;
                }
                if ui(du, b"canresurrect") != 0 && feature_reclaimable_in_sight(p) {
                    return 18;
                }
                if ui(du, b"canreclamate") != 0 && feature_reclaimable_in_sight(p) {
                    return 18;
                }
                19
            } else {
                if ui(du, b"canattack") != 0 && enemy {
                    return mode3(du);
                }
                if ui(du, b"canreclamate") != 0 && enemy {
                    return mode12(du);
                }
                if t != 0 && can_repair(du, t) && ri32(t + U_BUILD_LEFT) != 0 {
                    return 6;
                }
                if t != 0 && own_selectable(t) {
                    return 15;
                }
                if ui(du, b"canresurrect") != 0 && feature_reclaimable_in_sight(p) {
                    return 10;
                }
                if ui(du, b"canreclamate") != 0 && feature_reclaimable_in_sight(p) {
                    return 11;
                }
                if ui(du, b"canmove") != 0 {
                    14
                } else {
                    19
                }
            }
        }
        _ => 19,
    }
}

/// Whether the definition has a build menu (4.4): its type has build pages.
unsafe fn side_has_menu(u: usize) -> bool {
    crate::side::has_pages(r16(u + U_UNIT_DEF_INDEX))
}
