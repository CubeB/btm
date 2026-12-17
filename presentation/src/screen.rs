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
    w() - 128
}
#[inline]
pub fn vh() -> i32 {
    h() - 64
}

pub fn in_view(x: i32, y: i32) -> bool {
    x >= 128 && x < w() && y >= 32 && y < h() - 32
}

/// A size brought into what this module can show.
pub fn limit(w: i32, h: i32) -> (i32, i32) {
    (w.max(MENU_W).min(MAX_W), h.max(MENU_H).min(MAX_H))
}

/// The screen takes this size. The host is told by a `TargetCreate` of `screen`, only when the size is another.
#[inline(never)]
pub unsafe fn set(w: i32, h: i32) {
    let gg = g();
    if (gg.width, gg.height) == (w, h) {
        return;
    }
    gg.width = w;
    gg.height = h;
    crate::display::TargetCreate(cs(b"screen"), w, h);
    let (x, y) = e::cursor_pos();
    e::put_cursor(x.min(w - 1), y.min(h - 1));
}
