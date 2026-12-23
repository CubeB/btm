//! The raises of the client mods (specs/client-lua.md, section 2): the state record, the queued actions, the covered battle view with
//! its pointed place, and the exports `ClientTest` and `ClientOrders`. The mods build only.
//!
//! The other files call this one behind `#[cfg(feature = "mods")]`, many of them on the line of the code before: the plain build
//! holds the line numbers of its panics, so a line added above one changes its digest.

use crate::gui_in::{HB_L, HB_R};
use crate::mem::*;
use crate::ordercur::{own_selectable, row};
use crate::screen::in_view;
use crate::ui::{self, u};
use crate::view::*;
use crate::{client, defs, e, frame, gui, ordercur, screen, side, site, ui_mouse};

const SITES_MAX: usize = 256;
const ACTION_MAX: usize = 24576;
// The parts of the one block the host is given addresses in. It is of the permanent arena: the host may read it while the temporary
// arena is in use on both sides of a raise.
const STATE: usize = 0;
const RECORD: usize = STATE + 168;
const SITES: usize = RECORD + 48;
const SELECTION: usize = SITES + SITES_MAX * 16;
const ACTION: usize = SELECTION + ui::MAX_SEL * 4;
const BLOCK: usize = ACTION + ACTION_MAX;

/// A pointed place: 16.16, and the unit there or -1.
#[derive(Clone, Copy)]
pub struct Place {
    pub pos: (i32, i32, i32),
    pub unit: i32,
}

/// What is under a pointer that is over the battle rect.
#[derive(Clone, Copy)]
pub enum Under {
    /// The view, which is not covered.
    View,
    Nothing,
    Place(Place),
}

static mut BLOCK_AT: usize = 0;
static mut INPUTS: i32 = -1;
static mut COVERED: bool = false;
static mut POINTED: Option<Place> = None;
/// An action of this frame began to place a build type.
static mut MODE_SET: bool = false;
/// The site values are those of the mouse event that is being handled.
pub static mut SITE_FRESH: bool = false;
/// The unit under the pointer, and what it was found for: the frame, the pointer and the scroll.
static mut PICKED: ([i32; 5], i32) = ([-1; 5], -1);
/// Answers of `side::builds`, which reads files: the builder's type and the built one's, or 0, and the answer.
static mut BUILDS: [(u32, bool); 256] = [(0, false); 256];
/// The colours of the nano particles, from the first of their own (4.D.4.5 of specs/presentation-battle.md), as the host gave them for
/// the frame.
const NANO_FIRST: i32 = 161;
static mut NANO: [i32; 7] = [161, 162, 163, 164, 165, 166, 167];

/// The scales a mod asked for, in thousandths (specs/client-lua.md, section 4.14): of the panels, and of the battle view.
static mut SCALE: i32 = 1000;
static mut ZOOM: i32 = 1000;
/// The scales of actions that are not applied yet, and the place of the view that stays where it is.
static mut ASKED: (Option<i32>, Option<i32>) = (None, None);
static mut ANCHOR: Option<(i32, i32)> = None;
/// The frame has another size than the match's.
static mut FRAMED: bool = false;
/// The frame that blanked the screen for another size.
static mut BLANKED: i32 = -1;
/// The size of a view with a surface of its own.
static mut VIEW: Option<(i32, i32)> = None;

/// The mouse queue may hold a press for some frames: it keeps what was under it when it came. The queue is shorter than the ring.
const RING: usize = 32;
const TAG_SHIFT: i32 = 16;
static mut PRESSES: [Under; RING] = [Under::View; RING];
static mut PRESS_AT: usize = 0;
const _: () = assert!(RING > ui::NQ);

pub unsafe fn match_start() {
    BLOCK_AT = 0;
    INPUTS = -1;
    COVERED = false;
    POINTED = None;
    SITE_FRESH = false;
    PICKED = ([-1; 5], -1);
    BUILDS = [(0, false); 256];
    for i in 0..7 {
        NANO[i] = NANO_FIRST + i as i32;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The scales.

/// The minimap is to be drawn in this frame, which may have no radar event: a paused match has none.
pub unsafe fn blanked() -> bool {
    BLANKED == g().frame as i32
}

pub fn view_size() -> Option<(i32, i32)> {
    unsafe { VIEW }
}

/// The place of the battle's surface that the pointer's nearest place in the battle view shows.
pub unsafe fn pointed(x: i32, y: i32) -> (i32, i32) {
    screen::to_battle(x.max(128).min(screen::w() - 1), y.max(32).min(screen::h() - 33))
}

/// The size of the frame in a match that is shown at `w` by `h`.
pub unsafe fn frame_size(w: i32, h: i32) -> (i32, i32) {
    if FRAMED { (g().width, g().height) } else { (w, h) }
}

/// A match is loaded: it starts at its own size.
pub unsafe fn scale_start() {
    if FRAMED {
        // `screen::apply` tells the host of a size only when it is above these
        (g().scr_w, g().scr_h) = (0, 0);
    }
    (SCALE, ZOOM, ASKED, ANCHOR, FRAMED, VIEW, BLANKED) = (1000, 1000, (None, None), None, false, None, -1);
}

/// The frame takes the size, for the host too, which blanks it.
unsafe fn set_frame(w: i32, h: i32) {
    let gg = g();
    let was = (gg.width, gg.height);
    if was == (w, h) {
        return;
    }
    let to = |x: i32, y: i32| ((x * w / was.0).min(w - 1), (y * h / was.1).min(h - 1));
    let at = e::cursor_pos();
    (gg.width, gg.height, gg.scr_w, gg.scr_h) = (w, h, w, h);
    crate::display::TargetCreate(cs(b"screen"), w, h);
    let at = to(at.0, at.1);
    e::put_cursor(at.0, at.1);
    let s = u();
    let at = to(s.pass_mx, s.pass_my);
    (s.pass_mx, s.pass_my) = at;
    let at = to(s.cur[1], s.cur[2]);
    (s.cur[1], s.cur[2]) = at;
    for q in s.mq.iter_mut().take(s.mq_n as usize) {
        let at = to(q[1], q[2]);
        (q[1], q[2]) = at;
    }
    for i in 0..frame::input_count() {
        let a = frame::input_at(i);
        if (4..=8).contains(&ri32(a)) {
            let at = to(ri32(a + 4), ri32(a + 8));
            wi32(a + 4, at.0);
            wi32(a + 8, at.1);
        }
    }
}

/// Applies the scales: the frame's size, the view's, and the scroll that keeps the anchor's place.
#[inline(never)]
unsafe fn rescale() {
    let (bw, bh) = crate::fe_opt::display_size();
    let of = |v: i32, by: i32| ((v as i64 * 1000 + by as i64 / 2) / by as i64) as i32;
    let least = 250.max((bw * 1000 + screen::MAX_W - 1) / screen::MAX_W).max((bh * 1000 + screen::MAX_H - 1) / screen::MAX_H);
    let most = (bw * 1000 / screen::MENU_W).min(bh * 1000 / screen::MENU_H);
    SCALE = ASKED.0.unwrap_or(SCALE).min(most).max(least);
    let (w, h) = screen::limit(of(bw, SCALE), of(bh, SCALE));
    // the battle rect in pixels of the match's size
    let (rw, rh) = ((w - 128) as i64 * bw as i64 / w as i64, (h - 64) as i64 * bh as i64 / h as i64);
    let fits = |r: i64, max: i64| ((r * 1000 + max - 1) / max) as i32;
    ZOOM = ASKED.1.unwrap_or(ZOOM).min(4000).max(250).max(fits(rw, screen::MAX_W as i64 - 128)).max(fits(rh, screen::MAX_H as i64 - 64));
    let view = if SCALE == 1000 && ZOOM == 1000 {
        None
    } else {
        Some((of(rw as i32, ZOOM).min(screen::MAX_W - 128).max(64), of(rh as i32, ZOOM).min(screen::MAX_H - 64).max(64)))
    };
    let was = (screen::vw(), screen::vh());
    let at = ANCHOR.map_or((was.0 / 2, was.1 / 2), |(x, y)| ((x - 128).max(0).min(was.0), (y - 32).max(0).min(was.1)));
    let resized = (w, h) != (g().width, g().height);
    set_frame(w, h);
    FRAMED = SCALE != 1000;
    VIEW = view;
    let now = (screen::vw(), screen::vh());
    if now != was {
        let keep = |scroll: i32, at: i32, was: i32, now: i32| scroll + at - (at as i64 * now as i64 / was as i64) as i32;
        e::place(keep(e::scroll_x(), at.0, was.0, now.0), keep(e::scroll_y(), at.1, was.1, now.1));
    }
    if resized {
        crate::fe::light_bars();
        crate::panels::draw_again();
        BLANKED = g().frame as i32;
        let ww = gui::w();
        for l in ww.layers.iter_mut().take(ww.n as usize) {
            l.dirty = 1;
        }
    }
}

/// The battle's own surface becomes the target, for a view that has one.
pub unsafe fn view_start() {
    if let Some((w, h)) = VIEW {
        client::View(w + 128, h + 64);
    }
}

/// Between the battle's surface and the screen, for a view that has one.
pub unsafe fn view_target(battle: bool) {
    if VIEW.is_some() {
        crate::display::Target(if battle { cs(b"BATTLEVIEW") } else { cs(b"screen") });
    }
}

/// The battle is drawn: the screen shows it, and is the target again.
pub unsafe fn view_end() {
    if VIEW.is_some() {
        client::View(0, 0);
    }
}

// ---------------------------------------------------------------------------------------------------------------------

unsafe fn block() -> usize {
    if BLOCK_AT == 0 {
        BLOCK_AT = alloc(BLOCK);
    }
    BLOCK_AT
}

pub unsafe fn covered() -> bool {
    COVERED
}

/// A frame starts: its input is the host's until `frame_begin` offers it.
pub unsafe fn frame_start() {
    INPUTS = -1;
}

/// The count of the frame's input events, when the host has taken some out.
pub unsafe fn input_count() -> Option<usize> {
    usize::try_from(INPUTS).ok()
}

// ---------------------------------------------------------------------------------------------------------------------
// The covered view.

unsafe fn under_now() -> Under {
    match POINTED {
        _ if !COVERED => Under::View,
        Some(p) => Under::Place(p),
        None => Under::Nothing,
    }
}

/// The bits that a press takes into the mouse queue's held state.
pub unsafe fn press_tag() -> i32 {
    let at = PRESS_AT;
    PRESSES[at] = under_now();
    PRESS_AT = (at + 1) % RING;
    (at as i32 + 1) << TAG_SHIFT
}

/// What is under a mouse event at the position, with its held state: for a press, what was there when it came.
pub unsafe fn under(mx: i32, my: i32, held: i32) -> Under {
    if !in_view(mx, my) {
        return Under::View;
    }
    let tag = held >> TAG_SHIFT;
    if tag == 0 {
        return under_now();
    }
    PRESSES[(tag as usize - 1) % RING]
}

/// The unit of the place while the view still shows it, or a contact.
pub unsafe fn unit_at(p: &Place) -> i32 {
    if p.unit >= 0 && (row(p.unit as u32) != 0 || crate::panels::find_blip(g().view, p.unit as u32).is_some()) {
        p.unit
    } else {
        -1
    }
}

/// Makes the ground point under the pointer the pointed place, when there is one; false when the covered view has nothing there.
pub unsafe fn point_ground(mx: i32, my: i32, under: Under) -> bool {
    match under {
        Under::Place(p) if in_view(mx, my) => e::put_ground(p.pos),
        Under::Nothing => return false,
        _ => {}
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The state record.

unsafe fn picked(x: i32, y: i32) -> i32 {
    let key = [g().frame, x, y, e::scroll_x(), e::scroll_y()];
    if PICKED.0 != key {
        PICKED = (key, ui_mouse::pick_unit(x, y));
    }
    PICKED.1
}

unsafe fn feature_cell(p: (i32, i32, i32)) -> i32 {
    match ordercur::feature_under(p) {
        Some((f, _, _)) => (r16(f + F_CELL_Z) << 16 | r16(f + F_CELL_X)) as i32,
        None => -1,
    }
}

unsafe fn menu_open() -> bool {
    side::dialog_open() || gui::top().is_some_and(|l| !matches!(l.owner, gui::LK_MAIN | gui::LK_ORDERS | gui::LK_BUILD))
}

/// Fills the state record anew; its address.
#[inline(never)]
unsafe fn state() -> i32 {
    let b = block();
    let s = u();
    let (x, y) = e::cursor_pos();
    let (over_view, over_map) = (in_view(x, y), ui_mouse::on_minimap(x, y));
    let under = under(x, y, 0);
    let on_ground = (over_view || over_map) && !matches!(under, Under::Nothing);
    let (mut p, mut feature, mut unit) = ((0, 0, 0), -1, -1);
    if on_ground {
        p = match under {
            Under::Place(q) => q.pos,
            _ => e::ground_at(x, y),
        };
        feature = feature_cell(p);
        unit = match under {
            Under::Place(q) if u().omode != 14 => unit_at(&q),
            _ if u().omode == 14 => -1,
            _ if over_view => picked(x, y),
            _ => ui_mouse::pick_minimap(x, y),
        };
    }
    let boxed = if ui::drag_active() { ui::box_corners() } else { (0, 0, 0, 0) };
    let flags = ui::text_focus() as i32
        | (menu_open() as i32) << 1
        | (COVERED as i32) << 2
        | ((s.itype == 1) as i32) << 3
        | (ui::drag_active() as i32) << 4;
    let held = (s.shift != 0) as i32 | ((s.ctrl != 0) as i32) << 1 | ((s.alt != 0) as i32) << 2;
    let buttons = (s.mbtn & HB_L != 0) as i32 | ((s.mbtn & HB_R != 0) as i32) << 1;
    let n = ui::sel_count();
    for i in 0..n {
        w32(b + SELECTION + i * 4, ui::sel_at(i));
    }
    let map = e::minimap_rect();
    let building = s.omode == 14;
    let site = if building { [s.site_cell[0], s.site_cell[1], s.site_h, s.site_valid] } else { [0; 4] };
    let (bx, by) = screen::to_battle(x, y);
    let words = [
        1,
        flags,
        held,
        bx,
        by,
        buttons,
        screen::w(),
        screen::h(),
        128,
        32,
        screen::vw(),
        screen::vh(),
        e::scroll_x(),
        e::scroll_y(),
        s.omode,
        if building { s.build_def } else { 0 },
        unit,
        feature,
        p.0,
        p.1,
        p.2,
        on_ground as i32,
        map.0,
        map.1,
        map.2,
        map.3,
        site[0],
        site[1],
        site[2],
        site[3],
        n as i32,
        (b + SELECTION) as i32,
        (b + SITES) as i32,
        (SITES_MAX * 16) as i32,
        boxed.0,
        boxed.1,
        boxed.2,
        boxed.3,
        SCALE,
        ZOOM,
        x,
        y,
    ];
    for (i, w) in words.iter().enumerate() {
        wi32(b + STATE + i * 4, *w);
    }
    (b + STATE) as i32
}

// ---------------------------------------------------------------------------------------------------------------------
// The start of a frame: the input, the actions, the covering.

/// The raises before the frame's input; true when they were made, and with them the calls that the pass before kept (what an action
/// draws comes after them).
#[inline(never)]
pub unsafe fn frame_begin() -> bool {
    let s = u();
    if g().view == 0 || g().tables == 0 || s.leave_req != 0 || s.quit != 0 {
        COVERED = false;
        POINTED = None;
        return false;
    }
    crate::cap::replay();
    MODE_SET = false;
    let b = block();
    let n = frame::input_count() as i32;
    INPUTS = client::Input(state(), frame::input_at(0) as i32, n).max(0).min(n);
    loop {
        let len = client::Actions((b + ACTION) as i32, ACTION_MAX as i32);
        if len < 8 {
            break;
        }
        let m = tmp_mark();
        act(b + ACTION, (len as usize).min(ACTION_MAX) / 4 - 2);
        tmp_release(m);
    }
    // an open menu keeps what it covers, and its place, for the frame's size
    if (ASKED.0.is_some() || ASKED.1.is_some()) && !menu_open() {
        rescale();
        (ASKED, ANCHOR) = ((None, None), None);
    }
    for i in 0..7 {
        NANO[i] = client::Nano(NANO_FIRST + i as i32) & 255;
    }
    COVERED = client::Covers(state()) != 0;
    if COVERED {
        s.box_on = 0;
    } else {
        POINTED = None;
    }
    if MODE_SET {
        follow_site();
    }
    true
}

/// Makes the site values of the pointer as it is, for a preview no pass has made them for.
pub unsafe fn follow_site() {
    let (x, y) = e::cursor_pos();
    if u().omode != 14 || !in_view(x, y) {
        return;
    }
    e::compute_cursor(x, y);
    if point_ground(x, y, under(x, y, 0)) {
        side::site_values(e::cursor_world16());
    }
}

/// One action, whose words after the kind and the count are at most `room`.
unsafe fn act(a: usize, room: usize) {
    let n = (r32(a + 4) as usize).min(room);
    let w = |i: usize| ri32(a + 8 + i * 4);
    match ri32(a) {
        1 => select(a + 8, n),
        2 if n >= 2 => {
            e::stop_follow();
            e::place(w(0).wrapping_sub(screen::vw() / 2), w(1).wrapping_sub(screen::vh() / 2));
        }
        3 if n >= 2 => set_mode(w(0), w(1)),
        4 if n >= 4 => POINTED = Some(Place { pos: (w(0), w(1), w(2)), unit: w(3) }),
        5 => POINTED = None,
        6 if n >= 1 => ASKED.0 = Some(w(0)),
        7 if n >= 1 => (ASKED.1, ANCHOR) = (Some(w(0)), if n >= 3 { Some((w(1), w(2))) } else { None }),
        _ => {}
    }
}

#[inline(never)]
unsafe fn select(ids: usize, n: usize) {
    let seen = tmp_alloc(8192);
    zero(seen, 8192);
    let mut k = 0;
    for i in 0..n {
        let id = r32(ids + i * 4);
        if id > 0xffff || r8(seen + id as usize / 8) & 1 << (id % 8) != 0 {
            continue;
        }
        let ur = row(id);
        if ur == 0 || !own_selectable(ur) || k >= ui::MAX_SEL {
            continue;
        }
        let at = seen + id as usize / 8;
        w8(at, r8(at) | 1 << (id % 8));
        w32(ids + k * 4, id);
        k += 1;
    }
    if k == ui::sel_count() && (0..k).all(|i| ui::sel_at(i) == r32(ids + i * 4)) {
        return;
    }
    ui_mouse::clear_selection();
    for i in 0..k {
        ui::sel_add(r32(ids + i * 4));
    }
    ui_mouse::back_to_default();
    if k > 0 {
        side::selection_changed();
    }
}

unsafe fn set_mode(mode: i32, ty: i32) {
    let s = u();
    if mode != 1 && ((s.omode == mode && (mode != 14 || s.build_def == ty)) || !side::mode_usable(mode, ty)) {
        return;
    }
    ui_mouse::back_to_default();
    s.ret_shift = 0;
    if mode == 1 {
        return;
    }
    s.box_on = 0;
    s.omode = mode;
    if mode == 14 {
        s.build_def = ty;
        MODE_SET = true;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The draw points and the three interface hooks.

pub unsafe fn draw(layer: i32) {
    client::Draw(state(), layer);
}

/// The ground layer, the first draw point. The site is made before it, so that every draw point tells the one the preview shows.
pub unsafe fn draw_ground() {
    if crate::frame::live() && !ui::drag_active() {
        follow_site();
    }
    draw(3);
}

/// Offers the selection box of a unit, by its corners on the screen; true when a mod stands for it.
#[inline(never)]
pub unsafe fn selection(unit: u32, corners: &[(i32, i32); 4]) -> bool {
    let a = block() + RECORD;
    w32(a, unit);
    for (i, (x, y)) in corners.iter().enumerate() {
        wi32(a + 4 + i * 8, *x);
        wi32(a + 8 + i * 8, *y);
    }
    client::Selection(a as i32) != 0
}

/// The colour to draw a nano particle in.
pub unsafe fn nano(own: i32) -> i32 {
    match usize::try_from(own - NANO_FIRST) {
        Ok(i) if i < 7 => NANO[i],
        _ => own,
    }
}

/// The cell to use for a site of the type at the cell.
#[inline(never)]
pub unsafe fn build_site(def: u32, cx: i32, cz: i32) -> (i32, i32) {
    let a = block() + RECORD;
    wi32(a, cx);
    wi32(a + 4, cz);
    if client::BuildSite(state(), def as i32, a as i32) == 0 {
        return (cx, cz);
    }
    let to = (ri32(a), ri32(a + 4));
    if on_map(to.0, to.1) { to } else { (cx, cz) }
}

unsafe fn on_map(cx: i32, cz: i32) -> bool {
    let v = g().view;
    cx >= 0 && cz >= 0 && cx < ri32(v + V_MAP_WIDTH) && cz < ri32(v + V_MAP_HEIGHT)
}

/// The place to use for an order of the mode at the ground point `p`; the unit under the pointer stays.
#[inline(never)]
pub unsafe fn order_point(mode: i32, p: (i32, i32, i32)) -> (i32, i32, i32) {
    if mode == 14 {
        return p;
    }
    let a = block() + RECORD;
    for (i, w) in [p.0, p.1, p.2, u().hover_unit, feature_cell(p)].iter().enumerate() {
        wi32(a + i * 4, *w);
    }
    if client::OrderPoint(state(), mode, a as i32) == 0 {
        return p;
    }
    let (x, z) = (ri32(a), ri32(a + 8));
    if on_map(x >> 20, z >> 20) { (x, e::ground_height(x >> 16, z >> 16) << 16, z) } else { p }
}

/// The count to use for a click on the build button of the type.
#[inline(never)]
pub unsafe fn build_count(def: u32, count: i32) -> i32 {
    client::BuildCount(state(), def as i32, count).max(-1000).min(1000)
}

/// The site tests of the mods, by the test of the site preview.
#[no_mangle]
pub unsafe extern "C" fn ClientTest(sites: i32, ty: i32, count: i32) {
    if BLOCK_AT == 0 || sites as usize != BLOCK_AT + SITES || g().view == 0 {
        return;
    }
    let m = tmp_mark();
    for i in 0..count.max(0).min(SITES_MAX as i32) as usize {
        let a = sites as usize + i * 16;
        let (cx, cz) = (ri32(a), ri32(a + 4));
        let (valid, h) = if on_map(cx, cz) { site::test(ty as u32, cx, cz) } else { (false, 0) };
        wi32(a + 8, valid as i32);
        wi32(a + 12, h);
    }
    tmp_release(m);
}

/// Whether a build page of the type `def` has a button of the type `ty`.
unsafe fn builds(def: u32, ty: u32) -> bool {
    let key = def << 16 | ty;
    let at = (def.wrapping_mul(31) ^ ty) as usize % 256;
    if BUILDS[at].0 != key {
        BUILDS[at] = (key, defs::unit(ty).is_some_and(|d| side::builds(def, d.name())));
    }
    BUILDS[at].1
}

/// Which of the units the interface could give an order to, were each selected alone: the modes of the group orders but 1 by the order
/// cursor, 10 the stop button, 14 a build site of the type, 0 a queue build of it.
#[no_mangle]
pub unsafe extern "C" fn ClientOrders(order: i32, mode: i32, ty: i32, count: i32) {
    if BLOCK_AT == 0 || order as usize != BLOCK_AT + SITES || g().view == 0 {
        return;
    }
    let a = order as usize;
    let p = (ri32(a), ri32(a + 4), ri32(a + 8));
    let target = match ri32(a + 12) {
        t if t >= 0 => row(t as u32),
        _ => 0,
    };
    let moves = defs::unit(ty as u32).map(|d| d.int(b"bmcode") & 255 != 0);
    let m = tmp_mark();
    for i in 0..count.max(0).min(SITES_MAX as i32 * 4 - 4) as usize {
        let at = a + 16 + i * 4;
        let ur = row(ri32(at) as u32);
        let offered = match ordercur::def_of(ur) {
            _ if ur == 0 => false,
            None => false,
            Some(d) if mode == 10 => d.int(b"canstop") != 0,
            Some(_) if mode == 0 || mode == 14 => {
                moves == Some(mode == 0)
                    && rf32(ur + U_BUILD_LEFT) == 0.0
                    && (mode == 0 || ordercur::mobile(ur))
                    && builds(r16(ur + U_UNIT_DEF_INDEX), ty as u32)
            }
            Some(_) => ordercur::order_cursor(mode, ur, target, p, u().itype) < 17,
        };
        wi32(at, offered as i32);
    }
    tmp_release(m);
}