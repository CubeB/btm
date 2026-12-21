//! The frontend (specs/presentation-frontend.md): the frames with no view. This file holds the frontend's state, the order of its
//! frames (4.A.1), the pictures and their cache (4.A.5), the palette and the cursor (4.A.1.5, 4.A.2), the loading frames (4.A.6)
//! and the dispatch of the selected gadgets of its layers. The screens are in `fe_main.rs` (the main menu, the sparks and the single
//! player menu), `fe_skirm.rs` (the skirmish screen, the map selector and the match setup) and `fe_end.rs` (the end of a game).

use crate::formats::Gaf;
use crate::mem::*;
use crate::{display, e, gui, interface, ui};

// The modes of the frontend.
/// The screens of the menus.
pub const MODE_MENUS: i32 = 0;
/// The loading frames of a match (4.A.6): a session that starts in a match, or the frames after `StartMatch`.
pub const MODE_LOADING: i32 = 1;
/// A match runs (the frames have a view).
pub const MODE_MATCH: i32 = 2;
/// The frames after the end of a match: the end-of-game screens (4.F), then the menus again.
pub const MODE_END: i32 = 3;

// The stages of the menus: what the frame starts with.
/// A blank ends the frame, then the main menu's full draw follows.
pub const ST_MM_BLANK: i32 = 0;
/// The main menu's opening full draw, then a blank.
pub const ST_MM_FULL: i32 = 1;
/// The backdrop of the main menu, its first redraw, then a frame of the layer.
pub const ST_MM_PIC: i32 = 2;
/// A frame of the top layer (the copy of the layers, the update).
pub const ST_RUN: i32 = 3;
/// The picture of the single player menu, its first redraw, then a frame of the layer.
pub const ST_SINGLE_PIC: i32 = 4;
/// The skirmish screen's full draw and setup, then a frame of the layer.
pub const ST_SK_FULL: i32 = 5;
/// Nothing is open: the frame draws nothing (the module waits for the host).
pub const ST_NONE: i32 = 6;
/// The stages of the other chapters: from these numbers each module numbers its own (its `stage` function runs the frame).
pub const ST_CAMP: i32 = 100;
pub const ST_OPT: i32 = 200;
pub const ST_MP: i32 = 300;
pub const ST_SAVE: i32 = 400;
/// The pending actions of the other chapters (`pend` of each module).
pub const P_CAMP: i32 = 100;
pub const P_OPT: i32 = 200;
pub const P_MP: i32 = 300;
pub const P_SAVE: i32 = 400;

// The actions a handler asks for after the update (4.A.1.1: what a handler does after a blank belongs to the next frame).
pub const P_NONE: i32 = 0;
pub const P_OPEN_SINGLE: i32 = 1;
pub const P_OPEN_SKIRMISH: i32 = 2;
pub const P_START: i32 = 3;
pub const P_OPEN_MAIN: i32 = 4;
pub const P_EXIT: i32 = 5;
pub const P_OPEN_NEWGAME: i32 = 6;
pub const P_OPEN_SELECTOR: i32 = 7;
pub const P_OTHER: i32 = 8;
pub const P_OPEN_SINGLE_BACK: i32 = P_OPEN_SINGLE;

const PIC_N: usize = 10;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PicEnt {
    /// The name as requested (case-sensitive), NUL ended.
    pub name: [u8; 48],
    pub w: i32,
    pub h: i32,
    /// The palette of the file, widened to four bytes an entry.
    pub pal: [u8; 1024],
}

/// A message box asked for: the text (up to 319 bytes, NUL ended, `n` counts the NUL), its wrap width, `OK` shown and the width fitted.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MsgReq {
    pub n: i32,
    pub wrap: i32,
    pub shown: i32,
    pub fit: i32,
    pub text: [u8; 320],
}

#[repr(C)]
pub struct Fe {
    pub mode: i32,
    pub stage: i32,
    /// The cursor picture of the last frame's line: 19 normal, 20 hourglass (4.A.2.1: a frame with no other clause shows it again).
    pub cursor: i32,
    /// 1 when a screen of 4.A.2.1's list has finished opening since the last release of its table (the exception of clause 3).
    pub opened: i32,
    /// 1 when the module opened the options panel in this session (4.A.6.2, "The order of items 3 and 4").
    pub panel_seen: i32,
    pub pend: i32,
    /// The loading step: 0 the blank, 1 the load's frame, 2 the light bars.
    pub lstep: i32,
    /// 1 when the load's frame has drawn the backdrop (it is in the middle of the minimap items).
    pub bd_done: i32,
    /// 1 when `Frame` returns 1.
    pub quit: i32,
    /// 1 when the colour table has been made at least once for the frontend (before it, every colour is 0).
    pub first_menu: i32,
    /// 1 when the game data's version has been checked.
    pub version_checked: i32,
    /// 1 when the main menu has opened in this run (4.F.1, "Which run asks": a run that has had the opening never asks).
    pub gfx_done: i32,
    /// 1 when the next opening of the main menu asks about the platform's graphics runtime: set by a leave of a run that started in a
    /// match and has had no opening. The reopening after an end by the rules does not ask (`frontend-endgame` frame 424 has no box).
    pub gfx_pending: i32,
    /// The last 15 untaken keys of the top layer (upper case, oldest last), NUL ended.
    pub pc_n: i32,
    pub pc: [PicEnt; PIC_N],
    /// The palette last given to `Palette` (1024 bytes) and whether one was.
    pub pal: [u8; 1024],
    pub pal_set: i32,
    /// The palette of the picture being decoded (made on the stage, then copied into its cache entry).
    pub pal_stage: [u8; 1024],
    pub pc_stage: [u8; 1088],
    /// 1 when the match that is loading was started by the menus' `StartMatch`.
    pub menus_match: i32,
    /// The session values (4.B.3).
    pub side: i32,
    pub difficulty: i32,
    pub any_mission: i32,
    /// The play order option (4.D.2): 1 play all, 2 random, 3 repeat, 4 custom.
    pub play_order: i32,
    /// The display's current FNT font: 0 `comix` (the frontend's), 1 `console` (a side's panel font, after a match).
    pub fnt: i32,
    /// The message box asked for and not yet opened (`fe_msg.rs`); `msg.n` is 0 when none waits.
    pub msg: MsgReq,
}

#[inline(always)]
pub unsafe fn fe() -> &'static mut Fe {
    &mut *(R_FE as *mut Fe)
}

/// The big pictures' places in the frontend's region.
pub const B_ADDR: usize = R_FE + 0x1_0000;
pub const D_ADDR: usize = R_FE + 0x6_0000;
pub const PIX: usize = 640 * 480;

/// The menu tick of frame `f` (4.B.1): floor(99 (f - 1) / 100).
pub fn menu_tick(f: i32) -> i32 {
    ((99u64 * (f.max(1) - 1) as u64) / 100) as i32
}

#[inline(never)]
pub unsafe fn load() {
    zero(R_FE, 0x1_0000);
    let f = fe();
    f.cursor = 19;
    f.opened = 1;
    f.play_order = 4;
    f.side = 0;
    f.difficulty = 1;
    f.mode = if g().at_menus != 0 { MODE_MENUS } else { MODE_LOADING };
    if g().at_menus == 0 {
        f.cursor = 20;
    }
    f.stage = ST_MM_BLANK;
    f.gfx_done = (g().at_menus != 0) as i32;
    crate::fe_skirm::load();
    crate::fe_end::load();
    crate::fe_camp::load();
    crate::fe_opt::load();
    crate::fe_mp::load();
    crate::fe_save::load(); #[cfg(feature = "mp")] crate::fe_net::load();
}

// ---------------------------------------------------------------------------------------------------------------------
// Sounds, the cursor, the palette.

pub unsafe fn play(name: &[u8]) {
    crate::request_named(name, -585);
}

pub unsafe fn set_cursor(c: i32) {
    fe().cursor = c;
}

/// True when the session has opened the frontend's options panel (4.D.3).
pub unsafe fn panel_opened() -> bool {
    fe().panel_seen != 0
}

/// A release of 4.A.2.1's table (clause 3): its frame shows the hourglass when a screen of the list has finished opening since the
/// previous release (or when it is the session's first); the fact is "no" after it.
pub unsafe fn release_cursor() {
    let f = fe();
    if f.opened != 0 {
        f.cursor = 20;
    }
    f.opened = 0;
}

/// A screen of 4.A.2.1's list has finished opening (clause 4): the frame shows `cursornormal`, and the fact is "yes".
pub unsafe fn opening_done() {
    let f = fe();
    f.cursor = 19;
    f.opened = 1;
}

/// The cursor line (4.A.2.1): the picture of the mode, at the pointer.
pub unsafe fn cursor_line() {
    let (x, y) = e::cursor_pos();
    let name: &[u8] = if fe().cursor == 20 { b"anims/cursors.gaf:cursorhourglass" } else { b"anims/cursors.gaf:cursornormal" };
    display::Cursor(cs(name), x, y);
}

/// Hook of the update (step 6): inside the top layer the cursor is the normal one.
pub unsafe fn hook_cursor(inside: bool) {
    if inside {
        fe().cursor = 19;
    }
}

/// Gives the palette (1024 bytes at `p`) to the host and keeps a copy.
#[inline(never)]
pub unsafe fn give_palette(p: usize) {
    let f = fe();
    copy(f.pal.as_ptr() as usize, p, 1024);
    f.pal_set = 1;
    display::Palette(f.pal.as_ptr() as i32);
}

/// The 1024 bytes of `palettes/PALETTE.PAL` are the palette of the screen.
#[inline(never)]
pub unsafe fn set_game_palette() {
    let m = tmp_mark();
    let buf = tmp_alloc(1024);
    zero(buf, 1024);
    if let Some((a, n)) = crate::fs::read_tmp(b"palettes/PALETTE.PAL") {
        copy(buf, a, n.min(1024));
    }
    give_palette(buf);
    tmp_release(m);
}

/// The blank: `clear screen 0 0 640 480 0` (4.A.1.1).
pub unsafe fn blank() {
    gui::target_screen();
    display::Clear(0);
}

// ---------------------------------------------------------------------------------------------------------------------
// PCX files and the picture cache (4.A.5).

/// Reads `bitmaps/<name>.PCX` into `dst` (width x height bytes at most `cap`) and its palette widened into `pal` (1024 bytes);
/// (width, height), or None when the file is missing or is not a PCX of the right header.
#[inline(never)]
pub unsafe fn pcx_read(path: &[u8], dst: usize, cap: usize, pal: usize) -> Option<(i32, i32)> {
    let m = tmp_mark();
    let r = pcx_read_inner(path, dst, cap, pal);
    tmp_release(m);
    r
}

#[inline(never)]
unsafe fn pcx_read_inner(path: &[u8], dst: usize, cap: usize, pal: usize) -> Option<(i32, i32)> {
    let (a, n) = crate::fs::read_tmp(path)?;
    if n < 128 || r8(a) != 10 || r8(a + 1) != 5 {
        return None;
    }
    let w = (r16(a + 8) as i32).wrapping_sub(r16(a + 4) as i32).wrapping_add(1);
    let h = (r16(a + 10) as i32).wrapping_sub(r16(a + 6) as i32).wrapping_add(1);
    if w <= 0 || h <= 0 || (w as u64) * (h as u64) > cap as u64 {
        return None;
    }
    let (w, h) = (w as usize, h as usize);
    // a truncated file leaves no stale bytes in the picture
    zero(dst, w * h);
    let mut p = a + 128;
    let end = a + n;
    for row in 0..h {
        let mut x = 0usize;
        while x < w && p < end {
            let b = r8(p) as usize;
            p += 1;
            if b & 0xc0 == 0xc0 {
                let run = b & 0x3f;
                let v = if p < end { r8(p) } else { 0 };
                p += 1;
                for _ in 0..run {
                    if x < w {
                        w8(dst + row * w + x, v);
                        x += 1;
                    }
                }
            } else {
                w8(dst + row * w + x, b as u32);
                x += 1;
            }
        }
    }
    if pal != 0 {
        zero(pal, 1024);
        if n >= 128 + 768 {
            for i in 0..256 {
                for k in 0..3 {
                    w8(pal + i * 4 + k, r8(end - 768 + i * 3 + k));
                }
            }
        }
    }
    Some((w as i32, h as i32))
}

#[inline(never)]
unsafe fn pic_target_name(name: &[u8]) -> Sb {
    let mut t = Sb::new();
    t.s(b"bitmaps\\").s(name).s(b".PCX");
    t
}

/// Frees the target of cache entry `i`.
unsafe fn pic_free(i: usize) {
    let f = fe();
    let t = pic_target_name(cstr_at(f.pc[i].name.as_ptr() as usize));
    display::TargetFree(t.ptr());
}

/// Frees every kept picture (4.A.5.1, step 4).
#[inline(never)]
pub unsafe fn pics_free_all() {
    let f = fe();
    for i in 0..f.pc_n as usize {
        pic_free(i);
    }
    f.pc_n = 0;
}

/// Moves cache entry `i` to the end of the first `n` (the entries move down one place): through the staging entry, not the stack.
#[inline(never)]
unsafe fn pc_to_end(i: usize, n: usize) {
    let f = fe();
    let sz = core::mem::size_of::<PicEnt>();
    let base = f.pc.as_mut_ptr() as usize;
    core::ptr::copy_nonoverlapping((base + i * sz) as *const u8, f.pc_stage.as_mut_ptr(), sz);
    core::ptr::copy((base + (i + 1) * sz) as *const u8, (base + i * sz) as *mut u8, (n - i - 1) * sz);
    core::ptr::copy_nonoverlapping(f.pc_stage.as_ptr(), (base + (n - 1) * sz) as *mut u8, sz);
}

/// A backdrop request (4.A.5.1, step 2): a kept name makes no item; any other is decoded `bitmaps/<name>.PCX` into a picture target
/// (`TargetCreate`, `Picture`, `Target`, `Pixels`). Returns the entry's index (its palette is `pc[i].pal`), None when the file is no PCX.
/// `keep_b`: the pixels are also kept as the sparks' picture B.
#[inline(never)]
pub unsafe fn pic_request(name: &[u8], keep_b: bool) -> Option<usize> {
    let f = fe();
    for i in 0..f.pc_n as usize {
        if cstr_at(f.pc[i].name.as_ptr() as usize) == name {
            // most recently requested: last
            pc_to_end(i, f.pc_n as usize);
            return Some(f.pc_n as usize - 1);
        }
    }
    let mut pth = Sb::new();
    pth.s(b"bitmaps/").s(name).s(b".PCX");
    let m = tmp_mark();
    let buf = tmp_alloc(PIX);
    let (w, h) = match pcx_read(pth.bytes(), buf, PIX, f.pal_stage.as_mut_ptr() as usize) {
        Some(v) => v,
        None => {
            tmp_release(m);
            return None;
        }
    };
    if f.pc_n as usize >= PIC_N {
        pic_free(0);
        pc_to_end(0, PIC_N);
        f.pc_n -= 1;
    }
    let tn = pic_target_name(name);
    display::TargetCreate(tn.ptr(), w, h);
    display::Picture(tn.ptr(), w, h, 0, 0, 0, buf as i32);
    display::Target(tn.ptr());
    display::Pixels(0, 0, tn.ptr());
    if keep_b {
        copy(B_ADDR, buf, (w * h) as usize);
    }
    let i = f.pc_n as usize;
    f.pc_n += 1;
    let n = name.len().min(47);
    f.pc[i].name = [0; 48];
    f.pc[i].name[..n].copy_from_slice(&name[..n]);
    f.pc[i].w = w;
    f.pc[i].h = h;
    f.pc[i].pal = f.pal_stage;
    tmp_release(m);
    Some(i)
}

/// The target name of a picture request's backdrop (`bitmaps\<name>.PCX`), set as the layer's backing picture.
#[inline(never)]
pub unsafe fn set_backdrop(l: &mut gui::Layer, name: &[u8]) {
    let t = pic_target_name(name);
    let n = t.n.min(47);
    l.backdrop = [0; 48];
    l.backdrop[..n].copy_from_slice(&t.bytes()[..n]);
    l.has_bd = 1;
}

/// A backing picture that the host loads from its file when the target is made (4.C.1, C-Q1): the target only, no `Pixels`.
#[inline(never)]
pub unsafe fn backing_target(l: &mut gui::Layer, file: &[u8]) {
    let mut t = Sb::new();
    t.s(b"bitmaps\\").s(file);
    display::TargetCreate(t.ptr(), 640, 480);
    let n = t.n.min(47);
    l.backdrop = [0; 48];
    l.backdrop[..n].copy_from_slice(&t.bytes()[..n]);
    l.has_bd = 1;
}

/// A layer takes over a backing picture whose target is still live (made by the layer it replaces): no `TargetCreate`.
pub unsafe fn backing_reuse(l: &mut gui::Layer, file: &[u8]) {
    let mut t = Sb::new();
    t.s(b"bitmaps\\").s(file);
    let n = t.n.min(47);
    l.backdrop = [0; 48];
    l.backdrop[..n].copy_from_slice(&t.bytes()[..n]);
    l.has_bd = 1;
}

/// Frees the target of a backing picture named `file` that no layer holds any more (a reuse that failed to find its new layer).
#[inline(never)]
pub unsafe fn free_backing_named(file: &[u8]) {
    let mut t = Sb::new();
    t.s(b"bitmaps\\").s(file);
    display::TargetFree(t.ptr());
}

#[inline(never)]
pub unsafe fn free_backing(l: &mut gui::Layer) {
    if l.has_bd != 0 {
        display::TargetFree(cs(cstr_at(l.backdrop.as_ptr() as usize)));
        l.has_bd = 0;
        l.backdrop = [0; 48];
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The frame (4.A.1).

/// The frame of the frontend (the view is null), after the frame's events (the load's frame: the minimap's items).
#[inline(never)]
pub unsafe fn frame() {
    let f = fe();
    match f.mode {
        MODE_MENUS => menus_frame(),
        MODE_LOADING => loading_frame(),
        MODE_END => crate::fe_end::frame(),
        _ => {}
    }
    if crate::cap::on() {
        crate::cap::end();
    }
    cursor_line();
}

/// True in the load's frame of a match the menus started (the frame after the Start frame).
pub unsafe fn load_frame_of_menus() -> bool {
    let f = fe();
    f.mode == MODE_LOADING && f.lstep == 1 && f.menus_match != 0
}

/// Called for every frame with a view: the frontend waits.
#[inline(never)]
pub unsafe fn match_frame() {
    let f = fe();
    // the frame of a leave has a view and is the menus' already (4.F.1)
    if g().left == 0 && (f.mode == MODE_LOADING || f.mode == MODE_MENUS) {
        f.mode = MODE_MATCH;
    }
}

/// The music's draws of a match the menus started (4.A.6.4), after everything the first frame with a view draws.
#[inline(never)]
pub unsafe fn first_view_draws() {
    let f = fe();
    if f.menus_match == 0 {
        return;
    }
    f.menus_match = 0;
    let n = match f.play_order {
        4 => 2,
        2 => 1,
        _ => 0,
    };
    for _ in 0..n {
        crate::draw();
    }
}

/// `Frame` returns 1 in the frame of the main menu's EXIT (4.A.1.6).
pub fn quitting() -> bool {
    unsafe { fe().quit != 0 }
}

#[inline(never)]
unsafe fn menus_frame() {
    let f = fe();
    match f.stage {
        ST_MM_BLANK => {
            blank();
            f.stage = ST_MM_FULL;
        }
        ST_MM_FULL => {
            crate::fe_main::mm_full();
            f.stage = ST_MM_PIC;
        }
        ST_MM_PIC => {
            crate::fe_main::mm_pic();
            f.stage = ST_RUN;
            // a box the opening asked for (4.F.1, "Where the checks sit in the opening") opens before the frame's update: the update is
            // the box's, and the main menu has no second redraw and no step of its sparks in this frame
            crate::fe_msg::flush();
            body();
        }
        ST_SINGLE_PIC => {
            crate::fe_main::single_pic();
            f.stage = ST_RUN;
            body();
        }
        ST_SK_FULL => {
            crate::fe_skirm::sk_full();
            if f.stage == ST_SK_FULL {
                f.stage = ST_RUN;
            }
            body();
        }
        ST_RUN => body(),
        st => { #[cfg(feature = "mp")] if crate::fe_net::stage(st) { return; }
            let _ = crate::fe_camp::stage(st) || crate::fe_opt::stage(st) || crate::fe_mp::stage(st) || crate::fe_save::stage(st);
        }
    }
}

/// A screen whose layer file did not open leaves no layer: the menus go back to the main menu rather than stay blank with no exit
/// (the files of a screen are the game's own; no rule of the spec covers their absence).
pub unsafe fn recover_if_empty() {
    if gui::count() == 0 && fe().mode == MODE_MENUS {
        fe().stage = ST_MM_BLANK;
    }
}

/// A frame of the top layer: the layers' copy to `screen`, one update with its second take, and what the handler asked for.
#[inline(never)]
pub unsafe fn body() {
    if gui::count() == 0 {
        return;
    }
    gui::blit_layers_dirty();
    update_once();
    after_update();
}

/// One update with the second take (4.A.1.2).
#[inline(never)]
pub unsafe fn update_once() -> crate::gui_in::Out {
    let ww = gui::w();
    let k0 = ui::mq_head_kind();
    ww.fe = 1;
    let out = ui::fe_update::<false>(menu_tick(g().frame));
    ww.fe = 0;
    ui::fe_second_take(k0);
    out
}

/// The actions that the handlers of the update asked for run after it, in the frame of the update (4.A.1.1).
#[inline(never)]
pub unsafe fn after_update() {
    let f = fe();
    let p = f.pend;
    f.pend = P_NONE;
    match p {
        P_OPEN_SINGLE => crate::fe_main::single_open(),
        P_OPEN_SKIRMISH => crate::fe_skirm::sk_open(),
        P_START => crate::fe_skirm::start_frame(),
        P_OPEN_MAIN => open_main_menu(),
        P_EXIT => {
            blank();
            f.quit = 1;
        }
        P_OPEN_SELECTOR => crate::fe_skirm::selector_open(),
        P_OPEN_NEWGAME => crate::fe_camp::open_newgame(),
        p => { #[cfg(feature = "mp")] if crate::fe_net::pend(p) { crate::fe_msg::flush(); return; }
            let _ = crate::fe_camp::pend(p) || crate::fe_opt::pend(p) || crate::fe_mp::pend(p) || crate::fe_save::pend(p);
        }
    }
    crate::fe_msg::flush();
}

/// The leave of the match (4.F.1, "Leaving a match early"), in the frame of the exit question's Yes after its layers closed: the
/// removal's sounds, the mission lost in a campaign match, `LeaveMatch`, and the menus' state with the main menu's opening to come
/// (the frame's blank is `draw_stage`'s; the frames after it are the opening's, 4.A.3.1, with the colour table the battle left).
#[inline(never)]
pub unsafe fn leave() {
    let f = fe();
    crate::request_file_named(b"xplomed2", -585);
    play(b"MessageArrived");
    play(b"MessageArrived");
    let view = g().view;
    if view != 0 && r8(view + crate::view::V_GAME_TYPE) == 1 {
        crate::fe_camp::take_mission();
        crate::fe_camp::mission_result(false);
    }
    f.gfx_pending = (f.gfx_done == 0) as i32;
    interface::LeaveMatch();
    crate::d::match_end();
    g().left = 1;
    f.mode = MODE_MENUS;
    f.stage = ST_MM_BLANK;
    f.first_menu = 1;
    f.opened = 0;
    f.cursor = 19;
}

/// The main menu opens again (4.A.3.6): the frame ends with a blank and the layers' opening follows in the next frames.
#[inline(never)]
pub unsafe fn open_main_menu() {
    let f = fe();
    // the main menu's opening is not the finish of a screen of 4.A.2.1's list: the fact is "no" (Unrecorded)
    f.opened = 0;
    f.mode = MODE_MENUS;
    f.stage = ST_MM_FULL;
    blank();
}

/// The line height of the display's current FNT font.
pub unsafe fn fnt_height() -> i32 {
    let nm: &[u8] = if fe().fnt == 1 { b"console" } else { b"comix" };
    crate::fnt::open(nm).map(|f| f.height).unwrap_or(14)
}

/// One update with no second take (a message box's opening, the second update of an end state).
#[inline(never)]
pub unsafe fn update_plain<const BOX: bool>() {
    let ww = gui::w();
    ww.fe = 1;
    ui::fe_update::<BOX>(menu_tick(g().frame));
    ww.fe = 0;
}

/// The kit's hook for an untaken key (interface spec 4.3.10): it enters the layer's record, then the layer's text rule runs, before
/// the gadgets see the key.
#[inline(never)]
pub unsafe fn hook_keys(lidx: usize) {
    let l = gui::layer(lidx);
    if l.owner != gui::LK_FE {
        return;
    }
    let k = gui::w().left_key;
    if k >= 0 {
        key_record(k as u32);
        if l.is(b"SINGLE.GUI") {
            crate::fe_main::single_keys(l);
        } else if l.is(b"SKIRMISH.GUI") {
            crate::fe_skirm::sk_keys(l);
        }
    }
}

/// The kit's hook before a selected gadget is handled (4.3.13, step 9).
#[inline(never)]
pub unsafe fn hook_before_select(lidx: usize) {
    let l = gui::layer(lidx);
    if l.owner != gui::LK_FE {
        return;
    }
    if l.is(b"MAINMENU.GUI") {
        crate::fe_main::sparks_step(l);
    }
    crate::fe_camp::hook_select(l);
    crate::fe_opt::hook_select(l);
    crate::fe_mp::hook_select(l);
    crate::fe_save::hook_select(l);
}

/// A slider's knob moved on a layer of the frontend.
#[inline(never)]
pub unsafe fn slider_changed(l: &mut gui::Layer, gi: usize) {
    crate::fe_camp::slider_changed(l, gi);
    crate::fe_opt::slider_changed(l, gi);
    crate::fe_mp::slider_changed(l, gi);
    crate::fe_save::slider_changed(l, gi);
}

/// The kit's hook after a click changed a list's selection (4.3.9).
#[inline(never)]
pub unsafe fn hook_list_changed(l: &mut gui::Layer, gi: usize) {
    if l.owner == gui::LK_FE {
        crate::fe_skirm::list_changed(l, gi);
        crate::fe_camp::list_changed(l, gi);
        crate::fe_opt::list_changed(l, gi);
        crate::fe_mp::list_changed(l, gi);
        crate::fe_save::list_changed(l, gi);
    }
}

/// A new gadget at the end of the layer's list: zeroed, active, taken as laid out.
/// None when the layer holds as many gadgets as the kit's block does: the caller leaves that gadget out.
#[inline(never)]
pub unsafe fn new_gadget(l: &mut gui::Layer) -> Option<usize> {
    let i = l.ngad as usize;
    if i >= gui::MAX_GAD {
        return None;
    }
    l.ngad += 1;
    let g = gui::gad(l, i);
    *g = core::mem::zeroed();
    g.laid = 1;
    g.active = 1;
    Some(i)
}

/// Copies `s` into `dst` as a NUL-ended string (cut to fit).
#[inline(never)]
pub fn strcopy(dst: &mut [u8], s: &[u8]) {
    let n = s.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&s[..n]);
    for b in dst[n..].iter_mut() {
        *b = 0;
    }
}

/// A key the layer's commands did not take enters the layer's record of the last 15 (4.B.2.6, 4.C.3), in upper case; a key that is
/// not a byte enters as 0.
#[inline(never)]
unsafe fn key_record(k: u32) {
    if let Some(l) = gui::top() {
        let r = &mut l.keyrec;
        for i in 0..14 {
            r[i] = r[i + 1];
        }
        r[14] = if k < 256 { lc_up(k as u8) } else { 0 };
        r[15] = 0;
    }
}

#[inline(never)]
fn lc_up(c: u8) -> u8 {
    if c.wrapping_sub(b'a') < 26 {
        c - 32
    } else {
        c
    }
}

/// Empties the record of the top layer.
#[inline(never)]
pub unsafe fn key_clear() {
    if let Some(l) = gui::top() {
        l.keyrec = [0; 16];
    }
}

/// The record's end: whether the last `s.len()` keys of the top layer are `s`.
#[inline(never)]
pub unsafe fn key_ends(s: &[u8]) -> bool {
    let n = s.len();
    match gui::top() {
        Some(l) => n <= 15 && l.keyrec[15 - n..15] == *s,
        None => false,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The dispatch of the selected gadgets and the close of a layer.

#[inline(never)]
pub unsafe fn selected(l: &mut gui::Layer, gi: usize, btn: i32) -> bool { #[cfg(feature = "mp")] if let Some(r) = crate::fe_net::selected(l, gi) { return r; }
    if l.is(b"MAINMENU.GUI") {
        crate::fe_main::mm_selected(l, gi)
    } else if l.is(b"SINGLE.GUI") {
        crate::fe_main::single_selected(l, gi)
    } else if l.is(b"SKIRMISH.GUI") {
        crate::fe_skirm::sk_selected(l, gi, btn)
    } else if l.is(b"SELMAP.GUI") && !crate::fe_save::mp_selector() {
        crate::fe_skirm::sel_selected(l, gi)
    } else if l.is(b"ENDMSN.GUI") {
        crate::fe_end::end_selected(l, gi)
    } else if let Some(r) = crate::fe_camp::selected(l, gi, btn)
        .or_else(|| crate::fe_opt::selected(l, gi, btn))
        .or_else(|| crate::fe_mp::selected(l, gi, btn))
        .or_else(|| crate::fe_save::selected(l, gi, btn))
    {
        r
    } else {
        gui::w().hot = -1;
        true
    }
}

/// The owner's close rule (4.3.4), before the kit frees the targets.
#[inline(never)]
pub unsafe fn on_close(l: &mut gui::Layer) { #[cfg(feature = "mp")] if crate::fe_net::on_close(l) { return; }
    if l.is(b"MAINMENU.GUI") {
        crate::fe_main::mm_close();
    } else if l.is(b"SKIRMISH.GUI") {
        free_backing(l);
    } else if l.is(b"SELMAP.GUI") && !crate::fe_save::mp_selector() {
        crate::fe_skirm::sel_close(l);
    } else if l.is(b"ENDMSN.GUI") {
        crate::fe_end::end_close(l);
    } else {
        let _ = crate::fe_camp::on_close(l) || crate::fe_opt::on_close(l) || crate::fe_mp::on_close(l) || crate::fe_save::on_close(l);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The loading frames (4.A.6).

#[inline(never)]
unsafe fn loading_frame() {
    let f = fe();
    match f.lstep {
        0 => {
            // the frame of a session that starts in a match: the blank
            blank();
            f.lstep = 1;
        }
        1 => {
            load_frame();
            f.lstep = 2;
        }
        _ => {
            light_bars();
            f.lstep = 3;
        }
    }
}

/// The match starts loading (a session that starts in a match, or the menus' `StartMatch`): the frames that follow are its loading.
#[inline(never)]
pub unsafe fn begin_loading(from_menus: bool) {
    let f = fe();
    f.mode = MODE_LOADING;
    f.lstep = if from_menus { 1 } else { 0 };
    f.bd_done = 0;
    f.menus_match = from_menus as i32;
}

/// `loadgame2bg` through the picture cache, with no blank, palette or backdrop (4.A.6.2, item 2). Called once in the load's frame,
/// between the first and the other minimap items.
#[inline(never)]
pub unsafe fn load_backdrop() {
    let f = fe();
    if f.mode != MODE_LOADING || f.lstep != 1 || f.bd_done != 0 {
        return;
    }
    f.bd_done = 1;
    pic_request(b"loadgame2bg", false);
}

/// The load's frame (4.A.6.2): the minimap items are made by the radar part; here the backdrop, the side's layout layer and the blank.
#[inline(never)]
unsafe fn load_frame() {
    let f = fe();
    if f.menus_match != 0 {
        crate::match_load_menus();
    }
    load_backdrop();
    // the side's layout layer (the kit makes it, 4.4.2), its pixels as the full draw leaves them
    let mut nb = Sb::new();
    nb.s(crate::side::prefix_of(0)).s(b"MAIN2.GUI");
    let ok = gui::open_main(nb.bytes());
    ui::u().main_open = 1;
    if ok {
        if let Some(l) = gui::top() {
            main_layer_pixels(l);
            if f.menus_match != 0 {
                // the update of this frame redraws the new top layer once (the changed flag is set)
                gui::redraw(l, true, false);
                gui::w().changed = 0;
            }
        }
    }
    blank();
}

/// The layer's target as its full draw leaves it: the pixels of frame 0 of its `panel` entry over a target of zeros.
#[inline(never)]
unsafe fn main_layer_pixels(l: &mut gui::Layer) {
    let (w, h) = (l.w as usize, l.h as usize);
    let m = tmp_mark();
    let buf = tmp_alloc(w * h);
    zero(buf, w * h);
    if l.bg_src != 0 {
        if let Some(fr) = l.bg_ent.frame(&l.bg_gaf, 0) {
            if fr.0 as usize == w && fr.1 as usize == h {
                l.bg_ent.decode(&l.bg_gaf, 0, buf);
            }
        }
    }
    display::Target(gui::tname(l));
    display::Picture(gui::tname(l), w as i32, h as i32, 0, 0, 0, buf as i32);
    display::Pixels(0, 0, gui::tname(l));
    tmp_release(m);
}

/// The third loading frame: the kept pictures are freed, then the light bars (interface spec 4.5).
#[inline(never)]
unsafe fn light_bars() {
    pics_free_all();
    // the first frame that holds the size of the match (interface spec 4.11, "The first frames")
    let (w, h) = crate::fe_opt::display_size();
    crate::screen::set(w, h);
    blank();
    let m = tmp_mark();
    let side = g().side.max(0);
    if let Some(sd) = crate::tdf::load_tmp(b"gamedata/sidedata.tdf") {
        let mut nb = Sb::new();
        nb.s(b"SIDE").i(side);
        let sec = sd.sec(0, nb.bytes());
        if sec != 0 {
            let ig = sd.get(sec, b"intgaf").unwrap_or(b"");
            let mut p = Sb::new();
            p.s(b"anims/").lower(ig).s(b".gaf");
            if let Some(gf) = Gaf::open(p.bytes()) {
                let h = crate::screen::h();
                let bars: [(&[u8], i32, i32); 2] = [(b"PANELTOP", 129, 0), (b"PANELBOT", 129, h - 32)];
                // the side panel's picture is drawn once, at every size (interface 4.11, "The first frames")
                let sides = core::iter::once((&b"PANELSIDE"[..], 0, 0));
                for (nm, x, y) in bars.into_iter().chain(sides) {
                    if let Some(en) = gf.entry(nm) {
                        if let Some(fr) = en.frame(&gf, 0) {
                            let mut sn = Sb::new();
                            sn.s(p.bytes()).c(b':').s(en.name()).s(b":0");
                            display::Sprite(sn.ptr(), x + fr.2, y + fr.3);
                        }
                    }
                }
            }
        }
    }
    tmp_release(m);
}

// ---------------------------------------------------------------------------------------------------------------------
// The start of a match from the menus: the `PresentationMatch` record is the screens' (fe_skirm.rs).

/// Calls `StartMatch` with the record at `rec`; the result is not examined (4.A.6.1).
pub unsafe fn start_match(rec: usize) {
    crate::fe_opt::keep_record(rec);
    crate::ui::unpause_for_match();
    interface::StartMatch(rec as i32);
    // the menus' state of a leave ends at this call (4.F.1)
    g().left = 0;
}

