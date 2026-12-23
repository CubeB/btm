//! Lockstep for a multiplayer match (docs/multiplayer-implementation.md, sections 3.1, 4.3, 4.8 and 6): the commands, the hook the tick loop
//! asks, validation and delivery, the record of a match, and the two hooks that need no network.
use super::host::*;
use super::iface_cmds::{REF_OFFSET, REF_STRIDE};
use super::layout_gen as L;
use super::lockstep::sync_hash;
use super::machine::*;
use super::routes::{self, kind as K, Module};
use super::unit_refs_gen::UNIT_REF_FIELDS;
use crate::wasm::AsContextMut;

/// What a player does, as it travels: the payload of a `Send` exactly as the presentation module wrote it (unit refs included), or one
/// of the three things that are not a payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cmd {
    Send(Vec<u8>),
    Pause,
    Speed(u8),
    Leave,
}

/// A command and the player it is of. The slot is set by whoever sequences the match, never taken from the player's own word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub slot: u8,
    pub cmd: Cmd,
}

pub enum Gate {
    /// the commands every peer delivers before the tick asked about, in this order
    Ready(Vec<Command>),
    /// they are not known yet
    Wait,
    /// the match is over for this peer
    Ended(String),
}

/// The hook of a multiplayer match: the tick loop hands it the local player's commands and asks it for each tick's agreed commands.
pub trait Lockstep {
    /// A command the local player gave. `slot` is the local slot; an implementation that speaks to other machines sends its own.
    fn submit(&mut self, cmd: Command);
    /// How many more commands `submit` takes now.
    fn room(&self) -> usize {
        usize::MAX
    }
    fn gate(&mut self, next_tick: u32) -> Gate;
    /// The sync hash after `tick`.
    fn hash(&mut self, tick: u32, sync: u64);
    /// Whether the hook needs the sync hash after `tick` even when the interval gives none there.
    fn needs_hash(&self, _tick: u32) -> bool {
        false
    }
    fn status(&self) -> String {
        String::new()
    }
    /// The tick the peers' sync hashes first differ at, once that is known.
    fn desync(&mut self) -> Option<u32> {
        None
    }
    /// Whether `why`, the reason of a `Gate::Ended`, is only that the host is gone (it left, or its connection is lost). A match that
    /// was decided by then keeps its result; any other reason leaves this machine's state in doubt, and gives none.
    fn host_gone(&self, _why: &str) -> bool {
        false
    }
    /// A short line for the player about the session's state ("paused by a player", "waiting for the host"), or None when there is
    /// nothing to say. The windowed loop shows it.
    fn notice(&mut self) -> Option<String> {
        None
    }
}

/// A hook another program made, for the next headless match of this process (`btm-netplay` makes one that speaks to the network).
static INSTALLED: std::sync::Mutex<Option<(Box<dyn Lockstep + Send>, HeadlessOpts)>> = std::sync::Mutex::new(None);

pub fn install(hook: Box<dyn Lockstep + Send>, opts: HeadlessOpts) {
    *INSTALLED.lock().unwrap() = Some((hook, opts));
}

pub fn installed() -> bool {
    INSTALLED.lock().unwrap().is_some()
}

pub fn take_installed() -> Option<(Box<dyn Lockstep + Send>, HeadlessOpts)> {
    INSTALLED.lock().unwrap().take()
}

impl Cmd {
    /// The wire form: a kind byte, and for a `Send` the payload's length in a byte and the payload.
    pub fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Cmd::Send(p) => {
                out.push(0);
                out.push(p.len() as u8);
                out.extend_from_slice(p);
            }
            Cmd::Pause => out.push(1),
            Cmd::Speed(v) => {
                out.push(2);
                out.push(*v);
            }
            Cmd::Leave => out.push(3),
        }
    }

    /// Reads one command from the front of `b`: the command and the bytes it took. None for anything that is not one.
    pub fn decode(b: &[u8]) -> Option<(Cmd, usize)> {
        match *b.first()? {
            0 => {
                let n = *b.get(1)? as usize;
                // a payload is at least its kind, and the largest is a group order
                if !(4..=112).contains(&n) {
                    return None;
                }
                let p = b.get(2..2 + n)?;
                Some((Cmd::Send(p.to_vec()), 2 + n))
            }
            1 => Some((Cmd::Pause, 1)),
            2 => Some((Cmd::Speed(*b.get(1)?), 2)),
            3 => Some((Cmd::Leave, 1)),
            _ => None,
        }
    }
}

/// The 13 kinds the presentation module sends (`presentation/src/send.rs`).
pub const SEND_KINDS: [u32; 13] = [
    K::AI_SET_SQUAD,
    K::LOS_RADAR_SHARE_MAP,
    K::ORDERS_CANCEL,
    K::ORDERS_QUEUE_BUILD,
    K::ORDERS_GROUP_COMMAND,
    K::ORDERS_GROUP_BUILD,
    K::PLAYERS_GIVE_UNIT,
    K::PLAYERS_TRANSFER,
    K::PLAYERS_SET_STORE,
    K::PLAYERS_LEAVE_GAME,
    K::PLAYERS_COMPACT_RANKS,
    K::PLAYERS_SET_WATCHING,
    K::UNITS_FORGET_ATTACKER,
];

/// What validation reads of the state: the unit table's size, and each player's range of it.
#[derive(Clone, Debug, Default)]
pub struct Seats {
    pub pool: u32,
    /// the first and the last unit slot of each player, both included; None for a player with no range
    pub range: [Option<(u32, u32)>; 10],
    pub plays: [bool; 10],
}

pub fn seats(h: &Host) -> Seats {
    let units = h.g32(L::Game::units);
    let mut s = Seats { pool: h.g16(L::Game::poolCount) as u32, ..Default::default() };
    for p in 0..10usize {
        let a = h.game + L::Game::players + L::Player::SIZE * p as u32;
        let (b, e) = (h.mem.r32(a + L::Player::unitsBegin), h.mem.r32(a + L::Player::unitsEnd));
        if b != 0 && b >= units && e >= b {
            s.range[p] = Some(((b - units) / L::Unit::SIZE, (e - units) / L::Unit::SIZE));
        }
        s.plays[p] = h.mem.r32(a + L::Player::active) != 0 && h.mem.r8(a + L::Player::type_) != 0;
    }
    s
}

fn word(p: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]])
}

/// The unit slot a ref names (`3315584 + 280 * id`), when it names one of the table.
fn ref_slot(s: &Seats, v: u32) -> Option<u32> {
    let d = v.checked_sub(REF_OFFSET)?;
    (d % REF_STRIDE == 0 && d / REF_STRIDE < s.pool).then_some(d / REF_STRIDE)
}

fn own_unit(s: &Seats, slot: u8, v: u32) -> bool {
    match (ref_slot(s, v), s.range[slot as usize]) {
        (Some(k), Some((a, b))) => k >= a && k <= b,
        _ => false,
    }
}

/// Whether player `slot` may give the payload `p`. A pure function of the payload, the slot and the state, run by every peer before
/// delivery, so that the answer is the same everywhere and a command one peer would refuse is skipped by all.
pub fn validate(s: &Seats, slot: u8, p: &[u8]) -> Result<(), &'static str> {
    if slot >= 10 || !s.plays[slot as usize] {
        return Err("the player does not play");
    }
    if p.len() < 4 {
        return Err("no kind");
    }
    let kind = word(p, 0);
    if !SEND_KINDS.contains(&kind) {
        return Err("not a kind a player sends");
    }
    if routes::payload_size(kind) != Some(p.len()) {
        return Err("the size is not the kind's");
    }
    let me = slot as u32;
    let other = |v: u32| v < 10 && s.plays[v as usize];
    match kind {
        K::ORDERS_GROUP_COMMAND | K::ORDERS_GROUP_BUILD => {
            let Some((first, last)) = s.range[slot as usize] else { return Err("the player has no units") };
            // the set holds 512 units, so an order for more comes in parts: each starts a whole number of sets after the player's first
            let from = ref_slot(s, word(p, 4)).filter(|u| *u >= first && *u <= last && (u - first) % 512 == 0);
            let Some(from) = from else { return Err("the first unit does not start a set of the player's") };
            let t = word(p, 20);
            if t != 0 && ref_slot(s, t).is_none() {
                return Err("the target is no unit");
            }
            // the unit set is relative to the first unit: a bit past the player's range would name another player's unit
            let n = last - from + 1;
            for i in 0..512u32 {
                if p[48 + (i / 8) as usize] & (1 << (i % 8)) != 0 && i >= n {
                    return Err("the unit set leaves the player's range");
                }
            }
            Ok(())
        }
        K::ORDERS_CANCEL | K::AI_SET_SQUAD | K::UNITS_FORGET_ATTACKER => own_unit(s, slot, word(p, 4)).then_some(()).ok_or("the unit is not the player's"),
        K::ORDERS_QUEUE_BUILD => {
            if !own_unit(s, slot, word(p, 4)) {
                return Err("the unit is not the player's");
            }
            if !(-1000..=1000).contains(&(word(p, 8) as i32)) {
                return Err("the count is out of range");
            }
            p[12..44].contains(&0).then_some(()).ok_or("the name has no end")
        }
        K::LOS_RADAR_SHARE_MAP => (word(p, 4) == me && other(word(p, 8))).then_some(()).ok_or("not from the player to a player"),
        K::PLAYERS_TRANSFER => {
            if word(p, 4) != 0 || word(p, 8) != me || !other(word(p, 12)) {
                return Err("not from the player to a player");
            }
            if word(p, 16) > 1 {
                return Err("no such resource");
            }
            let a = f32::from_bits(word(p, 20));
            (a.is_finite() && a >= 0.0).then_some(()).ok_or("the amount is not a finite positive number")
        }
        K::PLAYERS_GIVE_UNIT => (own_unit(s, slot, word(p, 4)) && other(word(p, 8))).then_some(()).ok_or("not the player's unit to a player"),
        K::PLAYERS_SET_WATCHING => (word(p, 4) == 0 && word(p, 8) == me && word(p, 12) <= 1).then_some(()).ok_or("not the player's own flag"),
        K::PLAYERS_COMPACT_RANKS => (word(p, 4) == 0).then_some(()).ok_or("a unit where none belongs"),
        // sets a store to any amount: the interface sends it for a debug key only
        K::PLAYERS_SET_STORE => Err("a store may not be set in a match between people"),
        // ends the match of the machine that applies it: the peer that gives it sends `Leave` in its place
        K::PLAYERS_LEAVE_GAME => Err("leaving is not a payload"),
        _ => Err("not a kind a player sends"),
    }
}

/// Delivers one agreed command, between two ticks. A `Send` that does not pass `validate` is skipped; the result says whether the
/// command was applied. The issuer is the viewed and the local player while its payload is delivered (viewer.rs).
pub fn apply<C: AsContextMut<Data = Host>>(c: &mut C, cmd: &Command) -> Result<bool, crate::wasm::Error> {
    match &cmd.cmd {
        Cmd::Send(p) => {
            if validate(&seats(host(c)), cmd.slot, p).is_err() {
                return Ok(false);
            }
            super::viewer::as_player(c, cmd.slot, |c| super::iface_cmds::deliver(c, p))?;
            Ok(true)
        }
        Cmd::Leave => {
            if cmd.slot >= 10 {
                return Ok(false);
            }
            // the player's units are destroyed, so that the ordinary rules of a player with no units follow on every peer
            let ev = super::cmds::Ev::new(K::PLAYERS_KILL_UNITS).u("player", cmd.slot as u32);
            super::viewer::as_player(c, super::viewer::NOBODY, |c| publish(c, Module::Engine, &ev.b))?;
            Ok(true)
        }
        Cmd::Speed(v) => {
            if !(1..=20).contains(v) {
                return Ok(false);
            }
            let h = host(c);
            h.mem.w16(h.game + L::Game::gameSpeed, *v as u16);
            h.mem.w16(h.game + L::Game::effectiveGameSpeed, *v as u16);
            Ok(true)
        }
        // the pause is a state of the session, not of the match: the loop that owns the clock acts on it
        Cmd::Pause => Ok(true),
    }
}

/// A scripted event (unit fields as block offsets, as `cmds` builds them) as the payload a presentation module would send: its unit
/// fields become refs.
pub fn payload_of_event(h: &Host, ev: &[u8]) -> Vec<u8> {
    let mut b = ev.to_vec();
    if b.len() < 4 {
        return b;
    }
    let kind = word(&b, 0);
    let units = h.g32(L::Game::units);
    for (k, off) in UNIT_REF_FIELDS {
        if *k == kind && off + 4 <= b.len() {
            let v = word(&b, *off);
            if v != 0 {
                b[*off..off + 4].copy_from_slice(&v.wrapping_sub(units).wrapping_add(REF_OFFSET).to_le_bytes());
            }
        }
    }
    b
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The record of a match (section 4.8) and the two hooks that need no network

/// The record of a match, as a file of lines: the configuration, then each tick's commands as they were delivered and the sync hashes
/// the peer computed, written as the match goes so that a crash leaves a usable part.
///
/// ```text
/// btmrec 1
/// slot 0                 the peer's own slot
/// delay 2
/// hash_every 30
/// scenario <hex>         the scenario text, without its local_player line
/// c <tick> <slot> <hex>  a command delivered before <tick>, in order; the hex is its wire form
/// h <tick> <hex>         the sync hash after <tick>
/// end <tick>             the last tick played; a record cut off by a crash has no such line, and ends at the last tick it names
/// ```
pub struct Record {
    pub slot: u8,
    pub delay: u32,
    pub hash_every: u32,
    pub scenario: String,
    pub commands: std::collections::BTreeMap<u32, Vec<Command>>,
    pub hashes: std::collections::BTreeMap<u32, u64>,
    pub end: u32,
    /// The mod lines of a version 2 record (`specs/mods.md`, section 4.8).
    #[cfg(feature = "mods")]
    pub mods: Option<RecordMods>,
}

/// A version 2 record's `mod_set` (the canonical encoding), `game_data` and `client_mod` lines.
#[cfg(feature = "mods")]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordMods {
    pub mod_set: Vec<u8>,
    pub game_data: [u8; 32],
    pub client_mods: Vec<(u8, [u8; 32])>,
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

/// The scenario text two peers must agree on: without the line that says which player is local.
pub fn shared_scenario(text: &str) -> String {
    text.lines().filter(|l| l.split_whitespace().next() != Some("local_player")).map(|l| format!("{}\n", l.trim_end())).collect()
}

pub struct RecordWriter {
    f: std::io::BufWriter<std::fs::File>,
}

impl RecordWriter {
    pub fn create(path: &str, slot: u8, delay: u32, hash_every: u32, scenario: &str) -> Result<RecordWriter, String> {
        use std::io::Write;
        let f = std::fs::File::create(path).map_err(|e| format!("lockstep: cannot write {path}: {e}"))?;
        let mut f = std::io::BufWriter::new(f);
        #[cfg(feature = "mods")]
        if let Some(lines) = crate::mods::session::record_lines(slot)? {
            write!(f, "btmrec 2\nslot {slot}\ndelay {delay}\nhash_every {hash_every}\nscenario {}\n{lines}", hex(scenario.as_bytes())).map_err(|e| e.to_string())?;
            return Ok(RecordWriter { f });
        }
        write!(f, "btmrec 1\nslot {slot}\ndelay {delay}\nhash_every {hash_every}\nscenario {}\n", hex(scenario.as_bytes())).map_err(|e| e.to_string())?;
        Ok(RecordWriter { f })
    }
    fn line(&mut self, s: String) {
        use std::io::Write;
        let _ = self.f.write_all(s.as_bytes());
        let _ = self.f.flush();
    }
    pub fn commands(&mut self, tick: u32, cmds: &[Command]) {
        for c in cmds {
            let mut w = Vec::new();
            c.cmd.encode(&mut w);
            self.line(format!("c {tick} {} {}\n", c.slot, hex(&w)));
        }
    }
    pub fn hash(&mut self, tick: u32, sync: u64) {
        self.line(format!("h {tick} {sync:016x}\n"));
    }
    pub fn end(&mut self, tick: u32) {
        self.line(format!("end {tick}\n"));
    }
}

pub fn read_record(path: &str) -> Result<Record, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("lockstep: cannot read {path}: {e}"))?;
    parse_record(&text)
}

pub fn parse_record(text: &str) -> Result<Record, String> {
    let mut r = Record {
        slot: 0,
        delay: 0,
        hash_every: 30,
        scenario: String::new(),
        commands: Default::default(),
        hashes: Default::default(),
        end: 0,
        #[cfg(feature = "mods")]
        mods: None,
    };
    let mut end = None;
    let mut lines = text.lines();
    let first = lines.next();
    #[cfg(feature = "mods")]
    if first == Some("btmrec 2") {
        r.mods = Some(RecordMods::default());
    }
    #[cfg(feature = "mods")]
    let first = if r.mods.is_some() { Some("btmrec 1") } else { first };
    if first != Some("btmrec 1") {
        return Err("lockstep: not a record of version 1".to_string());
    }
    for (i, l) in lines.enumerate() {
        let bad = || format!("lockstep: record line {}: {l}", i + 2);
        let w: Vec<&str> = l.split_whitespace().collect();
        let num = |k: usize| w.get(k).and_then(|s| s.parse::<u32>().ok());
        #[cfg(feature = "mods")]
        if let Some(m) = r.mods.as_mut() {
            let digest = |k: usize| w.get(k).and_then(|s| crate::mods::unhex32(s));
            match w.first().copied() {
                Some("mod_set") => {
                    m.mod_set = w.get(1).and_then(|s| unhex(s)).ok_or_else(bad)?;
                    continue;
                }
                Some("game_data") => {
                    m.game_data = digest(1).ok_or_else(bad)?;
                    continue;
                }
                Some("client_mod") => {
                    m.client_mods.push((num(1).filter(|p| *p < 10).ok_or_else(bad)? as u8, digest(2).ok_or_else(bad)?));
                    continue;
                }
                _ => {}
            }
        }
        match w.first().copied() {
            Some("slot") => r.slot = num(1).filter(|v| *v < 10).ok_or_else(bad)? as u8,
            Some("delay") => r.delay = num(1).ok_or_else(bad)?,
            Some("hash_every") => r.hash_every = num(1).filter(|v| *v > 0).ok_or_else(bad)?,
            Some("scenario") => r.scenario = w.get(1).and_then(|s| unhex(s)).and_then(|b| String::from_utf8(b).ok()).ok_or_else(bad)?,
            Some("c") => {
                let (tick, slot) = (num(1).ok_or_else(bad)?, num(2).filter(|v| *v < 10).ok_or_else(bad)?);
                let b = w.get(3).and_then(|s| unhex(s)).ok_or_else(bad)?;
                let (cmd, n) = Cmd::decode(&b).ok_or_else(bad)?;
                if n != b.len() {
                    return Err(bad());
                }
                r.commands.entry(tick).or_default().push(Command { slot: slot as u8, cmd });
            }
            Some("h") => {
                let v = w.get(2).and_then(|s| u64::from_str_radix(s, 16).ok()).ok_or_else(bad)?;
                r.hashes.insert(num(1).ok_or_else(bad)?, v);
            }
            Some("end") => end = Some(num(1).ok_or_else(bad)?),
            None => {}
            _ => return Err(bad()),
        }
    }
    let last = |k: Option<&u32>| k.copied().unwrap_or(0);
    r.end = end.unwrap_or_else(|| last(r.commands.keys().next_back()).max(last(r.hashes.keys().next_back())));
    #[cfg(feature = "mods")]
    if r.mods.as_ref().is_some_and(|m| m.mod_set.is_empty()) {
        return Err("lockstep: a record of version 2 has no mod_set line".to_string());
    }
    Ok(r)
}

/// The hook with no other machine: a command given before tick *n* is delivered before tick *n* + `delay`, in the order of slots and
/// then of giving, as a host would sequence it. It writes the record.
pub struct Local {
    pub delay: u32,
    now: u32,
    pending: std::collections::BTreeMap<u32, Vec<Command>>,
    pub record: Option<RecordWriter>,
}

impl Local {
    pub fn new(delay: u32, record: Option<RecordWriter>) -> Local {
        Local { delay, now: 0, pending: Default::default(), record }
    }
}

impl Lockstep for Local {
    fn submit(&mut self, cmd: Command) {
        self.pending.entry(self.now + 1 + self.delay).or_default().push(cmd);
    }
    fn gate(&mut self, next_tick: u32) -> Gate {
        self.now = next_tick;
        let mut v = self.pending.remove(&next_tick).unwrap_or_default();
        // stable: each player's own order is kept
        v.sort_by_key(|c| c.slot);
        if let Some(r) = self.record.as_mut() {
            r.commands(next_tick, &v);
        }
        Gate::Ready(v)
    }
    fn hash(&mut self, tick: u32, sync: u64) {
        if let Some(r) = self.record.as_mut() {
            r.hash(tick, sync);
        }
    }
}

/// Why a replay ends when it has played all of its record.
pub const RECORD_ENDS: &str = "the record ends";

/// The hook that plays a record: it gives each tick the record's commands and compares each sync hash with the record's.
pub struct Replay {
    pub rec: Record,
    /// the first tick whose hash is not the record's, with the record's hash and this run's
    pub differs: Option<(u32, u64, u64)>,
    pub compared: u32,
}

impl Replay {
    pub fn new(rec: Record) -> Replay {
        Replay { rec, differs: None, compared: 0 }
    }
}

impl Lockstep for Replay {
    fn submit(&mut self, _cmd: Command) {}
    /// The tick a match was decided at has a hash in the record, whatever the interval.
    fn needs_hash(&self, tick: u32) -> bool {
        self.rec.hashes.contains_key(&tick)
    }
    fn gate(&mut self, next_tick: u32) -> Gate {
        if next_tick > self.rec.end {
            return Gate::Ended(RECORD_ENDS.to_string());
        }
        Gate::Ready(self.rec.commands.get(&next_tick).cloned().unwrap_or_default())
    }
    fn hash(&mut self, tick: u32, sync: u64) {
        if let Some(want) = self.rec.hashes.get(&tick) {
            self.compared += 1;
            if *want != sync && self.differs.is_none() {
                self.differs = Some((tick, *want, sync));
            }
        }
    }
    /// A record that stops during the wait for the end is of a match whose host went then.
    fn host_gone(&self, _why: &str) -> bool {
        true
    }
    fn status(&self) -> String {
        match self.differs {
            Some((t, want, got)) => format!("desync at tick {t}: the record has {want:016x}, this run {got:016x}"),
            None => format!("{} sync hashes equal to the record's", self.compared),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// A headless match under a hook

/// Whose scripted `order` lines this peer gives as commands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Originate {
    /// every player's: one process stands for all the players
    All,
    /// the local player's: the others' arrive through the hook
    Own,
    /// nobody's: the hook has them all (a replay)
    Nobody,
}

pub struct HeadlessOpts {
    pub originate: Originate,
    pub hash_every: u32,
    /// debug: after this tick one byte of the state is changed, to see the desync found
    pub poke: Option<u32>,
    /// where a desync's dump is written; None writes none
    pub dump_dir: Option<String>,
    /// the match stops when it ends (`Ending`), on every peer at the same tick
    pub end_when_over: bool,
}

/// Who is still in a match, read from the state every peer shares. The players module decides a defeat and the end of a match for the
/// local player only, and in a match between people nobody is local while a tick runs (viewer.rs), so the lockstep layer decides
/// both, by the rule the module has for a skirmish (players.md, "Checks", game type 2): a player is out when it has no unit left
/// after having had one, and the match is over when no two players still in are enemies. A commander's death takes its player's
/// units with it when the match's option says so; that is the units module's, and it shows here as a player with no unit.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub plays: [bool; 10],
    pub out: [bool; 10],
    pub over: bool,
}

impl Standing {
    /// The slots still in.
    pub fn remaining(&self) -> Vec<u8> {
        (0..10u8).filter(|p| self.plays[*p as usize] && !self.out[*p as usize]).collect()
    }
}

/// `count` and `created` are each player's `unitCount` and `unitsCreated`; `allied[a][b]` is whether *a* holds *b* an ally.
pub fn standing_of(plays: [bool; 10], count: [u32; 10], created: [u32; 10], allied: &[[bool; 10]; 10]) -> Standing {
    let mut s = Standing { plays, ..Default::default() };
    for p in 0..10 {
        s.out[p] = plays[p] && count[p] == 0 && created[p] != 0;
    }
    let left = s.remaining();
    let enemies = left.iter().any(|a| left.iter().any(|b| a != b && !(allied[*a as usize][*b as usize] && allied[*b as usize][*a as usize])));
    // a match nobody has begun (no unit made yet) is not over
    let begun = (0..10).any(|p| plays[p] && created[p] != 0);
    s.over = begun && !enemies;
    s
}

pub fn standing(h: &Host) -> Standing {
    let (mut plays, mut count, mut created, mut allied) = ([false; 10], [0u32; 10], [0u32; 10], [[false; 10]; 10]);
    for p in 0..10usize {
        let a = h.game + L::Game::players + L::Player::SIZE * p as u32;
        plays[p] = h.mem.r32(a + L::Player::active) != 0 && (1..=3).contains(&h.mem.r8(a + L::Player::type_));
        count[p] = h.mem.r16(a + L::Player::unitCount) as u32;
        created[p] = h.mem.r32(a + L::Player::unitsCreated);
        for q in 0..10usize {
            allied[p][q] = h.mem.r8(a + L::Player::allied + q as u32) != 0;
        }
    }
    standing_of(plays, count, created, &allied)
}

/// The wait between the tick a match is decided at and the one it ends at. The players module does not end a match at once: every 30
/// ticks it checks, and the checks that find the match decided count its countdown down (players.md, "Advance the countdown" and
/// `UpdatePlayerBody`). It does so for the local player only, so the lockstep layer counts for everyone, from the shared standing and
/// at the ticks the module checks at: every player's clock starts at tick 0, so tick 1 and every multiple of 30.
pub struct Ending {
    /// below 0: not running
    countdown: i32,
    stand: Standing,
    /// the scenario's last tick
    last: u32,
}

impl Ending {
    /// `last`: the scenario's last tick. No tick comes after it, so a match decided by then ends there, whatever is left to count.
    pub fn new(last: u32) -> Ending {
        Ending { countdown: -1, stand: Standing::default(), last }
    }

    /// Takes the standing after tick `n`; whether the match ends at that tick.
    pub fn after_tick(&mut self, n: u32, stand: Standing) -> bool {
        self.stand = stand;
        if self.stand.over && n >= self.last {
            return true;
        }
        // a check that finds the match open again leaves the countdown as it is, as the module's does
        if !self.stand.over || (n != 1 && n % 30 != 0) {
            return false;
        }
        self.countdown = if self.countdown < 0 { 4 } else { self.countdown - 1 };
        self.countdown < 0
    }

    /// The standing after the last tick.
    pub fn standing(&self) -> &Standing {
        &self.stand
    }

    /// Whether the match is decided and only waits for its end. A session whose host goes then (`Lockstep::host_gone`) keeps the
    /// result: a loser who leaves during the wait does not take the win away.
    pub fn waiting(&self) -> bool {
        self.stand.over
    }
}

/// The dump of a desync (section 4.7), in `<dir>/desync-<tick>-slot<p>/`: the hash of each section of the state under the viewer mask,
/// the state block, and the tick the dump is of (the peer's current tick, which is later than the tick named). Two peers' section
/// lists show which section differs. The name is made of the tick and the slot alone.
pub fn dump_desync<C: AsContextMut<Data = Host>>(c: &mut C, dir: &str, named: u32, slot: u8, now: u32) {
    let d = format!("{dir}/desync-{named}-slot{slot}");
    let _ = std::fs::create_dir_all(&d);
    let secs: String = super::lockstep::sync_sections(c).iter().map(|(n, v)| format!("{n} {v:016x}
")).collect();
    let _ = std::fs::write(format!("{d}/sections.txt"), secs);
    let h = host(c);
    let _ = std::fs::write(format!("{d}/state.bin"), h.mem.read(0, h.block_extent() as usize));
    let _ = std::fs::write(format!("{d}/tick.txt"), format!("named {named}
dumped_after {now}
slot {slot}
"));
}

/// Plays a loaded match with no presentation module under a hook: the loop of a test-mode run (engine-play.md 4.4), with the scripted
/// orders given to the hook as commands and each tick's agreed commands delivered before it. `spawn` and `console` lines are the
/// scenario's fixtures and are applied on every peer at their tick. Returns the message of the run's end, the last tick played and
/// the trace.
/// `CORE_TICK_TIMES=FILE` (measurement aid): one line `<tick> <logic ns> <end-of-tick ns> <sync hash ns>` for each tick of a
/// headless lockstep match, the trace's state hash left out.
fn tick_times() -> Option<std::io::BufWriter<std::fs::File>> {
    let path = std::env::var_os("CORE_TICK_TIMES")?;
    std::fs::File::create(path).ok().map(std::io::BufWriter::new)
}

pub fn play_headless<C: AsContextMut<Data = Host>>(
    c: &mut C,
    sc: &super::scenario::Scenario,
    game_type: u32,
    digest: &mut super::events_digest::Digest,
    ls: &mut dyn Lockstep,
    opts: &HeadlessOpts,
) -> Result<(String, u32, String), String> {
    use super::{cmds, tick, viewer};
    let seat = sc.local_player.unwrap_or(0).min(9) as u8;
    viewer::enable(seat, viewer::NOBODY, viewer::NOBODY);
    let mut trace = String::new();
    let mut msg = String::new();
    let mut last = 0;
    let mut was_out = [false; 10];
    let mut ending = Ending::new(sc.ticks);
    let over = |n: u32, st: &Standing| {
        let left: Vec<String> = st.remaining().iter().map(|p| p.to_string()).collect();
        format!("lockstep: the match is over after tick {n}; still in: slot {}", if left.is_empty() { "none".to_string() } else { left.join(", ") })
    };
    let fatal = |c: &mut C, e: crate::wasm::Error| host(c).fatal.clone().unwrap_or_else(|| e.to_string());
    #[cfg(feature = "mods")]
    {
        host(c).hash_every = opts.hash_every.max(1);
    }
    // the hash of the loaded match, before anyone has played: peers that loaded different matches learn it here (section 7)
    let loaded = sync_hash(c)?;
    ls.hash(0, loaded);
    let mut times = tick_times();
    for n in 1..=sc.ticks {
        host(c).set_game_tick(n);
        host(c).in_tick = false;
        tick::before_step(c, sc, game_type, n);
        // the fixtures
        viewer::as_player(c, viewer::NOBODY, |c| -> Result<(), String> {
            for l in sc.spawns.iter().filter(|l| l.tick == n) {
                cmds::spawn(c, &l.text).map_err(|e| format!("scenario line {}: {e}", l.line))?;
            }
            for l in sc.consoles.iter().filter(|l| l.tick == n) {
                let t = l.text.strip_prefix('+').unwrap_or(&l.text);
                cmds::console_line(c, t.as_bytes()).map_err(|e| format!("scenario line {}: {e}", l.line))?;
            }
            Ok(())
        })?;
        // the players' orders of this tick become commands
        for l in sc.orders.iter().filter(|l| l.tick == n) {
            let slot = l.text.split(':').next().and_then(|s| s.trim().parse::<u8>().ok()).unwrap_or(255);
            let mine = match opts.originate {
                Originate::All => slot < 10,
                Originate::Own => slot == seat,
                Originate::Nobody => false,
            };
            if !mine {
                continue;
            }
            cmds::CAPTURE.with(|k| *k.borrow_mut() = Some(Vec::new()));
            // an order that cannot be given now (its unit is gone, its site is refused) is one the player does not give
            let given = cmds::order(c, &l.text);
            let evs = cmds::CAPTURE.with(|k| k.borrow_mut().take()).unwrap_or_default();
            if given.is_ok() {
                for ev in evs {
                    let p = payload_of_event(host(c), &ev);
                    ls.submit(Command { slot, cmd: Cmd::Send(p) });
                }
            }
        }
        if let Some(e) = host(c).fatal.clone() {
            return Err(e);
        }
        let cmds_now = loop {
            let gate = ls.gate(n);
            if let Gate::Ready(v) = gate {
                break Some(v);
            }
            // before an end is acted on: the host that reports a desync leaves right after, and both can arrive together
            if let Some(t) = ls.desync() {
                if let Some(dir) = &opts.dump_dir {
                    dump_desync(c, dir, t, seat, last);
                }
                msg = format!("lockstep: desync at tick {t}; stopped after tick {last}");
                break None;
            }
            match gate {
                Gate::Ready(_) | Gate::Wait => std::thread::sleep(std::time::Duration::from_millis(1)),
                Gate::Ended(why) => {
                    msg = if opts.end_when_over && ending.waiting() && ls.host_gone(&why) {
                        // the last tick is hashed as the tick a match ends at always is
                        if !super::lockstep::is_sync_tick(last, opts.hash_every) {
                            let v = sync_hash(c)?;
                            ls.hash(last, v);
                        }
                        over(last, ending.standing())
                    } else {
                        format!("lockstep: ended before tick {n}: {why}")
                    };
                    break None;
                }
            }
        };
        let Some(cmds_now) = cmds_now else { break };
        for cmd in &cmds_now {
            if let Cmd::Send(p) = &cmd.cmd {
                // skipped by every peer alike; said, so that a player's order that did nothing has a reason on record
                if let Err(why) = validate(&seats(host(c)), cmd.slot, p) {
                    eprintln!("lockstep: before tick {n} a command of slot {} is refused: {why}", cmd.slot);
                }
            }
            apply(c, cmd).map_err(|e| fatal(c, e))?;
        }
        let t0 = std::time::Instant::now();
        tick::logic(c, digest).map_err(|e| fatal(c, e))?;
        tick::drain(c, digest, "sharing");
        let logic_ns = t0.elapsed().as_nanos();
        let rows = super::run::rows_for(c)?;
        trace.push_str(&format!("{} tick {:016x}\n", n, rows.tick));
        if opts.poke == Some(n) {
            let h = host(c);
            let a = h.game + L::Game::players + L::Player::kills;
            h.mem.w8(a, h.mem.r8(a) ^ 1);
        }
        let t1 = std::time::Instant::now();
        super::lockstep::end_of_tick(c, n)?;
        let end_ns = t1.elapsed().as_nanos();
        super::syncdiag::after_tick(c, n);
        let t2 = std::time::Instant::now();
        let hashed = super::lockstep::is_sync_tick(n, opts.hash_every) || ls.needs_hash(n);
        if hashed {
            let v = sync_hash(c)?;
            ls.hash(n, v);
        }
        if let Some(f) = times.as_mut() {
            use std::io::Write;
            let _ = writeln!(f, "{n} {logic_ns} {end_ns} {}", t2.elapsed().as_nanos());
        }
        last = n;
        if let Some(t) = ls.desync() {
            if let Some(dir) = &opts.dump_dir {
                dump_desync(c, dir, t, seat, n);
            }
            msg = format!("lockstep: desync at tick {t}; stopped after tick {n}");
            break;
        }
        let st = standing(host(c));
        for p in 0..10 {
            if st.out[p] && !was_out[p] {
                eprintln!("lockstep: slot {p} is out after tick {n}");
            }
        }
        was_out = st.out;
        if ending.after_tick(n, st) && opts.end_when_over {
            // the hash of this tick is compared like any other, so the peers agree on the tick the match ended at
            if !hashed {
                let v = sync_hash(c)?;
                ls.hash(n, v);
            }
            msg = over(n, ending.standing());
            break;
        }
        if n == sc.ticks {
            msg = format!("lockstep: reached tick {}", sc.ticks);
        }
    }
    super::syncdiag::finish();
    Ok((msg, last, trace))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seats2() -> Seats {
        let mut s = Seats { pool: 1000, ..Default::default() };
        s.range[0] = Some((1, 250));
        s.range[1] = Some((251, 500));
        s.plays[0] = true;
        s.plays[1] = true;
        s
    }
    fn r(slot: u32) -> u32 {
        REF_OFFSET + REF_STRIDE * slot
    }
    fn payload(kind: u32, words: &[(usize, u32)]) -> Vec<u8> {
        let mut b = vec![0u8; routes::payload_size(kind).unwrap()];
        b[0..4].copy_from_slice(&kind.to_le_bytes());
        for (o, v) in words {
            b[*o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn group_order_is_held_to_the_players_range() {
        let s = seats2();
        let mut ok = payload(K::ORDERS_GROUP_COMMAND, &[(4, r(251)), (8, 2)]);
        ok[48] = 0b101;
        assert_eq!(validate(&s, 1, &ok), Ok(()));
        // given by the other player
        assert!(validate(&s, 0, &ok).is_err());
        // a first unit that is not the player's first
        assert!(validate(&s, 1, &payload(K::ORDERS_GROUP_COMMAND, &[(4, r(252))])).is_err());
        assert!(validate(&s, 1, &payload(K::ORDERS_GROUP_COMMAND, &[(4, r(1))])).is_err());
        // a unit set that runs past the range (bit 250 is unit 501)
        let mut far = ok.clone();
        far[48 + 31] |= 1 << 2;
        assert!(validate(&s, 1, &far).is_err());
        // a target that is no unit; an enemy target is fine
        assert!(validate(&s, 1, &payload(K::ORDERS_GROUP_COMMAND, &[(4, r(251)), (20, 7)])).is_err());
        assert_eq!(validate(&s, 1, &payload(K::ORDERS_GROUP_COMMAND, &[(4, r(251)), (20, r(3))])), Ok(()));
        assert_eq!(validate(&s, 1, &payload(K::ORDERS_GROUP_BUILD, &[(4, r(251))])), Ok(()));
    }

    #[test]
    fn a_group_order_of_a_large_army_comes_in_sets_of_512() {
        // two players of 3,200 units each
        let mut s = seats2();
        s.pool = 32_001;
        s.range[0] = Some((1, 3200));
        s.range[1] = Some((3201, 6400));
        let set = |first: u32, bit: usize| {
            let mut p = payload(K::ORDERS_GROUP_COMMAND, &[(4, r(first)), (8, 2)]);
            p[48 + bit / 8] |= 1 << (bit % 8);
            p
        };
        for k in 0..7 {
            assert_eq!(validate(&s, 1, &set(3201 + 512 * k, 0)), Ok(()));
        }
        // the last set of the player starts at its unit 3072 and holds 128
        assert_eq!(validate(&s, 1, &set(3201 + 3072, 127)), Ok(()));
        assert!(validate(&s, 1, &set(3201 + 3072, 128)).is_err());
        assert!(validate(&s, 0, &set(1 + 3072, 128)).is_err(), "the next player's first unit");
        assert!(validate(&s, 1, &set(3201 + 512 * 7, 0)).is_err());
        assert!(validate(&s, 1, &set(3201 + 100, 0)).is_err());
        assert!(validate(&s, 1, &set(1, 0)).is_err());
    }

    #[test]
    fn a_unit_command_needs_the_players_own_unit() {
        let s = seats2();
        for k in [K::ORDERS_CANCEL, K::AI_SET_SQUAD, K::UNITS_FORGET_ATTACKER, K::ORDERS_QUEUE_BUILD, K::PLAYERS_GIVE_UNIT] {
            let extra: &[(usize, u32)] = if k == K::PLAYERS_GIVE_UNIT { &[(8, 1)] } else { &[] };
            let with = |unit: u32| {
                let mut w = vec![(4usize, unit)];
                w.extend_from_slice(extra);
                payload(k, &w)
            };
            assert_eq!(validate(&s, 0, &with(r(7))), Ok(()), "kind {k}");
            assert!(validate(&s, 0, &with(r(300))).is_err(), "kind {k}");
            assert!(validate(&s, 0, &with(0)).is_err(), "kind {k}");
            assert!(validate(&s, 0, &with(r(7) + 1)).is_err(), "kind {k}");
            assert!(validate(&s, 0, &with(r(5000))).is_err(), "kind {k}");
        }
        // a build queue's count and name
        assert!(validate(&s, 0, &payload(K::ORDERS_QUEUE_BUILD, &[(4, r(7)), (8, 100000)])).is_err());
        let mut name = payload(K::ORDERS_QUEUE_BUILD, &[(4, r(7))]);
        name[12..44].fill(b'A');
        assert!(validate(&s, 0, &name).is_err());
        // a unit given to a player who does not play
        assert!(validate(&s, 0, &payload(K::PLAYERS_GIVE_UNIT, &[(4, r(7)), (8, 5)])).is_err());
    }

    #[test]
    fn a_player_field_must_be_the_issuer() {
        let s = seats2();
        assert_eq!(validate(&s, 0, &payload(K::LOS_RADAR_SHARE_MAP, &[(4, 0), (8, 1)])), Ok(()));
        assert!(validate(&s, 0, &payload(K::LOS_RADAR_SHARE_MAP, &[(4, 1), (8, 0)])).is_err());
        assert!(validate(&s, 0, &payload(K::LOS_RADAR_SHARE_MAP, &[(4, 0), (8, 9)])).is_err());
        let amount = 50.0f32.to_bits();
        assert_eq!(validate(&s, 1, &payload(K::PLAYERS_TRANSFER, &[(8, 1), (12, 0), (16, 1), (20, amount)])), Ok(()));
        assert!(validate(&s, 1, &payload(K::PLAYERS_TRANSFER, &[(8, 0), (12, 1), (20, amount)])).is_err());
        assert!(validate(&s, 1, &payload(K::PLAYERS_TRANSFER, &[(8, 1), (12, 0), (16, 2), (20, amount)])).is_err());
        assert!(validate(&s, 1, &payload(K::PLAYERS_TRANSFER, &[(8, 1), (12, 0), (20, f32::NAN.to_bits())])).is_err());
        assert!(validate(&s, 1, &payload(K::PLAYERS_TRANSFER, &[(8, 1), (12, 0), (20, f32::INFINITY.to_bits())])).is_err());
        assert!(validate(&s, 1, &payload(K::PLAYERS_TRANSFER, &[(8, 1), (12, 0), (20, (-1.0f32).to_bits())])).is_err());
        assert_eq!(validate(&s, 1, &payload(K::PLAYERS_SET_WATCHING, &[(8, 1), (12, 1)])), Ok(()));
        assert!(validate(&s, 1, &payload(K::PLAYERS_SET_WATCHING, &[(8, 0), (12, 1)])).is_err());
        assert_eq!(validate(&s, 1, &payload(K::PLAYERS_COMPACT_RANKS, &[])), Ok(()));
    }

    #[test]
    fn what_no_player_may_send() {
        let s = seats2();
        assert!(validate(&s, 0, &payload(K::PLAYERS_SET_STORE, &[(8, 0), (20, 1000.0f32.to_bits())])).is_err());
        assert!(validate(&s, 0, &payload(K::PLAYERS_LEAVE_GAME, &[])).is_err());
        // a kind the interface never sends, a short payload, a long one, a player who does not play
        assert!(validate(&s, 0, &payload(K::PLAYERS_KILL_UNITS, &[(8, 1)])).is_err());
        assert!(validate(&s, 0, &[1, 2]).is_err());
        let mut long = payload(K::ORDERS_CANCEL, &[(4, r(7))]);
        long.push(0);
        assert!(validate(&s, 0, &long).is_err());
        assert!(validate(&s, 4, &payload(K::PLAYERS_COMPACT_RANKS, &[])).is_err());
        assert!(validate(&s, 200, &payload(K::PLAYERS_COMPACT_RANKS, &[])).is_err());
    }

    #[test]
    fn the_wire_form_round_trips_and_refuses_what_is_cut() {
        let cmds = [Cmd::Send(payload(K::ORDERS_GROUP_COMMAND, &[(4, r(1))])), Cmd::Send(payload(K::ORDERS_CANCEL, &[(4, r(7))])), Cmd::Pause, Cmd::Speed(12), Cmd::Leave];
        for c in &cmds {
            let mut w = Vec::new();
            c.encode(&mut w);
            assert_eq!(Cmd::decode(&w), Some((c.clone(), w.len())));
            for cut in 0..w.len() {
                assert_eq!(Cmd::decode(&w[..cut]), None);
            }
        }
        assert_eq!(Cmd::decode(&[9]), None);
        assert_eq!(Cmd::decode(&[0, 2, 1, 2]), None);
        assert_eq!(Cmd::decode(&[0, 200]), None);
    }

    #[test]
    #[cfg(feature = "mods")]
    fn a_version_2_record_reads_back() {
        let d = "ab".repeat(32);
        let text = format!("btmrec 2\nslot 1\ndelay 3\nhash_every 30\nscenario 6d6170204d0a\nmod_set 62746d\ngame_data {d}\nclient_mod 3 {d}\nc 5 0 03\nh 30 00000000000000ff\nend 60\n");
        let r = parse_record(&text).unwrap();
        let m = r.mods.unwrap();
        assert_eq!(m.mod_set, b"btm");
        assert_eq!(m.game_data, [0xab; 32]);
        assert_eq!(m.client_mods, [(3, [0xab; 32])]);
        assert_eq!((r.slot, r.end, r.hashes[&30]), (1, 60, 0xff));
        assert!(parse_record("btmrec 1\nmod_set 00\n").is_err());
        assert!(parse_record("btmrec 2\nclient_mod 10 00\n").is_err());
    }

    #[test]
    fn a_record_reads_back() {
        let text = "btmrec 1\nslot 1\ndelay 3\nhash_every 30\nscenario 6d6170204d0a\nc 5 0 03\nc 5 1 020c\nh 30 00000000000000ff\nend 60\n";
        let r = parse_record(text).unwrap();
        assert_eq!((r.slot, r.delay, r.hash_every, r.end), (1, 3, 30, 60));
        assert_eq!(r.scenario, "map M\n");
        assert_eq!(r.commands[&5], vec![Command { slot: 0, cmd: Cmd::Leave }, Command { slot: 1, cmd: Cmd::Speed(12) }]);
        assert_eq!(r.hashes[&30], 255);
        assert!(parse_record("btmrec 2\n").is_err());
        assert!(parse_record("btmrec 1\nc 5 12 03\n").is_err());
        assert!(parse_record("btmrec 1\nc 5 0 0303\n").is_err());
        assert!(parse_record("btmrec 1\nwhat 1\n").is_err());
    }

    #[test]
    fn a_record_cut_off_by_a_crash_ends_at_its_last_line() {
        let end = |lines: &str| parse_record(&format!("btmrec 1\n{lines}")).unwrap().end;
        assert_eq!(end("h 0 01\nc 5 0 03\nh 30 02\n"), 30);
        assert_eq!(end("h 0 01\nh 30 02\nc 41 0 03\n"), 41);
        assert_eq!(end("h 0 01\n"), 0);
        assert_eq!(end(""), 0);
        // the line says it when there is one
        assert_eq!(end("h 0 01\nh 30 02\nend 0\n"), 0);
    }

    #[test]
    fn who_is_out_and_when_a_match_is_over() {
        let mut plays = [false; 10];
        plays[0] = true;
        plays[1] = true;
        plays[2] = true;
        let mut allied = [[false; 10]; 10];
        for p in 0..10 {
            allied[p][p] = true;
        }
        let made = [5, 5, 5, 0, 0, 0, 0, 0, 0, 0];
        // nobody has a unit yet: not begun, nobody out
        let s = standing_of(plays, [0; 10], [0; 10], &allied);
        assert!(!s.over && s.out == [false; 10]);
        // three enemies with units
        let s = standing_of(plays, [3, 3, 3, 0, 0, 0, 0, 0, 0, 0], made, &allied);
        assert!(!s.over && s.remaining() == vec![0, 1, 2]);
        // one loses its last unit: out, and the two left are enemies
        let s = standing_of(plays, [3, 3, 0, 0, 0, 0, 0, 0, 0, 0], made, &allied);
        assert!(!s.over && s.out[2] && s.remaining() == vec![0, 1]);
        // the two left are allies of each other: over. One-sided is not enough
        allied[0][1] = true;
        assert!(!standing_of(plays, [3, 3, 0, 0, 0, 0, 0, 0, 0, 0], made, &allied).over);
        allied[1][0] = true;
        assert!(standing_of(plays, [3, 3, 0, 0, 0, 0, 0, 0, 0, 0], made, &allied).over);
        // one left, and none left
        allied[0][1] = false;
        let s = standing_of(plays, [3, 0, 0, 0, 0, 0, 0, 0, 0, 0], made, &allied);
        assert!(s.over && s.remaining() == vec![0]);
        let s = standing_of(plays, [0; 10], made, &allied);
        assert!(s.over && s.remaining().is_empty());
        // a slot that does not play is never out and never counts
        let s = standing_of(plays, [3, 0, 0, 9, 0, 0, 0, 0, 0, 0], [5, 5, 5, 9, 0, 0, 0, 0, 0, 0], &allied);
        assert!(s.over && !s.out[3]);
    }

    /// The tick a match ends at, when `over` says after which ticks it is decided.
    fn ends_at(over: impl Fn(u32) -> bool) -> Option<u32> {
        let mut e = Ending::new(u32::MAX);
        (1..=1000).find(|n| e.after_tick(*n, Standing { over: over(*n), ..Default::default() }))
    }

    #[test]
    fn a_decided_match_ends_after_the_countdown() {
        // the check at 300 starts the countdown at 4, those at 330 to 420 take it to 0 and the one at 450 below
        assert_eq!(ends_at(|n| n >= 300), Some(450));
        // decided between two checks: the next one starts it
        assert_eq!(ends_at(|n| n >= 271), Some(450));
        assert_eq!(ends_at(|n| n >= 301), Some(480));
        // never decided, or open again before any check saw it
        assert_eq!(ends_at(|_| false), None);
        assert_eq!(ends_at(|n| (301..330).contains(&n)), None);
        // open again for the checks at 360 and 390: the countdown waits, and goes on from where it was
        assert_eq!(ends_at(|n| n >= 300 && !(350..400).contains(&n)), Some(510));
    }

    #[test]
    fn a_decided_match_ends_at_the_scenarios_last_tick() {
        let st = |over| Standing { over, ..Default::default() };
        // decided at 300, it would end at 450
        let mut e = Ending::new(400);
        assert_eq!((300..=400).find(|n| e.after_tick(*n, st(true))), Some(400));
        // not decided by then: it does not end
        let mut e = Ending::new(400);
        assert!(!(300..=400).any(|n| e.after_tick(n, st(false))));
    }

    #[test]
    fn a_match_waits_for_its_end_from_the_tick_it_is_decided() {
        let st = |over| Standing { over, ..Default::default() };
        let mut e = Ending::new(u32::MAX);
        assert!(!e.waiting());
        assert!(!e.after_tick(298, st(false)) && !e.waiting());
        // before the first check that sees it
        assert!(!e.after_tick(299, st(true)) && e.waiting());
        assert!(!e.after_tick(300, st(true)) && e.waiting());
        assert!(!e.after_tick(301, st(false)) && !e.waiting());
        assert!(!e.after_tick(302, st(true)) && e.waiting());
    }

    #[test]
    fn the_local_hook_delays_and_orders_by_slot() {
        let mut l = Local::new(2, None);
        assert!(matches!(l.gate(1), Gate::Ready(v) if v.is_empty()));
        l.submit(Command { slot: 1, cmd: Cmd::Speed(5) });
        l.submit(Command { slot: 0, cmd: Cmd::Pause });
        l.submit(Command { slot: 1, cmd: Cmd::Leave });
        assert!(matches!(l.gate(2), Gate::Ready(v) if v.is_empty()));
        assert!(matches!(l.gate(3), Gate::Ready(v) if v.is_empty()));
        match l.gate(4) {
            Gate::Ready(v) => assert_eq!(v, vec![Command { slot: 0, cmd: Cmd::Pause }, Command { slot: 1, cmd: Cmd::Speed(5) }, Command { slot: 1, cmd: Cmd::Leave }]),
            _ => panic!(),
        }
    }
}
