//! The network side of a peer of a multiplayer match (docs/multiplayer-plan.md, milestones 3 to 5), and the options of the program
//! `btm-netplay`, a headless peer.
//!
//! It plays a match with no presentation module under a lockstep hook that speaks `btm-net` over one UDP socket. The host is given
//! the scenario; a guest gets it from the host. Each peer gives only the scripted orders of its own slot; the others' arrive in the
//! host's bundles.
//!
//! ```text
//! btm-netplay --game DIR --out DIR --host scenario.txt [--players N] (--lan | --advertise IP | --stun HOST:PORT ...) [--port P]
//! btm-netplay --game DIR --out DIR --join [CODE]
//! btm-netplay --game DIR --out DIR --replay FILE [--slot N]
//!     [--slot N] [--name S] [--tick-ms N] [--delay N] [--hash-every N] [--drop-ms N] [--to-end] [--no-stun]
//!     test knobs: [--secret HEX] [--poke TICK] [--join 127.0.0.1:PORT --secret HEX [scenario.txt]]
//! ```
//!
//! The host prints an invite code, which holds its address and the session's secret. `--lan` makes it of this machine's address on
//! its network and `--advertise IP` of the address given; with neither, public STUN servers are asked what address the socket has
//! from outside, after a notice that says which servers and what they will see. `--join` with no code asks for it on the terminal,
//! so that the secret is in no shell history.
use btm_net::invite::{self, Invite};
use btm_net::join::{self, Hello, Refusal, Welcome};
use btm_net::mac;
use btm_net::msg::Verdict;
use btm_net::packet::{self, Type};
use btm_net::session::{Event, Guest, Host};
use btm_net::stun;
use engine_core::play::lockstep_hook::{self as ls, Cmd, Command, Gate, Lockstep, RecordWriter};
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The public servers asked when none is named (section 5.3; the choice is a question for the project's owners, 11.2).
const DEFAULT_STUN: [&str; 2] = ["stun.l.google.com:19302", "stun.cloudflare.com:3478"];

pub struct Args {
    pub game: String,
    pub out: String,
    pub scenario: Option<String>,
    /// the match's text itself, in the place of a file
    pub scenario_text: Option<String>,
    pub slot: u8,
    pub secret: Option<Vec<u8>>,
    pub host: bool,
    pub players: usize,
    pub port: u16,
    pub lan: bool,
    pub advertise: Option<Ipv4Addr>,
    pub stun: Vec<String>,
    pub no_stun: bool,
    /// `Some("")` asks for the code on the terminal
    pub join: Option<String>,
    pub replay: Option<String>,
    pub tick_ms: u64,
    pub delay: u32,
    pub hash_every: u32,
    pub drop_ms: Option<u64>,
    pub name: String,
    pub poke: Option<u32>,
    /// the match stops when it is decided, not at the scenario's last tick
    pub to_end: bool,
    /// a guest that has no welcome after this long shows a reply code (section 5.4, step 4)
    pub reply_after_ms: u64,
    /// test knob: the host hears no hello until a reply code is given it, as behind a router that lets nothing in
    pub deaf: bool,
    /// the computer-player mod this machine has, when the match names one (section 7)
    pub ai_mod: Option<String>,
}

pub const USAGE: &str = "usage: btm-netplay --game DIR --out DIR --host scenario.txt [--players N] (--lan | --advertise IP | --stun HOST:PORT) [--port P]\n       btm-netplay --game DIR --out DIR --join [CODE]     (with no code, it is asked for: prefer that, it keeps the code out of the shell's history)\n       btm-netplay --game DIR --out DIR --replay FILE";

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

impl Args {
    pub fn new() -> Args {
        Args {
            game: String::new(),
            out: String::new(),
            scenario: None,
            scenario_text: None,
            slot: join::ANY_SLOT,
            secret: None,
            host: false,
            players: 2,
            port: 0,
            lan: false,
            advertise: None,
            stun: Vec::new(),
            no_stun: false,
            join: None,
            replay: None,
            tick_ms: 33,
            delay: 2,
            hash_every: 30,
            drop_ms: None,
            name: String::new(),
            poke: None,
            to_end: false,
            reply_after_ms: 5000,
            deaf: false,
            ai_mod: None,
        }
    }
}

impl Default for Args {
    fn default() -> Self {
        Args::new()
    }
}

pub fn parse_args(v: &[String]) -> Result<Args, String> {
    let mut a = Args::new();
    let mut it = v.iter().peekable();
    while let Some(opt) = it.next() {
        // `--join` may stand with no value
        if opt == "--join" {
            a.join = Some(match it.peek() {
                Some(n) if !n.starts_with("--") && !n.ends_with(".txt") => it.next().cloned().unwrap_or_default(),
                _ => String::new(),
            });
            continue;
        }
        let mut val = || -> Result<String, String> { it.next().cloned().ok_or_else(|| format!("{opt} needs a value")) };
        let num = |s: String| s.parse::<u64>().map_err(|_| format!("{s} is not a number"));
        match opt.as_str() {
            "--game" => a.game = val()?,
            "--out" => a.out = val()?,
            "--slot" => a.slot = num(val()?)?.min(200) as u8,
            "--secret" => a.secret = Some(unhex(&val()?).ok_or("--secret is hex")?),
            "--host" => a.host = true,
            "--players" => a.players = num(val()?)? as usize,
            "--port" => a.port = num(val()?)?.min(65535) as u16,
            "--lan" => a.lan = true,
            "--advertise" => a.advertise = Some(val()?.parse::<Ipv4Addr>().map_err(|_| "--advertise takes an IPv4 address".to_string())?),
            "--stun" => a.stun.push(val()?),
            "--no-stun" => a.no_stun = true,
            "--replay" => a.replay = Some(val()?),
            "--tick-ms" => a.tick_ms = num(val()?)?.max(1),
            "--delay" => a.delay = num(val()?)?.min(60) as u32,
            "--hash-every" => a.hash_every = num(val()?)?.clamp(1, 100_000) as u32,
            "--drop-ms" => a.drop_ms = Some(num(val()?)?),
            "--name" => a.name = val()?,
            "--poke" => a.poke = Some(num(val()?)? as u32),
            "--to-end" => a.to_end = true,
            "--reply-after-ms" => a.reply_after_ms = num(val()?)?,
            "--deaf" => a.deaf = true,
            "--ai-mod" => a.ai_mod = Some(val()?),
            s if s.starts_with("--") => return Err(format!("unknown option {s}\n{USAGE}")),
            s => a.scenario = Some(s.to_string()),
        }
    }
    if a.game.is_empty() || a.out.is_empty() {
        return Err(USAGE.to_string());
    }
    if a.replay.is_some() {
        return Ok(a);
    }
    if a.host == a.join.is_some() || (a.host && a.scenario.is_none()) {
        return Err(USAGE.to_string());
    }
    if a.slot != join::ANY_SLOT && a.slot >= 10 {
        return Err("--slot is 0 to 9".to_string());
    }
    if a.secret.as_ref().is_some_and(|s| s.len() != invite::SECRET) {
        return Err("--secret is 10 bytes (20 hex digits)".to_string());
    }
    if a.host && !(2..=10).contains(&a.players) {
        return Err("--players is 2 to 10".to_string());
    }
    if a.host && a.lan && a.advertise.is_some() {
        return Err("--lan and --advertise are two answers to one question".to_string());
    }
    Ok(a)
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("the system's random source");
    b
}

/// What the scenario says of the slots: which are a person's.
fn human_slots(text: &str) -> Vec<u8> {
    (0..10u8).filter(|p| text.lines().any(|l| l.split_whitespace().collect::<Vec<_>>() == [format!("player{p}.controller").as_str(), "human"])).collect()
}

/// This machine's address on its network: the address a socket would send from. Connecting a UDP socket sends nothing.
fn lan_address() -> Result<Ipv4Addr, String> {
    let s = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    // an address of the documentation range: it only chooses the route
    s.connect("192.0.2.1:9").map_err(|e| format!("this machine has no network route: {e}"))?;
    match s.local_addr().map_err(|e| e.to_string())? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() => Ok(*a.ip()),
        _ => Err("this machine's address on its network is not an IPv4 address".to_string()),
    }
}

/// Asks each server what address the socket has from outside (section 5.3): the answers in the servers' order. The requests go out
/// at once and again after 0.5, 1.5 and 3.5 s; the wait ends 1 s after the first answer or after 7.5 s.
fn stun_probe(sock: &UdpSocket, servers: &[String]) -> Result<Vec<Option<SocketAddrV4>>, String> {
    stun_probe_at(sock, servers).map(|v| v.into_iter().map(|(_, a)| a).collect())
}

/// As `stun_probe`, with the address each server was asked at.
fn stun_probe_at(sock: &UdpSocket, servers: &[String]) -> Result<Vec<(SocketAddr, Option<SocketAddrV4>)>, String> {
    let mut targets: Vec<(SocketAddr, stun::Txid)> = Vec::new();
    for s in servers {
        let a = s.to_socket_addrs().ok().and_then(|mut it| it.find(|a| a.is_ipv4())).ok_or_else(|| format!("no address for the STUN server {s}"))?;
        targets.push((a, random::<12>()));
    }
    let mut got: Vec<Option<SocketAddrV4>> = vec![None; targets.len()];
    let start = Instant::now();
    let mut sends = [0u64, 500, 1500, 3500].into_iter().peekable();
    let mut first: Option<Instant> = None;
    sock.set_read_timeout(Some(Duration::from_millis(50))).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 2048];
    loop {
        let t = start.elapsed().as_millis() as u64;
        if sends.peek().is_some_and(|at| *at <= t) {
            sends.next();
            for (i, (addr, txid)) in targets.iter().enumerate() {
                if got[i].is_none() {
                    let _ = sock.send_to(&stun::request(txid), addr);
                }
            }
        }
        if t > 7500 || got.iter().all(|g| g.is_some()) || first.is_some_and(|f| f.elapsed() > Duration::from_secs(1)) {
            break;
        }
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            // only an answer of a server that was asked, to the request it was sent
            if let Some(i) = targets.iter().position(|(a, _)| *a == from) {
                if let Some(addr) = stun::response(&targets[i].1, &buf[..n]) {
                    got[i].get_or_insert(addr);
                    first.get_or_insert_with(Instant::now);
                }
            }
        }
    }
    Ok(targets.iter().map(|(a, _)| *a).zip(got).collect())
}

/// The digest of this program's build (section 7): the join's protocol and the hash of each built-in module binary, in the modules'
/// fixed order. Two programs with the same digest run the same modules.
pub fn build_digest() -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(&[join::PROTOCOL]);
    for (name, bytes) in engine_core::play::machine::builtin_modules() {
        h.update(name.as_bytes());
        h.update(&[0]);
        h.update(blake3::hash(bytes).as_bytes());
    }
    salted(h, "BTM_NET_TEST_BUILD_SALT")
}

/// The digest of the game data in `game`: the name, in lower case, and the size of each archive there, sorted. It is a courtesy that
/// gives a reason early; what proves two machines loaded the same match is the sync hash of tick 0. The archives' contents are not
/// hashed: that is gigabytes, and tick 0 tells.
pub fn data_digest(game: &str) -> [u8; 32] {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(game)
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    let ext = name.rsplit('.').next().unwrap_or("").to_string();
                    let size = e.metadata().ok().filter(|m| m.is_file())?.len();
                    ["hpi", "ufo", "ccx", "gp3", "gpf"].contains(&ext.as_str()).then_some((name, size))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut h = blake3::Hasher::new();
    for (name, size) in &files {
        h.update(name.as_bytes());
        h.update(&[0]);
        h.update(&size.to_le_bytes());
    }
    salted(h, "BTM_NET_TEST_DATA_SALT")
}

/// The computer-player mod a match names (section 7): its text may hold `ai_mod <hex digest>` and `ai_mod_players <slots>`. The mod
/// runs inside the match, so every machine must load the same file for the same slots: a machine with no file of that digest must not
/// begin. This is the check. Loading the mod is the work of another branch; where it is called, the file checked here is the one to load.
pub fn check_ai_mod(text: &str, file: Option<&str>) -> Result<(), String> {
    let Some(want) = text.lines().find_map(|l| l.strip_prefix("ai_mod ").map(|v| v.trim().to_lowercase())) else { return Ok(()) };
    let short = &want[..want.len().min(12)];
    let Some(path) = file else {
        return Err(format!("the match plays its computer players with a mod (digest {short}...) and this machine was given none: name the file with --ai-mod FILE"));
    };
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read the mod {path}: {e}"))?;
    let have = blake3::hash(&bytes).to_hex().to_string();
    if have != want {
        return Err(format!("the match plays its computer players with a mod of digest {short}..., and {path} is another ({}...)", &have[..12]));
    }
    Ok(())
}

/// The digest a match names a file by, as hex.
pub fn file_digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Test knob: a digest made different by an environment variable, to see a mismatch refused.
fn salted(mut h: blake3::Hasher, var: &str) -> [u8; 32] {
    if let Ok(s) = std::env::var(var) {
        h.update(s.as_bytes());
    }
    *h.finalize().as_bytes()
}

/// `BTM_NET_ALLOW_MISMATCH=1`, for development: a host with it takes a guest whose build or data differs.
fn allow_mismatch() -> bool {
    std::env::var_os("BTM_NET_ALLOW_MISMATCH").is_some()
}

/// The host's address from outside while its lobby is open (section 5.3): the servers are asked again every 5 seconds, which keeps
/// the router's mapping alive, and an answer that names another address makes a new code.
struct Keep {
    servers: Vec<SocketAddr>,
    pending: Vec<stun::Txid>,
    last: Instant,
    addr: SocketAddrV4,
    symmetric: bool,
    asked: u32,
}

fn hello_packet(secret: &[u8], ty: Type, body: &[u8]) -> Vec<u8> {
    packet::seal(&mac::hello_key(secret), ty, 0, 0, body).expect("it fits a datagram")
}

enum Role {
    Host {
        host: Host<SocketAddr>,
        /// the guests awaited before the clock starts
        expected: usize,
        /// each guest that joined: its nonce, the host's, its link, its slot
        joined: Vec<([u8; 16], [u8; 16], u64, u8)>,
        humans: Vec<u8>,
        text: Vec<u8>,
        loaded: bool,
        started: Option<Instant>,
        /// when the next tick is due, and whether a player has paused the match
        due: Instant,
        paused: bool,
        closed: u32,
        max_ticks: u32,
        /// the bundles closed and not yet played by this machine
        ready: VecDeque<(u32, Vec<Command>)>,
        /// lines typed on the host's terminal: a guest's reply code
        keep: Option<Keep>,
        typed: std::sync::mpsc::Receiver<String>,
        /// the addresses being punched: each with when it began and when the last packet went
        punching: Vec<(SocketAddr, Instant, Instant)>,
        deaf: bool,
    },
    Guest {
        guest: Guest<SocketAddr>,
    },
}

struct Inner {
    role: Role,
    secret: Vec<u8>,
    config: [u8; 32],
    build: [u8; 32],
    data: [u8; 32],
    slot: u8,
    tick_ms: u64,
    /// the game's speed, 10 the normal one
    speed: u32,
    delay: u32,
    hash_every: u32,
    epoch: Instant,
    desync: Option<u32>,
    failed: Option<String>,
    notes: Vec<String>,
    done: bool,
    /// the match's thread is done: the other end is told before the socket closes
    leaving: bool,
    byes: u32,
    /// what the guest last said of the host: paused, and silent
    said_paused: bool,
    said_waiting: bool,
}

fn decode(bundle: &btm_net::msg::Bundle) -> Vec<Command> {
    // what is not a command is skipped, by every peer alike
    bundle.0.iter().filter_map(|(slot, b)| Cmd::decode(b).filter(|(_, n)| *n == b.len()).map(|(cmd, _)| Command { slot: *slot, cmd })).collect()
}

impl Inner {
    fn now(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    fn receive(&mut self, from: SocketAddr, d: &[u8], sock: &UdpSocket) {
        let now = self.now();
        match &mut self.role {
            Role::Host { host, expected, joined, humans, text, started, deaf, keep, .. } => {
                // an answer of a STUN server that was asked, to the request it was sent
                if let Some(k) = keep.as_mut() {
                    if let Some(i) = k.servers.iter().position(|a| *a == from) {
                        if let Some(seen) = k.pending.get(i).and_then(|t| stun::response(t, d)) {
                            if i == 0 && seen != k.addr && started.is_none() {
                                k.addr = seen;
                                if let Ok(sec) = <[u8; invite::SECRET]>::try_from(&self.secret[..]) {
                                    let code = Invite { addr: *seen.ip(), port: seen.port(), secret: sec, symmetric: k.symmetric }.encode();
                                    self.notes.push(format!("netplay: this machine's address from outside changed to {seen}. The new invite code:"));
                                    self.notes.push(format!("    {code}"));
                                }
                            }
                        }
                        return;
                    }
                }
                match packet::peek(d) {
                    Ok((Type::Hello, _)) if *deaf => {}
                    Ok((Type::Hello, _)) => {
                        let answer = match Hello::open(&self.secret, d) {
                            // no answer to what is not tagged with the secret
                            Err(None) => return,
                            Err(Some(why)) => ([0u8; 16], Welcome::Refused(why)),
                            Ok(h) => {
                                let welcome = |hn: [u8; 16], link: u64, slot: u8| Welcome::Joined {
                                    nonce: hn,
                                    link,
                                    slot,
                                    config: self.config,
                                    text_len: text.len() as u16,
                                    first_tick: 1,
                                    delay: self.delay,
                                    hash_every: self.hash_every,
                                };
                                let free = |s: u8, joined: &Vec<([u8; 16], [u8; 16], u64, u8)>| s != self.slot && humans.contains(&s) && !joined.iter().any(|j| j.3 == s);
                                let known = joined.iter().find(|j| j.0 == h.nonce).map(|j| (j.1, j.2, j.3));
                                let w = if let Some((hn, link, slot)) = known {
                                    // the same hello again: the same welcome
                                    welcome(hn, link, slot)
                                } else if h.config != self.config && h.config != [0u8; 32] {
                                    Welcome::Refused(Refusal::Config)
                                } else if h.build != self.build && !allow_mismatch() {
                                    Welcome::Refused(Refusal::Build)
                                } else if h.data != self.data && !allow_mismatch() {
                                    Welcome::Refused(Refusal::Data)
                                } else if started.is_some() || joined.len() >= *expected {
                                    Welcome::Refused(Refusal::Closed)
                                } else {
                                    // the slot asked for, or the lowest free one
                                    let slot = if h.slot == join::ANY_SLOT { humans.iter().copied().find(|s| free(*s, joined)) } else { Some(h.slot).filter(|s| free(*s, joined)) };
                                    match slot {
                                        None => Welcome::Refused(Refusal::Slot),
                                        Some(slot) => {
                                            let (hn, link) = (random::<16>(), u64::from_le_bytes(random::<8>()));
                                            let (to_host, to_guest) = join::link_keys(&self.secret, &h.nonce, &hn);
                                            host.add_link(slot, link, from, to_host, to_guest, now);
                                            joined.push((h.nonce, hn, link, slot));
                                            self.notes.push(format!("netplay: slot {slot} joined as {:?}", h.name));
                                            welcome(hn, link, slot)
                                        }
                                    }
                                };
                                (h.nonce, w)
                            }
                        };
                        let _ = sock.send_to(&answer.1.seal(&self.secret, &answer.0), from);
                    }
                    // a guest that joined asks for a part of the match's text: its nonce, then the part
                    Ok((Type::Ready, _)) => {
                        let Ok(p) = packet::open(&mac::hello_key(&self.secret), d) else { return };
                        if p.body.len() != 17 || !joined.iter().any(|j| j.0[..] == p.body[..16]) {
                            return;
                        }
                        if let Some(part) = join::chunk(text, p.body[16]) {
                            let mut body = p.body[..16].to_vec();
                            body.extend_from_slice(&part);
                            let _ = sock.send_to(&hello_packet(&self.secret, Type::Start, &body), from);
                        }
                    }
                    _ => host.receive(&from, d, now),
                }
            }
            Role::Guest { guest } => guest.receive(&from, d, now),
        }
    }

    /// The clock, the timeouts and what to send.
    fn pump(&mut self, sock: &UdpSocket) {
        let now = self.now();
        if self.done {
            return;
        }
        match &mut self.role {
            Role::Host { host, expected, joined, loaded, started, due, paused, closed, max_ticks, ready, typed, punching, deaf, keep, .. } => {
                if let Some(k) = keep.as_mut() {
                    if started.is_none() && k.last.elapsed() >= Duration::from_secs(5) {
                        k.last = Instant::now();
                        k.asked += 1;
                        k.pending = k.servers.iter().map(|_| random::<12>()).collect();
                        for (a, t) in k.servers.iter().zip(&k.pending) {
                            let _ = sock.send_to(&stun::request(t), a);
                        }
                    }
                }
                // a reply code typed on the terminal (section 5.4, step 5): the guest's address from outside. Packets sent there open
                // this side's router for the guest's hellos
                while let Ok(line) = typed.try_recv() {
                    if line.trim().is_empty() || started.is_some() {
                        continue;
                    }
                    // `start`: the match begins with the players who have joined, not waiting for the rest
                    if line.trim().eq_ignore_ascii_case("start") {
                        if joined.is_empty() {
                            self.notes.push("netplay: nobody has joined yet".to_string());
                        } else {
                            *expected = joined.len();
                            self.notes.push(format!("netplay: starting with the {} who joined, when they have loaded", joined.len()));
                        }
                        continue;
                    }
                    match Invite::decode(&line) {
                        Ok(inv) if inv.secret[..] == self.secret[..] => {
                            let to = SocketAddr::V4(SocketAddrV4::new(inv.addr, inv.port));
                            self.notes.push(format!("netplay: punching towards {to} for 20 seconds"));
                            punching.push((to, Instant::now(), Instant::now() - Duration::from_secs(1)));
                            *deaf = false;
                        }
                        Ok(_) => self.notes.push("netplay: that reply code is of another session".to_string()),
                        Err(e) => self.notes.push(format!("netplay: not a reply code: {}", e.text())),
                    }
                }
                punching.retain(|(_, since, _)| since.elapsed() < Duration::from_secs(20));
                for (to, _, last) in punching.iter_mut() {
                    if last.elapsed() >= Duration::from_millis(250) {
                        *last = Instant::now();
                        let _ = sock.send_to(&hello_packet(&self.secret, Type::Punch, &[]), *to);
                    }
                }
                // the clock starts when every player has joined and every machine has loaded the match: a guest says so with its
                // sync hash of tick 0, which is compared with the host's before anyone plays
                if started.is_none() && *loaded && joined.len() >= *expected && host.all_loaded() {
                    *started = Some(Instant::now());
                    *due = Instant::now();
                    self.notes.push(format!("netplay: every player has joined and loaded; the match starts, a tick every {} ms, delay {}", self.tick_ms, self.delay));
                }
                if self.leaving {
                    // a guest that has every bundle is told at once; after a moment, every guest
                    self.byes += 1;
                    for (to, d) in host.bye(self.byes > 60) {
                        let _ = sock.send_to(&d, to);
                    }
                }
                // any player may pause the match and any player may let it go on (section 4.9): each request turns the pause over
                if host.take_pause_requests() % 2 == 1 {
                    *paused = !*paused;
                    host.paused = *paused;
                    *due = Instant::now();
                    self.notes.push(format!("netplay: the match {}", if *paused { "is paused" } else { "goes on" }));
                }
                if started.is_some() && !*paused {
                    // the game's speed is in tenths of the normal pace: the clock follows it
                    let period = Duration::from_micros(self.tick_ms * 10_000 / self.speed.clamp(1, 20) as u64);
                    let mut n = 0;
                    // never more than five in one go, and not far ahead of what this machine has played
                    while Instant::now() >= *due && *closed < *max_ticks && n < 5 && ready.len() < 300 && host.stalled().is_none() {
                        let (t, b) = host.close_tick();
                        let cmds = decode(&b);
                        for c in &cmds {
                            if let Cmd::Speed(v) = c.cmd {
                                self.speed = v as u32;
                            }
                        }
                        ready.push_back((t, cmds));
                        *closed = t;
                        *due += period;
                        n += 1;
                    }
                    // a clock that fell far behind (the host stalled for a guest) does not run to catch up
                    if Instant::now() > *due + period * 30 {
                        *due = Instant::now();
                    }
                }
                for e in host.take_events() {
                    match e {
                        Event::Desync { tick, hashes } => {
                            self.desync.get_or_insert(tick);
                            let h: Vec<String> = hashes.iter().map(|(s, v)| format!("slot {s} {v:016x}")).collect();
                            self.notes.push(format!("netplay: desync at tick {tick}: {}", h.join(", ")));
                        }
                        Event::Dropped { slot, tick: 0, why } => {
                            // the match had not begun: the slot is free for another to join
                            joined.retain(|j| j.3 != slot);
                            self.notes.push(format!("netplay: slot {slot} is gone before the match began ({why}); waiting for {} more", expected.saturating_sub(joined.len())));
                        }
                        Event::Dropped { slot, tick, why } => self.notes.push(format!("netplay: slot {slot} is dropped ({why}); it leaves in the bundle of tick {tick} or the next with room")),
                    }
                }
                for (to, d) in host.poll(now) {
                    let _ = sock.send_to(&d, to);
                }
            }
            Role::Guest { guest } => {
                if self.leaving && self.byes < 3 {
                    self.byes += 1;
                    for (to, d) in guest.bye() {
                        let _ = sock.send_to(&d, to);
                    }
                }
                // what the player would otherwise have to guess: why the match stands still
                if guest.host_paused != self.said_paused {
                    self.said_paused = guest.host_paused;
                    self.notes.push(format!("netplay: the match {}", if guest.host_paused { "is paused by a player" } else { "goes on" }));
                }
                let waiting = guest.tick > 0 && !guest.host_paused && guest.waiting() == 0 && now.saturating_sub(guest.last_bundle) > 300;
                if waiting != self.said_waiting && !self.leaving {
                    self.said_waiting = waiting;
                    self.notes.push(format!("netplay: {}", if waiting { "waiting for the host" } else { "the host is back" }));
                }
                if guest.lost(now) {
                    self.failed = Some("connection to host lost".to_string());
                }
                if let Some(why) = guest.ended {
                    self.failed.get_or_insert(why.to_string());
                }
                if let Some(Verdict::Desync { tick, hashes }) = &guest.verdict {
                    if self.desync.is_none() {
                        let h: Vec<String> = hashes.iter().map(|(s, v)| format!("slot {s} {v:016x}")).collect();
                        self.notes.push(format!("netplay: the host reports a desync at tick {tick}: {}", h.join(", ")));
                    }
                    self.desync.get_or_insert(*tick);
                }
                for (to, d) in guest.poll(now, false) {
                    let _ = sock.send_to(&d, to);
                }
            }
        }
        for n in self.notes.drain(..) {
            eprintln!("{n}");
        }
    }
}

/// The hook the core's match runs under.
pub struct NetHook {
    inner: Arc<Mutex<Inner>>,
    record: Option<RecordWriter>,
    last: u32,
}

impl Lockstep for NetHook {
    fn submit(&mut self, cmd: Command) {
        let mut w = Vec::new();
        cmd.cmd.encode(&mut w);
        let mut g = self.inner.lock().unwrap();
        match &mut g.role {
            Role::Host { host, .. } => host.submit(w),
            Role::Guest { guest } => {
                if !guest.submit(w) {
                    eprintln!("netplay: an order is dropped: too many wait for the host");
                }
            }
        }
    }

    fn gate(&mut self, next_tick: u32) -> Gate {
        let mut g = self.inner.lock().unwrap();
        // what has arrived is played before an end is acted on: the host's goodbye comes after its last bundle
        let got = match &mut g.role {
            Role::Host { ready, .. } => match ready.front() {
                Some((t, _)) if *t == next_tick => ready.pop_front().map(|(_, c)| c),
                _ => None,
            },
            Role::Guest { guest } => guest.take_bundle().filter(|(t, _)| *t == next_tick).map(|(_, b)| decode(&b)),
        };
        match got {
            Some(cmds) => {
                if let Some(r) = self.record.as_mut() {
                    r.commands(next_tick, &cmds);
                }
                self.last = next_tick;
                Gate::Ready(cmds)
            }
            None => match &g.failed {
                Some(why) => Gate::Ended(why.clone()),
                None => Gate::Wait,
            },
        }
    }

    fn hash(&mut self, tick: u32, sync: u64) {
        if let Some(r) = self.record.as_mut() {
            r.hash(tick, sync);
        }
        let mut g = self.inner.lock().unwrap();
        match &mut g.role {
            Role::Host { host, loaded, .. } => {
                host.hash(tick, sync);
                *loaded = true;
            }
            Role::Guest { guest } => guest.hash(tick, sync),
        }
    }

    fn desync(&mut self) -> Option<u32> {
        self.inner.lock().unwrap().desync
    }

    fn status(&self) -> String {
        let g = self.inner.lock().unwrap();
        let refused = match &g.role {
            Role::Host { host, .. } => host.rejected,
            Role::Guest { guest } => guest.rejected,
        };
        format!("{refused} datagrams refused")
    }
}

impl Drop for NetHook {
    fn drop(&mut self) {
        if let Some(r) = self.record.as_mut() {
            r.end(self.last);
        }
        // let the last acknowledgements and hashes go out, and tell the other end, before the socket closes
        self.inner.lock().unwrap().leaving = true;
        std::thread::sleep(Duration::from_millis(400));
        self.inner.lock().unwrap().done = true;
    }
}

/// The date and time of now, UTC, as digits: the record's name is made of the local clock and the slot alone.
fn stamp() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = (s / 86400, s % 86400);
    // days since 1970-01-01 to a civil date (the usual algorithm on eras of 400 years)
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// What a guest has when the host has welcomed it and sent the match.
struct Joined {
    guest: Guest<SocketAddr>,
    slot: u8,
    config: [u8; 32],
    delay: u32,
    hash_every: u32,
    text: String,
}

/// A guest's join, before it loads anything (sections 5.4 and 7): `Hello` every 250 ms for 20 s until the host's `Welcome`, then the
/// match's text a part at a time, checked against the hash the welcome gave.
fn join_host(sock: &UdpSocket, to: SocketAddr, secret: &[u8], slot: u8, own_text: Option<&str>, name: &str, epoch: Instant, a: &Args) -> Result<Joined, String> {
    let nonce = random::<16>();
    let config = own_text.map(|t| *blake3::hash(t.as_bytes()).as_bytes()).unwrap_or([0u8; 32]);
    let hello = Hello { nonce, slot, config, build: build_digest(), data: data_digest(&a.game), name: name.to_string() }.seal(secret);
    sock.set_read_timeout(Some(Duration::from_millis(20))).map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut last: Option<Instant> = None;
    let mut buf = [0u8; 2048];
    let mut heard = false;
    let mut replied = false;
    let mut punched = false;
    let welcome = loop {
        if start.elapsed() > Duration::from_secs(if replied { 60 } else { 20 }) {
            return Err(if heard { "the host's address answers, but not with a welcome" } else { "no answer from the host's address" }.to_string());
        }
        // nothing came back: the host's router lets no stranger in. This machine's address from outside, as a reply code, lets the
        // host send first and so open its router (section 5.4, step 4)
        if !replied && !a.no_stun && start.elapsed() >= Duration::from_millis(a.reply_after_ms) && (!to.ip().is_loopback() || !a.stun.is_empty()) {
            replied = true;
            let servers: Vec<String> = if a.stun.is_empty() { DEFAULT_STUN.iter().map(|s| s.to_string()).collect() } else { a.stun.clone() };
            eprintln!("netplay: no answer yet. To make a reply code, these STUN servers are about to be asked for this machine's address from outside: {}", servers.join(", "));
            eprintln!("netplay: they will see this machine's public IP address and nothing else. --stun HOST:PORT names other servers; --no-stun asks none.");
            let answers: Vec<SocketAddrV4> = stun_probe(sock, &servers).unwrap_or_default().into_iter().flatten().collect();
            sock.set_read_timeout(Some(Duration::from_millis(20))).map_err(|e| e.to_string())?;
            match (answers.first(), secret.try_into()) {
                (Some(mine), Ok(sec)) => {
                    let symmetric = answers.iter().any(|x| x != mine);
                    let code = Invite { addr: *mine.ip(), port: mine.port(), secret: sec, symmetric }.encode();
                    eprintln!("netplay: the reply code, for the host to paste:");
                    eprintln!("    {code}");
                    eprintln!("netplay: it holds this machine's address ({mine}) and the session's secret: send it only the way the invite came.");
                    if symmetric {
                        eprintln!("netplay: this machine's router maps per destination: the host's packets may not find the way back");
                    }
                }
                _ => eprintln!("netplay: no STUN server answered, so there is no reply code to give"),
            }
        }
        if last.map_or(true, |t| t.elapsed() >= Duration::from_millis(250)) {
            last = Some(Instant::now());
            let _ = sock.send_to(&hello, to);
        }
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            heard |= from == to;
            if !punched && packet::open(&mac::hello_key(secret), &buf[..n]).is_ok_and(|p| p.ty == Type::Punch) {
                punched = true;
                eprintln!("netplay: the host's punch arrived from {from}");
            }
            match Welcome::open(secret, &nonce, &buf[..n]) {
                Some(Welcome::Refused(why)) => return Err(format!("the host answered but refused: {}", why.text())),
                Some(w) => break w,
                None => {}
            }
        }
    };
    let Welcome::Joined { nonce: hn, link, slot, config: theirs, text_len, first_tick, delay, hash_every } = welcome else { unreachable!() };
    let text = match own_text {
        Some(t) => t.to_string(),
        None => {
            let mut text: Vec<u8> = Vec::new();
            let mut asked: Option<Instant> = None;
            let since = Instant::now();
            while text.len() < text_len as usize {
                if since.elapsed() > Duration::from_secs(20) {
                    return Err("the host welcomed this peer but did not send the match".to_string());
                }
                let want = (text.len() / join::CHUNK) as u8;
                if asked.map_or(true, |t| t.elapsed() >= Duration::from_millis(100)) {
                    asked = Some(Instant::now());
                    let mut body = nonce.to_vec();
                    body.push(want);
                    let _ = sock.send_to(&hello_packet(secret, Type::Ready, &body), to);
                }
                if let Ok((n, _)) = sock.recv_from(&mut buf) {
                    if let Ok(p) = packet::open(&mac::hello_key(secret), &buf[..n]) {
                        if p.ty == Type::Start && p.body.len() > 16 && p.body[..16] == nonce {
                            if let Some((i, part)) = join::read_chunk(&p.body[16..]) {
                                if i == want {
                                    text.extend_from_slice(part);
                                    asked = None;
                                }
                            }
                        }
                    }
                }
            }
            if text.len() != text_len as usize || *blake3::hash(&text).as_bytes() != theirs {
                return Err("the match the host sent is not the one it named".to_string());
            }
            String::from_utf8(text).map_err(|_| "the match the host sent is not text".to_string())?
        }
    };
    let (to_host, to_guest) = join::link_keys(secret, &nonce, &hn);
    let guest = Guest::new(link, to, to_guest, to_host, first_tick, epoch.elapsed().as_millis() as u64);
    Ok(Joined { guest, slot, config: theirs, delay, hash_every, text })
}

/// A peer that has its place in a match: the hook its match runs under, and what the match is.
pub struct Connected {
    pub hook: NetHook,
    /// the network thread; it ends when the hook is dropped
    pub net: std::thread::JoinHandle<()>,
    /// the match's text, without a `local_player` line
    pub shared: String,
    pub slot: u8,
    pub hash_every: u32,
}

pub enum Start {
    Connected(Box<Connected>),
    /// the join failed: the reason, in the words a match's end is said in
    Failed(String),
}

/// Binds the socket, makes the host's code or joins the host of the code given, and starts the network thread. `a.out` gets the
/// invite, the port and the record.
pub fn connect(a: &Args) -> Result<Start, String> {
    std::fs::create_dir_all(&a.out).map_err(|e| format!("netplay: cannot make {}: {e}", a.out))?;
    let own_text = match &a.scenario_text {
        Some(t) => Some(ls::shared_scenario(t)),
        None => match &a.scenario {
            Some(path) => Some(ls::shared_scenario(&std::fs::read_to_string(path).map_err(|e| format!("netplay: cannot read {path}: {e}"))?)),
            None => None,
        },
    };
    let epoch = Instant::now();
    let (sock, role, secret, shared, slot, delay, hash_every, config);
    if a.host {
        shared = own_text.clone().ok_or("netplay: a host needs a match")?;
        if shared.len() > join::MAX_MATCH_TEXT {
            return Err(format!("netplay: the scenario is longer than a match may be ({} bytes)", join::MAX_MATCH_TEXT));
        }
        check_ai_mod(&shared, a.ai_mod.as_deref()).map_err(|e| format!("netplay: {e}"))?;
        let humans = human_slots(&shared);
        slot = if a.slot == join::ANY_SLOT { *humans.first().ok_or("netplay: the scenario has no slot of a person")? } else { a.slot };
        if !humans.contains(&slot) {
            return Err(format!("netplay: slot {slot} is not a person's in this scenario"));
        }
        if humans.len() < a.players {
            return Err(format!("netplay: the scenario has {} slots of people, and --players is {}", humans.len(), a.players));
        }
        // where the socket listens, and what address the code holds
        let bind_ip = if a.advertise.is_some_and(|ip| ip.is_loopback()) { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        sock = UdpSocket::bind((bind_ip, a.port)).map_err(|e| format!("netplay: cannot bind: {e}"))?;
        let port = sock.local_addr().map_err(|e| e.to_string())?.port();
        let mut symmetric = false;
        let mut keep = None;
        let addr = if let Some(ip) = a.advertise {
            SocketAddrV4::new(ip, port)
        } else if a.lan {
            SocketAddrV4::new(lan_address()?, port)
        } else if a.no_stun {
            return Err("netplay: with --no-stun, say --lan or --advertise IP: the code needs an address".to_string());
        } else {
            let servers: Vec<String> = if a.stun.is_empty() { DEFAULT_STUN.iter().map(|s| s.to_string()).collect() } else { a.stun.clone() };
            // said once, before the first request
            eprintln!("netplay: to learn this machine's address from outside, these STUN servers are about to be asked: {}", servers.join(", "));
            eprintln!("netplay: they will see this machine's public IP address and nothing else. --stun HOST:PORT names other servers; --no-stun asks none.");
            let got = stun_probe_at(&sock, &servers)?;
            let answers: Vec<SocketAddrV4> = got.iter().filter_map(|(_, a)| *a).collect();
            let first = *answers.first().ok_or("netplay: no STUN server answered (is UDP blocked?)")?;
            symmetric = answers.iter().any(|x| *x != first);
            // the servers that answered are asked again while the lobby is open, the one whose answer made the code first
            let answered: Vec<SocketAddr> = got.iter().filter(|(_, a)| a.is_some()).map(|(s, _)| *s).collect();
            keep = Some(Keep { pending: Vec::new(), last: Instant::now(), addr: first, symmetric, asked: 0, servers: answered });
            if symmetric {
                eprintln!("netplay: two servers saw this socket at different addresses: this router maps per destination, and direct play through it will only work for a guest it can reach by a forwarded port");
            }
            first
        };
        let sec: [u8; invite::SECRET] = match &a.secret {
            Some(s) => s[..].try_into().map_err(|_| "netplay: the secret is 10 bytes")?,
            None => random::<{ invite::SECRET }>(),
        };
        let code = Invite { addr: *addr.ip(), port: addr.port(), secret: sec, symmetric }.encode();
        eprintln!("netplay: hosting as slot {slot}, waiting for {} more. The invite code:", a.players - 1);
        if !invite::is_private(*addr.ip()) {
            eprintln!("netplay: if a guest cannot get through, it will show a reply code: paste it here and press Enter.");
        }
        eprintln!("    {code}");
        eprintln!(
            "netplay: the code holds this machine's {} address ({addr}) and the session's secret, readable by anyone who sees it. Give it only to the people invited.",
            if invite::is_private(*addr.ip()) { "private" } else { "public" }
        );
        let _ = std::fs::write(format!("{}/invite.txt", a.out), format!("{code}\n"));
        let _ = std::fs::write(format!("{}/port.txt", a.out), format!("{port}\n"));
        let max_ticks = shared.lines().find_map(|l| l.strip_prefix("ticks ").and_then(|v| v.trim().parse::<u32>().ok())).unwrap_or(0);
        config = *blake3::hash(shared.as_bytes()).as_bytes();
        let mut host = Host::new(1, a.delay, slot);
        if let Some(d) = a.drop_ms {
            host.drop_ms = d;
        }
        secret = sec.to_vec();
        (delay, hash_every) = (a.delay, a.hash_every);
        role = Role::Host {
            host,
            expected: a.players - 1,
            joined: Vec::new(),
            humans,
            text: shared.clone().into_bytes(),
            loaded: false,
            started: None,
            due: Instant::now(),
            paused: false,
            keep,
            typed: {
                // the terminal is read on a thread of its own: a line may never come
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let mut line = String::new();
                    while std::io::stdin().read_line(&mut line).map(|n| n > 0).unwrap_or(false) {
                        if tx.send(std::mem::take(&mut line)).is_err() {
                            break;
                        }
                    }
                });
                rx
            },
            punching: Vec::new(),
            deaf: a.deaf,
            closed: 0,
            max_ticks,
            ready: VecDeque::new(),
        };
    } else {
        // the code, or for the tests an address with the secret given apart
        let mut given = a.join.clone().unwrap_or_default();
        if given.is_empty() {
            eprint!("invite code: ");
            std::io::stdin().read_line(&mut given).map_err(|e| e.to_string())?;
        }
        let (to, sec): (SocketAddr, Vec<u8>) = match given.trim().parse::<SocketAddr>() {
            Ok(addr) => {
                if !addr.ip().is_loopback() {
                    return Err("netplay: an address in place of a code is for tests on this machine; join another machine with its invite code".to_string());
                }
                (addr, a.secret.clone().ok_or("netplay: an address in place of a code needs --secret")?)
            }
            Err(_) => {
                let inv = Invite::decode(&given).map_err(|e| format!("netplay: {}", e.text()))?;
                if inv.symmetric {
                    eprintln!("netplay: the code says the host's router maps per destination: joining works only if the host forwarded its port");
                }
                (SocketAddr::V4(SocketAddrV4::new(inv.addr, inv.port)), inv.secret.to_vec())
            }
        };
        let bind_ip = if to.ip().is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        sock = UdpSocket::bind((bind_ip, 0)).map_err(|e| format!("netplay: cannot bind: {e}"))?;
        eprintln!("netplay: joining the host at {to}");
        let j = match join_host(&sock, to, &sec, a.slot, own_text.as_deref(), &join::clean_name(&a.name), epoch, a) {
            Ok(j) => j,
            Err(why) => {
                // said in the words the match's end is said in, so that one reader serves both
                let msg = format!("lockstep: ended before tick 1: {why}");
                eprintln!("{msg}");
                let _ = std::fs::write(format!("{}/lockstep.txt", a.out), format!("{msg}\n"));
                return Ok(Start::Failed(msg));
            }
        };
        if j.hash_every != a.hash_every {
            eprintln!("netplay: the host hashes every {} ticks; this peer does the same", j.hash_every);
        }
        eprintln!("netplay: joined as slot {}", j.slot);
        if let Err(why) = check_ai_mod(&j.text, a.ai_mod.as_deref()) {
            let msg = format!("lockstep: ended before tick 1: {why}");
            eprintln!("{msg}");
            let _ = std::fs::write(format!("{}/lockstep.txt", a.out), format!("{msg}\n"));
            // the host is told at once, so that it does not wait for this peer to load
            let mut g = j.guest;
            for _ in 0..3 {
                for (to, d) in g.bye() {
                    let _ = sock.send_to(&d, to);
                }
            }
            return Ok(Start::Failed(msg));
        }
        shared = j.text;
        secret = sec;
        (slot, delay, hash_every, config) = (j.slot, j.delay, j.hash_every, j.config);
        role = Role::Guest { guest: j.guest };
    }
    sock.set_read_timeout(Some(Duration::from_millis(2))).map_err(|e| e.to_string())?;
    let inner = Arc::new(Mutex::new(Inner { role, secret, config, build: build_digest(), data: data_digest(&a.game), slot, tick_ms: a.tick_ms, speed: 10, delay, hash_every, epoch, desync: None, failed: None, notes: Vec::new(), done: false, leaving: false, byes: 0, said_paused: false, said_waiting: false }));
    // the network thread owns the socket: it reads, hands each datagram to the session, and sends what the session says
    let net = {
        let inner = inner.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            loop {
                let got = sock.recv_from(&mut buf).ok();
                let mut g = inner.lock().unwrap();
                if g.done {
                    return;
                }
                if let Some((n, from)) = got {
                    // a datagram longer than any packet is dropped unread
                    if n <= packet::MAX_DATAGRAM {
                        g.receive(from, &buf[..n], &sock);
                    }
                }
                g.pump(&sock);
            }
        })
    };
    let replays = format!("{}/replays", a.out);
    std::fs::create_dir_all(&replays).map_err(|e| e.to_string())?;
    let rec_path = format!("{replays}/match-{}-slot{slot}.btmrec", stamp());
    let record = RecordWriter::create(&rec_path, slot, delay, hash_every, &shared)?;
    let _ = std::fs::write(format!("{}/record.txt", a.out), format!("{rec_path}\n"));
    Ok(Start::Connected(Box::new(Connected { hook: NetHook { inner, record: Some(record), last: 0 }, net, shared, slot, hash_every })))
}

/// Says where the program died when it dies of a fault the system raises (an access violation, a stack overflow): the fault, its
/// address, the program's base, the address touched and the thread, on stderr. Without it such an end leaves only an exit status.
#[cfg(windows)]
pub fn install_crash_report() {
    use std::ffi::c_void;
    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        next: *mut Record,
        address: *mut c_void,
        params: u32,
        info: [usize; 15],
    }
    #[repr(C)]
    struct Pointers {
        record: *mut Record,
        context: *mut c_void,
    }
    extern "system" {
        fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*mut Pointers) -> i32) -> *mut c_void;
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }
    unsafe extern "system" fn handler(p: *mut Pointers) -> i32 {
        let r = &*(*p).record;
        // the faults that end a program; anything else is somebody's ordinary exception
        if matches!(r.code, 0xC000_0005 | 0xC000_00FD | 0xC000_001D | 0xC000_0409 | 0xC000_0006) {
            let base = GetModuleHandleW(std::ptr::null()) as usize;
            let at = r.address as usize;
            let what = match r.info[0] {
                0 => "reading",
                1 => "writing",
                _ => "running",
            };
            eprintln!(
                "crash: fault {:#x} at {at:#x} (the program is at {base:#x}: offset {:#x}), {what} address {:#x}, on thread {:?}",
                r.code,
                at.wrapping_sub(base),
                r.info[1],
                std::thread::current().name().unwrap_or("unnamed")
            );
        }
        // let the system go on as it would have
        0
    }
    unsafe {
        AddVectoredExceptionHandler(1, handler);
    }
}

#[cfg(not(windows))]
pub fn install_crash_report() {}
