//! The skirmish screen, the map selector and the match setup (frontend spec 4.C).

use crate::fe::*;
use crate::gui::{self, gad, Gadget, Layer};
use crate::mem::*;
use crate::tdf::{self, Tdf};
use crate::display;

const MAXMAP: usize = 1024;
/// A map name is up to 255 bytes (4.C.5).
const NAMELEN: usize = 256;
/// The names of the map list, `NAMELEN` bytes each, in the listing's order.
const NAMES: usize = R_FE + 0x20_0000;
const _: () = assert!(MAXMAP * NAMELEN <= 0x4_0000);
/// The rows the selector's list shows (the kit's 32-byte rows).
const ROWS: usize = R_FE + 0x24_0000;

unsafe fn name_at(k: usize) -> &'static mut [u8; NAMELEN] {
    &mut *((NAMES + k * NAMELEN) as *mut [u8; NAMELEN])
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Slot {
    /// 0 open, 1 computer, 2 human (the values of `PresentationController`).
    pub kind: i32,
    pub side: i32,
    pub color: i32,
    pub team: i32,
    pub metal: i32,
    pub energy: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Settings {
    pub n: i32,
    pub commander_death: i32,
    pub mapping: i32,
    pub los: i32,
    pub los_type: i32,
    pub fixed: i32,
    pub diff: i32,
    /// The campaign's side (4.C.4, the entry `side`): the session's side the skirmish entry reads back.
    pub side: i32,
    pub map: [u8; NAMELEN],
    pub slots: [Slot; 10],
}

#[repr(C)]
pub struct Sk {
    pub st: Settings,
    pub op: Settings,
    /// The number of gadgets the file gave the skirmish layer.
    pub nfile: i32,
    pub click_mode: i32,
    pub list_ok: i32,
    pub n_names: i32,
    pub order: [u16; MAXMAP],
    /// 1 while the target `RADARPIC` is live.
    pub radar_live: i32,
    pub rec: [u8; 320],
    pub sides: [[u8; 24]; 10],
}

#[inline(always)]
pub unsafe fn sk() -> &'static mut Sk {
    &mut *((R_FE + 0xD_0000) as *mut Sk)
}

#[inline(never)]
pub unsafe fn load() {
    zero(R_FE + 0xD_0000, core::mem::size_of::<Sk>());
    let s = sk();
    s.st.n = 4;
    s.st.commander_death = 1;
    s.st.mapping = 1;
    s.st.los = 1;
    s.st.los_type = 1;
    s.st.fixed = 1;
    s.st.diff = 1;
    for i in 0..10 {
        s.st.slots[i] = Slot { kind: 0, side: (i % 2) as i32, color: i as i32, team: 5, metal: 1000, energy: 1000 };
    }
    s.op = s.st;
}

// ---------------------------------------------------------------------------------------------------------------------
// The maps (4.C.5): the list, the header, the schemas, the picture.

#[inline(never)]
fn cstr(b: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

/// The section `Schema <k>` of a map file: a sub-section of `GlobalHeader`; a top-level one is never looked at (4.C.5).
#[inline(never)]
unsafe fn schema(t: &Tdf, k: i32) -> u32 {
    let mut nb = Sb::new();
    nb.s(b"Schema ").i(k);
    let gh = t.sec(0, b"GlobalHeader");
    if gh != 0 {
        let s = t.sec(gh, nb.bytes());
        if s != 0 {
            return s;
        }
    }
    0
}

/// Whether the map file `maps/<base>.OTA` makes an entry of the list (4.C.5, step 2).
#[inline(never)]
unsafe fn map_listed(base: &[u8]) -> bool {
    let m = tmp_mark();
    let mut ok = false;
    let mut p = Sb::new();
    p.s(b"maps/").s(base).s(b".OTA");
    if let Some(t) = tdf::load_tmp(p.bytes()) {
        if t.sec(0, b"GlobalHeader") != 0 {
            let mut k = 0;
            loop {
                let sc = schema(&t, k);
                if sc == 0 {
                    break;
                }
                if let Some(ty) = t.get(sc, b"type") {
                    for w in [&b"Network 1"[..], b"Network 2", b"Network 3", b"Network 4"] {
                        if eq_ci(ty, w) {
                            ok = true;
                        }
                    }
                }
                k += 1;
            }
        }
    }
    tmp_release(m);
    ok
}

#[inline(never)]
fn base_of(name: &[u8]) -> &[u8] {
    let mut end = name.len();
    for (i, &c) in name.iter().enumerate() {
        if c == b'.' {
            end = i;
        }
    }
    &name[..end]
}

/// Makes the list of maps, unsorted and sorted. With `first_only` it stops at the first map that is listed (the default map name).
#[inline(never)]
unsafe fn make_list(first_only: bool) {
    let s = sk();
    if s.list_ok != 0 {
        return;
    }
    let m = tmp_mark();
    let (arr, n) = crate::fs::list(b"maps/*.ota");
    s.n_names = 0;
    for i in 0..n {
        let name = crate::fs::list_name(arr, i);
        if name == b"." || name == b".." {
            continue;
        }
        let base = base_of(name);
        if base.len() < NAMELEN && (s.n_names as usize) < MAXMAP && map_listed(base) {
            let k = s.n_names as usize;
            strcopy(name_at(k), base);
            s.n_names += 1;
            if first_only {
                break;
            }
        }
    }
    tmp_release(m);
    if first_only {
        return;
    }
    // the sorted list: a stable insertion sort by the bytes folded to lower case
    let cnt = s.n_names as usize;
    for i in 0..cnt {
        s.order[i] = i as u16;
    }
    for i in 1..cnt {
        let v = s.order[i];
        let mut j = i;
        while j > 0 && cmp_ci(cstr(name_at(s.order[j - 1] as usize)), cstr(name_at(v as usize))) == core::cmp::Ordering::Greater {
            s.order[j] = s.order[j - 1];
            j -= 1;
        }
        s.order[j] = v;
    }
    s.list_ok = 1;
}

/// The text of row `r` of the sorted list.
unsafe fn sorted_name(r: usize) -> &'static [u8] {
    let s = sk();
    cstr(name_at(s.order[r] as usize))
}

struct Header {
    desc: [u8; 128],
    mem: [u8; 32],
    np: [u8; 32],
}

/// "Loading the map `m`" (4.C.5): the header's texts; false when the file or its `GlobalHeader` is missing.
#[inline(never)]
unsafe fn load_header(name: &[u8], h: Option<&mut Header>) -> bool {
    let m = tmp_mark();
    let mut ok = false;
    let mut p = Sb::new();
    p.s(b"maps/").s(name).s(b".OTA");
    if let Some(t) = tdf::load_tmp(p.bytes()) {
        let gh = t.sec(0, b"GlobalHeader");
        if gh != 0 {
            ok = true;
            // `None`: the caller only asks whether the map loads, and holds no buffers for the texts
            if let Some(h) = h {
                strcopy(&mut h.desc, t.get(gh, b"missiondescription").unwrap_or(b"No description available"));
                strcopy(&mut h.mem, t.get(gh, b"memory").unwrap_or(b""));
                strcopy(&mut h.np, t.get(gh, b"numplayers").unwrap_or(b""));
            }
        }
    }
    tmp_release(m);
    ok
}

/// The number of start positions of the map for `p` (the highest non-open slot + 1): the schema choice of 4.C.5.
#[inline(never)]
unsafe fn start_positions(name: &[u8], p: i32) -> i32 {
    let m = tmp_mark();
    let mut p_ = Sb::new();
    p_.s(b"maps/").s(name).s(b".OTA");
    let mut taken = 0;
    if let Some(t) = tdf::load_tmp(p_.bytes()) {
        for ty in [&b"Network 1"[..], b"Network 2", b"Network 3", b"Network 4"] {
            let mut k = 0;
            loop {
                let sc = schema(&t, k);
                if sc == 0 {
                    break;
                }
                k += 1;
                match t.get(sc, b"type") {
                    Some(v) if eq_ci(v, ty) => {}
                    _ => continue,
                }
                let sp = t.sec(sc, b"specials");
                let mut c = 0;
                if sp != 0 {
                    let mut ch = t.first(sp);
                    while ch != 0 {
                        if t.is_sec(ch) {
                            if let Some(w) = t.get(ch, b"specialwhat") {
                                if starts_ci(w, b"StartPos") {
                                    c += 1;
                                }
                            }
                        }
                        ch = t.next(ch);
                    }
                }
                if c != 0 && (c == p || p == 0 || (c > taken && taken != p)) {
                    taken = c;
                }
            }
        }
    }
    tmp_release(m);
    taken
}

/// "Loading the map `m`" (4.C.5): the header and the schema choice; false when the file or its `GlobalHeader` is missing, or when no
/// `Network` schema has a start position ("Listed and loadable": the first candidate with a count that is not 0 is always taken).
#[inline(never)]
unsafe fn load_map(name: &[u8], h: Option<&mut Header>) -> bool {
    load_header(name, h) && start_positions(name, 0) != 0
}

// ---------------------------------------------------------------------------------------------------------------------
// The stored settings (4.C.4).

#[inline(never)]
unsafe fn store() {
    let s = sk();
    let n = s.op.n as usize;
    s.st.n = s.op.n;
    s.st.commander_death = s.op.commander_death;
    s.st.mapping = s.op.mapping;
    s.st.los = s.op.los;
    s.st.los_type = s.op.los_type;
    s.st.fixed = s.op.fixed;
    s.st.diff = s.op.diff;
    s.st.side = fe().side;
    s.st.map = s.op.map;
    for i in 0..n {
        s.st.slots[i] = s.op.slots[i];
    }
}

/// The campaign's start writes the side and the difficulty of the stored settings and nothing else (4.B.5.8 step 5, 4.C.4).
pub unsafe fn save_session() {
    let s = sk();
    s.st.side = fe().side;
    s.st.diff = fe().difficulty;
}

/// The options panel's `PREV` (4.D.3, Unrecorded): every entry of the stored settings is written from the session's current values.
pub unsafe fn store_all() {
    let s = sk();
    s.op.diff = fe().difficulty;
    store();
}

/// The map name of the stored settings (4.C.4): the one the skirmish screen last wrote at a successful `Start`, else the first map of the
/// unsorted list (4.C.5), made now. The campaign's start passes it as its `map` (4.B.9) and writes nothing to the settings.
pub unsafe fn settings_map() -> &'static [u8] {
    let s = sk();
    if cstr(&s.st.map).is_empty() {
        make_list(true);
        return if s.n_names > 0 { cstr(name_at(0)) } else { b"" };
    }
    cstr(&s.st.map)
}

/// The stored settings are loaded into the options (the screen is entered).
#[inline(never)]
unsafe fn enter() {
    let s = sk();
    make_list(true);
    let n = s.st.n as usize;
    s.op.n = s.st.n;
    s.op.commander_death = s.st.commander_death;
    s.op.mapping = s.st.mapping;
    s.op.los = s.st.los;
    s.op.los_type = s.st.los_type;
    s.op.fixed = s.st.fixed;
    s.op.diff = s.st.diff;
    s.op.side = s.st.side;
    // a read sets the session's side and difficulty too (4.C.4)
    fe().side = s.st.side;
    for i in 0..n {
        s.op.slots[i] = s.st.slots[i];
    }
    // the map name: the stored one, else the first map of the list
    if cstr(&s.st.map).is_empty() {
        let first = if s.n_names > 0 { cstr(name_at(0)) } else { b"" };
        strcopy(&mut s.op.map, first);
    } else {
        s.op.map = s.st.map;
    }
    // the map must load, else the first map of the list
    let mut h = Header { desc: [0; 128], mem: [0; 32], np: [0; 32] };
    let nm = cstr(&s.op.map);
    if !load_map(nm, Some(&mut h)) {
        let first = if s.n_names > 0 { cstr(name_at(0)) } else { b"" };
        strcopy(&mut s.op.map, first);
    }
    fe().difficulty = s.op.diff;
}

// ---------------------------------------------------------------------------------------------------------------------
// The screen (4.C.1).

pub unsafe fn sk_open() {
    enter();
    blank();
    fe().stage = ST_SK_FULL;
}

/// The row positions (4.C.1): step = trunc(200 / N), y0 = trunc((180 - (N - 1) step) / 2) + 79.
fn row_y(n: i32, i: i32) -> i32 {
    let step = 200 / n;
    (180 - (n - 1) * step) / 2 + 79 + i * step
}

#[inline(never)]
unsafe fn set_picture(l: &Layer, g: &mut Gadget, entry: &[u8]) {
    let sl = gui::stem_len(l);
    let stem = l.stem;
    if let Some((src, gf, e)) = gui::lookup(&stem[..sl], entry) {
        g.pic_src = src;
        g.pic_gaf = gf;
        g.pic_ent = e;
        g.nframes = e.frames as i32;
        let en = e.name();
        g.ent_name[..en.len().min(31)].copy_from_slice(&en[..en.len().min(31)]);
        g.zero_off = 0;
        g.frame_base = 0;
        if let Some(f) = e.frame(&gf, 0) {
            g.w = f.0;
            g.h = f.1;
        }
    }
}

#[inline(never)]
unsafe fn row_name(g: &mut Gadget, base: &[u8], i: i32) {
    let mut nb = Sb::new();
    nb.s(base).i(i);
    g.set_name(nb.bytes());
}

/// Adds the six gadgets of each slot below N (4.C.1, "The rows").
#[inline(never)]
unsafe fn add_rows(l: &mut Layer) {
    let n = sk().op.n;
    for i in 0..n {
        let y = row_y(n, i);
        // Player<i>
        let Some(k) = new_gadget(l) else { continue };
        let g = gad(l, k);
        g.kind = gui::K_BUTTON;
        g.x = 45;
        g.y = y;
        g.attribs = 2;
        row_name(g, b"Player", i);
        set_picture(l, g, b"skirmname");
        // Side<i>
        let Some(k) = new_gadget(l) else { continue };
        let g = gad(l, k);
        g.kind = gui::K_BUTTON;
        g.x = 163;
        g.y = y;
        g.attribs = 1;
        g.stages = 2;
        row_name(g, b"Side", i);
        set_picture(l, g, b"SIDEx");
        // Color<i>
        let Some(k) = new_gadget(l) else { continue };
        let g = gad(l, k);
        g.kind = gui::K_HOT;
        g.x = 214;
        g.y = y;
        g.w = 20;
        g.h = 20;
        g.attribs = 1;
        g.hotspot_pic = 1;
        strcopy(&mut g.pic_path, b"textures/logos.gaf");
        strcopy(&mut g.ent_name, b"32xlogos");
        row_name(g, b"Color", i);
        // Allies<i>
        let Some(k) = new_gadget(l) else { continue };
        let g = gad(l, k);
        g.kind = gui::K_HOT;
        g.x = 241;
        g.y = y;
        g.w = 40;
        g.h = 20;
        g.attribs = 1;
        g.hotspot_pic = 1;
        g.zero_off = 1;
        strcopy(&mut g.pic_path, b"anims/skirmish.gaf");
        strcopy(&mut g.ent_name, b"TEAMICONSx");
        strcopy(&mut g.help, b"Click to select an allegiance symbol.");
        row_name(g, b"Allies", i);
        // Metal<i>, Energy<i>
        for (x, nm, hp) in [
            (286, &b"Metal"[..], &b"Left click to increase metal. Right click to decrease metal."[..]),
            (337, &b"Energy"[..], &b"Left click to increase energy. Right click to decrease energy."[..]),
        ] {
            let Some(k) = new_gadget(l) else { continue };
            let g = gad(l, k);
            g.kind = gui::K_BUTTON;
            g.x = x;
            g.y = y;
            g.attribs = 0x10002;
            strcopy(&mut g.help, hp);
            row_name(g, nm, i);
            set_picture(l, g, b"skirmmet");
        }
    }
}

#[inline(never)]
unsafe fn find_row(l: &Layer, base: &[u8], i: i32) -> Option<usize> {
    let mut nb = Sb::new();
    nb.s(base).i(i);
    gui::find_exact(l, nb.bytes())
}

#[inline(never)]
fn kind_text(k: i32) -> &'static [u8] {
    match k {
        2 => b"Player",
        1 => b"Computer",
        _ => b"Open",
    }
}

/// The ally icons (4.C.1): the frame of `TEAMICONSx` of each slot.
#[inline(never)]
unsafe fn set_ally_icons(l: &Layer) {
    let s = sk();
    let n = s.op.n as usize;
    for i in 0..n {
        let t = s.op.slots[i].team;
        let mut c = 0;
        for j in 0..n {
            if s.op.slots[j].team == t && s.op.slots[j].kind != 0 {
                c += 1;
            }
        }
        let f = if c == 0 {
            10
        } else if c == 1 {
            2 * t + 1
        } else {
            2 * t
        };
        if let Some(k) = find_row(l, b"Allies", i as i32) {
            gad(l, k).frame_base = f;
        }
    }
}

/// The controls of the screen set from the options: the rows, the four stage buttons, the labels' help (4.C.1).
#[inline(never)]
unsafe fn set_controls(l: &mut Layer) {
    let s = sk();
    let n = s.op.n as usize;
    // every slot open: the first becomes human, the second a computer
    if (0..n).all(|i| s.op.slots[i].kind == 0) {
        s.op.slots[0].kind = 2;
        s.op.slots[1].kind = 1;
    }
    for i in 0..n {
        let sl = s.op.slots[i];
        let ii = i as i32;
        if let Some(k) = find_row(l, b"Player", ii) {
            gui::set_text(l, k, kind_text(sl.kind), true);
        }
        let others: [&[u8]; 5] = [b"Side", b"Allies", b"Metal", b"Energy", b"Color"];
        for o in others {
            if let Some(k) = find_row(l, o, ii) {
                gui::set_active(l, k, sl.kind != 0);
            }
        }
        if let Some(k) = find_row(l, b"Side", ii) {
            gad(l, k).stage = sl.side;
        }
        let mut nb = Sb::new();
        nb.i(sl.metal);
        if let Some(k) = find_row(l, b"Metal", ii) {
            gui::set_text(l, k, nb.bytes(), false);
        }
        let mut nb = Sb::new();
        nb.i(sl.energy);
        if let Some(k) = find_row(l, b"Energy", ii) {
            gui::set_text(l, k, nb.bytes(), false);
        }
        if let Some(k) = find_row(l, b"Color", ii) {
            gad(l, k).frame_base = sl.color;
        }
        if let Some(k) = find_row(l, b"Allies", ii) {
            gad(l, k).frame_base = 10;
        }
    }
    set_ally_icons(l);
    set_option_buttons(l);
    if let Some(k) = gui::find_exact(l, b"MapName") {
        gui::set_text(l, k, cstr(&s.op.map), false);
    }
    gui::w().changed = 1;
}

#[inline(never)]
fn help_of(which: u8, stage: i32) -> &'static [u8] {
    match (which, stage) {
        (b'S', 0) => b"Commanders are placed at pre-determined locations.",
        (b'S', _) => b"Commanders are randomly placed on the battle field.",
        (b'C', 0) => b"Game ends when commander is destroyed.",
        (b'C', _) => b"Game continues after Commander is destroyed.",
        (b'M', 0) => b"Terrain is blacked out until explored.",
        (b'M', _) => b"Terrain is visible.",
        (_, 0) => b"All mapped terrain is visible.",
        (_, 1) => b"Terrain elevations affect a unit's view.",
        _ => b"Terrain elevations do not affect a unit's view.",
    }
}

#[inline(never)]
unsafe fn los_stage() -> i32 {
    let s = sk();
    if s.op.los == 0 {
        0
    } else if s.op.los_type != 0 {
        1
    } else {
        2
    }
}

#[inline(never)]
unsafe fn set_stage(l: &Layer, name: &[u8], which: u8, stage: i32) {
    if let Some(k) = gui::find_exact(l, name) {
        let g = gad(l, k);
        g.stage = stage;
        strcopy(&mut g.help, help_of(which, stage));
    }
}

#[inline(never)]
unsafe fn set_option_buttons(l: &Layer) {
    let s = sk();
    set_stage(l, b"StartLocation", b'S', (s.op.fixed == 0) as i32);
    set_stage(l, b"CommanderDeath", b'C', (s.op.commander_death == 0) as i32);
    set_stage(l, b"Mapping", b'M', (s.op.mapping == 0) as i32);
    set_stage(l, b"LineOfSight", b'L', los_stage());
    if let Some(k) = gui::find_exact(l, b"Difficulty") {
        gad(l, k).stage = s.op.diff;
    }
}

/// The frame of the screen's opening full draw (74): the layer, the setup, the backing picture, the first redraw.
#[inline(never)]
pub unsafe fn sk_full() {
    let ww = gui::w();
    ww.key_commands = 1;
    if !gui::open(b"SKIRMISH.GUI", 0, gui::LK_FE) {
        recover_if_empty();
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    l.kbmode = 1;
    sk().nfile = l.ngad;
    add_rows(l);
    set_controls(l);
    backing_target(l, b"Skirmsetup4x.PCX");
    gui::redraw(l, true, false);
    crate::fe::opening_done();
    sk().click_mode = 0;
    key_clear();
}

// ---------------------------------------------------------------------------------------------------------------------
// The controls (4.C.2).

#[inline(never)]
unsafe fn text_of_help(l: &Layer, name: &[u8]) {
    if let Some(h) = gui::find_exact(l, b"HELPTEXT") {
        let t: &[u8] = match gui::find_exact(l, name) {
            Some(k) => gad(l, k).help_text(),
            None => b"",
        };
        gui::set_text(l, h, t, false);
    }
    gui::w().changed = 1;
}

/// The lowest colour 0 to 9 that no slot below N has (-1 when there is none).
#[inline(never)]
unsafe fn free_color() -> i32 {
    let s = sk();
    let n = s.op.n as usize;
    for c in 0..10 {
        if !(0..n).any(|i| s.op.slots[i].color == c) {
            return c;
        }
    }
    -1
}

#[inline(never)]
pub unsafe fn sk_selected(l: &mut Layer, gi: usize, _btn: i32) -> bool {
    let ww = gui::w();
    let s = sk();
    let f = fe();
    let name = gad(l, gi).name();
    // the click mode: 1 the last button-down was the left button, 2 the right; keys leave it as it was
    match ww.point_msg {
        2 | 3 => s.click_mode = 1,
        4 | 5 => s.click_mode = 2,
        _ => {}
    }
    ww.hot = -1;
    // the row of the gadget
    let row_of = |base: &[u8]| -> Option<usize> {
        if name.len() > base.len() && &name[..base.len()] == base {
            let rest = &name[base.len()..];
            if rest.len() == 1 && rest[0].is_ascii_digit() {
                return Some((rest[0] - b'0') as usize);
            }
        }
        None
    };
    if name == b"Start" {
        play(b"BIGBUTTON");
        return !start_rules(l);
    }
    if name == b"PrevMenu" {
        play(b"PREVIOUS");
        crate::fe::release_cursor();
        f.pend = P_OPEN_SINGLE_BACK;
        return false;
    }
    if let Some(i) = row_of(b"Player") {
        play(b"SKIRMISH");
        let n = s.op.n as usize;
        let kind = s.op.slots[i].kind;
        let new = match kind {
            0 => 1,
            2 => 0,
            _ => {
                if (0..n).any(|j| s.op.slots[j].kind == 2) {
                    0
                } else {
                    2
                }
            }
        };
        s.op.slots[i].kind = new;
        if let Some(k) = find_row(l, b"Player", i as i32) {
            gui::set_text(l, k, kind_text(new), true);
        }
        if new != 0 {
            // another non-open slot has the colour: the free one
            let col = s.op.slots[i].color;
            if (0..n).any(|j| j != i && s.op.slots[j].kind != 0 && s.op.slots[j].color == col) {
                let fc = free_color();
                s.op.slots[i].color = fc;
                if let Some(k) = find_row(l, b"Color", i as i32) {
                    gad(l, k).frame_base = fc;
                }
            }
        }
        for o in [&b"Side"[..], b"Allies", b"Metal", b"Energy", b"Color"] {
            if let Some(k) = find_row(l, o, i as i32) {
                gui::set_active(l, k, new != 0);
            }
        }
        set_ally_icons(l);
        ww.changed = 1;
        return true;
    }
    if let Some(i) = row_of(b"Side") {
        play(b"SKIRMISH");
        let ns = sides_count();
        s.op.slots[i].side = (s.op.slots[i].side + 1) % ns.max(1);
        return true;
    }
    if let Some(i) = row_of(b"Allies") {
        play(b"SKIRMISH");
        s.op.slots[i].team = (s.op.slots[i].team + 1) % 6;
        set_ally_icons(l);
        ww.changed = 1;
        return true;
    }
    if let Some(i) = row_of(b"Color") {
        play(b"SKIRMISH");
        if s.click_mode == 1 || s.click_mode == 2 {
            let d = if s.click_mode == 1 { 1 } else { -1 };
            let n = s.op.n as usize;
            let mut c = s.op.slots[i].color;
            loop {
                c = (c + d) % 10;
                if c == -1 {
                    c = 9;
                }
                if !(0..n).any(|j| j != i && s.op.slots[j].kind != 0 && s.op.slots[j].color == c) {
                    break;
                }
            }
            s.op.slots[i].color = c;
            if let Some(k) = find_row(l, b"Color", i as i32) {
                gad(l, k).frame_base = c;
            }
            ww.changed = 1;
        }
        return true;
    }
    for (base, is_metal) in [(&b"Metal"[..], true), (&b"Energy"[..], false)] {
        if let Some(i) = row_of(base) {
            if s.click_mode == 1 || s.click_mode == 2 {
                play(b"SKIRMISH");
                let mut v = if is_metal { s.op.slots[i].metal } else { s.op.slots[i].energy };
                if s.click_mode == 1 {
                    v = (v + 500).min(10000);
                    if v == 700 {
                        v = 500;
                    }
                } else {
                    v = (v - 500).max(200);
                }
                if is_metal {
                    s.op.slots[i].metal = v;
                } else {
                    s.op.slots[i].energy = v;
                }
                let mut nb = Sb::new();
                nb.i(v);
                gui::set_text(l, gi, nb.bytes(), false);
                ww.changed = 1;
            }
            return true;
        }
    }
    if name == b"CommanderDeath" {
        play(b"SKIRMISH");
        s.op.commander_death ^= 1;
        set_stage(l, name, b'C', (s.op.commander_death == 0) as i32);
        text_of_help(l, name);
        return true;
    }
    if name == b"StartLocation" {
        play(b"SKIRMISH");
        s.op.fixed ^= 1;
        set_stage(l, name, b'S', (s.op.fixed == 0) as i32);
        text_of_help(l, name);
        return true;
    }
    if name == b"Mapping" {
        play(b"SKIRMISH");
        s.op.mapping ^= 1;
        set_stage(l, name, b'M', (s.op.mapping == 0) as i32);
        text_of_help(l, name);
        return true;
    }
    if name == b"LineOfSight" {
        play(b"SKIRMISH");
        if s.op.los == 0 {
            s.op.los = 1;
            s.op.los_type = 1;
        } else if s.op.los_type == 1 {
            s.op.los_type = 0;
        } else {
            s.op.los = 0;
            s.op.los_type = 1;
        }
        set_stage(l, name, b'L', los_stage());
        text_of_help(l, name);
        return true;
    }
    if name == b"SelectMap" {
        play(b"SKIRMISH");
        crate::fe::release_cursor();
        f.pend = P_OPEN_SELECTOR;
        return true;
    }
    if name == b"Difficulty" {
        play(b"SKIRMISH");
        s.op.diff = (s.op.diff + 1) % 3;
        f.difficulty = s.op.diff;
        return true;
    }
    true
}

/// The number of sides in `gamedata/sidedata.tdf`.
#[inline(never)]
unsafe fn sides_count() -> i32 {
    let m = tmp_mark();
    let mut n = 0;
    if let Some(t) = tdf::load_tmp(b"gamedata/sidedata.tdf") {
        loop {
            let mut nb = Sb::new();
            nb.s(b"SIDE").i(n);
            if t.sec(0, nb.bytes()) == 0 {
                break;
            }
            n += 1;
        }
    }
    tmp_release(m);
    n
}

/// The cheat text (4.C.3): the record's end sets N.
#[inline(never)]
pub unsafe fn sk_keys(l: &mut Layer) {
    let table: [(&[u8], i32, bool); 8] = [
        (b"*IV", 4, true),
        (b"*V", 5, false),
        (b"*VI", 6, false),
        (b"*VII", 7, false),
        (b"*VIII", 8, true),
        (b"*III", 3, true),
        (b"*IX", 9, true),
        (b"*X", 10, true),
    ];
    for (pat, n, clear) in table {
        if key_ends(pat) {
            let s = sk();
            store();
            s.op.n = n;
            s.st.n = n;
            // the stored settings are loaded again
            for i in 0..n as usize {
                s.op.slots[i] = s.st.slots[i];
            }
            l.ngad = s.nfile;
            add_rows(l);
            set_controls(l);
            play(b"SKIRMISHCHEAT");
            let cur = l.cur.max(0) as usize;
            let nx = gui::nav_next(l, cur, false);
            if nx >= 0 {
                l.cur = nx;
                gui::w().focus = -1;
            }
            gui::w().changed = 1;
            if clear {
                key_clear();
            }
            return;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Start (4.C.7).

const MSG_W: i32 = 480;

/// The start rules; true when the match starts (the layer closes).
#[inline(never)]
unsafe fn start_rules(_l: &mut Layer) -> bool {
    let s = sk();
    let n = s.op.n as usize;
    let name = cstr(&s.op.map);
    if !load_map(name, None) {
        crate::fe_msg::open(b"The terrain for the selected map does not exist.", MSG_W, true, true);
        return false;
    }
    let c = (0..n).filter(|&i| s.op.slots[i].kind == 1).count() as i32;
    let hn = (0..n).filter(|&i| s.op.slots[i].kind == 2).count() as i32;
    if c < 1 || hn < 1 {
        crate::fe_msg::open(b"There must be at least one player and one computer opponent", MSG_W, true, true);
        return false;
    }
    let mut hi = 0;
    // all ten slots of the options are looked at, the ones at or above N too (4.C.5, "The schema choice")
    for i in 0..10 {
        if s.op.slots[i].kind != 0 {
            hi = i as i32 + 1;
        }
    }
    let sp = start_positions(name, hi);
    if c + 1 > sp {
        crate::fe_msg::open(b"There are too many players enabled for this map", MSG_W, true, true);
        return false;
    }
    // every non-open slot in one team, which is not 5
    let mut team = -1;
    let mut same = true;
    for i in 0..n {
        if s.op.slots[i].kind != 0 {
            if team == -1 {
                team = s.op.slots[i].team;
            } else if s.op.slots[i].team != team {
                same = false;
            }
        }
    }
    if same && team != -1 && team != 5 {
        crate::fe_msg::open(b"All players may not be in the same allied group.", MSG_W, true, true);
        return false;
    }
    // the match starts
    store();
    crate::fe::release_cursor();
    fe().pend = P_START;
    true
}

/// The frame of the click on Start, after the update: the record, `StartMatch`, the game palette and the blank (4.A.6).
#[inline(never)]
pub unsafe fn start_frame() {
    // a skirmish start resets the campaign's mission status (4.F.13)
    {
        let st = &mut crate::fe_end::en().status;
        for b in st.iter_mut() {
            *b = b'U';
        }
        st[25] = 0;
    }
    let s = sk();
    let n = s.op.n as usize;
    let rec = s.rec.as_mut_ptr() as usize;
    zero(rec, 320);
    wi32(rec, 2);
    // campaign: null; map: the options' name
    let mapp = R_FE + 0xD_0000 + core::mem::offset_of!(Sk, op) + core::mem::offset_of!(Settings, map);
    wi32(rec + 8, mapp as i32);
    wi32(rec + 12, s.op.diff);
    wi32(rec + 16, s.op.commander_death);
    wi32(rec + 20, s.op.mapping);
    wi32(rec + 24, s.op.los);
    wi32(rec + 28, s.op.los_type);
    wi32(rec + 32, if s.op.fixed != 0 { 0 } else { 1 });
    wi32(rec + 36, n as i32);
    let mut local = 0;
    for i in 0..n {
        if s.op.slots[i].kind == 2 {
            local = i;
        }
    }
    wi32(rec + 40, local as i32);
    let m = tmp_mark();
    let sd = tdf::load_tmp(b"gamedata/sidedata.tdf");
    for i in 0..n {
        let sl = s.op.slots[i];
        let p = rec + 44 + i * 24;
        wi32(p, sl.kind);
        // the side's name as the side data spells it
        let mut nm: &[u8] = b"";
        if let Some(t) = &sd {
            let mut nb = Sb::new();
            nb.s(b"SIDE").i(sl.side);
            let sec = t.sec(0, nb.bytes());
            if sec != 0 {
                nm = t.get(sec, b"name").unwrap_or(b"");
            }
        }
        strcopy(&mut s.sides[i], nm);
        wi32(p + 4, s.sides[i].as_ptr() as i32);
        wi32(p + 8, sl.team);
        wi32(p + 12, sl.color);
        wi32(p + 16, sl.metal);
        wi32(p + 20, sl.energy);
    }
    tmp_release(m);
    // the viewer's side (the light bars, the layout layer) and the map the match is on
    {
        let gg = g();
        gg.side = s.op.slots[local].side;
        gg.difficulty = s.op.diff;
        gg.map = [0; 256];
        let nm = cstr(&s.op.map);
        gg.map[..nm.len().min(255)].copy_from_slice(&nm[..nm.len().min(255)]);
        gg.map_file = gg.map;
        gg.file_kept = 2;
    }
    set_game_palette();
    start_match(rec);
    blank();
    begin_loading(true);
}

// ---------------------------------------------------------------------------------------------------------------------
// The map selector (4.C.5).

#[inline(never)]
pub unsafe fn selector_open() {
    let ww = gui::w();
    let s = sk();
    make_list(false);
    if s.n_names == 0 {
        crate::fe_msg::open(b"There are no skirmish maps to choose from", 320, true, true);
        return;
    }
    ww.key_commands = 1;
    if !gui::open(b"SELMAP.GUI", gui::M_DIM | gui::M_NOBG, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    backing_target(l, b"DSELECTMAP2.PCX");
    let li = match gui::find_exact(l, b"MAPNAMES") {
        Some(i) => i,
        None => return,
    };
    // the list gets the sorted list, and the slider follows it
    let n = s.n_names as usize;
    // the kit's rows of the list, 32 bytes each, in a block of the module's own (no allocation for each opening)
    let rows = ROWS;
    for r in 0..n {
        let t = sorted_name(r);
        let k = t.len().min(31);
        zero(rows + r * 32, 32);
        copy(rows + r * 32, t.as_ptr() as usize, k);
    }
    {
        let g = gad(l, li);
        g.rows = rows as u32;
        g.nrows = n as i32;
        g.first_row = 0;
        g.sel = 0;
    }
    gui::bar_from_list(l, li);
    // the row of the options' map name, scrolled into view
    let opname = cstr(&s.op.map);
    let mut sel = 0usize;
    for r in 0..n {
        if sorted_name(r) == opname {
            sel = r;
            break;
        }
    }
    {
        let g = gad(l, li);
        let step = g.itemh.max(1);
        let f = g.h / step;
        let largest = if f >= 1 && f < g.nrows {
            g.nrows - f
        } else if f >= g.nrows {
            0
        } else {
            g.nrows - 1
        };
        g.sel = sel as i32;
        if (sel as i32) < g.first_row || (sel as i32) > g.first_row + f - 1 {
            g.first_row = (sel as i32).min(largest);
        }
        // the slider follows the first row
        let (assoc, first) = (g.assoc, g.first_row);
        for j in 1..l.ngad as usize {
            let sl = gad(l, j);
            if sl.kind == gui::K_SLIDER && sl.assoc == assoc && sl.w < sl.h && largest > 0 {
                sl.knob = ((sl.range as f64) * (first as f64) / (largest as f64)) as i32;
            }
        }
    }
    show_info(l, sel);
    l.kbmode = 1;
    gui::redraw(l, false, false);
    crate::fe::opening_done();
}

/// The selection of the list changed (a click): the map of the new row is shown (4.C.5, 4.C.6).
#[inline(never)]
pub unsafe fn list_changed(l: &mut Layer, gi: usize) {
    if !l.is(b"SELMAP.GUI") || crate::fe_save::mp_selector() {
        return;
    }
    let sel = gad(l, gi).sel;
    if sel >= 0 {
        show_info(l, sel as usize);
    }
}

#[inline(never)]
unsafe fn show_info(l: &mut Layer, row: usize) {
    let s = sk();
    if row >= s.n_names as usize {
        return;
    }
    let name = sorted_name(row);
    let mut h = Header { desc: [0; 128], mem: [0; 32], np: [0; 32] };
    // after a failed load the texts and the picture stay as the last map that loaded showed them (4.C.5)
    if !load_map(name, Some(&mut h)) {
        return;
    }
    let mut sb = Sb::new();
    sb.s(cstr(&h.mem)).s(b"  Players: ").s(cstr(&h.np));
    if let Some(i) = gui::find_exact(l, b"SIZE") {
        gui::set_text(l, i, sb.bytes(), false);
    }
    if let Some(i) = gui::find_exact(l, b"DESCRIPTION") {
        gui::set_text(l, i, cstr(&h.desc), false);
    }
    map_picture(l, name);
    gui::w().changed = 1;
}

/// The map's picture (4.C.6): made from the TNT's minimap into the 125 by 125 picture of the hot spot.
#[inline(never)]
unsafe fn map_picture(l: &mut Layer, name: &[u8]) {
    // 4.C.6 item 3: a map with no usable minimap leaves the hot spot with no picture (the kit's fill), not the previous map's
    if let Some(i) = gui::find_exact(l, b"MAPPIC") {
        gad(l, i).hotspot_pic = 0;
    }
    let m = tmp_mark();
    let mut p = Sb::new();
    p.s(b"maps/").s(name).s(b".TNT");
    let hdr = tmp_alloc(64);
    zero(hdr, 64);
    let got = crate::fs::read_range(p.bytes(), 0, hdr, 0x30);
    if got < 0x30 {
        tmp_release(m);
        return;
    }
    let cw = r32(hdr + 4) as i32;
    let ch = r32(hdr + 8) as i32;
    let off = r32(hdr + 0x28) as usize;
    if r32(hdr + 0x2c) & 1 == 0 || off == 0 {
        tmp_release(m);
        return;
    }
    let dim = tmp_alloc(8);
    if crate::fs::read_range(p.bytes(), off, dim, 8) < 8 {
        tmp_release(m);
        return;
    }
    let (tw, th) = (r32(dim) as usize, r32(dim + 4) as usize);
    if tw != 252 || th != 252 {
        tmp_release(m);
        return;
    }
    let t = tmp_alloc(252 * 252);
    if crate::fs::read_range(p.bytes(), off + 8, t, 252 * 252) < 252 * 252 {
        tmp_release(m);
        return;
    }
    // the products of the formula stay below 2^31 for the sizes the game makes (5.C.6); a header beyond them has no picture
    if !(0..=4000).contains(&cw) || !(0..=4000).contains(&ch) {
        tmp_release(m);
        return;
    }
    let mw = 16 * cw - 32;
    let mh = 16 * ch - 128;
    if mw <= 0 || mh <= 0 {
        tmp_release(m);
        return;
    }
    let s_ = 125i32;
    let (dwx, dhy, sw, sh, ox, oy);
    if mw >= mh {
        dwx = s_;
        dhy = mh * s_ / mw;
        sw = 252;
        sh = mh * 252 / mw;
        ox = 0;
        oy = (s_ - dhy) / 2;
    } else {
        dwx = mw * s_ / mh;
        dhy = s_;
        sw = mw * 252 / mh;
        sh = 252;
        ox = (s_ - dwx) / 2;
        oy = 0;
    }
    let dty = ((sh - 1) << 16) / dhy.max(1);
    let rs = ((sw - 1) << 16) / dwx.max(1);
    let out = tmp_alloc(125 * 125);
    zero(out, 125 * 125);
    for r in 0..dhy {
        for k in 0..dwx {
            if oy + r <= 123 && ox + k <= 123 {
                let v = r8(t + (((r * dty) >> 16) * 252 + ((k * rs) >> 16)) as usize);
                w8(out + ((oy + r) * 125 + ox + k) as usize, v);
            }
        }
    }
    let h1 = hb(bytes(t, 252 * 252));
    let h2 = hb(bytes(out, 125 * 125));
    // the items: the picture drawn on `TEMP RADAR PIC`, `RADARPIC` cleared, the quad
    let mut na = Sb::new();
    na.s(b"@RADARPIC:252x252:").hex(h1, 16);
    let mut nt = Sb::new();
    nt.s(b"@TEMP RADAR PIC:252x252:").hex(h1, 16);
    display::TargetCreate(cs(b"TEMP RADAR PIC"), 252, 252);
    display::Picture(na.ptr(), 252, 252, 0, 0, 0, t as i32);
    display::Target(cs(b"TEMP RADAR PIC"));
    display::Sprite(na.ptr(), 0, 0);
    if s_k().radar_live != 0 {
        display::TargetFree(cs(b"RADARPIC"));
    }
    display::TargetCreate(cs(b"RADARPIC"), 125, 125);
    s_k().radar_live = 1;
    display::Target(cs(b"RADARPIC"));
    display::Clear(0);
    display::Picture(nt.ptr(), 252, 252, 0, 0, 0, t as i32);
    let q = tmp_alloc(64);
    let dst = [ox, oy, ox + dwx, oy, ox + dwx, oy + dhy, ox, oy + dhy];
    let src = [0, 0, sw - 1, 0, sw - 1, sh - 1, 0, sh - 1];
    for k in 0..8 {
        wi32(q + k * 4, dst[k]);
        wi32(q + 32 + k * 4, src[k]);
    }
    display::Quad(nt.ptr(), q as i32, (q + 32) as i32);
    display::TargetFree(cs(b"TEMP RADAR PIC"));
    // the hot spot's picture
    let mut no = Sb::new();
    no.s(b"@RADARPIC:125x125:").hex(h2, 16);
    display::Picture(no.ptr(), 125, 125, 0, 0, 0, out as i32);
    if let Some(i) = gui::find_exact(l, b"MAPPIC") {
        let g = gad(l, i);
        g.hotspot_pic = 2;
        strcopy(&mut g.pic_path, no.bytes());
        g.nframes = 125;
        g.itemh = 125;
    }
    tmp_release(m);
}

#[inline(always)]
unsafe fn s_k() -> &'static mut Sk {
    sk()
}

#[inline(never)]
pub unsafe fn sel_selected(l: &mut Layer, gi: usize) -> bool {
    let s = sk();
    let n = gad(l, gi).name();
    gui::w().hot = -1;
    if n == b"LOAD" || n == b"MAPNAMES" {
        if n == b"LOAD" {
            play(b"SMALLBUTTON");
        }
        if let Some(li) = gui::find_exact(l, b"MAPNAMES") {
            let sel = gad(l, li).sel;
            if sel >= 0 && (sel as usize) < s.n_names as usize {
                let t = sorted_name(sel as usize);
                strcopy(&mut s.op.map, t);
                // the skirmish layer's label
                if let Some(sk_i) = gui::find_layer(b"SKIRMISH.GUI") {
                    let sl = gui::layer(sk_i);
                    if let Some(k) = gui::find_exact(sl, b"MapName") {
                        gui::set_text(sl, k, cstr(&s.op.map), false);
                    }
                }
            }
        }
        return false;
    }
    if n == b"PREVMENU" {
        play(b"PREVIOUS");
        return false;
    }
    true
}

#[inline(never)]
pub unsafe fn sel_close(l: &mut Layer) {
    let s = sk();
    if s.radar_live != 0 {
        display::TargetFree(cs(b"RADARPIC"));
        s.radar_live = 0;
    }
    free_backing(l);
}
