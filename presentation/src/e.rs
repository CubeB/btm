//! Chapter 4.E: the camera (4.E.1 to 4.E.8 and the `Scroll` record of 4.E.15). The minimap is another file's.
//!
//! What this part owns and what the other parts call:
//!
//! * `scroll_x()`, `scroll_y()`: the camera, as the frame's drawing sees it.
//! * the frame's input (4.E.6): `frame_start()` takes in the inputs the frame handles (the current mouse event, the button
//!   queue, the held keys, the key queue, the interface type) and applies the drag and the mouse-scroll; `frame_keys()` takes
//!   **one key** a frame from the key queue after the last tick step. The frame part's keys are chapter A's: this part offers
//!   each key to `a::key(is_char, code, ctrl)` first and acts on it only when that says no. `a::inputs()` keeps the Pause key
//!   and the chat's characters from the raw list and does not read the queue.
//! * `cursor_world()` (4.E.8), `mouse_pos()` (the position of the frame's mouse event), `cursor_pos()` (the cursor of the
//!   mouse-scroll and of the last mouse input), `interface_type()`, `followed_unit()`, `minimap_rect()`.
//! * for #1288's part: `place`, `focus`, `focus_point`, `follow`, `stop_follow`, the visit marks (`mark`, `marks_clear`,
//!   `marks_set_visible`), `keys_clear`, `set_shake`, `box_in_progress`.

use crate::frame::*;
use crate::math::{s16, whole};
use crate::mem::*;
use crate::view::*;

/// Half the battle view.
fn hx() -> i32 {
    crate::screen::vw() / 2
}
fn hy() -> i32 {
    crate::screen::vh() / 2
}
const NQ: usize = 19;
const NK: usize = 29;
const NPEND: usize = 96;

/// The right button's held bit.
const H_R: i32 = 2;

/// The state of the part (3.E), at the start of `R_E`.
#[repr(C)]
pub struct E {
    tx: i32,
    ty: i32,
    follow_set: i32,
    follow: i32,
    // 4.10: `followHold` and the point of the view of the tick before, and whether a stop-follow came since that tick's step
    prev_hold: i32,
    prev_pt: [i32; 3],
    stopped: i32,
    run: i32,
    strength: i32,
    counter: i32,
    sum_x: i32,
    sum_y: i32,
    shake_off: i32,
    saved: [i32; 8],
    drag: i32,
    drag_next: i32,
    ms: i32,
    ms_sx: i32,
    ms_sy: i32,
    ms_start_x: i32,
    ms_start_y: i32,
    itype: i32,
    new_itype: i32,
    cur_kind: i32,
    cur_x: i32,
    cur_y: i32,
    cur_held: i32,
    held: i32,
    qn: i32,
    q: [[i32; 4]; NQ],
    kn: i32,
    keys: [u32; NK],
    pend_n: i32,
    pend: [[i32; 3]; NPEND],
    prev_stopped: i32,
    cursor_x: i32,
    cursor_y: i32,
    ptr_x: i32,
    ptr_y: i32,
    cw: [i32; 3],
    cwz: i32,
    box_active: i32,
    last_valid: i32,
    last_x: i32,
    last_z: i32,
    mw: i32,
    mh: i32,
    marks: [u32; 1024],
}

#[inline(always)]
fn st() -> &'static mut E {
    unsafe { &mut *(R_E as *mut E) }
}

/// The camera's scroll (the `sx sy` of the frame's `terrain` item).
pub static mut SCROLL: [i32; 2] = [0, 0];

#[inline]
pub fn scroll_x() -> i32 {
    unsafe { SCROLL[0] }
}
#[inline]
pub fn scroll_y() -> i32 {
    unsafe { SCROLL[1] }
}

// ---------------------------------------------------------------------------------------------------------------------
// Hooks of the frame (frame.rs).

/// `Load`: the session's start: nothing held, no mouse event, the cursor at the window's centre.
#[inline(never)]
pub unsafe fn load() {
    zero(R_E, core::mem::size_of::<E>());
    let s = st();
    s.itype = g().interface_type;
    s.new_itype = -1;
    s.cursor_x = 320;
    s.cursor_y = 240;
    SCROLL = [0, 0];
}

/// The match is set up (the load's frame): the camera, shake, saved places, drag and scroll flags, the key queue and the
/// visit marks are reset. The mouse state (current event, button queue, held keys) belongs to the run, not to the match.
#[inline(never)]
pub unsafe fn match_start() {
    let s = st();
    s.tx = 0;
    s.ty = 0;
    s.follow_set = 0;
    s.follow = 0;
    s.prev_hold = 0;
    s.prev_pt = [0; 3];
    s.stopped = 0;
    s.run = 0;
    s.strength = 0;
    s.counter = 0;
    s.sum_x = 0;
    s.sum_y = 0;
    s.saved = [0; 8];
    s.drag = 0;
    s.drag_next = 0;
    s.ms = 0;
    s.kn = 0;
    s.marks = [0; 1024];
    s.box_active = 0;
    s.last_valid = 0;
    s.mw = 0;
    s.mh = 0;
    SCROLL = [0, 0];
}

// ---------------------------------------------------------------------------------------------------------------------
// The geometry: 4.E.1, 4.E.2, 4.E.9.

#[inline(never)]
unsafe fn map_cells() -> (i32, i32) {
    let s = st();
    let v = g().view;
    if v != 0 {
        s.mw = r32(v + V_MAP_WIDTH) as i32;
        s.mh = r32(v + V_MAP_HEIGHT) as i32;
    }
    (s.mw, s.mh)
}

/// `MapW`, `MapH`: the camera's world in pixels.
#[inline(never)]
pub unsafe fn map_size() -> (i32, i32) {
    let (mw, mh) = map_cells();
    let v = g().view;
    if v != 0 {
        let (pw, ph) = (r32(v + V_PLAY_WIDTH) as i32, r32(v + V_PLAY_HEIGHT) as i32);
        if pw > 0 && ph > 0 {
            return (pw, ph);
        }
    }
    (16 * mw - 32, 16 * mh - 128)
}

/// The map's size in cells, for a part that knows it before the first view (the minimap's first snapshot).
pub unsafe fn set_map_cells(mw: i32, mh: i32) {
    let s = st();
    if s.mw == 0 {
        s.mw = mw;
        s.mh = mh;
    }
}

/// `Clamp(x, y)` (4.E.2).
#[inline(never)]
pub unsafe fn clamp(x: i32, y: i32) -> (i32, i32) {
    let (w, h) = map_size();
    let (lx, ly) = ((w - crate::screen::vw()).max(0), (h - crate::screen::vh()).max(0));
    let x = if x < 0 {
        0
    } else if x > lx {
        lx
    } else {
        x
    };
    let y = if y < 0 {
        0
    } else if y > ly {
        ly
    } else {
        y
    };
    (x, y)
}

/// The minimap's picture: `(posX, posY, rw, rh)` of 4.E.9, from the map's size.
#[inline(never)]
pub unsafe fn minimap_rect() -> (i32, i32, i32, i32) {
    let (px, py, rw, rh, _, _) = crate::radar::geometry();
    if rw > 0 {
        return (px, py, rw, rh);
    }
    let (w, h) = map_size();
    if w <= 0 || h <= 0 {
        return (0, 0, 0, 0);
    }
    if w >= h {
        let rh = h * 126 / w;
        (0, (126 - rh) / 2, 126, rh)
    } else {
        let rw = w * 126 / h;
        ((126 - rw) / 2, 0, rw, 126)
    }
}

unsafe fn over_minimap(x: i32, y: i32) -> bool {
    let (px, py, rw, rh) = minimap_rect();
    x >= px && x <= px + rw - 1 && y >= py && y <= py + rh - 1
}

/// `Place(x, y)` (4.E.7): `scroll = Clamp(x, y)`, `target = scroll`.
pub unsafe fn place(x: i32, y: i32) {
    crate::b::fog_touch();
    let (x, y) = clamp(x, y);
    SCROLL = [x, y];
    let s = st();
    s.tx = x;
    s.ty = y;
}

/// `Focus(P)` (4.E.7), `P` in 16.16.
pub unsafe fn focus(px: i32, py: i32, pz: i32) {
    crate::b::fog_touch();
    let (x, y) = clamp(s16(px >> 16) - hx(), s16(pz.wrapping_sub(py >> 1) >> 16) - hy());
    let s = st();
    s.tx = x;
    s.ty = y;
}

/// `FocusPoint(xw, zw)` (4.E.7).
pub unsafe fn focus_point(xw: i32, zw: i32) {
    crate::b::fog_touch();
    let (x, y) = clamp(xw - hx(), zw - hy());
    let s = st();
    s.tx = x;
    s.ty = y;
}

pub unsafe fn follow(id: u32) {
    let s = st();
    s.follow_set = 1;
    s.follow = id as i32;
}

pub unsafe fn stop_follow() {
    let s = st();
    s.follow_set = 0;
    s.stopped = 1;
}

pub unsafe fn followed_unit() -> Option<u32> {
    let s = st();
    if s.follow_set != 0 {
        Some(s.follow as u32)
    } else {
        None
    }
}

/// The cursor's position: the last mouse input listed, or what the mouse-scroll put.
pub unsafe fn cursor_pos() -> (i32, i32) {
    let s = st();
    (s.cursor_x, s.cursor_y)
}

pub unsafe fn shake_off() -> bool {
    st().shake_off != 0
}

pub unsafe fn set_shake(on: bool) {
    st().shake_off = !on as i32;
}

// ---------------------------------------------------------------------------------------------------------------------
// The first view: the start camera (4.E.3).

/// The start position `n` of a schema of the mission file, in pixels.
#[inline(never)]
pub(crate) unsafe fn start_pos(n: i32) -> Option<(i32, i32)> {
    let t = crate::defs::ota()?;
    let schema = crate::defs::d().schema;
    if schema == 0 {
        return None;
    }
    let sp = t.sec(schema, b"specials");
    if sp == 0 {
        return None;
    }
    let mut bare = 0;
    let mut c = t.first(sp);
    while c != 0 {
        if t.is_sec(c) {
            if let Some(w) = t.get(c, b"specialwhat") {
                if starts_ci(w, b"startpos") {
                    let rest = &w[8..];
                    let num = if !rest.is_empty() && rest[0].wrapping_sub(b'0') <= 9 {
                        atoi(rest) - 1
                    } else {
                        bare += 1;
                        bare - 1
                    };
                    if num == n {
                        return Some((t.int(c, b"xpos"), t.int(c, b"zpos")));
                    }
                }
            }
        }
        c = t.next(c);
    }
    None
}

/// The row of the unit of owner `p` with the lowest id (view rows are in ascending id).
#[inline(never)]
unsafe fn first_unit_of(v: usize, p: u32) -> Option<usize> {
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut best: Option<usize> = None;
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_OWNER) == p {
            match best {
                Some(b) if r16(b + U_ID) <= r16(u + U_ID) => {}
                _ => best = Some(u),
            }
        }
    }
    best
}

unsafe fn unit_pos_whole(u: usize) -> (i32, i32) {
    (whole(ri32(u + U_X)), whole(ri32(u + U_Z)))
}

/// The first frame with a view: the start camera.
#[inline(never)]
pub unsafe fn first_view() {
    let gg = g();
    let v = gg.view;
    map_cells();
    if gg.from_save != 0 {
        place(gg.camera_x, gg.camera_z);
        return;
    }
    let viewer = r8(v + V_VIEWER);
    let gt = r8(v + V_GAME_TYPE);
    let pos: Option<(i32, i32)> = match gt {
        2 => first_unit_of(v, viewer).map(|u| unit_pos_whole(u)),
        1 => start_pos(0),
        3 => {
            let pl = v + V_PLAYERS;
            if r32(pl + viewer as usize * P_SIZE + P_UNITS_CREATED) == 0 {
                st().tx = hx();
                st().ty = hy();
                SCROLL = [hx(), hy()];
                return;
            }
            let mut s = -1i32;
            for i in 0..10usize {
                let p = pl + i * P_SIZE;
                if r8(p + P_ACTIVE) == 1 && r8(p + P_TYPE) == 1 && r32(p + P_UNITS_CREATED) != 0 {
                    s = i as i32;
                }
            }
            if s < 0 {
                None
            } else {
                match first_unit_of(v, s as u32) {
                    Some(u) => Some(unit_pos_whole(u)),
                    None => start_pos(s),
                }
            }
        }
        _ => None,
    };
    match pos {
        Some((px, pz)) => place(px - hx(), pz - hy()),
        None => place(0, 0),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The shake (4.E.5) and the events.

#[inline(never)]
unsafe fn shake_request(ax: i32, ay: i32, av: i32) {
    let s = st();
    if s.shake_off != 0 {
        return;
    }
    if s.run == 0 {
        s.sum_x = 0;
        s.sum_y = 0;
    }
    s.strength = s.strength.wrapping_add(av) / 2;
    s.counter = s.strength;
    s.sum_x = s.sum_x.wrapping_add(ax);
    s.sum_y = s.sum_y.wrapping_add(ay);
    if s.strength > 0 {
        s.run = 1;
    }
}

/// The commander of the viewer's side (the key `commander` of `[SIDE<n>]` of `sidedata.tdf`) names the unit to focus on.
#[inline(never)]
unsafe fn commander_focus(arg0: i32) {
    let v = g().view;
    if v == 0 {
        return;
    }
    let viewer = r8(v + V_VIEWER);
    let side = r8(v + V_PLAYERS + viewer as usize * P_SIZE + P_SIDE);
    let mark = tmp_mark();
    let mut found: Option<usize> = None;
    if let Some(t) = crate::tdf::load_tmp(b"gamedata\\sidedata.tdf") {
        let mut nb = Sb::new();
        nb.s(b"SIDE").i(side as i32);
        let sec = t.sec(0, nb.bytes());
        if sec != 0 {
            if let Some(cn) = t.get(sec, b"commander") {
                let n = r32(v + V_UNIT_COUNT) as usize;
                for i in 0..n {
                    let u = v + V_UNITS + i * U_SIZE;
                    if r8(u + U_OWNER) != viewer || r8(u + U_RELATION) & 8 == 0 {
                        continue;
                    }
                    if let Some(d) = crate::defs::unit(r16(u + U_UNIT_DEF_INDEX)) {
                        if eq_ci(d.name(), cn) {
                            found = Some(u);
                            break;
                        }
                    }
                }
            }
        }
    }
    tmp_release(mark);
    if let Some(u) = found {
        stop_follow();
        focus(ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z));
        if arg0 != 0 {
            crate::select_only(r16(u + U_ID));
        }
    }
}

/// A sim event: the shake requests and the commander focus (the radar kinds are the minimap's).
pub unsafe fn event(ev: usize, _tick: i32) {
    match ev_kind(ev) {
        EV_SHAKE => shake_request(ev_arg(ev, 0), ev_arg(ev, 1), ev_arg(ev, 2)),
        EV_FOCUS_COMMANDER => commander_focus(ev_arg(ev, 0)),
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The camera's step (4.E.4).

/// The row of the unit with this id in the current view, or 0.
#[inline(never)]
unsafe fn find_row(id: u32) -> usize {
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

#[inline(never)]
fn approach(sc: i32, t: i32) -> i32 {
    let d = sc - t;
    if d > 320 {
        sc - 320
    } else if d < -320 {
        sc + 320
    } else {
        sc - d / 2
    }
}

/// The camera's step of one tick: follow, approach, shake (two draws), clamp; then the `Scroll` record.
#[inline(never)]
pub unsafe fn camera_step(tick: i32) {
    let s = st();
    // 1. the follow position (4.10: the view says whether a shot is followed or held)
    let v = g().view;
    let hold = r16(v + V_FOLLOW_HOLD) as i32;
    let pt = (ri32(v + V_FOLLOW_X), ri32(v + V_FOLLOW_Y), ri32(v + V_FOLLOW_Z));
    let mut p: Option<(i32, i32, i32)> = None;
    if hold != 0 {
        p = Some(pt);
    } else if s.prev_hold == 1 && s.stopped == 0 {
        p = Some((s.prev_pt[0], s.prev_pt[1], s.prev_pt[2]));
    } else if r16(v + V_FOLLOW_SHOT) == 1 {
        p = Some(pt);
    } else if s.follow_set != 0 {
        let u = find_row(s.follow as u32);
        if u != 0 && r32(u + U_FLAGS) & VIEW_UNIT_ALIVE != 0 {
            p = Some((ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z)));
        } else {
            s.follow_set = 0;
        }
    }
    s.prev_hold = hold;
    s.prev_pt = [pt.0, pt.1, pt.2];
    s.stopped = 0;
    // 2. the target
    if let Some((px, py, pz)) = p {
        focus(px, py, pz);
    }
    // 3. approach
    let (mut x, mut y) = (SCROLL[0], SCROLL[1]);
    if x != s.tx || y != s.ty {
        crate::b::fog_touch();
    }
    if x != s.tx {
        x = approach(x, s.tx);
    }
    if y != s.ty {
        y = approach(y, s.ty);
    }
    // 4. the shake
    if s.run != 0 {
        if s.counter > 0 {
            let dx = s.sum_x.wrapping_mul(s.counter) / s.strength;
            let dy = s.sum_y.wrapping_mul(s.counter) / s.strength;
            let r1 = crate::draw() as i64;
            let r2 = crate::draw() as i64;
            x = x.wrapping_add(((r1 * dx as i64) / 32768) as i32 - dx / 2);
            y = y.wrapping_add(((r2 * dy as i64) / 32768) as i32 - dy / 2);
            s.counter -= 1;
        } else {
            s.run = 0;
        }
    }
    // 5. clamp
    let (x, y) = clamp(x, y);
    SCROLL = [x, y];
    // the record
    if s.last_valid == 0 || s.last_x != x || s.last_z != y {
        s.last_valid = 1;
        s.last_x = x;
        s.last_z = y;
        crate::interface::Scroll(tick, x, y);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Input: the pieces the interface part's passes call (interface spec 4.1 and 4.7 own the order of an input pass).

pub unsafe fn put_cursor(x: i32, y: i32) {
    let s = st();
    s.cursor_x = x;
    s.cursor_y = y;
}

/// The centre on the mouse (4.E.6).
unsafe fn centre(mx: i32, my: i32) {
    let (px, py, rw, rh) = minimap_rect();
    if rw > 0 && rh > 0 {
        let (w, h) = map_size();
        place(w.wrapping_mul(mx - px) / rw - hx(), h.wrapping_mul(my - py) / rh - hy());
    }
    stop_follow();
}

/// True while a minimap drag is on (4.E.6, rule 1).
pub unsafe fn drag_on() -> bool {
    st().drag != 0
}
pub unsafe fn drag_end() {
    st().drag = 0;
}
/// The drag starts: it is on from the next pass, with no centring in this one.
pub unsafe fn drag_start() {
    st().drag = 1;
}
/// Centres on the mouse (4.E.6).
pub unsafe fn centre_mouse(mx: i32, my: i32) {
    centre(mx, my);
}
pub unsafe fn ms_on() -> bool {
    st().ms != 0
}
/// Starts the mouse-scroll (4.E.6, rule 3): the follow state is cleared, the cursor goes to the centre.
#[inline(never)]
pub unsafe fn ms_start(mx: i32, my: i32) {
    let s = st();
    stop_follow();
    s.ms = 1;
    s.ms_sx = SCROLL[0] / 16;
    s.ms_sy = SCROLL[1] / 16;
    s.ms_start_x = mx;
    s.ms_start_y = my;
    put_cursor(crate::screen::w() / 2, crate::screen::h() / 2);
}
/// A step of the mouse-scroll with the frame's mouse event's position and held state (4.E.6, rule 2).
#[inline(never)]
pub unsafe fn ms_step(mx: i32, my: i32, held: i32) {
    let s = st();
    let (cx, cy) = (crate::screen::w() / 2, crate::screen::h() / 2);
    place((((mx - cx) / 4) + s.ms_sx) * 16, (((my - cy) / 4) + s.ms_sy) * 16);
    s.ms_sx = SCROLL[0] / 16;
    s.ms_sy = SCROLL[1] / 16;
    put_cursor(crate::screen::w() / 2, crate::screen::h() / 2);
    if held & H_R == 0 {
        s.ms = 0;
        put_cursor(s.ms_start_x, s.ms_start_y);
    }
}
pub unsafe fn set_box_active(b: bool) {
    st().box_active = b as i32;
}
/// The frame's start: the map's size in cells, then the edge and arrow scrolling.
pub unsafe fn frame_start() {
    map_cells();
    if g().view != 0 && g().tables != 0 {
        edge_scroll();
    }
}

/// Edge and arrow scrolling (4.E.6).
#[inline(never)]
unsafe fn edge_scroll() {
    let d = crate::dlg::d().scroll_speed.saturating_mul(crate::frame::frame_time()).min(128);
    if d <= 0 {
        return;
    }
    let keys = crate::ui::scroll_arrows();
    let (px, py) = cursor_pos(); #[cfg(feature = "mods")] let (px, py) = if crate::mods::covered() { (1, 1) } else { (px, py) }; // no edge scrolling then
    let (mut x, mut y) = (SCROLL[0], SCROLL[1]);
    if keys & 1 != 0 || px == 0 {
        x -= d;
    } else if keys & 4 != 0 || px == crate::screen::w() - 1 {
        x += d;
    }
    if keys & 2 != 0 || py == 0 {
        y -= d;
    } else if keys & 8 != 0 || py == crate::screen::h() - 1 {
        y += d;
    }
    let (x, y) = clamp(x, y);
    if x != SCROLL[0] || y != SCROLL[1] {
        place(x, y);
        stop_follow();
    }
}

/// 4.E.8: the ground under the pointer.
#[inline(never)]
pub unsafe fn compute_cursor(mx: i32, my: i32) {
    let s = st();
    let v = g().view;
    if v == 0 || g().tables == 0 {
        return;
    }
    let (mw, mh) = (s.mw, s.mh);
    if mw <= 0 || mh <= 0 {
        return;
    }
    let (w, h) = map_size();
    let (px, ps);
    if over_minimap(mx, my) && s.box_active == 0 {
        let (rx, ry, rw, rh) = minimap_rect();
        px = w.wrapping_mul(mx - rx) / rw;
        ps = h.wrapping_mul(my - ry) / rh;
    } else {
        #[cfg(feature = "mods")] let (mx, my) = crate::mods::pointed(mx, my); px = SCROLL[0] + mx.max(128).min(crate::screen::bw() - 1) - 128;
        ps = SCROLL[1] + my.max(32).min(crate::screen::bh() - 33) - 32;
    }
    let x = px.max(0).min(16 * mw - 1);
    let y = ps.max(0).min(16 * mh - 1);
    let sea = ri32(v + V_SEA_LEVEL);
    let hz = |z: i32| crate::defs::ground(x, z).max(sea);
    let t = y & !15;
    let mut z = t;
    let mut s1 = 0;
    let mut stop = false;
    let mut i = 0x80;
    while i >= 0 {
        z = t + i;
        s1 = z - (hz(z) >> 1);
        if s1 <= y {
            stop = true;
            break;
        }
        i -= 16;
    }
    let mut height = hz(z);
    let mut zz = z;
    let mut z16v = z << 16;
    if stop {
        let z2 = z + 16;
        let s2 = z2 - (hz(z2) >> 1);
        if (s1 < s2 && y >= s1) || y <= s2 {
            let mut z16 = z << 16;
            if s2 != s1 {
                z16 = z16.wrapping_add((y - s1).wrapping_mul(1048576) / (s2 - s1));
            }
            zz = whole(z16);
            z16v = z16;
            height = crate::defs::ground(x, zz).max(sea);
        }
    }
    s.cw = [x, zz, height];
    s.cwz = if stop { z16v } else { zz << 16 };
}

/// The world point under the pointer: `(cx, cz, ch)` of 4.E.8, made once a frame.
pub unsafe fn cursor_world() -> (i32, i32, i32) {
    let s = st();
    (s.cw[0], s.cw[1], s.cw[2])
}

/// The 16.16 world point under the pointer (x, y, z): the whole x, the height and z of 4.E.8's search, as the interface part's P.
pub unsafe fn cursor_world16() -> (i32, i32, i32) {
    let s = st();
    (s.cw[0].wrapping_shl(16), s.cw[2].wrapping_shl(16), s.cwz)
}

// ---------------------------------------------------------------------------------------------------------------------
// The keys (4.E.6).

/// The visit marks: one for each unit number.
pub unsafe fn mark(id: u32) -> bool {
    id < 32768 && st().marks[(id >> 5) as usize] & (1 << (id & 31)) != 0
}

unsafe fn mark_set(id: u32) {
    if id < 32768 {
        st().marks[(id >> 5) as usize] |= 1 << (id & 31);
    }
}

pub unsafe fn marks_clear() {
    st().marks = [0; 1024];
}

/// Sets the mark of every unit of the controller in the visible list of the latest frame (4.A.2.1).
#[inline(never)]
pub unsafe fn marks_set_visible() {
    let v = g().view;
    if v == 0 {
        return;
    }
    let c = r8(v + V_CONTROLLER);
    let n = r32(v + V_UNIT_COUNT) as usize;
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_OWNER) == c && crate::a::was_visible(r16(u + U_ID)) {
            mark_set(r16(u + U_ID));
        }
    }
}

#[inline(never)]
unsafe fn key_n(c: u32) {
    let v = g().view;
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut pick = 0usize;
    let mut any = false;
    for pass in 0..2 {
        for i in 0..n {
            let u = v + V_UNITS + i * U_SIZE;
            if r8(u + U_OWNER) != c {
                continue;
            }
            any = true;
            if pass == 1 || !mark(r16(u + U_ID)) {
                pick = u;
                break;
            }
        }
        if pick != 0 || !any {
            break;
        }
        marks_clear();
    }
    if pick == 0 {
        return;
    }
    focus(ri32(pick + U_X), ri32(pick + U_Y), ri32(pick + U_Z));
    marks_set_visible();
    mark_set(r16(pick + U_ID));
}

#[inline(never)]
unsafe fn key_t(c: u32, up: bool) {
    let v = g().view;
    let p = v + V_PLAYERS + c as usize * P_SIZE;
    let f = r16(p + P_FIRST_UNIT) as i32;
    let l = f + r32(p + P_UNIT_SLOTS) as i32 - 1;
    let mut sidx = f;
    if let Some(id) = followed_unit() {
        if (id as i32) >= f && (id as i32) <= l {
            sidx = id as i32;
        }
    }
    let mut r: Option<i32> = None;
    if !up {
        let mut i = sidx + 1;
        while i <= l && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i += 1;
        }
        let mut i = f;
        while i <= sidx && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i += 1;
        }
    } else {
        let mut i = sidx - 1;
        while i >= f && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i -= 1;
        }
        let mut i = l;
        while i >= sidx && r.is_none() {
            if crate::sel_has(i as u32) {
                r = Some(i);
            }
            i -= 1;
        }
    }
    match r {
        Some(i) => follow(i as u32),
        None => st().follow_set = 0,
    }
}

/// True when the word `commander` is among the first 99 characters of the `Category` value.
#[inline(never)]
unsafe fn is_commander_type(idx: u32) -> bool {
    let d = match crate::defs::unit(idx) {
        Some(d) => d,
        None => return false,
    };
    let cat = match d.key(b"category") {
        Some(c) => c,
        None => return false,
    };
    let cat = &cat[..cat.len().min(99)];
    let mut i = 0;
    while i < cat.len() {
        while i < cat.len() && cat[i] <= b' ' {
            i += 1;
        }
        let a = i;
        while i < cat.len() && cat[i] > b' ' {
            i += 1;
        }
        if i > a && eq_ci(&cat[a..i], b"commander") {
            return true;
        }
    }
    false
}

#[inline(never)]
unsafe fn key_ctrl_c(c: u32) {
    let v = g().view;
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut i = n;
    while i > 0 {
        i -= 1;
        let u = v + V_UNITS + i * U_SIZE;
        if r8(u + U_OWNER) == c && is_commander_type(r16(u + U_UNIT_DEF_INDEX)) {
            follow(r16(u + U_ID));
            return;
        }
    }
}

/// The key codes of the interface part's list that this part acts on (4.E.6): `n`, `t`, `T`, the camera places (Ctrl+F5 to F8
/// save, F5 to F8 restore) and the follow of Ctrl+C.
#[inline(never)]
pub unsafe fn handle_code(code: u32) {
    let gg = g();
    if gg.view == 0 {
        return;
    }
    let s = st();
    let c = r8(gg.view + V_CONTROLLER);
    match code {
        110 => key_n(c),
        116 => key_t(c, false),
        84 => key_t(c, true),
        210..=213 => {
            let slot = (code - 210) as usize * 2;
            s.saved[slot] = SCROLL[0];
            s.saved[slot + 1] = SCROLL[1];
        }
        230..=233 => {
            let slot = (code - 230) as usize * 2;
            stop_follow();
            place(s.saved[slot], s.saved[slot + 1]);
        }
        172 => key_ctrl_c(c),
        _ => {}
    }
}

/// A run that started in the menus: the current mouse event takes the cursor's position (E-U19), at the end of each frame.
#[inline(never)]
pub unsafe fn menus_sync() {
    if g().at_menus != 0 {
        // kind and held state stay as the last move left them
        let (x, y) = cursor_pos();
        let s = crate::ui::u();
        s.cur[1] = x;
        s.cur[2] = y;
    }
}

/// The ground point under the position as `compute_cursor` finds it; the pointer's own stays.
#[cfg(feature = "mods")]
pub unsafe fn ground_at(mx: i32, my: i32) -> (i32, i32, i32) {
    let s = st();
    let keep = (s.cw, s.cwz);
    compute_cursor(mx, my);
    let p = cursor_world16();
    (s.cw, s.cwz) = keep;
    p
}

/// The place becomes the ground point under the pointer.
#[cfg(feature = "mods")]
pub unsafe fn put_ground(p: (i32, i32, i32)) {
    let s = st();
    s.cw = [p.0 >> 16, p.2 >> 16, p.1 >> 16];
    s.cwz = p.2;
}

/// The height that `compute_cursor` gives a ground point there.
#[cfg(feature = "mods")]
pub unsafe fn ground_height(x: i32, z: i32) -> i32 {
    crate::defs::ground(x, z).max(ri32(g().view + V_SEA_LEVEL))
}
