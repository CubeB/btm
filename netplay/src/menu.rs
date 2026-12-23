//! The game's menus as the way into a match between people (docs/multiplayer-implementation.md, section 10): the backend the core's `netlobby` import
//! group talks to, for the multiplayer build of the presentation module.
//!
//! It is the lobby of `connect`, driven by calls in the place of the terminal and the command line: `connect` runs on a thread of its
//! own, so that nothing the menus call blocks; the host's lobby commands (`start`, `map`, `kick`, `side`, `option`, a reply code) are
//! sent to it as lines, as its terminal would; what the lobby has to show (the invite code, the seats, the map, a reply code) comes
//! back in a `Panel` both sides share. When the match is fixed the core takes it (`take_match`) and plays it under the hook `connect`
//! made; when it is over the menus are back where they were.
//!
//! The record `State` gives the module (the layout `fe_net.rs` reads; version 3, little endian):
//!
//! | Bytes | What |
//! | --- | --- |
//! | 1 | the version, 3 |
//! | 1 | the phase: 0 idle, 1 being set up, 2 the battle room, 3 starting, 4 in the match, 5 failed, 6 over (back to the menus) |
//! | 1 | the role: 0 none, 1 host, 2 guest |
//! | 1 | this machine's lobby slot (255 none) |
//! | 4 | the revision: it changes when anything else does |
//! | 1 | flags: 1 Start may be pressed, 2 the host may be sent a reply code, 4 the player has a name |
//! | 4 | the options: commander death (0, 1), fixed start positions (0, 1), the scenario's mapping (1 unmapped), the line of sight (0 true, 1 circular, 2 permanent) |
//! | 1, 1, 1 | the number of seats, the number of message lines, 0 |
//! | strings | the player's name, the invite code, the reply code, the map, the match's notice, the failure, the notice before hosting over the internet: each a length byte and the bytes |
//! | seats | each: the slot, whose it is (0 open, 1 a person's, 2 a computer player's), the side (0 ARM, 1 CORE), the colour (0 to 9), the team (0 none, 1 to 4), the name as a string |
//! | lines | each a string: the room's message lines, oldest first |
//! | 1 | the number of games found on the local network (at most 8), then each: its number (4), the seats taken and in all (1, 1), the host's name and the map as strings |
use super::*;
use crate::discover::{Finder, Responder};
use btm_net::join::Seat;
use engine_core::play::netlobby::{NetLobby, NetStart};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

/// What the lobby of `connect` shows the menus, written by its threads.
#[derive(Default)]
pub struct Panel {
    /// Changes whenever anything here changes.
    pub rev: u32,
    /// The host's room revision last written here.
    pub room_rev: u32,
    pub code: String,
    /// A guest's reply code, once it has one.
    pub reply: String,
    /// The host's address in the code is a public one: a guest that cannot get through may send a reply code.
    pub public: bool,
    pub symmetric: bool,
    /// Over the internet: 1 the router forwards the port (the code is all a player needs), 2 it did not; 0 on the local network.
    pub portmap: u8,
    /// This machine's lobby slot.
    pub me: u8,
    /// A guest is in the host's lobby.
    pub joined: bool,
    /// The host has fixed the match.
    pub fixed: bool,
    pub seats: Vec<Seat>,
    pub map: String,
    /// The sides and the options (`room_extra`).
    pub extra: Vec<u8>,
    /// Lines for the room's messages, taken by the backend.
    pub lines: Vec<String>,
}

impl Panel {
    pub fn set_lobby(&mut self, l: &Lobby, me: u8, fixed: bool) {
        self.seats = l.seats.clone();
        self.map = l.map.clone();
        self.extra = l.extra.clone();
        self.me = me;
        self.fixed = fixed;
        self.rev += 1;
    }
}

/// A line for the room's messages.
pub fn say(p: &Option<Arc<Mutex<Panel>>>, line: &str) {
    if let Some(p) = p {
        let mut pl = p.lock().unwrap();
        pl.lines.push(line.to_string());
        pl.rev += 1;
    }
}

/// The system's clipboard as text (the host program gives it; `host-window` has one).
pub trait Clipboard: Send {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str) -> bool;
}

/// No clipboard: the code is shown and typed.
pub struct NoClipboard;

impl Clipboard for NoClipboard {
    fn get(&mut self) -> Option<String> {
        None
    }
    fn set(&mut self, _: &str) -> bool {
        false
    }
}

// The phases, the roles and the actions, as fe_net.rs numbers them.
const PH_IDLE: u8 = 0;
const PH_BUSY: u8 = 1;
const PH_ROOM: u8 = 2;
const PH_STARTING: u8 = 3;
const PH_MATCH: u8 = 4;
const PH_FAILED: u8 = 5;
const PH_OVER: u8 = 6;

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
/// Select Connection is open (a 1) or closed (0): games on the local network are looked for while it is.
const ACT_DISCOVER: i32 = 18;
/// Join the game of the list numbered `a`.
const ACT_JOIN_FOUND: i32 = 19;
/// Is the text an invite code? Nothing is sent; the failure says what is wrong with it.
const ACT_CHECK_CODE: i32 = 20;

/// The record's version.
const VERSION: u8 = 3;
/// A seat's kind in the record.
const SEAT_OPEN: u8 = 0;
const SEAT_PERSON: u8 = 1;
const SEAT_COMPUTER: u8 = 2;

/// How many people a match hosted from the menus has room for.
const SEATS: usize = 4;
/// The most message lines the room keeps.
const LINES: usize = 24;
/// The most characters of a message line the room shows whole: fewer than the area's width holds of the narrow letters, so that a
/// line of wide ones fits too.
const LINE_WIDTH: usize = 48;

/// A session being set up or in its lobby: `connect` on a thread of its own.
struct Session {
    panel: Arc<Mutex<Panel>>,
    /// The host's lobby commands, or a guest's changes to its own seat.
    tx: Option<Sender<String>>,
    cancel: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<Result<Start, String>>>,
    connected: Option<Box<Connected>>,
    host: bool,
    /// The panel's revision last read.
    seen: u32,
    /// The invite code has been shown (and copied).
    told_code: bool,
    told_joined: bool,
    told_reply: String,
    /// A host on the local network answers the queries of Select Connection (None over the internet, or when it cannot listen).
    responder: Option<Responder>,
    /// Why a host on the local network cannot be found by itself (empty when it can, or over the internet).
    unfound: String,
}

/// A match the core is playing: what the notices are read from.
struct Playing {
    inner: Arc<Mutex<Inner>>,
    net: Option<std::thread::JoinHandle<()>>,
    /// The players' names by their slot in the match.
    names: Vec<(u8, String)>,
}

/// The players' names by their slot, from a match's text.
fn names_of(shared: &str) -> Vec<(u8, String)> {
    shared
        .lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("player")?;
            let (slot, name) = rest.split_once(".name ")?;
            Some((slot.parse().ok()?, name.trim().to_string()))
        })
        .collect()
}

/// The session's notice `n` as the match shows it: with a player's name where the session names a slot.
fn named_notice(n: String, names: &[(u8, String)]) -> String {
    if let Some(slot) = n.strip_prefix("waiting for slot ").and_then(|r| r.trim().parse::<u8>().ok()) {
        if let Some((_, name)) = names.iter().find(|(s, _)| *s == slot) {
            return format!("waiting for {}", shown(name));
        }
    }
    n
}

/// A string of a record: a length byte and the bytes, cut at a character's boundary.
fn put_text(w: &mut Vec<u8>, t: &str) {
    let n = (0..=t.len().min(255)).rev().find(|i| t.is_char_boundary(*i)).unwrap_or(0);
    w.push(n as u8);
    w.extend_from_slice(&t.as_bytes()[..n]);
}

/// The backend of a match with no menus (`--host`, `--join`). It only gives the match its notice, so that the module draws it as
/// in a match the menus started. It refuses everything the module asks.
pub struct MatchNotice {
    notice: Arc<Mutex<String>>,
    names: Vec<(u8, String)>,
}

impl MatchNotice {
    /// `shared` is the match's text, and `notice` what the match's loop last told its front (`Front::status`), empty for none. It is not
    /// read from the session, which goes on after the match's end.
    pub fn new(shared: &str, notice: Arc<Mutex<String>>) -> MatchNotice {
        MatchNotice { notice, names: names_of(shared) }
    }
}

/// The record of a match that shows `notice` (empty for none) and has no room.
fn notice_record(notice: &str) -> Vec<u8> {
    // no role, no slot, revision 1, no flags, options, seats or lines
    let mut w = vec![VERSION, PH_MATCH, 0, 255, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    for t in ["", "", "", "", notice, "", ""] {
        put_text(&mut w, t);
    }
    // no games found
    w.push(0);
    w
}

impl NetLobby for MatchNotice {
    fn state(&mut self) -> Vec<u8> {
        let n = self.notice.lock().unwrap().clone();
        notice_record(&named_notice(n, &self.names))
    }
    fn act(&mut self, _kind: i32, _a: i32, _b: i32, _text: &[u8]) -> bool {
        false
    }
    fn clipboard_get(&mut self) -> Option<String> {
        None
    }
    fn clipboard_set(&mut self, _text: &str) -> bool {
        false
    }
    fn take_match(&mut self) -> Option<NetStart> {
        None
    }
    fn match_over(&mut self, _why: &str, _failed: bool) {}
    fn left_score(&mut self) -> bool {
        false
    }
}

/// The backend of the game's menus.
pub struct MenuLobby {
    game: String,
    out: String,
    name: String,
    clip: Box<dyn Clipboard>,
    /// The phase when there is no session.
    rest: u8,
    fail: String,
    role: u8,
    rev: u32,
    last: Vec<u8>,
    sess: Option<Session>,
    playing: Option<Playing>,
    lines: Vec<String>,
    /// The seats last shown, for the lines that say who joined and who left.
    seen_seats: Vec<(u8, String)>,
    score_left: bool,
    /// a tick every so many milliseconds at the normal speed (a test makes it short)
    pub tick_ms: u64,
    /// the maps of the game data, once listed
    maps: Vec<String>,
    /// Select Connection is open: its list shows the games on the local network.
    looking: bool,
    finder: Option<Finder>,
}

/// The file the player's name is kept in.
fn name_file(out: &str) -> String {
    format!("{out}/player-name.txt")
}

impl MenuLobby {
    /// `game` the game data, `out` where the record, a desync's dump and the player's name go.
    pub fn new(game: &str, out: &str, clip: Box<dyn Clipboard>) -> MenuLobby {
        let name = std::fs::read_to_string(name_file(out)).map(|s| join::clean_name(s.trim())).unwrap_or_default();
        MenuLobby {
            game: game.to_string(),
            out: out.to_string(),
            name,
            clip,
            rest: PH_IDLE,
            fail: String::new(),
            role: 0,
            rev: 1,
            last: Vec::new(),
            sess: None,
            playing: None,
            lines: Vec::new(),
            seen_seats: Vec::new(),
            score_left: false,
            tick_ms: 33,
            maps: Vec::new(),
            looking: false,
            finder: None,
        }
    }

    /// A line of the room's messages, broken at spaces into pieces the message area shows whole.
    fn line(&mut self, t: &str) {
        eprintln!("menu: room: {t}");
        let mut rest = t.trim();
        while !rest.is_empty() {
            let piece = if rest.chars().count() <= LINE_WIDTH {
                rest
            } else {
                let cut = rest.char_indices().nth(LINE_WIDTH).map(|(i, _)| i).unwrap_or(rest.len());
                let at = rest[..cut].rfind(' ').filter(|i| *i > 0).unwrap_or(cut);
                &rest[..at]
            };
            self.lines.push(piece.to_string());
            rest = rest[piece.len()..].trim_start();
        }
        while self.lines.len() > LINES {
            self.lines.remove(0);
        }
    }

    fn fail_now(&mut self, why: &str) {
        // said on the standard error too, where a test sees what the box says
        eprintln!("menu: failed: {why}");
        self.fail = why.to_string();
        self.rest = PH_FAILED;
        self.sess = None;
    }

    /// Starts `connect` on its own thread with what the menus give.
    fn begin(&mut self, mut a: Args, host: bool) {
        let panel = Arc::new(Mutex::new(Panel::default()));
        let cancel = Arc::new(AtomicBool::new(false));
        // the lines the menus send: the host's lobby commands, or a guest's changes to its own seat
        let (t, rx) = std::sync::mpsc::channel();
        let tx = Some(t);
        a.typed = Some(Arc::new(Mutex::new(Some(rx))));
        a.panel = Some(panel.clone());
        a.cancel = Some(cancel.clone());
        let thread = std::thread::Builder::new().name("lobby".into()).spawn(move || connect(&a)).ok();
        self.lines.clear();
        self.seen_seats.clear();
        self.fail.clear();
        self.score_left = false;
        self.role = if host { 1 } else { 2 };
        self.rest = PH_IDLE;
        self.sess = Some(Session { panel, tx, cancel, thread, connected: None, host, seen: 0, told_code: false, told_joined: false, told_reply: String::new(), responder: None, unfound: String::new() });
        self.looking = false;
        self.finder = None;
    }

    fn base_args(&self) -> Args {
        let mut a = Args::new();
        a.game = self.game.clone();
        a.out = self.out.clone();
        a.name = self.name.clone();
        a.auto_start = false;
        a.tick_ms = self.tick_ms;
        #[cfg(feature = "mods")]
        {
            a.mods = engine_core::mods::session::launch();
        }
        // test knob: the servers a guest asks for its reply code (a fake one on loopback in the tests)
        if let Ok(s) = std::env::var("BTM_NET_STUN") {
            a.stun = s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
        }
        a
    }

    fn host(&mut self, internet: bool) -> bool {
        if self.sess.is_some() || self.playing.is_some() {
            return false;
        }
        if self.maps.is_empty() {
            match game_maps(&self.base_args(), true) {
                Ok(maps) => self.maps = maps,
                Err(e) => {
                    self.fail_now(&e);
                    return false;
                }
            }
        }
        let maps = &self.maps;
        let map = maps.iter().find(|m| m.eq_ignore_ascii_case("Painted Desert")).or(maps.first()).cloned().unwrap_or_else(|| "Painted Desert".to_string());
        let g = match Generated::new(&map, SEATS, &[], 1, None) {
            Ok(g) => g,
            Err(e) => {
                self.fail_now(&e);
                return false;
            }
        };
        let mut a = self.base_args();
        a.host = true;
        a.players = SEATS;
        let mut g = g;
        // test knob: a match of the room that ends at this tick (the room's own match runs until it is decided)
        if let Some(t) = std::env::var("BTM_NET_TEST_TICKS").ok().and_then(|v| v.parse::<u32>().ok()) {
            g.ticks = t.max(1);
        }
        match std::env::var("BTM_NET_TEST_SCENARIO") {
            // test knob: a scenario file in the place of a match of the menus (one that is decided early, for the end's screens)
            Ok(path) if !path.is_empty() => {
                a.scenario = Some(path);
                a.players = 2;
            }
            _ => {
                a.scenario_text = Some(g.full_text());
                a.generate = Some(g);
            }
        }
        if internet {
            // the servers of section 5.3, or those the test knob names; the notice was the menus'
        } else if let Some(ip) = std::env::var("BTM_NET_TEST_ADVERTISE").ok().and_then(|v| v.parse::<Ipv4Addr>().ok()) {
            // test knob: the code holds this address (127.0.0.1 in the tests: nothing leaves the machine)
            a.advertise = Some(ip);
        } else {
            a.lan = true;
        }
        self.begin(a, true);
        if !internet {
            self.listen();
        }
        true
    }

    /// A host on the local network answers the queries of the others' Select Connection with its name, the map, the seats and its
    /// code; when it cannot listen, the room says so.
    fn listen(&mut self) {
        let Some(s) = self.sess.as_mut() else { return };
        // a test (its code holds a loopback address by the knob) listens only where the discovery's own knob says: never on the real
        // port, where a query from the network would be answered
        if crate::discover::test_run() && std::env::var_os("BTM_NET_TEST_DISCOVER").is_none() {
            eprintln!("menu: a test host: no queries of the local network are answered (BTM_NET_TEST_DISCOVER is not set)");
            return;
        }
        let panel = s.panel.clone();
        let name = self.name.clone();
        let info = move || -> Option<btm_net::discover::Game> {
            let pl = panel.lock().unwrap();
            if pl.code.is_empty() || pl.seats.is_empty() {
                return None;
            }
            let total = pl.seats.len().min(10) as u8;
            let taken = pl.seats.iter().filter(|x| x.taken || seat_extra(&pl.extra, x.slot).3).count().min(total as usize) as u8;
            // a match that has begun is told as full: the guests take it off their lists
            let taken = if pl.fixed { total } else { taken };
            Some(btm_net::discover::Game { name: name.clone(), map: pl.map.clone(), taken, total, code: pl.code.clone() })
        };
        match Responder::listen(Box::new(info)) {
            Ok(r) => s.responder = Some(r),
            Err(e) => {
                eprintln!("menu: this game cannot be found on the local network: {e}");
                s.unfound = e;
            }
        }
    }

    fn join(&mut self, code: &str) -> bool {
        if self.sess.is_some() || self.playing.is_some() {
            return false;
        }
        let code = code.trim();
        if let Err(e) = Invite::decode(code) {
            // refused on the spot, with the reason; nothing is sent
            self.fail = sentence(&e.text());
            eprintln!("menu: the code is refused: {}", self.fail);
            return false;
        }
        let mut a = self.base_args();
        a.join = Some(code.to_string());
        self.begin(a, false);
        true
    }

    /// Games on the local network are looked for while Select Connection is open and no session is.
    fn look(&mut self) {
        let want = self.looking && self.sess.is_none() && self.playing.is_none();
        if want && self.finder.is_none() {
            self.finder = Some(Finder::start());
        } else if !want && self.finder.is_some() {
            self.finder = None;
        }
    }

    /// The games of Select Connection's list.
    fn found(&self) -> Vec<crate::discover::Found> {
        self.finder.as_ref().map(|f| f.games()).unwrap_or_default()
    }

    /// A lobby command of the host, as its terminal would type it.
    fn send(&mut self, line: String) -> bool {
        match self.sess.as_ref().and_then(|s| s.tx.as_ref()) {
            Some(tx) => tx.send(line).is_ok(),
            None => false,
        }
    }

    /// Takes what the session's threads did since the last look.
    fn update(&mut self) {
        let Some(s) = self.sess.as_mut() else { return };
        if s.thread.as_ref().is_some_and(|t| t.is_finished()) {
            let r = s.thread.take().map(|t| t.join().unwrap_or_else(|_| Err("the lobby's thread failed".to_string())));
            match r {
                Some(Ok(Start::Connected(c))) => s.connected = Some(c),
                Some(Ok(Start::Failed(m))) | Some(Err(m)) => {
                    let left = s.cancel.load(std::sync::atomic::Ordering::SeqCst) || m.ends_with("left");
                    self.sess = None;
                    if left {
                        self.rest = PH_IDLE;
                    } else {
                        self.fail_now(&friendly(&m));
                    }
                    return;
                }
                None => {}
            }
        }
        let (rev, code, reply, public, symmetric, portmap, joined, seats, extra_lines) = {
            let mut pl = s.panel.lock().unwrap();
            if pl.rev == s.seen {
                return;
            }
            (pl.rev, pl.code.clone(), pl.reply.clone(), pl.public, pl.symmetric, pl.portmap, pl.joined, pl.seats.clone(), std::mem::take(&mut pl.lines))
        };
        s.seen = rev;
        let host = s.host;
        let mut said: Vec<String> = Vec::new();
        if host && !code.is_empty() && !s.told_code {
            s.told_code = true;
            // short lines, each whole in the message area, the code on a line of its own
            if self.clip.set(&code) {
                said.push("Invite code, on the clipboard (click to copy):".to_string());
            } else {
                said.push("Invite code (no clipboard: give it as shown):".to_string());
            }
            said.push(code.clone());
            // six lines in all, the number the message area shows at once
            let lan = s.responder.is_some() || !s.unfound.is_empty();
            if s.responder.is_some() {
                said.push("People on this network see this game in their list and can join it.".to_string());
            } else if !s.unfound.is_empty() {
                said.push(format!("Others here cannot see this game in their list (port {} busy): give them the code.", btm_net::discover::PORT));
            } else {
                said.push("Give it only to the people you invite: it holds your address.".to_string());
            }
            if lan {
                // on one network no router is in the way: only this machine's firewall
                said.push("Player cannot get in? Allow btm-playtest in this machine's firewall.".to_string());
            } else if portmap == 1 {
                said.push("Your router opened the port: the code is all a player needs.".to_string());
            } else if portmap == 2 {
                said.push("Your router did not open the port. A player who cannot join gets a reply code: paste it below.".to_string());
            } else if public {
                said.push("Player cannot get in? Allow btm-playtest in the firewall, or paste their reply code below.".to_string());
            } else {
                said.push("Player cannot get in? Allow btm-playtest in this machine's firewall.".to_string());
            }
            if symmetric {
                // the servers saw this machine at two addresses (section 5.3)
                said.push("This router maps per destination: players on the internet may not get through. Forward a port to this machine, or host on the local network.".to_string());
            }
        }
        if !host && joined && !s.told_joined {
            s.told_joined = true;
            said.push("You are in the game. The host starts the match.".to_string());
        }
        if !host && !reply.is_empty() && reply != s.told_reply {
            s.told_reply = reply.clone();
            self.clip.set(&reply);
        }
        // who joined and who left
        let now: Vec<(u8, String)> = seats.iter().filter(|x| x.taken).map(|x| (x.slot, x.name.clone())).collect();
        for (slot, name) in &now {
            if !self.seen_seats.iter().any(|(s2, n2)| s2 == slot && n2 == name) && !self.seen_seats.is_empty() {
                said.push(format!("{} joined.", shown(name)));
            }
        }
        for (slot, name) in &self.seen_seats {
            if !now.iter().any(|(s2, n2)| s2 == slot && n2 == name) {
                said.push(format!("{} left.", shown(name)));
            }
        }
        if !now.is_empty() {
            self.seen_seats = now;
        }
        for l in said.into_iter().chain(extra_lines) {
            self.line(&l);
        }
    }

    fn phase(&self) -> u8 {
        if self.playing.is_some() {
            return PH_MATCH;
        }
        match &self.sess {
            None => self.rest,
            Some(s) if s.connected.is_some() => PH_STARTING,
            Some(s) => {
                let pl = s.panel.lock().unwrap();
                let in_room = if s.host { !pl.code.is_empty() } else { pl.joined };
                if !in_room {
                    PH_BUSY
                } else if pl.fixed {
                    PH_STARTING
                } else {
                    PH_ROOM
                }
            }
        }
    }

    /// The match's notice, with a player's name where the session names a slot.
    fn notice(&self) -> String {
        let Some(p) = &self.playing else { return String::new() };
        let n = p.inner.lock().unwrap().notice().unwrap_or_default();
        named_notice(n, &p.names)
    }

    /// The servers asked when hosting over the internet: those the test knob names, or the public ones of section 5.3.
    fn servers(&self) -> Vec<String> {
        match std::env::var("BTM_NET_STUN") {
            Ok(v) if !v.trim().is_empty() => v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            _ => DEFAULT_STUN.iter().map(|x| x.to_string()).collect(),
        }
    }

    /// The notice before hosting over the internet (section 5.3), naming the servers that will be asked.
    fn net_notice(&self) -> String {
        let names: Vec<String> = self.servers().iter().map(|s| s.rsplit_once(':').map(|(h, _)| h).unwrap_or(s).to_string()).collect();
        let list = match names.len() {
            0 => String::new(),
            1 => names[0].clone(),
            n => format!("{} and {}", names[..n - 1].join(", "), names[n - 1]),
        };
        let (who, verb) = if names.len() == 1 { ("one public server", "is") } else { ("public servers", "are") };
        format!(
            "To host over the internet, {who} ({list}) {verb} asked what address this machine has from outside. They see this machine's public IP address and nothing else.\n\nOK asks them. Cancel asks nobody."
        )
    }

    /// The seat of lobby slot `slot` as the room has it now: whether a person has it, and its side, colour, team and computer flag.
    fn seat(&self, slot: u8) -> Option<(bool, (u8, u8, u8, bool))> {
        let s = self.sess.as_ref()?;
        let pl = s.panel.lock().unwrap();
        let x = pl.seats.iter().find(|x| x.slot == slot)?;
        Some((x.taken, seat_extra(&pl.extra, slot)))
    }

    /// The colours of the seats taken, by people or computer players, but for the seat of `slot`.
    fn colours_but(&self, slot: u8) -> Vec<u8> {
        let Some(s) = self.sess.as_ref() else { return Vec::new() };
        let pl = s.panel.lock().unwrap();
        pl.seats.iter().filter(|x| x.slot != slot).filter_map(|x| {
            let k = seat_extra(&pl.extra, x.slot);
            (x.taken || k.3).then_some(k.1)
        }).collect()
    }

    /// A change to a seat (its side, colour or team) from the room. A player changes its own seat; the host also a computer player's.
    /// The host's goes to its lobby as a command, a guest's to the host as a `Seat` (the host is the authority, and its next lobby
    /// message shows what it took).
    fn seat_change(&mut self, word: &str, slot: i32, v: i32) -> bool {
        let Ok(slot) = u8::try_from(slot) else { return false };
        let me = self.sess.as_ref().map(|s| s.panel.lock().unwrap().me).unwrap_or(255);
        let Some((_, (_, _, _, ai))) = self.seat(slot) else { return false };
        let host = self.role == 1;
        if !(slot == me || (host && ai)) {
            eprintln!("menu: the seat of slot {slot} is not this player's to change");
            return false;
        }
        let max = match word {
            "side" => 1,
            "color" => 9,
            _ => 4,
        };
        if !(0..=max).contains(&v) {
            return false;
        }
        if word == "color" && self.colours_but(slot).contains(&(v as u8)) {
            // the room asks only for a free colour; the host checks again, since another may have taken it meanwhile
            eprintln!("menu: colour {v} is another seat's");
        }
        if host {
            let val = if word == "side" { if v == 1 { "CORE".to_string() } else { "ARM".to_string() } } else { v.to_string() };
            self.send(format!("{word} {slot} {val}"))
        } else {
            self.send(format!("{word} {v}"))
        }
    }

    fn record(&mut self) -> Vec<u8> {
        let phase = self.phase();
        let (mut seats, mut map, mut extra, mut me, mut reply, mut code, mut public, mut fixed) = (Vec::new(), String::new(), Vec::new(), 255u8, String::new(), String::new(), false, false);
        if let Some(s) = &self.sess {
            let pl = s.panel.lock().unwrap();
            seats = pl.seats.clone();
            map = pl.map.clone();
            extra = pl.extra.clone();
            me = pl.me;
            reply = pl.reply.clone();
            code = pl.code.clone();
            public = pl.public;
            fixed = pl.fixed;
        }
        let host = self.role == 1;
        // the seats taken, by people and by computer players: a match needs two
        let taken = seats.iter().filter(|x| x.taken || seat_extra(&extra, x.slot).3).count();
        let mut flags = 0u8;
        if host && taken >= 2 && !fixed && self.sess.as_ref().is_some_and(|s| s.connected.is_none()) {
            flags |= 1;
        }
        // (flag 2, the hint of a reply code under the messages, is no longer set: the room's lines say what to do)
        let _ = public;
        if !self.name.is_empty() {
            flags |= 4;
        }
        let opt = |i: usize, d: u8| extra.get(i).copied().unwrap_or(d);
        let mut w: Vec<u8> = vec![VERSION, phase, self.role, me, 0, 0, 0, 0, flags, opt(0, 1), opt(1, 1), opt(2, 1), opt(3, 0), seats.len().min(10) as u8, self.lines.len().min(LINES) as u8, 0];
        let text = put_text;
        let notice = self.notice();
        text(&mut w, &self.name);
        text(&mut w, &code);
        text(&mut w, &reply);
        text(&mut w, &map);
        text(&mut w, &notice);
        text(&mut w, &self.fail);
        text(&mut w, &self.net_notice());
        for x in seats.iter().take(10) {
            let (side, color, team, ai) = seat_extra(&extra, x.slot);
            w.push(x.slot);
            w.push(if x.taken { SEAT_PERSON } else if ai { SEAT_COMPUTER } else { SEAT_OPEN });
            w.extend([side, color, team]);
            text(&mut w, if ai && !x.taken { "Computer" } else { &x.name });
        }
        for l in self.lines.iter().take(LINES) {
            text(&mut w, l);
        }
        // the games found on the local network, while Select Connection is open
        let found = self.found();
        w.push(found.len() as u8);
        for f in &found {
            w.extend_from_slice(&f.id.to_le_bytes());
            w.extend([f.game.taken, f.game.total]);
            text(&mut w, &f.game.name);
            text(&mut w, &f.game.map);
        }
        // the revision changes whenever the rest does
        let same = self.last.len() == w.len() && self.last[..4] == w[..4] && self.last[8..] == w[8..];
        if !same {
            self.rev = self.rev.wrapping_add(1);
            self.last = w.clone();
        }
        w[4..8].copy_from_slice(&self.rev.to_le_bytes());
        w
    }
}

/// The number of seats a person has in a record `State` gave (for a test's script to wait on); with `computer`, those of computer
/// players.
pub fn seats_of_kind(rec: &[u8], computer: bool) -> usize {
    if rec.len() < 16 || rec[0] != VERSION {
        return 0;
    }
    let n = rec[13] as usize;
    let mut p = 16;
    // the seven strings
    for _ in 0..7 {
        let Some(l) = rec.get(p) else { return 0 };
        p += 1 + *l as usize;
    }
    let want = if computer { SEAT_COMPUTER } else { SEAT_PERSON };
    let mut count = 0;
    for _ in 0..n {
        let (Some(t), Some(l)) = (rec.get(p + 1), rec.get(p + 5)) else { return count };
        count += (*t == want) as usize;
        p += 6 + *l as usize;
    }
    count
}

/// The number of games found on the local network in a record `State` gave (for a test's script to wait on).
pub fn found_games(rec: &[u8]) -> usize {
    if rec.len() < 16 || rec[0] != VERSION {
        return 0;
    }
    let (ns, nl) = (rec[13] as usize, rec[14] as usize);
    let mut p = 16;
    let skip = |p: &mut usize| -> Option<()> {
        *p += 1 + *rec.get(*p)? as usize;
        Some(())
    };
    for _ in 0..7 {
        if skip(&mut p).is_none() {
            return 0;
        }
    }
    for _ in 0..ns {
        p += 5;
        if skip(&mut p).is_none() {
            return 0;
        }
    }
    for _ in 0..nl {
        if skip(&mut p).is_none() {
            return 0;
        }
    }
    rec.get(p).copied().unwrap_or(0) as usize
}

/// The number of seats people have in a record `State` gave (for a test's script to wait on).
pub fn taken_seats(rec: &[u8]) -> usize {
    seats_of_kind(rec, false)
}

/// Whether a text typed as a name is an invite or reply code, or begins as one does ("BTM-", or "BTM" and code characters).
pub fn looks_like_code(t: &str) -> bool {
    let u = t.trim().to_uppercase();
    u.starts_with("BTM-") || u.starts_with("BTM ") || Invite::decode(&u).is_ok() || (u.starts_with("BTM") && u.len() >= 7 && u[3..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
}

/// A name as the room shows it.
fn shown(name: &str) -> String {
    if name.is_empty() {
        "A player".to_string()
    } else {
        name.to_string()
    }
}

/// A reason as a sentence: a capital first and a full stop.
fn sentence(t: &str) -> String {
    let mut c = t.chars();
    let mut s: String = match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    };
    if !s.ends_with('.') {
        s.push('.');
    }
    s
}

/// What failed, in the words of a player: the network side's reasons, and what to do about them.
pub fn friendly(why: &str) -> String {
    let w = why.trim_start_matches("netplay: ").trim_start_matches("lockstep: ").trim_start_matches("ended before tick 1: ");
    // the session's own count is for the log
    let w = w.strip_suffix(" datagrams refused").and_then(|r| r.rsplit_once("; ")).map_or(w, |(said, _)| said);
    let has = |s: &str| w.contains(s);
    if has("no answer from the host's address") {
        "The host does not answer. Check that the code is the one the host gave and that the host's game is still open. On one network, the host's firewall must let btm-playtest in on private networks.".to_string()
    } else if has("another build") {
        "The host's program is of another build. Both players need btm-playtest of the same build.".to_string()
    } else if has("game data differs") {
        "The host's game data differs from this machine's.".to_string()
    } else if has("has begun or is full") {
        "The game has begun or is full.".to_string()
    } else if has("removed this player") {
        "The host removed you from the game.".to_string()
    } else if has("the host closed the game") {
        "The host closed the game.".to_string()
    } else if has("stopped answering in the lobby") {
        "The host left the game, or the connection was lost.".to_string()
    } else if has("connection to host lost") || has("the host is gone") {
        "The connection to the host was lost.".to_string()
    } else if has("desync") {
        "The players' games stopped agreeing (a desync), so the match was stopped. The records are in the btm-net folder.".to_string()
    } else if has("no STUN server answered") {
        "No server answered, so this machine's address from outside is not known. UDP may be blocked here. On one network, host on the local network instead.".to_string()
    } else if has("maps per destination") {
        "This router maps per destination: players on the internet may not get through. Forward a port to this machine, or host on the local network.".to_string()
    } else if has("no network route") {
        "This machine has no network.".to_string()
    } else {
        sentence(w)
    }
}

impl NetLobby for MenuLobby {
    fn state(&mut self) -> Vec<u8> {
        self.update();
        self.look();
        self.record()
    }

    fn act(&mut self, kind: i32, a: i32, b: i32, text: &[u8]) -> bool {
        let t = String::from_utf8_lossy(text).trim().to_string();
        self.update();
        match kind {
            ACT_HOST_LAN => self.host(false),
            ACT_HOST_NET => self.host(true),
            ACT_JOIN => self.join(&t),
            ACT_CHECK_CODE => match Invite::decode(&t) {
                Ok(_) => true,
                Err(e) => {
                    self.fail = sentence(&e.text());
                    eprintln!("menu: the code is refused: {}", self.fail);
                    false
                }
            },
            ACT_DISCOVER => {
                self.looking = a != 0;
                self.look();
                true
            }
            ACT_JOIN_FOUND => {
                let code = self.found().into_iter().find(|f| f.id as i64 == a as i64).map(|f| f.game.code);
                match code {
                    Some(c) => {
                        eprintln!("menu: joining a game of the list");
                        self.join(&c)
                    }
                    None => {
                        self.fail = "That game is no longer on the network.".to_string();
                        eprintln!("menu: the game of the list is gone: {}", self.fail);
                        false
                    }
                }
            }
            ACT_NAME => {
                let n = join::clean_name(&t);
                let n = n.trim();
                if n.is_empty() {
                    self.fail = "Type a name first.".to_string();
                    return false;
                }
                if looks_like_code(n) {
                    self.fail = "This box is for your name, as the other players will see it. The invite code goes in the box that asks for the code.".to_string();
                    eprintln!("menu: a code in the name box is refused");
                    return false;
                }
                self.name = n.to_string();
                let _ = std::fs::create_dir_all(&self.out);
                let _ = std::fs::write(name_file(&self.out), format!("{n}\n"));
                true
            }
            ACT_MAP => self.send(format!("map {t}")),
            ACT_OPTION => {
                let line = match (a, b) {
                    (1, v) => format!("option commander_death {}", (v != 0) as u8),
                    (2, v) => format!("option start_positions {}", if v != 0 { "fixed" } else { "random" }),
                    (3, v) => format!("option mapping {}", (v != 0) as u8),
                    (4, v) => format!("option los {}", v.clamp(0, 2)),
                    _ => return false,
                };
                self.send(line)
            }
            ACT_SIDE => self.seat_change("side", a, b),
            ACT_COLOR => self.seat_change("color", a, b),
            ACT_TEAM => self.seat_change("team", a, b),
            // the host puts a computer player in an open seat (b 1), or takes it out (b 0)
            ACT_COMPUTER if self.role == 1 => self.send(format!("{} {}", if b != 0 { "computer" } else { "open" }, a.clamp(0, 9))),
            ACT_KICK => self.send(format!("kick {}", a.clamp(0, 9))),
            ACT_START => self.send("start".to_string()),
            ACT_REPLY => {
                // only a code goes to the lobby: a word there could be one of its commands
                if t.to_uppercase().starts_with("BTM") {
                    self.send(t)
                } else {
                    self.line("Only a player's reply code can be pasted there.");
                    true
                }
            }
            ACT_LEAVE => {
                if let Some(s) = self.sess.take() {
                    eprintln!("menu: left the session");
                    s.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                    // a match already fixed and joined is left as a match is: the hook says goodbye when it is dropped
                    drop(s.connected);
                }
                self.rest = PH_IDLE;
                self.role = 0;
                true
            }
            ACT_SCORE_DONE => {
                self.score_left = true;
                true
            }
            ACT_ACK => {
                self.rest = PH_IDLE;
                self.fail.clear();
                self.lines.clear();
                self.role = 0;
                true
            }
            ACT_COPY => {
                let code = self.sess.as_ref().map(|s| s.panel.lock().unwrap().code.clone()).unwrap_or_default();
                if !code.is_empty() && self.clip.set(&code) {
                    // the code again at the foot of the lines, where it is seen whatever came after it
                    self.line("The invite code is on the clipboard again:");
                    self.line(&code);
                }
                true
            }
            _ => false,
        }
    }

    fn clipboard_get(&mut self) -> Option<String> {
        self.clip.get()
    }

    fn clipboard_set(&mut self, text: &str) -> bool {
        self.clip.set(text)
    }

    fn take_match(&mut self) -> Option<NetStart> {
        self.update();
        let c = self.sess.as_mut()?.connected.take()?;
        self.sess = None;
        let c = *c;
        let names = names_of(&c.shared);
        self.playing = Some(Playing { inner: c.hook.inner.clone(), net: Some(c.net), names });
        Some(NetStart { scenario: format!("{}local_player {}\n", c.shared, c.slot), hash_every: c.hash_every, dump_dir: Some(self.out.clone()), hook: Box::new(c.hook) })
    }

    fn match_over(&mut self, why: &str, failed: bool) {
        if let Some(p) = self.playing.take() {
            if let Some(h) = p.net {
                let _ = h.join();
            }
        }
        crate::write_reason(&self.out, &format!("lockstep: {why}"));
        if failed {
            self.fail_now(&friendly(why));
        } else {
            self.rest = PH_OVER;
        }
    }

    fn left_score(&mut self) -> bool {
        self.score_left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_with_no_menus_gives_only_its_notice() {
        let names = names_of("ticks 9\nplayer0.name Alice\nplayer1.side CORE\nplayer1.name  Bob \n");
        assert_eq!(names, vec![(0, "Alice".to_string()), (1, "Bob".to_string())]);
        assert_eq!(named_notice("waiting for slot 1".into(), &names), "waiting for Bob");
        assert_eq!(named_notice("waiting for slot 5".into(), &names), "waiting for slot 5");
        let t = named_notice("paused by a player".into(), &names);
        let r = notice_record(&t);
        assert_eq!(r[..2], [VERSION, PH_MATCH]);
        // the fifth string is the notice, the others are empty, and there are no seats, lines or games
        assert_eq!(r[16..], [&[0, 0, 0, 0, t.len() as u8], t.as_bytes(), &[0, 0, 0]].concat());
        assert_eq!((taken_seats(&r), found_games(&r)), (0, 0));
        // the backend follows the loop's notice
        let n = Arc::new(Mutex::new("waiting for slot 0".to_string()));
        let mut m = MatchNotice::new("player0.name Alice\n", n.clone());
        assert_eq!(m.state(), notice_record("waiting for Alice"));
        n.lock().unwrap().clear();
        assert_eq!(m.state()[16..], [0; 8]);
    }

    #[test]
    fn a_code_is_not_a_name() {
        for t in ["BTM-8ZR0-000G-0281-081G-81EM", "btm-8zr0", "BTM-21FC-AR0V-E3PX-T", "BTM 8ZR0", "BTM8ZR0000G", "8ZR0-000G-0281-081G-81EM"] {
            assert!(looks_like_code(t), "{t}");
        }
        for t in ["Bob", "Btm", "BTMfan", "Alice (you)", "BT-M"] {
            assert!(!looks_like_code(t), "{t}");
        }
    }

    #[test]
    fn a_player_is_not_told_of_datagrams() {
        assert_eq!(friendly("the host ended the match; 0 datagrams refused"), "The host ended the match.");
        assert_eq!(friendly("lockstep: this machine is too far behind the host; 12 datagrams refused"), "This machine is too far behind the host.");
        assert_eq!(friendly("one thing; another"), "One thing; another.");
    }
}
