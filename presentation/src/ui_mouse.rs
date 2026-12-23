//! The battle view's handling of one mouse event (interface spec 4.7): the cursor's ground point, the hover unit, the cursor mode, the
//! box, the clicks and the orders they give.

use crate::gui_in::{MouseEv, HB_CTRL, HB_SHIFT};
use crate::mem::*;
use crate::ordercur::{self, own_selectable, row};
use crate::screen::in_view;
use crate::ui::*;
use crate::view::*;
use crate::{e, radar, send, side};

/// The mouse is on the minimap: in its rectangle and no box is dragged (4.6).
#[inline(never)]
pub unsafe fn on_minimap(x: i32, y: i32) -> bool {
    if u().box_on != 0 {
        return false;
    }
    let (px, py, rw, rh) = e::minimap_rect();
    rw > 0 && x >= px && x <= px + rw - 1 && y >= py && y <= py + rh - 1
}

/// The ground point P in 16.16 and its whole parts.
unsafe fn point() -> (i32, i32, i32) {
    e::cursor_world16()
}

/// The unit whose screen hull holds the point (4.7, "The hover unit", on the battle view): the smallest pick size, the first in id order.
#[inline(never)]
pub(crate) unsafe fn pick_unit(mx: i32, my: i32) -> i32 {
    let a = crate::a::st(); let (mx, my) = crate::screen::to_battle(mx, my);
    let mut best: i64 = i64::MAX;
    let mut found = -1;
    for i in 0..a.vis_n as usize {
        let id = a.vis[i] as u32;
        let ur = row(id);
        if ur == 0 {
            continue;
        }
        let pts = match crate::a::hull_points(ur) {
            Some(p) => p,
            None => continue,
        };
        let mut inside = true;
        for k in 0..4 {
            let (ax, ay) = pts[k];
            let (bx, by) = pts[(k + 1) % 4];
            let l = (by - ay).wrapping_mul(mx - ax);
            let r = (bx - ax).wrapping_mul(my - ay);
            if !(l > r) {
                inside = false;
                break;
            }
        }
        if !inside {
            continue;
        }
        let (fx, fz, h) = crate::c::bounds(r16(ur + U_UNIT_DEF_INDEX));
        let size_x = (16 * fx as i64) << 16;
        let size_z = (16 * fz as i64) << 16;
        let size_y = h as i64;
        let pick = (((size_y * 32768) >> 16) + size_z) * size_x >> 16;
        if pick < best {
            best = pick;
            found = id as i32;
        }
    }
    found
}

/// The hover unit on the minimap: the nearest hot spot with a squared distance below 4 (4.6).
#[inline(never)]
pub(crate) unsafe fn pick_minimap(mx: i32, my: i32) -> i32 {
    let mut best = 4;
    let mut found = -1;
    for i in 0..radar::hot_count() {
        let (id, hx, hy) = radar::hot_at(i);
        let d = (hx - mx) * (hx - mx) + (hy - my) * (hy - my);
        if d < best {
            best = d;
            found = id as i32;
        }
    }
    found
}

/// The resolve (4.7, "The cursor modes and pictures").
#[inline(never)]
unsafe fn resolve(p: (i32, i32, i32)) -> i32 {
    let s = u();
    let t = if s.hover_unit >= 0 { row(s.hover_unit as u32) } else { 0 };
    let hid = s.hover_unit;
    let mut best = 0;
    let mut any = false;
    for i in 0..s.sel_n as usize {
        let id = sel_at(i);
        if hid >= 0 && id == hid as u32 {
            continue;
        }
        let ur = row(id);
        if ur == 0 {
            continue;
        }
        let c = ordercur::order_cursor(s.omode, ur, t, p, s.itype);
        if !any || c < best {
            best = c;
            any = true;
        }
    }
    if !any {
        if s.omode == 1 && t != 0 && own_selectable(t) {
            15
        } else {
            19
        }
    } else {
        best
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The selection.

/// Clears the selection (4.7): every unit leaves it and loses its visit mark; the side panel returns to its first layout.
pub unsafe fn clear_selection() {
    sel_clear();
    e::marks_clear();
    side::back_to_main();
}

/// Back to default (4.7): the order mode is 1, stay in mode is cleared, the `STOP` button's group is released.
#[inline(never)]
pub unsafe fn back_to_default() {
    let s = u();
    s.omode = 1;
    s.stay = 0;
    crate::gui_in::release_order_buttons();
}

/// The select speech of a unit just selected (4.7): kind 1, queued with the pass's tick counter.
unsafe fn queue_speech(id: u32) {
    crate::ui::defer_speech(id, u().pass_tick as u32);
}

/// Selects the hover unit when it is an own selectable unit (4.7, "Select the hover unit").
#[inline(never)]
unsafe fn select_hover(shift: bool) {
    let s = u();
    if s.hover_unit < 0 {
        return;
    }
    let id = s.hover_unit as u32;
    let r = row(id);
    if r == 0 || !own_selectable(r) {
        return;
    }
    if shift {
        if sel_has(id) {
            sel_remove(id);
        } else {
            sel_add(id);
            queue_speech(id);
        }
    } else {
        clear_selection();
        e::marks_set_visible();
        sel_add(id);
        queue_speech(id);
    }
    side::selection_changed();
}

/// The box selection of the box (start, end) with the scroll as it stands (4.7, "The box selection").
#[inline(never)]
unsafe fn box_select(shift: bool) {
    let s = u();
    let (sx, sz) = (e::scroll_x(), e::scroll_y());
    // the corners: (X - sx + 128, Z - floor shift(Y, 1) - sz + 32) of the start and the end; the points are (bx, bz, bh)
    let a = (s.box_start[0] - sx + 128, s.box_start[1] - (s.box_start[2] >> 1) - sz + 32);
    let b = (s.box_end[0] - sx + 128, s.box_end[1] - (s.box_end[2] >> 1) - sz + 32);
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    if !shift {
        // 4.7, "Clear the selection": the side panel goes back to the main layout in the pass, whether or not the box holds a unit
        clear_selection();
    }
    let v = g().view;
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mut inbox = 0;
    for i in 0..n {
        let ur = v + V_UNITS + i * U_SIZE;
        if !own_selectable(ur) {
            continue;
        }
        let (ux, uy, uz) = (ri32(ur + U_X) >> 16, ri32(ur + U_Y) >> 16, ri32(ur + U_Z) >> 16);
        let px = ux - sx + 128;
        let py = uz - sz - (uy >> 1) + 32;
        if px >= x0 && px <= x1 && py >= y0 && py <= y1 {
            inbox += 1;
            let id = r16(ur + U_ID);
            if shift {
                if sel_has(id) {
                    sel_remove(id);
                } else {
                    sel_add(id);
                }
            } else {
                sel_add(id);
            }
        }
    }
    e::marks_clear();
    e::marks_set_visible();
    if inbox > 0 {
        side::selection_changed();
    }
    let cnt = sel_count();
    if cnt == 1 {
        queue_speech(sel_at(0));
    } else if cnt > 1 {
        crate::request_named(b"SelectMultipleUnits", -585);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Orders.

/// Gives an order with the order mode `mode` and the point P (4.7, "Giving an order").
pub unsafe fn give_order(mode: i32, p: (i32, i32, i32), queue: i32) {
    let s = u();
    let target = if s.hover_unit >= 0 { Some(s.hover_unit as u32) } else { None };
    send::group_command(send::ORDERS_GROUP_COMMAND, mode, 0, queue, target, Some([p.0, p.1, p.2]), 0, 0);
}

#[inline(never)]
unsafe fn click(ev: &MouseEv, p: (i32, i32, i32)) {
    let s = u();
    if s.omode == 14 {
        side::place_click(ev.held & HB_SHIFT != 0);
        return;
    }
    if s.cmode == 15 {
        select_hover(ev.held & HB_SHIFT != 0);
        return;
    }
    if s.cmode >= 17 {
        if s.itype == 1 && s.omode == 1 {
            clear_selection();
        }
        return;
    }
    let shift = ev.held & HB_SHIFT != 0;
    give_order(s.omode, p, shift as i32);
    if shift {
        s.stay = 1;
    } else {
        back_to_default();
    }
}

/// A new cursor mode: the picture follows the mode when the mode changes (4.3.13, step 6: the update's normal cursor inside the
/// top layer stays while the battle's mode does not change).
#[inline(never)]
pub unsafe fn set_mode(m: i32) {
    let s = u();
    if m != s.cmode {
        s.cmode = m;
        s.pic = m;
    }
}

/// The battle view handles one mouse event (4.7).
#[inline(never)]
pub unsafe fn battle_event(ev: MouseEv) {
    let s = u();
    let (mx, my) = (ev.x, ev.y);
    s.pass_mx = mx;
    s.pass_my = my;
    s.pass_shift = (ev.held & HB_SHIFT != 0) as i32;
    s.pass_held = ev.held;
    if g().view == 0 || g().tables == 0 {
        return;
    }
    e::set_box_active(s.box_on != 0);
    e::compute_cursor(mx, my);
    #[cfg(feature = "mods")]
    let under = crate::mods::under(mx, my, ev.held);
    #[cfg(feature = "mods")]
    let ground = crate::mods::point_ground(mx, my, under);
    let p = point();
    // the hover feature
    s.hover_feature = match ordercur::feature_under(p) {
        Some((f, _, _)) => r16(f + F_FEATURE_INDEX) as i32,
        None => -1,
    };
    let onv = in_view(mx, my);
    let onm = on_minimap(mx, my);
    #[cfg(feature = "mods")]
    let onv = onv && ground;
    #[cfg(feature = "mods")]
    match under {
        crate::mods::Under::Nothing => {
            s.hover_unit = -1;
            s.hover_feature = -1;
        }
        crate::mods::Under::Place(q) => s.hover_unit = crate::mods::unit_at(&q),
        crate::mods::Under::View => {}
    }
    #[cfg(feature = "mods")]
    {
        crate::mods::SITE_FRESH = s.omode == 14 && onv;
    }
    // the place an order goes to, and the order mode it was found for
    #[cfg(not(feature = "mods"))]
    let aim = p;
    #[cfg(feature = "mods")]
    let (mut aim, mut aim_mode) = (p, 0);
    if s.omode == 14 && onv {
        side::site_values(p);
    } else if !onv && !onm {
        set_mode(19);
    } else {
        #[cfg(not(feature = "mods"))]
        let picked = if onv { pick_unit(mx, my) } else { pick_minimap(mx, my) };
        #[cfg(feature = "mods")]
        let picked = match under {
            crate::mods::Under::Place(q) => crate::mods::unit_at(&q),
            _ if onv => pick_unit(mx, my),
            _ => pick_minimap(mx, my),
        };
        s.hover_unit = picked;
        #[cfg(feature = "mods")]
        {
            aim = crate::mods::order_point(s.omode, p);
            aim_mode = s.omode;
        }
        set_mode(resolve(aim));
    }
    // return on Shift up; stay in mode
    if s.ret_shift != 0 && s.shift == 0 {
        s.ret_shift = 0;
        s.omode = 1;
        crate::gui_in::release_order_buttons();
    }
    if s.stay != 0 && s.shift == 0 {
        back_to_default();
    }
    // the event
    let itype = s.itype;
    // 1. a minimap drag
    if e::drag_on() {
        let ends = (itype == 0 && ev.kind == 5) || (itype == 1 && ev.kind == 3);
        if ends {
            e::drag_end();
        } else {
            e::centre_mouse(mx, my);
        }
        return;
    }
    // 2. a mouse scroll
    if e::ms_on() {
        e::ms_step(mx, my, ev.held);
        return;
    }
    #[cfg(feature = "mods")]
    let boxless = crate::mods::covered() || !matches!(under, crate::mods::Under::View);
    #[cfg(feature = "mods")]
    if matches!(ev.kind, 2 | 4) && matches!(under, crate::mods::Under::Nothing) {
        return;
    }
    // Shift let go, above, may have changed the mode of the order this press gives
    #[cfg(feature = "mods")]
    if matches!(ev.kind, 2..=4) && (onv || onm) && aim_mode != s.omode {
        aim = crate::mods::order_point(s.omode, p);
    }
    // 3. a right press
    if ev.kind == 4 {
        if s.omode != 1 {
            back_to_default();
            return;
        }
        if itype == 0 {
            if onv {
                if ev.held & HB_CTRL != 0 {
                    #[cfg(feature = "mods")]
                    if boxless {
                        return;
                    }
                    e::ms_start(mx, my);
                } else {
                    clear_selection();
                }
            } else if onm {
                e::drag_start();
                set_mode(19);
            }
        } else if onv || onm {
            give_order(1, aim, (ev.held & HB_SHIFT != 0) as i32);
        }
        return;
    }
    // 4. an order mode other than 1
    if s.omode != 1 {
        if ev.kind == 2 {
            click(&ev, aim);
        }
        return;
    }
    // 5. a box is held
    if s.box_on != 0 {
        if ev.kind == 3 {
            s.box_on = 0;
            let (dx, dz) = ((s.box_end[0] - s.box_start[0]).abs(), (s.box_end[1] - s.box_start[1]).abs());
            if s.pass_tick < s.box_time + 25 && dx < 32 && dz < 32 {
                click(&ev, aim);
            } else {
                box_select(ev.held & HB_SHIFT != 0);
                if sel_count() == 0 {
                    clear_selection();
                }
            }
        } else {
            s.box_end = [p.0 >> 16, p.2 >> 16, p.1 >> 16];
        }
        return;
    }
    // 6. a left press
    if ev.kind == 2 {
        if onv {
            // a covered view has no box: the press itself is the click, as on the minimap
            #[cfg(feature = "mods")]
            if boxless {
                click(&ev, aim);
                return;
            }
            let q = [p.0 >> 16, p.2 >> 16, p.1 >> 16];
            s.box_start = q;
            s.box_end = q;
            s.box_time = s.pass_tick;
            s.box_on = 1;
            set_mode(19);
        } else if onm {
            if itype == 1 {
                e::drag_start();
                set_mode(19);
            } else {
                click(&ev, aim);
            }
        }
    }
}
