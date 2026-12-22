//! The multiplayer menus (frontend spec 4.E: the provider screen, the TCP/IP, serial and modem screens, the game list, the new game
//! screen, the score reporting screen and the message boxes) and the game type 3 end states (4.F.8).
//!
//! The module has no network, no settings and no providers (gaps G1 to G9 of the spec): every fact a screen needs from the host is
//! asked of the functions of `mod host` below, which answer as the spec says for a module that is given none (no provider, no service,
//! no lobby, every connection attempt failing, no list of games, no modem). The settings are read as absent at `Load` and a written
//! value is kept in the module's memory (G3).

use crate::fe::*;
use crate::gui::{self, gad, Layer};
use crate::mem::*;
use crate::{fe_msg, text, ui};

// ---- numbers of the module's own: its stages (`fe.stage`) and the actions it asks for after an update (`fe.pend`) -------------------

/// The provider stage's entry step (4.E.2, 4.E.3 steps 1 to 4): ends with the blank of step 4.
const S_PROV: i32 = ST_MP;
/// The provider screen's second part (4.E.3 steps 4 to 9, 4.E.2 step 4).
const S_PROV2: i32 = ST_MP + 1;
/// The connection stage (4.E.1): the frame of the connection attempt.
const S_CONN: i32 = ST_MP + 2;
/// The game list's opening after its blank (4.E.7 steps 2 to 6, the first showing of the refresh's box).
const S_LIST: i32 = ST_MP + 3;
/// The second showing of the refresh's box (4.E.7, "The refresh"): no item of its own.
const S_REF2: i32 = ST_MP + 4;
/// The frame in which the host is asked for the list of games (4.E.7, "The refresh").
const S_REF3: i32 = ST_MP + 5;
/// The new game screen opens (4.E.8): the frame after the blank of `New`.
const S_NEW: i32 = ST_MP + 6;
/// The score reporting rule, then the battle room (4.E.8 "Create" step 6, 4.E.7 after a join).
const S_SCORE: i32 = ST_MP + 7;
/// The join attempt (4.E.7, "Join or watch" step 6).
const S_JOIN: i32 = ST_MP + 8;
/// The frame that moves the flow from the game list stage to the provider stage (4.E.7 step 6): no item.
const S_BRIDGE: i32 = ST_MP + 9;

/// After the main menu's `MULTI` (4.E.2): the main menu has closed, the screen is blanked.
const A_MAIN: i32 = P_MP;
/// The address stage (4.E.3, the chosen provider's kind decides).
const A_ADDR: i32 = P_MP + 1;
/// The connection stage in the next frame.
const A_CONN: i32 = P_MP + 2;
/// The provider stage's entry step in the next step.
const A_PROV: i32 = P_MP + 3;
/// The game list opens (4.E.7).
const A_LIST: i32 = P_MP + 4;
/// The new game screen opens (4.E.8).
const A_NEW: i32 = P_MP + 5;
/// The refresh of `Update` (4.E.7).
const A_REFRESH: i32 = P_MP + 6;
/// The battle room opens (4.G.2).
const A_ROOM: i32 = P_MP + 7;
/// The join attempt (4.E.7, "Join or watch", step 6).
const A_JOIN: i32 = P_MP + 8;
/// The new game is created (4.E.8, "Create", step 6).
const A_CREATE: i32 = P_MP + 9;
/// The score reporting screen's `OK` (4.E.9): the stage moves on.
const A_REPORT: i32 = P_MP + 10;

/// The kinds of a provider (G1: the command line's numbers).
const K_TCP: i32 = 1;
const K_IPX: i32 = 2;
const K_MODEM: i32 = 3;
const K_SERIAL: i32 = 4;

// ---- the module's state ------------------------------------------------------------------------------------------------------------

/// One connection provider (G1): its name and its kind.
#[repr(C)]
#[derive(Clone, Copy)]
struct Prov {
    name: [u8; 32],
    kind: i32,
}

/// One entry of the game list (4.E.7, "The game list rows"; G2).
#[repr(C)]
#[derive(Clone, Copy)]
struct Game {
    /// The 32-byte name field: the game name is its first 16 characters, the map's name the next 15.
    field: [u8; 32],
    players: i32,
    players_max: i32,
    flags: i32,
    version: i32,
    memory: i32,
    metal: i32,
    energy: i32,
    ping_limit: i32,
    /// The entry's settings record (the 16-bit word at byte 4: bit 0, a password is required).
    settings: [u8; 8],
}

const N_PROV: usize = 10;
const N_GAMES: usize = 20;
const N_ACC: usize = 20;
const REC: usize = 258;
/// Row storage: `N_SLOT` lists of up to 20 rows of 32 bytes (the kit's row size).
const N_SLOT: usize = 15;
const SL_PROV: usize = 10;
const SL_MODEMS: usize = 11;
const SL_ACC: usize = 12;
const SL_PORTS: usize = 13;
const SL_SPEEDS: usize = 14;

#[repr(C)]
struct Mp {
    // the settings (G3): `Nickname`, `Game Name`, `Password`, `TCPADDR`, `SERBAUD`, `SERPORT`, `MODEMNUMBERS`
    nick: [u8; 17],
    game: [u8; 17],
    pw: [u8; 11],
    tcp: [u8; 128],
    tcp_has: i32,
    serbaud: i32,
    serbaud_has: i32,
    serport: i32,
    serport_has: i32,
    numbers: [u8; N_ACC * REC],
    numbers_has: i32,
    // the flags of the address screens (4.E.2 step 1) and the chosen provider (4.E.3)
    host: i32,
    done: i32,
    chosen_kind: i32,
    /// The command line's provider choice (G1), forgotten after the first look (4.E.2 step 4).
    cmd_kind: i32,
    // the error line (4.E.1)
    err: [u8; 256],
    // the local player's join state (G6)
    pw_local: [u8; 11],
    watching: i32,
    reject: i32,
    join_watch: i32,
    // the providers (4.E.3 step 6)
    n_prov: i32,
    prov: [Prov; N_PROV],
    // the connection attempt's inputs (4.E.4 to 4.E.6, out of scope)
    port_no: i32,
    speed: i32,
    // the modem screen (4.E.6)
    m_names: [u8; 200],
    acc: [u8; N_ACC * REC],
    acc_valid: i32,
    acc_tmp: [u8; REC],
    // the game list
    n_games: i32,
    games: [Game; N_GAMES],
    join_rec: Game,
    /// 1 while the refresh is part of the screen's opening (4.E.7 step 6), 0 for the refresh of `Update`.
    opening: i32,
    // the tracking of a list's selected row by the keys (the kit's Up and Down do not run the owner's rule)
    cur_prev: i32,
    /// The end state 1's run: 1 after its first frame (4.F.8).
    end_ph: i32,
    rows: [[[u8; 32]; 20]; N_SLOT],
}

#[inline(always)]
unsafe fn st() -> &'static mut Mp {
    &mut *((R_FE + 0x18_0000) as *mut Mp)
}

/// Length of the NUL-ended string in `b` (all of it when it holds no NUL).
#[inline(never)]
fn slen(b: &[u8]) -> usize {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    n
}

fn cstr_of(b: &[u8]) -> &[u8] {
    &b[..slen(b)]
}

// ---- what the host would give (G1 to G9) ---------------------------------------------------------------------------------------------

/// The facts the interface gives no slot for. Each function answers as the spec says for a module that is given none.
mod host {
    use super::*;

    /// G1: the providers. No slot gives a list: none.
    pub unsafe fn providers(_s: &mut Mp) -> usize {
        0
    }
    /// G1: the command line's provider (1 to 4, 0 none).
    pub fn cmd_provider() -> i32 {
        0
    }
    /// G1: the command line's direct TCP/IP address.
    pub fn cmd_address() -> Option<&'static [u8]> {
        None
    }
    /// G1: the command line asked to host a game.
    pub fn cmd_host() -> bool {
        false
    }
    /// G1: the number of online services the host reports.
    pub fn services() -> usize {
        0
    }
    /// G1: service `k`: its id (-1 is skipped) and its name.
    pub fn service(_k: usize) -> (i32, &'static [u8]) {
        (-1, b"")
    }
    /// G1: runs service `k`: its result (0 ends the game) and its message.
    pub fn service_run(_k: usize) -> (i32, &'static [u8]) {
        (1, b"")
    }
    /// G1, G8: the connection attempt (to a provider of `kind`; `host` for the address screens' host button). No call makes it: it fails.
    pub fn connect(_kind: i32, _host: bool) -> bool {
        false
    }
    /// G2: asks for the list of games; the count, or -1 when the host gave no list (a failure).
    pub unsafe fn games(_s: &mut Mp) -> i32 {
        -1
    }
    /// G8: the join attempt (a watcher's when `watch`). No call makes it: it fails.
    pub fn join(_watch: bool) -> bool {
        false
    }
    /// G4: the modem names, one after the other in the order the host gives them, or None when the host cannot give them.
    pub fn modems() -> Option<usize> {
        None
    }
    /// G4: name `i` of the modems.
    pub fn modem_name(_i: usize) -> &'static [u8] {
        b""
    }
    /// G5: the lobby player name of an online configuration.
    pub fn lobby_name() -> Option<&'static [u8]> {
        None
    }
    /// G5: the lobby password of an online configuration.
    pub fn lobby_password() -> Option<&'static [u8]> {
        None
    }
    /// G5: the host's user name.
    pub fn user_name() -> &'static [u8] {
        b""
    }
    /// G7: the preferred language is set and is not `english`.
    pub fn language_not_english() -> bool {
        false
    }
    /// G7: the number of score reporting services (with the stock host 0).
    pub fn report_count() -> usize {
        0
    }
    /// G7: the name of reporting service `i`.
    pub fn report_name(_i: usize) -> &'static [u8] {
        b""
    }
    /// G7: tells the host the mask of the reporting services that were ticked.
    pub fn report_mask(_m: i32) {}
}

// ---- the module's calls ---------------------------------------------------------------------------------------------------------------

pub unsafe fn load() {
    zero(R_FE + 0x18_0000, core::mem::size_of::<Mp>());
    // G3: every key reads as absent: the stored strings are empty
}

/// The main menu's `MULTI` asks for the provider stage (4.E.2): the menu's layer closes after this handler; the pend then blanks.
pub unsafe fn open_from_main() {
    fe().pend = A_MAIN;
}

/// Leaving the battle room (4.E.1, "The flow"): back to the game list stage when the provider is not a modem and not a serial one, to
/// the provider stage when it is. For the battle room's code (4.G): call it where the room is left, with the room's layers closed.
#[inline(never)]
pub unsafe fn leave_room() {
    let f = fe();
    f.mode = MODE_MENUS;
    let k = st().chosen_kind;
    if k == K_MODEM || k == K_SERIAL {
        f.stage = S_PROV;
    } else {
        open_list();
    }
}

// ---- the lists (4.E.1, "Rows") ---------------------------------------------------------------------------------------------------------

/// Writes row `r` of the storage of list slot `slot` (at most 31 characters).
unsafe fn put_row(slot: usize, r: usize, t: &[u8]) {
    let p = st().rows[slot].as_mut_ptr();
    let row = &mut *p.add(r);
    strcopy(row, &t[..t.len().min(31)]);
}

/// Sets the rows of a list to the first `n` rows of slot `slot`: the first shown row and the selected row are 0; the list's slider (and
/// its end buttons) is active exactly when the rows do not all fit the list's height (4.E.1).
#[inline(never)]
unsafe fn set_rows(l: &mut Layer, gi: usize, slot: usize, n: usize) {
    let p = st().rows[slot].as_ptr() as usize;
    {
        let g = gad(l, gi);
        g.rows = p as u32;
        g.nrows = n as i32;
        g.first_row = 0;
        g.sel = 0;
    }
    gui::bar_from_list(l, gi);
    let (assoc, fit) = {
        let g = &*gad(l, gi);
        (g.assoc, g.h / g.itemh.max(1))
    };
    let on = n as i32 > fit;
    for j in 1..l.ngad as usize {
        let b = gad(l, j);
        let bar = b.kind == gui::K_SLIDER && b.assoc == assoc && b.w < b.h;
        let end = b.kind == gui::K_BUTTON && b.assoc == assoc && b.attribs & 0x2000 != 0 && b.attribs & 0x400 != 0;
        if bar || end {
            b.active = on as i32;
        }
    }
}

/// Selects row `r` of a list (4.E.1): its selected row is `r`; when `r` is not among the shown rows the first shown row becomes `r`, at
/// most the greatest first row; the slider's knob follows (4.3.8, "The list to the bar").
#[inline(never)]
unsafe fn select_row(l: &Layer, gi: usize, r: i32) {
    let (assoc, first, lastf) = {
        let g = gad(l, gi);
        let per = (g.h / g.itemh.max(1)).max(1);
        let lastf = (g.nrows - per).max(0);
        g.sel = r;
        if r < g.first_row || r > g.first_row + per - 1 {
            g.first_row = r.min(lastf).max(0);
        }
        (g.assoc, g.first_row, lastf)
    };
    follow_bar(l, assoc, first, lastf);
}

/// The knob of the slider of group `assoc` follows the first row (4.3.8): trunc(range x first / last first row), left alone at 0.
#[inline(never)]
unsafe fn follow_bar(l: &Layer, assoc: i32, first: i32, lastf: i32) {
    if lastf <= 0 {
        return;
    }
    for j in 1..l.ngad as usize {
        let s = gad(l, j);
        if s.kind == gui::K_SLIDER && s.assoc == assoc && s.active != 0 {
            s.knob = ((s.range as f64) * (first as f64) / (lastf as f64)) as i32;
        }
    }
}

// ---- the text inputs (4.E.1, "A text input's maximum", quirk E-Q1) ---------------------------------------------------------------------

/// Sets a text input's text and its maximum (0: the file's maximum stays).
#[inline(never)]
unsafe fn set_input(l: &Layer, gi: usize, t: &[u8], max: i32) {
    gui::set_text(l, gi, t, false);
    if max > 0 {
        gad(l, gi).maxchars = max.min(127);
    }
    gad(l, gi).caret = gad(l, gi).tlen;
}

/// A text input becomes current and focused, its caret at its end; with `eq1` it is emptied first when its text is longer than its
/// maximum (E-Q1).
#[inline(never)]
unsafe fn focus_input(l: &mut Layer, gi: usize, eq1: bool) {
    {
        let g = gad(l, gi);
        if eq1 && g.tlen > g.maxchars {
            g.text = [0; 128];
            g.tlen = 0;
        }
        g.caret = g.tlen;
    }
    l.cur = gi as i32;
    st().cur_prev = gi as i32;
    gui::w().focus = gi as i32;
    ui::keys_clear();
    gui::w().changed = 1;
}

/// A gadget becomes the current one (a button: the focus stays clear).
#[inline(never)]
unsafe fn make_current(l: &mut Layer, gi: usize) {
    l.cur = gi as i32;
    st().cur_prev = gi as i32;
    gui::w().focus = -1;
    gui::w().changed = 1;
}

/// E-Q1 for the keyboard's navigation: a text input that has become current by the keys while longer than its maximum is emptied.
#[inline(never)]
unsafe fn eq1_check(l: &mut Layer) {
    let s = st();
    let cur = l.cur;
    if cur == s.cur_prev {
        return;
    }
    s.cur_prev = cur;
    if cur <= 0 || cur >= l.ngad {
        return;
    }
    let ww = gui::w();
    let down = ww.point_msg == 2 || ww.point_msg == 4;
    let g = gad(l, cur as usize);
    if g.kind == gui::K_INPUT && g.tlen > g.maxchars && !down {
        g.text = [0; 128];
        g.tlen = 0;
        g.caret = 0;
    }
}

#[inline(never)]
unsafe fn labels_shadow(l: &Layer) {
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.kind == gui::K_LABEL {
            g.attribs |= 8;
        }
    }
}

/// Opens a layer of the module from its file with the open modes; the layer, or None when the file is missing.
#[inline(never)]
unsafe fn open_layer(file: &[u8], modes: i32) -> Option<&'static mut Layer> {
    gui::w().key_commands = 1;
    if !gui::open(file, modes, gui::LK_FE) {
        return None;
    }
    let l = gui::top()?;
    let s = st();
    s.cur_prev = l.cur;
    Some(l)
}

unsafe fn named(l: &Layer, n: &[u8]) -> Option<usize> {
    gui::find_exact(l, n)
}

/// The text of the gadget `n` of the layer (empty when there is none).
#[inline(never)]
unsafe fn text_of(l: &Layer, n: &[u8]) -> &'static [u8] {
    match named(l, n) {
        Some(i) => gad(l, i).text(),
        None => b"",
    }
}

/// The layer stays: the selection is cleared.
fn stay() -> bool {
    gui::w().hot = -1;
    true
}

/// A message box of 4.E.10 (`OK` shown, fitted to the text), asked for after the update.
unsafe fn msg(t: &[u8], wrap: i32) {
    fe_msg::open(t, wrap, true, true);
}

// ---- the error line (4.E.1) -----------------------------------------------------------------------------------------------------------

unsafe fn set_err(t: &[u8]) {
    strcopy(&mut st().err, &t[..t.len().min(249)]);
}

/// The error line is shown in a message box of the line's width in the large font + 20 and emptied (4.E.1, 4.A.3.5).
#[inline(never)]
unsafe fn show_err() {
    let s = st();
    let n = slen(&s.err);
    if n == 0 {
        return;
    }
    let wd = gui::font(false).map(|f| f.width(&s.err[..n])).unwrap_or(0);
    msg(&s.err[..n], wd + 20);
    s.err = [0; 256];
}

/// The text of a join reject reason (4.E.10, 4.F.8).
#[inline(never)]
unsafe fn reject_text(r: i32) -> &'static [u8] {
    match r {
        3 => text!("The game is closed"),
        4 => text!("You did not have the correct password"),
        5 => text!("The game is full"),
        6 => text!("You have lost connection with the game"),
        7 => text!("You need a unit you don't have for this game"),
        8 => text!("You need a newer version of the game to enter"),
        9 => text!("No watching is allowed for this game"),
        10 => text!("The creator has left the game"),
        _ => text!("You were rejected from the game"),
    }
}

// ---- the stages ---------------------------------------------------------------------------------------------------------------------------

/// A frame of a stage this module owns.
#[inline(never)]
pub unsafe fn stage(st_: i32) -> bool {
    match st_ {
        S_PROV => prov_step(),
        S_PROV2 => prov_pic(),
        S_CONN => conn_step(),
        S_LIST => list_full(),
        // the second showing of the refresh's box: no item of its own; then the host is asked
        S_REF2 => fe().stage = S_REF3,
        S_REF3 => refresh_ask(),
        S_NEW => new_open(),
        S_SCORE => {
            if !score_rule() {
                room_stage();
            }
        }
        S_JOIN => join_attempt(),
        S_BRIDGE => fe().stage = S_PROV,
        _ => return false,
    }
    true
}

/// An action that a handler asked for runs after the update (`fe.pend`).
#[inline(never)]
pub unsafe fn pend(p: i32) -> bool {
    match p {
        A_MAIN => {
            // 4.A.3.4: the screen is blanked (the frame's last item) and the multiplayer screens open in the next frame
            blank();
            fe().stage = S_PROV;
        }
        A_ADDR => addr_stage(),
        A_CONN => fe().stage = S_CONN,
        A_PROV => fe().stage = S_PROV,
        A_LIST => open_list(),
        A_NEW => fe().stage = S_NEW,
        A_REFRESH => refresh_show(),
        A_ROOM => room_stage(),
        A_JOIN => fe().stage = S_JOIN,
        A_CREATE => fe().stage = S_SCORE,
        A_REPORT => report_next(),
        _ => return false,
    }
    true
}

// ---- the provider stage (4.E.2, 4.E.3) ----------------------------------------------------------------------------------------------

/// 4.E.2 steps 1 to 3 and 4.E.3 steps 1 to 4: the flags are cleared, the provider screen opens, its picture is asked for with the screen
/// blanked first.
#[inline(never)]
unsafe fn prov_step() {
    let s = st();
    s.host = 0;
    s.done = 0;
    // 4.E.2 step 2: a game started from a lobby skips the provider and address stages (G1: none is; not this chapter's)
    if gui::top_is(text!("SELPROV.GUI")) {
        gui::close_top();
    }
    set_game_palette();
    gui::make_ctab();
    if open_layer(text!("SELPROV.GUI"), gui::M_NOBG).is_none() {
        open_main_menu();
        return;
    }
    blank();
    fe().stage = S_PROV2;
}

/// 4.E.3 steps 4 to 9, then the chosen provider of 4.E.2 step 4.
#[inline(never)]
unsafe fn prov_pic() {
    let f = fe();
    let l = match gui::top() {
        Some(l) if l.is(text!("SELPROV.GUI")) => l,
        _ => {
            f.stage = ST_RUN;
            return;
        }
    };
    if pic_request(text!("selconnect2"), false).is_some() {
        set_backdrop(l, text!("selconnect2"));
    }
    // step 5: the multiplayer map list is refreshed (chapter 4.C; no display, nothing here reads it)
    let s = st();
    s.n_prov = host::providers(s).min(N_PROV) as i32;
    prov_services(l);
    if let Some(i) = named(l, text!("SELECT")) {
        l.enter_g = i as i32;
    }
    if let Some(i) = named(l, text!("DPLAY")) {
        let n = s.n_prov as usize;
        for k in 0..n {
            put_row(SL_PROV, k, cstr_of(&s.prov[k].name));
        }
        set_rows(l, i, SL_PROV, n);
    }
    labels_shadow(l);
    l.kbmode = 1;
    gui::redraw(l, true, false);
    f.stage = ST_RUN;
    if !prov_cmdline() {
        body();
    }
}

/// Step 7: a button is added for each online service the host reports (G1), by copying the gadget `SERVICEX`.
#[inline(never)]
unsafe fn prov_services(l: &mut Layer) {
    let n = host::services();
    let sx = match named(l, text!("SERVICEX")) {
        Some(i) => i,
        None => return,
    };
    let (y0, h) = {
        let g = &*gad(l, sx);
        (g.y, g.h)
    };
    let mut j = 0;
    for k in 0..n {
        let (id, name) = host::service(k);
        if id == -1 || l.ngad as usize >= gui::MAX_GAD {
            continue;
        }
        let Some(i) = new_gadget(l) else { continue };
        core::ptr::copy_nonoverlapping(gad(l, sx) as *const gui::Gadget, gad(l, i) as *mut gui::Gadget, 1);
        let mut nb = Sb::new();
        nb.s(text!("SERVICE")).i(k as i32);
        let g = gad(l, i);
        g.set_name(nb.bytes());
        g.y = y0 + j * (h + 1);
        g.active = 1;
        g.colorf = 0;
        g.flash = 0;
        gui::set_text(l, i, name, true);
        j += 1;
    }
}

/// 4.E.2 step 4: the chosen provider is looked for once; true when the address stage followed at once (as if `Select` had been used).
#[inline(never)]
unsafe fn prov_cmdline() -> bool {
    let s = st();
    let want = host::cmd_provider();
    s.cmd_kind = 0;
    if want == 0 {
        return false;
    }
    for i in 0..s.n_prov as usize {
        if s.prov[i].kind == want {
            s.chosen_kind = want;
            gui::close_top();
            addr_stage();
            return true;
        }
    }
    false
}

// ---- the address stage (4.E.3 to 4.E.6) ---------------------------------------------------------------------------------------------

/// The chosen provider's kind decides the address screen (4.E.3); any other kind has none: the connection attempt is made at once.
#[inline(never)]
unsafe fn addr_stage() {
    match st().chosen_kind {
        K_MODEM => modem_open(),
        K_SERIAL => serial_open(),
        K_TCP => tcp_open(),
        _ => conn_step(),
    }
}

/// The connection stage (4.E.1): the attempt is out of scope (G1, G8). Success goes to the game list stage, or for Host on a serial or
/// modem provider to the battle room stage; failure clears both flags, sets the error line and restarts the provider stage (4.E.2).
#[inline(never)]
unsafe fn conn_step() {
    let s = st();
    if host::connect(s.chosen_kind, s.host != 0) {
        if s.host != 0 && (s.chosen_kind == K_SERIAL || s.chosen_kind == K_MODEM) {
            room_stage();
        } else {
            open_list();
        }
    } else {
        s.host = 0;
        s.done = 0;
        set_err(text!("An error occurred trying to use this service"));
        fe().stage = S_PROV;
    }
}

/// The battle room stage (4.G.2).
#[inline(never)]
unsafe fn room_stage() {
    fe().stage = ST_RUN;
    // the local slot's name is the nickname the screens kept (4.E.7, 4.E.8)
    let nick = cstr_of(&st().nick);
    crate::fe_save::set_local_name(nick);
    crate::fe_save::open_room();
}

/// 4.E.4: the TCP/IP screen.
#[inline(never)]
unsafe fn tcp_open() {
    let l = match open_layer(text!("TCP.GUI"), gui::M_DIM) {
        Some(l) => l,
        None => {
            fe().stage = S_PROV;
            return;
        }
    };
    fe().stage = ST_RUN;
    let s = st();
    let ai = match named(l, text!("ADDRESS")) {
        Some(i) => i,
        None => return,
    };
    // step 2: the address text: the command line's direct address (at most 63), else TCPADDR (up to 127), else empty
    let direct = host::cmd_address();
    match direct {
        Some(a) => set_input(l, ai, &a[..a.len().min(63)], 0),
        None => {
            let t: &[u8] = if s.tcp_has != 0 { cstr_of(&s.tcp[..127]) } else { b"" };
            set_input(l, ai, t, 0);
        }
    }
    // step 3
    if direct.is_some() {
        // the connect rule as if `ADDRESS` were selected: the layer closes after it, then the host flag is the command line's
        tcp_connect(l, true);
        gui::close_top();
        s.host = host::cmd_host() as i32;
        fe().stage = S_CONN;
        return;
    }
    focus_input(l, ai, true);
    l.kbmode = 1;
    gui::redraw(l, true, false);
}

/// 4.E.4, "Connect": the flags are set, the address made, `SMLBUTTON`, the screen blanked, `TCPADDR` kept; the layer closes (the caller).
/// With `blanking` the frame ends at the blank and the close that follows belongs to the next frame.
#[inline(never)]
unsafe fn tcp_connect(l: &Layer, blanking: bool) {
    let s = st();
    s.host = 1;
    s.done = 1;
    play(text!("SMLBUTTON"));
    if blanking {
        blank();
        crate::cap::begin();
    }
    let t = text_of(l, text!("ADDRESS"));
    strcopy(&mut s.tcp, t);
    s.tcp_has = 1;
}

/// 4.E.5: the serial screen.
#[inline(never)]
unsafe fn serial_open() {
    let l = match open_layer(text!("SERIAL.GUI"), gui::M_DIM) {
        Some(l) => l,
        None => {
            fe().stage = S_PROV;
            return;
        }
    };
    fe().stage = ST_RUN;
    let s = st();
    let (pi, si) = (named(l, text!("PORTS")), named(l, text!("SPEEDS")));
    // step 1
    if let Some(i) = pi {
        for k in 0..4 {
            let mut nb = Sb::new();
            nb.s(text!("COM")).i(k + 1);
            put_row(SL_PORTS, k as usize, nb.bytes());
        }
        set_rows(l, i, SL_PORTS, 4);
    }
    if let Some(i) = si {
        for k in 0..6 {
            put_row(SL_SPEEDS, k, speed_text(k as i32));
        }
        set_rows(l, i, SL_SPEEDS, 6);
    }
    // step 2: the values as read
    if let (Some(i), true) = (si, s.serbaud_has != 0) {
        select_row(l, i, s.serbaud);
    }
    if let (Some(i), true) = (pi, s.serport_has != 0) {
        select_row(l, i, s.serport);
    }
    // step 3: the change rule, applied once now
    apply_serial(l);
    l.kbmode = 1;
    gui::redraw(l, true, false);
}

#[inline(never)]
fn speed_of(v: i32) -> i32 {
    match v {
        0 => 115200,
        1 => 57600,
        2 => 38400,
        3 => 19200,
        4 => 14400,
        _ => 9600,
    }
}

#[inline(never)]
unsafe fn speed_text(v: i32) -> &'static [u8] {
    match v {
        0 => text!("115200"),
        1 => text!("57600"),
        2 => text!("38400"),
        3 => text!("19200"),
        4 => text!("14400"),
        _ => text!("9600"),
    }
}

/// 4.E.5 step 3: the port number is v + 1 and the speed the v-th, when the list's selected row v is not negative (the connection
/// attempt's inputs, out of scope).
#[inline(never)]
unsafe fn apply_serial(l: &Layer) {
    let s = st();
    if let Some(i) = named(l, text!("PORTS")) {
        let v = gad(l, i).sel;
        if v >= 0 {
            s.port_no = v + 1;
        }
    }
    if let Some(i) = named(l, text!("SPEEDS")) {
        let v = gad(l, i).sel;
        if v >= 0 && v < 6 {
            s.speed = speed_of(v);
        }
    }
}

/// 4.E.5, "Save": the selected rows of `SPEEDS` and `PORTS` are kept as `SERBAUD` and `SERPORT` (G3).
#[inline(never)]
unsafe fn serial_save(l: &Layer) {
    let s = st();
    if let Some(i) = named(l, text!("SPEEDS")) {
        s.serbaud = gad(l, i).sel;
        s.serbaud_has = 1;
    }
    if let Some(i) = named(l, text!("PORTS")) {
        s.serport = gad(l, i).sel;
        s.serport_has = 1;
    }
}

// ---- the modem screen (4.E.6) --------------------------------------------------------------------------------------------------------

/// 4.E.6: the modem screen.
#[inline(never)]
unsafe fn modem_open() {
    let l = match open_layer(text!("MODEM.GUI"), gui::M_DIM) {
        Some(l) => l,
        None => {
            fe().stage = S_PROV;
            return;
        }
    };
    fe().stage = ST_RUN;
    let s = st();
    // step 1: the host's modem names (G4)
    let count = match host::modems() {
        Some(c) => c,
        None => {
            // the screen stays usable but empty (Unrecorded)
            l.kbmode = 1;
            gui::redraw(l, true, false);
            return;
        }
    };
    modem_names(count);
    // step 2
    if count == 0 {
        gui::close_top();
        set_err(text!("Unable to find any modems"));
        fe().stage = S_PROV;
        return;
    }
    // step 3
    let mi = named(l, text!("MODEMS"));
    if let Some(i) = mi {
        let mut p = 0usize;
        for k in 0..count.min(20) {
            let t = cstr_of(&s.m_names[p..]);
            put_row(SL_MODEMS, k, t);
            p += t.len() + 1;
            if p >= s.m_names.len() {
                p = s.m_names.len() - 1;
            }
        }
        set_rows(l, i, SL_MODEMS, count.min(20));
    }
    // step 4: the accounts
    modem_accounts_load();
    if let Some(i) = named(l, text!("ACCOUNTS")) {
        let r = gad(l, i).sel;
        account_rows(l, i);
        select_row(l, i, r);
    }
    // step 5: show account, applied once now
    show_account(l);
    // step 6
    l.kbmode = 1;
    gui::redraw(l, true, false);
}

/// 4.E.6 step 1, quirk E-Q5: the names are written one after the other into the 200-byte buffer, but the place of the next one is found
/// from the first name only.
#[inline(never)]
unsafe fn modem_names(count: usize) {
    let s = st();
    s.m_names = [0; 200];
    let mut at = 0usize;
    let mut next = 0usize;
    for i in 0..count {
        let nm = host::modem_name(i);
        let n = nm.len().min(199 - at);
        s.m_names[at..at + n].copy_from_slice(&nm[..n]);
        s.m_names[at + n] = 0;
        if i == 0 {
            next = n + 1;
        }
        at = next.min(199);
    }
}

/// 4.E.6 step 4: the 20 records of `MODEMNUMBERS`, or `UNUSED` with an empty number for each when the key is absent.
#[inline(never)]
unsafe fn modem_accounts_load() {
    let s = st();
    if s.numbers_has != 0 {
        s.acc = s.numbers;
    } else {
        s.acc = [0; N_ACC * REC];
        for i in 0..N_ACC {
            let r = &mut s.acc[i * REC..i * REC + 129];
            strcopy(r, text!("UNUSED"));
        }
    }
    s.acc_valid = 1;
}

/// The 20 names of the accounts are the rows of `ACCOUNTS` (set the rows).
#[inline(never)]
unsafe fn account_rows(l: &mut Layer, gi: usize) {
    let s = st();
    for i in 0..N_ACC {
        put_row(SL_ACC, i, cstr_of(&s.acc[i * REC..i * REC + 129]));
    }
    set_rows(l, gi, SL_ACC, N_ACC);
}

/// 4.E.6, "show account": the text of `NAME` and `NUMBER` become the selected account's; `NAME` becomes current and focused (E-Q1);
/// the changed flag is set.
#[inline(never)]
unsafe fn show_account(l: &mut Layer) {
    let s = st();
    let ai = match named(l, text!("ACCOUNTS")) {
        Some(i) => i,
        None => return,
    };
    let v = gad(l, ai).sel;
    if v < 0 || v as usize >= N_ACC || s.acc_valid == 0 {
        return;
    }
    let v = v as usize;
    let (ni, ui_) = (named(l, text!("NAME")), named(l, text!("NUMBER")));
    if let Some(i) = ni {
        gui::set_text(l, i, cstr_of(&s.acc[v * REC..v * REC + 129]), false);
    }
    if let Some(i) = ui_ {
        gui::set_text(l, i, cstr_of(&s.acc[v * REC + 129..v * REC + REC]), false);
    }
    if let Some(i) = ni {
        focus_input(l, i, true);
    }
    gui::w().changed = 1;
}

/// 4.E.6, "commit the account": the texts of `NAME` and `NUMBER` become the selected account's (at most 128 characters each), the
/// names are put in the list again and the selected row is selected again.
#[inline(never)]
unsafe fn commit_account(l: &mut Layer) {
    let s = st();
    let ai = match named(l, text!("ACCOUNTS")) {
        Some(i) => i,
        None => return,
    };
    let v = gad(l, ai).sel;
    if v < 0 || v as usize >= N_ACC || s.acc_valid == 0 {
        return;
    }
    let vu = v as usize;
    let nm = text_of(l, text!("NAME"));
    let nu = text_of(l, text!("NUMBER"));
    strcopy(&mut s.acc[vu * REC..vu * REC + 129], &nm[..nm.len().min(128)]);
    strcopy(&mut s.acc[vu * REC + 129..vu * REC + REC], &nu[..nu.len().min(128)]);
    account_rows(l, ai);
    select_row(l, ai, v);
}

/// 4.E.6, "Save the numbers": the selected row's record (when the row is above 0) moves to the front and every record above it moves
/// down by one place; the 20 records are kept as `MODEMNUMBERS` (G3).
#[inline(never)]
unsafe fn save_numbers(l: &Layer) {
    let s = st();
    if s.acc_valid == 0 {
        return;
    }
    let v = match named(l, text!("ACCOUNTS")) {
        Some(i) => gad(l, i).sel,
        None => 0,
    };
    if v > 0 && (v as usize) < N_ACC {
        let v = v as usize;
        s.acc_tmp.copy_from_slice(&s.acc[v * REC..v * REC + REC]);
        let mut k = v;
        while k > 0 {
            s.acc.copy_within((k - 1) * REC..k * REC, k * REC);
            k -= 1;
        }
        s.acc[..REC].copy_from_slice(&s.acc_tmp);
    }
    s.numbers = s.acc;
    s.numbers_has = 1;
}

// ---- the game list screen (4.E.7) ---------------------------------------------------------------------------------------------------

/// 4.E.7 step 1: the player slots are reset (lobby state, out of scope) and the screen is blanked; the screen opens in the next frame.
unsafe fn open_list() {
    blank();
    fe().stage = S_LIST;
}

/// The names of the ten lists, in the order of the refresh (4.E.7, "The refresh").
#[inline(never)]
unsafe fn list_name(k: usize) -> &'static [u8] {
    match k {
        0 => text!("GAMENAME"),
        1 => text!("PLAYERS"),
        2 => text!("MAPNAME"),
        3 => text!("STATUS"),
        4 => text!("METAL"),
        5 => text!("ENERGY"),
        6 => text!("COMMANDER"),
        7 => text!("LOS"),
        8 => text!("PING"),
        _ => text!("FULLMAP"),
    }
}

/// 4.E.7 steps 2 to 6: the layer opens, its texts are set, it is redrawn empty and the refresh begins.
#[inline(never)]
unsafe fn list_full() {
    let f = fe();
    let l = match open_layer(text!("SELGAME.GUI"), gui::M_NOBG) {
        Some(l) => l,
        None => {
            open_main_menu();
            return;
        }
    };
    f.stage = ST_RUN;
    if pic_request(text!("selectgame2x"), false).is_some() {
        set_backdrop(l, text!("selectgame2x"));
    }
    let s = st();
    // step 3
    if let Some(i) = named(l, text!("PASSWORD")) {
        set_input(l, i, cstr_of(&s.pw), 10);
    }
    if let Some(i) = named(l, text!("NICKNAME")) {
        set_input(l, i, cstr_of(&s.nick), 10);
    }
    if let Some(i) = named(l, text!("WATCH")) {
        gad(l, i).grayed |= 1;
    }
    // step 4: the selection rule is the layer's (list_changed, hook_select); step 5
    gui::redraw(l, true, false);
    // step 6
    s.opening = 1;
    refresh_show();
}

/// The refresh, first part (4.E.7): the box `Updating...` or `Connecting  (ESC to abort)` is opened without `OK`, the layers are copied
/// to the screen, and that is shown twice, in two frames.
#[inline(never)]
unsafe fn refresh_show() {
    let k = st().chosen_kind;
    let t: &[u8] = if k == K_TCP || k == K_IPX { text!("Updating...") } else { text!("Connecting  (ESC to abort)") };
    fe_msg::open(t, 150, false, true);
    fe_msg::flush();
    gui::blit_layers_dirty();
    fe().stage = S_REF2;
}

/// The refresh, second part (4.E.7): the host is asked for the list of games (G2); the box closes; on failure the opening ends (or the
/// old rows stay); else the columns are rebuilt.
#[inline(never)]
unsafe fn refresh_ask() {
    let s = st();
    let n = host::games(s);
    if gui::top_is(text!("MSGBOX.GUI")) {
        gui::close_top();
    }
    let opening = s.opening != 0;
    s.opening = 0;
    if n < 0 {
        if opening {
            // 4.E.7 step 6: the layer closes, a message box opens and the next stage is the provider stage, which does not wait for the
            // box: one frame with no item moves the flow, the next opens `SELPROV.GUI` over the box
            if gui::top_is(text!("SELGAME.GUI")) {
                gui::close_top();
            }
            msg(text!("Invalid TCP/IP Address"), 200);
            fe_msg::flush();
            fe().stage = S_BRIDGE;
        } else {
            fe().stage = ST_RUN;
            body();
        }
        return;
    }
    s.n_games = n.min(N_GAMES as i32);
    let l = match gui::top() {
        Some(l) if l.is(text!("SELGAME.GUI")) => l,
        _ => {
            fe().stage = ST_RUN;
            return;
        }
    };
    fill_columns(l);
    if opening {
        list_finish(l);
    }
    fe().stage = ST_RUN;
    body();
}

/// The ten columns are rebuilt from the entries and each list gets its column as its rows (4.E.7, "The refresh", "The columns").
#[inline(never)]
unsafe fn fill_columns(l: &mut Layer) {
    let s = st();
    let n = s.n_games as usize;
    for i in 0..n {
        let e = s.games[i];
        let v8 = e.version & 0xff;
        let fl = e.flags;
        put_row(0, i, cstr_of(&e.field[..16]));
        let mut nb = Sb::new();
        nb.i(e.players & 15).c(b'/').i(e.players_max);
        put_row(1, i, nb.bytes());
        // the map: the 15 characters, trailing spaces trimmed; the language rule (G7) does not apply to a module with no language
        let mp = cstr_of(&e.field[16..31]);
        let mut m = mp.len();
        while m > 0 && mp[m - 1] == b' ' {
            m -= 1;
        }
        let mut mb = Sb::new();
        if host::language_not_english() {
            mb.lower(&mp[..m]);
            put_row(2, i, &mb.bytes()[..mb.n.min(127)]);
        } else {
            put_row(2, i, &mp[..m]);
        }
        let status: &[u8] = if v8 >= 3 {
            if fl & 0x8000 != 0 {
                text!("Lock")
            } else if fl & 0x10 != 0 {
                text!("Play")
            } else {
                text!("Open")
            }
        } else {
            text!("VER!")
        };
        put_row(3, i, status);
        let mut b4 = Sb::new();
        b4.i((e.metal & 0xffff).wrapping_mul(100));
        put_row(4, i, b4.bytes());
        let mut b5 = Sb::new();
        b5.i((e.energy & 0xffff).wrapping_mul(100));
        put_row(5, i, b5.bytes());
        let mode = (fl >> 11) & 3;
        let cm: &[u8] = match mode {
            0 => text!("No"),
            1 => text!("Yes"),
            _ => text!("DM"),
        };
        put_row(6, i, cm);
        put_row(7, i, if fl & 0x200 != 0 { text!("No") } else { text!("Yes") });
        let mut b8 = Sb::new();
        b8.i(e.ping_limit & 0xffff);
        put_row(8, i, b8.bytes());
        put_row(9, i, if fl & 0x100 != 0 { text!("Blk") } else { text!("Gray") });
        // the `memory` value is the eleventh column that no list shows
    }
    for k in 0..10 {
        if let Some(i) = named(l, list_name(k)) {
            set_rows(l, i, k, n);
        }
    }
    // at the end the selection rule is applied to `GAMENAME` once
    if let Some(i) = named(l, list_name(0)) {
        selection_rule(l, i);
    }
    gui::w().changed = 1;
}

/// 4.E.7 steps 7 to 9, after a successful refresh of the opening.
#[inline(never)]
unsafe fn list_finish(l: &mut Layer) {
    let s = st();
    if let Some(i) = named(l, list_name(0)) {
        l.cur = i as i32;
        gui::w().focus = -1;
    }
    labels_shadow(l);
    l.kbmode = 1;
    gui::redraw(l, true, false);
    // step 8: the local player's reject reason (G6)
    if s.reject != 0 && s.reject != 2 {
        gui::redraw(l, true, false);
        msg(reject_text(s.reject), 320);
        gui::w().changed = 1;
        s.reject = 0;
    }
    // step 9: the error line
    show_err();
    s.cur_prev = l.cur;
}

/// The selection rule (4.E.7): the entry of the list's selected row, its flags and version decide which buttons are grayed and whether
/// `PASSWORD` is active.
#[inline(never)]
unsafe fn selection_rule(l: &mut Layer, gi: usize) {
    let s = st();
    let (sel, n) = {
        let g = &*gad(l, gi);
        (g.sel, g.nrows)
    };
    let zero_rec: Game = core::mem::zeroed();
    let e: Game = if n > 0 && sel >= 0 && (sel as usize) < s.n_games as usize { s.games[sel as usize] } else { zero_rec };
    s.join_rec = e;
    let (fl, v8) = (e.flags, e.version & 0xff);
    let bad = n == 0 || v8 < 3 || fl & 0x8000 != 0 || fl & 0x10 != 0;
    if let Some(i) = named(l, text!("JOINGAME")) {
        let g = gad(l, i);
        g.grayed = (g.grayed & !1) | bad as i32;
    }
    if let Some(i) = named(l, text!("WATCH")) {
        let g = gad(l, i);
        g.grayed = (g.grayed & !1) | (bad || fl & 0x80 == 0) as i32;
    }
    let need = (e.settings[4] as i32 | (e.settings[5] as i32) << 8) & 1 != 0;
    if let Some(i) = named(l, text!("PASSWORD")) {
        gad(l, i).active = need as i32;
        if !need && l.cur == i as i32 {
            let nx = gui::nav_next(l, i, false);
            if nx >= 0 {
                l.cur = nx;
                let ww = gui::w();
                ww.focus = -1;
                if gad(l, nx as usize).kind == gui::K_INPUT {
                    ww.focus = nx;
                    let g = gad(l, nx as usize);
                    g.caret = g.tlen;
                }
            }
        }
    }
    gui::w().changed = 1;
}

// ---- the join and the watch (4.E.7) ---------------------------------------------------------------------------------------------------

/// 4.E.7, "Join or watch": the selected entry is the join record. True when the layer closes (the join attempt follows).
#[inline(never)]
unsafe fn join_or_watch(l: &mut Layer, watch: bool) -> bool {
    let s = st();
    let e = s.join_rec;
    let (fl, v8) = (e.flags, e.version & 0xff);
    // 1
    if v8 != 3 {
        set_err(text!("You do not have a compatible version for this game."));
        return false;
    }
    // 2 (E-Q3)
    if fl & 0x8000 != 0 || fl & 0x10 != 0 {
        play(text!("PREVIOUS"));
        return false;
    }
    // 3
    let nick = text_of(l, text!("NICKNAME"));
    if nick.is_empty() {
        if let Some(i) = named(l, text!("NICKNAME")) {
            focus_input(l, i, true);
        }
        msg(text!("You must enter your name"), 200);
        return false;
    }
    // the room's local name: at most 10 characters here (4.G.2.1)
    strcopy(&mut s.nick, &nick[..nick.len().min(10)]);
    // 4
    let pw = text_of(l, text!("PASSWORD"));
    let pw = &pw[..pw.len().min(10)];
    strcopy(&mut s.pw, pw);
    strcopy(&mut s.pw_local, pw);
    // 5: the networked-player flag of the host's slot is out of scope
    // 6
    if watch {
        s.watching = 1;
        play(text!("MULTI"));
    } else {
        s.watching = 0;
        play(text!("BIGBUTTON"));
    }
    s.join_watch = watch as i32;
    fe().pend = A_JOIN;
    true
}

/// The join attempt (4.E.7; out of scope, G8): success goes to the battle room, failure opens the game list screen again.
#[inline(never)]
unsafe fn join_attempt() {
    let s = st();
    let watch = s.join_watch != 0;
    if host::join(watch) {
        if !watch {
            // the screen is blanked and the score reporting rule runs (4.E.9), in the next frame
            blank();
            fe().stage = S_SCORE;
        } else {
            room_stage();
        }
    } else {
        open_list();
    }
}

// ---- the new game screen (4.E.8) ------------------------------------------------------------------------------------------------------

/// 4.E.8, "Opening".
#[inline(never)]
unsafe fn new_open() {
    let l = match open_layer(text!("NEWMULTI.GUI"), gui::M_NOBG) {
        Some(l) => l,
        None => {
            open_list();
            return;
        }
    };
    fe().stage = ST_RUN;
    if pic_request(text!("createnew"), false).is_some() {
        set_backdrop(l, text!("createnew"));
    }
    let s = st();
    // the nickname: the lobby player name (G5, at most 16); when it is still empty the host's user name (G5, at most 16)
    if let Some(n) = host::lobby_name() {
        strcopy(&mut s.nick, &n[..n.len().min(16)]);
    }
    if slen(&s.nick) == 0 {
        let u = host::user_name();
        strcopy(&mut s.nick, &u[..u.len().min(16)]);
    }
    if let Some(i) = named(l, text!("GAMENAME")) {
        set_input(l, i, cstr_of(&s.game), 16);
    }
    if let Some(i) = named(l, text!("NICKNAME")) {
        set_input(l, i, cstr_of(&s.nick), 16);
    }
    if let Some(i) = named(l, text!("PASSWORD")) {
        let p: &[u8] = if slen(&s.pw_local) > 0 { cstr_of(&s.pw_local) } else { cstr_of(&s.pw) };
        set_input(l, i, p, 10);
    }
    labels_shadow(l);
    l.kbmode = 1;
    gui::redraw(l, true, false);
    body();
}

/// 4.E.8, "Create", steps 1 to 5; true when the game is created (the layer closes).
#[inline(never)]
unsafe fn create_rules(l: &mut Layer) -> bool {
    let s = st();
    play(text!("BIGBUTTON"));
    let pw = text_of(l, text!("PASSWORD"));
    strcopy(&mut s.pw, &pw[..pw.len().min(10)]);
    let gname = text_of(l, text!("GAMENAME"));
    if gname.is_empty() {
        if let Some(i) = named(l, text!("GAMENAME")) {
            focus_input(l, i, true);
        }
        msg(text!("You must enter a game name"), 320);
        return false;
    }
    let nick = text_of(l, text!("NICKNAME"));
    if nick.is_empty() {
        if let Some(i) = named(l, text!("NICKNAME")) {
            focus_input(l, i, true);
        }
        msg(text!("You must enter your name"), 320);
        return false;
    }
    strcopy(&mut s.game, &gname[..gname.len().min(16)]);
    strcopy(&mut s.nick, &nick[..nick.len().min(16)]);
    true
}

// ---- the score reporting screen and its rule (4.E.9) ---------------------------------------------------------------------------------

/// The rule: with the game type 3 (the multiplayer menus' own) the busy cursor is set, the host is asked for the score reporting service
/// (G7) and the cursor goes back to the mode it had. True when the screen opened (never with the stock host: the count is 0).
#[inline(never)]
unsafe fn score_rule() -> bool {
    let f = fe();
    let was = f.cursor;
    set_cursor(20);
    let n = host::report_count();
    set_cursor(was);
    if n == 0 {
        return false;
    }
    report_open(n)
}

/// 4.E.9, "The screen" (unreachable): `REPORT.GUI` with the dim mode and the backing picture `scorebg` (its palette set), cursor mode 19.
#[inline(never)]
unsafe fn report_open(count: usize) -> bool {
    let l = match open_layer(text!("REPORT.GUI"), gui::M_DIM | gui::M_CENTRED) {
        Some(l) => l,
        None => return false,
    };
    fe().stage = ST_RUN;
    if let Some(i) = pic_request(text!("scorebg"), false) {
        let pal = fe().pc[i].pal.as_ptr() as usize;
        give_palette(pal);
        set_backdrop(l, text!("scorebg"));
    }
    set_cursor(19);
    for i in 0..count.min(16) {
        let mut nb = Sb::new();
        nb.s(text!("CHK")).i(i as i32);
        if let Some(k) = named(l, nb.bytes()) {
            gui::set_active(l, k, true);
        }
        let mut nb = Sb::new();
        nb.s(text!("SERVICE")).i(i as i32);
        if let Some(k) = named(l, nb.bytes()) {
            gui::set_active(l, k, true);
            gui::set_text(l, k, host::report_name(i), false);
        }
    }
    l.kbmode = 1;
    gui::redraw(l, true, false);
    true
}

/// 4.E.9: `OK` of the screen: the mask is the sum of 2^i over the active `CHK0` upward until the first inactive one (at most 16), of the
/// checked boxes; the busy cursor is set; the host is told the mask.
#[inline(never)]
unsafe fn report_ok(l: &Layer) {
    let mut mask = 0;
    for i in 0..16 {
        let mut nb = Sb::new();
        nb.s(text!("CHK")).i(i);
        match named(l, nb.bytes()) {
            Some(k) if gad(l, k).active != 0 => {
                if gad(l, k).status != 0 {
                    mask += 1 << i;
                }
            }
            _ => break,
        }
    }
    set_cursor(20);
    host::report_mask(mask);
}

/// After the screen's `OK` and its layer: the stage moves to the battle room (a join) or to the creation of the game (`Next`, whose
/// creation is out of scope, G8: the battle room stage follows it as well).
unsafe fn report_next() {
    room_stage();
}

// ---- the handlers ---------------------------------------------------------------------------------------------------------------------

/// A gadget of a layer of this module was selected: `Some(true)` when the layer stays, `Some(false)` when it closes, `None` when the
/// layer is not this module's.
#[inline(never)]
pub unsafe fn selected(l: &mut Layer, gi: usize, _btn: i32) -> Option<bool> {
    if l.is(text!("SELPROV.GUI")) {
        Some(prov_selected(l, gi))
    } else if l.is(text!("TCP.GUI")) {
        Some(tcp_selected(l, gi))
    } else if l.is(text!("SERIAL.GUI")) {
        Some(serial_selected(l, gi))
    } else if l.is(text!("MODEM.GUI")) {
        Some(modem_selected(l, gi))
    } else if l.is(text!("SELGAME.GUI")) {
        Some(game_selected(l, gi))
    } else if l.is(text!("NEWMULTI.GUI")) {
        Some(new_selected(l, gi))
    } else if l.is(text!("REPORT.GUI")) {
        Some(report_selected(l, gi))
    } else {
        None
    }
}

/// The provider screen's gadgets (4.E.3).
#[inline(never)]
unsafe fn prov_selected(l: &mut Layer, gi: usize) -> bool {
    let n = gad(l, gi).name();
    if n == text!("SELECT") || n == text!("DPLAY") {
        let s = st();
        // the chosen provider is the list's selected row (with no row: the host's entry 0, E-Q13)
        let r = match named(l, text!("DPLAY")) {
            Some(i) => gad(l, i).sel.max(0),
            None => 0,
        };
        s.chosen_kind = if (r as usize) < N_PROV && r < s.n_prov { s.prov[r as usize].kind } else { 0 };
        // an online configuration with a lobby password (G5): the stored password becomes it
        if let Some(p) = host::lobby_password() {
            strcopy(&mut s.pw, &p[..p.len().min(10)]);
        }
        play(text!("BIGBUTTON"));
        fe().pend = A_ADDR;
        return false;
    }
    if n == text!("PREVMENU") {
        play(text!("PREVIOUS"));
        fe().pend = P_OPEN_MAIN;
        return false;
    }
    if n == text!("SETTINGS") {
        play(text!("OPTIONS"));
        crate::fe_opt::open_panel();
        gui::w().hot = -1;
        return true;
    }
    if starts_ci(n, text!("SERVICE")) && n.len() > 7 {
        return service_selected(n);
    }
    gui::w().hot = -1;
    true
}

/// A service button (4.E.3): `BIGBUTTON`, the busy cursor while the service runs (G1), then the normal cursor; a result 0 ends the game,
/// any other result opens a message box; the layer stays.
#[inline(never)]
unsafe fn service_selected(n: &[u8]) -> bool {
    play(text!("BIGBUTTON"));
    set_cursor(20);
    let k = atoi(&n[7..]).max(0) as usize;
    let (res, m) = host::service_run(k);
    set_cursor(19);
    gui::w().hot = -1;
    if res == 0 {
        fe().pend = P_EXIT;
        return false;
    }
    if !m.is_empty() {
        msg(m, 320);
    } else {
        let (_, nm) = host::service(k);
        let mut nb = Sb::new();
        nb.s(text!("The ")).s(nm).s(text!(" service failed or took\n\ntoo long. Please see the readme\n\nfile for more information."));
        msg(nb.bytes(), 320);
    }
    true
}

/// The TCP/IP screen's gadgets (4.E.4).
#[inline(never)]
unsafe fn tcp_selected(l: &mut Layer, gi: usize) -> bool {
    let n = gad(l, gi).name();
    if n == text!("OK") || n == text!("ADDRESS") {
        // the connect rule: flags, address, `SMLBUTTON`, the blank, `TCPADDR` kept; the layer closes
        tcp_connect(l, true);
        fe().pend = A_CONN;
        return false;
    }
    if n == text!("PREV") {
        play(text!("PREVIOUS"));
        fe().pend = A_PROV;
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The serial screen's gadgets (4.E.5).
#[inline(never)]
unsafe fn serial_selected(l: &mut Layer, gi: usize) -> bool {
    let n = gad(l, gi).name();
    let s = st();
    if n == text!("HOST") {
        s.host = 1;
        s.done = 1;
        play(text!("SMLBUTTON"));
        blank();
        crate::cap::begin();
        serial_save(l);
        fe().pend = A_CONN;
        return false;
    }
    if n == text!("JOIN") {
        s.done = 1;
        s.host = 0;
        play(text!("SMLBUTTON"));
        serial_save(l);
        fe().pend = A_CONN;
        return false;
    }
    if n == text!("PREV") {
        play(text!("PREVIOUS"));
        fe().pend = A_PROV;
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The modem screen's gadgets (4.E.6).
#[inline(never)]
unsafe fn modem_selected(l: &mut Layer, gi: usize) -> bool {
    let n = gad(l, gi).name();
    let s = st();
    if n == text!("NAME") {
        commit_account(l);
        if let Some(i) = named(l, text!("NUMBER")) {
            focus_input(l, i, false);
        }
        return stay();
    }
    if n == text!("NUMBER") {
        commit_account(l);
        if let Some(i) = named(l, text!("JOIN")) {
            make_current(l, i);
            l.enter_g = i as i32;
        }
        return stay();
    }
    if n == text!("HOST") {
        commit_account(l);
        save_numbers(l);
        s.host = 1;
        s.done = 1;
        play(text!("SMLBUTTON"));
        blank();
        crate::cap::begin();
        fe().pend = A_CONN;
        return false;
    }
    if n == text!("JOIN") || n == text!("ACCOUNTS") {
        commit_account(l);
        save_numbers(l);
        s.done = 1;
        s.host = 0;
        play(text!("SMLBUTTON"));
        // E-Q7: the box's open clears the hot gadget, so the screen stays; the connection stage runs with both layers under
        msg(text!("Connecting... press ESC to abort"), 250);
        gui::w().hot = -1;
        fe().pend = A_CONN;
        return true;
    }
    if n == text!("PREV") {
        play(text!("PREVIOUS"));
        fe().pend = A_PROV;
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The game list screen's gadgets (4.E.7, "Controls").
#[inline(never)]
unsafe fn game_selected(l: &mut Layer, gi: usize) -> bool {
    let n = gad(l, gi).name();
    let s = st();
    if n == text!("UPDATE") {
        let pw = text_of(l, text!("PASSWORD"));
        strcopy(&mut s.pw_local, &pw[..pw.len().min(10)]);
        play(text!("MULTI"));
        s.opening = 0;
        fe().pend = A_REFRESH;
        gui::w().changed = 1;
        gui::w().hot = -1;
        return true;
    }
    if n == text!("PREVMENU") {
        // the session is closed first (out of scope)
        fe().pend = A_PROV;
        play(text!("PREVIOUS"));
        return false;
    }
    if n == text!("STARTNEW") {
        s.watching = 0;
        play(text!("BIGBUTTON"));
        let nick = text_of(l, text!("NICKNAME"));
        strcopy(&mut s.nick, &nick[..nick.len().min(16)]);
        blank();
        crate::cap::begin();
        fe().pend = A_NEW;
        return false;
    }
    let is_list = gad(l, gi).kind == gui::K_LIST;
    if n == text!("JOINGAME") || n == text!("WATCH") || is_list {
        let watch = n == text!("WATCH");
        if join_or_watch(l, watch) {
            return false;
        }
        gui::w().hot = -1;
        return true;
    }
    gui::w().hot = -1;
    true
}

/// The new game screen's gadgets (4.E.8).
#[inline(never)]
unsafe fn new_selected(l: &mut Layer, gi: usize) -> bool {
    let n = gad(l, gi).name();
    if n == text!("GAMENAME") {
        if let Some(i) = named(l, text!("NICKNAME")) {
            focus_input(l, i, true);
        }
        gui::w().hot = -1;
        return true;
    }
    if n == text!("NICKNAME") {
        if let Some(i) = named(l, text!("PASSWORD")) {
            focus_input(l, i, true);
        }
        gui::w().hot = -1;
        return true;
    }
    if n == text!("PASSWORD") {
        if let Some(i) = named(l, text!("OK")) {
            make_current(l, i);
        }
        gui::w().hot = -1;
        return true;
    }
    if n == text!("OK") {
        if create_rules(l) {
            fe().pend = A_CREATE;
            return false;
        }
        gui::w().hot = -1;
        return true;
    }
    if n == text!("CANCEL") {
        play(text!("PREVIOUS"));
        fe().pend = A_LIST;
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The score reporting screen's gadgets (4.E.9).
#[inline(never)]
unsafe fn report_selected(l: &mut Layer, gi: usize) -> bool {
    if gad(l, gi).name() == text!("OK") {
        report_ok(l);
        fe().pend = A_REPORT;
        return false;
    }
    gui::w().hot = -1;
    true
}

/// The owner's close rule of a layer of this module; true when the layer is this module's.
#[inline(never)]
pub unsafe fn on_close(l: &mut Layer) -> bool {
    if l.is(text!("MODEM.GUI")) {
        // closing the screen discards the modem names and the account records (nothing observable)
        let s = st();
        s.m_names = [0; 200];
        s.acc_valid = 0;
        true
    } else {
        l.is(text!("SELPROV.GUI"))
            || l.is(text!("TCP.GUI"))
            || l.is(text!("SERIAL.GUI"))
            || l.is(text!("SELGAME.GUI"))
            || l.is(text!("NEWMULTI.GUI"))
            || l.is(text!("REPORT.GUI"))
    }
}

#[inline(never)]
unsafe fn mine(l: &Layer) -> bool {
    l.is(text!("SELPROV.GUI"))
        || l.is(text!("TCP.GUI"))
        || l.is(text!("SERIAL.GUI"))
        || l.is(text!("MODEM.GUI"))
        || l.is(text!("SELGAME.GUI"))
        || l.is(text!("NEWMULTI.GUI"))
        || l.is(text!("REPORT.GUI"))
}

/// Before a selected gadget of the top layer is handled (the update's step 9): the error line of an idle game list (4.E.1), a list's
/// selected row changed by Up or Down (the kit does not run the owner's rule for it), and E-Q1 for the keyboard's navigation.
#[inline(never)]
pub unsafe fn hook_select(l: &mut Layer) {
    if !mine(l) {
        return;
    }
    eq1_check(l);
    if l.is(text!("SELGAME.GUI")) && st().err[0] != 0 {
        show_err();
    }
}

/// The screen's rule for a changed list: the selection rule (game list), the change rule (serial), show account (modem).
#[inline(never)]
unsafe fn list_rule(l: &mut Layer, gi: usize) {
    if l.is(text!("SELGAME.GUI")) {
        selection_rule(l, gi);
    } else if l.is(text!("SERIAL.GUI")) {
        apply_serial(l);
    } else if l.is(text!("MODEM.GUI")) {
        if gad(l, gi).name() == text!("ACCOUNTS") {
            show_account(l);
        }
    }
}

/// A click changed the selection of a list.
#[inline(never)]
pub unsafe fn list_changed(l: &mut Layer, gi: usize) {
    if !mine(l) {
        return;
    }
    list_rule(l, gi);
}

/// A slider's knob moved (a drag or a step): the kit's rule only.
pub unsafe fn slider_changed(_l: &mut Layer, _gi: usize) {}

// ---- the end states of game type 3 (4.F.8) ---------------------------------------------------------------------------------------------

/// End state 0 with game type 3: the surface "copy of the last game frame" (a 640 by 480 target of the module's own: F-Q2, no item), the
/// end of the game is reported to the network (host: no call); the end state becomes 1 (fe_end.rs does that) and, when the controller's
/// reject reason is not 0 and not 2 (G6: the module has none), the message box of 4.F.9 opens with the reason's text.
#[inline(never)]
pub unsafe fn end_state0() {
    let s = st();
    if s.reject != 0 && s.reject != 2 {
        fe_msg::open(reject_text(s.reject), 320, true, true);
        fe_msg::flush();
        gui::w().changed = 1;
        if let Some(l) = gui::top() {
            l.dirty = 1;
        }
    }
    s.reject = 0;
}

/// End state 1: while the top layer is `MSGBOX.GUI` after the frame's first update, each run of the step makes two frames: frame 1 holds
/// the first update's items, the copy drawn at (640, 480) (no item, F-Q2), the message log, a second update of the box and the copy of the
/// layers; frame 2 holds no item. When the top layer is not `MSGBOX.GUI` the end state becomes 2.
#[inline(never)]
pub unsafe fn end_state1() {
    let e = crate::fe_end::en();
    let s = st();
    if s.end_ph != 0 {
        // frame 2 of the run: no item
        s.end_ph = 0;
        return;
    }
    if gui::count() > 0 {
        let ww = gui::w();
        let k0 = ui::mq_head_kind();
        ww.fe = 1;
        ui::fe_update::<false>(menu_tick(crate::mem::g().frame));
        ww.fe = 0;
        ui::fe_second_take(k0);
    }
    if fe().mode != MODE_END {
        return;
    }
    if !gui::top_is(text!("MSGBOX.GUI")) {
        e.state = 2;
        return;
    }
    crate::a_msg::draw_log();
    update_plain::<false>();
    gui::blit_layers_dirty();
    s.end_ph = 1;
}
