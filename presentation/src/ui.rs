//! The interface part's state and the order of its frame (interface spec 4.1, 4.7): the held keys and buttons, the mouse queue, the
//! key codes, the selection, the control groups, the order mode, the hover, and the passes that handle a frame's input.
//!
//! The mouse and keys of a frame are taken in at the frame's start (the held states, the cursor); an input **pass** then handles them
//! (`pass`): the gadgets' update, the page request, the battle view's one mouse event, the key codes. A pass at the end of a frame
//! (step 6) has its display and sound calls kept (`cap`) and made at the start of the next frame, where the reference's list has them.

use crate::gui::{self, Layer};
use crate::gui_in::{MouseEv, HB_CTRL, HB_L, HB_R, HB_SHIFT};
use crate::mem::*;
use crate::view::*;
use crate::{cap, e, frame, interface, side};

pub const MAX_SEL: usize = 5016;
pub const NK: usize = 29;
pub const NQ: usize = 19;

/// The selection (ids, in the order they were added) is kept apart in the region `R_SEL`.
const SEL: usize = R_SEL;
/// A bit for each unit number, set while the unit is in the selection.
const SEL_BITS: usize = R_SEL + 0x4000;
const SEL_BITS_LEN: usize = 0x2000;
const _: () = assert!(MAX_SEL * 2 <= SEL_BITS - SEL && SEL_BITS + SEL_BITS_LEN <= R_UI);

#[repr(C)]
pub struct U {
    // the held states (4.1, "Held keys")
    pub shift: i32,
    pub ctrl: i32,
    pub alt: i32,
    pub space: i32,
    /// The held arrows: bit 0 left, 1 up, 2 right, 3 down.
    pub arrows: i32,
    pub mbtn: i32,
    // the frame's raw events with the held state at each
    pub ev_n: i32,
    pub ev: [[i32; 5]; 1024],
    // the mouse
    pub mq_n: i32,
    pub mq: [[i32; 4]; NQ],
    pub cur: [i32; 4],
    pub cur_ok: i32,
    // the pending key codes, oldest first
    pub kn: i32,
    pub keys: [u32; NK],
    // the options
    pub itype: i32,
    pub debug_keys: i32,
    pub debug: i32,
    pub debug_info: i32,
    pub score_option: i32,
    pub options_flag: i32,
    pub pause_req: i32,
    // the selection
    pub sel_n: i32,
    pub last_sel_n: i32,
    pub last_sel_valid: i32,
    pub last_sel: [u16; PLAYER_UNITS],
    // the order mode
    pub omode: i32,
    pub build_def: i32,
    pub stay: i32,
    pub ret_shift: i32,
    // the box
    pub box_on: i32,
    pub box_start: [i32; 3],
    pub box_end: [i32; 3],
    pub box_time: i32,
    // the hover
    pub hover_unit: i32,
    pub hover_feature: i32,
    pub cmode: i32,
    pub cmode_draw: i32,
    pub pic: i32,
    pub cursor_inside: i32,
    // the pass in progress
    pub pass_tick: i32,
    pub pass_frame: i32,
    pub pass_mx: i32,
    pub pass_my: i32,
    pub pass_shift: i32,
    pub pass_held: i32,
    // the side panel
    pub refresh: i32,
    pub focus_unit: i32,
    pub page_req: i32,
    // the control groups
    pub squad_frame: i32,
    pub squad_n: i32,
    pub squad: [[u16; 2]; PLAYER_UNITS],
    // the frame
    pub prev_steps: i32,
    pub prev_view: i32,
    pub first_view_done: i32,
    pub site: [i32; 6],
    pub site_valid: i32,
    pub site_h: i32,
    pub site_cell: [i32; 2],
    pub chat_open: i32,
    pub tab_open: i32,
    pub share_open: i32,
    pub yesno_open: i32,
    /// Close requests (input kind 11) not yet opened as questions: a frame that cannot open one keeps it for the next.
    pub close_n: i32,
    pub quit: i32,
    pub quit_frame: i32,
    /// The exit question's Yes with the main-menu intent asked for a leave (4.8.4); `leave_frame` is the frame that made it.
    pub leave_req: i32,
    pub leave_frame: i32,
    pub draw_set: i32,
    pub main_open: i32,
    pub lb_start: i32,
    pub sq_n: i32,
    pub sq: [[u32; 2]; 16],
    pub line_x: i32,
    pub line_y: i32,
    pub line_set: i32,
    // key presses of an end-of-frame pass whose code waits for the Ctrl of the next frame (4.1, "Pending keys")
    pub defer_ctrl: i32,
    pub dk_n: i32,
    pub dk: [[i32; 3]; 16],
}

const _: () = assert!(core::mem::size_of::<U>() < 0x1_0000);

#[inline(always)]
pub fn u() -> &'static mut U {
    unsafe { &mut *(R_UI as *mut U) }
}

// ---------------------------------------------------------------------------------------------------------------------
// The hooks of the session.

#[inline(never)]
pub unsafe fn load() {
    zero(R_UI, 0x2_0000);
    zero(SEL_BITS, SEL_BITS_LEN);
    let s = u();
    let gg = g();
    s.itype = gg.interface_type;
    s.debug_keys = gg.debug_keys;
    s.leave_frame = -1;
    s.omode = 1;
    s.cmode = 20;
    s.pic = 20;
    s.hover_unit = -1;
    s.hover_feature = 0;
    s.focus_unit = -1;
    s.cur = [0, 0, 0, 0];
    gui::load();
    side::load();
}

/// The match load (the frame with the load's events).
#[inline(never)]
pub unsafe fn match_start() {
    let s = u();
    s.mq_n = 0;
    s.kn = 0;
    sel_clear();
    s.omode = 1;
    s.stay = 0;
    s.ret_shift = 0;
    s.box_on = 0;
    s.hover_unit = -1;
    s.focus_unit = -1;
    s.refresh = 0;
    s.page_req = 0;
    s.last_sel_valid = 0;
    s.squad_n = 0;
    s.first_view_done = 0;
    s.main_open = 0;
    s.sq_n = 0;
    s.options_flag = 0;
    s.chat_open = 0;
    s.tab_open = 0;
    // the layers of a match that ended are dropped with no close rule
    s.yesno_open = 0;
    s.close_n = 0;
    cap::match_start(); #[cfg(feature = "mods")] crate::mods::match_start();
    crate::a::hull_cache_clear();
    gui::match_start();
    side::match_start();
}

// ---------------------------------------------------------------------------------------------------------------------
// Accessors for the other parts.

#[inline(never)]
pub unsafe fn hover_button() -> &'static [u8] {
    let ww = gui::w();
    let mut n = 0;
    while n < 16 && ww.hover_name[n] != 0 {
        n += 1;
    }
    bytes(ww.hover_name.as_ptr() as usize, n)
}
#[inline(never)]
pub unsafe fn hover_unit() -> Option<u32> {
    let h = u().hover_unit;
    if h < 0 {
        None
    } else {
        Some(h as u32)
    }
}
pub unsafe fn hover_feature() -> i32 {
    u().hover_feature
}
pub unsafe fn debug_mode() -> bool {
    crate::a::st().debug != 0
}
pub unsafe fn debug_info() -> bool {
    crate::a::st().info != 0
}
pub unsafe fn score_option() -> bool {
    u().score_option != 0
}
pub unsafe fn space_held() -> bool {
    u().space != 0
}
#[inline(never)]
pub unsafe fn text_focus() -> bool {
    let ww = gui::w();
    match gui::top() {
        Some(l) => ww.focus > 0 && ww.focus < l.ngad && gui::gad(l, ww.focus as usize).kind == gui::K_INPUT,
        None => false,
    }
}
/// The arrows that scroll the map: none while a talk dialog is open.
pub unsafe fn scroll_arrows() -> i32 {
    match gui::top() {
        Some(l) if l.owner == gui::LK_TALK => 0,
        _ => u().arrows,
    }
}
pub unsafe fn alt_held() -> bool {
    u().alt != 0
}
pub unsafe fn shift_held() -> bool {
    u().shift != 0
}
pub unsafe fn order_mode() -> i32 {
    u().omode
}
pub unsafe fn target_layer(l: &Layer) {
    if l.has_tgt != 0 {
        crate::display::Target(gui::tname(l));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The selection.

pub unsafe fn sel_count() -> usize {
    u().sel_n as usize
}
#[inline(never)]
pub unsafe fn sel_at(i: usize) -> u32 {
    if i < u().sel_n as usize {
        r16(SEL + i * 2)
    } else {
        0
    }
}
pub unsafe fn sel_has(id: u32) -> bool {
    id < 0x1_0000 && r8(SEL_BITS + (id >> 3) as usize) & (1 << (id & 7)) != 0
}
unsafe fn sel_bit(id: u32, on: bool) {
    let (a, b) = (SEL_BITS + (id >> 3 & 0x1fff) as usize, 1 << (id & 7));
    w8(a, if on { r8(a) | b } else { r8(a) & !b });
}
#[inline(never)]
pub unsafe fn sel_add(id: u32) {
    let s = u();
    if (s.sel_n as usize) < MAX_SEL && !sel_has(id) {
        w16(SEL + s.sel_n as usize * 2, id);
        sel_bit(id, true);
        s.sel_n += 1;
    }
}
#[inline(never)]
pub unsafe fn sel_remove(id: u32) {
    let s = u();
    let n = s.sel_n as usize;
    let mut w = 0;
    for i in 0..n {
        let v = r16(SEL + i * 2);
        if v != id {
            w16(SEL + w * 2, v);
            w += 1;
        }
    }
    s.sel_n = w as i32;
    sel_bit(id, false);
}
pub unsafe fn sel_clear() {
    u().sel_n = 0;
    zero(SEL_BITS, SEL_BITS_LEN);
}
#[inline(never)]
pub unsafe fn primary_selected() -> Option<u32> {
    if u().sel_n > 0 {
        Some(r16(SEL))
    } else {
        None
    }
}
/// The screen corners of the box (4.A.5): the start and the end points (bx, bz, bh) with this frame's scroll, swapped so that
/// sx <= ex and sy <= ey.
#[inline(never)]
pub unsafe fn box_corners() -> (i32, i32, i32, i32) {
    let s = u();
    let (sx, sz) = (e::scroll_x(), e::scroll_y());
    let a = (s.box_start[0] - sx + 128, s.box_start[1] - (s.box_start[2] >> 1) - sz + 32);
    let b = (s.box_end[0] - sx + 128, s.box_end[1] - (s.box_end[2] >> 1) - sz + 32);
    (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1))
}
/// A box is dragged (a left press in the view, not yet released).
pub unsafe fn drag_active() -> bool {
    u().box_on != 0
}
/// The placement box: its colour is 233 when the site is valid and 213 when not; drawn in order mode 14 when the pointer of the
/// frame is in the battle view or a box is dragged.
#[inline(never)]
pub unsafe fn placement() -> Option<(i32, i32, i32, i32, i32)> {
    let s = u();
    if s.omode != 14 {
        return None;
    }
    let (mut mx, mut my) = (s.pass_mx, s.pass_my);
    // The last pass ran after the draw of the frame before: a live run shows the site under the pointer as it is now.
    if crate::frame::live() && s.box_on == 0 {
        (mx, my) = e::cursor_pos();
        if cfg!(not(feature = "mods")) && crate::screen::in_view(mx, my) { // else `mods::draw_ground` made it
            e::compute_cursor(mx, my);
            side::site_values(e::cursor_world16());
        }
    }
    let inview = crate::screen::in_view(mx, my);
    if !inview && s.box_on == 0 {
        return None;
    }
    let c = box_corners();
    Some((c.0, c.1, c.2, c.3, if s.site_valid != 0 { 233 } else { 213 }))
}

// ---------------------------------------------------------------------------------------------------------------------
// The pending key codes (4.7, "Key codes").

pub unsafe fn keys_clear() {
    u().kn = 0;
}
pub unsafe fn key_head() -> Option<u32> {
    let s = u();
    // a code still waiting for step 4 of the next frame (4.1, "Pending keys") is no key to a reader of the pass; the codes behind it stay visible
    (0..s.kn as usize).map(|i| s.keys[i]).find(|k| k & DEFERRED == 0)
}
#[inline(never)]
pub unsafe fn key_pop() -> Option<u32> {
    let s = u();
    let at = (0..s.kn as usize).find(|&i| s.keys[i] & DEFERRED == 0)?;
    let k = s.keys[at];
    for i in at + 1..s.kn as usize {
        s.keys[i - 1] = s.keys[i];
    }
    s.kn -= 1;
    Some(k)
}
#[inline(never)]
pub unsafe fn key_push(code: u32) {
    let s = u();
    if (s.kn as usize) < NK {
        s.keys[s.kn as usize] = code;
        s.kn += 1;
    }
}

const DEFERRED: u32 = 0x4000_0000;

/// The start of a frame: the codes that the pass at the end of the frame before left open take Ctrl as the frame's events leave it
/// when the frame has `steps` 0, else as the frame before left it (4.1, "Pending keys").
#[inline(never)]
unsafe fn resolve_deferred() {
    let s = u();
    if s.dk_n == 0 {
        return;
    }
    let steps0 = g().steps == 0;
    let mut out = 0usize;
    for i in 0..s.kn as usize {
        let k = s.keys[i];
        if k & DEFERRED != 0 {
            let d = s.dk[(k & 0xff) as usize];
            let ctrl = if steps0 { s.ctrl != 0 } else { d[2] != 0 };
            match code_of(1, d[0], ctrl, d[1] != 0) {
                Some(c) => {
                    s.keys[out] = c;
                    out += 1;
                }
                None => {}
            }
        } else {
            s.keys[out] = k;
            out += 1;
        }
    }
    s.kn = out as i32;
    s.dk_n = 0;
}

/// The key code of an input event (4.7): a character gives its code; a key press by the rules of "Key codes".
#[inline(never)]
fn code_of(kind: i32, a: i32, ctrl: bool, alt: bool) -> Option<u32> {
    if kind == 3 {
        return Some(a as u32);
    }
    if kind != 1 {
        return None;
    }
    let a = a as u32;
    match a {
        37 => return Some(244),
        38 => return Some(245),
        39 => return Some(246),
        40 => return Some(247),
        45 => return Some(238),
        46 => return Some(239),
        36 => return Some(240),
        35 => return Some(241),
        33 => return Some(242),
        34 => return Some(243),
        19 => return Some(248),
        112..=123 => return Some(if ctrl { a + 94 } else { a + 114 }),
        _ => {}
    }
    if !(ctrl || alt) {
        return None;
    }
    if ctrl {
        if (48..=57).contains(&a) {
            return Some(a + 148);
        }
        if (65..=90).contains(&a) {
            return Some(a + 105);
        }
    } else {
        if (48..=57).contains(&a) {
            return Some(a);
        }
        if (65..=90).contains(&a) {
            return Some(a + 32);
        }
    }
    match a {
        186 => Some(b';' as u32),
        187 => Some(b'=' as u32),
        188 => Some(b',' as u32),
        189 => Some(b'-' as u32),
        190 => Some(b'.' as u32),
        191 => Some(b'/' as u32),
        192 => Some(b'`' as u32),
        219 => Some(b'[' as u32),
        220 => Some(b'\\' as u32),
        221 => Some(b']' as u32),
        222 => Some(b'\'' as u32),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The frame's input taken in (4.1, "Held keys": the held states take every event of a frame before step 1).

#[inline(never)]
unsafe fn intake() {
    let s = u();
    s.ev_n = 0;
    let n = frame::input_count();
    for i in 0..n {
        let ev = frame::input_at(i);
        let (k, a, b) = (ri32(ev), ri32(ev + 4), ri32(ev + 8));
        match k {
            1 | 2 => {
                let down = k == 1;
                match a {
                    16 => s.shift = down as i32,
                    17 => s.ctrl = down as i32,
                    18 => s.alt = down as i32,
                    32 => s.space = down as i32,
                    37..=40 => {
                        let bit = 1 << (a - 37);
                        s.arrows = if down { s.arrows | bit } else { s.arrows & !bit };
                    }
                    _ => {}
                }
            }
            4..=8 => {
                let bit = match k {
                    5 | 6 => HB_L,
                    7 | 8 => HB_R,
                    _ => 0,
                };
                if k == 5 || k == 7 {
                    s.mbtn |= bit;
                } else if k == 6 || k == 8 {
                    s.mbtn &= !bit;
                }
                e::put_cursor(a, b);
            }
            9 => s.itype = a,
            10 => s.debug_keys = a,
            11 => s.close_n += 1,
            _ => {}
        }
        // a key release and a key press that no held state could turn into a code take no slot
        let slot = match k {
            1 => code_of(1, a, true, true).is_some(),
            2 => false,
            _ => (1..=8).contains(&k),
        };
        if slot {
            let held = s.mbtn | if s.ctrl != 0 { HB_CTRL } else { 0 } | if s.shift != 0 { HB_SHIFT } else { 0 };
            let ev = [k, a, b, held, s.alt];
            let n = s.ev_n as usize;
            // only the last of a run of moves sets the current event, so a run takes one slot
            if k == 4 && n > 0 && s.ev[n - 1][0] == 4 {
                s.ev[n - 1] = ev;
            } else if n < s.ev.len() {
                s.ev[n] = ev;
                s.ev_n += 1;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The menu clock (4.3.13, step 1) and the pass.

fn clock_of(frame: i32) -> i32 {
    ((33i64 * frame as i64 * 30) / 1000) as i32
}

/// The current mouse event as the widgets and the battle view see it.
unsafe fn cur_event() -> MouseEv {
    let s = u();
    MouseEv { kind: if s.cur_ok != 0 { s.cur[0] } else { 1 }, x: s.cur[1], y: s.cur[2], held: s.cur[3] }
}

/// Appends the events of the frame to the mouse queue and makes the key codes; once for each frame (the first pass that has events).
#[inline(never)]
pub unsafe fn take_events() {
    let s = u();
    for i in 0..s.ev_n as usize {
        let e = s.ev[i];
        let (k, a, b, held) = (e[0], e[1], e[2], e[3]);
        match k {
            4 => {
                s.cur = [1, a, b, held];
                s.cur_ok = 1;
            }
            5..=8 => {
                if (s.mq_n as usize) < NQ {
                    s.mq[s.mq_n as usize] = [k - 3, a, b, held]; #[cfg(feature = "mods")] if k == 5 || k == 7 { s.mq[s.mq_n as usize][3] |= crate::mods::press_tag(); }
                    s.mq_n += 1;
                }
            }
            1 | 3 => {
                let alt = e[4] != 0;
                if k == 1 && s.defer_ctrl != 0 && code_of(1, a, true, alt) != code_of(1, a, false, alt) && (s.dk_n as usize) < s.dk.len() {
                    // the code is made as the next frame's events leave Ctrl when that frame has `steps` 0
                    if (s.kn as usize) < NK {
                        s.dk[s.dk_n as usize] = [a, alt as i32, s.ctrl];
                        key_push(DEFERRED | s.dk_n as u32);
                        s.dk_n += 1;
                    }
                } else if let Some(c) = code_of(k, a, s.ctrl != 0, alt) {
                    key_push(c);
                }
            }
            _ => {}
        }
    }
    s.ev_n = 0;
}

/// An input pass (4.1, "Input passes") with the view and scroll as they stand. `events` says whether the frame's events are handled.
#[inline(never)]
pub unsafe fn pass(events: bool, clock_frame: i32, tick: i32) {
    let s = u();
    if events {
        take_events();
    }
    s.pass_tick = tick;
    s.pass_frame = clock_frame;
    // the codes of 4.8.2 that come before the top layer's update
    crate::dlg::pre_update_rules();
    // the gadgets' update
    let head = if s.mq_n > 0 { Some(MouseEv { kind: s.mq[0][0], x: s.mq[0][1], y: s.mq[0][2], held: s.mq[0][3] }) } else { None };
    let cur = cur_event();
    let out = if gui::count() > 0 { crate::gui_in::update::<false>(clock_of(clock_frame), head, cur) } else { crate::gui_in::Out { took: false, inside: false } };
    let took_ev = if out.took { head } else { None };
    if out.took {
        pop_mouse();
    }
    s.cursor_inside = out.inside as i32;
    // 4.3.13, step 6: inside the top layer the cursor is the normal one, outside it is the battle's
    s.pic = if out.inside { 19 } else { s.cmode };
    // the page request, once
    side::take_page_request();
    // the battle view's one mouse event (4.7, "Which mouse event")
    let ev = match took_ev {
        None => {
            if s.mq_n > 0 {
                let m = s.mq[0];
                pop_mouse();
                MouseEv { kind: m[0], x: m[1], y: m[2], held: m[3] }
            } else {
                cur
            }
        }
        Some(t) => {
            let same_kind = s.mq_n > 0 && s.mq[0][0] == t.kind;
            if same_kind {
                let m = s.mq[0];
                pop_mouse();
                MouseEv { kind: m[0], x: m[1], y: m[2], held: m[3] }
            } else if t.kind == 3 || t.kind == 5 {
                t
            } else if s.mq_n > 0 {
                let m = s.mq[0];
                MouseEv { kind: m[0], x: m[1], y: m[2], held: m[3] }
            } else {
                cur
            }
        }
    };
    crate::ui_mouse::battle_event(ev);
    // a message box that a layer of this pass asked for (the frontend's, 4.F.9) opens after the pass
    crate::fe_msg::flush();
}

/// One whole update of the top layer (4.3.13) outside a pass: the mouse of the queue and the current event as the passes left them.
#[inline(never)]
pub unsafe fn whole_update<const BOX: bool>() {
    let s = u();
    let head = if s.mq_n > 0 { Some(MouseEv { kind: s.mq[0][0], x: s.mq[0][1], y: s.mq[0][2], held: s.mq[0][3] }) } else { None };
    let out = crate::gui_in::update::<BOX>(clock_of(s.pass_frame), head, cur_event());
    if out.took {
        pop_mouse();
    }
}

/// One update (4.3.13) of the top layer in a frame with no view (frontend spec 4.A.1.2): the frame's events join the queues the
/// first time, the widgets take at most one button event. `clock` is the menu tick of the frame.
#[inline(never)]
pub unsafe fn fe_update<const BOX: bool>(clock: i32) -> crate::gui_in::Out {
    let s = u();
    if s.ev_n > 0 {
        take_events();
    }
    let head = if s.mq_n > 0 { Some(MouseEv { kind: s.mq[0][0], x: s.mq[0][1], y: s.mq[0][2], held: s.mq[0][3] }) } else { None };
    let out = crate::gui_in::update::<BOX>(clock, head, cur_event());
    if out.took {
        pop_mouse();
    }
    out
}

/// The kind of the oldest waiting button event (2 left down, 3 left up, 4 right down, 5 right up), -1 when none waits.
#[inline(never)]
pub unsafe fn mq_head_kind() -> i32 {
    let s = u();
    if s.mq_n > 0 {
        s.mq[0][0]
    } else {
        -1
    }
}

/// The second take (frontend spec 4.A.1.2): when the oldest waiting button event is of the kind the oldest one was before the
/// update, it is discarded.
#[inline(never)]
pub unsafe fn fe_second_take(kind_before: i32) {
    let s = u();
    if kind_before >= 0 && s.mq_n > 0 && s.mq[0][0] == kind_before {
        pop_mouse();
    }
}

/// The waiting button events and key codes are forgotten (a layer closed with a frame's events left).
pub unsafe fn fe_clear_input() {
    let s = u();
    s.mq_n = 0;
    s.kn = 0;
}

#[inline(never)]
unsafe fn pop_mouse() {
    let s = u();
    if s.mq_n <= 0 {
        return;
    }
    for i in 1..s.mq_n as usize {
        s.mq[i - 1] = s.mq[i];
    }
    s.mq_n -= 1;
}

// ---------------------------------------------------------------------------------------------------------------------
// What the widget kit calls.

#[inline(never)]
pub unsafe fn on_close(layer: usize) {
    if gui::layer(layer).owner == gui::LK_FE {
        crate::fe::on_close(gui::layer(layer));
        return;
    }
    crate::dlg::on_close(layer);
}
#[inline(never)]
pub unsafe fn selected(layer: usize, gadget: usize, btn: i32) -> bool {
    let l = gui::layer(layer);
    match l.owner {
        gui::LK_FE => crate::fe::selected(l, gadget, btn),
        gui::LK_ORDERS | gui::LK_BUILD => side::selected(l, gadget, btn),
        gui::LK_MAIN => {
            // a selected gadget of the main layout does nothing but clear the hot gadget
            gui::w().hot = -1;
            true
        }
        _ => crate::dlg::selected(l, gadget, btn),
    }
}
#[inline(never)]
pub unsafe fn slider_changed(l: &Layer, i: usize) {
    if l.owner == gui::LK_FE {
        crate::fe::slider_changed(gui::layer(gui::w().n.max(1) as usize - 1), i);
        return;
    }
    crate::dlg::slider_changed(l, i);
}

// ---------------------------------------------------------------------------------------------------------------------
// The frame (4.1).

/// `SIM_EVENT_FOCUS_COMMANDER` that finds the commander (4.7, "What deselects"): back to default; every unit leaves the selection and
/// loses its visit mark; back to the main layout; that unit alone is selected; the refresh is set; no select speech.
#[inline(never)]
pub unsafe fn focus_commander_select(id: u32) {
    crate::ui_mouse::back_to_default();
    sel_clear();
    e::marks_clear();
    side::back_to_main();
    sel_add(id);
    let s = u();
    s.focus_unit = -1;
    s.refresh = 1;
}

pub unsafe fn quitting() -> bool {
    u().quit != 0 && u().quit_frame == g().frame
}

#[inline(never)]
unsafe fn sync_battle_state() {
    let s = u();
    let a = crate::a::st();
    a.paused = (s.pause_req != 0) as u8;
    a.space = (s.space != 0) as u8;
    a.chat_open = text_focus() as u8;
}

/// A session that starts in a match gives the game palette in frame 1 (frontend spec 4.A.1.5, "The frame line"): the 1024 bytes of
/// `palettes/PALETTE.PAL`, which the frame lines of the frames after it carry (a session that starts at the menus is the frontend's).
#[inline(never)]
unsafe fn game_palette() {
    let m = tmp_mark();
    let buf = tmp_alloc(1024);
    zero(buf, 1024);
    if let Some((a, n)) = crate::fs::read_tmp(b"palettes/PALETTE.PAL") {
        copy(buf, a, n.min(1024));
    }
    crate::display::Palette(buf as i32);
    tmp_release(m);
}

/// The start of a frame: the input is taken in, the pass of the frame before at its end gives its output, and the pass before step 1.
#[inline(never)]
pub unsafe fn frame_begin() {
    let gg = g();
    if gg.frame == 1 && gg.map[0] != 0 {
        game_palette();
    }
    #[cfg(not(feature = "mods"))] let replayed = false; #[cfg(feature = "mods")] let replayed = crate::mods::frame_begin(); intake();
    resolve_deferred();
    if !replayed { cap::replay(); }
    // a Yes that an end-of-frame pass took (its closing of the question has just been replayed): the leave follows it in this frame
    leave_check();
    if gg.left != 0 && u().leave_frame == gg.frame {
        // the frame of the leave is the menus' state's: the battle goes on no further (4.F.1)
        return;
    }
    u().lb_start = crate::dlg::d().lb_on;
    if gg.view == 0 || gg.tables == 0 {
        return;
    }
    let s = u();
    if s.main_open == 0 {
        s.main_open = 1;
        let mut nb = Sb::new();
        nb.s(side::prefix_of(r8(gg.view + V_VIEWER) as usize)).s(b"MAIN2.GUI");
        gui::open_main(nb.bytes());
    }
    side::page_state_update();
    let (steps, pv, ps) = (gg.steps, s.prev_view != 0, s.prev_steps);
    let has_events = s.ev_n > 0;
    let before = if steps > 0 {
        pv && ps == 0
    } else if pv && ps == 0 {
        true
    } else {
        has_events
    };
    if before {
        pass(true, gg.frame - 1, gg.tick - gg.steps);
        leave_check();
        if gg.left != 0 && s.leave_frame == gg.frame {
            return;
        }
        sync_battle_state();
    }
    // the window's close request (4.8.4): the question opens over whatever is open, once for each request the frame lists
    while s.close_n > 0 {
        s.close_n -= 1;
        if s.quit == 0 {
            crate::dlg::close_request();
        }
    }
    if s.quit != 0 {
        // the yes of the exit question (4.8.4): the screen is blanked and the module is done
        s.quit_frame = gg.frame;
    }
}

/// The exit question's Yes with the main-menu intent (4.8.4; the frontend spec's 4.F.1, "Leaving a match early"), after the pass that
/// handled it: every layer open above the battle's own screen closes and the in-game panel's own layer too, the removal's sounds are
/// asked for, the match is left and the module is in the menus' state. The blank is the frame's own draw (`draw_stage`).
#[inline(never)]
pub unsafe fn leave_check() {
    let s = u();
    if s.leave_req == 0 {
        return;
    }
    s.leave_req = 0;
    if g().view == 0 {
        // a request left over from a match that is gone: nothing to leave
        return;
    }
    s.leave_frame = g().frame;
    s.close_n = 0;
    // the leave sends no `Pause` and no `Speed` call: the pause the options menu took is not given back
    s.pause_req = 0;
    while gui::count() > 0 {
        gui::close_top();
    }
    gui::w().key_commands = 0;
    fe_clear_input();
    crate::fe::leave();
}

/// A match starts unpaused (interface spec, "Words used here"): `Pause(0)` is called before `StartMatch` whatever the request was.
pub unsafe fn unpause_for_match() {
    u().pause_req = 0;
    crate::interface::Pause(0);
}

/// True in the frame of the leave (4.F.1): the frame has no draw of its own and ends with the blank.
pub fn leaving() -> bool {
    u().leave_frame == g().frame && g().left != 0
}

/// Steps 2 to 4, the refresh and the visible list (4.1).
#[inline(never)]
pub unsafe fn steps_2_to_4() {
    let gg = g();
    let s = u();
    let v = gg.view;
    if v == 0 || gg.tables == 0 {
        return;
    }
    // 2. the selection record
    if gg.steps > 0 || s.first_view_done == 0 {
        let ids = tmp_alloc(2 * PLAYER_UNITS) as *mut u16;
        let mut n = 0usize;
        for i in 0..sel_count() {
            let id = sel_at(i);
            let ur = crate::ordercur::row(id);
            if ur != 0 && r16(ur + U_UNIT_DEF_INDEX) != 0 && n < PLAYER_UNITS {
                *ids.add(n) = id as u16;
                n += 1;
            }
        }
        let same = s.last_sel_valid != 0 && s.last_sel_n as usize == n && (0..n).all(|k| {
            let id = *ids.add(k);
            s.last_sel[k] == id || (0..n).any(|j| s.last_sel[j] == id)
        });
        if s.first_view_done == 0 || !same {
            let tmp = tmp_alloc(4 * PLAYER_UNITS) as *mut i32;
            for k in 0..n {
                *tmp.add(k) = *ids.add(k) as i32;
            }
            interface::Select(n as i32, tmp as i32);
            s.last_sel_n = n as i32;
            for k in 0..n {
                s.last_sel[k] = *ids.add(k);
            }
            s.last_sel_valid = 1;
        }
        s.first_view_done = 1;
    }
    // 3. deselect the units that are no longer selectable
    let mut k = 0;
    while k < sel_count() {
        let id = sel_at(k);
        let ur = crate::ordercur::row(id);
        if ur == 0 || !crate::ordercur::own_selectable(ur) {
            sel_remove(id);
        } else {
            k += 1;
        }
    }
    // 4. one pending code, unless the options flag is on
    if s.options_flag == 0 {
        if let Some(c) = key_pop() {
            crate::ui_keys::handle_code(c);
        }
    }
    side::flush_counts();
    side::refresh();
    crate::a::make_visible();
    sync_battle_state();
}

/// After the frame's drawing: the focus unit that died, then the pass of step 6 (its output kept for the next frame).
#[inline(never)]
pub unsafe fn after_draw() {
    let gg = g();
    let s = u();
    // 4.1, step 7: the cursor line shows the position as it stands before the pass of step 6, whose puts are the next frame's
    let (lx, ly) = e::cursor_pos();
    s.line_x = lx;
    s.line_y = ly;
    s.line_set = 1;
    // after the frame's drawing: what it draws belongs to the next frame's list, as a pass's does
    cap::begin();
    side::focus_dies();
    cap::end();
    s.cmode_draw = s.pic;
    s.draw_set = 1;
    let steps = gg.steps;
    let pv = s.prev_view != 0;
    let ps = s.prev_steps;
    let after = steps > 0;
    if after {
        // the first frame of a run after a stall has no events left: the pass before step 1 took them
        let events = !(pv && ps == 0);
        cap::begin();
        s.defer_ctrl = 1;
        pass(events, gg.frame, gg.tick);
        s.defer_ctrl = 0;
        cap::end();
        sync_battle_state();
    }
    s.prev_steps = gg.steps;
    s.prev_view = 1;
}

/// The cursor line (4.1, step 7).
#[inline(never)]
pub unsafe fn cursor_line() {
    let gg = g();
    let s = u();
    if gg.view == 0 {
        // the frames with no view draw their own cursor line (the frontend's, fe.rs)
        s.prev_view = 0;
        s.prev_steps = gg.steps;
        return;
    }
    let mode = if s.draw_set != 0 { s.cmode_draw } else { s.pic };
    s.draw_set = 0;
    let names: [&[u8]; 20] = [
        b"cursorattack", b"cursorairstrike", b"cursortoofar", b"cursorcapture", b"cursordefend", b"cursorrepair", b"cursorpatrol",
        b"cursorpickup", b"cursorteleport", b"cursorrevive", b"cursorreclamate", b"cursorload", b"cursorunload", b"cursormove",
        b"cursorselect", b"cursorfindsite", b"cursorred", b"cursorgrn", b"cursornormal", b"cursorhourglass",
    ];
    let m = (mode.max(1).min(20) - 1) as usize;
    let mut nb = Sb::new();
    nb.s(b"anims/cursors.gaf:").s(names[m]);
    // a frame that drew nothing of its own (no `after_draw`) shows the position as it stands
    let (x, y) = if s.line_set != 0 { (s.line_x, s.line_y) } else { e::cursor_pos() };
    s.line_set = 0;
    crate::display::Cursor(nb.ptr(), x, y);
}

/// A select speech asked by a pass: queued after the speech step of the frame that makes the output of the pass (4.1).
#[inline(never)]
pub unsafe fn defer_speech(id: u32, tick: u32) {
    let s = u();
    if (s.sq_n as usize) < s.sq.len() {
        s.sq[s.sq_n as usize] = [id, tick];
        s.sq_n += 1;
    }
}

#[inline(never)]
pub unsafe fn flush_speech() {
    let s = u();
    let n = s.sq_n as usize;
    s.sq_n = 0;
    for i in 0..n {
        let e = s.sq[i];
        crate::queue_select(e[0], e[1]);
    }
}

/// The options menu's opening animation (4.6): the frames that start with the light bar running make the minimap's screen copy again.
pub unsafe fn minimap_again() -> bool {
    #[cfg(feature = "mods")] if crate::mods::blanked() { return true; } u().lb_start != 0
}
