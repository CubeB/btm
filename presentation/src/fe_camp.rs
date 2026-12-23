//! The campaign screens (frontend spec 4.B.3 to 4.B.11: the session values, the campaign data, the new game screen `NEWGAME.GUI`, the
//! mission briefing `MSNBRIEF.GUI`, the start of the campaign's mission) and the campaign parts of the end screens (4.F.6 branches A
//! and B, the mission list and the Start of `ENDMSN.GUI`, 4.F.10 word wrap, 4.F.11 the cut of a text, 4.F.13 the mission result).
//! The points where the spec is open are in `notes/fe_camp.md`.

use crate::fe::*;
use crate::fe_end::en;
use crate::formats::Gaf;
use crate::gui::{self, gad, Layer};
use crate::mem::*;
use crate::tdf::{self, Tdf};
use crate::{cap, display, files, sound, text, ui};

// The stages and the pending actions of this module (fe.rs numbers them from ST_CAMP and P_CAMP).
/// The new game screen's first act, a blank (the screen opens again from the briefing's PREVIOUS: 4.B.6.4).
const ST_NG_BLANK: i32 = ST_CAMP;
/// The new game screen's layer, its setup and the first menu frame (4.B.5.3 steps 2 to 9).
const ST_NG_FULL: i32 = ST_CAMP + 1;
/// The briefing's layer and its full draw, then a blank (4.B.6.2 step 1; the end screen's Start).
const ST_BR_OPEN: i32 = ST_CAMP + 2;
/// The briefing's picture, palette, wind, planet, text and first redraw (4.B.6.2 steps 2 to 8).
const ST_BR_PIC: i32 = ST_CAMP + 3;
/// A blank, then the end mission screen opens again (4.F.7, "Coming back to the screen from the frontend").
const ST_BACK_END: i32 = ST_CAMP + 4;
/// The frame after the briefing's `Start`: the layer's close, `StartMatch`, a second blank (4.B.9, 4.A.6.2).
const ST_BR_START: i32 = ST_CAMP + 5;
const P_BRIEF_NOW: i32 = P_CAMP;
const P_MATCH: i32 = P_CAMP + 1;

const NC: usize = 512;
const NM: usize = 64;
const NB: usize = 15;
const NL: usize = 12;

// The indices of the gadgets of the new game screen (`S.ni`) and of the briefing (`S.bi`).
const N_PREV: usize = 0;
const N_START: usize = 1;
const N_CAMP: usize = 2;
const N_CKNOB: usize = 3;
const N_MISS: usize = 4;
const N_MKNOB: usize = 5;
const N_SIDE0: usize = 6;
const N_SIDE1: usize = 7;
const N_DIFF: usize = 8;
const N_ARM: usize = 9;
const N_CORE: usize = 10;
const B_PREV: usize = 0;
const B_START: usize = 1;
const B_PLANET: usize = 2;
const B_PAN: usize = 3;
const B_MORE: usize = 4;
const B_TEXT: usize = 5;
const B_SOLAR: usize = 6;
const B_SHUT: usize = 7;

/// The palette indices of the briefing's text (4.B.7.2): side 0 body, green, yellow, red; side 1 body, green, yellow, red.
const COLOURS: u64 = 0xD4_52_56_75_D0_40_33_35;

fn colour(i: usize) -> i32 {
    ((COLOURS >> (8 * (i & 7))) & 255) as i32
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Blink {
    text: [u8; 128],
    x: i32,
    y: i32,
    a: i32,
    b: i32,
    pa: f32,
    pb: f32,
    next: f32,
    phase: i32,
}

const _: () = assert!(core::mem::size_of::<S>() <= 0x4_0000);

#[repr(C)]
struct S {
    // the campaigns of the data (4.B.4.1): the sorted names, and the list of a side
    nc: i32,
    names: [[u8; 64]; NC],
    nl: i32,
    list: [u8; NC],
    // the rows the lists show (32 bytes each: the kit's row)
    rows_c: [[u8; 64]; NC],
    rows_m: [[u8; 64]; NM],
    // the campaign loaded (4.B.4.2) and the mission last loaded (4.B.4.3)
    cname: [u8; 64],
    cn: i32,
    mname: [[u8; 64]; NM],
    mfile: [[u8; 48]; NM],
    brief: [u8; 32],
    narr: [u8; 256],
    gsound: [u8; 256],
    planet: [u8; 32],
    wmin: i32,
    wmax: i32,
    grav: i32,
    mission: i32,
    // the slots (4.B.3)
    slot_side: [i32; 2],
    slot_color: [i32; 2],
    // the screens
    variant: i32,
    simple: i32,
    origin: i32,
    reopen: i32,
    reopen_d: i32,
    camp_seen: i32,
    sel_gi: i32,
    sel_key: i32,
    ni: [i32; 12],
    bi: [i32; 8],
    rec: [u8; 320],
    // the briefing
    nfile: i32,
    has_text: i32,
    fonts: [[u8; 16]; 3],
    ifont: [u8; 16],
    lfont: [u8; 16],
    wind: i32,
    countdown: i32,
    pan_ok: i32,
    pl_ok: i32,
    pan_next: i32,
    scroll: i32,
    seq_idx: i32,
    seq_left: i32,
    page: i32,
    d: i32,
    n: i32,
    wl: i32,
    ml: i32,
    nblink: i32,
    blink: [Blink; NB],
    cmap: [u8; 128],
    lines: [[u8; 128]; NL],
    more: [u8; 16],
    more_col: i32,
    gaf_path: [u8; 32],
    pan_ent: [u8; 32],
    rot_ent: [u8; 32],
    wrapped: [u8; 12288],
    marked: [u8; 16384],
    // the glamour screen's palette fade (4.F.6)
    cur_pal: [u8; 1024],
    goal_pal: [u8; 1024],
    fade_next: i32,
    deadline: i32,
    started: i32,
    fade_done: i32,
}

#[inline(always)]
unsafe fn st() -> &'static mut S {
    &mut *((R_FE + 0x10_0000) as *mut S)
}

/// An element of an array or a slice with no bounds check: a place that can panic costs 16 bytes of the module's data window
/// (FRONTEND.md), and every index here is in range by construction.
macro_rules! el {
    ($a:expr, $i:expr) => {
        (*($a).as_ptr().add($i))
    };
}

macro_rules! elm {
    ($a:expr, $i:expr) => {
        (*($a).as_mut_ptr().add($i))
    };
}

/// The slice `a[from..to]` of a byte slice, with no check.
#[inline(always)]
unsafe fn sl(a: &[u8], from: usize, to: usize) -> &[u8] {
    core::slice::from_raw_parts(a.as_ptr().add(from), to.wrapping_sub(from))
}

#[inline(always)]
pub fn cz(b: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

/// The NUL-ended text of a buffer of the state, as a slice that does not borrow the state.
#[inline(never)]
unsafe fn sref(b: &[u8]) -> &'static [u8] {
    core::slice::from_raw_parts(b.as_ptr(), cz(b).len())
}

/// The file name of `f` without its directory and its last extension.
#[inline(never)]
fn base_name(f: &[u8]) -> &[u8] {
    let mut a = 0;
    for (i, &c) in f.iter().enumerate() {
        if c == b'/' || c == b'\\' {
            a = i + 1;
        }
    }
    let mut e = f.len();
    for i in a..f.len() {
        if f[i] == b'.' {
            e = i;
        }
    }
    unsafe { sl(f, a, e) }
}

#[inline(never)]
pub unsafe fn load() {
    zero(R_FE + 0x10_0000, core::mem::size_of::<S>());
    let s = st();
    s.slot_side = [0, 1];
    s.slot_color = [0, 1];
    s.page = -1;
}

// ---------------------------------------------------------------------------------------------------------------------
// The side data (4.B.3, 4.B.6.2, 4.B.9, 4.B.11).

/// The key `key` of the section `SIDE<side>` of `gamedata/sidedata.tdf`, copied into `dst` (empty when there is none).
#[inline(never)]
unsafe fn side_key(side: i32, key: &[u8], dst: &mut [u8]) {
    dst[0] = 0;
    let m = tmp_mark();
    if let Some(t) = tdf::load_tmp(text!("gamedata/sidedata.tdf")) {
        let mut nb = Sb::new();
        nb.s(text!("SIDE")).i(side);
        let sec = t.sec(0, nb.bytes());
        if sec != 0 {
            strcopy(dst, t.get(sec, key).unwrap_or(b""));
        }
    }
    tmp_release(m);
}

// ---------------------------------------------------------------------------------------------------------------------
// The campaign data (4.B.4).

/// The names of the campaigns, sorted (4.B.4.1).
#[inline(never)]
unsafe fn list_camps() {
    let s = st();
    s.nc = 0;
    let m = tmp_mark();
    let fd = tmp_alloc(288);
    zero(fd, 288);
    let mut pat = Sb::new();
    pat.s(text!("camps\\*.TDF"));
    let h = files::FindFirst(pat.ptr(), fd as i32, -1, 1);
    if h >= 0 {
        loop {
            let attr = r32(fd);
            let name = cstr_at(fd + 20);
            // a name that does not fit the table is not listed (a cut name would name no file)
            if !name.is_empty() && name[0] != b'.' && attr != 0x10 && (s.nc as usize) < NC && base_name(name).len() < 64 {
                let k = s.nc as usize;
                strcopy(&mut elm!(s.names, k), base_name(name));
                s.nc += 1;
            }
            if files::FindNext(h, fd as i32) != 0 {
                break;
            }
        }
        files::FindClose(h);
    }
    tmp_release(m);
    // the sort by name without regard to case, stable
    let n = s.nc as usize;
    for i in 1..n {
        let v = el!(s.names, i);
        let mut j = i;
        while j > 0 && cmp_ci(cz(&el!(s.names, j - 1)), cz(&v)) == core::cmp::Ordering::Greater {
            elm!(s.names, j) = el!(s.names, j - 1);
            j -= 1;
        }
        elm!(s.names, j) = v;
    }
}

/// The stem of the file of the mission named `name` (4.B.2): the first mission, in the campaigns' order, whose `missionname` equals it
/// without regard to case (`Error -- Unnamed Mission` for a mission without the key). `dst` is empty when no campaign has it or its
/// `missionfile` is missing or empty.
#[inline(never)]
pub unsafe fn mission_stem_by_name(name: &[u8], dst: &mut [u8; 256]) {
    list_camps();
    for i in 0..st().nc as usize {
        let m = tmp_mark();
        let mut p = Sb::new();
        p.s(text!("camps/")).s(cz(&el!(st().names, i))).s(text!(".tdf"));
        let mut found = false;
        // a campaign file too large for the temporary arena is not read (`tdf::load_tmp` returns None)
        if let Some(t) = tdf::load_tmp(p.bytes()) {
            // one walk over the root's children finds `MISSION<n>` for n below 1000 (the first of each name)
            let slots = if crate::mem::tmp_left() >= 4096 { crate::mem::tmp_alloc(4000) } else { 0 };
            if slots != 0 {
                crate::mem::zero(slots, 4000);
                let mut c = t.first(0);
                while c != 0 {
                    if t.is_sec(c) {
                        let nm = t.name(c);
                        if nm.len() > 7 && nm.len() <= 10 && eq_ci(&nm[..7], text!("MISSION")) {
                            let d = &nm[7..];
                            if d.iter().all(|x| x.is_ascii_digit()) && (d[0] != b'0' || d.len() == 1) {
                                let k = d.iter().fold(0usize, |a, x| a * 10 + (x - b'0') as usize);
                                let slot = (slots + k * 4) as *mut u32;
                                if k < 1000 && *slot == 0 {
                                    *slot = c;
                                }
                            }
                        }
                    }
                    c = t.next(c);
                }
                let mut n = 0;
                while n < 1000 {
                    let sec = *((slots + n * 4) as *const u32);
                    if sec == 0 {
                        break;
                    }
                    if eq_ci(t.get(sec, text!("missionname")).unwrap_or(text!("Error -- Unnamed Mission")), name) {
                        let b = base_name(t.get(sec, text!("missionfile")).unwrap_or(b""));
                        *dst = [0; 256];
                        copy(dst.as_mut_ptr() as usize, b.as_ptr() as usize, b.len().min(255));
                        found = true;
                        break;
                    }
                    n += 1;
                }
            }
        }
        tmp_release(m);
        if found {
            return;
        }
    }
    *dst = [0; 256];
}

/// The campaign list for a side (4.B.4.1): `S.list` holds the indices of the names kept.
#[inline(never)]
unsafe fn build_list(side: i32) {
    let s = st();
    s.nl = 0;
    let mut sn = [0u8; 24];
    side_key(side, text!("name"), &mut sn);
    for i in 0..s.nc as usize {
        let m = tmp_mark();
        let mut p = Sb::new();
        p.s(text!("camps/")).s(cz(&el!(s.names, i))).s(text!(".tdf"));
        let t = tdf::load_tmp(p.bytes());
        let t = match t {
            Some(t) => t,
            None => {
                // B-Q3: a campaign file that cannot be read ends the list
                tmp_release(m);
                break;
            }
        };
        let hd = t.sec(0, text!("HEADER"));
        if hd != 0 {
            let cs_ = t.get(hd, text!("campaignside")).unwrap_or(b"");
            if cs_ == cz(&sn) || cs_ == b"ALL" {
                elm!(s.list, s.nl as usize) = i as u8;
                s.nl += 1;
            }
        }
        tmp_release(m);
    }
}

/// Loads the campaign `name` (4.B.4.2, 4.B.4.3): its mission names and files, then its mission 0. False when its file is missing or
/// empty (no campaign is then loaded).
#[inline(never)]
unsafe fn load_campaign(name: &[u8]) -> bool {
    let s = st();
    s.narr = [0; 256];
    s.gsound = [0; 256];
    s.cn = 0;
    s.cname = [0; 64];
    if name.is_empty() {
        return false;
    }
    let m = tmp_mark();
    let mut p = Sb::new();
    p.s(text!("camps/")).s(name).s(text!(".tdf"));
    let ok = match tdf::load_tmp(p.bytes()) {
        Some(t) => {
            read_missions(&t);
            true
        }
        None => false,
    };
    tmp_release(m);
    if ok {
        strcopy(&mut s.cname, name);
        // mission 0 is loaded as a side effect; a failure leaves the campaign loaded
        load_mission(0);
    }
    ok
}

/// The sections `MISSION0`, `MISSION1`, ... of a campaign file (4.B.4.2), until one is missing.
#[inline(never)]
unsafe fn read_missions(t: &Tdf) {
    let s = st();
    let mut n = 0usize;
    while n < NM {
        let mut nb = Sb::new();
        nb.s(text!("MISSION")).i(n as i32);
        let sec = t.sec(0, nb.bytes());
        if sec == 0 {
            break;
        }
        strcopy(&mut elm!(s.mname, n), t.get(sec, text!("missionname")).unwrap_or(text!("Error -- Unnamed Mission")));
        strcopy(&mut elm!(s.mfile, n), t.get(sec, text!("missionfile")).unwrap_or(b""));
        n += 1;
    }
    s.cn = n as i32;
}

/// The section `Schema <k>` of a mission file: a sub-section of `GlobalHeader` (4.C.5: a top-level one is never looked at).
#[inline(never)]
unsafe fn schema(t: &Tdf, k: i32) -> u32 {
    let mut nb = Sb::new();
    nb.s(text!("Schema ")).i(k);
    let gh = t.sec(0, text!("GlobalHeader"));
    if gh != 0 {
        let s = t.sec(gh, nb.bytes());
        if s != 0 {
            return s;
        }
    }
    0
}

/// Whether the mission file has a schema that the kind of game uses (4.B.4.3): by the difficulty, `Easy`, `Medium` and `Hard` in the
/// order the core's schema choice gives (`mission.md`, `SelectSchema`).
#[inline(never)]
unsafe fn has_schema(t: &Tdf) -> bool {
    let order: [i32; 3] = match fe().difficulty {
        0 => [0, 1, 2],
        1 => [1, 0, 2],
        2 => [2, 1, 0],
        _ => return false,
    };
    for o in order {
        // held across the loop below, whose lookups use the ring of name buffers: a copy of its own
        let mut wbuf = [0u8; 8];
        let src: &[u8] = match o {
            0 => text!("Easy"),
            1 => text!("Medium"),
            _ => text!("Hard"),
        };
        wbuf[..src.len()].copy_from_slice(src);
        let want = &wbuf[..src.len()];
        let mut k = 0;
        loop {
            let sc = schema(t, k);
            if sc == 0 {
                break;
            }
            if let Some(ty) = t.get(sc, text!("type")) {
                if eq_ci(ty, want) {
                    return true;
                }
            }
            k += 1;
        }
    }
    false
}

/// The path `maps/<missionfile of mission n with its extension replaced by .OTA>`.
#[inline(never)]
unsafe fn mission_path(n: i32) -> Option<Sb> {
    let s = st();
    if n < 0 || n >= s.cn {
        return None;
    }
    let f = cz(&el!(s.mfile, n as usize));
    if f.is_empty() {
        return None;
    }
    let mut p = Sb::new();
    p.s(text!("maps/")).s(base_name(f)).s(text!(".OTA"));
    Some(p)
}

/// Loads mission `n` of the campaign (4.B.4.3); false when it fails. The data of the mission loaded before are discarded first.
#[inline(never)]
unsafe fn load_mission(n: i32) -> bool {
    let s = st();
    s.brief = [0; 32];
    s.planet = [0; 32];
    s.wmin = 0;
    s.wmax = 0;
    s.grav = 0;
    s.mission = n;
    let p = match mission_path(n) {
        Some(p) => p,
        None => return false,
    };
    let m = tmp_mark();
    let ok = match tdf::load_tmp(p.bytes()) {
        Some(t) => read_header(&t),
        None => false,
    };
    tmp_release(m);
    ok
}

#[inline(never)]
unsafe fn read_header(t: &Tdf) -> bool {
    let s = st();
    let gh = t.sec(0, text!("GlobalHeader"));
    if gh == 0 {
        return false;
    }
    strcopy(&mut s.brief, t.get(gh, text!("brief")).unwrap_or(b""));
    strcopy(&mut s.narr, t.get(gh, text!("narration")).unwrap_or(b""));
    strcopy(&mut s.gsound, t.get(gh, text!("glamoursound")).unwrap_or(b""));
    strcopy(&mut s.planet, t.get(gh, text!("Planet")).unwrap_or(b""));
    s.wmin = t.int(gh, text!("minwindspeed"));
    s.wmax = t.int(gh, text!("maxwindspeed"));
    s.grav = t.int(gh, text!("gravity"));
    has_schema(t)
}

/// A key of the `GlobalHeader` of mission `n`'s file, read as the end screens need it (4.F.2): `nomovie`, `glamour`.
#[inline(never)]
unsafe fn mission_key(n: i32, key: &[u8], dst: &mut [u8]) {
    dst[0] = 0;
    if let Some(p) = mission_path(n) {
        let m = tmp_mark();
        if let Some(t) = tdf::load_tmp(p.bytes()) {
            let gh = t.sec(0, text!("GlobalHeader"));
            if gh != 0 {
                strcopy(dst, t.get(gh, key).unwrap_or(b""));
            }
        }
        tmp_release(m);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The lists of the new game screen (4.B.5.6, 4.B.5.7).

/// Writes the row text `a` + `b` (cut to the 63 bytes of a row of these lists) into a row.
#[inline(never)]
fn put_row(dst: &mut [u8; 64], a: &[u8], b: &[u8]) {
    *dst = [0; 64];
    let mut n = 0;
    for &c in a.iter().chain(b.iter()) {
        if n < 63 {
            dst[n] = c;
            n += 1;
        }
    }
}

/// Gives a list its rows (the first row selected and first shown), its slider's knob at 0 and its bar sized from them.
#[inline(never)]
unsafe fn give_rows(l: &mut Layer, gi: usize, rows: usize, n: usize) {
    let g = gad(l, gi);
    g.rows = rows as u32;
    g.maxchars = 64;
    g.rstride = 64;
    g.nrows = n as i32;
    g.first_row = 0;
    g.sel = 0;
    let assoc = g.assoc;
    for j in 1..l.ngad as usize {
        let b = gad(l, j);
        if b.kind == gui::K_SLIDER && b.assoc == assoc {
            b.knob = 0;
        }
    }
    gui::bar_from_list(l, gi);
    gui::w().changed = 1;
}

/// A slider is made active or not, with the buttons of its group (4.F.7: "setting a slider's activity also sets its group's buttons").
#[inline(never)]
unsafe fn act_slider(l: &Layer, i: usize, a: bool) {
    let assoc = gad(l, i).assoc;
    gui::set_active(l, i, a);
    for j in 1..l.ngad as usize {
        let b = gad(l, j);
        if b.kind == gui::K_BUTTON && b.assoc == assoc && b.attribs & 0x2000 != 0 {
            b.active = a as i32;
        }
    }
}

/// Refilling the campaign list for a side (4.B.5.6): the sound `smlbutton`, the list of 4.B.4.1.
#[inline(never)]
unsafe fn fill_campaigns(l: &mut Layer, side: i32) {
    let s = st();
    play(text!("SMLBUTTON"));
    build_list(side);
    for k in 0..s.nl as usize {
        let nm = sref(&el!(s.names, el!(s.list, k) as usize));
        put_row(&mut elm!(s.rows_c, k), nm, b"");
    }
    let ci = s.ni[N_CAMP];
    if ci > 0 {
        give_rows(l, ci as usize, s.rows_c.as_ptr() as usize, s.nl as usize);
    }
    s.camp_seen = 0;
}

/// The name of the campaign selected in `Campaign` (empty when the list is empty).
#[inline(never)]
unsafe fn selected_campaign(l: &Layer) -> &'static [u8] {
    let s = st();
    let ci = s.ni[N_CAMP];
    if ci <= 0 {
        return b"";
    }
    let sel = gad(l, ci as usize).sel;
    if sel < 0 || sel >= s.nl {
        return b"";
    }
    sref(&el!(s.names, el!(s.list, sel as usize) as usize))
}

/// Refilling the missions (4.B.5.7): the selected campaign is loaded and its mission names listed.
#[inline(never)]
unsafe fn fill_missions(l: &mut Layer) {
    let s = st();
    let name = selected_campaign(l);
    load_campaign(name);
    let n = s.cn as usize;
    for k in 0..n {
        put_row(&mut elm!(s.rows_m, k), sref(&el!(s.mname, k)), b"");
    }
    let mi = s.ni[N_MISS];
    if mi > 0 {
        give_rows(l, mi as usize, s.rows_m.as_ptr() as usize, n);
    }
}

/// The change rule of `Campaign` (4.B.5.5): when the selected row changed (a click or the keys), the missions are refilled.
#[inline(never)]
unsafe fn camp_check(l: &mut Layer) {
    let s = st();
    let ci = s.ni[N_CAMP];
    if s.variant != 0 || ci <= 0 || gad(l, ci as usize).active == 0 {
        return;
    }
    let sel = gad(l, ci as usize).sel;
    if sel != s.camp_seen {
        s.camp_seen = sel;
        fill_missions(l);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The new game screen (4.B.5).

/// `open_newgame`: the single player menu's NEW CAMPAIGN or any-mission button, after the update of the frame of the click: the
/// screen is blanked (4.B.5.3 step 1) and the rest is the next frame's.
#[inline(never)]
pub unsafe fn open_newgame() {
    let s = st();
    s.variant = 0;
    blank();
    fe().stage = ST_NG_FULL;
}

#[inline(never)]
unsafe fn ng_names(l: &Layer) {
    let s = st();
    s.ni[N_PREV] = gui::find_exact(l, text!("PrevMenu")).map_or(-1, |i| i as i32);
    s.ni[N_START] = gui::find_exact(l, text!("Start")).map_or(-1, |i| i as i32);
    s.ni[N_CAMP] = gui::find_exact(l, text!("Campaign")).map_or(-1, |i| i as i32);
    s.ni[N_CKNOB] = gui::find_exact(l, text!("CampaignKnob")).map_or(-1, |i| i as i32);
    s.ni[N_MISS] = gui::find_exact(l, text!("Missions")).map_or(-1, |i| i as i32);
    s.ni[N_MKNOB] = gui::find_exact(l, text!("MissionsKnob")).map_or(-1, |i| i as i32);
    s.ni[N_SIDE0] = gui::find_exact(l, text!("Side0")).map_or(-1, |i| i as i32);
    s.ni[N_SIDE1] = gui::find_exact(l, text!("Side1")).map_or(-1, |i| i as i32);
    s.ni[N_DIFF] = gui::find_exact(l, text!("Difficulty")).map_or(-1, |i| i as i32);
    s.ni[N_ARM] = gui::find_exact(l, text!("Arm")).map_or(-1, |i| i as i32);
    s.ni[N_CORE] = gui::find_exact(l, text!("Core")).map_or(-1, |i| i as i32);
}

#[inline(never)]
fn ng_picture_name(variant: i32, simple: i32) -> &'static [u8] {
    unsafe {
        if variant == 0 {
            text!("playanygame4")
        } else if simple != 0 {
            text!("newcampaign4x")
        } else {
            text!("newcampaign4")
        }
    }
}

/// The geometry of the any-mission variant (4.B.5.3 step 3): the places and the sliders' heights before the layout; the lists' heights
/// after the full draw's cut (`lists`): the stored `Missions` rectangle is 62 high and shows four rows, which the cut to a multiple of
/// LH + 2 of the full draw would make 48.
#[inline(never)]
unsafe fn ng_geometry(l: &Layer, lists: bool) {
    let s = st();
    if s.variant != 0 {
        return;
    }
    for (k, y, h) in [(N_CAMP, 308, 48), (N_CKNOB, 308, 48), (N_MISS, -1, 62)] {
        let i = el!(s.ni, k);
        if i > 0 {
            let g = gad(l, i as usize);
            if lists {
                if g.kind == gui::K_LIST {
                    g.h = h;
                }
            } else {
                if y >= 0 {
                    g.y = y;
                }
                if g.kind != gui::K_LIST {
                    g.h = h;
                }
            }
        }
    }
}

/// The frame-0 offsets of the two side entries are set to 0 (4.B.5.2).
#[inline(never)]
unsafe fn ng_side_offsets() {
    if let Some(gf) = Gaf::open(text!("anims/newgame.gaf")) {
        for nm in [text!("Side0"), text!("Side1")] {
            if let Some(e) = gf.entry(nm) {
                // the frame lies in the file (a bad file leaves the cached copy as it is)
                let table = (e.rec + 40).wrapping_sub(gf.buf);
                if e.frames > 0 && crate::formats::fits(table, 8, gf.len) {
                    let off = r32(e.rec + 40) as usize;
                    if crate::formats::fits(off, 24, gf.len) {
                        let f = gf.buf + off;
                        w16(f + 4, 0);
                        w16(f + 6, 0);
                    }
                }
            }
        }
    }
}

/// The side controls from a side (4.B.5.4): the slots' sides and the radio buttons.
#[inline(never)]
unsafe fn side_controls(l: &Layer, side: i32) {
    let s = st();
    let (a, b) = if side == 0 { (s.ni[N_ARM], s.ni[N_SIDE0]) } else if side == 1 { (s.ni[N_CORE], s.ni[N_SIDE1]) } else { return };
    s.slot_side = [side, 1 - side];
    if a > 0 {
        gui::set_status(l, a as usize, 1);
    }
    if b > 0 {
        gui::set_status(l, b as usize, 1);
    }
}

#[inline(never)]
unsafe fn difficulty_stage(l: &Layer) {
    let s = st();
    let d = fe().difficulty;
    if (0..=2).contains(&d) && s.ni[N_DIFF] > 0 {
        gad(l, s.ni[N_DIFF] as usize).stage = d;
    }
    gui::w().changed = 1;
}

/// Steps 6 and 7 of the opening: the lists.
#[inline(never)]
unsafe fn ng_lists(l: &mut Layer) {
    let s = st();
    if s.variant != 0 && s.simple != 0 {
        return;
    }
    if s.ni[N_CAMP] > 0 {
        gui::set_active(l, s.ni[N_CAMP] as usize, true);
    }
    if s.ni[N_CKNOB] > 0 {
        act_slider(l, s.ni[N_CKNOB] as usize, true);
    }
    fill_campaigns(l, s.slot_side[0]);
    if s.variant != 0 {
        return;
    }
    if s.ni[N_MISS] > 0 {
        gui::set_active(l, s.ni[N_MISS] as usize, true);
    }
    if s.ni[N_MKNOB] > 0 {
        act_slider(l, s.ni[N_MKNOB] as usize, true);
    }
    fill_missions(l);
}

/// The frame after the blank (4.B.5.3 steps 2 to 9): the layer without a draw, its picture, the geometry, the full draw, the controls
/// from the session, the lists, the whole redraw.
#[inline(never)]
unsafe fn ng_full() {
    let s = st();
    gui::w().key_commands = 1;
    list_camps();
    s.simple = (s.nc <= 2) as i32;
    if !gui::open(text!("NEWGAME.GUI"), gui::M_DEFERRED, gui::LK_FE) {
        recover_if_empty();
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    let pic = ng_picture_name(s.variant, s.simple);
    if pic_request(pic, false).is_some() {
        set_backdrop(l, pic);
    }
    ng_names(l);
    ng_geometry(l, false);
    // the current gadget is the first of the keyboard's order, `Arm` (no `defaultfocus`: 4.B.5.3 step 4), when the full draws its box
    gui::after_open(l);
    gui::full_draw(l);
    ng_geometry(l, true);
    ng_side_offsets();
    side_controls(l, fe().side);
    difficulty_stage(l);
    ng_lists(l);
    let cur = if s.variant == 0 {
        s.ni[N_MISS]
    } else if s.simple != 0 {
        s.ni[N_DIFF]
    } else {
        s.ni[N_CAMP]
    };
    if cur > 0 {
        l.cur = cur;
    }
    l.kbmode = 1;
    gui::redraw(l, true, false);
    opening_done();
}

/// The handlers of the new game screen's gadgets (4.B.5.5); true when the layer stays.
#[inline(never)]
unsafe fn ng_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let g = gi as i32;
    gui::w().hot = -1;
    let start = g == s.ni[N_START] || (s.variant == 0 && g == s.ni[N_MISS]) || (s.variant != 0 && s.simple == 0 && g == s.ni[N_CAMP]);
    if start {
        return !ng_start(l);
    }
    if g == s.ni[N_PREV] {
        play(text!("PREVIOUS"));
        release_cursor();
        fe().pend = P_OPEN_SINGLE;
        return false;
    }
    if g == s.ni[N_DIFF] {
        play(text!("SMLBUTTON"));
        let f = fe();
        if (0..=2).contains(&f.difficulty) {
            f.difficulty = (f.difficulty + 1) % 3;
        }
        return true;
    }
    if g == s.ni[N_SIDE0] || g == s.ni[N_ARM] {
        arm_rule(l);
    } else if g == s.ni[N_SIDE1] || g == s.ni[N_CORE] {
        core_rule(l);
    }
    true
}

/// The Arm rule (4.B.5.6).
#[inline(never)]
unsafe fn arm_rule(l: &mut Layer) {
    let s = st();
    if s.ni[N_ARM] > 0 {
        crate::gui_in::set_status_release(l, s.ni[N_ARM] as usize, 1);
    }
    if s.ni[N_SIDE0] > 0 {
        crate::gui_in::set_status_release(l, s.ni[N_SIDE0] as usize, 1);
    }
    play(text!("SIDESELECT"));
    if s.ni[N_SIDE0] > 0 {
        gad(l, s.ni[N_SIDE0] as usize).flash = 31;
    }
    fe().side = 0;
    s.slot_side = [0, 1];
    fill_campaigns(l, 0);
    if s.ni[N_CAMP] > 0 {
        gui::set_active(l, s.ni[N_CAMP] as usize, s.simple == 0 || s.variant == 0);
    }
    if s.variant == 0 {
        fill_missions(l);
    }
}

/// The Core rule (4.B.5.6).
#[inline(never)]
unsafe fn core_rule(l: &mut Layer) {
    let s = st();
    if s.ni[N_CORE] > 0 {
        crate::gui_in::set_status_release(l, s.ni[N_CORE] as usize, 1);
    }
    if s.ni[N_SIDE1] > 0 {
        crate::gui_in::set_status_release(l, s.ni[N_SIDE1] as usize, 1);
    }
    play(text!("SIDESELECT2"));
    if s.ni[N_SIDE1] > 0 {
        gad(l, s.ni[N_SIDE1] as usize).flash = 31;
    }
    fe().side = 1;
    s.slot_side = [1, 0];
    if s.variant == 0 || s.simple == 0 {
        fill_campaigns(l, 1);
    }
    if s.variant == 0 {
        fill_missions(l);
    }
}

/// The start branch (4.B.5.8); true when the briefing is entered (the layer closes).
#[inline(never)]
unsafe fn ng_start(l: &mut Layer) -> bool {
    let s = st();
    play(text!("BIGBUTTON"));
    let e = en();
    for i in 0..25 {
        e.status[i] = b'U';
    }
    e.status[25] = 0;
    let name: &[u8] = if s.variant == 0 || s.simple == 0 {
        selected_campaign(l)
    } else if s.slot_side[0] == 0 {
        text!("Arm Campaign")
    } else {
        text!("Core Campaign")
    };
    load_campaign(name);
    let mi = s.ni[N_MISS];
    let idx = if s.variant == 0 && mi > 0 { gad(l, mi as usize).sel } else { 0 };
    if !load_mission(idx) {
        return false;
    }
    release_cursor();
    s.slot_color = [0, 1];
    let f = fe();
    crate::fe_skirm::save_session();
    en().mission = idx;
    s.origin = 0;
    f.pend = P_BRIEF_NOW;
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The mission briefing (4.B.6): the opening.

#[inline(never)]
unsafe fn br_names(l: &Layer) {
    let s = st();
    s.bi[B_PREV] = gui::find_exact(l, text!("PrevMenu")).map_or(-1, |i| i as i32);
    s.bi[B_START] = gui::find_exact(l, text!("Start")).map_or(-1, |i| i as i32);
    s.bi[B_PLANET] = gui::find_exact(l, text!("PLANET")).map_or(-1, |i| i as i32);
    s.bi[B_PAN] = gui::find_exact(l, text!("PANORAMA")).map_or(-1, |i| i as i32);
    s.bi[B_MORE] = gui::find_exact(l, text!("MOREBAR")).map_or(-1, |i| i as i32);
    s.bi[B_TEXT] = gui::find_exact(l, text!("TextRegion")).map_or(-1, |i| i as i32);
    s.bi[B_SOLAR] = gui::find_exact(l, text!("SOLARSYSTEM")).map_or(-1, |i| i as i32);
    s.bi[B_SHUT] = gui::find_exact(l, text!("SHUTUP")).map_or(-1, |i| i as i32);
}

/// Step 1 (4.B.6.2): the layer with the no-background mode and a save-under, its full draw, then the blank that ends the frame.
#[inline(never)]
unsafe fn brief_open() {
    st().sel_gi = 0;
    // key commands are left as found: on after the menus, off after a battle (4.B.6.2, step 8; 4.B.6.3, "A briefing opened with key commands off")
    gui::open(text!("MSNBRIEF.GUI"), gui::M_NOBG, gui::LK_FE);
    blank();
    fe().stage = ST_BR_PIC;
    if gui::count() == 0 {
        recover_if_empty();
    }
}

/// The FNT files of the layer: the `filename` of its font gadgets, in file order (4.B.6.1).
#[inline(never)]
unsafe fn read_fonts() {
    let s = st();
    s.fonts = [[0; 16]; 3];
    let m = tmp_mark();
    if let Some(t) = tdf::load_tmp(text!("guis/MSNBRIEF.GUI")) {
        let mut k = 0usize;
        let mut c = t.first(0);
        while c != 0 && k < 3 {
            if t.is_sec(c) {
                let cm = t.sec(c, text!("common"));
                let id = if cm != 0 && t.get(cm, b"id").is_some() { t.int(cm, b"id") } else { t.int(c, b"id") };
                if id == 7 {
                    let f = t.get(c, text!("filename")).unwrap_or(b"");
                    let b = base_name(f);
                    let fk = &mut elm!(s.fonts, k);
                    for (i, &ch) in b.iter().enumerate().take(15) {
                        elm!(fk, i) = lc(ch);
                    }
                    k += 1;
                }
            }
            c = t.next(c);
        }
    }
    tmp_release(m);
}

/// The wind (4.B.6.2 step 5): a draw for the wind, a draw for the countdown.
#[inline(never)]
unsafe fn start_wind() {
    let s = st();
    let m = s.wmax.wrapping_sub(s.wmin).wrapping_add(1);
    if m == 0 {
        // 4.B.6.2: what 3.1c does is undefined; a choice of the spec: the module traps
        core::arch::wasm32::unreachable();
    }
    let d1 = crate::draw() as i32;
    s.wind = s.wmin.wrapping_add(d1 % m.wrapping_abs());
    s.countdown = (crate::draw() as i32) % 64;
}

/// The row of the planet table (4.B.6.2 step 6) of a planet name: the GAF file, the panorama entry, the planet entry.
#[inline(never)]
unsafe fn planet_row(name: &[u8]) -> (&'static [u8], &'static [u8], &'static [u8]) {
    let a = text!("Green planet|Greenbrief|GreenPan|GreenRotate;Archipelago|Archibrief|ArchiPan|ArchiRotate;Wet Desert|WDesertbrief|WDesPan|WDesertRotate;Desert|Desertbrief|DDesPan|DDesRotate;Lava|Lavabrief|LavaPan|LavaRotate");
    let b = text!("Red Planet|Marsbrief|MarsPan|MarsRotate;Lunar|Lunarbrief|LunarPan|LunarRotate;Metal|Metalbrief|MetalPan|MetalRotate;Lunar2|Lunar2brief|Lunar2Pan|Lunar2Rotate;Ice|Icebrief|IcePan|IceRotate");
    let c = text!("Lush|Lushbrief|LushPan|LushRotate;Slate|Slatebrief|SlatePan|SlateRotate;Water World|Waterbrief|WaterPan|WaterRotate;Acid|Acidbrief|AcidPan|AcidRotate;Crystal|Crystalbrief|CrystPan|CrystalRotate");
    let mut first: Option<(&'static [u8], &'static [u8], &'static [u8])> = None;
    for blk in [a, b, c] {
        for row in blk.split(|&ch| ch == b';') {
            let mut it = row.split(|&ch| ch == b'|');
            let (p, f, pa, ro) = (it.next().unwrap_or(b""), it.next().unwrap_or(b""), it.next().unwrap_or(b""), it.next().unwrap_or(b""));
            if first.is_none() {
                first = Some((f, pa, ro));
            }
            if p == name {
                return (f, pa, ro);
            }
        }
    }
    first.unwrap_or((b"", b"", b""))
}

/// The planet's GAF file, the panorama and the planet entries, and the two hot spots (4.B.6.2 step 6).
#[inline(never)]
unsafe fn planet_setup(l: &mut Layer) {
    let s = st();
    s.pan_ok = 0;
    s.pl_ok = 0;
    s.seq_idx = 0;
    s.seq_left = 0;
    // the panorama's scroll and next tick are the session's (4.B.8.1): the next briefing starts from where this one left them
    let mut name = [0u8; 32];
    strcopy(&mut name, cz(&s.planet));
    let mut nm: &[u8] = cz(&name);
    if nm == text!("Lunar") && fe().side == 1 {
        nm = text!("Lunar2");
    }
    let (file, pan, rot) = planet_row(nm);
    let mut path = Sb::new();
    path.s(text!("anims/")).lower(file).s(text!(".gaf"));
    let gf = match Gaf::open(path.bytes()) {
        Some(g) => g,
        None => return,
    };
    // the file becomes the layer's panel archive
    l.stem = [0; 20];
    for (i, &c) in file.iter().enumerate().take(16) {
        elm!(l.stem, i) = lc(c);
    }
    strcopy(&mut s.gaf_path, path.bytes());
    strcopy(&mut s.pan_ent, pan);
    strcopy(&mut s.rot_ent, rot);
    if s.bi[B_PAN] > 0 && gf.entry(pan).is_some() {
        s.pan_ok = 1;
        hot_picture(l, s.bi[B_PAN] as usize, path.bytes(), pan);
    }
    if s.bi[B_PLANET] > 0 && gf.entry(rot).is_some() {
        s.pl_ok = 1;
        hot_picture(l, s.bi[B_PLANET] as usize, path.bytes(), rot);
        if let Some(e) = gf.entry(rot) {
            s.seq_left = e.duration_in(&gf, 0) as i32;
        }
    }
}

#[inline(never)]
unsafe fn hot_picture(l: &Layer, i: usize, path: &[u8], ent: &[u8]) {
    let g = gad(l, i);
    g.hotspot_pic = 1;
    strcopy(&mut g.pic_path, path);
    strcopy(&mut g.ent_name, ent);
    g.frame_base = 0;
}

/// Steps 2 to 8 of the opening (the frame after the blank).
#[inline(never)]
unsafe fn brief_pic() {
    let l = match gui::top() {
        Some(l) if l.is(text!("MSNBRIEF.GUI")) => l,
        _ => return,
    };
    let s = st();
    br_names(l);
    s.nfile = l.ngad;
    read_fonts();
    // 2. the backing picture of the side, the palette of the picture, the colour table against the battle palette (B-Q5)
    let mut px = [0u8; 16];
    side_key(fe().side, text!("nameprefix"), &mut px);
    let mut nb = Sb::new();
    nb.s(text!("mbrief")).s(cz(&px));
    if let Some(i) = pic_request(nb.bytes(), false) {
        set_backdrop(l, nb.bytes());
        give_palette(el!(fe().pc, i).pal.as_ptr() as usize);
    }
    gui::make_ctab();
    // 3. the labels are clickable
    for k in [B_MORE, B_TEXT] {
        let i = el!(s.bi, k);
        if i > 0 {
            gad(l, i as usize).attribs &= !0x10;
        }
    }
    // 4.
    if s.bi[B_SOLAR] > 0 {
        gui::set_active(l, s.bi[B_SOLAR] as usize, false);
    }
    if s.bi[B_SHUT] > 0 {
        gad(l, s.bi[B_SHUT] as usize).stage = 1;
    }
    start_wind();
    planet_setup(l);
    s.nblink = 0;
    brief_text(l);
    crate::music::narration(cz(&s.narr));
    l.kbmode = 1;
    gui::redraw(l, true, false);
    opening_done();
}

// ---------------------------------------------------------------------------------------------------------------------
// The briefing's text and pages (4.B.7, 4.F.10).

/// The word wrap (4.F.10, 4.B.7.1 step 2): `src` up to its first NUL or 0xFF byte, in lines of at most `m` pixels in the font; the
/// text with `\r\n` for each wrap goes into `out` (`cap` bytes); its length.
#[inline(never)]
unsafe fn wrap_text(src: &[u8], font: &crate::fnt::Fnt, m: i32, out: *mut u8, cap: usize) -> usize {
    let mut o = 0usize;
    let mut p = 0usize;
    let mut ls = 0usize;
    let mut lin = 0usize;
    while p < src.len() {
        let b = el!(src, p);
        if b == 0 || b == 0xff || o + 3 >= cap {
            break;
        }
        *out.add(o) = b;
        o += 1;
        p += 1;
        if b == 10 {
            ls = o;
            lin = p;
        }
        let nx = if p < src.len() { el!(src, p) } else { 0 };
        if (nx == b' ' || nx == 10 || nx == b'-') && font.width(core::slice::from_raw_parts(out.add(ls), o - ls)) >= m {
            let mut q = o;
            loop {
                if q == ls {
                    // a word wider than a line: what 3.1c does is undefined; a choice of the spec: the module traps
                    core::arch::wasm32::unreachable();
                }
                q -= 1;
                let c = *out.add(q);
                if c == b' ' || c == b'-' {
                    break;
                }
            }
            p = lin + (q - ls) + 1;
            o = q;
            *out.add(o) = 13;
            *out.add(o + 1) = 10;
            o += 2;
            ls = o;
            lin = p;
        }
    }
    o
}

/// The colour spans (4.B.7.1 step 3): a span that crosses a line break is closed at the end of the line and opened again on the next.
#[inline(never)]
unsafe fn mark_spans(src: &[u8], dst: *mut u8, cap: usize) -> usize {
    let mut o = 0usize;
    let mut inside = false;
    let mut want = false;
    let mut letter = 0u8;
    for &b in src {
        if o + 5 >= cap {
            break;
        }
        if want {
            letter = b;
            want = false;
            *dst.add(o) = b;
            o += 1;
        } else if b == b'&' {
            inside = !inside;
            want = inside;
            *dst.add(o) = b;
            o += 1;
        } else if b == 10 && inside {
            if o > 0 {
                *dst.add(o - 1) = b'&';
            }
            *dst.add(o) = 13;
            *dst.add(o + 1) = 10;
            *dst.add(o + 2) = b'&';
            *dst.add(o + 3) = letter;
            o += 4;
        } else {
            *dst.add(o) = b;
            o += 1;
        }
    }
    o
}

/// The position after the `k`th line feed of `buf` (the start for 0); None when the text has fewer.
#[inline(never)]
fn page_start(buf: &[u8], k: usize) -> Option<usize> {
    if k == 0 {
        return Some(0);
    }
    let mut c = 0;
    for (i, &b) in buf.iter().enumerate() {
        if b == 10 {
            c += 1;
            if c == k {
                return Some(i + 1);
            }
        }
    }
    None
}

#[inline(never)]
unsafe fn line_font() -> Option<crate::fnt::Fnt> {
    crate::fnt::open(cz(&st().lfont))
}

/// The text of the mission's briefing (4.B.7.1); the first page is shown.
#[inline(never)]
unsafe fn brief_text(l: &mut Layer) {
    let s = st();
    s.has_text = 0;
    s.page = -1;
    s.wl = 0;
    s.ml = 0;
    s.more = [0; 16];
    if cz(&s.brief).is_empty() {
        return;
    }
    let m = tmp_mark();
    let mut p = Sb::new();
    p.s(text!("camps/briefs/")).s(cz(&s.brief)).s(text!(".TXT"));
    if let Some((a, n)) = crate::fs::read_tmp(p.bytes()) {
        let side = (fe().side & 1) as usize;
        let fnum = side + 1;
        for k in [B_SOLAR, B_TEXT] {
            let i = el!(s.bi, k);
            if i > 0 {
                gad(l, i as usize).fontnum = fnum as i32;
            }
        }
        s.lfont = el!(s.fonts, fnum);
        s.ifont = el!(s.fonts, fnum);
        if let Some(font) = line_font() {
            s.wl = wrap_text(bytes(a, n), &font, 360, s.wrapped.as_mut_ptr(), 12288) as i32;
            s.ml = mark_spans(sl(&s.wrapped, 0, s.wl as usize), s.marked.as_mut_ptr(), 16384) as i32;
            s.has_text = 1;
            show_page(l);
        }
    }
    tmp_release(m);
}

/// The page rule (4.B.7.2): the next page of the text.
#[inline(never)]
unsafe fn show_page(l: &mut Layer) {
    let s = st();
    let side = (fe().side & 1) as usize;
    let fh = line_font().map_or(14, |f| f.height);
    let d = fh + 2;
    let n = (148i32).checked_div(d).unwrap_or(1).min(NL as i32).max(1);
    s.d = d;
    s.n = n;
    s.page += 1;
    let ml = s.ml as usize;
    let marked = sl(&s.marked, 0, ml);
    let mut start = page_start(marked, (s.page * n) as usize);
    if start.is_none() {
        s.page = 0;
        start = Some(0);
    }
    let mut at = start.unwrap_or(0);
    let more = page_start(marked, ((s.page + 1) * n) as usize).is_some();
    s.more = [0; 16];
    if more {
        strcopy(&mut s.more, text!("MORE..."));
    } else if s.page > 0 {
        strcopy(&mut s.more, text!("BACK TO START"));
    }
    s.more_col = colour(side * 4 + 1);
    // the bar is a label with the font 0 of the file (`smlfont`) and the palette index in `colorf` (4.B.7.2): the kit draws it
    if s.bi[B_MORE] > 0 {
        let mi = s.bi[B_MORE] as usize;
        let mt = cz(&s.more);
        gui::set_text(l, mi, mt, false);
        gad(l, mi).colorf = s.more_col;
    }
    gui::w().changed = 1;
    // the gadgets of the previous page are dropped, the blink words cleared
    l.ngad = s.nfile;
    s.nblink = 0;
    let ty = if s.bi[B_TEXT] > 0 { gad(l, s.bi[B_TEXT] as usize).y } else { 285 };
    // 4.B.7.2 step 4: the line labels are at the text region's x + 5 and as wide as the layer allows
    let lx = if s.bi[B_TEXT] > 0 { gad(l, s.bi[B_TEXT] as usize).x } else { 48 } + 5;
    for k in 0..n as usize {
        let mut e = at;
        while e < ml && el!(marked, e) != 10 {
            e += 1;
        }
        let ln = if at < ml { sl(marked, at, e) } else { sl(marked, 0, 0) };
        add_line(l, k, ln, lx, ty + d / 2 + k as i32 * d, side);
        at = if e < ml { e + 1 } else { ml };
    }
}

/// One line of a page (4.B.7.2 step 4): a label named `TextRegion`, the text of the line with its colour spans taken out, a blink word
/// for each span.
#[inline(never)]
unsafe fn add_line(l: &mut Layer, k: usize, raw: &[u8], lx: i32, y: i32, side: usize) {
    let s = st();
    let Some(gi) = new_gadget(l) else { return };
    let g = gad(l, gi);
    g.kind = gui::K_LABEL;
    g.x = lx;
    g.y = y;
    g.w = l.w - lx - 5;
    g.h = 15;
    g.attribs = 0x411;
    g.fontnum = side as i32 + 1;
    g.colorf = colour(side * 4);
    g.set_name(text!("TextRegion"));
    let font = line_font();
    // a blink word's clock is the frame's tick, not the menu tick (4.B.7.3)
    let t = crate::mem::g().tick;
    let out = &mut elm!(s.lines, k);
    *out = [0; 128];
    let mut o = 0usize;
    let mut inside = false;
    let mut i = 0usize;
    while i < raw.len() {
        let b = el!(raw, i);
        if b == b'&' {
            if inside {
                inside = false;
                i += 1;
            } else {
                let letter = if i + 1 < raw.len() { el!(raw, i + 1) } else { 0 };
                let idx = side * 4 + match letter {
                    b'R' => 3,
                    b'Y' => 2,
                    b'G' => 1,
                    _ => 3,
                };
                i += 2;
                let a = i.min(raw.len());
                let mut e = a;
                while e < raw.len() && el!(raw, e) != b'&' && e - a < 127 {
                    e += 1;
                }
                let x = lx + font.map_or(0, |f| f.width(sl(out, 0, o)));
                add_blink(sl(raw, a, e), x, y, colour(idx), 94, 1.0, 0.25, t);
                inside = true;
            }
            continue;
        }
        if o < 127 {
            elm!(out, o) = b;
            o += 1;
        }
        i += 1;
    }
    // the label's text is the line, which the kit draws as one `text` item with the layer's font number (4.B.7.2 step 4)
    let g = gad(l, gi);
    copy(g.text.as_mut_ptr() as usize, out.as_ptr() as usize, o);
    g.tlen = o as i32;
}

/// Adds a blink word (4.B.7.3); nothing when 15 exist.
#[inline(never)]
unsafe fn add_blink(word: &[u8], x: i32, y: i32, a: i32, b: i32, pa: f32, pb: f32, t: i32) {
    let s = st();
    if s.nblink as usize >= NB {
        return;
    }
    let w = &mut elm!(s.blink, s.nblink as usize);
    s.nblink += 1;
    w.text = [0; 128];
    let n = word.len().min(127);
    copy(w.text.as_mut_ptr() as usize, word.as_ptr() as usize, n);
    w.x = x;
    w.y = y;
    w.a = a;
    w.b = b;
    w.pa = pa;
    w.pb = pb;
    w.phase = 0;
    w.next = 30.0f32 * pa + t as f32;
}

/// The blink words are drawn (4.B.7.3), in the font of the text, at the menu tick `t`.
#[inline(never)]
unsafe fn draw_blinks(t: i32) {
    let s = st();
    let ft = t as f32;
    for i in 0..s.nblink as usize {
        let w = &mut elm!(s.blink, i);
        if w.next < ft {
            if w.phase == 1 {
                w.next = 30.0f32 * w.pa + ft;
                w.phase = 0;
            } else {
                w.next = 30.0f32 * w.pb + ft;
                w.phase = 1;
            }
        }
        let c = if w.phase == 0 { w.a } else { w.b };
        display::Text(cs(cz(&s.lfont)), c, 254, 254, w.x, w.y, cs(cz(&w.text)));
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The windows of the briefing (4.B.8): the rules of the two hot spots, run after the update's redraw.

/// `%.1f` of a double, the exact binary value rounded half to even.
#[inline(never)]
unsafe fn fmt_tenths(v: f64, b: &mut Sb) {
    let bits = v.to_bits();
    let neg = bits >> 63 != 0;
    let e = ((bits >> 52) & 0x7ff) as i32;
    let m = bits & ((1u64 << 52) - 1);
    let (mant, ex) = if e == 0 { (m, -1074) } else { (m | (1u64 << 52), e - 1075) };
    let n = (mant as u128) * 10;
    let mut q: u128 = if ex >= 0 {
        n << (ex as u32).min(60)
    } else {
        let sh = (-ex) as u32;
        if sh >= 127 {
            0
        } else {
            let mut q = n >> sh;
            let r = n & ((1u128 << sh) - 1);
            let half = 1u128 << (sh - 1);
            if r > half || (r == half && q & 1 == 1) {
                q += 1;
            }
            q
        }
    };
    if q > 0xffff_ffff_ffff {
        q = 0xffff_ffff_ffff;
    }
    if neg {
        b.c(b'-');
    }
    b.i((q / 10) as i32).c(b'.').i((q % 10) as i32);
}

/// The text of 4.F.11 with no dots: a text whose width is above `lim` loses bytes from its end until it fits; its length.
#[inline(never)]
fn cut_len(font: &crate::fnt::Fnt, t: &[u8], lim: i32) -> usize {
    let mut n = t.len();
    while n > 0 && font.width(&t[..n]) > lim {
        n -= 1;
    }
    n
}

/// The sprite of frame `f` of an entry of the briefing's GAF with its offsets taken as 0 (4.B.8).
#[inline(never)]
unsafe fn sprite_zero(l: &Layer, gf: &Gaf, e: &crate::formats::GafEntry, f: usize, x: i32, y: i32) {
    let n = gui::stem_len(l);
    let nm = gui::pic_name(1, sl(&l.stem, 0, n), gf, e, f, true);
    display::Sprite(nm.ptr(), x, y);
}

/// `PLANET`'s rule (4.B.8.2).
#[inline(never)]
unsafe fn rule_planet(l: &mut Layer) {
    let s = st();
    // 1. the briefing's opener has started the narration (4.B.10), and a mission with a narration keeps `SHUTUP` at stage 1 until a click on it (4.B.8.2); a
    // mission with none (Unrecorded) drops it to 0 at the first run
    if s.bi[B_SHUT] > 0 && cz(&s.narr).is_empty() {
        let g = gad(l, s.bi[B_SHUT] as usize);
        if g.stage != 0 {
            g.stage = 0;
            gui::w().changed = 1;
        }
    }
    let gf = match Gaf::open(cz(&s.gaf_path)) {
        Some(g) => g,
        None => return,
    };
    let e = match gf.entry(cz(&s.rot_ent)) {
        Some(e) => e,
        None => return,
    };
    l.dirty = 1;
    // the sequence is stepped once
    if s.seq_left < 2 {
        s.seq_idx += 1;
        if s.seq_idx >= e.frames as i32 {
            s.seq_idx = 0;
        }
        s.seq_left = e.duration_in(&gf, s.seq_idx as usize) as i32;
    } else {
        s.seq_left -= 1;
    }
    if s.bi[B_PLANET] > 0 {
        gad(l, s.bi[B_PLANET] as usize).frame_base = s.seq_idx;
    }
    if let Some((w, h, _, _)) = e.frame(&gf, s.seq_idx as usize) {
        ui::target_layer(l);
        display::Fill(0, 0, 224, 107, gui::c(0));
        sprite_zero(l, &gf, &e, s.seq_idx as usize, 112 - w / 2, 53 - h / 2);
        // the offsets of the frames the rule drew stay 0 for the kit's own draws until the briefing closes (4.B.6.3, "The hot spots' kit draw")
        if s.bi[B_PLANET] > 0 {
            gad(l, s.bi[B_PLANET] as usize).zero_off = 2;
        }
    }
}

/// `PANORAMA`'s rule (4.B.8.1): the wind, the information window, the blink words, the panorama.
#[inline(never)]
unsafe fn rule_panorama(l: &mut Layer) {
    let s = st();
    let t = menu_tick(crate::mem::g().frame);
    // 1. the wind
    s.countdown -= 1;
    if s.countdown <= 0 {
        let d1 = crate::draw() as i32;
        let mut w = s.wind.wrapping_add(d1 % 5).wrapping_sub(2);
        w = w.max(s.wmin);
        w = w.min(s.wmax);
        s.wind = w;
        s.countdown = (crate::draw() as i32) % 63;
    }
    ui::target_layer(l);
    // 2.
    display::Fill(415, 0, 640, 107, gui::c(0));
    // 3.
    info_texts();
    // 4. (the blink words' clock is the frame's tick: constant while a briefing is open, 4.B.7.3)
    draw_blinks(crate::mem::g().tick);
    // 5.
    panorama(l, t);
}

#[inline(never)]
unsafe fn info_texts() {
    let s = st();
    let side = (fe().side & 1) as usize;
    let body = colour(side * 4);
    let name: &[u8] = if s.has_text != 0 { cz(&s.ifont) } else { cz(&el!(s.fonts, 0)) };
    let font = crate::fnt::open(name);
    let mut w = Sb::new();
    w.s(text!("Wind Speed : ")).i(s.wind);
    let n = font.map_or(w.n, |f| cut_len(&f, w.bytes(), 144));
    let tw = sl(w.bytes(), 0, n);
    display::Text(cs(name), body, 254, 254, 495, 20, cs(tw));
    let mut g = Sb::new();
    g.s(text!("Gravity : "));
    fmt_tenths(s.grav as f64 * 0.008928571428571428f64, &mut g);
    let n = font.map_or(g.n, |f| cut_len(&f, g.bytes(), 144));
    let tg = sl(g.bytes(), 0, n);
    display::Text(cs(name), body, 254, 254, 495, 40, cs(tg));
}

#[inline(never)]
unsafe fn panorama(l: &mut Layer, t: i32) {
    let s = st();
    let gf = match Gaf::open(cz(&s.gaf_path)) {
        Some(g) => g,
        None => return,
    };
    let e = match gf.entry(cz(&s.pan_ent)) {
        Some(e) => e,
        None => return,
    };
    let count = e.frames;
    if count == 0 {
        return;
    }
    let mut total = 0i32;
    for k in 0..count {
        total += e.frame(&gf, k).map_or(0, |f| f.0);
    }
    if s.pan_next < t {
        s.scroll = (s.scroll + 1) as i16 as i32;
        if s.scroll == total {
            s.scroll = 0;
        }
        s.pan_next = t + 2;
    }
    l.dirty = 1;
    if s.bi[B_PAN] > 0 {
        gad(l, s.bi[B_PAN] as usize).frame_base = (t / 3) % count as i32;
    }
    display::Fill(45, 130, 595, 253, gui::c(0));
    let mut x = 45 - s.scroll;
    for k in 0..=count {
        let f = k % count;
        sprite_zero(l, &gf, &e, f, x, 130);
        x += e.frame(&gf, f).map_or(0, |fr| fr.0);
    }
    if let Some(mk) = gf.entry(text!("PanMask")) {
        sprite_zero(l, &gf, &mk, (fe().side & 1) as usize, 0, 0);
    }
    if s.bi[B_PAN] > 0 {
        gad(l, s.bi[B_PAN] as usize).zero_off = 2;
    }
}

/// The rules of the two hot spots run in the update's pass (4.3.13 step 7) unless a gadget before them was selected.
#[inline(never)]
unsafe fn brief_rules() {
    let l = match gui::top() {
        Some(l) if l.is(text!("MSNBRIEF.GUI")) => l,
        _ => return,
    };
    let s = st();
    let sg = s.sel_gi;
    s.sel_gi = 0;
    // the pass ends at the first gadget selected: `PrevMenu` and `Start` come before the hot spots, and a key command that selects
    // (Space on `SHUTUP`) ends the pass after gadget 1
    if sg == s.bi[B_PREV] || sg == s.bi[B_START] || (sg == s.bi[B_SHUT] && s.sel_key != 0) {
        return;
    }
    if s.pl_ok != 0 {
        rule_planet(l);
    }
    if s.pan_ok != 0 {
        rule_panorama(l);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The briefing's controls (4.B.6.4) and the start of the mission (4.B.9).

#[inline(never)]
unsafe fn br_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let g = gi as i32;
    let ww = gui::w();
    ww.hot = -1;
    s.sel_gi = g;
    s.sel_key = !matches!(ww.point_msg, 2 | 3 | 4 | 5) as i32;
    if g == s.bi[B_START] {
        play(text!("BIGBUTTON"));
        release_cursor();
        sound::StopStream();
        blank();
        cap::begin();
        fe().pend = P_MATCH;
        return false;
    }
    if g == s.bi[B_PREV] {
        sound::StopStream();
        play(text!("PREVIOUS"));
        blank();
        cap::begin();
        // the release's own frame shows what its update gives; the Leaving frame of this release is the next (4.A.2.1, clause 3)
        fe().stage = if s.origin == 2 { ST_BACK_END } else { ST_NG_BLANK };
        return false;
    }
    if g == s.bi[B_SHUT] {
        play(text!("OPTIONS"));
        if gad(l, gi).stage == 0 {
            sound::StopStream();
        } else {
            crate::music::narration(cz(&s.narr));
        }
        play(text!("SMALLBUTTON"));
        return true;
    }
    if g == s.bi[B_MORE] || g == s.bi[B_TEXT] {
        play(text!("MORE"));
        if s.has_text != 0 {
            show_page(l);
            gui::w().changed = 1;
        }
    }
    true
}

/// The `missionname` of the mission loaded (4.B.4.2), with its number as the campaign file spells it: `1: A Hero Returns`.
#[inline(never)]
pub unsafe fn mission_name() -> &'static [u8] {
    let s = st();
    sref(&el!(s.mname, (s.mission.max(0) as usize).min(NM - 1)))
}

/// `StartMatch` for the campaign's mission (4.B.9), in the frame after the release of `Start` (the frame that holds the briefing's close and
/// a second blank): game type 1, the campaign, the settings' map name (not the mission's name), the session difficulty, no player (every
/// slot open: the mission's file decides them), the other fields 0.
#[inline(never)]
unsafe fn start_campaign() {
    let s = st();
    let rec = s.rec.as_mut_ptr() as usize;
    zero(rec, 320);
    wi32(rec, 1);
    wi32(rec + 4, s.cname.as_ptr() as i32);
    s.cmap = [0; 128];
    strcopy(&mut s.cmap, crate::fe_skirm::settings_map());
    wi32(rec + 8, s.cmap.as_ptr() as i32);
    wi32(rec + 12, fe().difficulty);
    // `map` does not name the mission: `losType`, which a campaign's record leaves unread, tells a live host its number, from 1
    wi32(rec + 28, s.mission.max(0) + 1);
    // the viewer's side of the load's frames is the session side (4.A.6.2), the files of the match the mission's (4.B.9)
    let gg = g();
    gg.side = fe().side & 1;
    gg.difficulty = fe().difficulty;
    gg.map = [0; 256];
    let n = cz(&s.cmap).len();
    copy(gg.map.as_mut_ptr() as usize, s.cmap.as_ptr() as usize, n);
    gg.map_file = [0; 256];
    let mi = (s.mission.max(0) as usize).min(NM - 1);
    let b = base_name(cz(&el!(s.mfile, mi)));
    copy(gg.map_file.as_mut_ptr() as usize, b.as_ptr() as usize, b.len().min(255));
    gg.file_kept = 1;
    set_game_palette();
    start_match(rec);
    blank();
    begin_loading(true);
}

// ---------------------------------------------------------------------------------------------------------------------
// The hooks of the module.

#[inline(never)]
pub unsafe fn selected(l: &mut Layer, gi: usize, _btn: i32) -> Option<bool> {
    if l.is(text!("NEWGAME.GUI")) {
        Some(ng_selected(l, gi))
    } else if l.is(text!("MSNBRIEF.GUI")) {
        Some(br_selected(l, gi))
    } else {
        None
    }
}

#[inline(never)]
pub unsafe fn on_close(l: &mut Layer) -> bool {
    l.is(text!("NEWGAME.GUI")) || l.is(text!("MSNBRIEF.GUI"))
}

#[inline(never)]
pub unsafe fn stage(stg: i32) -> bool {
    match stg {
        ST_NG_BLANK => {
            release_cursor();
            blank();
            fe().stage = ST_NG_FULL;
        }
        ST_NG_FULL => {
            ng_full();
            if fe().stage == ST_NG_FULL {
                fe().stage = ST_RUN;
            }
            body();
        }
        ST_BR_OPEN => brief_open(),
        ST_BR_PIC => {
            // the opening ends with step 8 (4.B.6.2): the frame's rules run from the next frame on
            brief_pic();
            fe().stage = ST_RUN;
            // the frame goes on as a steady frame with the same tick (4.B.6.2 step 9): the copy, the update's redraw, the two rules
            body();
        }
        ST_BR_START => start_campaign(),
        ST_BACK_END => {
            release_cursor();
            blank();
            let f = fe();
            f.mode = MODE_END;
            let e = en();
            e.state = 5;
            e.sub = 0;
            st().reopen = 1;
            st().reopen_d = 1;
        }
        _ => return false,
    }
    true
}

#[inline(never)]
pub unsafe fn hook_select(l: &mut Layer) {
    if l.is(text!("NEWGAME.GUI")) {
        camp_check(l);
    }
}

#[inline(never)]
pub unsafe fn list_changed(l: &mut Layer, _gi: usize) {
    if l.is(text!("NEWGAME.GUI")) {
        camp_check(l);
    }
}

#[inline(never)]
pub unsafe fn slider_changed(_l: &mut Layer, _gi: usize) {}

#[inline(never)]
pub unsafe fn pend(p: i32) -> bool {
    match p {
        P_NONE => {
            brief_rules();
            false
        }
        P_BRIEF_NOW => {
            brief_open();
            true
        }
        P_MATCH => {
            // the frame of the release ends with its blank; the call is made in the next frame, after the briefing's close
            fe().stage = ST_BR_START;
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The campaign parts of the end screens (4.F.6, 4.F.7, 4.F.13).

/// True while the end mission screen is being opened again from the briefing (until its frame d).
pub unsafe fn reopening() -> bool {
    st().reopen_d != 0
}

/// True once after the end mission screen was opened again from the briefing (4.F.7, "Coming back to the screen from the frontend"):
/// its frame d then goes on with the copy of the layers and the first run of end state 7 (see `notes/needs_fe_camp.md`).
#[inline(never)]
pub unsafe fn take_reopened() -> bool {
    let s = st();
    let r = s.reopen_d != 0;
    s.reopen_d = 0;
    r
}

/// The mission with index `i` exists in the campaign loaded (4.B.4.2: the plain test of 4.F.6 branch A).
#[inline(never)]
pub unsafe fn mission_exists(i: i32) -> bool {
    st().cn > i
}

/// Taking the statistics in a campaign (4.F.13): the byte of the current mission is `W` for a win, else `L`.
#[inline(never)]
pub unsafe fn mission_result(won: bool) {
    let e = en();
    if (0..25).contains(&e.mission) {
        e.status[e.mission as usize] = if won { b'W' } else { b'L' };
    }
}

/// The glamour file name of the mission (4.F.6): `<glamour>` of the mission file, or `Arm01` when `bitmaps/glamour/<glamour>.pcx` is
/// missing; empty when the mission has no glamour key.
#[inline(never)]
unsafe fn glamour_name(dst: &mut [u8; 48]) -> bool {
    let mut gk = [0u8; 48];
    mission_key(en().mission, text!("glamour"), &mut gk);
    let b = base_name(cz(&gk));
    if b.is_empty() {
        return false;
    }
    let mut p = Sb::new();
    p.s(text!("bitmaps/glamour/")).s(b).s(text!(".pcx"));
    if crate::fs::exists(p.bytes()) {
        strcopy(dst, b);
    } else {
        strcopy(dst, text!("Arm01"));
    }
    true
}

/// Branches A and B of the end state 5 (4.F.6); true when one was taken.
#[inline(never)]
pub unsafe fn end_branch() -> bool {
    let s = st();
    let e = en();
    if s.reopen != 0 {
        // the screen comes back from the briefing: no fade, glamour or new copy
        s.reopen = 0;
        return false;
    }
    if e.game_type != 1 || e.result == 0 {
        return false;
    }
    let mut nm = [0u8; 48];
    mission_key(e.mission, text!("nomovie"), &mut nm);
    if !mission_exists(e.mission + 1) && atoi(cz(&nm)) == 0 {
        // branch A: the movie has no call; the module goes to the main menu (4.A.3.6)
        e.state = -1;
        open_main_menu();
        return true;
    }
    let mut gl = [0u8; 48];
    if !glamour_name(&mut gl) {
        return false;
    }
    glamour_screen(&gl)
}

/// Branch B (4.F.6): the palette is zero, the picture is drawn on the screen, the fade begins.
#[inline(never)]
unsafe fn glamour_screen(name: &[u8; 48]) -> bool {
    let s = st();
    let mut pn = Sb::new();
    pn.s(text!("glamour\\")).s(cz(name));
    let i = match pic_request(pn.bytes(), false) {
        Some(i) => i,
        None => return false,
    };
    // the fade starts from black and goes to the picture's palette
    s.cur_pal = [0; 1024];
    s.goal_pal = el!(fe().pc, i).pal;
    give_palette(s.cur_pal.as_ptr() as usize);
    let mut tn = Sb::new();
    tn.s(text!("bitmaps\\glamour\\")).s(cz(name)).s(text!(".PCX"));
    gui::target_screen();
    display::Blit(tn.ptr(), 0, 0);
    s.fade_next = menu_tick(crate::mem::g().frame) + 1;
    s.fade_done = 0;
    s.started = 0;
    s.deadline = 0;
    en().state = 6;
    true
}

/// The palette fade's step (4.F.6): every byte rises by the same amount at each step, the goal's byte divided by 5 (toward zero) and at
/// least 1 for a goal that is not 0, and stops at the goal; true when the palette equals the goal after the step.
#[inline(never)]
unsafe fn fade_step() -> bool {
    let s = st();
    let mut same = true;
    for k in 0..1024 {
        let (c, g_) = (s.cur_pal[k] as i32, s.goal_pal[k] as i32);
        let mut am = g_ / 5;
        if g_ != 0 && am < 1 {
            am = 1;
        }
        let n = (c + am).min(g_);
        s.cur_pal[k] = n as u8;
        if n != g_ {
            same = false;
        }
    }
    same
}

/// "Click to continue." (4.F.6): five `text` items on the screen.
#[inline(never)]
unsafe fn click_text() {
    let nm: &[u8] = if fe().fnt == 1 { text!("console") } else { text!("comix") };
    let msg = text!("Click to continue.");
    let wd = crate::fnt::open(nm).map_or(0, |f| f.width(msg));
    let x = (640 - wd) >> 1;
    let y = 460;
    gui::target_screen();
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        display::Text(cs(nm), gui::c(0), 254, -1, x + dx, y + dy, cs(msg));
    }
    display::Text(cs(nm), gui::c(15), 254, -1, x, y, cs(msg));
}

/// End state 6 (4.F.6): the palette fade, then the wait for a key or a button. A frame whose palette is not the goal when it begins
/// makes the step (when the next fade time is at or below T) and sets the deadline T + 30, the frame that reaches the goal included; a
/// frame whose palette is the goal when it begins is done.
#[inline(never)]
pub unsafe fn end_state6() {
    let s = st();
    let t = menu_tick(crate::mem::g().frame);
    if s.fade_done == 0 {
        if s.fade_next <= t {
            if fade_step() {
                s.fade_done = 1;
            }
            give_palette(s.cur_pal.as_ptr() as usize);
            s.fade_next = t + 1;
        }
        s.deadline = t + 30;
        s.started = 0;
        return;
    }
    if s.started == 0 {
        crate::music::narration(cz(&s.gsound));
        s.started = 1;
    }
    let mut open = false;
    if s.deadline < t && (ui::key_pop().is_some() || ui::u().mbtn != 0) {
        // the key is taken: `StopStream`, and the end mission screen's opening begins in this frame (4.F.7, "Opening from the glamour
        // screen"): frame a is a blank; frames b, c and d follow as end state 5's steps 1, 2 and 3
        sound::StopStream();
        open = true;
    }
    if t > s.deadline + 150 {
        click_text();
    }
    if open {
        blank();
        let e = en();
        e.sub = 1;
        e.state = 5;
    }
}

/// `end_fill_missions` (4.F.7, "The layer's state after frame d", the case `next` is true): the mission list and what goes with it.
#[inline(never)]
pub unsafe fn end_fill_missions(l: &mut Layer) {
    let s = st();
    let e = en();
    // the mission is selected again in the data of 4.B (its glamour and brief come from there)
    load_mission(e.mission);
    let n = (s.cn as usize).min(25);
    for k in 0..n {
        let mark: &[u8] = match e.status[k] {
            b'L' => &[255, 32],
            b'W' => &[254, 32],
            b'U' => &[253, 32],
            _ => b"",
        };
        put_row(&mut elm!(s.rows_m, k), mark, sref(&el!(s.mname, k)));
    }
    let mi = match gui::find_exact(l, text!("Missions")) {
        Some(i) => i,
        None => return,
    };
    {
        let g = gad(l, mi);
        g.rows = s.rows_m.as_ptr() as u32;
        g.maxchars = 64;
        g.rstride = 64;
        g.nrows = n as i32;
        g.first_row = 0;
        g.sel = 0;
    }
    if let Some(k) = gui::find_exact(l, text!("KNOB")) {
        let g = gad(l, k);
        g.range = g.h - g.knobsize - 3;
        g.knob = 0;
    }
    scroll_to(l, mi, e.mission);
    if e.result == 1 {
        scroll_to(l, mi, e.mission + 1);
    }
    if let Some(k) = gui::find_exact(l, text!("Difficulty")) {
        let d = fe().difficulty;
        if (0..=2).contains(&d) {
            gad(l, k).stage = d;
        }
    }
    gui::w().changed = 1;
}

/// The list's selected row becomes `sel` and is scrolled into view; the slider follows the first row.
#[inline(never)]
unsafe fn scroll_to(l: &mut Layer, li: usize, sel: i32) {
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
    g.sel = sel;
    if sel < g.first_row || sel > g.first_row + f - 1 {
        g.first_row = sel.min(largest).max(0);
    }
    let (assoc, first) = (g.assoc, g.first_row);
    for j in 1..l.ngad as usize {
        let sl = gad(l, j);
        if sl.kind == gui::K_SLIDER && sl.assoc == assoc && sl.w < sl.h && largest > 0 {
            sl.knob = ((sl.range as f64) * (first as f64) / (largest as f64)) as i32;
        }
    }
}

/// The ENDED frame's copy of the loaded mission's index (3.F; 4.F.3: only in a campaign match).
pub unsafe fn take_mission() {
    en().mission = st().mission;
}

/// `Start` or a double click on a mission of the end mission screen (4.F.7, "What the gadgets do"); true when the layer stays.
#[inline(never)]
pub unsafe fn end_start(l: &mut Layer) -> bool {
    let s = st();
    let e = en();
    let sel = match gui::find_exact(l, text!("Missions")) {
        Some(i) => gad(l, i).sel,
        None => -1,
    };
    if !load_mission(sel) {
        gui::w().hot = -1;
        return true;
    }
    // the frontend goes to the main menu as a base and enters the briefing with the screen mode 2
    // the statistics copy stays as the match left it: the screen opens again from it (4.F.7, "What is written where");
    // the end values become game type 1 (the result byte and the flag are read by no rule)
    e.game_type = 1;
    e.state = -1;
    s.origin = 2;
    let f = fe();
    f.mode = MODE_MENUS;
    f.stage = ST_BR_OPEN;
    false
}
