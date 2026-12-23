//! The in-game dialogs (interface spec 4.8): the pause, the options menu (F2) with its panel and pages, the exit menu and the yes-or-no
//! question, the tab menu, the share dialog and the chat line.

use crate::gui::{self, Layer, LK_EXIT, LK_OPT, LK_PREFS, LK_SHARE, LK_TAB, LK_TALK, LK_WATCH, LK_YESNO, M_CENTRED, M_DIM, M_NOBG, M_VIEWCENTRED};
use crate::mem::*;
use crate::ui::{self, u};
use crate::view::*;
use crate::{a_msg, display, interface, send};

pub const R_DLG: usize = R_UI + 0x3_8000;

#[repr(C)]
pub struct D {
    // the option values (4.8, "Words used"); the message lines and the text scroll are the battle part's (`a.text_lines`)
    pub scroll_speed: i32,
    pub shading: i32,
    pub antialias: i32,
    pub shadows: i32,
    pub unit_shadows: i32,
    pub feature_shadows: i32,
    pub gamma: i32,
    pub fog_dither: i32,
    // the backup taken when the options panel opens
    pub b_lines: i32,
    pub b_scroll: i32,
    pub b_speed: i32,
    pub b_ss: i32,
    pub b_itype: i32,
    pub b_uc: i32,
    pub b_uct: i32,
    // the sound and music options (frontend spec 4.D.2): the effects volume, the sound mode, the speech switch and the unit chat
    // levels are the sound part's (`crate::OPT_*`)
    pub ack_fx: i32,
    pub build_fx: i32,
    pub music_vol: i32,
    pub cd_music: i32,
    pub play_order: i32,
    pub locked_track: i32,
    /// The music page's selected track (frontend spec 4.D.5, "The selected track and the page's check").
    pub sel_track: i32,
    pub b_effects: i32,
    pub b_ack: i32,
    pub b_build: i32,
    pub b_mode: i32,
    pub b_mvol: i32,
    pub b_cd: i32,
    /// The category of each track (frontend spec 4.D.2) and its backup: the page shows track 0's.
    pub cat: [u8; 104],
    pub b_cat: [u8; 104],
    pub b_order: i32,
    pub b_locked: i32,
    pub b_shading: i32,
    pub b_aa: i32,
    pub b_shadows: i32,
    pub b_ushadows: i32,
    pub b_fshadows: i32,
    pub b_gamma: i32,
    pub b_fog: i32,
    // the light bar
    pub lb_on: i32,
    pub lb_x: i32,
    pub lb_l: i32,
    pub lb_y: i32,
    pub lb_a: i32,
    pub exit_intent: i32,
    pub share_n: i32,
    pub share_player: [i32; 10],
    /// The names of the share dialog's list: ten rows of 32 bytes, made again at each opening.
    pub share_rows: [u8; 320],
    pub init: i32,
    /// The picture target of the unit information dialog at each stack index (NUL ended, empty for none).
    pub uinfo_pic: [[u8; 64]; gui::MAX_LAYERS],
}

#[inline(always)]
pub fn d() -> &'static mut D {
    unsafe { &mut *(R_DLG as *mut D) }
}

const _: () = assert!(core::mem::size_of::<D>() < 0x7FE0);

#[inline(never)]
pub unsafe fn load() {
    zero(R_DLG, core::mem::size_of::<D>());
    let t = d();
    t.scroll_speed = 32;
    t.ack_fx = 1;
    t.build_fx = 1;
    t.music_vol = 32;
    t.cd_music = 1;
    t.play_order = 4;
    t.locked_track = 1;
    t.cat[0] = 1;
    t.cat[1] = 0;
    t.shading = 1;
    t.antialias = 1;
    t.shadows = 1;
    t.unit_shadows = 1;
    t.feature_shadows = 1;
    t.gamma = 12;
    t.init = 1;
}

fn play(n: &[u8]) {
    unsafe { crate::request_named(n, -585) }
}

#[inline(never)]
pub unsafe fn game_type() -> u32 {
    let v = g().view;
    if v == 0 {
        0
    } else {
        r8(v + V_GAME_TYPE)
    }
}

/// The pause request (4.8.1): `Pause` is called each time it changes.
#[inline(never)]
pub unsafe fn set_pause(on: bool) {
    let s = u();
    if (s.pause_req != 0) != on {
        s.pause_req = on as i32;
        interface::Pause(on as i32);
    }
}

pub unsafe fn key_pause() {
    let s = u();
    set_pause(s.pause_req == 0);
}

// ---------------------------------------------------------------------------------------------------------------------
// The codes that come before the top layer's update (4.8.2).

#[inline(never)]
pub unsafe fn pre_update_rules() {
    let s = u();
    let k = match ui::key_head() {
        Some(k) => k,
        None => return,
    };
    if k == 214 {
        ui::key_pop();
        return;
    }
    if k == 126 && s.debug_keys != 0 {
        ui::key_pop();
        return;
    }
    if s.options_flag != 0 && k == 227 {
        ui::key_pop();
        crate::side::back_to_main();
        s.options_flag = 0;
        let gt = game_type();
        if gt == 1 || gt == 2 {
            set_pause(false);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The options menu (4.8.2).

#[inline(never)]
pub unsafe fn open_options() {
    let s = u();
    if s.options_flag != 0 {
        return;
    }
    s.options_flag = 1;
    if !gui::open(b"ARMOPT.GUI", M_DIM, LK_OPT) {
        s.options_flag = 0;
        return;
    }
    let gt = game_type();
    if let Some(l) = gui::top() {
        if gt == 3 {
            for nm in [&b"SAVEGAME"[..], b"LOADGAME"] {
                if let Some(i) = gui::find_exact(l, nm) {
                    gui::gray(l, i);
                }
            }
        }
        if gt == 2 || gt == 3 {
            if let Some(i) = gui::find_exact(l, b"MISSION") {
                gui::set_text(l, i, b"Settings", true);
            }
        }
        gui::w().key_commands = 1;
        l.kbmode = 1;
        ui::target_layer(l);
        gui::redraw(l, true, false);
    }
    if gt == 1 || gt == 2 {
        set_pause(true);
    }
    crate::music::pause();
}

/// The owner's close rule of the layer at stack index `idx` (4.3.4).
#[inline(never)]
pub unsafe fn on_close(idx: usize) {
    let l = gui::layer(idx);
    match l.owner {
        LK_OPT => {
            gui::w().key_commands = 0;
            lightbar_stop(false);
            let gt = game_type();
            if gt == 1 || gt == 2 {
                set_pause(false);
            }
            u().options_flag = 0;
            crate::music::resume();
        }
        LK_PREFS => {
            if !l.is(b"PREFS.GUI") {
                // a page closes: the options flag turns off (QD1)
                u().options_flag = 0;
            }
            if l.is(b"MUSICRT.GUI") {
                crate::music::page_close(false);
            }
            lightbar_stop(true);
        }
        LK_EXIT | LK_YESNO | LK_TAB | LK_SHARE => {
            match l.owner {
                LK_TAB => {
                    gui::w().key_commands = 0;
                    u().tab_open = 0;
                }
                LK_SHARE => {
                    u().share_open = 0;
                    d().share_n = 0;
                }
                LK_YESNO => {
                    // another question (a close request over one) may still be open
                    u().yesno_open = question_open(idx) as i32;
                }
                _ => {}
            }
        }
        LK_TALK => {
            u().chat_open = 0;
        }
        gui::LK_UINFO => crate::uinfo::on_close(idx),
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The options panel (4.8.3).

/// The visual options live in the battle view's state (the console lines set them there); the panel reads them back before it
/// uses its copies (4.8.3, "The visual page").
#[inline(never)]
unsafe fn sync_live() {
    let t = d();
    t.shadows = crate::pic::shadows_on() as i32;
    t.unit_shadows = crate::pic::tshadows_on() as i32;
    t.feature_shadows = crate::b::feature_shadows() as i32;
    t.fog_dither = crate::b::dither() as i32;
}

#[inline(never)]
unsafe fn backup_values() {
    sync_live();
    let t = d();
    let a = crate::a::st();
    t.b_lines = a.text_lines;
    t.b_scroll = a.text_scroll;
    t.b_speed = a.speed_held;
    t.b_ss = t.scroll_speed;
    t.b_itype = u().itype;
    t.b_uc = crate::OPT_CHAT;
    t.b_uct = crate::OPT_TEXT;
    t.b_effects = crate::OPT_EFFECTS;
    t.b_ack = t.ack_fx;
    t.b_build = t.build_fx;
    t.b_mode = crate::OPT_MODE;
    t.b_mvol = t.music_vol;
    t.b_cd = t.cd_music;
    t.b_cat = t.cat;
    t.b_order = t.play_order;
    t.b_locked = t.locked_track;
    t.b_shading = t.shading;
    t.b_aa = t.antialias;
    t.b_shadows = t.shadows;
    t.b_ushadows = t.unit_shadows;
    t.b_fshadows = t.feature_shadows;
    t.b_gamma = t.gamma;
    t.b_fog = t.fog_dither;
}

#[inline(never)]
unsafe fn apply_visuals() {
    let t = d();
    crate::pic::set_shadows(t.shadows != 0);
    crate::pic::set_tshadows(t.unit_shadows != 0);
    crate::b::set_feature_shadows(t.feature_shadows != 0);
    crate::b::set_dither(t.fog_dither != 0);
}

pub unsafe fn shading_off() -> bool {
    d().shading == 0
}
pub unsafe fn antialias_off() -> bool {
    d().antialias == 0
}

#[inline(never)]
unsafe fn open_panel() {
    // 1. FLIPSURFACE holds the options menu layer's pixels as they stand
    let opt = match gui::find_layer(b"ARMOPT.GUI") {
        Some(i) => i,
        None => return,
    };
    let (ow, oh, oy) = {
        let l = gui::layer(opt);
        if l.has_tgt == 0 {
            return;
        }
        (l.w, l.h, l.y)
    };
    display::TargetCreate(cs(b"FLIPSURFACE"), ow, oh);
    display::PictureFromTarget(cs(b"FLIPSURFACE"), cs(b"ARMOPT.GUI"), 0, 0, ow - 1, oh - 1);
    display::Target(cs(b"FLIPSURFACE"));
    display::Pixels(0, 0, cs(b"FLIPSURFACE"));
    // 2. BKUPSURFACE takes the screen
    display::TargetCreate(cs(b"BKUPSURFACE"), 300, crate::screen::MENU_H);
    display::Target(cs(b"BKUPSURFACE"));
    display::Blit(cs(b"screen"), 0, 0);
    // 3. the light bar starts
    let t = d();
    t.lb_on = 1;
    t.lb_x = 0;
    t.lb_l = ow - 1;
    t.lb_y = oy;
    t.lb_a = 0;
    // 4. PREFS.GUI opens
    let s = u();
    s.options_flag = 1;
    if gui::open(b"PREFS.GUI", M_NOBG, LK_PREFS) {
        gui::w().key_commands = 1;
        let gt = game_type();
        if let Some(l) = gui::top() {
            l.kbmode = 1;
            ui::target_layer(l);
            gui::redraw(l, false, false);
        }
        if gt == 1 || gt == 2 {
            set_pause(true);
        }
        play(b"PANEL");
        backup_values();
    }
}

/// The light bar stops: on a page opening and on the panel's close the saved screen goes back and both targets are freed.
#[inline(never)]
unsafe fn lightbar_stop(blit_back: bool) {
    let t = d();
    if t.lb_on == 0 {
        return;
    }
    t.lb_on = 0;
    if blit_back {
        display::Target(cs(b"screen"));
        display::Blit(cs(b"BKUPSURFACE"), 0, 0);
    }
    display::TargetFree(cs(b"BKUPSURFACE"));
    display::TargetFree(cs(b"FLIPSURFACE"));
}

/// Each frame while the light bar runs, after the layers are blitted (4.8.3).
#[inline(never)]
pub unsafe fn light_bar() {
    let t = d();
    if t.lb_on == 0 {
        return;
    }
    let old = t.lb_x;
    if t.lb_x < 277 {
        t.lb_x += 21;
        if t.lb_x >= 277 {
            t.lb_x = 277;
            play(b"OPTIONS");
        }
    }
    if t.lb_x > t.lb_l && old < t.lb_l {
        display::Target(cs(b"FLIPSURFACE"));
        display::Sprite(cs(b"anims/commongui.gaf:LIGHTBAR:2:0,0"), 0, 0);
    }
    if t.lb_x < t.lb_l {
        t.lb_a += 6;
    } else {
        t.lb_a = (t.lb_a - 6).max(0);
    }
    display::Target(cs(b"screen"));
    let (x, l, y, a) = (t.lb_x, t.lb_l, t.lb_y, t.lb_a);
    let yb = crate::screen::MENU_H - 1;
    let corners: [i32; 8] = if x <= l {
        [x, y - a, 127, y, 127, yb, x, yb]
    } else {
        [l, y, x, y - a, x, yb, l, yb]
    };
    let src: [i32; 8] = [1, 1, 127, 1, 127, 351, 1, 351];
    let c = tmp_alloc(64);
    for k in 0..8 {
        wi32(c + k * 4, corners[k]);
        wi32(c + 32 + k * 4, src[k]);
    }
    display::Quad(cs(b"target:FLIPSURFACE"), c as i32, (c + 32) as i32);
    if x > l && x < 277 {
        t.lb_x += 1;
    }
    gui::w().changed = 1;
}

// ---------------------------------------------------------------------------------------------------------------------
// The sliders' values (4.8.6, "A slider's value").

#[inline(never)]
unsafe fn slider_value(g: &gui::Gadget) -> i32 {
    if g.range <= 1 {
        return 0;
    }
    let k = g.knob as f32;
    let r = (g.range - 1) as f32;
    let top = g.top as f32;
    let q = k / r;
    (q * top) as i32
}

#[inline(never)]
unsafe fn knob_from_value(g: &mut gui::Gadget, v: i32, top: i32) {
    g.top = top;
    let v = v.min(top).max(0);
    let r = (1.0f32 / top as f32) as f32;
    let f = (v as f32) * ((g.range - 1) as f32) * r;
    let mut k = f as i32;
    if f != (k as f32) {
        k += 1;
    }
    g.knob = k as i16 as i32;
}

// ---------------------------------------------------------------------------------------------------------------------
// The speed page and the visual page.

/// Opens the page `file` over the options panel (4.8.3).
unsafe fn open_page(file: &[u8]) {
    u().options_flag = 1;
    open_page_layers(file);
    // the saved screen goes back after the page's items (4.8.3: `view-shadow-again`, frame 31)
    lightbar_stop(true);
}

#[inline(never)]
unsafe fn open_page_layers(file: &[u8]) {
    if !gui::open(b"PREFS.GUI", M_NOBG, LK_PREFS) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    gui::lose_targets(l);
    // the panel widens by 150 and gains a sub-panel PANEL
    let h = l.h;
    l.w += 150;
    let n = l.ngad as usize;
    if n < gui::MAX_GAD {
        let g = gui::gad(l, n);
        *g = core::mem::zeroed();
        g.kind = gui::K_SUBPANEL;
        g.set_name(b"PANEL");
        g.x = 128;
        g.y = 0;
        g.w = 150;
        g.h = h;
        g.active = 1;
        g.laid = 1;
        l.ngad += 1;
    }
    // the music page merges with the no-background mode as well (frontend spec 4.D.5; `ui-options-music-page`, frame 14: no tile in the
    // opening's full draw)
    let mode = if file.starts_with(b"MUSIC") { gui::M_MERGE | gui::M_NOBG } else { gui::M_MERGE };
    if !gui::open(file, mode, LK_PREFS) {
        return;
    }
    gui::w().key_commands = 1;
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    // the panel's radio button of the page is pressed
    let name: &[u8] = if file.starts_with(b"SPEED") {
        b"SPEEDS"
    } else if file.starts_with(b"SOUND") {
        b"SOUND"
    } else if file.starts_with(b"MUSIC") {
        b"MUSIC"
    } else {
        b"VISUALS"
    };
    if let Some(i) = gui::find_exact(l, name) {
        gui::set_status(l, i, 1);
    }
    for i in 0..l.ngad as usize {
        let g = gui::gad(l, i);
        if g.kind == gui::K_LABEL {
            g.attribs |= 8;
        }
    }
    l.kbmode = 1;
    set_controls(l);
    ui::target_layer(l);
    gui::redraw(l, true, false);
    // each slider's change rule runs once (the visual page's run none)
    let rules: &[&[u8]] = if file.starts_with(b"SPEED") {
        &[b"GAME", b"SCREEN", b"MAXLINES", b"TXTSCROL"]
    } else if file.starts_with(b"SOUND") {
        &[b"FXVOL"]
    } else {
        &[]
    };
    for nm in rules {
        if let Some(i) = gui::find_exact(l, nm) {
            slider_changed(l, i);
        }
    }
}

/// The controls of a page from the option values.
#[inline(never)]
unsafe fn set_controls(l: &Layer) {
    sync_live();
    let t = d();
    let a = crate::a::st();
    let set = |nm: &[u8], v: i32, top: i32| {
        if let Some(i) = gui::find_exact(l, nm) {
            knob_from_value(gui::gad(l, i), v, top);
        }
    };
    set(b"GAME", a.speed_held, 21);
    set(b"SCREEN", t.scroll_speed, 65);
    set(b"MAXLINES", a.text_lines, 30);
    set(b"TXTSCROL", a.text_scroll, 20);
    set(b"GAMMA", t.gamma.min(20), 20);
    let stage = |nm: &[u8], v: i32| {
        if let Some(i) = gui::find_exact(l, nm) {
            gui::gad(l, i).stage = v;
        }
    };
    set(b"FXVOL", crate::OPT_EFFECTS, 64);
    set(b"MUSICVOL", t.music_vol, 64);
    stage(b"MODE", crate::OPT_MODE);
    stage(b"SPEECH", if crate::OPT_SPEECH != 0 { crate::OPT_CHAT / 5 } else { 0 });
    stage(b"NOTRAK", t.cd_music);
    stage(b"TRACKMODE", t.play_order - 1);
    sound_gadgets(l);
    music_gadgets(l);
    if l.is(b"MUSICRT.GUI") {
        music_open(l);
    }
    stage(b"LEFTCLICK", u().itype);
    stage(b"UNITCHAT", crate::OPT_TEXT / 5);
    stage(b"SHADING", t.shading);
    stage(b"ANTI", t.antialias);
    stage(b"BSHADOWS", t.feature_shadows);
}

/// The sound page's gadgets that follow the sound mode (frontend spec 4.D.5): `VOLTEXT` is active when the mode is not 0; `FXVOL`
/// (locked), `TEST` and `SPEECH` are grayed when it is 0.
#[inline(never)]
unsafe fn sound_gadgets(l: &Layer) {
    let off = crate::OPT_MODE == 0;
    if let Some(i) = gui::find_exact(l, b"VOLTEXT") {
        gui::set_active(l, i, !off);
    }
    if let Some(i) = gui::find_exact(l, b"FXVOL") {
        gui::set_locked(l, i, off as i32);
    }
    for nm in [&b"TEST"[..], b"SPEECH"] {
        if let Some(i) = gui::find_exact(l, nm) {
            gui::gad(l, i).grayed = off as i32;
        }
    }
}

/// The music page with no disc (frontend spec 4.D.5): `TRACKNUM` reads `NO DISC`; the controls follow CD music and the play order.
#[inline(never)]
unsafe fn music_gadgets(l: &Layer) {
    let t = d();
    let off = (t.cd_music == 0) as i32;
    if let Some(i) = gui::find_exact(l, b"TRACKTYPE") {
        gui::gad(l, i).grayed = (t.cd_music == 0 || t.play_order != 4) as i32;
    }
    for nm in [&b"CDPREV"[..], b"CDSTOP", b"CDPLAY", b"CDNEXT", b"TRACKMODE"] {
        if let Some(i) = gui::find_exact(l, nm) {
            gui::gad(l, i).grayed = off;
        }
    }
    if let Some(i) = gui::find_exact(l, b"MUSICVOL") {
        gui::set_locked(l, i, off);
    }
}

/// The music player's facts (frontend spec 4.D.2, "The music player's tracks"): its number of tracks and its current track. A run that
/// starts in the menus has 16 and 1 from its first frame, through its matches; a run that starts in a match has 0 and 0.
pub unsafe fn music_player() -> (i32, i32) {
    (crate::music::tracks(), crate::music::current_track())
}

/// The page's write (frontend spec 4.D.5): `TRACKTYPE`'s stage := the category of the selected track, `TRACKNUM` := `NO DISC` for 0 and else
/// the number; with the play order 3 the locked track := the selected track when that is not above the number of tracks (0, no disc).
#[inline(never)]
pub unsafe fn music_write(l: &Layer) {
    let t = d();
    let sel = t.sel_track.clamp(0, 103);
    if let Some(i) = gui::find_exact(l, b"TRACKTYPE") {
        gui::gad(l, i).stage = t.cat[sel as usize] as i32;
    }
    if let Some(i) = gui::find_exact(l, b"TRACKNUM") {
        if sel == 0 {
            gui::set_text(l, i, b"NO DISC", false);
        } else {
            let mut b = [0u8; 4];
            let n = if sel >= 100 { 3 } else if sel >= 10 { 2 } else { 1 };
            let mut v = sel;
            for k in (0..n).rev() {
                b[k] = b'0' + (v % 10) as u8;
                v /= 10;
            }
            gui::set_text(l, i, &b[..n], false);
        }
    }
    if t.play_order == 3 && sel <= music_player().0 {
        t.locked_track = sel;
    }
    gui::w().changed = 1;
}

/// The page's opening write: with the play order 3 the selected track := the locked track first.
#[inline(never)]
pub unsafe fn music_open(l: &Layer) {
    let t = d();
    if t.play_order == 3 {
        t.sel_track = t.locked_track;
    }
    music_write(l);
}

/// The page's check, in each update of the page before a selected gadget is handled (4.3.13, steps 8 and 9): the number `TRACKNUM` reads
/// against the music player's current track (0, no disc).
#[inline(never)]
pub unsafe fn music_check(l: &Layer) {
    let Some(i) = gui::find_exact(l, b"TRACKNUM") else { return };
    let mut num = 0i32;
    for &c in gui::gad(l, i).text() {
        if !c.is_ascii_digit() {
            break;
        }
        num = num * 10 + (c - b'0') as i32;
    }
    let cur = music_player().1;
    if num != cur {
        d().sel_track = cur;
        music_write(l);
    }
}

/// A click on `TRACKTYPE` with CD music on and the play order 4 (frontend spec 4.D.5): the category of the selected track becomes the
/// stage the kit stepped, and the page shows the selected track.
pub unsafe fn music_type(l: &Layer, stage: i32) {
    let t = d();
    if t.cd_music != 0 && t.play_order == 4 {
        t.cat[t.sel_track.clamp(0, 103) as usize] = stage as u8;
        music_write(l);
    }
}

/// A click on `TRACKMODE`: the play order, then the write (4.D.5).
#[inline(never)]
pub unsafe fn music_mode(l: &Layer, stage: i32) {
    let t = d();
    t.play_order = stage + 1;
    crate::music::set_order(t.play_order);
    if t.play_order == 3 {
        t.sel_track = t.locked_track;
    } else if t.play_order == 4 {
        let sel = t.sel_track.clamp(0, 103) as usize;
        if let Some(i) = gui::find_exact(l, b"TRACKTYPE") {
            gui::gad(l, i).stage = t.cat[sel] as i32;
            t.cat[sel] = gui::gad(l, i).stage as u8;
        }
    }
    music_write(l);
}

/// A slider's change rule (4.8.3): sets the option.
#[inline(never)]
pub unsafe fn slider_changed(l: &Layer, i: usize) {
    let g = &*gui::gad(l, i);
    let name = g.name();
    let v = slider_value(&g);
    let t = d();
    let a = crate::a::st();
    if name == b"GAME" {
        // 4.D.4: in watch mode the rule does nothing
        if !crate::a::page_watching() {
            game_speed_rule(v);
        }
    } else if name == b"SCREEN" {
        t.scroll_speed = v.max(1);
    } else if name == b"MAXLINES" {
        a.text_lines = v;
    } else if name == b"TXTSCROL" {
        a.text_scroll = v;
    } else if name == b"GAMMA" {
        t.gamma = v;
        crate::music::set_volume();
    } else if name == b"FXVOL" {
        crate::OPT_EFFECTS = v;
        crate::music::set_volume();
    } else if name == b"MUSICVOL" {
        t.music_vol = v;
        crate::music::set_volume();
    } else if name == b"METAL" || name == b"ENERGY" {
        share_slider(l, i);
    }
    gui::w().changed = 1;
}

#[inline(never)]
unsafe fn game_speed_rule(v: i32) {
    {
        let s = v.max(1).min(20);
        interface::Speed(s);
        crate::a::speed_asked(s);
        if v >= 21 {
            a_msg::speed_line(20, u().pass_tick);
        }
    }
}

#[inline(never)]
unsafe fn restore_backup() {
    crate::music::set_volume();
    let t = d();
    let a = crate::a::st();
    a.text_lines = t.b_lines;
    a.text_scroll = t.b_scroll;
    t.scroll_speed = t.b_ss;
    u().itype = t.b_itype;
    crate::OPT_CHAT = t.b_uc;
    crate::OPT_TEXT = t.b_uct;
    restore_sound();
    restore_music();
    t.shading = t.b_shading;
    t.antialias = t.b_aa;
    t.shadows = t.b_shadows;
    t.unit_shadows = t.b_ushadows;
    t.feature_shadows = t.b_fshadows;
    t.gamma = t.b_gamma;
    t.fog_dither = t.b_fog;
    apply_visuals();
    crate::music::set_volume();
}

/// The sound part of Cancel and of the sound page's `UNDO` (frontend spec 4.D.6; no `StopAll`, no `Loop`): the speech switch takes
/// the backup's build effects flag (D-Q1).
#[inline(never)]
unsafe fn restore_sound() {
    let t = d();
    crate::OPT_EFFECTS = t.b_effects;
    t.ack_fx = t.b_ack;
    t.build_fx = t.b_build;
    crate::OPT_SPEECH = t.b_build;
    crate::OPT_MODE = t.b_mode;
    crate::OPT_CHAT = t.b_uc;
}

#[inline(never)]
unsafe fn restore_music() {
    let t = d();
    t.play_order = t.b_order;
    // the categories are restored one place off (D-Q4): track 0's is never put back
    // tracks 1 to N only (4.7): nothing is written when N is 0
    for k in 0..crate::music::tracks().min(103) as usize {
        t.cat[k + 1] = t.b_cat[k];
    }
    crate::music::undo(t.b_order, t.b_cd, t.b_locked, t.b_mvol);
}

// ---------------------------------------------------------------------------------------------------------------------
// What a selected gadget does.

/// The panel's buttons on the panel layer (PREV, CANCEL, SPEEDS, VISUALS, SOUND, MUSIC).
#[inline(never)]
unsafe fn panel_button(name: &[u8]) -> bool {
    if name == b"PREV" {
        play(b"OPTIONS");
        // the values stay as the controls left them: nothing to do; the panel closes
        return false;
    }
    if name == b"CANCEL" {
        play(b"PREVIOUS");
        restore_backup();
        let t = d();
        interface::RestoreSpeed(t.b_speed);
        crate::a::speed_asked(t.b_speed);
        return false;
    }
    if name == b"SPEEDS" {
        play(b"OPTIONS");
        open_page(b"SPEEDSRT.GUI");
        return true;
    }
    if name == b"VISUALS" {
        play(b"OPTIONS");
        open_page(b"VISUALRT.GUI");
        return true;
    }
    if name == b"SOUND" {
        play(b"OPTIONS");
        open_page(b"SOUNDSRT.GUI");
        return true;
    }
    if name == b"MUSIC" {
        play(b"OPTIONS");
        open_page(b"MUSICRT.GUI");
        return true;
    }
    true
}

#[inline(never)]
pub unsafe fn selected(l: &Layer, gi: usize, btn: i32) -> bool {
    let name = gui::gad(l, gi).name();
    let _ = btn;
    if l.owner == LK_PREFS {
        sync_live();
    }
    match l.owner {
        LK_OPT => opt_button(name),
        LK_PREFS => prefs_button(l, gi, name),
        LK_EXIT => exit_button(name),
        LK_YESNO => yesno_button(l.intent, name),
        LK_WATCH => watch_button(name),
        LK_TAB => tab_button(name),
        LK_SHARE => share_button(l, gi, name),
        LK_TALK => talk_button(l, gi),
        gui::LK_MSGBOX => false,
        gui::LK_UINFO => crate::uinfo::selected(name),
        _ => true,
    }
}

#[inline(never)]
unsafe fn opt_button(name: &[u8]) -> bool {
    match name {
        b"PREFS" => {
            play(b"OPTIONS");
            open_panel();
            true
        }
        b"EXIT" => {
            play(b"OPTIONS");
            open_exit();
            true
        }
        b"OK" => {
            play(b"OPTIONS");
            false
        }
        b"HELP" => {
            play(b"OPTIONS");
            crate::fe_opt::open_help();
            true
        }
        b"MISSION" => {
            play(b"OPTIONS");
            if game_type() == 1 {
                crate::fe_opt::open_briefing();
            } else {
                crate::fe_opt::open_settings();
            }
            true
        }
        b"LOADGAME" => {
            play(b"OPTIONS");
            crate::fe_save::open_load();
            true
        }
        b"SAVEGAME" => {
            play(b"OPTIONS");
            crate::fe_save::open_save();
            true
        }
        _ => true,
    }
}

/// The page file a layer is (0 speed, 1 visual, 2 sound, 3 music).
#[inline(never)]
fn page_of(l: &Layer) -> usize {
    if l.is(b"SPEEDSRT.GUI") {
        0
    } else if l.is(b"SOUNDSRT.GUI") {
        2
    } else if l.is(b"MUSICRT.GUI") {
        3
    } else {
        1
    }
}

const PAGE_FILES: [&[u8]; 4] = [b"SPEEDSRT.GUI", b"VISUALRT.GUI", b"SOUNDSRT.GUI", b"MUSICRT.GUI"];

#[inline(never)]
unsafe fn prefs_button(l: &Layer, gi: usize, name: &[u8]) -> bool {
    if l.is(b"PREFS.GUI") {
        return panel_button(name);
    }
    // a page
    match name {
        b"UNDO" => {
            let page = page_of(l);
            // the sound page's `OPTIONS` is the reopened page's (`ui-options-sound-pages`, frames 57, 98 and 102); the other pages play it first
            if page != 2 {
                play(b"OPTIONS");
            }
            let t = d();
            let a = crate::a::st();
            match page {
                0 => {
                    a.text_lines = t.b_lines;
                    a.text_scroll = t.b_scroll;
                    t.scroll_speed = t.b_ss;
                    a.speed_held = t.b_speed;
                    u().itype = t.b_itype;
                    crate::OPT_CHAT = t.b_uc;
                    crate::OPT_TEXT = t.b_uct;
                }
                2 => {
                    restore_sound();
                    crate::music::set_volume();
                }
                3 => restore_music(),
                _ => {
                    t.shading = t.b_shading;
                    t.antialias = t.b_aa;
                    t.shadows = t.b_shadows;
                    t.unit_shadows = t.b_ushadows;
                    t.feature_shadows = t.b_fshadows;
                    t.gamma = t.b_gamma;
                    t.fog_dither = t.b_fog;
                    apply_visuals();
                    crate::music::set_volume();
                }
            }
            gui::close_top();
            open_page(PAGE_FILES[page]);
            if page == 0 && crate::a::page_watching() {
                // 4.D.4: in watch mode the reopened slider asks nothing; the backup's speed is put back once
                interface::RestoreSpeed(t.b_speed);
                crate::a::speed_asked(t.b_speed);
            }
            if page == 2 {
                play(b"OPTIONS");
            }
            true
        }
        b"RESTORE" => {
            let page = page_of(l);
            // the sound page's `OPTIONS` is the reopened page's (`ui-options-sound-pages`, frames 57, 98 and 102); the other pages play it first
            if page != 2 {
                play(b"OPTIONS");
            }
            let t = d();
            match page {
                0 => {
                    let a = crate::a::st();
                    a.text_lines = 10;
                    a.text_scroll = 10;
                    a.speed_held = 10;
                    t.scroll_speed = 32;
                    u().itype = 0;
                    crate::OPT_CHAT = 10;
                    crate::OPT_TEXT = 5;
                }
                2 => {
                    crate::OPT_EFFECTS = 27;
                    t.ack_fx = 1;
                    t.build_fx = 1;
                    crate::OPT_SPEECH = 1;
                    crate::OPT_MODE = 1;
                    crate::OPT_CHAT = 10;
                    crate::music::set_volume();
                }
                3 => {
                    t.play_order = 4;
                    crate::music::restore();
                }
                _ => {
                    t.shading = 1;
                    t.antialias = 1;
                    t.shadows = 1;
                    t.unit_shadows = 1;
                    t.feature_shadows = 1;
                    t.gamma = 12;
                    apply_visuals();
                    crate::music::set_volume();
                }
            }
            gui::close_top();
            open_page(PAGE_FILES[page]);
            if page == 0 && crate::a::page_watching() {
                interface::RestoreSpeed(10);
                crate::a::speed_asked(10);
            }
            if page == 2 {
                play(b"OPTIONS");
            }
            true
        }
        b"MODE" => {
            // the stage has advanced; the mode becomes it (frontend spec 4.D.5; `Loop` of `BGM` is for no match loaded)
            let mode = gui::gad(l, gi).stage;
            crate::OPT_MODE = mode;
            if mode == 0 {
                crate::stop_all();
            }
            sound_gadgets(l);
            play(b"OPTIONS");
            true
        }
        b"SPEECH" => {
            play(b"OPTIONS");
            let st = gui::gad(l, gi).stage;
            crate::OPT_SPEECH = (st != 0) as i32;
            crate::OPT_CHAT = 5 * st;
            true
        }
        b"TEST" => {
            crate::play_test_file();
            true
        }
        b"NOTRAK" => {
            play(b"OPTIONS");
            d().cd_music = gui::gad(l, gi).stage;
            crate::music::notrak();
            music_gadgets(l);
            true
        }
        b"TRACKMODE" => {
            play(b"OPTIONS");
            music_mode(l, gui::gad(l, gi).stage);
            music_gadgets(l);
            true
        }
        b"TRACKTYPE" => {
            play(b"OPTIONS");
            music_type(l, gui::gad(l, gi).stage);
            true
        }
        b"CDPREV" | b"CDSTOP" | b"CDPLAY" | b"CDNEXT" => {
            play(b"OPTIONS");
            if crate::music::disc(name) {
                music_write(l);
            }
            true
        }
        b"LEFTCLICK" => {
            play(b"OPTIONS");
            u().itype = gui::gad(l, gi).stage;
            true
        }
        b"UNITCHAT" => {
            play(b"OPTIONS");
            crate::OPT_TEXT = 5 * gui::gad(l, gi).stage;
            true
        }
        b"SHADING" | b"ANTI" | b"BSHADOWS" => {
            play(b"OPTIONS");
            let on = gui::gad(l, gi).stage;
            let t = d();
            if name == b"SHADING" {
                t.shading = on;
            } else if name == b"ANTI" {
                t.antialias = on;
            } else {
                t.shadows = on;
                t.unit_shadows = on;
                t.feature_shadows = on;
                apply_visuals();
            }
            if u().options_flag != 0 {
                crate::c::drop_pictures();
            }
            gui::w().changed = 1;
            true
        }
        b"PREV" | b"CANCEL" | b"SPEEDS" | b"VISUALS" | b"SOUND" | b"MUSIC" => {
            // the page closes, then the panel acts on that button
            gui::close_top();
            let stays = match gui::top() {
                Some(p) if p.is(b"PREFS.GUI") => {
                    // a page's own button for another page: the menu's radio button takes the press, which releases (and draws) the
                    // one of the page that closed (interface 4.11, `screen-options-1024` frames 19 and 23)
                    if matches!(name, b"SPEEDS" | b"VISUALS" | b"SOUND" | b"MUSIC") {
                        if let Some(i) = gui::find_exact(p, name) {
                            crate::gui_in::set_status_release(p, i, 1);
                        }
                    }
                    panel_button(name)
                }
                _ => true,
            };
            if !stays {
                gui::close_top();
            }
            true
        }
        _ => true,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The exit menu and the question (4.8.4).

#[inline(never)]
unsafe fn open_exit() {
    if !gui::open(b"EXITMENU.GUI", M_VIEWCENTRED | M_DIM, LK_EXIT) {
        return;
    }
    let gt = game_type();
    if let Some(l) = gui::top() {
        if gt == 1 || gt == 2 {
            if let Some(i) = gui::find_exact(l, b"RESTART") {
                gui::set_active(l, i, true);
                gui::set_text(l, i, b"Restart", true);
            }
        }
        l.kbmode = 1;
        ui::target_layer(l);
        gui::redraw(l, true, false);
    }
}

#[inline(never)]
unsafe fn exit_button(name: &[u8]) -> bool {
    play(b"OPTIONS");
    match name {
        b"MAINMENU" => {
            gui::close_top();
            d().exit_intent = 0;
            open_question();
            true
        }
        b"EXITGAME" => {
            gui::close_top();
            d().exit_intent = 1;
            open_question();
            true
        }
        b"RESTART" => {
            gui::close_top();
            crate::fe_opt::open_restart();
            true
        }
        b"CANCEL" => false,
        _ => true,
    }
}

#[inline(never)]
unsafe fn open_question() {
    u().yesno_open = 1;
    let t: &[u8] = if d().exit_intent == 0 {
        b"Surrender this battle and return to main menu?"
    } else {
        b"Surrender this battle and exit to Windows?"
    };
    if question_layer(M_VIEWCENTRED, LK_YESNO, t, false) {
        if let Some(l) = gui::top() {
            l.intent = d().exit_intent;
        }
    } else {
        // `yesno_open` stays as an open question left it
        u().yesno_open = question_open(usize::MAX) as i32;
    }
}

/// True when a question layer other than the one at stack index `except` is open.
unsafe fn question_open(except: usize) -> bool {
    (0..gui::count()).any(|i| i != except && gui::layer(i).owner == LK_YESNO)
}

/// The window's close request (4.8.4, input kind 11): the question opens with the desktop intent over whatever is open, with no
/// exit menu, no sound and no pause change. Each question keeps the intent it opened with.
#[inline(never)]
pub unsafe fn close_request() {
    d().exit_intent = 1;
    open_question();
}

/// `YESORNO.GUI` with `Yes`, `No` and the title (4.8.4, 4.8.7); `CHOICE2` is the Escape gadget and, with `enter2`, the Enter gadget
/// too (the exit question: it is also the current one); the layer's keyboard mode is on and it is redrawn.
#[inline(never)]
unsafe fn question_layer(modes: i32, owner: i32, title: &[u8], watch: bool) -> bool {
    if !gui::open(b"YESORNO.GUI", modes, owner) {
        return false;
    }
    if let Some(l) = gui::top() {
        l.kbmode = 1;
        if let Some(c2) = gui::find_exact(l, b"CHOICE2") {
            l.esc_g = c2 as i32;
            if !watch {
                l.enter_g = c2 as i32;
                l.cur = c2 as i32;
            }
        }
        if watch {
            if let Some(c1) = gui::find_exact(l, b"CHOICE1") {
                l.enter_g = c1 as i32;
            }
        }
        if let Some(i) = gui::find_exact(l, b"CHOICE1") {
            gui::set_text(l, i, b"Yes", true);
        }
        if let Some(i) = gui::find_exact(l, b"CHOICE2") {
            gui::set_text(l, i, b"No", true);
        }
        if let Some(i) = gui::find_exact(l, b"TITLE") {
            gui::set_text(l, i, title, false);
        }
        ui::target_layer(l);
        gui::redraw(l, true, false);
        if watch {
            // the text writes of the opening leave the changed flag set: the pass of the frame redraws the layer once more, and its
            // items open the next frame's list (`ui-watch-prompt`, frame 364; the same rule as the share dialog's, 4.8.6)
            gui::w().changed = 1;
        }
    }
    true
}

#[inline(never)]
unsafe fn yesno_button(intent: i32, name: &[u8]) -> bool {
    play(b"EXIT");
    match name {
        b"CHOICE1" => {
            crate::music::leave_yes(intent == 1);
            if intent == 1 {
                send::header(send::PLAYERS_LEAVE_GAME, None);
                u().quit = 1;
                true
            } else {
                // the main-menu intent: the question closes and the leave follows the pass (`ui::leave_check`)
                u().leave_req = 1;
                false
            }
        }
        b"CHOICE2" => false,
        _ => true,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The tab menu (4.8.5).

#[inline(never)]
pub unsafe fn key_tab() {
    let s = u();
    play(b"SmallButton");
    if s.tab_open != 0 {
        if gui::top_is(b"TABMENU.GUI") {
            gui::close_top();
        }
        return;
    }
    s.tab_open = 1;
    if !gui::open(b"TABMENU.GUI", M_DIM, LK_TAB) {
        s.tab_open = 0;
        return;
    }
    let v = g().view;
    if let Some(l) = gui::top() {
        // ALLIES and SHARE are active when some slot of the ten is neither a local human nor in watch mode
        let mut some = false;
        for p in 0..10usize {
            let r = v + V_PLAYERS + p * P_SIZE;
            if !(r8(r + P_TYPE) == 1 && r8(r + P_ACTIVE) != 0) {
                some = true;
            }
        }
        for nm in [&b"ALLIES"[..], b"SHARE"] {
            if let Some(i) = gui::find_exact(l, nm) {
                gui::set_active(l, i, some);
            }
        }
        if let Some(i) = gui::find_exact(l, b"CONTROL") {
            gui::set_active(l, i, true);
        }
        gui::w().key_commands = 1;
        // the tab menu's update takes no key: with its keyboard mode off the key stays in the queue for the game keys (`h` opens the
        // share dialog with the menu open: `ui-share-flag`, frame 34)
        l.kbmode = 0;
        ui::target_layer(l);
        gui::redraw(l, true, false);
    }
}

#[inline(never)]
unsafe fn tab_button(name: &[u8]) -> bool {
    match name {
        b"OPTIONS" => {
            play(b"BigButton");
            open_options();
            true
        }
        b"SHARE" => {
            play(b"BigButton");
            open_share();
            true
        }
        b"ALLIES" => {
            play(b"BigButton");
            crate::fe_save::open_allies();
            true
        }
        b"CONTROL" => {
            play(b"BigButton");
            crate::fe_save::open_control();
            true
        }
        b"CANCEL" => false,
        _ => true,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The share dialog (4.8.6).

#[inline(never)]
pub unsafe fn open_share() {
    let s = u();
    let v = g().view;
    // the players of the list
    let t = d();
    t.share_n = 0;
    for p in 0..10usize {
        let r = v + V_PLAYERS + p * P_SIZE;
        let ty = r8(r + P_TYPE);
        if r8(r + P_ACTIVE) != 0 && (ty == 2 || ty == 3) && (r16(r + P_UNIT_COUNT) != 0 || r32(r + P_UNITS_CREATED) == 0) {
            t.share_player[t.share_n as usize] = p as i32;
            t.share_n += 1;
        }
    }
    if t.share_n == 0 {
        return;
    }
    s.share_open = 1;
    if !gui::open(b"SHARE.GUI", M_DIM, LK_SHARE) {
        s.share_open = 0;
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    let ctl = r8(v + V_CONTROLLER) as usize;
    let cr = v + V_PLAYERS + ctl.min(9) * P_SIZE;
    for (nm, val) in [(&b"METAL"[..], rf32(cr + P_METAL)), (b"ENERGY", rf32(cr + P_ENERGY))] {
        if let Some(i) = gui::find_exact(l, nm) {
            let g = gui::gad(l, i);
            g.knobsize = g.h;
            g.range = g.w - g.knobsize;
            g.top = val as i32;
            g.knob = 0;
        }
    }
    if let Some(i) = gui::find_exact(l, b"PLYRLIST") {
        zero(t.share_rows.as_ptr() as usize, 320);
        let rows = t.share_rows.as_ptr() as u32;
        let g = gui::gad(l, i);
        g.rows = rows;
        g.nrows = t.share_n;
        for k in 0..t.share_n as usize {
            let p = t.share_player[k] as usize;
            let nm = cstr_at(v + V_PLAYER_NAMES + p * 32);
            for (j, &ch) in nm.iter().take(31).enumerate() {
                w8(rows as usize + k * 32 + j, ch as u32);
            }
        }
        gui::bar_from_list(l, i);
    }
    for nm in [&b"METAL#"[..], b"ENERGY#"] {
        if let Some(i) = gui::find_exact(l, nm) {
            gui::set_text(l, i, b"0", false);
        }
    }
    gui::w().changed = 1;
    l.kbmode = 1;
    ui::target_layer(l);
    gui::redraw(l, true, false);
}

#[inline(never)]
unsafe fn share_slider(l: &Layer, i: usize) {
    let g = &*gui::gad(l, i);
    let nm: &[u8] = if g.name() == b"METAL" { b"METAL#" } else { b"ENERGY#" };
    if let Some(j) = gui::find_exact(l, nm) {
        let v = slider_value(&g);
        let mut sb = Sb::new();
        sb.i(v);
        gui::set_text(l, j, sb.bytes(), false);
    }
}

#[inline(never)]
unsafe fn share_button(l: &Layer, _gi: usize, name: &[u8]) -> bool {
    match name {
        b"SHARUNIT" | b"MAPINFO" => {
            play(b"OPTIONS");
            gui::w().changed = 1;
            true
        }
        b"OK" => {
            play(b"OPTIONS");
            let v = g().view;
            let t = d();
            let li = match gui::find_exact(l, b"PLYRLIST") {
                Some(i) => i,
                None => return false,
            };
            let sel = gui::gad(l, li).sel;
            if sel >= 0 && sel < t.share_n {
                let p = t.share_player[sel as usize] as usize;
                let r = v + V_PLAYERS + p * P_SIZE;
                let ty = r8(r + P_TYPE);
                let ok = r8(r + P_ACTIVE) != 0
                    && (1..=3).contains(&ty)
                    && (r16(r + P_UNIT_COUNT) != 0 || r32(r + P_UNITS_CREATED) == 0);
                if ok {
                    let ctl = r8(v + V_CONTROLLER) as i32;
                    let val = |nm: &[u8]| -> f32 {
                        match gui::find_exact(l, nm) {
                            Some(i) => slider_value(gui::gad(l, i)) as f32,
                            None => 0.0,
                        }
                    };
                    send::transfer(ctl, p as i32, 1, val(b"METAL"), 1);
                    send::transfer(ctl, p as i32, 0, val(b"ENERGY"), 1);
                    let stage = |nm: &[u8]| gui::find_exact(l, nm).map(|i| gui::gad(l, i).stage).unwrap_or(0);
                    if stage(b"SHARUNIT") != 0 {
                        for k in 0..ui::sel_count() {
                            let id = ui::sel_at(k);
                            let ur = crate::ordercur::row(id);
                            if ur == 0 {
                                continue;
                            }
                            let cat = crate::ordercur::def_of(ur).and_then(|d| d.key(b"category")).unwrap_or(b"");
                            let commander = cat.split(|&c| c <= b' ').any(|w| eq_ci(w, b"COMMANDER"));
                            if commander || rf32(ur + U_BUILD_LEFT) != 0.0 || r16(ur + U_CARRIER) != 0 {
                                continue;
                            }
                            let carrying = {
                                let n = r32(v + V_UNIT_COUNT) as usize;
                                (0..n).any(|q| r16(v + V_UNITS + q * U_SIZE + U_CARRIER) == id + 1)
                            };
                            if carrying {
                                continue;
                            }
                            send::give_unit(id, p as i32);
                        }
                    }
                    if stage(b"MAPINFO") != 0 {
                        send::share_map(ctl, p as i32);
                    }
                }
            }
            false
        }
        b"CANCEL" => {
            play(b"Previous");
            false
        }
        _ => true,
    }
}

#[inline(never)]
pub unsafe fn key_h() {
    if game_type() != 3 {
        return;
    }
    open_share();
}

// ---------------------------------------------------------------------------------------------------------------------
// The chat line (4.7, "The chat line and Console").

#[inline(never)]
pub unsafe fn key_enter() {
    let s = u();
    play(b"SmallButton");
    if s.chat_open != 0 {
        return;
    }
    s.chat_open = 1;
    if !gui::open(b"TALK.GUI", M_DIM | M_NOBG, LK_TALK) {
        s.chat_open = 0;
        return;
    }
    if let Some(l) = gui::top() {
        if let Some(i) = gui::find_exact(l, b"TALK") {
            l.cur = i as i32;
            let ww = gui::w();
            ww.focus = i as i32;
            let g = gui::gad(l, i);
            g.caret = g.tlen;
            ui::keys_clear();
            ui::target_layer(l);
            // the send-to control is the multiplayer game's: another game draws the input twice (with its caret, then with its text
            // emptied) and leaves the control out of the redraw that follows
            if game_type() != 3 {
                gui::draw_gadget(l, i, false);
                gui::set_text(l, i, b"", false);
                gui::draw_gadget(l, i, false);
                if let Some(b) = gui::find_exact(l, b"SENDTO") {
                    gui::set_active(l, b, false);
                }
            }
            gui::redraw(l, false, false);
            ww.changed = 1;
        }
    }
}

#[inline(never)]
unsafe fn talk_button(l: &Layer, gi: usize) -> bool {
    let g = &*gui::gad(l, gi);
    let text = g.text();
    let mut line = text;
    while !line.is_empty() && line[0] == b' ' {
        line = &line[1..];
    }
    if !line.is_empty() {
        crate::a::chat_line(line);
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------------
// The question after a defeat and the watch mode notice (4.8.7, Unrecorded: no stored scenario raises the events).

/// A `SIM_EVENT_WATCH_PROMPT` for the controller: `YESORNO.GUI` with the centred and dim modes.
pub unsafe fn watch_prompt() {
    question_layer(M_CENTRED | M_DIM, LK_WATCH, b"You're out!  Continue Watching?", true);
}

#[inline(never)]
unsafe fn watch_button(name: &[u8]) -> bool {
    play(b"BigButton");
    match name {
        b"CHOICE1" => false,
        b"CHOICE2" => {
            send::header(send::PLAYERS_LEAVE_GAME, None);
            false
        }
        _ => true,
    }
}

/// The watch mode notice: the generic message box (the frontend spec's 4.F.9) with the dim mode, wrapped at 500, fitted, `OK` shown.
#[inline(never)]
pub unsafe fn watch_notice() {
    msgbox(
        b"You are placed in watch mode because you are hosting AI players which are still alive.  If you exit, they will be terminated.",
        500,
        true,
        true,
    );
}

/// Word wrap (the frontend spec's 4.F.10) in the large GAF font. Returns the length of the output in `out`; a line that holds no space
/// or hyphen to break at is left as it is (the spec's choice there is a trap: the module does not trap).
#[inline(never)]
unsafe fn wrap_text(text: &[u8], m: i32, out: &mut [u8]) -> usize {
    let font = match gui::font(false) {
        Some(f) => f,
        None => {
            let n = text.len().min(out.len());
            out[..n].copy_from_slice(&text[..n]);
            return n;
        }
    };
    let m0 = tmp_mark();
    let src = core::slice::from_raw_parts_mut(tmp_alloc(1280) as *mut u16, 640);
    let mut n = 0usize;
    let mut line_start = 0usize;
    let mut i = 0usize;
    let mut guard = 0;
    while i < text.len() && text[i] != 0 && text[i] != 255 && n + 2 < out.len() && guard < 4000 {
        guard += 1;
        let c = text[i];
        out[n] = c;
        src[n] = i as u16;
        n += 1;
        if c == b'\n' {
            line_start = n;
        }
        let next = if i + 1 < text.len() { text[i + 1] } else { 0 };
        if next == b' ' || next == b'\n' || next == b'-' {
            let w = font.width(&out[line_start..n]);
            if m <= w {
                let mut k = n;
                let mut found = None;
                while k > line_start {
                    k -= 1;
                    if out[k] == b' ' || out[k] == b'-' {
                        found = Some(k);
                        break;
                    }
                }
                if let Some(k) = found {
                    i = src[k] as usize + 1;
                    out[k] = b'\r';
                    out[k + 1] = b'\n';
                    n = k + 2;
                    line_start = n;
                    continue;
                }
            }
        }
        i += 1;
    }
    tmp_release(m0);
    n
}

/// The generic message box (the frontend spec's 4.F.9): `text`, the wrap width, whether `OK` is shown and whether the width is fitted.
#[inline(never)]
pub unsafe fn msgbox(text: &[u8], wrap: i32, shown: bool, fit: bool) {
    if !gui::open(b"MSGBOX.GUI", M_DIM, gui::LK_MSGBOX) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    // 2. the first draw is closed again
    gui::lose_targets(l);
    // 3. the text is wrapped, cut to its first 254 bytes and into lines; empty pieces are dropped
    let mk = tmp_mark();
    let buf = core::slice::from_raw_parts_mut(tmp_alloc(640) as *mut u8, 640);
    let n = wrap_text(text, wrap, buf).min(254);
    let font = gui::font(false);
    let step = font_step();
    let mut count = 0usize;
    let mut widest = 0;
    let mut starts = [(0usize, 0usize); 16];
    let mut p = 0usize;
    while p <= n && count < 16 {
        let mut e = p;
        while e < n && buf[e] != b'\n' {
            e += 1;
        }
        if e > p {
            starts[count] = (p, e.min(p + 127));
            count += 1;
            let lw = font.map(|f| f.width(&buf[p..e])).unwrap_or(0);
            if lw > widest {
                widest = lw;
            }
        }
        p = e + 1;
    }
    // 5. the panel's size and position
    let wd = if fit { 20 + widest } else { wrap };
    let ok = gui::find_exact(l, b"OK");
    let okh = ok.map(|i| gui::gad(l, i).h).unwrap_or(20);
    let ht = 25 * count as i32 + okh + 40;
    // 4. a label for each line
    let mut y = 20;
    for k in 0..count {
        let at = l.ngad as usize;
        if at >= gui::MAX_GAD {
            break;
        }
        let gd = gui::gad(l, at);
        *gd = core::mem::zeroed();
        gd.kind = gui::K_LABEL;
        gd.set_name(b"TEXT");
        gd.x = 0;
        gd.y = y;
        gd.w = wd;
        gd.h = 15;
        gd.colorf = 15;
        gd.attribs = 2;
        gd.active = 1;
        let (a, b) = starts[k];
        gd.text[..b - a].copy_from_slice(&buf[a..b]);
        gd.tlen = (b - a) as i32;
        l.ngad += 1;
        y += step;
    }
    let pg = gui::gad(l, 0);
    pg.w = wd;
    pg.h = ht;
    l.w = wd;
    l.h = ht;
    l.x = (crate::screen::w() - wd) / 2;
    l.y = (crate::screen::h() - ht) / 2;
    // 6. OK
    if let Some(i) = ok {
        if shown {
            let g = gui::gad(l, i);
            g.x = wd - g.w - 15;
            g.y = ht - g.h - 15;
            l.enter_g = i as i32;
            l.esc_g = i as i32;
        } else {
            gui::gad(l, i).active = 0;
        }
    }
    // 7. keyboard mode, the full draw again, one whole update
    l.kbmode = 1;
    gui::full_draw(l);
    gui::w().hot = -1;
    gui::w().changed = 1;
    tmp_release(mk);
    if g().view == 0 {
        // a frame of the frontend: the update is the menu's (frontend spec 4.F.9, step 7)
        crate::fe::update_plain::<true>();
    } else {
        ui::whole_update::<true>();
    }
}

/// The line step of the message box (the frontend spec's 4.F.9, step 4): the height of the display's current FNT font plus 5: 19 with
/// `comix` (the frontend's), 16 with `console` (a side's panel font, the current font after a match).
unsafe fn font_step() -> i32 {
    crate::fe::fnt_height() + 5
}
