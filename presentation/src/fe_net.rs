//! The screens of the multiplayer build (docs/multiplayer-implementation.md, section 10): hosting and joining a match between people from the game's own
//! menus. Only the build with the feature `mp` has this file; the plain build's menus are as the spec says.
//!
//! The screens are the game's own GUI files: Select Connection (`SELPROV.GUI`) with its three ways in, the name and the invite code in
//! the TCP/IP box (`TCP.GUI`), the battle room's layout (`LOUNGE2.GUI`) with its seats, map, options and Start, the message box
//! (`MSGBOX.GUI`) for what failed and what is being waited for, the yes-or-no box (`YESORNO.GUI`) to remove a player, and the
//! skirmish's map selector. They are driven by the host program's network side through the import group `netlobby`: `State` gives
//! the session as one record, `Act` asks for something. This file draws what the record says and asks for what the player clicks.
//!
//! The battle room here is not `fe_save.rs`'s room: that one follows the spec's lobby model (ready flags, CDs, versions, the unit
//! sync) and has no network. This one shows what a match between people of btm has: the seats and their names and sides, the map,
//! four options, the message lines and Start.

use crate::fe::*;
use crate::gui::{self, gad, Gadget, Layer};
use crate::mem::*;
use crate::{display, netlobby, text};

// ---- the record `State` gives (written by btm-netplay's menu.rs; the layout is fixed and versioned) --------------------------------

const VERSION: u32 = 3;
/// No session.
#[allow(dead_code)] const PH_IDLE: i32 = 0;
/// The session is being set up: the socket, the servers asked, the host joined.
const PH_BUSY: i32 = 1;
/// In the battle room.
const PH_ROOM: i32 = 2;
/// The host started the match: it is being fixed and loaded.
const PH_STARTING: i32 = 3;
/// The match runs (the core plays it).
const PH_MATCH: i32 = 4;
/// Something failed: the text says what.
const PH_FAILED: i32 = 5;
/// The match is over and the player has left its score screen: the menus open again.
const PH_OVER: i32 = 6;

const ROLE_HOST: i32 = 1;

const F_CAN_START: i32 = 1;
/// The host's room says a player who cannot get through may send a reply code.
const F_REPLY_HINT: i32 = 2;
const F_HAS_NAME: i32 = 4;

/// Whose a seat is.
const SEAT_OPEN: i32 = 0;
const SEAT_PERSON: i32 = 1;
const SEAT_COMPUTER: i32 = 2;

// ---- what `Act` asks for ---------------------------------------------------------------------------------------------------------

const ACT_HOST_LAN: i32 = 1;
const ACT_HOST_NET: i32 = 2;
const ACT_JOIN: i32 = 3;
const ACT_NAME: i32 = 4;
const ACT_MAP: i32 = 5;
const ACT_OPTION: i32 = 6;
const ACT_SIDE: i32 = 7;
const ACT_KICK: i32 = 8;
const ACT_START: i32 = 9;
const ACT_REPLY: i32 = 10;
const ACT_LEAVE: i32 = 11;
const ACT_SCORE_DONE: i32 = 12;
const ACT_ACK: i32 = 13;
const ACT_COPY: i32 = 14;
const ACT_COLOR: i32 = 15;
const ACT_TEAM: i32 = 16;
const ACT_COMPUTER: i32 = 17;
/// Select Connection is open (1) or closed (0): the host program looks for games on the local network while it is open.
const ACT_DISCOVER: i32 = 18;
/// Join the game of the list numbered `a`.
const ACT_JOIN_FOUND: i32 = 19;
/// Is the text an invite code? (Nothing is sent.)
const ACT_CHECK_CODE: i32 = 20;

/// The options of `ACT_OPTION`: commander death (0 or 1), fixed start positions (0 or 1), mapping (the scenario's: 1 unmapped), line
/// of sight (the room's button: 0 true, 1 circular, 2 permanent).
const O_COMMANDER: i32 = 1;
const O_FIXED: i32 = 2;
const O_MAPPING: i32 = 3;
const O_LOS: i32 = 4;

// ---- the stages and the pending actions of this file -----------------------------------------------------------------------------

/// Select Connection opens (its layer; the frame ends with a blank).
const S_SEL: i32 = 500;
/// Select Connection's picture and list.
const S_SEL2: i32 = 501;
/// A frame of a screen of this file.
const S_RUN: i32 = 502;
/// The battle room opens.
const S_ROOM: i32 = 503;

/// From the main menu's MULTI: the screen is blanked, Select Connection opens next frame.
const A_MAIN: i32 = 500;
/// The box of the dialog `NET.pending` opens.
const A_DLG: i32 = 501;
/// The way in chosen on Select Connection goes on (the name is known).
const A_GO: i32 = 502;
/// Every layer closes and Select Connection opens again.
const A_TO_SEL: i32 = 503;
/// The main menu opens.
const A_TO_MAIN: i32 = 504;
/// Every layer closes and the battle room opens.
const A_ROOM: i32 = 505;
/// The skirmish's map selector opens over the room.
const A_SELECTOR: i32 = 506;

// The dialogs (`NET.dlg`: the one on top; `NET.pending`: the one asked for).
const D_NONE: i32 = 0;
/// The name box (TCP.GUI).
const D_NAME: i32 = 1;
/// The invite code box (TCP.GUI).
const D_CODE: i32 = 2;
/// A box with no OK: the session is being set up (Cancel leaves).
const D_WAIT: i32 = 3;
/// The notice before the servers are asked (OK, Cancel).
const D_NOTICE: i32 = 4;
/// A failure (OK goes back to Select Connection).
const D_FAIL: i32 = 5;
/// Remove a player? (YESORNO.GUI)
const D_KICK: i32 = 6;
/// A message over another box or the room (OK closes it, nothing else).
const D_INFO: i32 = 7;

// The ways in of Select Connection, the rows of its list.
const W_LAN: i32 = 0;
const W_NET: i32 = 1;
const W_JOIN: i32 = 2;
/// A game of the local network, from the rows under the three (`NET.found_id`).
const W_FOUND: i32 = 3;
/// The rows of Select Connection: the three ways in, then at most `MAX_FOUND` games of the local network.
const MAX_FOUND: usize = 8;
/// The most characters of a player's name typed in the name box.
const NAME_CHARS: i32 = 12;
const SEL_ROWS: usize = 3 + MAX_FOUND;
/// The games the list shows: its box holds six rows, and it has no slider here.
const SHOWN_FOUND: usize = 3;
const SEL_LEN: usize = 80;

// ---- the state ----------------------------------------------------------------------------------------------------------------------

const NET: usize = R_FE + 0xB_0000;
const RAW_CAP: usize = 4096;
const LINES: usize = 24;
const LINE_LEN: usize = 96;

#[repr(C)]
#[derive(Clone, Copy)]
struct Seat {
    slot: i32,
    /// `SEAT_OPEN`, `SEAT_PERSON` or `SEAT_COMPUTER`
    kind: i32,
    side: i32,
    /// 0 to 9
    color: i32,
    /// 0 none, 1 to 4
    team: i32,
    name: [u8; 24],
}

/// A game found on the local network, as the record gives it.
#[repr(C)]
#[derive(Clone, Copy)]
struct Found {
    id: u32,
    taken: i32,
    total: i32,
    name: [u8; 24],
    map: [u8; 40],
}

#[repr(C)]
struct Net {
    // the last record, read
    have: i32,
    phase: i32,
    role: i32,
    me: i32,
    rev: u32,
    flags: i32,
    commander: i32,
    fixed: i32,
    mapping: i32,
    los: i32,
    nseats: i32,
    nlines: i32,
    name: [u8; 32],
    invite: [u8; 64],
    reply: [u8; 64],
    map: [u8; 64],
    notice: [u8; 64],
    fail: [u8; 256],
    /// the notice before hosting over the internet, naming the servers that will be asked
    net_notice: [u8; 320],
    seats: [Seat; 10],
    /// The room's message rows (a list's rows, `LINE_LEN` bytes each).
    lines: [[u8; LINE_LEN]; LINES],
    /// The games found on the local network.
    found: [Found; MAX_FOUND],
    nfound: i32,
    /// Select Connection's rows (`SEL_LEN` bytes each), how many, and the number of the found game of each row (0 for the three).
    sel_rows: [[u8; SEL_LEN]; SEL_ROWS],
    nsel: i32,
    sel_ids: [u32; SEL_ROWS],
    /// The game of the list chosen.
    found_id: u32,
    /// An invite code typed before the name was (the name box follows the code box the first time).
    code_text: [u8; 64],
    // the screens
    /// 1 while the battle room is the screen under the dialogs, 0 while Select Connection is.
    in_room: i32,
    dlg: i32,
    /// The dialog under a message box (the code box a refusal is shown over), on top again when the box closes.
    under: i32,
    pending: i32,
    /// The way in chosen on Select Connection.
    way: i32,
    /// The record's revision and phase the screen last showed.
    shown_rev: u32,
    shown_phase: i32,
    /// The reply code the wait box last showed.
    shown_reply: [u8; 64],
    /// The text of the box asked for.
    box_text: [u8; 320],
    kick_slot: i32,
    /// The map selector is open over the room; the skirmish's map it showed before.
    selector: i32,
    old_map: [u8; 256],
    /// The first of the room's seat gadgets.
    base: i32,
    /// The team buttons' pictures are drawn on their target and are taken in the next frame (their height + 2); they have been.
    team_pend: i32,
    team_ready: i32,
    /// The name box or the code box takes the keys again once the message over it has closed.
    refocus: i32,
    /// The height of the team buttons' pictures.
    team_h: i32,
    /// The record as `State` gave it.
    raw: [u8; RAW_CAP],
}

const _: () = assert!(core::mem::size_of::<Net>() <= 0x1_0000);

#[inline(always)]
unsafe fn st() -> &'static mut Net {
    &mut *(NET as *mut Net)
}

#[inline(never)]
fn cut(b: &[u8]) -> &[u8] {
    let mut n = 0;
    while n < b.len() && b[n] != 0 {
        n += 1;
    }
    &b[..n]
}

/// Called once at the module's load: no session is shown.
pub unsafe fn load() {
    zero(NET, core::mem::size_of::<Net>());
}

// ---- the record ---------------------------------------------------------------------------------------------------------------------

/// A reader of the record with bounds checks: a read past its end gives zeros and marks it bad.
struct Rd {
    p: usize,
    end: usize,
    bad: bool,
}

impl Rd {
    unsafe fn u8(&mut self) -> i32 {
        if self.p >= self.end {
            self.bad = true;
            return 0;
        }
        let v = r8(self.p) as i32;
        self.p += 1;
        v
    }
    unsafe fn u32(&mut self) -> u32 {
        let mut v = 0u32;
        for k in 0..4 {
            v |= (self.u8() as u32) << (8 * k);
        }
        v
    }
    /// A string: a length byte and the bytes, copied into `dst` (cut to fit, NUL ended).
    unsafe fn text(&mut self, dst: &mut [u8]) {
        let n = self.u8() as usize;
        if self.p + n > self.end {
            self.bad = true;
            dst[0] = 0;
            return;
        }
        strcopy(dst, bytes(self.p, n));
        self.p += n;
    }
}

/// Asks the host program for the session's state and reads it into `NET`. False when there is no backend or the record is not one
/// this file reads.
#[inline(never)]
unsafe fn poll() -> bool {
    let s = st();
    let raw = s.raw.as_mut_ptr() as usize;
    let n = netlobby::State(raw as i32, RAW_CAP as i32);
    if n <= 0 || n as usize > RAW_CAP {
        s.have = 0;
        return false;
    }
    let mut r = Rd { p: raw, end: raw + n as usize, bad: false };
    if r.u8() as u32 != VERSION {
        s.have = 0;
        return false;
    }
    s.phase = r.u8();
    s.role = r.u8();
    s.me = r.u8();
    s.rev = r.u32();
    s.flags = r.u8();
    s.commander = r.u8();
    s.fixed = r.u8();
    s.mapping = r.u8();
    s.los = r.u8();
    let ns = r.u8().min(10);
    let nl = r.u8().min(LINES as i32);
    let _ = r.u8();
    r.text(&mut s.name);
    r.text(&mut s.invite);
    r.text(&mut s.reply);
    r.text(&mut s.map);
    r.text(&mut s.notice);
    r.text(&mut s.fail);
    r.text(&mut s.net_notice);
    for i in 0..ns as usize {
        let x = &mut *s.seats.as_mut_ptr().add(i);
        x.slot = r.u8();
        x.kind = r.u8();
        x.side = r.u8();
        x.color = r.u8();
        x.team = r.u8();
        r.text(&mut x.name);
    }
    for i in 0..nl as usize {
        let row = &mut *s.lines.as_mut_ptr().add(i);
        r.text(row);
    }
    let nf = r.u8().min(MAX_FOUND as i32);
    for i in 0..nf as usize {
        let x = &mut *s.found.as_mut_ptr().add(i);
        x.id = r.u32();
        x.taken = r.u8();
        x.total = r.u8();
        r.text(&mut x.name);
        r.text(&mut x.map);
    }
    s.nfound = nf;
    s.nseats = ns;
    s.nlines = nl;
    s.have = (!r.bad) as i32;
    !r.bad
}

unsafe fn act(kind: i32, a: i32, b: i32, t: &[u8]) -> bool {
    netlobby::Act(kind, a, b, t.as_ptr() as i32, t.len() as i32) != 0
}

// ---- small helpers --------------------------------------------------------------------------------------------------------------

unsafe fn by(l: &Layer, n: &[u8]) -> Option<&'static mut Gadget> {
    gui::find_exact(l, n).map(|i| gad(l, i))
}

unsafe fn set_txt(l: &Layer, n: &[u8], t: &[u8]) {
    if let Some(i) = gui::find_exact(l, n) {
        gui::set_text(l, i, t, false);
    }
}

unsafe fn hide(l: &Layer, n: &[u8]) {
    if let Some(g) = by(l, n) {
        g.active = 0;
    }
}

/// The layer stays and the selection is cleared.
fn stay() -> bool {
    gui::w().hot = -1;
    true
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

/// Closes every layer of the frontend.
#[inline(never)]
unsafe fn close_all() {
    while gui::count() > 0 {
        gui::close_top();
    }
    st().dlg = D_NONE;
    st().selector = 0;
}

/// Closes the dialog on top of the screen (when there is one of this file's).
#[inline(never)]
unsafe fn close_dlg() {
    let s = st();
    if s.dlg != D_NONE && gui::count() > 1 {
        gui::close_top();
    }
    s.dlg = D_NONE;
}

// ---- the way in: the main menu's MULTI ----------------------------------------------------------------------------------------------

/// The main menu's `MULTI` in the multiplayer build: Select Connection opens after the blank. The menu's layer closes after this.
pub unsafe fn multi_clicked() -> bool {
    play(text!("BIGBUTTON"));
    let f = fe();
    f.stage = ST_NONE;
    f.pend = A_MAIN;
    false
}

/// Select Connection opens: its layer, then a blank (the picture follows in the next frame).
#[inline(never)]
unsafe fn sel_open() {
    let s = st();
    s.in_room = 0;
    s.dlg = D_NONE;
    set_game_palette();
    gui::make_ctab();
    gui::w().key_commands = 1;
    if !gui::open(text!("SELPROV.GUI"), gui::M_NOBG, gui::LK_FE) {
        open_main_menu();
        return;
    }
    blank();
    fe().stage = S_SEL2;
}

/// Select Connection's second frame: the picture, the three ways in, the buttons.
#[inline(never)]
unsafe fn sel_pic() {
    let f = fe();
    let l = match gui::top() {
        Some(l) if l.is(text!("SELPROV.GUI")) => l,
        _ => {
            f.stage = S_RUN;
            return;
        }
    };
    if pic_request(text!("selconnect2"), false).is_some() {
        set_backdrop(l, text!("selconnect2"));
    }
    // the games of the local network are looked for while the screen is open
    act(ACT_DISCOVER, 1, 0, &[]);
    poll();
    sel_rows_fill();
    if let Some(i) = gui::find_exact(l, text!("DPLAY")) {
        let g = gad(l, i);
        g.rows = st().sel_rows.as_ptr() as u32;
        g.rstride = SEL_LEN as i32;
        g.nrows = st().nsel;
        g.first_row = 0;
        g.sel = 0;
        gui::bar_from_list(l, i);
    }
    // the list's slider and its end buttons: the rows fit
    if let Some(g) = by(l, text!("SLIDER")) {
        g.active = 0;
    }
    hide(l, text!("SERVICEX"));
    // `Options` changes the player's name
    set_txt(l, text!("SETTINGS"), text!("Your Name"));
    if let Some(i) = gui::find_exact(l, text!("SELECT")) {
        l.enter_g = i as i32;
    }
    labels_shadow(l);
    l.kbmode = 1;
    gui::redraw(l, true, false);
    f.stage = S_RUN;
    opening_done();
    body();
}

/// The way in of the list's selected row goes on: the name first, when there is none yet.
#[inline(never)]
unsafe fn sel_go(l: &Layer) {
    let s = st();
    let row = match gui::find_exact(l, text!("DPLAY")) {
        Some(i) => gad(l, i).sel.clamp(0, s.nsel.max(1) - 1),
        None => 0,
    };
    s.way = row.min(W_FOUND);
    s.found_id = if row >= 3 { s.sel_ids[row as usize] } else { 0 };
    poll();
    // a record of a match here is the one of a program started with `--host` or `--join`, which has no menus' session
    if s.have == 0 || s.phase == PH_MATCH {
        ask(D_INFO, text!("Multiplayer is not available in this program."));
        return;
    }
    // joining with a code: the code first, then the name (with the name box first, a code was pasted into it)
    if s.way == W_JOIN {
        s.code_text = [0; 64];
        s.pending = D_CODE;
        fe().pend = A_DLG;
        return;
    }
    if s.flags & F_HAS_NAME == 0 {
        s.pending = D_NAME;
        fe().pend = A_DLG;
    } else {
        fe().pend = A_GO;
    }
}

/// Goes on with the chosen way in (the name is known).
#[inline(never)]
unsafe fn go() {
    let s = st();
    match s.way {
        W_LAN => {
            if act(ACT_HOST_LAN, 0, 0, &[]) {
                wait_box();
            } else {
                failed_now();
            }
        }
        W_NET => {
            // the notice names the servers the host program will ask
            let mut b = Sb::new();
            b.s(cut(&s.net_notice));
            ask(D_NOTICE, b.bytes());
        }
        W_FOUND => {
            if act(ACT_JOIN_FOUND, s.found_id as i32, 0, &[]) {
                wait_box();
            } else {
                failed_now();
            }
        }
        _ => {
            // a code typed before the name box: the join goes on with it
            let code = cut(&s.code_text);
            if !code.is_empty() {
                let m = tmp_mark();
                let c = tmp_alloc(64);
                copy(c, code.as_ptr() as usize, code.len());
                let n = code.len();
                s.code_text = [0; 64];
                if act(ACT_JOIN, 0, 0, bytes(c, n)) {
                    wait_box();
                } else {
                    failed_now();
                }
                tmp_release(m);
            } else {
                s.pending = D_CODE;
                open_dlg();
            }
        }
    }
}

/// Select Connection's rows from the record: the three ways in, then the games found on the local network in the order they were
/// found (a row stays where it is while its game is there; a new one comes last).
#[inline(never)]
unsafe fn sel_rows_fill() {
    let s = st();
    strcopy(&mut s.sel_rows[0], text!("Host a game on the local network"));
    strcopy(&mut s.sel_rows[1], text!("Host a game over the internet"));
    strcopy(&mut s.sel_rows[2], text!("Join a game with an invite code"));
    s.sel_ids = [0; SEL_ROWS];
    let mut n = 3usize;
    for i in 0..(s.nfound.max(0) as usize).min(SHOWN_FOUND) {
        let x = s.found[i];
        let mut b = Sb::new();
        let name = cut(&x.name);
        b.s(text!("Join ")).s(if name.is_empty() { text!("a player") } else { name }).s(text!("'s game  ("));
        b.s(cut(&x.map)).s(text!(", ")).i(x.taken).c(b'/').i(x.total).c(b')');
        let row = &mut *s.sel_rows.as_mut_ptr().add(n);
        *row = [0; SEL_LEN];
        strcopy(row, &b.bytes()[..b.n.min(SEL_LEN - 1)]);
        s.sel_ids[n] = x.id;
        n += 1;
    }
    for k in n..SEL_ROWS {
        s.sel_rows[k] = [0; SEL_LEN];
    }
    s.nsel = n as i32;
}

/// Select Connection follows the record's list of games: its rows change only when a game came, went or says something new; the
/// row selected stays on its game (or on the last row, when its game went).
#[inline(never)]
unsafe fn sel_follow() {
    let s = st();
    if s.in_room != 0 || s.have == 0 {
        return;
    }
    let Some(l) = gui::top() else { return };
    if !l.is(text!("SELPROV.GUI")) {
        return;
    }
    let Some(i) = gui::find_exact(l, text!("DPLAY")) else { return };
    let old_rows = s.sel_rows;
    let old_ids = s.sel_ids;
    let old_n = s.nsel;
    let sel = gad(l, i).sel;
    let sel_id = if sel >= 3 && (sel as usize) < SEL_ROWS { old_ids[sel as usize] } else { 0 };
    sel_rows_fill();
    if s.nsel == old_n && s.sel_rows == old_rows {
        return;
    }
    let g = gad(l, i);
    g.nrows = s.nsel;
    if sel_id != 0 {
        g.sel = match (3..s.nsel as usize).find(|&k| s.sel_ids[k] == sel_id) {
            Some(k) => k as i32,
            None => s.nsel - 1,
        };
    }
    g.sel = g.sel.clamp(0, s.nsel - 1);
    gui::bar_from_list(l, i);
    gui::redraw(l, true, false);
    gui::w().changed = 1;
}

/// An action was refused at once: the record's failure text, in a box over the screen.
#[inline(never)]
unsafe fn failed_now() {
    poll();
    let s = st();
    let f = cut(&s.fail);
    if f.is_empty() {
        ask(D_INFO, text!("That did not work."));
    } else {
        let mut b = Sb::new();
        b.s(f);
        ask(D_INFO, b.bytes());
    }
}

// ---- the boxes ----------------------------------------------------------------------------------------------------------------------

/// Asks for a box of kind `kind` with `text`; it opens after the update.
#[inline(never)]
unsafe fn ask(kind: i32, t: &[u8]) {
    let s = st();
    strcopy(&mut s.box_text, &t[..t.len().min(319)]);
    s.pending = kind;
    fe().pend = A_DLG;
}

/// Opens the dialog asked for (`pending`).
#[inline(never)]
unsafe fn open_dlg() {
    let s = st();
    let k = s.pending;
    s.pending = D_NONE;
    match k {
        D_NAME | D_CODE => code_box(k),
        D_KICK => kick_box(),
        D_WAIT => wait_box(),
        D_NOTICE | D_FAIL | D_INFO => text_box(k),
        _ => {}
    }
}

/// The wait box of a session being set up, with what is known so far.
#[inline(never)]
unsafe fn wait_box() {
    poll();
    let s = st();
    let mut b = Sb::new();
    let reply = cut(&s.reply);
    if !reply.is_empty() {
        b.s(text!("The host does not answer: its router let nothing in. Your reply code was copied to the clipboard: send it to the host the way the invite came, to paste in their room.\n\n"));
        b.s(reply);
    } else if s.way == W_JOIN || s.way == W_FOUND {
        b.s(text!("Joining the game..."));
    } else if s.way == W_NET {
        b.s(text!("Asking the servers for this machine's address..."));
    } else {
        b.s(text!("Opening the game..."));
    }
    s.shown_reply = s.reply;
    strcopy(&mut s.box_text, &b.bytes()[..b.n.min(319)]);
    if s.dlg != D_NONE {
        close_dlg();
    }
    text_box(D_WAIT);
}

/// Breaks `t` into lines no wider than `wrap` pixels (at spaces, and at line ends); the lines' (start, end) into `out`. The count.
#[inline(never)]
unsafe fn wrap_lines(t: &[u8], wrap: i32, out: &mut [(usize, usize); 16]) -> usize {
    let font = gui::font(false);
    let width = |a: usize, b: usize| font.as_ref().map(|f| f.width(&t[a..b])).unwrap_or(((b - a) * 7) as i32);
    let mut n = 0;
    let mut p = 0;
    while p < t.len() && n < 16 {
        // one paragraph: up to a line end
        let mut e = p;
        while e < t.len() && t[e] != b'\n' {
            e += 1;
        }
        if e == p {
            // an empty line keeps its place
            out[n] = (p, p);
            n += 1;
        }
        let mut a = p;
        while a < e && n < 16 {
            // the longest run from a that fits, cut at a space
            let mut b = a;
            let mut last_space = 0usize;
            while b < e && width(a, b + 1) <= wrap {
                if t[b] == b' ' {
                    last_space = b;
                }
                b += 1;
            }
            if b < e && last_space > a {
                b = last_space;
            }
            if b == a {
                b = a + 1;
            }
            out[n] = (a, b.min(a + 127));
            n += 1;
            a = b;
            while a < e && t[a] == b' ' {
                a += 1;
            }
        }
        p = e + 1;
    }
    n
}

/// A message box of this file's (`MSGBOX.GUI`, the frontend's own layer): the text `box_text`, and the buttons of its kind: OK for a
/// failure and a message, OK and Cancel for the notice, Cancel alone while a session is being set up.
#[inline(never)]
unsafe fn text_box(kind: i32) {
    let s = st();
    if !gui::open(text!("MSGBOX.GUI"), gui::M_DIM, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    s.under = if kind == D_INFO { s.dlg } else { D_NONE };
    s.dlg = kind;
    gui::lose_targets(l);
    let wrap = 400;
    let mut lines = [(0usize, 0usize); 16];
    let tb = cut(&s.box_text);
    let m = tmp_mark();
    let tcopy = tmp_alloc(320);
    copy(tcopy, tb.as_ptr() as usize, tb.len());
    let t = bytes(tcopy, tb.len());
    let n = wrap_lines(t, wrap, &mut lines);
    let step = fnt_height() + 5;
    let ok = gui::find_exact(l, text!("OK"));
    let okh = ok.map(|i| gad(l, i).h).unwrap_or(20);
    let wd = wrap + 20;
    let ht = step * n as i32 + okh + 45;
    let mut y = 20;
    for k in 0..n {
        let Some(at) = new_gadget(l) else { break };
        let gd = gad(l, at);
        gd.kind = gui::K_LABEL;
        gd.set_name(text!("TEXT"));
        gd.x = 10;
        gd.y = y;
        gd.w = wd - 20;
        gd.h = 15;
        gd.colorf = 15;
        gd.attribs = 2;
        let (a, b) = lines[k];
        gd.text[..b - a].copy_from_slice(&t[a..b]);
        gd.tlen = (b - a) as i32;
        y += step;
    }
    tmp_release(m);
    {
        let pg = gad(l, 0);
        pg.w = wd;
        pg.h = ht;
    }
    l.w = wd;
    l.h = ht;
    l.x = (crate::screen::w() - wd) / 2;
    l.y = (crate::screen::h() - ht) / 2;
    if let Some(i) = ok {
        let (gw, gh) = {
            let g = gad(l, i);
            (g.w, g.h)
        };
        let two = kind == D_NOTICE;
        // Cancel: a copy of OK, to its left
        if two || kind == D_WAIT {
            if let Some(c) = new_gadget(l) {
                copy(gad(l, c) as *mut Gadget as usize, gad(l, i) as *mut Gadget as usize, core::mem::size_of::<Gadget>());
                let g = gad(l, c);
                g.set_name(text!("CANCEL"));
                gui::set_text(l, c, text!("Cancel"), false);
                g.quick = 27;
                g.w = gw.max(90);
                g.x = if two { wd - gw - 15 - g.w - 15 } else { wd - g.w - 15 };
                g.y = ht - gh - 15;
                l.esc_g = c as i32;
                if !two {
                    l.enter_g = c as i32;
                }
            }
        }
        let g = gad(l, i);
        if kind == D_WAIT {
            g.active = 0;
        } else {
            g.x = wd - gw - 15;
            g.y = ht - gh - 15;
            l.enter_g = i as i32;
            if !two {
                l.esc_g = i as i32;
            }
        }
    }
    l.kbmode = 1;
    gui::full_draw(l);
    gui::w().hot = -1;
    gui::w().changed = 1;
}

/// The TCP/IP box as the name box or as the invite code box.
#[inline(never)]
unsafe fn code_box(kind: i32) {
    let s = st();
    gui::w().key_commands = 1;
    if !gui::open(text!("TCP.GUI"), gui::M_DIM, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    s.dlg = kind;
    let ai = gui::find_exact(l, text!("ADDRESS"));
    if kind == D_NAME {
        set_txt(l, text!("TEXT"), text!("Your name, as the other players will see it:"));
        if let Some(i) = ai {
            let g = gad(l, i);
            // a name the room's seat button shows whole with " (you)" after it
            g.maxchars = NAME_CHARS;
            let nm = cut(&s.name);
            gui::set_text(l, i, nm, false);
            g.caret = g.tlen;
        }
    } else {
        set_txt(l, text!("TEXT"), text!("Invite code (Ctrl+V pastes it):"));
        if let Some(i) = ai {
            let g = gad(l, i);
            // the code is 28 characters: the box is made wide enough for the widest code (and room to spare), under the label and above the
            // buttons
            g.maxchars = 40;
            g.x = 15;
            g.w = 470;
            gui::set_text(l, i, &[], false);
            g.caret = 0;
        }
    }
    if let Some(g) = by(l, text!("TEXT")) {
        g.w = 330;
        g.x = 20;
    }
    if let Some(i) = gui::find_exact(l, text!("OK")) {
        l.enter_g = i as i32;
    }
    if let Some(i) = ai {
        gui::w().focus = i as i32;
        l.cur = i as i32;
        crate::ui::keys_clear();
    }
    labels_shadow(l);
    l.kbmode = 1;
    gui::full_draw(l);
    gui::w().hot = -1;
    gui::w().changed = 1;
}

/// The yes-or-no box to remove the player of seat `kick_slot`.
#[inline(never)]
unsafe fn kick_box() {
    let s = st();
    if !gui::open(text!("YESORNO.GUI"), gui::M_DIM, gui::LK_FE) {
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    s.dlg = D_KICK;
    let mut b = Sb::new();
    b.s(text!("Remove "));
    for i in 0..s.nseats as usize {
        if s.seats[i].slot == s.kick_slot {
            b.s(cut(&s.seats[i].name));
        }
    }
    b.s(text!(" from the game?"));
    set_txt(l, text!("TITLE"), b.bytes());
    if let Some(i) = gui::find_exact(l, text!("CHOICE2")) {
        l.esc_g = i as i32;
    }
    if let Some(i) = gui::find_exact(l, text!("CHOICE1")) {
        l.enter_g = i as i32;
    }
    l.kbmode = 1;
    gui::full_draw(l);
    gui::w().hot = -1;
    gui::w().changed = 1;
}

// ---- the battle room ----------------------------------------------------------------------------------------------------------------

/// How many gadgets a seat has.
const PER_SEAT: usize = 4;
/// The width of a seat's team button: inside the Team column, whose inside is about 42 pixels. (The game's narrowest button picture
/// of the name's height is 78 pixels wide, twice the column.)
const TEAM_W: i32 = 36;
/// What the hot spot's quad adds to the picture's size to draw it 1 to 1 (it is drawn from (1, 1) to (w - 1, h - 1) of the picture).
const TEAM_QW: i32 = 1;

/// The name of the team button's picture for team `team` (0 to 4), grayed or not: a made picture's, `@NAME:WxH:HASH` (the hash of a
/// picture taken from a target is 0).
unsafe fn team_pic(team: i32, grayed: bool) -> Sb {
    let mut b = Sb::new();
    b.s(text!("@NETTEAM")).i(team.clamp(0, 4) * 2 + grayed as i32).c(b':').i(TEAM_W + 2).c(b'x').i(st().team_h).s(text!(":0000000000000000"));
    b
}

/// Makes the pictures of the team buttons (`team_pic`): the button picture of the name's template `tpl`, cut to `TEAM_W` (its left
/// half and its right half, so that both its ends are kept), with the team's word in the middle in the buttons' font, and grayed as a
/// grayed button is. Each is `TEAM_W` + 2 by the height + 2, the button at (1, 1). The button's height.
#[inline(never)]
unsafe fn team_pictures(l: &Layer, tpl: usize) -> i32 {
    let g = &*gad(l, tpl);
    let h = if tpl != 0 { g.h } else { 18 };
    if tpl == 0 || g.pic_src == 0 {
        return h;
    }
    // the narrowest frame of the button's entry of the name's height (frames come four to a size: up, down, two grayed)
    let (mut best, mut fb, mut fwid) = (i32::MAX, -1i32, 0i32);
    let mut f = 0usize;
    while f < g.pic_ent.frames {
        if let Some((fw, fh, _, _)) = g.pic_ent.frame(&g.pic_gaf, f) {
            if fh == h && fw >= TEAM_W && fw < best {
                best = fw;
                fb = f as i32;
                fwid = fw;
            }
        }
        f += 4;
    }
    if fb < 0 {
        return h;
    }
    // (the names are built again for each call: they live in a ring of buffers that the font's draws go round)
    let name = || gui::pic_name(g.pic_src, &l.stem[..gui::stem_len(l)], &g.pic_gaf, &g.pic_ent, fb as usize, g.zero_off != 0);
    let tgt = || cs(text!("NETTEAM"));
    let (pw, ph) = (TEAM_W + 2, h + 2);
    // the ten pictures side by side on one target; they are taken from it in the next frame (`team_take`), once these draws are done
    display::TargetCreate(tgt(), pw * 10, ph);
    display::Target(tgt());
    display::Clip(0, 0, pw * 10, ph);
    display::Clear(0);
    let font = gui::font(false);
    let half = TEAM_W / 2;
    for k in 0..10 {
        let (team, grayed) = (k / 2, k % 2 == 1);
        let x = k * pw + 1;
        display::Clip(x, 1, x + half, 1 + h);
        display::Sprite(name().ptr(), x, 1);
        display::Clip(x + half, 1, x + TEAM_W, 1 + h);
        display::Sprite(name().ptr(), x + TEAM_W - fwid, 1);
        display::Clip(0, 0, pw * 10, ph);
        if let Some(ft) = &font {
            let word = team_word(team);
            let wd = ft.width(word);
            ft.draw(x + (TEAM_W - wd) / 2 + 1, 1 + (h - ft.lh()) / 2, word, None, 0);
        }
        if grayed {
            display::Gray(x, 1, x + TEAM_W, 1 + h);
            display::Fade(x, 1, x + TEAM_W, 1 + h, -20);
        }
    }
    display::Clip(0, 0, crate::screen::w(), crate::screen::h());
    st().team_pend = ph;
    h
}

/// The box under a message that closed takes the keys again: its text input has the focus, the caret at its end.
#[inline(never)]
unsafe fn refocus() {
    let s = st();
    if s.refocus == 0 {
        return;
    }
    let Some(l) = gui::top() else { return };
    if !l.is(text!("TCP.GUI")) {
        return;
    }
    s.refocus = 0;
    if let Some(i) = gui::find_exact(l, text!("ADDRESS")) {
        let g = gad(l, i);
        g.caret = g.tlen;
        gui::w().focus = i as i32;
        l.cur = i as i32;
        crate::ui::keys_clear();
        gui::redraw(l, false, false);
        gui::w().changed = 1;
    }
}

/// The team buttons' pictures drawn in an earlier frame are taken from their target, which is freed; the room shows them.
#[inline(never)]
unsafe fn team_take() {
    let s = st();
    let ph = s.team_pend;
    if ph <= 0 {
        return;
    }
    s.team_pend = 0;
    s.team_h = ph;
    let pw = TEAM_W + 2;
    for k in 0..10 {
        display::PictureFromTarget(team_pic(k / 2, k % 2 == 1).ptr(), cs(text!("NETTEAM")), k * pw, 0, k * pw + pw - 1, ph - 1);
    }
    display::TargetFree(cs(text!("NETTEAM")));
    s.team_ready = 1;
    s.shown_rev = 0;
}

/// The templates of a seat's gadgets that the room copies for each seat: the name, the side, the colour and the team. The team is a
/// hot spot as the colour's, showing a button with a number ("-" for none) that this file draws (`team_pictures`), in the place of
/// the game's team icon under the room's "Team".
unsafe fn template(k: usize) -> &'static [u8] {
    match k {
        0 => text!("PLAYERx"),
        1 => text!("SIDEx"),
        _ => text!("LOGOx"),
    }
}

/// Opens the battle room (the layout of `LOUNGE2.GUI`).
#[inline(never)]
unsafe fn room_open() {
    let s = st();
    let f = fe();
    f.mode = MODE_MENUS;
    f.stage = S_RUN;
    s.in_room = 1;
    s.dlg = D_NONE;
    s.selector = 0;
    if !gui::open(text!("LOUNGE2.GUI"), 0, gui::LK_FE) {
        f.pend = A_TO_SEL;
        return;
    }
    let l = match gui::top() {
        Some(l) => l,
        None => return,
    };
    if let Some(i) = pic_request(text!("battleroom"), false) {
        set_backdrop(l, text!("battleroom"));
        give_palette(fe().pc[i].pal.as_ptr() as usize);
    }
    // what a match between people of btm has not: the spec's lobby model's gadgets
    for nm in [
        text!("MEMx"), text!("READYx"), text!("PINGx"), text!("RESx"), text!("ALLYx"), text!("CDx"), text!("TEAMICONSx"),
        text!("METAL"), text!("ENERGY"), text!("RESCTEXT"), text!("ENERGYTEXT"), text!("METALTEXT"), text!("MAXUNITS"),
        text!("MAXUNITSTEXT"), text!("GAMEOPEN"), text!("CHEATING"), text!("WATCHING"), text!("RESTRICTIONS"), text!("SYNCHING"),
        text!("battlestart"),
    ] {
        hide(l, nm);
    }
    // the labels of those gadgets (a label names its gadget in `link`)
    for i in 1..l.ngad as usize {
        let g = gad(l, i);
        if g.kind != gui::K_LABEL {
            continue;
        }
        let k = g.linkname();
        if k == text!("ENERGY") || k == text!("METAL") || k == text!("MAXUNITS") || k == text!("CHEATING") || k == text!("WATCHING") || k == text!("GAMEOPEN") {
            g.active = 0;
        }
    }
    // the seats: a copy of each template for each seat, 20 pixels apart
    let mut ti = [0usize; PER_SEAT];
    for k in 0..PER_SEAT {
        ti[k] = gui::find_exact(l, template(k)).unwrap_or(0);
        if ti[k] != 0 {
            gad(l, ti[k]).active = 0;
        }
    }
    // where the team's button goes: the place of the game's team icon
    let (tx, tw) = match by(l, text!("TEAMICONSx")) {
        Some(g) => (g.x, g.w),
        None => (248, 38),
    };
    // the team's pictures, of the name's button; the name's line
    let th = team_pictures(l, ti[0]);
    let ny = if ti[0] != 0 { gad(l, ti[0]).y } else { 79 };
    s.base = l.ngad;
    let sz = core::mem::size_of::<Gadget>();
    for p in 0..10 {
        for k in 0..PER_SEAT {
            let Some(ni) = new_gadget(l) else { continue };
            copy(gad(l, ni) as *mut Gadget as usize, gad(l, ti[k]) as *mut Gadget as usize, sz);
            let g = gad(l, ni);
            let mut nm = Sb::new();
            let tn = g.name();
            if k == 3 {
                nm.s(text!("TEAM")).i(p);
                // a hot spot showing one of the pictures `team_pictures` made, in the middle of the icon's place, on the line of the
                // seat's name and side
                g.hotspot_pic = 2;
                g.nframes = TEAM_W + 2;
                g.itemh = th + 2;
                g.w = TEAM_W + TEAM_QW;
                g.h = th + TEAM_QW;
                g.x = tx + (tw - TEAM_W) / 2;
                g.y = ny;
                g.attribs &= !1;
            } else {
                nm.s(&tn[..tn.len().saturating_sub(1)]).i(p);
            }
            g.set_name(nm.bytes());
            g.y += 20 * p;
            g.assoc = 0;
            g.active = 0;
            if k == 2 {
                // the colour of the seat's player: the frame of the logos' entry
                g.hotspot_pic = 1;
                strcopy(&mut g.pic_path, text!("textures/logos.gaf"));
                strcopy(&mut g.ent_name, text!("32xlogos"));
                g.frame_base = p;
                g.attribs &= !1;
            }
        }
    }
    if let Some(i) = gui::find_exact(l, text!("MESSAGE")) {
        let g = gad(l, i);
        g.maxchars = 127;
        // as wide as the message lines above it: a reply code is 28 characters
        g.w = 414;
        g.caret = g.tlen;
        gui::w().focus = i as i32;
        l.cur = i as i32;
        crate::ui::keys_clear();
    }
    s.shown_rev = 0;
    room_refresh(l);
    labels_shadow(l);
    l.kbmode = 1;
    gui::redraw(l, true, false);
    opening_done();
}

unsafe fn seat_gad(l: &Layer, p: usize, k: usize) -> &'static mut Gadget {
    gad(l, st().base as usize + p * PER_SEAT + k)
}

/// Whether this player may change the side, the colour and the team of seat `x`: its own seat, and for the host a computer player's.
fn editable(s: &Net, x: &Seat) -> bool {
    x.slot == s.me || (s.role == ROLE_HOST && x.kind == SEAT_COMPUTER)
}

/// The word of a team's button: its number, or "-" for none.
fn team_word(team: i32) -> &'static [u8] {
    match team {
        1 => b"1",
        2 => b"2",
        3 => b"3",
        4 => b"4",
        _ => b"-",
    }
}

/// The colour after `c` that no other seat taken has (`c` itself when every other is taken).
fn next_colour(s: &Net, p: usize, c: i32) -> i32 {
    let mut k = c;
    for _ in 0..10 {
        k = (k + 1) % 10;
        let used = (0..s.nseats as usize).any(|j| j != p && s.seats[j].kind != SEAT_OPEN && s.seats[j].color == k);
        if !used {
            return k;
        }
    }
    c
}

/// The room shows the record: the seats, the options, the map, the message lines, Start.
#[inline(never)]
unsafe fn room_refresh(l: &mut Layer) {
    let s = st();
    let host = s.role == ROLE_HOST;
    let base = s.base as usize;
    for p in 0..10usize {
        if base + p * PER_SEAT + PER_SEAT - 1 >= l.ngad as usize {
            break;
        }
        let used = (p as i32) < s.nseats;
        let x = s.seats[p];
        let filled = used && x.kind != SEAT_OPEN;
        let mine = editable(s, &x);
        {
            let g = seat_gad(l, p, 0);
            g.active = used as i32;
        }
        if used {
            let mut b = Sb::new();
            if x.kind == SEAT_PERSON {
                b.s(cut(&x.name));
                if x.slot == s.me {
                    b.s(text!(" (you)"));
                }
            } else if x.kind == SEAT_COMPUTER {
                b.s(text!("Computer"));
            } else {
                b.s(text!("Open"));
            }
            gui::set_text(l, base + p * PER_SEAT, b.bytes(), false);
            // for the host every seat but its own is a button: a guest's to remove the player, an open one for a computer player,
            // a computer player's to open it again; for a guest no seat is
            let g = seat_gad(l, p, 0);
            g.grayed = (!(host && x.slot != s.me)) as i32;
        }
        {
            let g = seat_gad(l, p, 1);
            g.active = filled as i32;
            g.stage = x.side.clamp(0, 1);
            g.grayed = (!mine) as i32;
        }
        {
            // the colour: a click gives the next one nobody has
            let g = seat_gad(l, p, 2);
            g.active = filled as i32;
            g.frame_base = x.color.clamp(0, 9);
            if mine {
                g.attribs |= 1;
            } else {
                g.attribs &= !1;
            }
        }
        {
            // the team: a click gives the next of none, 1, 2, 3, 4; the same team is allies
            let g = seat_gad(l, p, 3);
            g.active = (filled && s.team_ready != 0) as i32;
            strcopy(&mut g.pic_path, team_pic(x.team, !mine).bytes());
            if mine {
                g.attribs |= 1;
            } else {
                g.attribs &= !1;
            }
        }
    }
    // the options: the host's to change
    for (nm, stage) in [
        (text!("COMMANDER"), s.commander.clamp(0, 1)),
        (text!("FIXEDLOC"), s.fixed.clamp(0, 1)),
        (text!("MAPPING"), (s.mapping == 0) as i32),
        (text!("LOSTYPE"), s.los.clamp(0, 2)),
    ] {
        if let Some(g) = by(l, nm) {
            g.stage = stage;
            g.grayed = (!host) as i32;
        }
    }
    set_txt(l, text!("MAPNAME"), cut(&s.map));
    if let Some(g) = by(l, text!("MAP")) {
        g.grayed = (!host) as i32;
    }
    // the message lines
    if let Some(g) = by(l, text!("OUTPUT")) {
        g.rows = s.lines.as_ptr() as u32;
        g.rstride = LINE_LEN as i32;
        g.nrows = s.nlines;
        let per = (g.h / g.itemh.max(1)).max(1);
        g.first_row = (s.nlines - per).max(0);
        g.sel = -1;
    }
    if let Some(i) = gui::find_exact(l, text!("START")) {
        // the button's picture does not show it grayed: its word says whether it works
        if host && s.flags & F_CAN_START != 0 {
            gui::set_text(l, i, text!("Start Game"), false);
        } else if s.phase == PH_STARTING {
            gui::set_text(l, i, text!("Starting"), false);
        } else {
            gui::set_text(l, i, text!("Waiting"), false);
        }
        let g = gad(l, i);
        g.grayed = (!(host && s.flags & F_CAN_START != 0)) as i32;
    }
    let help: &[u8] = if host && s.flags & F_REPLY_HINT != 0 {
        text!("A player cannot get through: paste their reply code into the box above and press Enter.")
    } else {
        &[]
    };
    set_txt(l, text!("HELPTEXT"), help);
    if let Some(g) = by(l, text!("HELPTEXT")) {
        // above the message box, not on it
        g.y = 322;
        g.x = 21;
        g.w = 300;
    }
    s.shown_rev = s.rev;
    gui::w().changed = 1;
    l.dirty = 1;
    gui::redraw(l, true, false);
}

unsafe fn room_layer() -> Option<&'static mut Layer> {
    gui::find_layer(text!("LOUNGE2.GUI")).map(|i| gui::layer(i))
}

// ---- the frame ----------------------------------------------------------------------------------------------------------------------

/// What the record says that the screen must follow: the room opens when the session is in it, a failure is shown, the menus open
/// after a match. Runs before the frame's update.
#[inline(never)]
unsafe fn follow() {
    let s = st();
    if !poll() {
        return;
    }
    let ph = s.phase;
    match ph {
        PH_ROOM | PH_STARTING => {
            if s.in_room == 0 {
                if s.dlg == D_WAIT || s.dlg == D_NONE {
                    close_all();
                    blank();
                    fe().stage = S_ROOM;
                }
            } else if s.rev != s.shown_rev && s.selector == 0 && s.dlg == D_NONE {
                if let Some(l) = room_layer() {
                    room_refresh(l);
                }
            }
        }
        PH_BUSY => {
            // the reply code appeared: the wait box says so
            if s.dlg == D_WAIT && cut(&s.reply) != cut(&s.shown_reply) {
                wait_box();
            }
        }
        PH_FAILED => {
            if s.dlg != D_FAIL && s.shown_phase != PH_FAILED {
                let mut b = Sb::new();
                let f = cut(&s.fail);
                b.s(if f.is_empty() { text!("The game ended.") } else { f });
                strcopy(&mut s.box_text, &b.bytes()[..b.n.min(319)]);
                if s.in_room != 0 || gui::count() == 0 {
                    // back to Select Connection, with the box over it
                    close_all();
                    blank();
                    s.pending = D_FAIL;
                    fe().stage = S_SEL;
                } else {
                    close_dlg();
                    text_box(D_FAIL);
                }
            }
        }
        PH_OVER => {
            // the player left the score screen of a match: the main menu
            act(ACT_ACK, 0, 0, &[]);
            close_all();
            s.in_room = 0;
            open_main_menu();
        }
        _ => {}
    }
    s.shown_phase = ph;
}

/// A frame of a stage of this file.
#[inline(never)]
pub unsafe fn stage(st_: i32) -> bool {
    match st_ {
        S_SEL => {
            sel_open();
        }
        S_SEL2 => {
            sel_pic();
            // a box asked for while Select Connection was not open (a failure in the room)
            if st().pending != D_NONE {
                open_dlg();
            }
        }
        S_ROOM => room_open(),
        S_RUN => {
            team_take();
            refocus();
            follow();
            let f = fe();
            if f.mode == MODE_MENUS && f.stage == S_RUN {
                sel_follow();
                body();
                selector_check();
            }
        }
        _ => return false,
    }
    true
}

/// The map selector over the room was closed: the map it chose, if it is another, is asked for; the skirmish keeps its own.
#[inline(never)]
unsafe fn selector_check() {
    let s = st();
    if s.selector == 0 || gui::find_layer(text!("SELMAP.GUI")).is_some() {
        return;
    }
    s.selector = 0;
    let k = crate::fe_skirm::sk();
    let m = tmp_mark();
    let chosen = tmp_alloc(256);
    copy(chosen, k.op.map.as_ptr() as usize, 256);
    k.op.map = s.old_map;
    let name = cstr_at(chosen);
    if !name.is_empty() && name != cut(&s.map) {
        act(ACT_MAP, 0, 0, name);
    }
    tmp_release(m);
    s.shown_rev = 0;
}

/// An action asked for after the update.
#[inline(never)]
pub unsafe fn pend(p: i32) -> bool {
    let s = st();
    match p {
        A_MAIN => {
            blank();
            fe().stage = S_SEL;
        }
        A_DLG => open_dlg(),
        A_GO => go(),
        A_TO_SEL => {
            close_all();
            blank();
            fe().stage = S_SEL;
        }
        A_TO_MAIN => {
            close_all();
            open_main_menu();
        }
        A_ROOM => {
            close_all();
            blank();
            fe().stage = S_ROOM;
        }
        A_SELECTOR => {
            let k = crate::fe_skirm::sk();
            s.old_map = k.op.map;
            strcopy(&mut k.op.map, cut(&s.map));
            s.selector = 1;
            crate::fe_skirm::selector_open();
        }
        _ => return false,
    }
    true
}

// ---- the clicks ---------------------------------------------------------------------------------------------------------------------

/// The selected gadget of a layer of this file; None when the layer is not this file's.
#[inline(never)]
pub unsafe fn selected(l: &mut Layer, gi: usize) -> Option<bool> {
    let s = st();
    if l.is(text!("SELPROV.GUI")) {
        return Some(sel_selected(l, gi));
    }
    if l.is(text!("TCP.GUI")) && (s.dlg == D_NAME || s.dlg == D_CODE) {
        return Some(code_selected(l, gi));
    }
    if l.is(text!("MSGBOX.GUI")) && s.dlg != D_NONE && l.owner == gui::LK_FE {
        return Some(box_selected(l, gi));
    }
    if l.is(text!("YESORNO.GUI")) && s.dlg == D_KICK {
        let n = gad(l, gi).name();
        if n == text!("CHOICE1") {
            play(text!("MULTI"));
            act(ACT_KICK, s.kick_slot, 0, &[]);
        } else if n != text!("CHOICE2") {
            return Some(stay());
        }
        s.dlg = D_NONE;
        s.shown_rev = 0;
        return Some(false);
    }
    if l.is(text!("LOUNGE2.GUI")) && s.in_room != 0 {
        return Some(room_selected(l, gi));
    }
    None
}

#[inline(never)]
unsafe fn sel_selected(l: &mut Layer, gi: usize) -> bool {
    let n = gad(l, gi).name();
    if n == text!("SELECT") || n == text!("DPLAY") {
        play(text!("BIGBUTTON"));
        sel_go(l);
        return stay();
    }
    if n == text!("PREVMENU") {
        play(text!("PREVIOUS"));
        act(ACT_DISCOVER, 0, 0, &[]);
        fe().pend = P_OPEN_MAIN;
        return false;
    }
    if n == text!("SETTINGS") {
        play(text!("OPTIONS"));
        st().way = -1;
        st().pending = D_NAME;
        fe().pend = A_DLG;
        return stay();
    }
    stay()
}

/// The name box's and the code box's OK (or Enter in the box), and Cancel.
#[inline(never)]
unsafe fn code_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let n = gad(l, gi).name();
    if n == text!("PREV") {
        play(text!("PREVIOUS"));
        s.dlg = D_NONE;
        return false;
    }
    if n != text!("OK") && n != text!("ADDRESS") {
        return stay();
    }
    play(text!("BIGBUTTON"));
    let t = match gui::find_exact(l, text!("ADDRESS")) {
        Some(i) => trim(gad(l, i).text()),
        None => &[],
    };
    if s.dlg == D_NAME {
        if t.is_empty() {
            ask(D_INFO, text!("Type a name first."));
            return stay();
        }
        if !act(ACT_NAME, 0, 0, t) {
            // a name refused (a code pasted here) is taken out of the box, for the name to be typed
            if let Some(i) = gui::find_exact(l, text!("ADDRESS")) {
                gui::set_text(l, i, &[], false);
                gad(l, i).caret = 0;
            }
            failed_now();
            return stay();
        }
        s.dlg = D_NONE;
        // the name box asked for before a way in: the way goes on
        if s.way >= 0 {
            fe().pend = A_GO;
        }
        return false;
    }
    // the invite code: a mistyped code is refused here, with the reason, and the box stays to correct it
    if t.is_empty() {
        ask(D_INFO, text!("Paste the invite code with Ctrl+V, or type it."));
        return stay();
    }
    if s.flags & F_HAS_NAME == 0 {
        // the first time: the code is checked here and kept, and the name box follows; the join goes on after it
        if !act(ACT_CHECK_CODE, 0, 0, t) {
            failed_now();
            return stay();
        }
        s.code_text = [0; 64];
        strcopy(&mut s.code_text, &t[..t.len().min(63)]);
        s.dlg = D_NONE;
        s.pending = D_NAME;
        fe().pend = A_DLG;
        return false;
    }
    if !act(ACT_JOIN, 0, 0, t) {
        failed_now();
        return stay();
    }
    s.dlg = D_NONE;
    s.pending = D_WAIT;
    fe().pend = A_DLG;
    false
}

/// A button of one of this file's message boxes.
#[inline(never)]
unsafe fn box_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let n = gad(l, gi).name();
    let ok = n == text!("OK");
    let cancel = n == text!("CANCEL");
    if !ok && !cancel {
        return stay();
    }
    play(if ok { text!("BIGBUTTON") } else { text!("PREVIOUS") });
    let k = s.dlg;
    s.dlg = D_NONE;
    match k {
        D_WAIT => {
            // Cancel: the session is left
            act(ACT_LEAVE, 0, 0, &[]);
        }
        D_NOTICE => {
            if ok {
                if act(ACT_HOST_NET, 0, 0, &[]) {
                    s.pending = D_WAIT;
                    fe().pend = A_DLG;
                } else {
                    s.pending = D_NONE;
                    failed_now();
                }
            }
        }
        D_FAIL => {
            // the failure was read: the session is idle again
            act(ACT_ACK, 0, 0, &[]);
        }
        // a message over another dialog: that one is on top again
        D_INFO => {
            s.dlg = s.under;
            // the name box or the code box under it takes the keys again
            s.refocus = (s.dlg == D_NAME || s.dlg == D_CODE) as i32;
        }
        _ => {}
    }
    false
}

#[inline(never)]
unsafe fn room_selected(l: &mut Layer, gi: usize) -> bool {
    let s = st();
    let host = s.role == ROLE_HOST;
    let name = gad(l, gi).name();
    if name == text!("PREVMENU") {
        play(text!("PREVIOUS"));
        act(ACT_LEAVE, 0, 0, &[]);
        fe().pend = A_TO_SEL;
        return false;
    }
    if name == text!("START") {
        if host && s.flags & F_CAN_START != 0 {
            play(text!("BIGBUTTON"));
            if !act(ACT_START, 0, 0, &[]) {
                failed_now();
            }
        }
        return stay();
    }
    let base = s.base as usize;
    if gi >= base && gi < base + 10 * PER_SEAT {
        let (p, k) = ((gi - base) / PER_SEAT, (gi - base) % PER_SEAT);
        if (p as i32) < s.nseats {
            let x = s.seats[p];
            let mine = editable(s, &x) && x.kind != SEAT_OPEN;
            if k == 0 && host && x.slot != s.me {
                play(text!("MULTI"));
                match x.kind {
                    SEAT_PERSON => {
                        s.kick_slot = x.slot;
                        s.pending = D_KICK;
                        fe().pend = A_DLG;
                    }
                    // an open seat takes a computer player, and a computer player's seat is open again
                    SEAT_OPEN => {
                        act(ACT_COMPUTER, x.slot, 1, &[]);
                    }
                    _ => {
                        act(ACT_COMPUTER, x.slot, 0, &[]);
                    }
                }
            } else if k == 1 && mine {
                play(text!("MULTI"));
                act(ACT_SIDE, x.slot, 1 - x.side.clamp(0, 1), &[]);
            } else if k == 2 && mine {
                play(text!("MULTI"));
                act(ACT_COLOR, x.slot, next_colour(s, p, x.color), &[]);
            } else if k == 3 && mine {
                play(text!("MULTI"));
                act(ACT_TEAM, x.slot, (x.team.clamp(0, 4) + 1) % 5, &[]);
            }
        }
        s.shown_rev = 0;
        return stay();
    }
    if host {
        let opt = if name == text!("COMMANDER") {
            Some((O_COMMANDER, 1 - s.commander.clamp(0, 1)))
        } else if name == text!("FIXEDLOC") {
            Some((O_FIXED, 1 - s.fixed.clamp(0, 1)))
        } else if name == text!("MAPPING") {
            Some((O_MAPPING, (s.mapping == 0) as i32))
        } else if name == text!("LOSTYPE") {
            Some((O_LOS, (s.los.clamp(0, 2) + 1) % 3))
        } else {
            None
        };
        if let Some((o, v)) = opt {
            play(text!("MULTI"));
            act(ACT_OPTION, o, v, &[]);
            s.shown_rev = 0;
            return stay();
        }
        if name == text!("MAP") {
            play(text!("MULTI"));
            fe().pend = A_SELECTOR;
            return stay();
        }
    }
    if name == text!("MESSAGE") {
        // Enter in the message box: a reply code for the host; the box is emptied
        let g = gad(l, gi);
        let t = trim(g.text());
        if !t.is_empty() {
            if host {
                act(ACT_REPLY, 0, 0, t);
            } else {
                act(ACT_COPY, 0, 0, t);
            }
            let g = gad(l, gi);
            g.text = [0; 128];
            g.tlen = 0;
            g.caret = 0;
            s.shown_rev = 0;
        }
        gui::w().focus = gi as i32;
        return stay();
    }
    if name == text!("OUTPUT") {
        // a click on the message lines copies the invite code again
        if host && !cut(&s.invite).is_empty() {
            act(ACT_COPY, 0, 0, &[]);
            s.shown_rev = 0;
        }
        return stay();
    }
    if !host && (name == text!("COMMANDER") || name == text!("FIXEDLOC") || name == text!("MAPPING") || name == text!("LOSTYPE")) {
        // the kit turned the button's stage; the host's value is shown again
        s.shown_rev = 0;
    }
    stay()
}

/// The close rule of this file's layers; true when the layer is this file's.
pub unsafe fn on_close(l: &mut Layer) -> bool {
    let s = st();
    if l.is(text!("SELPROV.GUI")) || (l.is(text!("LOUNGE2.GUI")) && s.in_room != 0) {
        return true;
    }
    if (l.is(text!("TCP.GUI")) || l.is(text!("YESORNO.GUI")) || l.is(text!("MSGBOX.GUI"))) && l.owner == gui::LK_FE && s.dlg != D_NONE {
        return true;
    }
    false
}

// ---- outside the screens ------------------------------------------------------------------------------------------------------------

/// Ctrl+V in a text input: the clipboard's text is put in at the caret, a character at a time by the input's own rules (the count, the
/// width, the characters it takes). Line ends and other control characters are left out. The text's new length and caret.
#[inline(never)]
pub unsafe fn paste(g: &mut Gadget, mut len: usize, mut caret: usize) -> (usize, usize) {
    let m = tmp_mark();
    let buf = tmp_alloc(256);
    let n = netlobby::ClipboardGet(buf as i32, 255).clamp(0, 255) as usize;
    let font = gui::font(false);
    for k in 0..n {
        let ch = r8(buf + k) as u8;
        if !(32..127).contains(&ch) {
            continue;
        }
        // a code's spaces at its ends are not wanted
        if ch == b' ' && (len == 0 || k + 1 == n) {
            continue;
        }
        let allowed = g.attribs & 2 == 0 || ch.is_ascii_alphanumeric() || ch == b'_' || ch == b' ' || ch == b'\'';
        if !allowed || len as i32 >= g.maxchars || len >= 127 {
            continue;
        }
        let mut tx = g.text;
        let mut j = len;
        while j > caret {
            tx[j] = tx[j - 1];
            j -= 1;
        }
        tx[caret] = ch;
        let fits = match &font {
            Some(f) => f.width(&tx[..len + 1]) <= g.w - 4,
            None => true,
        };
        if !fits {
            break;
        }
        g.text = tx;
        len += 1;
        caret += 1;
    }
    tmp_release(m);
    (len, caret)
}

/// The score screen's button after a match between people: the host program is told, and the menus of the session open again.
pub unsafe fn score_left() {
    act(ACT_SCORE_DONE, 0, 0, &[]);
}

/// The match's notice (docs/multiplayer-implementation.md, section 10.1: "paused by a player", "waiting for the host", "waiting for NAME"), drawn
/// where the pause banner is: the game's own picture for a pause, a line of text for a wait. `paused` is this player's own pause request;
/// what comes back is the pause the battle draws itself. In a match between people that is none: any player's request turns the one pause
/// over, so only the session knows whether the match stands.
#[inline(never)]
pub unsafe fn draw_notice(x: i32, y: i32, paused: u8) -> OwnPause {
    let s = st();
    if !poll() || s.phase != PH_MATCH {
        return OwnPause { paused };
    }
    let t = cut(&s.notice);
    if t == text!("paused by a player") {
        display::Sprite(cs(text!("anims/igtitles.gaf:igpaused:0")), x, y);
    } else if !t.is_empty() {
        let mut b = Sb::new();
        b.s(t);
        let font = cs(text!("comix"));
        let w = gui::font(false).map(|f| f.width(t)).unwrap_or(0);
        display::Text(font, 255, 254, 254, x - w / 2, y, b.ptr());
    }
    OwnPause { paused: 0 }
}

/// The pause the battle draws itself (`draw_notice`).
pub struct OwnPause {
    pub paused: u8,
}
