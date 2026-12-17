//! `btm-netplay`: a headless peer of a multiplayer match (docs/multiplayer-plan.md, milestone 3).
//!
//! It plays a scenario with no presentation module under a lockstep hook that speaks `btm-net` over one UDP socket. Each peer is given
//! the same scenario and gives only the scripted orders of its own slot; the others' arrive in the host's bundles.
//!
//! ```text
//! btm-netplay --game DIR --out DIR --slot N --secret HEX --host --players N [--port P] scenario.txt
//! btm-netplay --game DIR --out DIR --slot N --secret HEX --join 127.0.0.1:PORT scenario.txt
//! btm-netplay --game DIR --out DIR --replay FILE [--slot N]
//!     [--tick-ms N] [--delay N] [--hash-every N] [--drop-ms N] [--name S] [--poke TICK]
//! ```
//!
//! This milestone speaks to this machine only: the socket is bound to 127.0.0.1 and `--join` takes a loopback address. The invite
//! code, STUN and addresses of other machines are milestone 5's; the secret is given as hex here in the code's place.
use btm_net::join::{self, Hello, Refusal, Welcome};
use btm_net::msg::Verdict;
use btm_net::packet::{self, Type};
use btm_net::session::{Event, Guest, Host};
use engine_core::play::lockstep_hook::{self as ls, Cmd, Command, Gate, HeadlessOpts, Lockstep, Originate, RecordWriter};
use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Args {
    game: String,
    out: String,
    scenario: Option<String>,
    slot: u8,
    secret: Vec<u8>,
    host: bool,
    players: usize,
    port: u16,
    join: Option<SocketAddr>,
    replay: Option<String>,
    tick_ms: u64,
    delay: u32,
    hash_every: u32,
    drop_ms: Option<u64>,
    name: String,
    poke: Option<u32>,
}

const USAGE: &str = "usage: btm-netplay --game DIR --out DIR --slot N --secret HEX (--host --players N [--port P] | --join 127.0.0.1:PORT) scenario.txt\n       btm-netplay --game DIR --out DIR --replay FILE";

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

fn parse_args(v: &[String]) -> Result<Args, String> {
    let mut a = Args {
        game: String::new(),
        out: String::new(),
        scenario: None,
        slot: 255,
        secret: Vec::new(),
        host: false,
        players: 2,
        port: 0,
        join: None,
        replay: None,
        tick_ms: 33,
        delay: 2,
        hash_every: 30,
        drop_ms: None,
        name: String::new(),
        poke: None,
    };
    let mut slot_given = false;
    let mut it = v.iter();
    while let Some(opt) = it.next() {
        let mut val = || -> Result<String, String> { it.next().cloned().ok_or_else(|| format!("{opt} needs a value")) };
        let num = |s: String| s.parse::<u64>().map_err(|_| format!("{s} is not a number"));
        match opt.as_str() {
            "--game" => a.game = val()?,
            "--out" => a.out = val()?,
            "--slot" => {
                a.slot = num(val()?)?.min(255) as u8;
                slot_given = true;
            }
            "--secret" => a.secret = unhex(&val()?).ok_or("--secret is hex")?,
            "--host" => a.host = true,
            "--players" => a.players = num(val()?)? as usize,
            "--port" => a.port = num(val()?)?.min(65535) as u16,
            "--join" => a.join = Some(val()?.parse::<SocketAddr>().map_err(|_| "--join takes ADDRESS:PORT".to_string())?),
            "--replay" => a.replay = Some(val()?),
            "--tick-ms" => a.tick_ms = num(val()?)?.max(1),
            "--delay" => a.delay = num(val()?)?.min(60) as u32,
            "--hash-every" => a.hash_every = num(val()?)?.clamp(1, 100_000) as u32,
            "--drop-ms" => a.drop_ms = Some(num(val()?)?),
            "--name" => a.name = val()?,
            "--poke" => a.poke = Some(num(val()?)? as u32),
            s if s.starts_with("--") => return Err(format!("unknown option {s}
{USAGE}")),
            s => a.scenario = Some(s.to_string()),
        }
    }
    if a.game.is_empty() || a.out.is_empty() {
        return Err(USAGE.to_string());
    }
    if a.replay.is_some() {
        return Ok(a);
    }
    if a.scenario.is_none() || !slot_given || a.host == a.join.is_some() {
        return Err(USAGE.to_string());
    }
    if a.slot >= 10 {
        return Err("--slot is 0 to 9".to_string());
    }
    // 80 bits, as the invite code will carry
    if a.secret.len() < 10 {
        return Err("--secret is at least 10 bytes (20 hex digits)".to_string());
    }
    if a.host && !(2..=10).contains(&a.players) {
        return Err("--players is 2 to 10".to_string());
    }
    if let Some(j) = a.join {
        if !j.ip().is_loopback() {
            return Err("this milestone joins a host on this machine only (a loopback address)".to_string());
        }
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

enum Role {
    Host {
        host: Host<SocketAddr>,
        /// the guests still awaited before the clock starts
        expected: usize,
        /// each guest that joined: its nonce, the host's, its link, its slot
        joined: Vec<([u8; 16], [u8; 16], u64, u8)>,
        humans: Vec<u8>,
        started: Option<Instant>,
        closed: u32,
        max_ticks: u32,
        /// the bundles closed and not yet played by this machine
        ready: VecDeque<(u32, Vec<Command>)>,
    },
    Joining {
        nonce: [u8; 16],
        to: SocketAddr,
        since: Instant,
        last_hello: Option<Instant>,
        /// commands given before the join is done
        early: Vec<Vec<u8>>,
    },
    Guest {
        guest: Guest<SocketAddr>,
    },
}

struct Inner {
    role: Role,
    secret: Vec<u8>,
    config: [u8; 32],
    slot: u8,
    name: String,
    tick_ms: u64,
    delay: u32,
    hash_every: u32,
    epoch: Instant,
    desync: Option<u32>,
    failed: Option<String>,
    notes: Vec<String>,
    done: bool,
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
            Role::Host { host, expected, joined, humans, started, .. } => {
                if matches!(packet::peek(d), Ok((Type::Hello, _))) {
                    let answer = match Hello::open(&self.secret, d) {
                        // no answer to what is not tagged with the secret
                        Err(None) => return,
                        Err(Some(why)) => Some(([0u8; 16], Welcome::Refused(why))),
                        Ok(h) => {
                            let w = if let Some((_, hn, link, _)) = joined.iter().find(|j| j.0 == h.nonce) {
                                // the same hello again: the same welcome
                                Welcome::Joined { nonce: *hn, link: *link, first_tick: 1, delay: self.delay, hash_every: self.hash_every }
                            } else if h.config != self.config {
                                Welcome::Refused(Refusal::Config)
                            } else if started.is_some() || joined.len() >= *expected {
                                Welcome::Refused(Refusal::Closed)
                            } else if h.slot == self.slot || !humans.contains(&h.slot) || joined.iter().any(|j| j.3 == h.slot) {
                                Welcome::Refused(Refusal::Slot)
                            } else {
                                let (hn, link) = (random::<16>(), u64::from_le_bytes(random::<8>()));
                                let (to_host, to_guest) = join::link_keys(&self.secret, &h.nonce, &hn);
                                host.add_link(h.slot, link, from, to_host, to_guest, now);
                                joined.push((h.nonce, hn, link, h.slot));
                                self.notes.push(format!("netplay: slot {} joined as {:?}", h.slot, h.name));
                                Welcome::Joined { nonce: hn, link, first_tick: 1, delay: self.delay, hash_every: self.hash_every }
                            };
                            Some((h.nonce, w))
                        }
                    };
                    if let Some((nonce, w)) = answer {
                        let _ = sock.send_to(&w.seal(&self.secret, &nonce), from);
                    }
                    return;
                }
                host.receive(&from, d, now);
            }
            Role::Joining { nonce, to, early, .. } => {
                match Welcome::open(&self.secret, nonce, d) {
                    Some(Welcome::Joined { nonce: hn, link, first_tick, delay, hash_every }) => {
                        if hash_every != self.hash_every {
                            self.failed = Some(format!("the host hashes every {hash_every} ticks and this peer every {}", self.hash_every));
                            return;
                        }
                        self.delay = delay;
                        let (to_host, to_guest) = join::link_keys(&self.secret, nonce, &hn);
                        let mut guest = Guest::new(link, *to, to_guest, to_host, first_tick, now);
                        for c in early.drain(..) {
                            guest.submit(c);
                        }
                        self.notes.push(format!("netplay: joined as slot {}", self.slot));
                        self.role = Role::Guest { guest };
                    }
                    Some(Welcome::Refused(why)) => self.failed = Some(format!("the host answered but refused: {}", why.text())),
                    None => {}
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
            Role::Host { host, expected, joined, started, closed, max_ticks, ready, .. } => {
                if started.is_none() && joined.len() >= *expected {
                    *started = Some(Instant::now());
                    self.notes.push(format!("netplay: every player has joined; the match starts, a tick every {} ms, delay {}", self.tick_ms, self.delay));
                }
                if let Some(t0) = started {
                    let due = (t0.elapsed().as_millis() as u64 / self.tick_ms) as u32 + 1;
                    let mut n = 0;
                    // never more than five in one go, and not far ahead of what this machine has played
                    while *closed < due.min(*max_ticks) && n < 5 && ready.len() < 300 && host.stalled().is_none() {
                        let (t, b) = host.close_tick();
                        ready.push_back((t, decode(&b)));
                        *closed = t;
                        n += 1;
                    }
                }
                for e in host.take_events() {
                    match e {
                        Event::Desync { tick, hashes } => {
                            self.desync.get_or_insert(tick);
                            let h: Vec<String> = hashes.iter().map(|(s, v)| format!("slot {s} {v:016x}")).collect();
                            self.notes.push(format!("netplay: desync at tick {tick}: {}", h.join(", ")));
                        }
                        Event::Dropped { slot, tick, why } => self.notes.push(format!("netplay: slot {slot} is dropped ({why}); it leaves in the bundle of tick {tick} or the next with room")),
                    }
                }
                for (to, d) in host.poll(now) {
                    let _ = sock.send_to(&d, to);
                }
            }
            Role::Joining { nonce, to, since, last_hello, .. } => {
                if since.elapsed() > Duration::from_secs(20) {
                    self.failed = Some("no answer from the host's address".to_string());
                } else if last_hello.map_or(true, |t| t.elapsed() >= Duration::from_millis(250)) {
                    *last_hello = Some(Instant::now());
                    let h = Hello { nonce: *nonce, slot: self.slot, config: self.config, name: self.name.clone() };
                    let _ = sock.send_to(&h.seal(&self.secret), *to);
                }
            }
            Role::Guest { guest } => {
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
struct NetHook {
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
            Role::Joining { early, .. } => early.push(w),
            Role::Guest { guest } => {
                if !guest.submit(w) {
                    eprintln!("netplay: an order is dropped: too many wait for the host");
                }
            }
        }
    }

    fn gate(&mut self, next_tick: u32) -> Gate {
        let mut g = self.inner.lock().unwrap();
        if let Some(why) = &g.failed {
            return Gate::Ended(why.clone());
        }
        let got = match &mut g.role {
            Role::Host { ready, .. } => match ready.front() {
                Some((t, _)) if *t == next_tick => ready.pop_front().map(|(_, c)| c),
                _ => None,
            },
            Role::Joining { .. } => None,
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
            None => Gate::Wait,
        }
    }

    fn hash(&mut self, tick: u32, sync: u64) {
        if let Some(r) = self.record.as_mut() {
            r.hash(tick, sync);
        }
        let mut g = self.inner.lock().unwrap();
        match &mut g.role {
            Role::Host { host, .. } => host.hash(tick, sync),
            Role::Guest { guest } => guest.hash(tick, sync),
            Role::Joining { .. } => {}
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
            Role::Joining { .. } => 0,
        };
        format!("{refused} datagrams refused")
    }
}

impl Drop for NetHook {
    fn drop(&mut self) {
        if let Some(r) = self.record.as_mut() {
            r.end(self.last);
        }
        // let the last acknowledgements and hashes go out before the socket closes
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

fn run(a: Args) -> Result<i32, String> {
    std::fs::create_dir_all(&a.out).map_err(|e| format!("netplay: cannot make {}: {e}", a.out))?;
    std::env::set_var("CORE_NOPRES", "1");
    let scenario_out = format!("{}/scenario.txt", a.out);
    if let Some(file) = &a.replay {
        // a record played with no network: the core's own replay hook checks every sync hash
        let rec = ls::read_record(file)?;
        std::fs::write(&scenario_out, format!("{}local_player {}\n", rec.scenario, if a.slot < 10 { a.slot } else { rec.slot })).map_err(|e| e.to_string())?;
        std::env::set_var("CORE_LOCKSTEP", format!("replay:{file}"));
        engine_core::play::run(&["--game".to_string(), a.game.clone(), scenario_out, "--out".to_string(), a.out.clone()]);
        let msg = std::fs::read_to_string(format!("{}/lockstep.txt", a.out)).unwrap_or_default();
        return Ok(if msg.contains("desync") || !msg.contains("reached tick") { 3 } else { 0 });
    }
    std::env::remove_var("CORE_LOCKSTEP");
    let path = a.scenario.clone().unwrap_or_default();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("netplay: cannot read {path}: {e}"))?;
    let shared = ls::shared_scenario(&text);
    let humans = human_slots(&shared);
    if !humans.contains(&a.slot) {
        return Err(format!("netplay: slot {} is not a person's in this scenario", a.slot));
    }
    let max_ticks = shared.lines().find_map(|l| l.strip_prefix("ticks ").and_then(|v| v.trim().parse::<u32>().ok())).unwrap_or(0);
    let config = *blake3::hash(shared.as_bytes()).as_bytes();
    std::fs::write(&scenario_out, format!("{shared}local_player {}\n", a.slot)).map_err(|e| e.to_string())?;

    // one socket for everything, on this machine only
    let sock = UdpSocket::bind(("127.0.0.1", if a.host { a.port } else { 0 })).map_err(|e| format!("netplay: cannot bind: {e}"))?;
    sock.set_read_timeout(Some(Duration::from_millis(2))).map_err(|e| e.to_string())?;
    let port = sock.local_addr().map_err(|e| e.to_string())?.port();
    let role = if a.host {
        eprintln!("netplay: hosting on 127.0.0.1:{port} as slot {}, waiting for {} more", a.slot, a.players - 1);
        let _ = std::fs::write(format!("{}/port.txt", a.out), format!("{port}\n"));
        let mut host = Host::new(1, a.delay, a.slot);
        if let Some(d) = a.drop_ms {
            host.drop_ms = d;
        }
        Role::Host { host, expected: a.players - 1, joined: Vec::new(), humans, started: None, closed: 0, max_ticks, ready: VecDeque::new() }
    } else {
        Role::Joining { nonce: random::<16>(), to: a.join.unwrap(), since: Instant::now(), last_hello: None, early: Vec::new() }
    };
    let inner = Arc::new(Mutex::new(Inner {
        role,
        secret: a.secret.clone(),
        config,
        slot: a.slot,
        name: join::clean_name(&a.name),
        tick_ms: a.tick_ms,
        delay: a.delay,
        hash_every: a.hash_every,
        epoch: Instant::now(),
        desync: None,
        failed: None,
        notes: Vec::new(),
        done: false,
    }));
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
    let rec_path = format!("{replays}/match-{}-slot{}.btmrec", stamp(), a.slot);
    let record = RecordWriter::create(&rec_path, a.slot, a.delay, a.hash_every, &shared)?;
    let _ = std::fs::write(format!("{}/record.txt", a.out), format!("{rec_path}\n"));
    ls::install(
        Box::new(NetHook { inner: inner.clone(), record: Some(record), last: 0 }),
        HeadlessOpts { originate: Originate::Own, hash_every: a.hash_every, poke: a.poke, dump_dir: Some(a.out.clone()) },
    );
    engine_core::play::run(&["--game".to_string(), a.game.clone(), scenario_out, "--out".to_string(), a.out.clone()]);
    let _ = net.join();
    let msg = std::fs::read_to_string(format!("{}/lockstep.txt", a.out)).unwrap_or_default();
    Ok(if msg.contains("desync") {
        3
    } else if msg.contains("reached tick") {
        0
    } else {
        4
    })
}

fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    let code = match parse_args(&v).and_then(run) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            2
        }
    };
    std::process::exit(code);
}
