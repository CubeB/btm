//! The main menu with its sparks (frontend spec 4.A.3, 4.A.4) and the single player menu (4.B.2).

use crate::fe::*;
use crate::gui::{self, gad, Layer};
use crate::mem::*;

#[repr(C)]
#[derive(Clone, Copy)]
struct Spark {
    x: i16,
    y: i16,
    active: u8,
    dx: i8,
    dy: i8,
    life: u8,
    fuel: u8,
}

#[repr(C)]
struct Mm {
    sparks: [Spark; 100],
    /// 1 when B (the decoded `FrontendX`) is in the frontend's region.
    b_valid: i32,
}

#[inline(always)]
unsafe fn mm() -> &'static mut Mm {
    &mut *((R_FE + 0xC_0000) as *mut Mm)
}

// ---------------------------------------------------------------------------------------------------------------------
// The opening (4.A.3.1): the full draw with the all-zero colour table, then the backdrop, the first redraw and the label.

#[inline(never)]
pub unsafe fn mm_full() {
    let f = fe();
    let ww = gui::w();
    if f.first_menu == 0 {
        gui::ctab_zero();
    }
    ww.key_commands = 1;
    gui::open(b"MAINMENU.GUI", gui::M_NOBG, gui::LK_FE);
    if let Some(l) = gui::top() {
        l.kbmode = 1;
    }
    mm().sparks = [Spark { x: 0, y: 0, active: 0, dx: 0, dy: 0, life: 0, fuel: 0 }; 100];
    blank();
}

#[inline(never)]
pub unsafe fn mm_pic() {
    let f = fe();
    let ww = gui::w();
    let mut pic = false;
    if let Some(i) = pic_request(b"FrontendX", true) {
        pic = true;
        mm().b_valid = 1;
        let pal = f.pc[i].pal.as_ptr() as usize;
        give_palette(pal);
        gui::make_ctab_with(pal);
        f.first_menu = 1;
    }
    ww.key_commands = 1;
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    l.kbmode = 1;
    // a picture that could not be made has no target to blit from (interface spec, "What the host refuses")
    if pic {
        set_backdrop(l, b"FrontendX");
        copy(D_ADDR, B_ADDR, PIX);
    }
    gui::redraw(l, true, false);
    // the version label becomes active after the first redraw: its text is the module's own constant, its x from the width of the
    // text in the large font (4.A.3.1, A-Q7)
    if let Some(i) = gui::find_exact(l, b"DebugString") {
        gui::set_text(l, i, b"v3.1", false);
        let wd = gui::font(false).map(|f| f.width(b"v3.1")).unwrap_or(0);
        let g = gad(l, i);
        g.x = 320 - wd / 2;
        g.active = 1;
    }
    key_clear();
    crate::request_loop_named(b"BGM", -585);
    crate::music::menu_opened();
    check_graphics();
    check_version();
}

/// The check of the platform's graphics runtime (4.F.1, "Which run asks"): a run that starts in a match asks at its first opening of the
/// main menu when a leave led to it, and a 1 opens the DirectX warning. A run that starts at the menus never asks.
#[inline(never)]
unsafe fn check_graphics() {
    let f = fe();
    let ask = f.gfx_pending != 0;
    f.gfx_pending = 0;
    f.gfx_done = 1;
    if ask && crate::interface::GraphicsRuntimeTooOld() == 1 {
        crate::fe_msg::open(
            crate::text!("Warning! The currently installed version of Microsoft\nDirectX may not function properly with Total Annihilation.\nPlease install the version of DirectX included on the\nTotal Annihilation setup CD."),
            200,
            true,
            true,
        );
    }
}

/// The check of the game data's version (4.A.3.1), made once at the first opening: a message box when `gamedata/version.tdf` does not
/// give `v3.0` as `GPFVersion` of its section `Version`. (Unrecorded: the stock data gives it.)
#[inline(never)]
unsafe fn check_version() {
    let f = fe();
    if f.version_checked != 0 {
        return;
    }
    f.version_checked = 1;
    let m = tmp_mark();
    let mut ok = false;
    if let Some(t) = crate::tdf::load_tmp(b"gamedata/version.tdf") {
        let s = t.sec(0, b"Version");
        if s != 0 {
            if let Some(v) = t.get(s, b"GPFVersion") {
                ok = eq_ci(v, b"v3.0");
            }
        }
    }
    tmp_release(m);
    if !ok {
        crate::fe_msg::open(
            crate::text!("Warning!  Your copy of Revision.GPF is the wrong version for this executable.  You may experience some problems if you continue playing.  Please download the latest version of the TA patch from www.cavedog.com and reinstall the patch."),
            480,
            true,
            true,
        );
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The sparks (4.A.4).

#[inline(never)]
pub unsafe fn sparks_step(l: &mut Layer) {
    if l.has_bd == 0 || mm().b_valid == 0 {
        return;
    }
    let m = mm();
    // D is the backdrop with what is drawn over it since the redraw; the stored run meets nothing but the marks of this step
    copy(D_ADDR, B_ADDR, PIX);
    for i in 0..100 {
        let mut s = m.sparks[i];
        if s.active != 0 {
            let p = (s.x as i32 + 640 * s.y as i32) as usize;
            if p < PIX {
                w8(D_ADDR + p, r8(B_ADDR + p));
            }
            s.y = s.y.wrapping_add(s.dy as i16);
            s.x = s.x.wrapping_add(s.dx as i16);
            if s.x < 0 || s.x >= 640 || s.y >= 480 || s.y < 0 || s.life == 0 {
                s.active = 0;
            } else {
                s.life -= 1;
                let p = (s.x as i32 + 640 * s.y as i32) as usize;
                if r8(D_ADDR + p) & 15 < 13 {
                    s.active = 0;
                } else {
                    w8(D_ADDR + p, 0xaa);
                    if s.fuel == 0 && s.dy != 0 {
                        s.dy = 0;
                        s.dx = if s.x & 1 != 0 { -3 } else { 3 };
                        s.fuel = ((crate::draw() & 15) + 1) as u8;
                    } else if s.fuel == 0 {
                        s.dy = if s.y & 1 != 0 { 3 } else { -3 };
                        s.dx = 0;
                        s.fuel = ((crate::draw() & 15) + 1) as u8;
                    } else {
                        s.fuel -= 1;
                    }
                }
            }
        } else {
            s.x = (crate::draw() % 640) as i16;
            s.y = (crate::draw() % 220) as i16;
            let p = (s.x as i32 + 640 * s.y as i32) as usize;
            if r8(D_ADDR + p) & 15 > 12 {
                s.active = 1;
                s.life = ((crate::draw() + 1) % 256) as u8;
                s.fuel = ((crate::draw() & 31) + 1) as u8;
                if s.life & 1 != 0 {
                    s.dy = if s.y & 1 != 0 { -3 } else { 3 };
                    s.dx = 0;
                } else {
                    s.dx = if s.x & 1 != 0 { -3 } else { 3 };
                    s.dy = 0;
                }
            }
        }
        m.sparks[i] = s;
    }
    l.dirty = 1;
}

// ---------------------------------------------------------------------------------------------------------------------
// The handlers (4.A.3.4).

#[inline(never)]
#[cfg_attr(feature = "mp", allow(unreachable_code))] pub unsafe fn mm_selected(l: &mut Layer, gi: usize) -> bool {
    let f = fe();
    let n = gad(l, gi).name();
    if n == b"SINGLE" {
        play(b"BIGBUTTON");
        crate::fe::release_cursor();
        f.pend = P_OPEN_SINGLE;
        false
    } else if n == b"MULTI" { #[cfg(feature = "mp")] return crate::fe_net::multi_clicked();
        play(b"BIGBUTTON");
        set_cursor(20);
        if crate::fs::exists(b"maps/multiplay.tdf") {
            f.pend = P_OTHER;
            f.stage = ST_NONE;
            crate::fe_mp::open_from_main();
            false
        } else {
            crate::fe_msg::open(b"Please insert the Multiplayer CD (Disc 1) and try again", 200, true, true);
            gui::w().hot = -1;
            true
        }
    } else if n == b"INTRO" || n == b"Credits" {
        play(b"SMLBUTTON");
        // the module has no video call and no input for the window mode: the windowed host's rule (4.A.3.4)
        crate::fe_msg::open(b"Debug:  You must be in full-screen mode to play a movie.", 200, true, true);
        gui::w().hot = -1;
        true
    } else if n == b"EXIT" {
        play(b"EXIT");
        set_cursor(20);
        f.pend = P_EXIT;
        false
    } else {
        gui::w().hot = -1;
        true
    }
}

pub unsafe fn mm_close() {
    mm().sparks = [Spark { x: 0, y: 0, active: 0, dx: 0, dy: 0, life: 0, fuel: 0 }; 100];
}

// ---------------------------------------------------------------------------------------------------------------------
// The single player menu (4.B.2).

#[inline(never)]
pub unsafe fn single_open() {
    let ww = gui::w();
    ww.key_commands = 1;
    gui::open(b"SINGLE.GUI", 0, gui::LK_FE);
    if let Some(l) = gui::top() {
        l.kbmode = 1;
        if fe().any_mission != 0 {
            if let Some(i) = gui::find_exact(l, b"AnyMsn") {
                gui::set_active(l, i, true);
            }
        }
    }
    key_clear();
    blank();
    fe().stage = ST_SINGLE_PIC;
    recover_if_empty();
}

#[inline(never)]
pub unsafe fn single_pic() {
    if pic_request(b"singlebg", false).is_none() {
        return;
    }
    if let Some(l) = gui::top() {
        set_backdrop(l, b"singlebg");
        gui::redraw(l, true, false);
    }
    crate::fe::opening_done();
}

#[inline(never)]
pub unsafe fn single_selected(l: &mut Layer, gi: usize) -> bool {
    let f = fe();
    let n = gad(l, gi).name();
    if n == b"NewCamp" || n == b"AnyMsn" {
        play(b"BigButton");
        crate::fe::release_cursor();
        f.pend = P_OPEN_NEWGAME;
        false
    } else if n == b"LoadGame" {
        play(b"BigButton");
        set_cursor(20);
        crate::fe_save::open_load();
        gui::w().hot = -1;
        true
    } else if n == b"Skirmish" {
        play(b"skirmish");
        crate::fe::release_cursor();
        f.pend = P_OPEN_SKIRMISH;
        false
    } else if n == b"Options" {
        play(b"options");
        crate::fe::release_cursor();
        crate::fe_opt::open_panel();
        gui::w().hot = -1;
        true
    } else if n == b"PrevMenu" {
        play(b"Previous");
        set_cursor(20);
        f.pend = P_OPEN_MAIN;
        false
    } else {
        gui::w().hot = -1;
        true
    }
}

/// The text rule of the layer (4.B.2.6): the last seven untaken keys `DRDEATH` toggle the any-mission flag.
#[inline(never)]
pub unsafe fn single_keys(l: &mut Layer) {
    if key_ends(b"DRDEATH") {
        let f = fe();
        if f.any_mission == 0 {
            f.any_mission = 1;
        } else {
            f.any_mission = 0;
        }
        if let Some(i) = gui::find_exact(l, b"AnyMsn") {
            gui::set_active(l, i, f.any_mission != 0);
        }
        gui::w().changed = 1;
    }
}
