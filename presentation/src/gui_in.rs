//! The widget kit's update (interface spec 4.3.13) and the actions of each kind of gadget (4.3.7 to 4.3.11).

use crate::gui::*;
use crate::mem::*;
use crate::ui;

/// A mouse event: its kind (1 move, 2 left down, 3 left up, 4 right down, 5 right up), its position and what it holds (bit 1 the
/// left button, 2 the right button, 4 Ctrl, 8 Shift).
#[derive(Clone, Copy)]
pub struct MouseEv {
    pub kind: i32,
    pub x: i32,
    pub y: i32,
    pub held: i32,
}

pub const HB_L: i32 = 1;
pub const HB_R: i32 = 2;
pub const HB_CTRL: i32 = 4;
pub const HB_SHIFT: i32 = 8;

// The key codes of the widgets (interface spec 4.7, "Key codes").
const KEY_TAB: u32 = 9;
const KEY_ENTER: u32 = 13;
const KEY_ESC: u32 = 27;
const KEY_SPACE: u32 = 32;
const KEY_BACKSPACE: u32 = 8;
const KEY_INSERT: u32 = 238;
const KEY_DELETE: u32 = 239;
const KEY_HOME: u32 = 240;
const KEY_END: u32 = 241;
const KEY_LEFT: u32 = 244;
const KEY_UP: u32 = 245;
const KEY_RIGHT: u32 = 246;
const KEY_DOWN: u32 = 247;
const KEY_CTRL_V: u32 = 191;

/// What an update did.
pub struct Out {
    /// The widgets took the head of the mouse queue.
    pub took: bool,
    /// The top layer's rectangle holds the update's point (the cursor is the normal one there).
    pub inside: bool,
}

unsafe fn inside_layer(l: &Layer, x: i32, y: i32) -> bool {
    x >= l.x && x <= l.x + l.w - 1 && y >= l.y && y <= l.y + l.h - 1
}

/// Releases the other pressed buttons of the group of gadget `i` (drawn).
#[inline(never)]
unsafe fn release_group(l: &mut Layer, i: usize) {
    let grp = gad(l, i).assoc;
    if grp == 0 {
        return;
    }
    for j in 1..l.ngad as usize {
        if j == i {
            continue;
        }
        let o = gad(l, j);
        if o.kind == K_BUTTON && o.assoc == grp && o.status != 0 && o.active != 0 {
            o.status = 0;
            draw_button(l, j);
        }
    }
}

/// The owner sets the status of a radio button of a layer in the middle of an update: the button itself is not drawn, the other pressed
/// buttons of its group are released and drawn (frontend spec 4.B.5.6, "What the Core click draws": the released `Side0`).
pub unsafe fn set_status_release(l: &mut Layer, i: usize, v: i32) {
    gad(l, i).status = v;
    if v != 0 {
        ui::target_layer(l);
        release_group(l, i);
    }
}

/// Releases every pressed button of the group of the gadget found by `STOP` (4.4.7, "Releasing the order buttons").
#[inline(never)]
pub unsafe fn release_order_buttons() {
    let l = match top() {
        Some(t) => t,
        None => return,
    };
    if let Some(i) = find(l, b"STOP") {
        let grp = gad(l, i).assoc;
        ui::target_layer(l);
        let mut any = false;
        for j in 1..l.ngad as usize {
            let o = gad(l, j);
            if o.kind == K_BUTTON && o.assoc == grp && o.status != 0 {
                o.status = 0;
                draw_button(l, j);
                any = true;
            }
        }
        // 4.4.7: a button drawn sets the changed flag; the next update redraws the top layer without its background
        if any {
            crate::gui::w().changed = 1;
        }
    }
}

/// The knob of a slider is set (kept within 0 to range - 1); true when it changed.
#[inline(never)]
unsafe fn set_knob(l: &mut Layer, i: usize, k: i32) -> bool {
    let g = gad(l, i);
    let hi = (g.range - 1).max(0);
    let k = k.max(0).min(hi);
    if k == g.knob {
        return false;
    }
    g.knob = k;
    true
}

/// A slider's knob moved: the bar is redrawn, its linked list's first row follows, and the owner's change rule runs.
#[inline(never)]
unsafe fn slider_moved(l: &mut Layer, i: usize) {
    ui::target_layer(l);
    draw_gadget(l, i, false);
    // the end buttons are drawn after the file's gadgets: they are not redrawn by the bar (they did not change)
    // a list of the group: its first row is trunc((rows - floor(h / step)) * knob / (range - 1))
    let (assoc, knob, range) = {
        let g = gad(l, i);
        (g.assoc, g.knob, g.range)
    };
    for j in 1..l.ngad as usize {
        let t = gad(l, j);
        if t.kind == K_LIST && t.assoc == assoc {
            let step = t.itemh.max(1);
            let per = t.h / step;
            let span = (t.nrows - per).max(0);
            let first = if range > 1 { ((span as f64) * (knob as f64) / ((range - 1) as f64)) as i32 } else { 0 };
            if first != t.first_row {
                t.first_row = first;
                draw_gadget(l, j, false);
            }
        }
    }
    ui::slider_changed(l, i);
}

/// The first row of a list changed: the linked bar's knob becomes trunc(range * first / last first row), redrawn when it changes.
#[inline(never)]
unsafe fn list_to_bar(l: &mut Layer, li: usize) {
    let (assoc, first, nrows, step, hh) = {
        let t = gad(l, li);
        (t.assoc, t.first_row, t.nrows, t.itemh.max(1), t.h)
    };
    let lastf = (nrows - hh / step).max(0);
    for j in 1..l.ngad as usize {
        let s = gad(l, j);
        if s.kind == K_SLIDER && s.assoc == assoc && s.active != 0 {
            if lastf == 0 {
                continue;
            }
            let k = ((s.range as f64) * (first as f64) / (lastf as f64)) as i32;
            if k != s.knob {
                s.knob = k;
                draw_gadget(l, j, false);
            }
        }
    }
}

/// The text input takes one key (4.3.9); false when it cannot take it. Sets `*last` to the key taken.
#[inline(never)]
unsafe fn input_key(l: &mut Layer, i: usize, key: u32) {
    let g = gad(l, i);
    let t = g.text;
    let mut len = g.tlen.max(0) as usize;
    let mut caret = (g.caret.max(0) as usize).min(len);
    match key {
        KEY_HOME => caret = 0,
        KEY_END => caret = len,
        KEY_BACKSPACE => {
            if caret > 0 {
                let mut tx = t;
                for k in caret - 1..len - 1 {
                    tx[k] = tx[k + 1];
                }
                tx[len - 1] = 0;
                g.text = tx;
                len -= 1;
                caret -= 1;
            }
        }
        KEY_LEFT => caret = caret.saturating_sub(1),
        KEY_RIGHT => caret = (caret + 1).min(len),
        KEY_DELETE => {
            if caret < len {
                let mut tx = t;
                for k in caret..len - 1 {
                    tx[k] = tx[k + 1];
                }
                tx[len - 1] = 0;
                g.text = tx;
                len -= 1;
            }
        }
        KEY_INSERT | KEY_CTRL_V => { #[cfg(feature = "mp")] if key == KEY_CTRL_V { (len, caret) = crate::fe_net::paste(g, len, caret); } } // the multiplayer build pastes the clipboard
        32..=127 => {
            let ch = key as u8;
            let allowed = g.attribs & 2 == 0 || ch.is_ascii_alphanumeric() || ch == b'_' || ch == b' ' || ch == b'\'';
            if (len as i32) < g.maxchars && allowed && len < 127 {
                let mut tx = t;
                let mut k = len;
                while k > caret {
                    tx[k] = tx[k - 1];
                    k -= 1;
                }
                tx[caret] = ch;
                // the text with the character is at most w - 4 wide
                let fits = match font(false) {
                    Some(f) => f.width(&tx[..len + 1]) <= g.w - 4,
                    None => true,
                };
                if fits {
                    g.text = tx;
                    len += 1;
                    caret += 1;
                }
            }
        }
        _ => {}
    }
    g.tlen = len as i32;
    g.caret = caret as i32;
}

/// The keys the focused text input takes in this update; returns the last key it took (0 none).
#[inline(never)]
unsafe fn input_keys(l: &mut Layer, i: usize, first: Option<u32>) -> u32 {
    let mut last = 0u32;
    let alt = ui::alt_held();
    let mut take = |l: &mut Layer, k: u32| -> bool {
        input_key(l, i, k);
        last = k;
        k == KEY_ESC
    };
    if l.kbmode != 0 {
        if alt {
            return 0;
        }
        if let Some(k) = first {
            if take(l, k) {
                return last;
            }
        } else {
            return 0;
        }
        while let Some(k) = ui::key_pop() {
            if take(l, k) {
                break;
            }
        }
    } else {
        // the mode off: every key waiting in the queue, Alt held or not
        while let Some(k) = ui::key_pop() {
            if take(l, k) {
                break;
            }
        }
    }
    last
}

unsafe fn is_end(g: &Gadget) -> bool {
    g.attribs & (0x800 | 0x1000) != 0
}

/// The press on a slider end button and each counting pass: one step of its slider.
#[inline(never)]
unsafe fn end_step(l: &mut Layer, i: usize) {
    let (assoc, more) = {
        let g = gad(l, i);
        (g.assoc, g.attribs & 0x800 != 0)
    };
    for j in 1..l.ngad as usize {
        let s = gad(l, j);
        if s.kind == K_SLIDER && s.assoc == assoc {
            let k = s.knob + if more { 1 } else { -1 };
            // the more end (the one at the right or the bottom) moves the knob up
            set_knob(l, j, k);
            slider_moved(l, j);
            return;
        }
    }
}

/// The result of one gadget's action in a pass.
enum Act {
    None,
    Selected,
}

#[inline(never)]
unsafe fn press_kind(g: &Gadget) -> u8 {
    if g.attribs & 0x10 != 0 {
        1 // radio
    } else if g.attribs & 0x40 != 0 || g.attribs & 0x80 != 0 {
        2 // toggle
    } else if g.attribs & 8 != 0 {
        3 // flip
    } else if g.attribs & 0x100 != 0 {
        4 // cycle
    } else {
        0
    }
}

/// A button's action in a pass (4.3.7).
#[inline(never)]
unsafe fn button_act(l: &mut Layer, i: usize, px: i32, py: i32, key: &mut Option<u32>) -> Act {
    let ww = w();
    let g = &*gad(l, i);
    let inside = g.contains(px, py);
    let msg = ww.point_msg;
    let down = msg == 2 || msg == 4;
    // a quick key (4.3.11): not while debug mode is on, no text input holds the focus unless Alt is held
    if g.grayed == 0 && ww.focus != i as i32 && g.quick != 0 && !ui::debug_mode() && !is_end(&g) {
        let typing = ww.focus > 0 && gad(l, ww.focus as usize).kind == K_INPUT;
        if !typing || ui::alt_held() {
            // with the mode on the key was removed already; with it off the matching key is removed now
            let k = if l.kbmode != 0 { *key } else { ui::key_head() };
            if let Some(kc) = k {
                if kc < 256 && lc(kc as u8) == lc(g.quick as u8) {
                    // the key is removed whatever the keyboard mode (QW8)
                    ui::key_pop();
                    *key = None;
                    let gg = gad(l, i);
                    match press_kind(&g) {
                        2 => {
                            gg.status = if gg.status != 0 { 0 } else { 1 };
                            draw_button(l, i);
                        }
                        1 => {
                            if gg.status == 0 {
                                gg.status = 1;
                            }
                            draw_button(l, i);
                        }
                        _ => {}
                    }
                    release_group(l, i);
                    ww.sel_btn = 0;
                    return Act::Selected;
                }
            }
        }
    }
    if g.grayed != 0 {
        return Act::None;
    }
    let kind = press_kind(&g);
    if ww.focus == i as i32 {
        if ww.held != 0 {
            // the button is held
            if is_end(&g) {
                // an end button stays pressed wherever the pointer goes; counting passes step the slider
                if ww.hold_valid == 0 || ww.hold_clock != ww.clock {
                    ww.hold_valid = 1;
                    ww.hold_clock = ww.clock;
                    ww.hold_n += 1;
                    if ww.hold_n > 15 {
                        // a counting pass that steps draws the pressed end button again, then the bar
                        draw_button(l, i);
                        end_step(l, i);
                    }
                }
                return Act::None;
            }
            if kind == 0 || kind == 2 {
                let want = if inside { 1 } else { 0 };
                let gg = gad(l, i);
                if gg.status != want {
                    gg.status = want;
                    draw_button(l, i);
                }
            }
            return Act::None;
        }
        // the release
        ww.focus = -1;
        if is_end(&g) {
            let gg = gad(l, i);
            gg.status = 0;
            draw_button(l, i);
            return Act::None;
        }
        match kind {
            0 => {
                let gg = gad(l, i);
                gg.status = 0;
                release_group(l, i);
                if inside {
                    let gg = gad(l, i);
                    if gg.stages > 0 {
                        gg.stage = (gg.stage + 1) % gg.stages;
                    }
                    draw_button(l, i);
                    return Act::Selected;
                }
                draw_button(l, i);
            }
            2 => {
                let st = ww.press_state;
                let gg = gad(l, i);
                if inside {
                    gg.status = if st != 0 { 0 } else { 1 };
                    release_group(l, i);
                    draw_button(l, i);
                    return Act::Selected;
                }
                gg.status = st;
                draw_button(l, i);
            }
            3 => {
                if inside {
                    let gg = gad(l, i);
                    gg.status = if gg.status != 0 { 0 } else { 1 };
                    release_group(l, i);
                    draw_button(l, i);
                    return Act::Selected;
                }
            }
            _ => {}
        }
        return Act::None;
    }
    // a button-down inside a button that is not grayed gives it the focus
    if down && inside {
        ww.sel_btn = if msg == 4 { 1 } else { 0 };
        match kind {
            1 => {
                gad(l, i).status = 1;
                release_group(l, i);
                draw_button(l, i);
                return Act::Selected;
            }
            4 => {
                if msg == 2 {
                    let gg = gad(l, i);
                    gg.status = if gg.status + 1 >= gg.nframes { 0 } else { gg.status + 1 };
                    release_group(l, i);
                    draw_button(l, i);
                    return Act::Selected;
                }
                return Act::None;
            }
            _ => {}
        }
        ww.focus = i as i32;
        ww.press_state = g.status;
        if is_end(&g) {
            ww.hold_n = 0;
            let gg = gad(l, i);
            gg.status = 1;
            draw_button(l, i);
            end_step(l, i);
            return Act::None;
        }
        if kind == 0 || kind == 2 {
            gad(l, i).status = 1;
            draw_button(l, i);
        }
    }
    Act::None
}

/// The knob's hit rectangle (4.3.8): (x0, y0, x1, y1).
#[inline(never)]
unsafe fn knob_rect(g: &Gadget) -> (i32, i32, i32, i32) {
    if g.attribs & 1 != 0 {
        (g.x + g.knob + 1, g.y + 1, g.x + g.knob + 1 + g.knobsize, g.y + g.h - 1)
    } else {
        (g.x + 1, g.y + g.knob + 2, g.x + g.w - 1, g.y + g.knob + 2 + g.knobsize)
    }
}

#[inline(never)]
unsafe fn slider_act(l: &mut Layer, i: usize, px: i32, py: i32) -> Act {
    let ww = w();
    let g = &*gad(l, i);
    if g.locked != 0 || g.attribs & 0x10 != 0 {
        return Act::None;
    }
    let msg = ww.point_msg;
    let down = msg == 2 || msg == 4;
    let horiz = g.attribs & 1 != 0;
    let along = if horiz { px } else { py };
    let (k0, k1, k2, k3) = knob_rect(&g);
    if ww.focus == i as i32 {
        if ww.held != 0 {
            // dragging, or stepping toward the pointer
            let moved;
            if ww.drag != 0 {
                moved = set_knob(l, i, ww.drag_knob + (along - ww.drag_start));
            } else {
                let (lo, hi) = if horiz { (k0, k2) } else { (k1, k3) };
                if along < lo {
                    moved = set_knob(l, i, g.knob - 1);
                } else if along > hi {
                    moved = set_knob(l, i, g.knob + 1);
                } else {
                    moved = false;
                }
            }
            if moved {
                slider_moved(l, i);
            }
        } else {
            // the release: the focus and the drag are cleared, then the knob moves once by the rule without a drag
            ww.focus = -1;
            ww.drag = 0;
            let (lo, hi) = if horiz { (k0, k2) } else { (k1, k3) };
            let gk = gad(l, i).knob;
            let moved = if along < lo {
                set_knob(l, i, gk - 1)
            } else if along > hi {
                set_knob(l, i, gk + 1)
            } else {
                false
            };
            if moved {
                slider_moved(l, i);
            }
        }
        return Act::None;
    }
    if down && g.contains(px, py) {
        ww.focus = i as i32;
        if px >= k0 && px <= k2 && py >= k1 && py <= k3 {
            ww.drag = 1;
            ww.drag_start = along;
            ww.drag_knob = g.knob;
        } else {
            ww.drag = 0;
        }
    }
    Act::None
}

unsafe fn list_hit(g: &Gadget, px: i32, py: i32) -> bool {
    px >= g.x && px <= g.right() && py >= g.y + 2 && py <= g.bottom() + 3
}

#[inline(never)]
unsafe fn list_act(l: &mut Layer, i: usize, px: i32, py: i32) -> Act {
    let ww = w();
    let g = &*gad(l, i);
    if g.grayed != 0 || g.attribs & 0x100 != 0 {
        return Act::None;
    }
    let msg = ww.point_msg;
    let down = msg == 2 || msg == 4;
    if ww.focus != i as i32 {
        if down && list_hit(&g, px, py) {
            ww.focus = i as i32;
        } else {
            return Act::None;
        }
    }
    let step = g.itemh.max(1);
    let shown = (g.h / step).max(1);
    let top = g.y + 2;
    let bottom = g.bottom() + 3;
    let start_sel = g.sel;
    let start_first = g.first_row;
    let mut selected = false;
    let mut redraw_list = false;
    if py >= top && py <= bottom {
        // the pointer inside: it makes the list current and selects the row under it
        l.cur = i as i32;
        let mut row = (py - top - 2) / step + g.first_row;
        let last = (g.first_row + shown - 1).min(g.nrows - 1);
        if row > last {
            row = last;
        }
        if row < g.first_row {
            row = g.first_row;
        }
        if g.nrows > 0 && !(g.attribs & 0x200 != 0 && row_text(&g, row as usize).starts_with(b"&G")) && row != g.sel {
            // the selection is copied to the other lists of the group
            let assoc = g.assoc;
            for j in 1..l.ngad as usize {
                let o = gad(l, j);
                if o.kind == K_LIST && o.assoc == assoc {
                    o.sel = row;
                }
            }
            redraw_list = true;
        }
        if g.attribs & 0x40 != 0 {
            selected = true;
        } else {
            ww.changed = 1;
        }
    } else if py < top {
        let gg = gad(l, i);
        if gg.first_row > 0 && ww.clock > gg.mark {
            gg.mark = ww.clock + 2;
            gg.sel = gg.sel.min(gg.first_row) - 1;
            gg.first_row -= 1;
            redraw_list = true;
            list_scrolled(l, i, start_sel);
        } else if gg.sel > 0 {
            gg.sel = 0;
            redraw_list = true;
        }
    } else {
        let gg = gad(l, i);
        let lastf = (gg.nrows - shown).max(0);
        if gg.first_row < lastf && ww.clock > gg.mark {
            gg.mark = ww.clock + 2;
            gg.first_row += 1;
            gg.sel = gg.first_row + shown - 1;
            redraw_list = true;
            list_scrolled(l, i, start_sel);
        }
    }
    if ww.held == 0 {
        ww.focus = -1;
    }
    if redraw_list {
        ui::target_layer(l);
        draw_gadget(l, i, false);
        // 4.3.8: the bar follows only a move of the first row; a selection alone leaves it
        if gad(l, i).first_row != start_first {
            list_to_bar(l, i);
        }
        if ww.fe != 0 {
            crate::fe::hook_list_changed(l, i);
        }
    }
    if selected {
        Act::Selected
    } else {
        Act::None
    }
}

/// After a scroll in either direction, when the row now selected begins with `&G`, the selection goes back to what it was.
#[inline(never)]
unsafe fn list_scrolled(l: &mut Layer, i: usize, was: i32) {
    let g = gad(l, i);
    if g.sel >= 0 && row_text(g, g.sel as usize).starts_with(b"&G") {
        g.sel = was;
    }
}

#[inline(never)]
unsafe fn input_act(l: &mut Layer, i: usize, px: i32, py: i32, key: &mut Option<u32>) -> Act {
    let ww = w();
    let g = &*gad(l, i);
    let msg = ww.point_msg;
    let down = msg == 2 || msg == 4;
    if down && g.contains(px, py) {
        // the input becomes current and focused, its caret at the end, the key queue emptied
        l.cur = i as i32;
        ww.focus = i as i32;
        let gg = gad(l, i);
        gg.caret = gg.tlen;
        ui::keys_clear();
        ui::target_layer(l);
        draw_gadget(l, i, false);
        return Act::None;
    }
    if ww.focus != i as i32 {
        return Act::None;
    }
    let taken = if l.kbmode != 0 { *key } else { None };
    let last = input_keys(l, i, taken);
    *key = None;
    // any key redraws the input (with its caret: the focus is cleared after the draw)
    if last != 0 {
        ui::target_layer(l);
        draw_input_alone(l, i);
    }
    let mut sel = false;
    if last == KEY_ENTER {
        ww.focus = -1;
        sel = true;
    } else if last == KEY_ESC {
        ww.focus = -1;
        let gg = gad(l, i);
        gg.text = [0; 128];
        gg.tlen = 0;
        gg.caret = 0;
        sel = true;
    }
    if sel {
        return Act::Selected;
    }
    Act::None
}

/// An input redrawn by itself.
unsafe fn draw_input_alone(l: &mut Layer, i: usize) {
    draw_gadget(l, i, false);
}

#[inline(never)]
unsafe fn label_act(l: &mut Layer, i: usize, px: i32, py: i32, key: &mut Option<u32>) -> Act {
    let ww = w();
    let g = &*gad(l, i);
    if g.grayed != 0 {
        return Act::None;
    }
    let msg = ww.point_msg;
    if g.attribs & 0x10 != 0 && g.quick == 0 {
        return Act::None;
    }
    let mut clicked = false;
    if (msg == 3 || msg == 5) && g.contains(px, py) && ww.focus == i as i32 {
        clicked = true;
        ww.focus = -1;
    } else if (msg == 2 || msg == 4) && g.contains(px, py) && g.attribs & 0x10 == 0 {
        ww.focus = i as i32;
    } else if g.quick != 0 && !ui::debug_mode() {
        let typing = ww.focus > 0 && gad(l, ww.focus as usize).kind == K_INPUT;
        if !typing || ui::alt_held() {
            let k = if l.kbmode != 0 { *key } else { ui::key_head() };
            if let Some(kc) = k {
                if kc < 256 && lc(kc as u8) == lc(g.quick as u8) {
                    ui::key_pop();
                    *key = None;
                    clicked = true;
                }
            }
        }
    }
    if !clicked {
        return Act::None;
    }
    let ln = g.linkname();
    if ln.is_empty() {
        return Act::Selected;
    }
    if let Some(j) = find_exact(l, ln) {
        let t = &*gad(l, j);
        if t.active == 0 {
            return Act::None;
        }
        if t.kind == K_BUTTON {
            if t.grayed != 0 {
                return Act::None;
            }
            let gg = gad(l, j);
            if gg.stages > 0 {
                gg.stage = (gg.stage + 1) % gg.stages;
            }
            draw_button(l, j);
            ww.selected = j as i32;
            return Act::Selected;
        }
        if t.kind == K_SLIDER && t.locked != 0 {
            return Act::None;
        }
        l.cur = j as i32;
        if t.kind == K_INPUT {
            ww.focus = j as i32;
            let gg = gad(l, j);
            gg.caret = gg.tlen;
            ui::keys_clear();
        }
        ww.selected = j as i32;
        return Act::Selected;
    }
    Act::None
}

/// A progress bar grows (frontend spec 4.F.7, "A bar's growth"): each active bar below its target steps when the clock is above its
/// next time, and is drawn in any case; a bar at its target is not drawn by this path.
#[inline(never)]
unsafe fn progress_act(l: &mut Layer, i: usize) {
    let ww = w();
    let g = &*gad(l, i);
    if g.knob >= g.range {
        return;
    }
    let gg = gad(l, i);
    if ww.clock > g.mark {
        let step = f32::from_bits(g.knobsize as u32);
        gg.knob = gg.knob.wrapping_add(step as i32);
        if gg.knob > g.range {
            gg.knob = g.range;
        }
        gg.mark = ww.clock + 1;
    }
    ui::target_layer(l);
    draw_progress(l, i);
}

#[inline(never)]
unsafe fn hot_act(l: &mut Layer, i: usize) -> Act {
    let ww = w();
    let g = &*gad(l, i);
    if g.attribs & 1 == 0 {
        return Act::None;
    }
    // QW5: tested with screen coordinates
    let (sx, sy) = (ww.point_x + l.x, ww.point_y + l.y);
    let inside = sx >= g.x && sx <= g.right() && sy >= g.y && sy <= g.bottom();
    let msg = ww.point_msg;
    if (msg == 2 || msg == 4) && inside {
        ww.focus = i as i32;
    } else if (msg == 3 || msg == 5) && inside && ww.focus == i as i32 {
        ww.focus = -1;
        return Act::Selected;
    }
    Act::None
}

/// The keyboard commands of step 4 (4.3.10); the key is taken or not. Returns the gadget selected, if any.
#[inline(never)]
unsafe fn keyboard(l: &mut Layer, key: &mut Option<u32>) -> Option<usize> {
    let ww = w();
    let k = (*key)?;
    let cur = l.cur;
    let shift = ui::shift_held();
    let typing = ww.focus > 0 && gad(l, ww.focus as usize).kind == K_INPUT;
    match k {
        KEY_TAB => {
            let n = if shift { nav(l, cur.max(0) as usize, 1) } else { nav(l, cur.max(0) as usize, 0) };
            move_to(l, n);
            ww.changed = 1;
            *key = None;
        }
        KEY_ESC => {
            if l.esc_g > 0 && gad(l, l.esc_g as usize).active != 0 {
                *key = None;
                return Some(l.esc_g as usize);
            }
        }
        KEY_ENTER => {
            if typing {
                return None;
            }
            if l.enter_g > 0 {
                let g = gad(l, l.enter_g as usize);
                if g.active != 0 && !(g.kind == K_BUTTON && g.grayed != 0) {
                    *key = None;
                    return Some(l.enter_g as usize);
                }
            }
            // else as Space
            return space(l, key);
        }
        KEY_SPACE => {
            if typing {
                return None;
            }
            return space(l, key);
        }
        KEY_UP | KEY_DOWN => {
            if typing {
                return None;
            }
            if cur > 0 && gad(l, cur as usize).kind == K_LIST {
                let g = gad(l, cur as usize);
                let d = if k == KEY_UP { -1 } else { 1 };
                let s = (g.sel + d).max(0).min(g.nrows - 1);
                if s != g.sel {
                    g.sel = s;
                    let shown = (g.h / g.itemh.max(1)).max(1);
                    if s < g.first_row {
                        g.first_row = s;
                    } else if s >= g.first_row + shown {
                        g.first_row = s - shown + 1;
                    }
                    ww.changed = 1;
                    // the selection is copied to the lists of the group, the bar follows, and the owner's rule for a list change runs
                    let (assoc, ci) = (g.assoc, cur as usize);
                    for j in 1..l.ngad as usize {
                        let o = gad(l, j);
                        if j != ci && o.kind == K_LIST && o.assoc == assoc {
                            o.sel = s;
                        }
                    }
                    list_to_bar(l, ci);
                    if ww.fe != 0 {
                        crate::fe::hook_list_changed(l, ci);
                    }
                }
            } else {
                let n = nav(l, cur.max(0) as usize, if k == KEY_UP { 3 } else { 2 });
                move_to(l, n);
                ww.changed = 1;
            }
            *key = None;
        }
        KEY_LEFT | KEY_RIGHT => {
            if typing {
                return None;
            }
            if cur > 0 && gad(l, cur as usize).kind == K_SLIDER && gad(l, cur as usize).w >= gad(l, cur as usize).h {
                let i = cur as usize;
                let kn = gad(l, i).knob + if k == KEY_LEFT { -1 } else { 1 };
                set_knob(l, i, kn);
                slider_moved(l, i);
            } else {
                let n = nav(l, cur.max(0) as usize, if k == KEY_LEFT { 1 } else { 0 });
                move_to(l, n);
            }
            ww.changed = 1;
            *key = None;
        }
        _ => {}
    }
    None
}

#[inline(never)]
unsafe fn move_to(l: &mut Layer, n: i32) {
    let ww = w();
    if n < 0 {
        return;
    }
    l.cur = n;
    ww.focus = -1;
    if gad(l, n as usize).kind == K_INPUT {
        ww.focus = n;
        let g = gad(l, n as usize);
        g.caret = g.tlen;
    }
}

#[inline(never)]
unsafe fn space(l: &mut Layer, key: &mut Option<u32>) -> Option<usize> {
    let cur = l.cur;
    if cur <= 0 {
        return None;
    }
    let i = cur as usize;
    let g = &*gad(l, i);
    if g.active == 0 {
        return None;
    }
    match g.kind {
        K_BUTTON if g.grayed == 0 => {
            *key = None;
            let gg = gad(l, i);
            if press_kind(&g) == 1 {
                gg.status = 1;
                release_group(l, i);
                draw_button(l, i);
            } else if gg.stages > 0 {
                gg.stage = (gg.stage + 1) % gg.stages;
                draw_button(l, i);
            }
            Some(i)
        }
        K_LIST | K_HOT => {
            *key = None;
            Some(i)
        }
        _ => None,
    }
}

/// One update (4.3.13) of the top layer, in an input pass. `clock` is the pass's menu time, `head` the button event at the head of
/// the mouse queue and `cur` the current mouse event. Returns what the widgets took, and the gadget selected (the owner's rule
/// runs through `ui::selected`; the layer closes unless the owner says it stays).
/// `BOX` is the copy for a message box's own layer (`dlg::msgbox` is its only caller): there the owner's rule is fixed, so it is not
/// run: `OK` closes the layer and nothing else (what `dlg::selected` gives for `LK_MSGBOX`, spec 4.F.9), and the frontend's
/// `hook_before_select` does nothing for an owner other than the frontend's. The copy exists to cut the call cycle (a box's update
/// reaching the handlers that open boxes); a change of the box's rule is made in `dlg::selected` AND in the `BOX` arms below.
#[inline(never)]
pub unsafe fn update<const BOX: bool>(clock: i32, head: Option<MouseEv>, cur: MouseEv) -> Out {
    let ww = w();
    ww.selected = -1;
    let l = match top() {
        Some(t) => t,
        None => return Out { took: false, inside: false },
    };
    debug_assert!(!BOX || l.owner == crate::gui::LK_MSGBOX);
    let lidx = ww.n as usize - 1;
    let mut took = false;
    // 1. the menu clock
    ww.clock = clock;
    // 2. the mouse
    match head {
        Some(e) => {
            if inside_layer(l, e.x, e.y) || e.held == 0 {
                took = true;
                ww.point_x = e.x;
                ww.point_y = e.y;
                ww.point_msg = e.kind;
                ww.held = e.held & (HB_L | HB_R);
            }
        }
        None => {
            ww.point_x = cur.x;
            ww.point_y = cur.y;
            ww.point_msg = 1;
        }
    }
    let inside = inside_layer(l, ww.point_x, ww.point_y);
    if ww.fe != 0 {
        crate::fe::hook_cursor(inside);
    }
    // 3. the key
    let mut key: Option<u32> = if l.kbmode == 0 {
        match ui::key_head() {
            Some(k) if (226..=235).contains(&k) => None,
            k => k,
        }
    } else {
        ui::key_pop()
    };
    // 4. keyboard commands
    let mut forced: Option<usize> = None;
    if l.kbmode != 0 && ww.key_commands != 0 {
        let before = key;
        forced = keyboard(l, &mut key);
        if before.is_some() && key == before && forced.is_none() {
            // a key not taken clears the hot gadget
            ww.hot = -1;
        }
    }
    // the key the commands left: the frontend's layers keep a record of them (frontend spec 4.B.2.6, 4.C.3), the gadgets still see it
    ww.left_key = match key {
        Some(k) if l.kbmode != 0 && ww.key_commands != 0 && k != 0 => k as i32,
        _ => -1,
    };
    if ww.fe != 0 {
        crate::fe::hook_keys(lidx);
    }
    // 5. the changed flag
    if ww.changed != 0 {
        ww.changed = 0;
        ui::target_layer(l);
        redraw(l, l.modes & M_NOBG == 0, false);
    }
    // 7. the gadgets
    let px = ww.point_x - l.x;
    let py = ww.point_y - l.y;
    let hover_before = ww.hover;
    ww.hover = -1;
    ww.hover_name = [0; 20];
    let mut selected: Option<usize> = forced;
    let n = l.ngad as usize;
    let mut i = 1;
    while i < n {
        let g = &*gad(l, i);
        if g.active == 0 {
            i += 1;
            continue;
        }
        if g.kind != K_PANEL && g.contains(px, py) {
            ww.hover = i as i32;
            ww.hover_name = g.name;
        }
        let act = match g.kind {
            K_BUTTON => button_act(l, i, px, py, &mut key),
            K_SLIDER => slider_act(l, i, px, py),
            K_LIST => list_act(l, i, px, py),
            K_INPUT => input_act(l, i, px, py, &mut key),
            K_LABEL => label_act(l, i, px, py, &mut key),
            K_HOT => hot_act(l, i),
            K_PROGRESS => {
                progress_act(l, i);
                Act::None
            }
            _ => Act::None,
        };
        // flash levels fall when the menu clock has moved since the last update that saw it move
        if (g.kind == K_BUTTON || g.kind == K_PICTURE) && g.flash > 0 && ww.clock != ww.last_clock {
            let gg = gad(l, i);
            gg.flash = (gg.flash - if g.kind == K_BUTTON { 2 } else { 1 }).max(0);
            l.dirty = 1;
        }
        if let Act::Selected = act {
            if selected.is_none() {
                selected = Some(if ww.selected >= 0 { ww.selected as usize } else { i });
            }
            break;
        }
        if forced.is_some() {
            break;
        }
        i += 1;
    }
    // 8. the hover changed: the help text
    if ww.hover != hover_before {
        if let Some(h) = find_exact(l, b"HELPTEXT") {
            let t: &[u8] = if ww.hover > 0 { gad(l, ww.hover as usize).help_text() } else { b"" };
            if gad(l, h).text() != t {
                set_text(l, h, t, false);
            }
            ww.changed = 1;
        }
    }
    if ww.clock != ww.last_clock {
        ww.last_clock = ww.clock;
    }
    // the music page's check (frontend spec 4.D.5), after the help text and before a selected gadget
    if l.is(b"MUSICRT.GUI") || (l.owner == LK_FE && l.is(crate::text!("MUSIC"))) {
        crate::dlg::music_check(l);
    }
    // a text input with the focus makes its layer dirty at every update (unless it was just left)
    if ww.focus > 0 && (ww.focus as usize) < n && gad(l, ww.focus as usize).kind == K_INPUT {
        l.dirty = 1;
    }
    // (BOX: the top layer is a message box's, not the frontend's: the hook does nothing there)
    if ww.fe != 0 && !BOX {
        crate::fe::hook_before_select(lidx);
    }
    // the unit information dialog's picture (4.8.8), unless the pass selected `DONE` first
    if l.owner == crate::gui::LK_UINFO && !selected.map_or(false, |s| gad(l, s).name() == crate::text!("DONE")) {
        crate::uinfo::draw_picture(l, lidx);
    }
    // 9. a selected gadget
    if let Some(s) = selected {
        ww.hot = s as i32;
        l.cur = s as i32;
        let btn = ww.sel_btn;
        ww.focus = if gad(l, s).kind == K_INPUT { s as i32 } else { -1 };
        if gad(l, s).kind == K_INPUT && ww.focus >= 0 {
            // a text input takes the focus back with its caret at the end, and is drawn so
            let gg = gad(l, s);
            gg.caret = gg.tlen;
            ui::keys_clear();
            ui::target_layer(l);
            draw_input_alone(l, s);
        }
        // BOX: the only gadget a message box's layer selects is `OK`, which closes it (`dlg::selected`)
        let stays = if BOX { false } else { ui::selected(lidx, s, btn) };
        if !stays {
            close_top();
        }
    }
    Out { took, inside }
}
