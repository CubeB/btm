//! The size of the screen: 640 by 480 in the menus, and in a match the display size option (battle spec 4.C.6a). The battle view is
//! what the side panel (128 wide) and the two bars (32 high each) leave of it.

use crate::e;
use crate::mem::*;

pub const MENU_W: i32 = 640;
pub const MENU_H: i32 = 480;
/// The largest screen a match is shown at: the arrays of the unit rows and of the fog's tiles hold a view of this size.
pub const MAX_W: i32 = 3840;
pub const MAX_H: i32 = 2160;

#[inline]
pub fn w() -> i32 {
    g().width
}
#[inline]
pub fn h() -> i32 {
    g().height
}
/// The size of the battle view in pixels.
#[inline]
pub fn vw() -> i32 {
    #[cfg(feature = "mods")]
    if let Some((w, _)) = crate::mods::view_size() {
        return w;
    }
    w() - 128
}
#[inline]
pub fn vh() -> i32 {
    #[cfg(feature = "mods")]
    if let Some((_, h)) = crate::mods::view_size() {
        return h;
    }
    h() - 64
}
/// The size of the surface the battle is drawn on, with the panels' room round the view: the screen's, but for a zoomed view.
#[inline]
pub fn bw() -> i32 {
    vw() + 128
}
#[inline]
pub fn bh() -> i32 {
    vh() + 64
}

/// A place of the screen as the battle is drawn: another one only inside a zoomed view (specs/client-lua.md, section 4.14).
#[inline]
pub fn to_battle(x: i32, y: i32) -> (i32, i32) {
    #[cfg(feature = "mods")]
    if crate::mods::view_size().is_some() {
        if in_view(x, y) {
            let (rw, rh) = (w() - 128, h() - 64);
            return (128 + ((x - 128) * 2 + 1) * vw() / (2 * rw), 32 + ((y - 32) * 2 + 1) * vh() / (2 * rh));
        }
        // the bar under the view stays under it, however far the view reaches
        if x >= 128 && y >= h() - 32 {
            return (x, y + bh() - h());
        }
    }
    (x, y)
}

pub fn in_view(x: i32, y: i32) -> bool {
    x >= 128 && x < w() && y >= 32 && y < h() - 32
}

/// Whether a place of the battle's own surface is in the battle view.
pub fn in_battle(x: i32, y: i32) -> bool {
    x >= 128 && x < bw() && y >= 32 && y < bh() - 32
}

/// A size brought into what this module can show.
pub fn limit(w: i32, h: i32) -> (i32, i32) {
    (w.max(MENU_W).min(MAX_W), h.max(MENU_H).min(MAX_H))
}

/// The match's size is taken without a call to the host: the arrays and rules of the battle view use it from here on, while the
/// host's `screen` is still the loading screens' (interface spec 4.11, "The first frames").
#[inline(never)]
pub unsafe fn set_logical(w: i32, h: i32) {
    let gg = g();
    gg.width = w;
    gg.height = h;
    let (x, y) = e::cursor_pos();
    e::put_cursor(x.min(w - 1), y.min(h - 1));
}

/// The host's `screen` takes the size of the match. The host is told by a `TargetCreate` of `screen`, only when it is another.
#[inline(never)]
pub unsafe fn apply() {
    let gg = g();
    let (w, h) = (gg.width, gg.height);
    // `TargetCreate` of `screen` only grows it (4.11, "The screen of a module at another size"): a request that is bigger on
    // neither axis does nothing, else the surface takes the larger of each axis; `scr_w` and `scr_h` follow that
    if w > gg.scr_w || h > gg.scr_h {
        gg.scr_w = gg.scr_w.max(w);
        gg.scr_h = gg.scr_h.max(h);
        crate::display::TargetCreate(cs(b"screen"), w, h);
    }
}

/// The screen takes this size, for the host too.
pub unsafe fn set(w: i32, h: i32) {
    set_logical(w, h);
    apply();
}

/// The size the host's `screen` has as far as this module drew it: the loading screens' 640 by 480 until the match's size is asked for
/// in frame 3 (interface spec 4.11, "The first frames"), then the match's.
#[inline]
pub unsafe fn host_size() -> (i32, i32) {
    let gg = g();
    (gg.scr_w, gg.scr_h)
}

/// `Load` of a session that starts in a match at another size: the host's `screen` is made 640 by 480, the loading screens' size.
/// This relies on 4.11: no `screen` exists when `Load` runs, so this call gives it that size (a host whose `screen` already had the
/// match's size would ignore it, as it only grows). `scr_w` and `scr_h` are the size the host's `screen` has.
#[inline(never)]
pub unsafe fn loading_size() {
    let gg = g();
    gg.scr_w = MENU_W;
    gg.scr_h = MENU_H;
    crate::display::TargetCreate(cs(b"screen"), MENU_W, MENU_H);
}