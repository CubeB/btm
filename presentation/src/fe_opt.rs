//! The options screens and dialogs of the frontend (frontend spec 4.D): the option values and their backup (4.D.2), the options panel
//! of a frontend with no match loaded and its pages (4.D.3 to 4.D.6), and the dialogs the in-game options menu opens (4.D.7 to 4.D.10:
//! help, mission briefing, game settings, restart). The panel in a match is `dlg.rs`'s (interface spec 4.8.3); the dialogs' openers
//! here (`open_help`, `open_briefing`, `open_settings`, `open_restart`) are called by `dlg.rs` (notes/needs_fe_opt.md).
//!
//! Every text is written with `text!` (FRONTEND.md: a `b"..."` of more than 3 bytes is data and the window is small).

use crate::fe::{self, fe, new_gadget, P_OPT, ST_OPT, ST_RUN};
use crate::gui::{self, gad, Gadget, Layer, K_LABEL, LK_FE, M_DIM, M_MERGE, M_NOBG, M_VIEWCENTRED};
use crate::mem::*;
use crate::text;
use crate::{a, a_msg, display, dlg, interface, ui};

/// The state's place in the frontend region (FRONTEND.md, "The memory").
const BASE: usize = R_FE + 0x14_0000;
/// The frame that follows the blank of the opening (4.D.3, steps 2 to 7).
const ST_OPEN: i32 = ST_OPT;
/// The frame that follows a selection of the panel: the button's sound and effect (4.D.3, "The panel's buttons").
const ST_ACT: i32 = ST_OPT + 1;
/// The opening's blank (4.D.3, step 1), asked by the handler of the `Options` button.
const P_OPEN: i32 = P_OPT;
/// A panel button selected while a page is open: the page closes, then the panel's rule applies (4.D.3).
const P_PRESS: i32 = P_OPT + 1;
/// A page's `UNDO` (4.D.6) and its `RESTORE`: the page handles the selection in the frame of the release.
const P_UNDO: i32 = P_OPT + 2;
const P_RESTORE: i32 = P_OPT + 3;

// The kinds of layer of this chapter.
const K_PANEL: i32 = 1;
const K_SPEED: i32 = 2;
const K_SOUND: i32 = 3;
const K_MUSIC: i32 = 4;
const K_VISUAL: i32 = 5;
const K_HELP: i32 = 10;
const K_BRIEF: i32 = 11;
const K_SETT: i32 = 12;
const K_RESTART: i32 = 13;

/// The display sizes of the windowed host (4.D.5, "The screen size").
const SIZES: [(i32, i32); 3] = [(640, 480), (800, 600), (1024, 768)];
/// The colours of the briefing text (4.B.7.2): side 0 body, green, yellow, red; side 1 the same.
const BRIEF_COLORS: [u8; 8] = [53, 51, 64, 208, 117, 86, 82, 212];
/// The room of the briefing's text and of its wrapped copy.
const TXT_CAP: usize = 16000;
const WRAP_CAP: usize = 32768;

/// A blink word of the briefing text (4.B.7.3): text, place, two colours, two periods, phase and the next toggle.
#[repr(C)]
#[derive(Clone, Copy)]
struct Blink {
    text: [u8; 128],
    x: i32,
    y: i32,
    ca: i32,
    cb: i32,
    pa: f32,
    pb: f32,
    phase: i32,
    next: f32,
}

/// The backup (4.D.2): every option of the table but the selected track.
#[repr(C)]
#[derive(Clone, Copy)]
struct Backup {
    itype: i32,
    lines: i32,
    scroll: i32,
    ss: i32,
    speed: i32,
    effects: i32,
    mode: i32,
    speech: i32,
    ack: i32,
    build: i32,
    uc: i32,
    uct: i32,
    mvol: i32,
    cd: i32,
    order: i32,
    locked: i32,
    gamma: i32,
    aa: i32,
    shading: i32,
    shadows: i32,
    ushadows: i32,
    fshadows: i32,
    fog: i32,
    w: i32,
    h: i32,
    cat: [u8; 104],
}

#[repr(C)]
pub struct S {
    /// The options of 4.D.2 that no other part keeps: the selected track, the display size.
    sel_track: i32,
    disp_w: i32,
    disp_h: i32,
    bk: Backup,
    /// The panel's stack state (State, "the panel's stack state"): the panel is open, the page open (0 none, else its kind), the two
    /// targets made at the opening are live.
    open: i32,
    page: i32,
    targets: i32,
    /// The name of the panel gadget whose effect the next frame makes (NUL ended).
    act: [u8; 20],
    /// 1 while a page's `UNDO` or `RESTORE` closes it and opens it again: the page's backing picture stays live and the reopened page takes it
    /// over (the stored lists name it `bitmaps\optmusic4x.PCX` again, not `...#2`: 4.D.6, frames 199 and 215).
    keep_bd: i32,
    /// The help dialog: the file's gadget count, the page.
    help_base: i32,
    /// The briefing dialog: the file's gadget count, the page, the side whose font it uses, the lines of a page, whether there is a text.
    br_base: i32,
    br_page: i32,
    br_side: i32,
    br_text: i32,
    br_wrap_n: i32,
    /// A copy of a match record that another chapter handed over (`keep_record`).
    kept: i32,
    rec: [u8; 320],
    blink_n: i32,
    blink: [Blink; 15],
    txt: [u8; TXT_CAP + 8],
    wrap: [u8; WRAP_CAP + 8],
}

const _: () = assert!(core::mem::size_of::<S>() <= 0x4_0000);

#[inline(always)]
unsafe fn s() -> &'static mut S {
    &mut *(BASE as *mut S)
}

/// A slice of `x` from `a` to `b` with no check: the callers keep a <= b <= x.len(). (No indexing or slicing of a checked kind in this file:
/// every one makes a record of its place in the data window.)
#[inline(always)]
unsafe fn sl(x: &[u8], a: usize, b: usize) -> &[u8] {
    core::slice::from_raw_parts(x.as_ptr().add(a), b - a)
}

/// Copies `n` bytes of `src` to `dst`.
#[inline(always)]
unsafe fn cp(dst: *mut u8, src: &[u8], n: usize) {
    copy(dst as usize, src.as_ptr() as usize, n)
}

/// `Load`: the option values take their first values (4.D.2): the values other parts keep are the first values of those parts
/// (`dlg::load`, `a::load`, `ui::load`, `lib.rs`), the game speed is 10.
#[inline(never)]
pub unsafe fn load() {
    zero(BASE, core::mem::size_of::<S>());
    let t = s();
    let gg = g();
    (t.disp_w, t.disp_h) = (gg.width, gg.height);
    // the loading screens and the menus are 640 by 480 whatever the match's size (interface spec 4.11)
    (gg.width, gg.height) = (crate::screen::MENU_W, crate::screen::MENU_H);
    (gg.scr_w, gg.scr_h) = (crate::screen::MENU_W, crate::screen::MENU_H);
    // the game speed option: 10 at the start of a menus session (4.D.2)
    a::st().speed_held = 10;
}

/// Another chapter that starts a match (the campaign's) hands over its `PresentationMatch` record, which the settings, briefing and
/// restart dialogs read (State, "the match record"). The skirmish's record is read from `fe_skirm::sk().rec`.
pub unsafe fn keep_record(rec: usize) {
    let t = s();
    copy(t.rec.as_mut_ptr() as usize, rec, 320);
    t.kept = 1;
}

// ---------------------------------------------------------------------------------------------------------------------
// The option values and their backup (4.D.2).

#[inline(never)]
unsafe fn take_backup() {
    let t = s();
    let d = dlg::d();
    let st = a::st();
    t.bk = Backup {
        itype: ui::u().itype,
        lines: st.text_lines,
        scroll: st.text_scroll,
        ss: d.scroll_speed,
        speed: st.speed_held,
        effects: crate::OPT_EFFECTS,
        mode: crate::OPT_MODE,
        speech: crate::OPT_SPEECH,
        ack: d.ack_fx,
        build: d.build_fx,
        uc: crate::OPT_CHAT,
        uct: crate::OPT_TEXT,
        mvol: d.music_vol,
        cd: d.cd_music,
        order: d.play_order,
        locked: d.locked_track,
        gamma: d.gamma,
        aa: d.antialias,
        shading: d.shading,
        shadows: crate::pic::shadows_on() as i32,
        ushadows: crate::pic::tshadows_on() as i32,
        fshadows: crate::b::feature_shadows() as i32,
        fog: crate::b::dither() as i32,
        w: t.disp_w,
        h: t.disp_h,
        cat: d.cat,
    };
}

/// The visual options that live in the battle's state are set from the values given.
unsafe fn set_shadow_options(shadows: i32, unit: i32, feature: i32) {
    crate::pic::set_shadows(shadows != 0);
    crate::pic::set_tshadows(unit != 0);
    crate::b::set_feature_shadows(feature != 0);
}

/// The play order option (the in-game panel's and the frontend's: one value, 4.D.2).
unsafe fn set_play_order(v: i32) {
    dlg::d().play_order = v;
}

/// The speed values of Cancel and of the speed page's `UNDO` (4.D.6): text scroll, game speed, scroll speed, interface type, unit chat
/// level, unit chat text level, message lines := backup.
#[inline(never)]
unsafe fn undo_speed() {
    let t = s();
    let st = a::st();
    st.text_scroll = t.bk.scroll;
    st.speed_held = t.bk.speed;
    dlg::d().scroll_speed = t.bk.ss;
    ui::u().itype = t.bk.itype;
    crate::OPT_CHAT = t.bk.uc;
    crate::OPT_TEXT = t.bk.uct;
    st.text_lines = t.bk.lines;
}

/// 4.D.6, speed page `RESTORE`.
#[inline(never)]
unsafe fn restore_speed() {
    let st = a::st();
    st.text_scroll = 10;
    st.text_lines = 10;
    st.speed_held = 10;
    dlg::d().scroll_speed = 32;
    ui::u().itype = 0;
    crate::OPT_CHAT = 10;
    crate::OPT_TEXT = 5;
}

/// The sound part of Cancel and of the sound page's `UNDO` (4.D.6): no `StopAll`, no `Loop`; **the speech switch takes the backup's
/// build effects flag** (D-Q1).
#[inline(never)]
unsafe fn undo_sound() {
    let t = s();
    let d = dlg::d();
    crate::OPT_EFFECTS = t.bk.effects;
    d.ack_fx = t.bk.ack;
    d.build_fx = t.bk.build;
    crate::OPT_SPEECH = t.bk.build;
    crate::OPT_MODE = t.bk.mode;
    crate::OPT_CHAT = t.bk.uc;
}

/// 4.D.6, sound page `RESTORE`.
#[inline(never)]
unsafe fn restore_sound() {
    let d = dlg::d();
    crate::OPT_EFFECTS = 27;
    d.ack_fx = 1;
    d.build_fx = 1;
    crate::OPT_SPEECH = 1;
    crate::OPT_MODE = 1;
    crate::OPT_CHAT = 10;
}

/// The music part of Cancel and of the music page's `UNDO` (4.D.6): music volume, play order, categories, CD music, locked track :=
/// backup. **The categories are restored one place off** (D-Q4): the backup holds tracks 0 to 99, the restore writes them from track 1.
#[inline(never)]
unsafe fn undo_music() {
    let t = s();
    set_play_order(t.bk.order);
    // tracks 1 to N only (4.7): nothing is written when N is 0
    for k in 0..crate::music::tracks().min(103) as usize {
        dlg::d().cat[k + 1] = t.bk.cat[k];
    }
    crate::music::undo(t.bk.order, t.bk.cd, t.bk.locked, t.bk.mvol);
}

/// 4.D.6, music page `RESTORE`.
#[inline(never)]
unsafe fn restore_music() {
    set_play_order(4);
    crate::music::restore();
}

/// The visual part of Cancel and of the visual page's `UNDO` (4.D.6); the display size goes back to the backup when no match is loaded.
#[inline(never)]
unsafe fn undo_visual() {
    let t = s();
    let d = dlg::d();
    d.antialias = t.bk.aa;
    set_shadow_options(t.bk.shadows, t.bk.ushadows, t.bk.fshadows);
    d.shading = t.bk.shading;
    crate::b::set_dither(t.bk.fog != 0);
    d.gamma = t.bk.gamma;
    t.disp_w = t.bk.w;
    t.disp_h = t.bk.h;
}

/// 4.D.6, visual page `RESTORE`: no match is loaded, so the display size is 640 by 480 and the dithered fog off (D-Q6).
#[inline(never)]
unsafe fn restore_visual() {
    let t = s();
    let d = dlg::d();
    d.antialias = 1;
    set_shadow_options(1, 1, 1);
    d.shading = 1;
    d.gamma = 12;
    t.disp_w = 640;
    t.disp_h = 480;
    crate::b::set_dither(false);
}

/// Panel `CANCEL` (4.D.6): `RestoreSpeed` with the game speed of the backup, whether or not it changed since (no `speed` record), and
/// every option back to the backup. No `StopAll`, no `Loop`.
#[inline(never)]
unsafe fn cancel_values() {
    let t = s();
    crate::music::set_volume();
    interface::RestoreSpeed(t.bk.speed);
    undo_sound();
    undo_music();
    undo_speed();
    undo_visual();
    crate::music::set_volume();
}

// ---------------------------------------------------------------------------------------------------------------------
// The sliders (Exactness, 4.D "Knob from a value", "Value from a knob").

/// The knob of a slider set from `v` (limited to `top`): f = single(single(v (R - 1)) recip), the integer part, plus 1 when f is not
/// whole. `R` is the slider's range after the kit's layout.
#[inline(never)]
unsafe fn knob_from_value(g: &mut Gadget, v: i32, top: i32) {
    g.top = top;
    let v = v.min(top).max(0);
    let recip = 1.0f32 / (top as f32);
    let f = (v as f32) * ((g.range - 1) as f32) * recip;
    set_knob_f(g, f);
}

#[inline(never)]
fn set_knob_f(g: &mut Gadget, f: f32) {
    let mut k = f as i32;
    if f != (k as f32) {
        k += 1;
    }
    g.knob = k as i16 as i32;
}

/// The value of a slider from its knob: trunc(single(single(knob / (R - 1)) top)), 0 when `R` is 1 or less.
#[inline(never)]
fn slider_value(g: &Gadget) -> i32 {
    if g.range <= 1 {
        return 0;
    }
    let q = (g.knob as f32) / ((g.range - 1) as f32);
    (q * (g.top as f32)) as i32
}

// ---------------------------------------------------------------------------------------------------------------------
// The layers of this chapter.

/// The kind of a layer of this chapter, 0 for another's.
#[inline(never)]
unsafe fn kind_of(l: &Layer) -> i32 {
    if l.is(text!("STARTOPT.GUI")) {
        K_PANEL
    } else if l.is(text!("SPEEDS.GUI")) {
        K_SPEED
    } else if l.is(text!("SOUNDS.GUI")) || l.is(text!("SOUNDS")) {
        K_SOUND
    } else if l.is(text!("MUSIC.GUI")) || l.is(text!("MUSIC")) {
        K_MUSIC
    } else if l.is(text!("VISUALS.GUI")) {
        K_VISUAL
    } else if l.is(text!("HELP.GUI")) {
        K_HELP
    } else if l.is(text!("BRIEFING.GUI")) {
        K_BRIEF
    } else if l.is(text!("GAMEOPTIONS.GUI")) {
        K_SETT
    } else if l.is(text!("RESTART.GUI")) {
        K_RESTART
    } else {
        0
    }
}

/// Whether a gadget name is one of the panel's eight buttons (4.D.3).
#[inline(never)]
unsafe fn is_panel_button(n: &[u8]) -> bool {
    n == text!("SOUND")
        || n == text!("MUSIC")
        || n == text!("SPEEDS")
        || n == text!("VISUALS")
        || n == text!("PREV")
        || n == text!("CANCEL")
        || n == text!("RESTORE")
        || n == text!("UNDO")
}

fn name_eq(g: &Gadget, n: &[u8]) -> bool {
    g.name() == n
}

fn play_opt() {
    unsafe { fe::play(text!("OPTIONS")) }
}

/// The match record the settings, briefing and restart dialogs read (State, "the match record"): the skirmish's, else the one another
/// chapter handed over; None for a match the module did not start.
#[inline(never)]
unsafe fn record() -> Option<usize> {
    // the record of the last `StartMatch` (State, "the match record"): `fe::start_match` keeps every one it makes
    let t = s();
    if t.kept != 0 && r32(t.rec.as_ptr() as usize) != 0 {
        return Some(t.rec.as_ptr() as usize);
    }
    None
}

/// The display size of the settings (4.D.2), which the multiplayer room's local slot takes (4.G.2.2 step 1).
pub unsafe fn display_size() -> (i32, i32) {
    let t = s();
    (t.disp_w, t.disp_h)
}

/// The difficulty of the match (4.D.9): the record's, else `PresentationLoad.difficulty`.
#[inline(never)]
unsafe fn difficulty() -> i32 {
    match record() {
        Some(r) => ri32(r + 12),
        None => g().difficulty,
    }
}

/// The match's map (4.D.9, `Map:`; 4.D.10, the mission's name): the record's, for a match the module did not start `PresentationLoad.map`.
#[inline(never)]
unsafe fn map_name() -> &'static [u8] {
    if record().map_or(false, |r| r32(r) == 1) {
        // a campaign match the module started: the loaded mission's `missionname` (the record's `map` is the settings' name, 4.B.9)
        return crate::fe_camp::mission_name();
    }
    let m = rec_str(8);
    if !m.is_empty() {
        return m;
    }
    let gm = &g().map;
    let n = gm.iter().position(|&c| c == 0).unwrap_or(0);
    bytes(gm.as_ptr() as usize, n)
}

/// A string of the record (its campaign at 4, its map at 8): empty for a null pointer.
#[inline(never)]
unsafe fn rec_str(off: usize) -> &'static [u8] {
    match record() {
        Some(r) => {
            let p = r32(r + off) as usize;
            if p == 0 {
                b""
            } else {
                cstr_at(p)
            }
        }
        None => b"",
    }
}

/// A label that code adds to a layer after its opening draw (4.D.7, 4.D.9): `TEXT`, `attribs` 1, height 15, light row 15 (no full draw
/// follows, so layout does not make the row 0).
#[inline(never)]
unsafe fn add_label(l: &mut Layer, x: i32, y: i32, w: i32, txt: &[u8]) {
    if (l.ngad as usize) >= gui::MAX_GAD {
        return;
    }
    let Some(i) = new_gadget(l) else { return };
    let g = gad(l, i);
    g.kind = K_LABEL;
    g.set_name(text!("TEXT"));
    g.x = x;
    g.y = y;
    g.w = w;
    g.h = 15;
    g.attribs = 1;
    g.colorf = 15;
    let n = txt.len().min(127);
    cp(g.text.as_mut_ptr(), txt, n);
    g.tlen = n as i32;
}

// ---------------------------------------------------------------------------------------------------------------------
// The options panel of the frontend (4.D.3).

/// Opens the options panel: the handler of the `Options` button (and of the multiplayer menu's `SETTINGS`) calls it after the button's
/// sound and the hourglass. The opening's first act is the blank that ends the frame of the release (step 1), made after the update
/// (a handler opens nothing: FRONTEND.md); the rest is made in the next frame (`stage`).
pub unsafe fn open_panel() {
    fe().panel_seen = 1;
    fe().pend = P_OPEN;
}

/// An action that a handler asked for runs after the update.
#[inline(never)]
pub unsafe fn pend(p: i32) -> bool {
    if p == P_PRESS {
        press_below();
        return true;
    }
    if p == P_UNDO || p == P_RESTORE {
        page_undo_restore(p == P_UNDO);
        return true;
    }
    if p != P_OPEN {
        return false;
    }
    fe::blank();
    fe().stage = ST_OPEN;
    true
}

/// The page closes and the panel layer below it takes the selection of the button (4.D.3, "Closing": the frame of the selection holds
/// the update's copy and redraw of the page, the page's close, then the panel's pressed redraw and its copy, and ends there).
#[inline(never)]
unsafe fn press_below() {
    gui::close_top();
    if let Some(l) = gui::top() {
        let nm = s().act;
        let n = nm.iter().position(|&c| c == 0).unwrap_or(16);
        if let Some(i) = gui::find_exact(l, sl(&nm, 0, n)) {
            gui::set_status(l, i, 1);
        }
        gui::redraw(l, true, false);
        gui::blit_layers_dirty();
    }
    fe().stage = ST_ACT;
}

/// A frame of a stage this module owns.
#[inline(never)]
pub unsafe fn stage(st: i32) -> bool {
    if st == ST_OPEN {
        open_full();
        true
    } else if st == ST_ACT {
        act_frame();
        true
    } else {
        false
    }
}

/// Steps 2 to 7 of the opening (4.D.3), then the frame of the top layer.
#[inline(never)]
unsafe fn open_full() {
    let t = s();
    // 2. FLIPSURFACE holds the pixels of the layer below, as its target stands (a copy that the frontend does not use again)
    let mut made = false;
    if let Some(l) = gui::top() {
        if l.has_tgt != 0 {
            let (w, h) = (l.w, l.h);
            display::TargetCreate(cs(text!("FLIPSURFACE")), w, h);
            display::PictureFromTarget(cs(text!("FLIPSURFACE")), gui::tname(l), 0, 0, w - 1, h - 1);
            display::Target(cs(text!("FLIPSURFACE")));
            display::Pixels(0, 0, cs(text!("FLIPSURFACE")));
            made = true;
        }
    }
    // 3. BKUPSURFACE takes the screen (the cleared one)
    display::TargetCreate(cs(text!("BKUPSURFACE")), 300, 480);
    display::Target(cs(text!("BKUPSURFACE")));
    display::Blit(cs(text!("screen")), 0, 0);
    t.targets = 1 + made as i32;
    // 4. STARTOPT.GUI opens with the no-background mode, key commands on, drawn in full; its backing picture is set after the full
    // draw and a redraw copies it
    gui::w().key_commands = 1;
    if gui::open(text!("STARTOPT.GUI"), M_NOBG, LK_FE) {
        if let Some(l) = gui::top() {
            // 5. the layer's handler is the panel's (`selected`), the keyboard mode is on
            l.kbmode = 1;
            fe::backing_target(l, text!("options4x.PCX"));
            gui::redraw(l, true, false);
            // 6. the backup
            take_backup();
            // 7. `MUSIC` is not grayed: the music device is taken as present (4.D.3, step 7)
        }
        t.open = 1;
        t.page = 0;
    } else {
        panel_cleanup();
    }
    // the frame ends here: it holds no update and no copy of the layers (4.A.1.1, frame-end point 5); the next frame begins with them
    fe().stage = ST_RUN;
}

/// The saved screen goes back and both targets are freed: made once, in the frame of the first page that opens, or at the panel's close
/// when no page opened (4.D.3).
#[inline(never)]
unsafe fn panel_cleanup() {
    let t = s();
    if t.targets == 0 {
        return;
    }
    display::Target(cs(text!("screen")));
    display::Blit(cs(text!("BKUPSURFACE")), 0, 0);
    display::TargetFree(cs(text!("BKUPSURFACE")));
    if t.targets > 1 {
        display::TargetFree(cs(text!("FLIPSURFACE")));
    }
    t.targets = 0;
}

/// The owner's close rule (4.3.4): the backing picture is freed; the panel's close does the cleanup when no page opened.
#[inline(never)]
pub unsafe fn on_close(l: &mut Layer) -> bool {
    let k = kind_of(l);
    if k == 0 {
        return false;
    }
    let t = s();
    if !(k >= K_SPEED && k <= K_VISUAL && t.keep_bd != 0) {
        fe::free_backing(l);
    }
    if k == K_PANEL {
        panel_cleanup();
        t.open = 0;
        t.page = 0;
    } else if k >= K_SPEED && k <= K_VISUAL {
        t.page = 0;
        if k == K_MUSIC {
            crate::music::page_close(true);
        }
    } else if k == K_BRIEF {
        t.blink_n = 0;
        t.br_text = 0;
    }
    true
}

/// A gadget of a layer of this module was selected: `Some(true)` when the layer stays, `Some(false)` when it closes, `None` when the
/// layer is not this module's.
#[inline(never)]
pub unsafe fn selected(l: &mut Layer, gi: usize, _btn: i32) -> Option<bool> {
    let k = kind_of(l);
    if k == 0 {
        return None;
    }
    let r = if k >= K_PANEL && k <= K_VISUAL {
        panel_selected(l, gi, k)
    } else if k == K_HELP {
        help_selected(l, gi)
    } else if k == K_BRIEF {
        brief_selected(l, gi)
    } else if k == K_SETT {
        sett_selected(l, gi)
    } else {
        restart_selected(l, gi)
    };
    if r {
        gui::w().hot = -1;
    }
    Some(r)
}

#[inline(never)]
unsafe fn panel_selected(l: &mut Layer, gi: usize, k: i32) -> bool {
    let n = gad(l, gi).name();
    if is_panel_button(n) {
        let t = s();
        if t.page != 0 && k != K_PANEL {
            // a page is open: `UNDO` and `RESTORE` are the page's (D-Q12), any other button closes the page first (D-Q13)
            t.act = [0; 20];
            cp(t.act.as_mut_ptr(), n, n.len().min(16));
            fe().pend = if n == text!("UNDO") {
                P_UNDO
            } else if n == text!("RESTORE") {
                P_RESTORE
            } else {
                P_PRESS
            };
            return true;
        }
        // 4.D.3, D-Q7: the gadget is pressed (its peers released), the whole panel is redrawn at once with its background picture and the
        // selection box, the layers are copied to the screen, and that ends the frame; the sound and the effect come in the next frame
        gui::set_status(l, gi, 1);
        t.act = [0; 20];
        cp(t.act.as_mut_ptr(), n, n.len().min(16));
        gui::redraw(l, true, false);
        gui::blit_layers_dirty();
        fe().stage = ST_ACT;
        return true;
    }
    if k == K_SPEED {
        speed_selected(l, gi)
    } else if k == K_SOUND {
        sound_selected(l, gi)
    } else if k == K_MUSIC {
        music_selected(l, gi)
    } else if k == K_VISUAL {
        visual_selected(l, gi)
    } else {
        true
    }
}

/// The frame after a selection of a panel button (4.D.3): its sound, then its effect, then the frame of the top layer.
#[inline(never)]
unsafe fn act_frame() {
    fe().stage = ST_RUN;
    let nm = s().act;
    let n = nm.iter().position(|&c| c == 0).unwrap_or(16);
    act_effect(sl(&nm, 0, n));
    // the frame ends where the effect does: no update, no copy of the layers (4.A.1.1, frame-end point 5)
}

#[inline(never)]
unsafe fn act_effect(n: &[u8]) {
    if n == text!("SPEEDS") || n == text!("VISUALS") || n == text!("MUSIC") || n == text!("SOUND") {
        play_opt();
        let k = if n == text!("SPEEDS") {
            K_SPEED
        } else if n == text!("VISUALS") {
            K_VISUAL
        } else if n == text!("MUSIC") {
            K_MUSIC
        } else {
            K_SOUND
        };
        open_page(k);
    } else if n == text!("PREV") || n == text!("CANCEL") {
        if n == text!("PREV") {
            // the values are saved as the player's settings: no call (4.D.2), but the stored settings of 4.C.4 take every entry from the
            // session's current values (Unrecorded)
            play_opt();
            crate::fe_skirm::store_all();
        } else {
            fe::play(text!("PREVIOUS"));
            cancel_values();
        }
        gui::close_top();
    }
    // `RESTORE` and `UNDO` with no page open: nothing, no sound; the button stays pressed (D-Q5)
}

/// A page's `UNDO` or `RESTORE` (4.D.6): the values, the page closes and opens again; the sound is `OPTIONS` (the sound page's after the
/// reopening, 4.D.5).
#[inline(never)]
unsafe fn page_undo_restore(undo: bool) {
    let k = s().page;
    // the music page's `OPTIONS` comes first (`frontend-menu-settings`, frames 199 and 215); the sound page's, the reopened page's, last
    // (the match's `ui-options-sound-pages`; the frontend's sound page is Unrecorded)
    if k != K_SOUND {
        play_opt();
    }
    match (k, undo) {
        (K_SPEED, true) => undo_speed(),
        (K_SPEED, false) => restore_speed(),
        (K_SOUND, true) => {
            undo_sound();
            crate::music::set_volume();
        }
        (K_SOUND, false) => {
            restore_sound();
            crate::music::set_volume();
        }
        (K_MUSIC, true) => undo_music(),
        (K_MUSIC, false) => restore_music(),
        (_, true) => undo_visual(),
        (_, false) => restore_visual(),
    }
    if k == K_VISUAL {
        crate::music::set_volume();
    }
    s().keep_bd = 1;
    gui::close_top();
    open_page(k);
    s().keep_bd = 0;
    if k == K_SOUND {
        play_opt();
    }
}

/// One text of the ring from a function of its own: a `match` that returns different texts is turned by the compiler into a table of
/// the texts' bytes in the data window, which this chapter has no room for.
macro_rules! one_text {
    ($name:ident, $s:literal) => {
        #[inline(never)]
        unsafe fn $name() -> &'static [u8] {
            text!($s)
        }
    };
}
one_text!(f_speed, "SPEEDS.GUI");
one_text!(f_sound, "SOUNDS.GUI");
one_text!(f_music, "MUSIC.GUI");
one_text!(f_visual, "VISUALS.GUI");
one_text!(p_speed, "optinterface4x.PCX");
one_text!(p_sound, "optsound4x.PCX");
one_text!(p_music, "optmusic4x.PCX");
one_text!(p_visual, "optvisual4x.PCX");
one_text!(b_speed, "SPEEDS");
one_text!(b_sound, "SOUND");
one_text!(b_music, "MUSIC");
one_text!(b_visual, "VISUALS");
one_text!(w_cont, "Game Continues");
one_text!(w_ends, "Game Ends");
one_text!(w_death, "Deathmatch");
one_text!(w_fixed, "Fixed");
one_text!(w_random, "Random");
one_text!(w_unmapped, "Unmapped");
one_text!(w_mapped, "Mapped");
one_text!(w_perm, "Permanent");
one_text!(w_true, "True");
one_text!(w_circ, "Circular");
one_text!(w_easy, "Easy");
one_text!(w_medium, "Medium");
one_text!(w_hard, "Hard");

/// `Easy`, `Medium` or `Hard` for a difficulty 0, 1, 2.
#[inline(never)]
unsafe fn diff_word(d: i32) -> &'static [u8] {
    if d == 0 {
        w_easy()
    } else if d == 1 {
        w_medium()
    } else {
        w_hard()
    }
}

/// The page file of a kind (a text of the ring: use it at once).
#[inline(never)]
unsafe fn page_file(k: i32) -> &'static [u8] {
    if k == K_SPEED {
        f_speed()
    } else if k == K_SOUND {
        f_sound()
    } else if k == K_MUSIC {
        f_music()
    } else {
        f_visual()
    }
}

/// The page's backing picture (4.D.4, 4.D.5).
#[inline(never)]
unsafe fn page_pic(k: i32) -> &'static [u8] {
    if k == K_SPEED {
        p_speed()
    } else if k == K_SOUND {
        p_sound()
    } else if k == K_MUSIC {
        p_music()
    } else {
        p_visual()
    }
}

/// The name of the panel's radio button of the page.
#[inline(never)]
unsafe fn page_button(k: i32) -> &'static [u8] {
    if k == K_SPEED {
        b_speed()
    } else if k == K_SOUND {
        b_sound()
    } else if k == K_MUSIC {
        b_music()
    } else {
        b_visual()
    }
}

/// The page file failed to open on an UNDO or RESTORE: the backing picture its closed layer passed on is freed here.
#[inline(never)]
unsafe fn drop_kept_backing(k: i32) {
    if s().keep_bd != 0 {
        fe::free_backing_named(page_pic(k));
    }
}

/// Opens a page over the panel (4.D.4, 4.D.5): a new `STARTOPT.GUI` layer that loses its targets, the page merged into it, the panel's
/// button of the page pressed, key commands on, labels with `attribs` 8, the keyboard mode on, a full draw, then the backing picture and a
/// redraw; then the saved screen goes back and the two targets are freed (once).
#[inline(never)]
unsafe fn open_page(k: i32) {
    gui::w().key_commands = 1;
    if !gui::open(text!("STARTOPT.GUI"), M_NOBG, LK_FE) {
        drop_kept_backing(k);
        return;
    }
    if let Some(l) = gui::top() {
        gui::lose_targets(l);
    }
    // the page merges into the panel layer; the full draw tiles the background (4.D.3, "A page's opening")
    if !gui::open(page_file(k), M_MERGE, LK_FE) {
        gui::close_top();
        drop_kept_backing(k);
        return;
    }
    if let Some(l) = gui::top() {
        s().page = k;
        if let Some(i) = gui::find_exact(l, page_button(k)) {
            gui::set_status(l, i, 1);
        }
        for i in 0..l.ngad as usize {
            let g = gad(l, i);
            if g.kind == K_LABEL {
                g.attribs |= 8;
            }
        }
        l.kbmode = 1;
        set_controls(l, k);
        if s().keep_bd != 0 {
            fe::backing_reuse(l, page_pic(k));
        } else {
            fe::backing_target(l, page_pic(k));
        }
        gui::redraw(l, true, false);
        run_rules(l, k);
    }
    panel_cleanup();
}

// ---------------------------------------------------------------------------------------------------------------------
// The pages' controls.

unsafe fn knob_of(l: &Layer, nm: &[u8], v: i32, top: i32) {
    if let Some(i) = gui::find_exact(l, nm) {
        knob_from_value(gad(l, i), v, top);
    }
}

unsafe fn stage_of(l: &Layer, nm: &[u8], v: i32) {
    if let Some(i) = gui::find_exact(l, nm) {
        gad(l, i).stage = v;
    }
}

/// The controls of a page set from the option values (the opening of 4.D.4, 4.D.5).
#[inline(never)]
unsafe fn set_controls(l: &Layer, k: i32) {
    let d = dlg::d();
    let st = a::st();
    match k {
        K_SPEED => {
            knob_of(l, text!("GAME"), st.speed_held, 21);
            knob_of(l, text!("SCREEN"), d.scroll_speed, 65);
            knob_of(l, text!("TXTSCROL"), st.text_scroll, 20);
            knob_of(l, text!("MAXLINES"), st.text_lines, 30);
            stage_of(l, text!("UNITCHAT"), crate::OPT_TEXT / 5);
            stage_of(l, text!("LEFTCLICK"), ui::u().itype);
        }
        K_SOUND => {
            knob_of(l, text!("FXVOL"), crate::OPT_EFFECTS, 64);
            stage_of(l, text!("SPEECH"), if crate::OPT_SPEECH != 0 { crate::OPT_CHAT / 5 } else { 0 });
            stage_of(l, text!("MODE"), crate::OPT_MODE);
            sound_gadgets(l);
        }
        K_MUSIC => {
            knob_of(l, text!("MUSICVOL"), d.music_vol, 64);
            stage_of(l, text!("NOTRAK"), d.cd_music);
            stage_of(l, text!("TRACKMODE"), d.play_order - 1);
            music_gadgets(l);
            dlg::music_open(l);
        }
        _ => {
            stage_of(l, text!("ANTI"), d.antialias);
            stage_of(l, text!("BSHADOWS"), crate::b::feature_shadows() as i32);
            stage_of(l, text!("SHADING"), d.shading);
            knob_of(l, text!("GAMMA"), d.gamma, 20);
            screen_size_controls(l);
        }
    }
}

/// The sound page's gadgets that follow the sound mode (4.D.5): `VOLTEXT` is active when the mode is not 0; `FXVOL` (locked), `TEST` and
/// `SPEECH` are grayed when it is 0.
#[inline(never)]
unsafe fn sound_gadgets(l: &Layer) {
    let off = crate::OPT_MODE == 0;
    if let Some(i) = gui::find_exact(l, text!("VOLTEXT")) {
        gui::set_active(l, i, !off);
    }
    if let Some(i) = gui::find_exact(l, text!("FXVOL")) {
        gui::set_locked(l, i, off as i32);
    }
    for nm in [text!("TEST"), text!("SPEECH")] {
        if let Some(i) = gui::find_exact(l, nm) {
            gad(l, i).grayed = off as i32;
        }
    }
}

/// The music page with a device and no disc (4.D.5): `TRACKNUM` reads `NO DISC`, `TRACKTYPE` shows the category of track 0 and is grayed
/// unless CD music is on and the play order is 4, the rest is grayed while CD music is off.
#[inline(never)]
unsafe fn music_gadgets(l: &Layer) {
    let d = dlg::d();
    let off = (d.cd_music == 0) as i32;
    if let Some(i) = gui::find_exact(l, text!("TRACKTYPE")) {
        gad(l, i).grayed = (d.cd_music == 0 || d.play_order != 4) as i32;
    }
    for nm in [text!("CDPREV"), text!("CDSTOP"), text!("CDPLAY"), text!("CDNEXT"), text!("TRACKMODE")] {
        if let Some(i) = gui::find_exact(l, nm) {
            gad(l, i).grayed = off;
        }
    }
    if let Some(i) = gui::find_exact(l, text!("MUSICVOL")) {
        gui::set_locked(l, i, off);
    }
}

/// `<w> X <h>` (4.D.5, "The screen size").
#[inline(never)]
unsafe fn size_text(w: i32, h: i32) -> &'static [u8] {
    let mut sb = Sb::new();
    sb.i(w).s(text!(" X ")).i(h);
    sb.bytes()
}

/// The visual page's screen size slider and label (4.D.5): the list is the windowed host's three sizes, `VIDSLDR`'s top is the count minus
/// 1; when the display size option is a listed size the knob is set from its index (single(single(i / top) (R - 1))) and `VIDVAL` reads
/// `<w> X <h>`, otherwise the knob stays 0.
#[inline(never)]
unsafe fn screen_size_controls(l: &Layer) {
    let t = s();
    let top = SIZES.len() as i32 - 1;
    if !SIZES.contains(&(t.disp_w, t.disp_h)) {
        // a size the host gave at `Load`
        if let Some(v) = gui::find_exact(l, text!("VIDVAL")) {
            gui::set_text(l, v, size_text(t.disp_w, t.disp_h), false);
        }
    }
    if let Some(i) = gui::find_exact(l, text!("VIDSLDR")) {
        let g = gad(l, i);
        g.top = top;
        for (idx, sz) in SIZES.iter().enumerate() {
            if *sz == (t.disp_w, t.disp_h) {
                let f = ((idx as f32) / (top as f32)) * ((g.range - 1) as f32);
                set_knob_f(g, f);
                if let Some(v) = gui::find_exact(l, text!("VIDVAL")) {
                    gui::set_text(l, v, size_text(sz.0, sz.1), false);
                }
            }
        }
    }
}

/// Each slider's change rule runs once at the opening (4.D.4, 4.D.5); the visual page's run none.
#[inline(never)]
unsafe fn run_rules(l: &mut Layer, k: i32) {
    if k == K_SPEED {
        for idx in 0..4 {
            let found = if idx == 0 {
                gui::find_exact(l, text!("GAME"))
            } else if idx == 1 {
                gui::find_exact(l, text!("SCREEN"))
            } else if idx == 2 {
                gui::find_exact(l, text!("TXTSCROL"))
            } else {
                gui::find_exact(l, text!("MAXLINES"))
            };
            if let Some(i) = found {
                slider_changed(l, i);
            }
        }
    } else if k == K_SOUND {
        if let Some(i) = gui::find_exact(l, text!("FXVOL")) {
            slider_changed(l, i);
        }
    }
}

/// A slider's knob moved (a drag, a step, an end button), or its rule at the opening: the option takes the slider's value.
#[inline(never)]
pub unsafe fn slider_changed(l: &mut Layer, gi: usize) {
    let k = kind_of(l);
    if k < K_SPEED || k > K_VISUAL {
        return;
    }
    let (v, n) = {
        let g = &*gad(l, gi);
        (slider_value(g), g.name())
    };
    let d = dlg::d();
    let st = a::st();
    if n == text!("GAME") {
        // 4.D.4: unless the local player is in watch mode (never, before a match), `Speed(s)` with s = max(1, value) and at most 20,
        // which becomes the game speed option; the right end also adds the speed line
        let sp = v.max(1).min(20);
        interface::Speed(sp);
        st.speed_held = sp;
        if v >= 21 {
            a_msg::speed_line(20, g().tick);
        }
    } else if n == text!("SCREEN") {
        d.scroll_speed = v.max(1);
    } else if n == text!("TXTSCROL") {
        st.text_scroll = v;
        counter_text(l, text!("TEXTSCROLLTEXT"), v, text!(" secs"));
    } else if n == text!("MAXLINES") {
        st.text_lines = v;
        counter_text(l, text!("MAXLINESTEXT"), v, b"");
    } else if n == text!("FXVOL") {
        crate::OPT_EFFECTS = v;
        crate::music::set_volume();
    } else if n == text!("MUSICVOL") {
        d.music_vol = v;
        crate::music::set_volume();
    } else if n == text!("GAMMA") {
        d.gamma = v;
        crate::music::set_volume();
    } else if n == text!("VIDSLDR") {
        let sz = SIZES[(v.max(0) as usize).min(SIZES.len() - 1)];
        let t = s();
        t.disp_w = sz.0;
        t.disp_h = sz.1;
        if let Some(i) = gui::find_exact(l, text!("VIDVAL")) {
            gui::set_text(l, i, size_text(sz.0, sz.1), false);
        }
    }
    gui::w().changed = 1;
}

/// The counter label of a slider (Exactness, "Message lines text"): `None` for a message line count of 0, else the decimal number, the
/// text scroll's followed by ` secs`. No `.GUI` file of the install holds a gadget of these names (D-Q3), so the write finds none and
/// nothing is drawn; the write stays for a file that has one.
#[inline(never)]
unsafe fn counter_text(l: &Layer, label: &[u8], v: i32, suffix: &[u8]) {
    if let Some(i) = gui::find_exact(l, label) {
        let mut sb = Sb::new();
        if suffix.is_empty() && v == 0 {
            sb.s(text!("None"));
        } else {
            sb.i(v).s(suffix);
        }
        gui::set_text(l, i, sb.bytes(), false);
    }
}

#[inline(never)]
unsafe fn speed_selected(l: &mut Layer, gi: usize) -> bool {
    let gd = &*gad(l, gi);
    if name_eq(gd, text!("UNITCHAT")) {
        play_opt();
        crate::OPT_TEXT = 5 * gd.stage;
    } else if name_eq(gd, text!("LEFTCLICK")) {
        play_opt();
        ui::u().itype = gd.stage;
    }
    gui::w().changed = 1;
    true
}

#[inline(never)]
unsafe fn sound_selected(l: &mut Layer, gi: usize) -> bool {
    let gd = &*gad(l, gi);
    let stg = gd.stage;
    if name_eq(gd, text!("MODE")) {
        // D-Q2: the stage has advanced; the mode becomes it; 0: `StopAll`; 1 with no match loaded: `Loop` of `BGM`; the gadgets follow
        // the mode; then `OPTIONS` (D-Q9)
        crate::OPT_MODE = stg;
        if stg == 0 {
            crate::stop_all();
        } else if stg == 1 && g().view == 0 {
            crate::request_loop_named(b"BGM", -585);
        }
        sound_gadgets(l);
        play_opt();
    } else if name_eq(gd, text!("SPEECH")) {
        play_opt();
        crate::OPT_SPEECH = (stg != 0) as i32;
        crate::OPT_CHAT = 5 * stg;
    } else if name_eq(gd, text!("TEST")) {
        // `PlayFile` of `sounds\explode.wav` at -585 under the gates; the button stays
        crate::play_test_file();
    }
    gui::w().changed = 1;
    true
}

#[inline(never)]
unsafe fn music_selected(l: &mut Layer, gi: usize) -> bool {
    let gd = &*gad(l, gi);
    // 4.D.5: every control plays `OPTIONS` and keeps the page open; the music part's effects of each follow (the music spec, 4.7)
    play_opt();
    if name_eq(gd, text!("NOTRAK")) {
        dlg::d().cd_music = gd.stage;
        crate::music::notrak();
        music_gadgets(l);
    } else if name_eq(gd, text!("TRACKMODE")) {
        set_play_order(gd.stage + 1);
        dlg::music_mode(l, gd.stage);
        music_gadgets(l);
    } else if name_eq(gd, text!("TRACKTYPE")) {
        dlg::music_type(l, gd.stage);
    } else if crate::music::disc(gd.name()) {
        dlg::music_write(l);
    }
    gui::w().changed = 1;
    true
}

#[inline(never)]
unsafe fn visual_selected(l: &mut Layer, gi: usize) -> bool {
    let gd = &*gad(l, gi);
    let stg = gd.stage;
    let d = dlg::d();
    if name_eq(gd, text!("SHADING")) {
        play_opt();
        d.shading = stg;
    } else if name_eq(gd, text!("ANTI")) {
        play_opt();
        d.antialias = stg;
    } else if name_eq(gd, text!("BSHADOWS")) {
        play_opt();
        // shadows, unit shadows and feature shadows := the stage (no kept picture to drop: no match is loaded)
        set_shadow_options(stg, stg, stg);
    }
    gui::w().changed = 1;
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The help dialog (4.D.7).

/// The `HELP` button of the in-game options menu (the button's `OPTIONS` is played by the caller).
#[inline(never)]
pub unsafe fn open_help() {
    if !gui::open(text!("HELP.GUI"), M_DIM | M_VIEWCENTRED | M_NOBG, LK_FE) {
        return;
    }
    if let Some(l) = gui::top() {
        fe::backing_target(l, text!("dhelp.PCX"));
        let t = s();
        t.help_base = l.ngad;
        help_put(l, 0);
        l.kbmode = 1;
        gui::redraw(l, true, false);
    }
}

/// Page `page` (0 to 2) is put in the layer: the labels of the page before are dropped and the rows of the page added (17 keys from
/// `Line17n`; a key that is absent makes no row and leaves no gap: k counts the keys present, row k at y 50 + 18 k); the changed flag is set.
#[inline(never)]
unsafe fn help_put(l: &mut Layer, page: i32) {
    l.ngad = s().help_base;
    let m = tmp_mark();
    if let Some(t) = crate::tdf::load_tmp(text!("gamedata/help.tdf")) {
        let sec = t.sec(0, text!("Help"));
        if sec != 0 {
            let mut k = 0;
            for n in 0..17 {
                let mut kb = Sb::new();
                kb.s(text!("Line")).i(17 * page + n);
                if let Some(v) = t.get(sec, kb.bytes()) {
                    let (left, right) = match v.iter().position(|&c| c == b'|') {
                        Some(p) => (sl(v, 0, p), sl(v, p + 1, v.len())),
                        None => (v, b"" as &[u8]),
                    };
                    // the value `|` alone makes a row whose left text is one space (4.D.7); texts are translated (English: unchanged)
                    let left: &[u8] = if v == b"|" { b" " } else { left };
                    // the rows are numbered in the order they are made (4.D.7)
                    let y = 50 + 18 * k;
                    k += 1;
                    add_label(l, 40, y, 78, left);
                    add_label(l, 125, y, 300, right);
                }
            }
        }
    }
    tmp_release(m);
    gui::w().changed = 1;
}

#[inline(never)]
unsafe fn help_selected(l: &mut Layer, gi: usize) -> bool {
    let gd = &*gad(l, gi);
    if name_eq(gd, text!("Page")) {
        play_opt();
        let st = gd.stage;
        help_put(l, st);
        true
    } else if name_eq(gd, text!("OK")) {
        play_opt();
        false
    } else {
        true
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The game settings dialog (4.D.9).

/// The `MISSION` button when `gameType` is 2 or 3 (the button's `OPTIONS` is played by the caller).
#[inline(never)]
pub unsafe fn open_settings() {
    if !gui::open(text!("GAMEOPTIONS.GUI"), M_DIM | M_VIEWCENTRED | M_NOBG, LK_FE) {
        return;
    }
    if let Some(l) = gui::top() {
        fe::backing_target(l, text!("gamesettings.PCX"));
        settings_labels(l);
        l.kbmode = 1;
        gui::redraw(l, true, false);
    }
}

unsafe fn row(l: &mut Layer, y: i32, name: &[u8], value: &[u8]) {
    add_label(l, 18, y, 110, name);
    add_label(l, 140, y, 120, value);
}

#[inline(never)]
unsafe fn num_row(l: &mut Layer, y: i32, name: &[u8], v: i32) {
    let mut sb = Sb::new();
    sb.i(v);
    row(l, y, name, sb.bytes());
}

/// The labels of the dialog (4.D.9), from the view (`commanderDeath`, `sightOptions`, `maxUnits`, `gameType`) and the match record.
#[inline(never)]
unsafe fn settings_labels(l: &mut Layer) {
    let view = g().view;
    if view == 0 {
        return;
    }
    let gt = r8(view + crate::view::V_GAME_TYPE);
    let cd = r8(view + crate::view::V_COMMANDER_DEATH);
    let sight = r16(view + crate::view::V_SIGHT_OPTIONS);
    let maxu = r16(view + crate::view::V_MAX_UNITS) as i32;
    let rec = record();
    row(
        l,
        90,
        text!("Commander Death:"),
        if cd == 0 {
            w_cont()
        } else if cd == 1 {
            w_ends()
        } else {
            w_death()
        },
    );
    // `gameType` 3: the lobby host's setting, which the interface does not give (Unrecorded): the record's, else fixed (the scenario default)
    let fixed = match rec {
        Some(r) => ri32(r + 32) == 0,
        None => true,
    };
    row(l, 108, text!("Starting Locations:"), if fixed { w_fixed() } else { w_random() });
    row(l, 126, text!("Mapping Mode:"), if sight & 1 != 0 { w_unmapped() } else { w_mapped() });
    row(
        l,
        144,
        text!("Line of Sight:"),
        if sight & 2 == 0 {
            w_perm()
        } else if sight & 4 != 0 {
            w_true()
        } else {
            w_circ()
        },
    );
    let map = map_name();
    let mut y = 162;
    if gt == 3 {
        // the lobby host's cheat codes and watching settings: the interface gives none (Unrecorded): disallowed
        row(l, y, text!("Cheat Codes:"), text!("Disallowed"));
        row(l, y + 18, text!("Watching:"), text!("Disallowed"));
        y += 36;
    } else {
        let df = difficulty();
        row(l, y, text!("Difficulty:"), diff_word(df));
        y += 18;
    }
    row(l, y, text!("Map:"), map);
    // the local slot's starting metal and energy: the record's (a match the module did not start: 1000 each)
    let (metal, energy) = match rec {
        Some(r) => {
            let local = ri32(r + 40).max(0).min(9) as usize;
            let p = r + 44 + local * 24;
            (ri32(p + 16), ri32(p + 20))
        }
        None => (1000, 1000),
    };
    num_row(l, y + 18, text!("Starting Metal:"), metal);
    num_row(l, y + 36, text!("Starting Energy:"), energy);
    num_row(l, y + 54, text!("Max Units:"), maxu);
}

#[inline(never)]
unsafe fn sett_selected(l: &mut Layer, gi: usize) -> bool {
    if name_eq(&*gad(l, gi), text!("OK")) {
        play_opt();
        return false;
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The restart dialog (4.D.10).

/// The word wrap of 4.F.10 with the measure `measure` and the width limit `m`: the text is copied into `out`; after each byte whose next
/// byte is a space, a line feed or `-`, a line that is at least `m` wide is cut back to its last space or `-`, which becomes `\r\n`
/// (the byte is lost) and the words after it are read again. A line with no space or `-` is left as it is (the spec's choice there is a
/// trap: the module does not trap). The input ends at its first 0 or 255.
#[inline(never)]
unsafe fn word_wrap(text: &[u8], m: i32, out: &mut [u8], measure: &dyn Fn(&[u8]) -> i32) -> usize {
    let tp = text.as_ptr();
    let op = out.as_mut_ptr();
    let (tl, ol) = (text.len(), out.len());
    let mut n = 0usize;
    let mut ls = 0usize;
    let mut i = 0usize;
    let mut delta = 0usize;
    let mut guard = 0u32;
    while i < tl && *tp.add(i) != 0 && *tp.add(i) != 255 && n + 3 < ol && guard < 200000 {
        guard += 1;
        let c = *tp.add(i);
        *op.add(n) = c;
        n += 1;
        if c == 10 {
            ls = n;
        }
        let next = if i + 1 < tl { *tp.add(i + 1) } else { 0 };
        if next == b' ' || next == 10 || next == b'-' {
            let w = measure(core::slice::from_raw_parts(op.add(ls), n - ls));
            if m <= w {
                let mut k = n;
                let mut found = false;
                while k > ls {
                    k -= 1;
                    if *op.add(k) == b' ' || *op.add(k) == b'-' {
                        found = true;
                        break;
                    }
                }
                if found {
                    // the input position is just after the deleted byte; each wrap made the output one byte longer
                    i = k - delta + 1;
                    *op.add(k) = 13;
                    *op.add(k + 1) = 10;
                    n = k + 2;
                    ls = n;
                    delta += 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    n
}

/// The `RESTART` button of the exit menu (`gui::close_top` of the exit menu is the caller's): `RESTART.GUI` opens with the view-centred
/// mode only, the cursor mode becomes 19, the mission's name is wrapped to the width of `MISSIONNAME` in the small GAF font and split at
/// its first line feed, `Difficulty` takes the stage of the match's difficulty, the keyboard mode is on.
#[inline(never)]
pub unsafe fn open_restart() {
    if !gui::open(text!("RESTART.GUI"), M_VIEWCENTRED, LK_FE) {
        return;
    }
    fe::set_cursor(19);
    crate::ui_mouse::set_mode(19);
    if let Some(l) = gui::top() {
        fe::backing_target(l, text!("drestart.PCX"));
        restart_name(l);
        let df = difficulty().clamp(0, 2);
        if let Some(i) = gui::find_exact(l, text!("Difficulty")) {
            gad(l, i).stage = df;
        }
        // "pressed state included": the gadget of the difficulty's name, when the layer has one (the helper of 4.B.11)
        if let Some(i) = gui::find_exact(l, diff_word(df)) {
            gui::set_status(l, i, 1);
        }
        l.kbmode = 1;
        gui::w().changed = 1;
        gui::redraw(l, true, false);
    }
}

/// The mission's name (the record's `map`) is the text of `MISSIONNAME` up to its first line feed and of `MISSIONNAME1` after it.
#[inline(never)]
unsafe fn restart_name(l: &mut Layer) {
    let name = map_name();
    if name.is_empty() {
        return;
    }
    let (i0, i1) = match (gui::find_exact(l, text!("MISSIONNAME")), gui::find_exact(l, text!("MISSIONNAME1"))) {
        (Some(a), Some(b)) => (a, b),
        _ => return,
    };
    let wd = gad(l, i0).w;
    let font = match gui::font(true) {
        Some(f) => f,
        None => return,
    };
    let m = tmp_mark();
    let buf = core::slice::from_raw_parts_mut(tmp_alloc(1024) as *mut u8, 1024);
    let n = word_wrap(name, wd, buf, &|t| font.width(t));
    let w = sl(buf, 0, n);
    match w.iter().position(|&c| c == 10) {
        Some(p) => {
            gui::set_text(l, i0, sl(w, 0, p), false);
            gui::set_text(l, i1, sl(w, p + 1, n), false);
        }
        None => gui::set_text(l, i0, w, false),
    }
    tmp_release(m);
}

#[inline(never)]
unsafe fn restart_selected(l: &mut Layer, gi: usize) -> bool {
    // selecting any gadget plays `OPTIONS` first; `Difficulty` plays it again (D-Q8) and stays; `RESTART` and `CANCEL` close the dialog
    // (the interface has no call that restarts a match: the module requests none, Unrecorded)
    play_opt();
    let g = &*gad(l, gi);
    if name_eq(g, text!("Difficulty")) {
        play_opt();
        return true;
    }
    !(name_eq(g, text!("CANCEL")) || name_eq(g, text!("RESTART")))
}

// ---------------------------------------------------------------------------------------------------------------------
// The mission briefing dialog (4.D.8).

/// The `MISSION` button when `gameType` is 1 (the button's `OPTIONS` is played by the caller): `BRIEFING.GUI` opens with no mode at all,
/// its backing picture is set after the full draw, `MOREBAR` and `TextRegion` become clickable, the text and the first page are put in,
/// a redraw copies the picture; the keyboard mode stays off.
#[inline(never)]
pub unsafe fn open_briefing() {
    if !gui::open(text!("BRIEFING.GUI"), 0, LK_FE) {
        return;
    }
    if let Some(l) = gui::top() {
        fe::backing_target(l, text!("igmbrief.PCX"));
        for nm in [text!("MOREBAR"), text!("TextRegion")] {
            if let Some(i) = gui::find_exact(l, nm) {
                gad(l, i).attribs &= !0x10;
            }
        }
        let t = s();
        t.br_base = l.ngad;
        t.br_page = -1;
        t.br_side = fe().side;
        t.blink_n = 0;
        t.br_text = 0;
        if brief_text(l) {
            brief_page(l);
        }
        gui::redraw(l, true, false);
    }
}

/// The text of the mission: `camps/briefs/<brief>.TXT`, `brief` the key of the `GlobalHeader` of the mission's file, which the campaign's
/// file names (4.B.4.2, 4.B.4.3). The module has the mission's name and the campaign's only from the record it sent (4.D.8); a match it did
/// not start has none. The text is wrapped (4.B.7.1) and its colour spans closed at the line ends; true when there is a text.
#[inline(never)]
unsafe fn brief_text(l: &mut Layer) -> bool {
    let campaign = rec_str(4);
    let mission = rec_str(8);
    let camp = record().map_or(false, |r| r32(r) == 1);
    if campaign.is_empty() || (mission.is_empty() && !camp) {
        return false;
    }
    let m = tmp_mark();
    let ok = brief_text_inner(l, campaign, mission);
    tmp_release(m);
    ok
}

#[inline(never)]
unsafe fn brief_text_inner(l: &mut Layer, campaign: &[u8], mission: &[u8]) -> bool {
    let mut file: &[u8] = b"";
    if record().map_or(false, |r| r32(r) == 1) {
        // a campaign match the module started: the mission's file the start branch kept (4.B.9; the record's `map` is the settings')
        file = cstr_at(g().map_file.as_ptr() as usize);
    } else {
        let mut pth = Sb::new();
        pth.s(text!("camps/")).s(campaign).s(text!(".tdf"));
        let ct = match crate::tdf::load_tmp(pth.bytes()) {
            Some(t) => t,
            None => return false,
        };
        // the mission of that name among MISSION0, MISSION1, ... (counted up from 0 until a section is missing)
        let mut n = 0;
        loop {
            let mut nb = Sb::new();
            nb.s(text!("MISSION")).i(n);
            let sec = ct.sec(0, nb.bytes());
            if sec == 0 {
                break;
            }
            if ct.get(sec, text!("missionname")) == Some(mission) {
                file = ct.get(sec, text!("missionfile")).unwrap_or(b"");
                break;
            }
            n += 1;
        }
    }
    if file.is_empty() {
        return false;
    }
    // `maps/<missionfile>` with its extension replaced by `.OTA`
    let stem = match file.iter().rposition(|&c| c == b'.') {
        Some(p) => &file[..p],
        None => file,
    };
    let mut op = Sb::new();
    op.s(text!("maps/")).s(stem).s(text!(".OTA"));
    let ot = match crate::tdf::load_tmp(op.bytes()) {
        Some(t) => t,
        None => return false,
    };
    let gh = ot.sec(0, text!("GlobalHeader"));
    if gh == 0 {
        return false;
    }
    let brief = ot.get(gh, text!("brief")).unwrap_or(b"");
    if brief.is_empty() {
        return false;
    }
    let mut tp = Sb::new();
    tp.s(text!("camps/briefs/")).s(brief).s(text!(".TXT"));
    let (p, len) = match crate::fs::read_tmp(tp.bytes()) {
        Some(v) => v,
        None => return false,
    };
    let t = s();
    let len = len.min(TXT_CAP);
    copy(t.txt.as_mut_ptr() as usize, p, len);
    t.txt[len] = 0;
    // the text's font is the side's (font number side + 1); the labels and the text region take it
    let side = t.br_side.max(0).min(1);
    let fname: &[u8] = if side == 0 { text!("armfont") } else { text!("corefont") };
    if let Some(i) = gui::find_exact(l, text!("TextRegion")) {
        gad(l, i).fontnum = side + 1;
    }
    let font = match crate::fnt::open(fname) {
        Some(f) => f,
        None => return false,
    };
    let wd = match gui::find_exact(l, text!("TextRegion")) {
        Some(i) => gad(l, i).w,
        None => 360,
    };
    let tmp = core::slice::from_raw_parts_mut(tmp_alloc(WRAP_CAP + 8) as *mut u8, WRAP_CAP + 8);
    let n = word_wrap(&t.txt[..len], wd, tmp, &|x| font.width(x));
    t.br_wrap_n = mark_spans(sl(tmp, 0, n), &mut t.wrap) as i32;
    t.br_text = 1;
    true
}

/// 4.B.7.1, step 3: the wrapped text is copied again; a `&` toggles "inside a span"; where a line feed occurs inside a span the byte
/// before it becomes `&`, `\r\n` is written, then `&` and the colour letter of the span's opening `&` again.
#[inline(never)]
unsafe fn mark_spans(w: &[u8], out: &mut [u8]) -> usize {
    let mut o = 0usize;
    let mut inspan = false;
    let mut letter = 0u8;
    for idx in 0..w.len() {
        if o + 6 >= WRAP_CAP {
            break;
        }
        let c = w[idx];
        if c == b'&' {
            if !inspan {
                inspan = true;
                letter = if idx + 1 < w.len() { w[idx + 1] } else { 0 };
            } else {
                inspan = false;
            }
            out[o] = c;
            o += 1;
        } else if c == 10 && inspan {
            if o > 0 {
                out[o - 1] = b'&';
            }
            out[o] = 13;
            out[o + 1] = 10;
            out[o + 2] = b'&';
            out[o + 3] = letter;
            o += 4;
        } else {
            out[o] = c;
            o += 1;
        }
    }
    out[o] = 0;
    o
}

/// The byte index where the line `line_no`'s page starts: the first line of page p is the line after the (p n)-th line feed of the marked
/// text (counted from 1), the start for p = 0; None when there is no such line feed.
#[inline(never)]
fn page_start(w: &[u8], p: i32, n: i32) -> Option<usize> {
    if p <= 0 {
        return Some(0);
    }
    let want = (p * n) as usize;
    let mut seen = 0usize;
    for (i, &c) in w.iter().enumerate() {
        if c == 10 {
            seen += 1;
            if seen == want {
                return Some(i + 1);
            }
        }
    }
    None
}

/// The page rule of 4.B.7.2 (at the opening and on each `More` click): the page number goes up by one (to 0 when that page does not
/// exist), `MOREBAR` takes its text and colour, the gadgets of the previous page are dropped and the blink words cleared, and one label
/// is added for each of the `n` lines of the page.
#[inline(never)]
unsafe fn brief_page(l: &mut Layer) {
    let t = s();
    let side = t.br_side.max(0).min(1);
    let fname: &[u8] = if side == 0 { text!("armfont") } else { text!("corefont") };
    let height = match crate::fnt::open(fname) {
        Some(f) => f.height,
        // the FNT file's first byte (4.B.6.1: armfont 17, corefont 14)
        None => {
            if side == 0 {
                17
            } else {
                14
            }
        }
    };
    let d = height + 2;
    let (tx, ty, region_h) = match gui::find_exact(l, text!("TextRegion")) {
        Some(i) => (gad(l, i).x, gad(l, i).y, gad(l, i).h),
        None => (24, 0, 148),
    };
    // 4.D.8: the line labels are at the region's x + 5 and are as wide as the layer allows (the width -1 rule)
    let lx = tx + 5;
    // n = floor(148 / d) lines to a page (a loop: no division, so no check)
    let mut n = 1;
    while (n + 1) * d <= region_h {
        n += 1;
    }
    let wtxt = core::slice::from_raw_parts(t.wrap.as_ptr(), t.br_wrap_n as usize);
    t.br_page += 1;
    let start = match page_start(wtxt, t.br_page, n) {
        Some(p) => p,
        None => {
            t.br_page = 0;
            0
        }
    };
    // the bar
    let more = page_start(wtxt, t.br_page + 1, n).is_some();
    if let Some(i) = gui::find_exact(l, text!("MOREBAR")) {
        let bar: &[u8] = if more {
            text!("MORE...")
        } else if t.br_page > 0 {
            text!("BACK TO START")
        } else {
            b""
        };
        gui::set_text(l, i, bar, false);
        gad(l, i).colorf = BRIEF_COLORS[(side * 4 + 1) as usize] as i32;
    }
    gui::w().changed = 1;
    // the gadgets of the previous page are dropped, the blink words cleared
    l.ngad = t.br_base;
    t.blink_n = 0;
    let mut at = start;
    for k in 0..n {
        let y = ty + d / 2 + k * d;
        let wl = wtxt.len();
        let from = at.min(wl);
        let end = match sl(wtxt, from, wl).iter().position(|&c| c == 10) {
            Some(p) => from + p,
            None => wl,
        };
        add_line(l, sl(wtxt, from, end), lx, y, side);
        at = if end < wl { end + 1 } else { wl };
    }
}

/// One line label of a page (4.B.7.2, step 4) and the blink words of its spans.
#[inline(never)]
unsafe fn add_line(l: &mut Layer, line: &[u8], lx: i32, y: i32, side: i32) {
    if (l.ngad as usize) >= gui::MAX_GAD {
        return;
    }
    let mut buf = [0u8; 128];
    let mut o = 0usize;
    let mut inspan = false;
    let fname: &[u8] = if side == 0 { text!("armfont") } else { text!("corefont") };
    let font = crate::fnt::open(fname);
    let mut i = 0usize;
    while i < line.len() && o < 127 {
        let c = line[i];
        if c == b'&' {
            if inspan {
                // a `&` inside a span closes it: the `&` is dropped
                inspan = false;
                i += 1;
                continue;
            }
            if i + 1 < line.len() && line[i + 1].is_ascii_alphabetic() {
                // opens a span: the two bytes are dropped, the letter picks the colour, a blink word is added
                let ix = side * 4
                    + match line[i + 1] {
                        b'R' => 3,
                        b'Y' => 2,
                        b'G' => 1,
                        _ => 3,
                    };
                let col = BRIEF_COLORS[ix as usize] as i32;
                inspan = true;
                let rest = sl(line, i + 2, line.len());
                let e = rest.iter().position(|&c| c == b'&').unwrap_or(rest.len()).min(127);
                let x = lx + font.map(|f| f.width(sl(&buf, 0, o))).unwrap_or(0);
                add_blink(sl(rest, 0, e), x, y, col);
                i += 2;
                continue;
            }
        }
        buf[o] = c;
        o += 1;
        i += 1;
    }
    let Some(k) = new_gadget(l) else { return };
    let g = gad(l, k);
    g.kind = K_LABEL;
    g.set_name(text!("TextRegion"));
    // 4.B.7.2 with this layer's numbers: x the region's x + 5, width the layer's width - x - 5, height 15, `attribs` 0x411, the side's
    // font number, the body colour
    g.x = lx;
    g.y = y;
    g.w = l.w - lx - 5;
    g.h = 15;
    g.attribs = 0x411;
    g.fontnum = side + 1;
    g.colorf = BRIEF_COLORS[(side * 4) as usize] as i32;
    cp(g.text.as_mut_ptr(), &buf, o);
    g.tlen = o as i32;
}

/// A blink word (4.B.7.3): at most 15; phase 0, next toggle = 30 PA + the menu tick; periods 1.0 and 0.25, colours the span's and 94.
#[inline(never)]
unsafe fn add_blink(txt: &[u8], x: i32, y: i32, col: i32) {
    let t = s();
    if t.blink_n >= 15 {
        return;
    }
    let b = &mut *t.blink.as_mut_ptr().add(t.blink_n as usize);
    let n = txt.len().min(127);
    b.text = [0; 128];
    cp(b.text.as_mut_ptr(), txt, n);
    b.x = x;
    b.y = y;
    b.ca = col;
    b.cb = 94;
    b.pa = 1.0;
    b.pb = 0.25;
    b.phase = 0;
    b.next = 30.0f32 * b.pa + (gui::w().clock as f32);
    t.blink_n += 1;
}

#[inline(never)]
unsafe fn brief_selected(l: &mut Layer, gi: usize) -> bool {
    let gd = &*gad(l, gi);
    if name_eq(gd, text!("OK")) {
        play_opt();
        return false;
    }
    if name_eq(gd, text!("TextRegion")) || name_eq(gd, text!("MOREBAR")) {
        play_opt();
        if s().br_text != 0 {
            brief_page(l);
        }
        gui::w().changed = 1;
    }
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The hooks nothing here uses.

/// Before a selected gadget of the top layer is handled (the update's step 9), and the keys the layer left.
pub unsafe fn hook_select(_l: &mut Layer) {}
/// A click changed the selection of a list.
pub unsafe fn list_changed(_l: &mut Layer, _gi: usize) {}
