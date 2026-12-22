//! The end of a game (frontend spec 4.F): the copy of the statistics at the ENDED frame, the end states (the fade, the choice of
//! screen), the end mission screen `ENDMSN.GUI` with its bars, and the way back to the main menu.

use crate::fe::*;
use crate::gui::{self, gad, Layer};
use crate::mem::*;
use crate::view::*;
use crate::{cap, display, ui};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Row {
    pub name: [u8; 32],
    /// kills, losses, energy produced, metal produced, energy wasted, metal wasted, score
    pub v: [i32; 7],
    pub color: i32,
    /// 1 when the first byte of the name is not 0.
    pub shown: i32,
    pub made: i32,
}

#[repr(C)]
pub struct End {
    /// The end state: -1 none, 0 to 8.
    pub state: i32,
    pub rows: [Row; 10],
    pub totals: [i32; 7],
    pub result: i32,
    pub ctrl_watching: i32,
    pub game_type: i32,
    pub tick: i32,
    pub copied: i32,
    // the fade
    pub fade_n: i32,
    pub fade_next: i32,
    pub fade_done: i32,
    // the opening of the end mission screen
    pub sub: i32,
    pub step: i32,
    pub deadline: i32,
    /// The clock of the layer's opening (the first next time of a bar is this plus 1).
    pub open_clock: i32,
    /// End state 8: 0 the updates, 1 the copy.
    pub phase8: i32,
    pub next: i32,
    pub mission: i32,
    pub status: [u8; 26],
}

#[inline(always)]
pub unsafe fn en() -> &'static mut End {
    &mut *((R_FE + 0xF_0000) as *mut End)
}

#[inline(never)]
pub unsafe fn load() {
    zero(R_FE + 0xF_0000, core::mem::size_of::<End>());
    let e = en();
    e.state = -1;
    for i in 0..25 {
        e.status[i] = b'U';
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The ENDED frame (4.F.1, 4.F.3).

/// The multipliers of the score: `killmul` and `timemul` of the mission file's `GlobalHeader`, as singles (4.F.2, gap 2).
#[inline(never)]
unsafe fn multipliers() -> (f32, f32) {
    let m = tmp_mark();
    let mut km = 0f32;
    let mut tm = 0f32;
    let mut p = Sb::new();
    p.s(b"maps/").s(cstr_at(g().map_file.as_ptr() as usize)).s(b".ota");
    if let Some(t) = crate::tdf::load_tmp(p.bytes()) {
        let gh = t.sec(0, b"GlobalHeader");
        if gh != 0 {
            if let Some(v) = t.get(gh, b"killmul") {
                km = atof(v) as f32;
            }
            if let Some(v) = t.get(gh, b"timemul") {
                tm = atof(v) as f32;
            }
        }
    }
    tmp_release(m);
    (km, tm)
}

/// Called after the draw of the frame with `PRESENTATION_MATCH_ENDED`: the copy of what the end screens read, the layers closed.
#[inline(never)]
pub unsafe fn ended() {
    let gg = g();
    let view = gg.view;
    let e = en();
    let f = fe();
    f.mode = MODE_END;
    e.state = 0;
    e.copied = 0;
    if view != 0 {
        e.game_type = r8(view + V_GAME_TYPE) as i32;
        e.tick = ri32(view + V_TICK);
        e.result = (r16(view + V_END_FLAGS) & 0x20 != 0) as i32;
        let ctrl = (r8(view + V_CONTROLLER) as usize).min(9);
        e.ctrl_watching = r8(view + V_PLAYERS + ctrl * P_SIZE + P_WATCHING) as i32;
        let (km, tm) = multipliers();
        e.totals = [10, 10, 100, 100, 100, 100, 100];
        for i in 0..10 {
            let p = view + V_PLAYERS + i * P_SIZE;
            let (active, ty, watching, uc) = (r8(p + P_ACTIVE), r8(p + P_TYPE), r8(p + P_WATCHING), r32(p + P_UNITS_CREATED));
            let r = &mut e.rows[i];
            *r = core::mem::zeroed();
            let has = (active == 1 && (1..=3).contains(&ty) && watching == 0) || uc != 0;
            if !has {
                continue;
            }
            r.made = 1;
            let nm = view + V_PLAYER_NAMES + i * 32;
            for k in 0..30 {
                r.name[k] = r8(nm + k) as u8;
            }
            let kills = ri16(p + P_KILLS);
            let losses = ri16(p + P_LOSSES);
            let tick = e.tick;
            let t = ((tick / 60) as f32 as f64 * tm as f64) as i32;
            let k = (kills as f32 as f64 * km as f64) as i32;
            let mut score = t.wrapping_add(k);
            if score < 0 {
                score = 0;
            }
            r.v = [
                kills,
                losses,
                f64::from_bits(r32(p + P_TOTAL_ENERGY_PRODUCED) as u64 | (r32(p + P_TOTAL_ENERGY_PRODUCED + 4) as u64) << 32) as i32,
                f64::from_bits(r32(p + P_TOTAL_METAL_PRODUCED) as u64 | (r32(p + P_TOTAL_METAL_PRODUCED + 4) as u64) << 32) as i32,
                f64::from_bits(r32(p + P_ENERGY_WASTED) as u64 | (r32(p + P_ENERGY_WASTED + 4) as u64) << 32) as i32,
                f64::from_bits(r32(p + P_METAL_WASTED) as u64 | (r32(p + P_METAL_WASTED + 4) as u64) << 32) as i32,
                score,
            ];
            r.color = r8(p + P_COLOR) as i32;
            r.shown = (r.name[0] != 0) as i32;
            for c in 0..7 {
                if r.v[c] > e.totals[c] {
                    e.totals[c] = r.v[c];
                }
            }
        }
        e.copied = 1;
        if e.game_type == 1 {
            crate::fe_camp::take_mission();
            crate::fe_camp::mission_result(e.result != 0);
        }
    }
    // the layers the battle left open are closed after the frame's flip; their items belong to the next frame
    cap::begin();
    while gui::count() > 0 {
        gui::close_top();
    }
    cap::end();
    gui::w().key_commands = 0;
    ui::fe_clear_input();
    f.cursor = 19;
}

// ---------------------------------------------------------------------------------------------------------------------
// The frames of the end states (4.F.4).

#[inline(never)]
pub unsafe fn frame() {
    let e = en();
    // no layer is open in the end states 0 to 6: the frame's events enter the queues and wait there, as a key pressed in the screen fade
    // waits for the glamour screen's deadline (4.F.6, "Recorded: the key")
    if e.state <= 6 {
        ui::take_events();
    }
    // the top layer is updated first, when there is one (4.F.4): states 7 and 8 do it themselves
    match e.state {
        0 => {
            if e.game_type == 3 {
                crate::fe_mp::end_state0();
                e.state = 1;
            } else {
                e.state = 2;
            }
        }
        1 => crate::fe_mp::end_state1(),
        2 => {
            e.fade_n = 10;
            e.fade_next = menu_tick(g().frame) + 1;
            e.fade_done = 0;
            e.state = 3;
        }
        3 => state3(),
        4 => e.state = 5,
        5 => state5(),
        6 => crate::fe_camp::end_state6(),
        7 => state7(),
        8 => state8(),
        _ => {}
    }
    if cap::on() {
        cap::end();
    }
}

#[inline(never)]
unsafe fn state3() {
    let e = en();
    let t = menu_tick(g().frame);
    if e.fade_done != 0 {
        e.state = 4;
        return;
    }
    if (e.fade_next as u32) < t as u32 {
        gui::target_screen();
        display::Fade(0, 0, crate::screen::w(), crate::screen::h(), e.fade_n - 29);
        e.fade_next = t + 1;
        e.fade_n -= 1;
        if e.fade_n == 0 {
            e.fade_done = 1;
        }
    }
}

/// `next` (4.F.13): game type 1 and (the result is 0, or a mission with index + 1 exists in the campaign).
unsafe fn next_flag() -> bool {
    let e = en();
    e.game_type == 1 && (e.result == 0 || crate::fe_camp::mission_exists(e.mission + 1))
}

#[inline(never)]
unsafe fn state5() {
    let e = en();
    let f = fe();
    let gt = e.game_type;
    crate::screen::set(crate::screen::MENU_W, crate::screen::MENU_H);
    match e.sub {
        0 => {
            // branches A and B (the campaign's end and the glamour screen) are chapter 4.B's data
            if gt == 1 && crate::fe_camp::end_branch() {
                return;
            }
            // the screen opened again from the briefing reads no `Outcome` picture here: the lower-case `outcome1` is cached (4.F.7)
            if !crate::fe_camp::reopening() {
                let nm: &[u8] = if gt == 1 { b"Outcome1" } else { b"Outcome0" };
                pic_request(nm, false);
            }
            blank();
            e.sub = 1;
        }
        1 => {
            blank();
            e.sub = 2;
        }
        2 => {
            let ww = gui::w();
            let _ = ww;
            gui::open(b"ENDMSN.GUI", gui::M_NOBG, gui::LK_FE);
            e.step = 0;
            e.deadline = 0;
            if let Some(l) = gui::top() {
                l.kbmode = 1;
                e.open_clock = menu_tick(g().frame);
            }
            blank();
            e.sub = 3;
        }
        _ => {
            open_screen();
            e.state = 7;
            e.sub = 0;
            let _ = f;
            // the screen opened again from the briefing goes on with the layers' copy and the first run of end state 7 (4.F.7)
            if crate::fe_camp::take_reopened() {
                gui::blit_layers_dirty();
                state7();
            }
        }
    }
}

/// Frame d of the opening (4.F.7): the screen's picture and palette, the banner, the redraw, the rows, the buttons.
#[inline(never)]
unsafe fn open_screen() {
    let e = en();
    let l = match gui::top() {
        Some(l) if l.is(b"ENDMSN.GUI") => l,
        _ => return,
    };
    let next = next_flag();
    let nm: &[u8] = if next { b"outcome1" } else { b"outcome0" };
    if let Some(i) = pic_request(nm, false) {
        let pal = fe().pc[i].pal.as_ptr() as usize;
        give_palette(pal);
        set_backdrop(l, nm);
        // the banner is drawn on the picture's own target
        let won = e.result != 0 && e.ctrl_watching == 0;
        let ban: &[u8] = if won { b"anims/igtitles.gaf:igvictory:0" } else { b"anims/igtitles.gaf:igdefeat:0" };
        let mut tn = Sb::new();
        tn.s(b"bitmaps\\").s(nm).s(b".PCX");
        display::Target(tn.ptr());
        display::Sprite(cs(ban), 320, 28);
    }
    gui::redraw(l, true, false);
    fill_rows(l);
    // the buttons
    if next {
        for n in [&b"Start"[..], b"LoadGame", b"SaveGame", b"KNOB", b"Missions", b"Difficulty", b"AdjustDiff", b"MainMenu"] {
            if let Some(i) = gui::find_exact(l, n) {
                gui::set_active(l, i, true);
            }
        }
        crate::fe_camp::end_fill_missions(l);
        if let Some(i) = gui::find_exact(l, b"Missions") {
            l.cur = i as i32;
        }
    } else if let Some(i) = gui::find_exact(l, b"MainMenu") {
        let g = gad(l, i);
        g.y = 416;
        gui::set_active(l, i, true);
        l.cur = i as i32;
    }
    l.dirty = 1;
    gui::w().changed = 1;
    // the end mission screen has finished opening (4.A.2.1, clause 4)
    crate::fe::opening_done();
}

/// The nine gadgets of each shown row (4.F.7, "Filling and enabling").
#[inline(never)]
unsafe fn fill_rows(l: &mut Layer) {
    let e = en();
    let mut y = 93;
    for i in 0..10 {
        let r = e.rows[i];
        if r.made == 0 || r.shown == 0 {
            continue;
        }
        let Some(k) = new_gadget(l) else { return };
        let g = gad(l, k);
        g.kind = gui::K_HOT;
        g.x = 16;
        g.y = y;
        g.w = 91;
        g.h = 21;
        g.attribs = 0x401;
        g.hotspot_pic = 1;
        strcopy(&mut g.pic_path, b"textures/logos.gaf");
        strcopy(&mut g.ent_name, b"32xlogos");
        g.frame_base = r.color;
        g.set_name(b"COLOR");
        let Some(k) = new_gadget(l) else { return };
        let g = gad(l, k);
        g.kind = gui::K_LABEL;
        g.x = 16;
        g.y = (20 - 12) / 2 + y;
        g.w = 90;
        g.h = 15;
        g.attribs = 2;
        g.colorf = 15;
        let nm = cstr_of(&r.name);
        let n = nm.len().min(127);
        g.text[..n].copy_from_slice(&nm[..n]);
        g.tlen = n as i32;
        g.set_name(b"NAME");
        for c in 0..7 {
            let Some(k) = new_gadget(l) else { return };
            let g = gad(l, k);
            g.kind = gui::K_PROGRESS;
            g.active = 0;
            g.x = 112 + 74 * c as i32;
            g.y = y;
            g.w = 67;
            g.h = 18;
            g.colorf = 4;
            g.colorb = 8;
            g.knob = 0;
            g.top = e.totals[c];
            g.range = r.v[c];
            g.sel = 1;
            g.mark = 0;
            let step = (r.v[c] as f32 * 0.06666667f32).max(1.0f32);
            g.knobsize = step.to_bits() as i32;
            g.set_name(b"BAR");
        }
        y += 20;
    }
}

#[inline(never)]
fn cstr_of(b: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

/// All the bars of the top layer are active and at their targets (a layer with no bar is complete).
#[inline(never)]
unsafe fn bars_complete(l: &Layer) -> bool {
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == gui::K_PROGRESS && (g.active == 0 || g.knob < g.range) {
            return false;
        }
    }
    true
}

/// Sets the bars of column `c` of every shown row active (or every column when `c` is 7).
#[inline(never)]
unsafe fn activate(l: &Layer, c: usize, all: bool) {
    let mut seen = 0usize;
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == gui::K_PROGRESS {
            if all || seen % 7 == c {
                g.active = 1;
            }
            seen += 1;
        }
    }
}

#[inline(never)]
unsafe fn state7() {
    let e = en();
    let t = menu_tick(g().frame);
    if gui::count() > 0 {
        update_end();
        // 4.F.7, "A selection in end states 7 and 8": a first update that left the end screens hands the frame to the
        // frontend's step, and the end state's step does not run at all (no key taken, no sound, no counter)
        if fe().mode != MODE_END {
            return;
        }
    }
    // a layer the second update closed leaves the rest of the step to run on what is then on top (no layer: no bar is
    // set and nothing is copied, but the key is taken and the counters go on)
    if gui::count() > 0 {
        let l = match gui::top() {
            Some(l) => l,
            None => return,
        };
        if bars_complete(l) {
            gui::w().key_commands = 1;
            set_cursor(19);
            e.state = 8;
            e.phase8 = 0;
            return;
        }
        update_plain();
        if fe().mode == MODE_END && gui::count() > 0 {
            gui::blit_layers_dirty();
        }
    }
    // a further key code taken now is the third of the frame
    let clicked = ui::key_pop().is_some();
    let skip = clicked && e.game_type != 3;
    if (e.deadline as u32) < t as u32 || skip {
        if let Some(l) = gui::top() {
            if clicked {
                activate(l, 0, true);
                play(b"ActivateAllStatBars");
            }
            let s = e.step;
            if (0..=5).contains(&s) {
                activate(l, s as usize, false);
                play(b"EndGameStatBar");
                gui::w().changed = 1;
            } else if s == 6 {
                activate(l, 6, false);
                play(b"EndGameScore");
                gui::w().changed = 1;
            }
            if clicked {
                gui::w().changed = 1;
            }
        }
        e.deadline = t + 10;
        e.step += 1;
    }
}

/// An update with its second take (4.F.4); the owner's handlers run inside.
#[inline(never)]
unsafe fn update_end() {
    let ww = gui::w();
    let k0 = ui::mq_head_kind();
    ww.fe = 1;
    ui::fe_update::<false>(menu_tick(g().frame));
    ww.fe = 0;
    ui::fe_second_take(k0);
}

#[inline(never)]
unsafe fn update_plain() {
    let ww = gui::w();
    ww.fe = 1;
    ui::fe_update::<false>(menu_tick(g().frame));
    ww.fe = 0;
}

#[inline(never)]
unsafe fn state8() {
    let e = en();
    if gui::count() == 0 {
        return;
    }
    if e.phase8 == 0 {
        update_end();
        if fe().mode != MODE_END || gui::count() == 0 {
            return;
        }
        // the second update, with no second take
        update_plain();
        e.phase8 = 1;
    } else {
        // no update takes this frame's events, so they wait in the queues for the next one
        ui::take_events();
        gui::blit_layers_dirty();
        e.phase8 = 0;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The handlers (4.F.7, "What the gadgets do") and the close.

#[inline(never)]
pub unsafe fn end_selected(l: &mut Layer, gi: usize) -> bool {
    let e = en();
    let n = gad(l, gi).name();
    gui::w().hot = -1;
    if n == b"MainMenu" { #[cfg(feature = "mp")] crate::fe_net::score_left(); // after a match between people the host program takes the session back to its menus
        play(b"BigButton");
        crate::fe::release_cursor();
        // the end values: game type 0 when the frontend's step runs (Unrecorded)
        e.game_type = 0;
        let f = fe();
        f.mode = MODE_MENUS;
        f.stage = ST_MM_BLANK;
        en().state = -1;
        return false;
    }
    if n == b"Difficulty" {
        play(b"SKirmish");
        let f = fe();
        f.difficulty = (f.difficulty + 1) % 3;
        return true;
    }
    if n == b"LoadGame" {
        play(b"BigButton");
        crate::fe_save::open_load();
        return true;
    }
    if n == b"SaveGame" {
        play(b"BigButton");
        crate::fe_save::open_save();
        return true;
    }
    if n == b"Start" || n == b"Missions" {
        play(b"BigButton");
        crate::fe::release_cursor();
        let stays = crate::fe_camp::end_start(l);
        if stays {
            // the selection of the mission failed: the layer stays and its update finds the pointer inside it, so the cursor is normal
            // (4.F.7, "What the gadgets do"; Unrecorded)
            set_cursor(19);
        }
        return stays;
    }
    true
}

/// The close of the end mission screen (4.F.7, "The close"): a frame with a blank; what the kit's close does after it belongs to the
/// next frame.
pub unsafe fn end_close(_l: &mut Layer) {
    blank();
    cap::begin();
}
