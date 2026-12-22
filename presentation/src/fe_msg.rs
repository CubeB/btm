//! The generic message box `MSGBOX.GUI` (frontend spec 4.F.9 to 4.F.11): the kit's message box (`dlg::msgbox`) opened from the
//! frontend. A handler asks for one; it opens after the update that made the request, in the frame of the request.

use crate::fe::*;

/// Asks for a message box with `text` (at most 319 bytes), wrapped to `wrap` pixels; `shown` says whether `OK` is shown and `fit`
/// whether the width is fitted to the text.
#[inline(never)]
pub unsafe fn open(text: &[u8], wrap: i32, shown: bool, fit: bool) {
    // a box still waiting opens first: the later one comes on top of it (4.E.7, steps 8 and 9)
    if fe().msg.n != 0 {
        flush();
    }
    let m = &mut fe().msg;
    let n = text.len().min(319);
    m.text[..n].copy_from_slice(&text[..n]);
    m.text[n] = 0;
    m.n = n as i32 + 1;
    m.wrap = wrap;
    m.shown = shown as i32;
    m.fit = fit as i32;
}

/// Opens the box that was asked for.
#[inline(never)]
pub unsafe fn flush() {
    let m = &mut fe().msg;
    if m.n == 0 {
        return;
    }
    let n = (m.n - 1) as usize;
    m.n = 0;
    let t = crate::mem::bytes(m.text.as_ptr() as usize, n);
    crate::dlg::msgbox(t, m.wrap, m.shown != 0, m.fit != 0);
}
