//! Chapter 4.A.6 and 4.A.8: the order overlays (Shift held), the hit point bars and the group digits.

use crate::a::{st, UI};
use crate::defs;
use crate::display;
use crate::e;
use crate::formats::Gaf;
use crate::math::whole;
use crate::mem::*;
use crate::view::*;

// The order table (4.A.6): for the kinds 0 to 67 the draw mask and the marker animation, from the kind's number.
const MASK: [u8; 68] = [
    0, 0, 8, 8, 8, 8, 8, 8, 8, 8, 0, 0, 0, 0, 8, 0, 0, 0, 0x12, 0, 8, 8, 0, 0x18, 0, 0x13, 0x12, 0, 0, 0x12, 2, 2, 0x12, 0x12, 0x12,
    0x12, 0x18, 0x12, 0, 0, 0, 0x10, 0x10, 0, 0, 0, 8, 8, 0, 2, 0, 8, 0, 8, 3, 2, 2, 8, 2, 2, 2, 2, 0, 0, 0, 8, 0, 0,
];
const ANIM: [u8; 68] = [
    0, 0, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 4, 0, 0, 0, 5, 0, 12, 13, 0, 6, 0, 0, 14, 0, 0, 7, 14, 7, 11, 11, 7, 6, 6, 11, 0, 0, 0,
    15, 15, 0, 0, 0, 1, 9, 0, 5, 0, 6, 0, 14, 0, 14, 7, 8, 11, 11, 7, 6, 0, 0, 0, 9, 0, 0,
];
const ANIM_NAMES: &[u8] = b"cursorattack cursorairstrike cursortoofar cursorcapture cursordefend cursorrepair cursorpatrol cursorpickup cursorteleport cursorrevive cursorreclamate cursorload cursorunload cursormove cursorselect cursorfindsite cursorred cursorgrn cursornormal cursorhourglass";

#[inline(never)]
fn anim_name(n: usize) -> &'static [u8] {
    // names 1 to 20
    let mut i = 1;
    let mut start = 0;
    let s = ANIM_NAMES;
    let mut k = 0;
    while k <= s.len() {
        if k == s.len() || s[k] == b' ' {
            if i == n {
                return &s[start..k];
            }
            i += 1;
            start = k + 1;
        }
        k += 1;
    }
    b""
}

unsafe fn sx_of(wx: i32) -> i32 {
    whole(wx) - e::scroll_x() + 128
}
unsafe fn sy_of(wy: i32, wz: i32) -> i32 {
    whole(wz) - (whole(wy) >> 1) - e::scroll_y() + 32
}

/// The units' row of a unit id in the view (binary search), or 0.
#[inline(never)]
pub unsafe fn find_unit(id: u32) -> usize {
    let v = view();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let (mut lo, mut hi) = (0usize, n);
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

/// Whether the controller has an eye on the sight cell of the point (4.A.5, 4.B.7): with line of sight on, the cell is in
/// sight while the controller is the viewer and has the controller's eye bit while it is not; with it off, not hidden.
#[inline(never)]
unsafe fn controller_point_seen(p: (i32, i32, i32)) -> bool {
    let v = view();
    let xw = (p.0 >> 16) as i16 as i32;
    let yw = (p.1 >> 16) as i16 as i32;
    let zw = (p.2 >> 16) as i16 as i32;
    let c = xw >> 5;
    let r = (zw - (yw >> 1)) >> 5;
    let gw = ri32(v + V_GRID_WIDTH);
    let gh = ri32(v + V_GRID_HEIGHT);
    if c < 0 || c >= gw || r < 0 || r >= gh {
        return false;
    }
    let idx = r as usize * gw as usize + c as usize;
    if idx >= 1_048_576 {
        return false;
    }
    let b = r8(v + V_SIGHT + idx);
    if r16(v + V_SIGHT_OPTIONS) & 2 != 0 {
        if r8(v + V_CONTROLLER) == r8(v + V_VIEWER) {
            b & 3 == 2
        } else {
            b & 0x80 != 0
        }
    } else {
        b & 3 != 0
    }
}

/// 4.A.6.2: whether the controller sees the target unit whose row is `t`.
#[inline(never)]
unsafe fn controller_sees(t: usize) -> bool {
    let v = view();
    if r8(t + U_OWNER) == r8(v + V_CONTROLLER) {
        return true;
    }
    if r32(t + U_ACTIVATE_FLAGS) & 4 != 0 {
        return false;
    }
    let def = r16(t + U_UNIT_DEF_INDEX);
    let (fx, fz, hh) = crate::c::bounds(def);
    let (x, y, z) = (ri32(t + U_X), ri32(t + U_Y), ri32(t + U_Z));
    if r32(t + U_FLAGS) & 0x200 == 0 && y.wrapping_add(hh) < ri32(v + V_SEA_LEVEL).wrapping_shl(16) {
        return false;
    }
    let (lx, ly, lz) = (x.wrapping_sub(fx.wrapping_mul(0x80000)), y, z.wrapping_sub(fz.wrapping_mul(0x80000)));
    let (hx, hy, hz) = (x.wrapping_add(fx.wrapping_mul(0x80000)), y.wrapping_add(hh), z.wrapping_add(fz.wrapping_mul(0x80000)));
    controller_point_seen((lx, hy, lz))
        || controller_point_seen((hx, hy, lz))
        || controller_point_seen((hx, ly, hz))
        || controller_point_seen((lx, ly, hz))
}

/// The order's place and the last seen place of its target (4.A.6.2); `oi` is the order's row.
#[inline(never)]
unsafe fn place(oi: usize, o: usize) -> (i32, i32, i32) {
    let s = st();
    let target = r16(o + O_TARGET);
    if target != 0 {
        let t = find_unit(target - 1);
        let seen = s.seen as usize + oi.min(V_ORDER_ROWS - 1) * 8;
        let flag = s.seen as usize + V_ORDER_ROWS * 8 + oi.min(V_ORDER_ROWS - 1);
        let has_last = r8(flag) != 0;
        if t != 0 {
            let (x, y, z) = (ri32(t + U_X), ri32(t + U_Y), ri32(t + U_Z));
            if has_last && !controller_sees(t) {
                return (ri32(seen).wrapping_shl(16), y, ri32(seen + 4).wrapping_shl(16));
            }
            wi32(seen, whole(x));
            wi32(seen + 4, whole(z));
            w8(flag, 1);
            return (x, y, z);
        }
        if has_last {
            return (ri32(seen).wrapping_shl(16), ri32(o + O_Y), ri32(seen + 4).wrapping_shl(16));
        }
    }
    (ri32(o + O_X), ri32(o + O_Y), ri32(o + O_Z))
}

unsafe fn cursor_entry(n: usize) -> Option<(crate::formats::Gaf, crate::formats::GafEntry)> {
    let g = Gaf::open(b"anims\\cursors.gaf")?;
    let e = g.entry(anim_name(n))?;
    Some((g, e))
}

#[inline(never)]
unsafe fn marker(anim: usize, p: (i32, i32, i32), tick: i32, unit: usize) {
    if anim == 0 {
        return;
    }
    if st().show_ranges != 0 && (anim == 1 || anim == 2) {
        weapon_circles(p, unit, tick);
    }
    if let Some((_, en)) = cursor_entry(anim) {
        if en.frames == 0 {
            return;
        }
        let dur = (en.duration(0) as i32).max(1);
        let nn = (tick / (2 * dur)) % en.frames as i32;
        let mut nb = Sb::new();
        nb.s(b"anims/cursors.gaf:").s(en.name()).c(b':').i(nn);
        display::SpriteBlend(nb.ptr(), sx_of(p.0), sy_of(p.1, p.2));
    }
}

#[inline(never)]
unsafe fn trail(base: (i32, i32, i32), end: (i32, i32, i32), created: u32, tick: i32) {
    let g = match Gaf::open(b"anims\\cursors.gaf") {
        Some(g) => g,
        None => return,
    };
    let en = match g.entry(b"pathicon") {
        Some(e) => e,
        None => return,
    };
    if en.frames == 0 {
        return;
    }
    let dur = (en.duration(0) as i64).max(1);
    let d = (end.0.wrapping_sub(base.0), end.1.wrapping_sub(base.1), end.2.wrapping_sub(base.2));
    let t = (tick as i64 - created as i64).max(0);
    let (fx, fy, fz) = (d.0 as f64, d.1 as f64, d.2 as f64);
    let dist = crate::math::sqrt(fx * fx + fy * fy + fz * fz) as i64;
    if dist < 65536 {
        return;
    }
    let mut p = (t % 30) * 0x300000 / 30;
    let nf = en.frames as i64;
    let mut idx = (t / dur) % nf;
    while p < dist {
        let f = (p << 16) / dist;
        let q = (
            base.0.wrapping_add(((d.0 as i64 * f) >> 16) as i32),
            base.1.wrapping_add(((d.1 as i64 * f) >> 16) as i32),
            base.2.wrapping_add(((d.2 as i64 * f) >> 16) as i32),
        );
        let mut nb = Sb::new();
        nb.s(b"anims/cursors.gaf:pathicon:").i(idx as i32);
        display::Sprite(nb.ptr(), sx_of(q.0), sy_of(q.1, q.2));
        idx = (idx + 1) % nf;
        p += 0x300000;
    }
}

/// 4.A.6.1: the build footprint of an order.
#[inline(never)]
unsafe fn footprint(o: usize, pos: (i32, i32, i32), selected: bool, tick: i32) {
    let def = r16(o + O_BUILD_DEF_INDEX);
    if def == 0 {
        return;
    }
    let (fx, fz, hh) = crate::c::bounds(def);
    let lo = (pos.0.wrapping_sub(fx.wrapping_mul(0x80000)), pos.1, pos.2.wrapping_sub(fz.wrapping_mul(0x80000)));
    let hi = (pos.0.wrapping_add(fx.wrapping_mul(0x80000)), pos.1.wrapping_add(hh), pos.2.wrapping_add(fz.wrapping_mul(0x80000)));
    let l = sx_of(lo.0);
    let t = sy_of(lo.1, lo.2);
    let rr = sx_of(hi.0);
    let b = sy_of(lo.1, hi.2);
    let level = (tick - r32(o + O_CREATED) as i32).clamp(0, 10);
    let dx = (rr - l) * level / 10;
    let dy = (b - t) * level / 10;
    let (outer, inner) = if selected { (UI[3] as i32, UI[10] as i32) } else { (UI[1] as i32, UI[9] as i32) };
    display::Line(l + dx - 1, t - 1, l + dx - 1, b + 1, outer);
    display::Line(rr - dx + 1, t - 1, rr - dx + 1, b + 1, outer);
    display::Line(l - 1, t + dy - 1, rr + 1, t + dy - 1, outer);
    display::Line(l - 1, b - dy + 1, rr + 1, b - dy + 1, outer);
    display::Line(l + dx, t, l + dx, b, inner);
    display::Line(rr - dx, t, rr - dx, b, inner);
    display::Line(l, t + dy, rr, t + dy, inner);
    display::Line(l, b - dy, rr, b - dy, inner);
}

/// Whether the unit's definition lists builds (the key `builder`).
#[inline(never)]
unsafe fn has_build_menu(id: u32) -> bool {
    let u = find_unit(id);
    if u == 0 {
        return false;
    }
    match defs::unit(r16(u + U_UNIT_DEF_INDEX)) {
        Some(d) => d.int(b"builder") != 0,
        None => false,
    }
}

/// Stage 14: the order overlays, while Shift is held.
#[inline(never)]
pub unsafe fn draw() {
    let v = view();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let tick = r32(v + V_TICK) as i32;
    let followed = e::followed_unit();
    let primary = crate::primary_selected();
    let hovered = crate::hovered_unit();
    let ctx_builder = [followed, primary, hovered].iter().any(|x| match x {
        Some(id) => has_build_menu(*id),
        None => false,
    });
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_RELATION) & 4 == 0 {
            continue;
        }
        let fl = r32(u + U_FLAGS);
        if fl & 0x1000_0000 == 0 || fl & 0x4000 != 0 {
            continue;
        }
        let id = r16(u + U_ID);
        let sel = crate::sel_has(id);
        let special = [followed, primary, hovered].iter().any(|x| *x == Some(id));
        let (mask, tr) = if special {
            (0x1f, true)
        } else if sel {
            (0x1f, false)
        } else if ctx_builder {
            (0x01, true)
        } else {
            continue;
        };
        let oc = r32(u + U_ORDER_COUNT) as usize;
        let fo = r32(u + U_FIRST_ORDER) as usize;
        let mut base = (ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z));
        let mut rings_done = false;
        for k in 0..oc {
            let oi = fo + k;
            let o = v + V_ORDERS + oi * O_SIZE;
            let kind = r8(o + O_KIND) as usize;
            if kind >= 68 {
                continue;
            }
            let m = (MASK[kind] & mask) as u32;
            let pl = if m & 0xa != 0 { place(oi, o) } else { base };
            if m & 1 != 0 {
                footprint(o, (ri32(o + O_X), ri32(o + O_Y), ri32(o + O_Z)), sel, tick);
            }
            if m & 2 != 0 {
                marker(ANIM[kind] as usize, pl, tick, u);
                if tr {
                    trail(base, pl, r32(o + O_CREATED), tick);
                }
            }
            if m & 8 != 0 {
                marker(ANIM[kind] as usize, pl, tick, u);
            }
            if m & 0x10 != 0 && !rings_done {
                rings_done = true;
                unit_rings(u, i, tick);
            }
            if m & 0xa != 0 {
                base = pl;
            } else if m & 1 != 0 && r16(o + O_BUILD_DEF_INDEX) != 0 {
                base = (ri32(o + O_X), ri32(o + O_Y), ri32(o + O_Z));
            }
        }
    }
}

/// Stage 15: the hit point bars and group digits of the viewer's units (the option is off by default).
#[inline(never)]
pub unsafe fn draw_bars() {
    let v = view();
    let s = st();
    let n = s.vis_n as usize;
    let viewer = r8(v + V_VIEWER);
    for i in 0..n {
        let u = find_unit(s.vis[i] as u32);
        if u == 0 || r8(u + U_OWNER) != viewer {
            continue;
        }
        let x = whole(ri32(u + U_X)) - e::scroll_x() + 128;
        let y = whole(ri32(u + U_Z)) - e::scroll_y() - (whole(ri32(u + U_Y)) >> 1) + 32;
        let health = ri16(u + U_HEALTH);
        if health > 0 {
            let max = match defs::unit(r16(u + U_UNIT_DEF_INDEX)) {
                Some(d) => d.int(b"maxdamage"),
                None => 0,
            };
            display::Fill(x - 17, y + 8, x + 18, y + 13, UI[0] as i32);
            let width = if max != 0 { health * 32 / max } else { 0 };
            let col = if health > (max / 3) * 2 {
                UI[10]
            } else if health > max / 3 {
                UI[14]
            } else {
                UI[12]
            };
            display::Fill(x - 16, y + 9, x - 16 + width + 1, y + 12, col as i32);
        }
        let grp = match crate::group_of(r16(u + U_ID)) {
            Some(n) => n,
            None => r8(u + U_GROUP),
        };
        if grp != 0 {
            let mut t = Sb::new();
            t.c(b'0' + grp as u8);
            display::Text(side_font(), UI[15] as i32, 254, 254, x, y + 14, t.ptr());
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The range circles (4.A.6.2, 4.A.6.4).

/// The side font of the viewer: the key `font` of its side's section in `gamedata/sidedata.tdf` (`console` for Arm).
#[inline(never)]
unsafe fn side_font() -> i32 {
    // read once for each side: the name is kept (the file is not read again in a frame)
    static mut FONT_SIDE: i32 = -1;
    static mut FONT_LEN: usize = 0;
    static mut FONT_NAME: [u8; 40] = [0; 40];
    let v = view();
    let viewer = (r8(v + V_VIEWER) as usize).min(9);
    let side = r8(v + V_PLAYERS + viewer * P_SIZE + P_SIDE) as i32;
    if FONT_SIDE != side {
        FONT_SIDE = side;
        let nm: &[u8] = b"console";
        FONT_LEN = nm.len();
        FONT_NAME[..nm.len()].copy_from_slice(nm);
        let mark = crate::mem::tmp_mark();
        if let Some(t) = crate::tdf::load_tmp(b"gamedata\\sidedata.tdf") {
            let mut nb = Sb::new();
            nb.s(b"side").i(side);
            let sec = t.sec(0, nb.bytes());
            if sec != 0 {
                if let Some(f) = t.get(sec, b"font") {
                    let f = trim(f);
                    let n = f.len().min(40);
                    FONT_NAME[..n].copy_from_slice(&f[..n]);
                    FONT_LEN = n;
                }
            }
        }
        crate::mem::tmp_release(mark);
    }
    cs(&FONT_NAME[..FONT_LEN])
}

/// A circle of `radius` world pixels about `pos` (4.A.6.4), with an optional label (its text and its label number).
#[inline(never)]
unsafe fn circle(pos: (i32, i32, i32), radius: i32, colour: i32, label: Option<(&[u8], i32)>) {
    if radius == 0 {
        return;
    }
    // above 65536 the step `0x10000 / n` is 0 and every segment lies on one point: the count stops there
    let n = ((radius as f64 * 2.0 * core::f64::consts::PI * 0.125) as i32).min(0x10000);
    if n <= 0 {
        return;
    }
    let step = 0x10000 / n;
    let r16_ = radius.wrapping_shl(16);
    let point = |a: i32| -> (i32, i32) {
        let x = pos.0.wrapping_add(crate::math::scale_sin(a, r16_));
        let z = pos.2.wrapping_add(crate::math::scale_cos(a, r16_));
        let g = defs::ground(whole(x), whole(z));
        let h = whole(pos.1).max(g);
        (whole(x) - e::scroll_x() + 128, whole(z) - (h >> 1) - e::scroll_y() + 32)
    };
    let want = label.map(|l| (3 * l.1).min(n)).unwrap_or(0);
    let mut at = (0, 0);
    let mut last = (0, 0);
    let mut p = point(0);
    for k in 0..=n {
        let q = point((k + 1).wrapping_mul(step));
        display::Line(p.0, p.1, q.0, q.1, colour);
        if k == want {
            at = q;
        }
        last = q;
        p = q;
    }
    if let Some((text, _)) = label {
        let at = if at == (0, 0) { last } else { at };
        let mut tb = Sb::new();
        tb.s(text);
        display::Text(side_font(), UI[15] as i32, 254, 254, at.0, at.1 + 4, tb.ptr());
    }
}

/// An integer key of the unit definition read as `bits` wide, signed or not.
unsafe fn ukey(ud: &defs::UnitDef, k: &[u8], bits: u32, signed: bool) -> i32 {
    let v = ud.int(k);
    match (bits, signed) {
        (16, true) => v as i16 as i32,
        (16, false) => v as u16 as i32,
        _ => v,
    }
}

/// The record of a unit's weapon slot `k`: the weapon its key names, else the one whose `ID` is 0.
#[inline(never)]
unsafe fn slot_weapon(ud: &defs::UnitDef, k: usize) -> Option<(crate::tdf::Tdf, u32)> {
    let key: &[u8] = [&b"weapon1"[..], b"weapon2", b"weapon3"][k];
    if let Some(name) = ud.key(key) {
        if let Some(w) = defs::weapon_by_name(crate::mem::trim(name)) {
            return Some(w);
        }
    }
    defs::weapon(0)
}

unsafe fn wkey(w: &(crate::tdf::Tdf, u32), k: &[u8], absent: i32) -> i32 {
    match w.0.get(w.1, k) {
        Some(v) => atoi(v),
        None => absent,
    }
}

/// The colour of the weapon circles: `UiColour[4]` on an odd tick, `UiColour[12]` on an even one.
fn weapon_colour(tick: i32) -> i32 {
    if tick & 1 != 0 {
        UI[4] as i32
    } else {
        UI[12] as i32
    }
}

/// The weapon circles of an order marker with "show ranges" on (4.A.6.2).
#[inline(never)]
unsafe fn weapon_circles(p: (i32, i32, i32), unit: usize, tick: i32) {
    let v = view();
    let row = (unit - (v + V_UNITS)) / U_SIZE;
    let ud = match defs::unit(r16(unit + U_UNIT_DEF_INDEX)) {
        Some(d) => d,
        None => return,
    };
    let col = weapon_colour(tick);
    let um = v + V_UNITS_MORE + row * UM_SIZE;
    for i in 0..3usize {
        if r8(um + UM_WEAPONS + i * 8 + 4) & 2 == 0 {
            continue;
        }
        let w = match slot_weapon(ud, i) {
            Some(w) => w,
            None => {
                        continue;
            }
        };
        let aoe = wkey(&w, b"areaofeffect", 0);
        if aoe != 0 {
            let mut lb = Sb::new();
            lb.s(b"weapon ").i(i as i32).s(b" - area of effect");
            circle(p, aoe, col, Some((lb.bytes(), 0)));
        }
        let cov = wkey(&w, b"coverage", 0);
        if cov != 0 {
            let mut lb = Sb::new();
            lb.s(b"weapon ").i(i as i32).s(b" - coverage");
            circle(p, cov, col, Some((lb.bytes(), 1)));
        }
    }
    let run = ukey(ud, b"attackrunlength", 16, false);
    if run != 0 {
        circle(p, run, col, Some((b"attack length", 2)));
    }
}

/// The unit range rings (mask bit 0x10), at most once for the unit (4.A.6.4).
#[inline(never)]
unsafe fn unit_rings(u: usize, row: usize, tick: i32) {
    let v = view();
    let ud = match defs::unit(r16(u + U_UNIT_DEF_INDEX)) {
        Some(d) => d,
        None => return,
    };
    let pos = (ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z));
    if st().show_ranges == 0 {
        let mc = ukey(ud, b"mincloakdistance", 16, true);
        if mc != 0 && r8(u + U_ACTIVATE_FLAGS) & 4 != 0 {
            circle(pos, mc, UI[15] as i32, None);
        }
        if ud.int(b"kamikaze") & 1 != 0 {
            if let Some(ex) = ud.key(b"explodeas") {
                if let Some(w) = defs::weapon_by_name(crate::mem::trim(ex)) {
                    let r = ((wkey(&w, b"areaofeffect", 0) as u16) >> 1) as i32;
                    let rr = r.min(8.max(((tick % 60) * r * 2) / 60));
                    circle(pos, rr, UI[12] as i32, None);
                }
            }
            let rad = if r8(u + U_IMMOBILE) == 0 { ukey(ud, b"kamikazedistance", 16, false) } else { ukey(ud, b"sightdistance", 16, true) };
            circle(pos, rad, UI[12] as i32, None);
        }
        return;
    }
    let col = UI[14] as i32;
    let mut count = 0;
    let mut mc = ukey(ud, b"mincloakdistance", 16, true);
    if mc == 0 && ud.int(b"cloakcost") > 0 {
        mc = 80;
    }
    let table: [(&[u8], i32, &[u8]); 9] = [
        (b"mincloakdistance", mc, b"mincloak"),
        (b"sightdistance", ukey(ud, b"sightdistance", 16, true), b"sight"),
        (b"radardistance", ukey(ud, b"radardistance", 16, true), b"radar"),
        (b"sonardistance", ukey(ud, b"sonardistance", 16, true), b"sonar"),
        (b"radardistancejam", ukey(ud, b"radardistancejam", 16, true), b"radarjam"),
        (b"sonardistancejam", ukey(ud, b"sonardistancejam", 16, true), b"sonarjam"),
        (b"builddistance", ukey(ud, b"builddistance", 16, false), b"build distance"),
        (b"maneuverleashlength", ukey(ud, b"maneuverleashlength", 16, false), b"maneuver"),
        (b"kamikazedistance", ukey(ud, b"kamikazedistance", 16, false), b"kamikazedistance"),
    ];
    for (_, radius, label) in table.iter() {
        if *radius != 0 {
            circle(pos, *radius, col, Some((label, count)));
            count += 1;
        }
    }
    let wc = weapon_colour(tick);
    let um = v + V_UNITS_MORE + row * UM_SIZE;
    // "weapon3 range" is tested on slot 0's flag, with slot 2's range (A-Q13)
    for (i, flag_slot) in [(0usize, 0usize), (1, 1), (2, 0)] {
        if r8(um + UM_WEAPONS + flag_slot * 8 + 4) & 2 == 0 {
            continue;
        }
        let w = match slot_weapon(ud, i) {
            Some(w) => w,
            None => continue,
        };
        let range = wkey(&w, b"range", 32767);
        if range != 0 {
            let mut lb = Sb::new();
            lb.s(b"weapon").i(i as i32 + 1).s(b" range");
            circle(pos, range, wc, Some((lb.bytes(), i as i32)));
        }
    }
}
