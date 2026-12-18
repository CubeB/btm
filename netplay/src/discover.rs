//! The sockets of finding games on the local network (`btm_net::discover`, docs/multiplayer-implementation.md 5.8): a host that hosts "on the
//! local network" from the menus answers queries (`Responder`); Select Connection asks while it is open (`Finder`).
//!
//! A query goes to the broadcast address 255.255.255.255 and to this machine's network's (taken as the /24 of its address, when that
//! is a private one) on UDP port `discover::PORT`. Each host listens on that port with the address shared (`SO_REUSEADDR`), so that
//! several on one machine all hear a broadcast, and answers the asker directly, from that port: a guest needs no rule in its firewall
//! but the one that lets the answer to its own query in.
//!
//! Test knob: `BTM_NET_TEST_DISCOVER=127.0.0.1:P[,127.0.0.1:Q...]` stands for the broadcast. A host listens on the first address of
//! the list, a guest asks every one. Only loopback addresses, and not the real port, are taken: a test sends nothing to the network.
use btm_net::discover::{self, Game};
use btm_net::invite::{self, Invite};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often Select Connection asks.
pub const ASK_EVERY: Duration = Duration::from_millis(1000);
/// A game not heard of for this long is taken off the list.
pub const FORGET_AFTER: Duration = Duration::from_millis(3500);
/// The most answers a host sends in a second, to everybody, and its burst.
const ANSWERS_PER_S: f64 = 10.0;
const ANSWER_BURST: f64 = 20.0;
/// A host answers one address at most this often.
const PER_ASKER: Duration = Duration::from_millis(250);
/// The most games the list holds.
pub const MAX_FOUND: usize = 8;

/// Whether this run is a test's: a knob of the tests is set (`BTM_CLIPBOARD_FILE`, `BTM_NET_STUN`, a `BTM_NET_TEST_...`). A test
/// sends nothing to the network: with no discovery knob it neither asks nor answers.
pub fn test_run() -> bool {
    std::env::vars_os().any(|(k, _)| {
        let k = k.to_string_lossy();
        k == "BTM_CLIPBOARD_FILE" || k == "BTM_NET_STUN" || k.starts_with("BTM_NET_TEST_")
    })
}

/// The test knob's addresses: None when it is not set; an error when it names anything but a loopback address and a port other than
/// the real one.
fn knob() -> Option<Result<Vec<SocketAddrV4>, String>> {
    let v = std::env::var("BTM_NET_TEST_DISCOVER").ok()?;
    let mut out = Vec::new();
    for part in v.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        match part.parse::<SocketAddrV4>() {
            Ok(a) if a.ip().is_loopback() && a.port() != 0 && a.port() != discover::PORT => out.push(a),
            _ => return Some(Err(format!("BTM_NET_TEST_DISCOVER: {part:?} is not a loopback address with a port other than {}", discover::PORT))),
        }
    }
    if out.is_empty() {
        return Some(Err("BTM_NET_TEST_DISCOVER names no address".to_string()));
    }
    Some(Ok(out))
}

/// A UDP socket bound to `a` with the address shared (`SO_REUSEADDR`): several hosts on one machine can listen on the port.
pub fn bind_shared(a: SocketAddrV4) -> std::io::Result<UdpSocket> {
    sys::bind_shared(a)
}

#[cfg(windows)]
mod sys {
    use std::io;
    use std::net::{SocketAddrV4, UdpSocket};
    use std::os::windows::io::{FromRawSocket, RawSocket};

    type Socket = usize;
    const INVALID: Socket = !0;
    const AF_INET: i32 = 2;
    const SOCK_DGRAM: i32 = 2;
    const IPPROTO_UDP: i32 = 17;
    const SOL_SOCKET: i32 = 0xffff;
    const SO_REUSEADDR: i32 = 4;
    /// The flags std gives its own sockets: overlapped, not inherited by a child process.
    const FLAGS: u32 = 0x01 | 0x80;

    #[repr(C)]
    struct SockaddrIn {
        family: u16,
        port: u16,
        addr: [u8; 4],
        zero: [u8; 8],
    }

    #[link(name = "ws2_32")]
    extern "system" {
        fn WSASocketW(af: i32, ty: i32, protocol: i32, info: *mut u8, group: u32, flags: u32) -> Socket;
        fn setsockopt(s: Socket, level: i32, name: i32, value: *const u8, len: i32) -> i32;
        fn bind(s: Socket, addr: *const SockaddrIn, len: i32) -> i32;
        fn closesocket(s: Socket) -> i32;
        fn WSAGetLastError() -> i32;
    }

    pub fn bind_shared(a: SocketAddrV4) -> io::Result<UdpSocket> {
        // std starts Winsock with its first socket
        drop(UdpSocket::bind("127.0.0.1:0"));
        unsafe {
            let s = WSASocketW(AF_INET, SOCK_DGRAM, IPPROTO_UDP, std::ptr::null_mut(), 0, FLAGS);
            if s == INVALID {
                return Err(io::Error::from_raw_os_error(WSAGetLastError()));
            }
            let one: i32 = 1;
            let sa = SockaddrIn { family: AF_INET as u16, port: a.port().to_be(), addr: a.ip().octets(), zero: [0; 8] };
            if setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one as *const i32 as *const u8, 4) != 0
                || bind(s, &sa, std::mem::size_of::<SockaddrIn>() as i32) != 0
            {
                let e = io::Error::from_raw_os_error(WSAGetLastError());
                closesocket(s);
                return Err(e);
            }
            Ok(UdpSocket::from_raw_socket(s as RawSocket))
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod sys {
    use std::io;
    use std::net::{SocketAddrV4, UdpSocket};
    use std::os::unix::io::FromRawFd;

    const AF_INET: i32 = 2;
    const SOCK_DGRAM: i32 = 2;
    const SOCK_CLOEXEC: i32 = 0o2000000;
    const SOL_SOCKET: i32 = 1;
    const SO_REUSEADDR: i32 = 2;

    #[repr(C)]
    struct SockaddrIn {
        family: u16,
        port: u16,
        addr: [u8; 4],
        zero: [u8; 8],
    }

    extern "C" {
        fn socket(domain: i32, ty: i32, protocol: i32) -> i32;
        fn setsockopt(fd: i32, level: i32, name: i32, value: *const u8, len: u32) -> i32;
        fn bind(fd: i32, addr: *const SockaddrIn, len: u32) -> i32;
        fn close(fd: i32) -> i32;
    }

    pub fn bind_shared(a: SocketAddrV4) -> io::Result<UdpSocket> {
        unsafe {
            let s = socket(AF_INET, SOCK_DGRAM | SOCK_CLOEXEC, 0);
            if s < 0 {
                return Err(io::Error::last_os_error());
            }
            let one: i32 = 1;
            let sa = SockaddrIn { family: AF_INET as u16, port: a.port().to_be(), addr: a.ip().octets(), zero: [0; 8] };
            if setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one as *const i32 as *const u8, 4) != 0 || bind(s, &sa, std::mem::size_of::<SockaddrIn>() as u32) != 0 {
                let e = io::Error::last_os_error();
                close(s);
                return Err(e);
            }
            Ok(UdpSocket::from_raw_fd(s))
        }
    }
}

/// Elsewhere: the port is not shared (a second host on the machine is not found, and says so).
#[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
mod sys {
    use std::net::{SocketAddrV4, UdpSocket};
    pub fn bind_shared(a: SocketAddrV4) -> std::io::Result<UdpSocket> {
        UdpSocket::bind(a)
    }
}

fn random_u64() -> u64 {
    let mut b = [0u8; 8];
    let _ = getrandom::getrandom(&mut b);
    u64::from_le_bytes(b)
}

// ---- the host's side ------------------------------------------------------------------------------------------------------------

/// A host's listener: it answers each query with what `info` says of the game (None: no answer). Dropped, it tells the guests that
/// asked in the last seconds that the game is gone (an answer with every seat taken, which takes it off their lists) and closes.
pub struct Responder {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// Where it listens.
    pub addr: SocketAddrV4,
}

impl Responder {
    pub fn listen(mut info: Box<dyn FnMut() -> Option<Game> + Send>) -> Result<Responder, String> {
        let addr = match knob() {
            Some(Ok(v)) => v[0],
            Some(Err(e)) => return Err(e),
            None if test_run() => return Err("a test sets no BTM_NET_TEST_DISCOVER: nothing is listened for".to_string()),
            None => SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, discover::PORT),
        };
        let sock = bind_shared(addr).map_err(|e| format!("cannot listen on UDP port {}: {e}", addr.port()))?;
        sock.set_read_timeout(Some(Duration::from_millis(100))).map_err(|e| e.to_string())?;
        let own = crate::lan_address().ok();
        let stop = Arc::new(AtomicBool::new(false));
        let st = stop.clone();
        let thread = std::thread::Builder::new()
            .name("discover-answer".into())
            .spawn(move || {
                let mut buf = [0u8; 512];
                let mut tokens = ANSWER_BURST;
                let mut last_fill = Instant::now();
                // who asked lately: the address, the number of its last query, when
                let mut askers: Vec<(SocketAddr, u64, Instant)> = Vec::new();
                let mut last_game: Option<Game> = None;
                let mut answered = 0u64;
                while !st.load(Ordering::SeqCst) {
                    let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
                    let Some(nonce) = discover::read_query(&buf[..n]) else { continue };
                    if !on_this_network(from, own) {
                        continue;
                    }
                    let now = Instant::now();
                    tokens = (tokens + now.duration_since(last_fill).as_secs_f64() * ANSWERS_PER_S).min(ANSWER_BURST);
                    last_fill = now;
                    askers.retain(|(_, _, t)| now.duration_since(*t) < Duration::from_secs(4));
                    if askers.iter().any(|(a, _, t)| *a == from && now.duration_since(*t) < PER_ASKER) || tokens < 1.0 {
                        continue;
                    }
                    let Some(g) = info() else { continue };
                    let Some(d) = discover::answer(nonce, &g) else { continue };
                    tokens -= 1.0;
                    let _ = sock.send_to(&d, from);
                    answered += 1;
                    if answered == 1 {
                        eprintln!("netplay: answered a query from {from} on the local network");
                    }
                    askers.retain(|(a, _, _)| *a != from);
                    if askers.len() >= 32 {
                        askers.remove(0);
                    }
                    askers.push((from, nonce, now));
                    last_game = Some(g);
                }
                // the game is gone: those who asked lately take it off their lists now, not when they stop hearing of it
                if let Some(g) = last_game {
                    let gone = Game { taken: g.total, ..g };
                    for (a, nonce, _) in &askers {
                        if let Some(d) = discover::answer(*nonce, &gone) {
                            let _ = sock.send_to(&d, a);
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        eprintln!("netplay: answering queries for games on the local network on UDP {addr}");
        Ok(Responder { stop, thread: Some(thread), addr })
    }
}

impl Drop for Responder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

// ---- the guest's side -----------------------------------------------------------------------------------------------------------

/// Whether a query comes from the local network: a private, link-local or loopback address, or one in the /24 of this machine's own
/// (a network numbered with public addresses). The answer carries the invite code, secret and all, so nobody farther off gets one.
fn on_this_network(from: SocketAddr, own: Option<Ipv4Addr>) -> bool {
    let SocketAddr::V4(a) = from else { return false };
    invite::is_private(*a.ip()) || own.is_some_and(|o| o.octets()[..3] == a.ip().octets()[..3])
}

/// A game on the list.
#[derive(Clone, Debug)]
pub struct Found {
    /// Its number on this list: it never changes, and the list is in its order.
    pub id: u32,
    pub game: Game,
    from: SocketAddr,
    seen: Instant,
}

/// Where a query goes: the knob's addresses, or the broadcast addresses.
fn destinations() -> Result<(Vec<SocketAddrV4>, bool), String> {
    match knob() {
        Some(Ok(v)) => Ok((v, true)),
        Some(Err(e)) => Err(e),
        None if test_run() => Err("a test sets no BTM_NET_TEST_DISCOVER: no query is sent".to_string()),
        None => {
            let mut v = vec![SocketAddrV4::new(Ipv4Addr::BROADCAST, discover::PORT)];
            // this network's own broadcast address, taken as the /24 of this machine's address: some systems send the one above
            // out of one interface only
            if let Ok(ip) = crate::lan_address() {
                if ip.is_private() {
                    let o = ip.octets();
                    v.push(SocketAddrV4::new(Ipv4Addr::new(o[0], o[1], o[2], 255), discover::PORT));
                }
            }
            Ok((v, false))
        }
    }
}

/// Select Connection's search: it asks every `ASK_EVERY` while somebody looks at the list (`games` was called in the last 3 seconds)
/// and keeps the games that answer. Dropped, it stops.
pub struct Finder {
    list: Arc<Mutex<Vec<Found>>>,
    looked: Arc<Mutex<Instant>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Finder {
    pub fn start() -> Finder {
        let list = Arc::new(Mutex::new(Vec::<Found>::new()));
        let looked = Arc::new(Mutex::new(Instant::now()));
        let stop = Arc::new(AtomicBool::new(false));
        let (l2, k2, s2) = (list.clone(), looked.clone(), stop.clone());
        let thread = std::thread::Builder::new().name("discover-ask".into()).spawn(move || ask(l2, k2, s2)).ok();
        Finder { list, looked, stop, thread }
    }

    /// The games on the list, in the order they were first heard of.
    pub fn games(&self) -> Vec<Found> {
        *self.looked.lock().unwrap() = Instant::now();
        self.list.lock().unwrap().clone()
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A game's line in the log, for a test to read.
fn said(g: &Game) -> String {
    format!("{}'s game ({}, {}/{})", if g.name.is_empty() { "A player" } else { &g.name }, g.map, g.taken, g.total)
}

fn ask(list: Arc<Mutex<Vec<Found>>>, looked: Arc<Mutex<Instant>>, stop: Arc<AtomicBool>) {
    let (dests, test) = match destinations() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("menu: games on the local network are not looked for: {e}");
            return;
        }
    };
    let bind_ip = if test { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let sock = match UdpSocket::bind((bind_ip, 0)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("menu: games on the local network are not looked for: {e}");
            return;
        }
    };
    if !test {
        let _ = sock.set_broadcast(true);
    }
    let _ = sock.set_read_timeout(Some(Duration::from_millis(100)));
    let mut next_id = 1u32;
    let mut asked: Option<Instant> = None;
    // the numbers of the last three queries: an answer must carry one
    let mut nonces = [0u64; 3];
    let mut buf = [0u8; 512];
    while !stop.load(Ordering::SeqCst) {
        let now = Instant::now();
        let watched = now.duration_since(*looked.lock().unwrap()) < Duration::from_secs(3);
        if watched && asked.map_or(true, |t| now.duration_since(t) >= ASK_EVERY) {
            asked = Some(now);
            nonces.rotate_right(1);
            nonces[0] = random_u64();
            let q = discover::query(nonces[0]);
            for d in &dests {
                let _ = sock.send_to(&q, d);
            }
        }
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            let SocketAddr::V4(src) = from else { continue };
            if test && !src.ip().is_loopback() {
                continue;
            }
            if let Some((nonce, mut g)) = discover::read_answer(&buf[..n]) {
                if nonce != 0 && nonces.contains(&nonce) {
                    // the game is joined at the address its answer came from: one this machine reaches
                    if let Ok(mut inv) = Invite::decode(&g.code) {
                        if !src.ip().is_unspecified() && !src.ip().is_broadcast() && !src.ip().is_multicast() {
                            inv.addr = *src.ip();
                            g.code = inv.encode();
                        }
                    }
                    let mut l = list.lock().unwrap();
                    let i = l.iter().position(|f| f.from == from);
                    let full = g.taken >= g.total;
                    match i {
                        // the same game: what it says now
                        Some(i) if l[i].game.code == g.code => {
                            if full {
                                eprintln!("menu: {} is off the list: it is full, has begun or was closed", said(&l[i].game));
                                l.remove(i);
                            } else {
                                if l[i].game != g {
                                    eprintln!("menu: found {}", said(&g));
                                }
                                l[i].game = g;
                                l[i].seen = Instant::now();
                            }
                        }
                        // another game of the same host: the old one is gone
                        _ => {
                            if let Some(i) = i {
                                eprintln!("menu: {} is off the list: the host has another game", said(&l[i].game));
                                l.remove(i);
                            }
                            if !full && l.len() < MAX_FOUND {
                                eprintln!("menu: found {}", said(&g));
                                l.push(Found { id: next_id, game: g, from, seen: Instant::now() });
                                next_id += 1;
                            }
                        }
                    }
                }
            }
        }
        let mut l = list.lock().unwrap();
        l.retain(|f| {
            let keep = f.seen.elapsed() < FORGET_AFTER;
            if !keep {
                eprintln!("menu: {} is off the list: no answer", said(&f.game));
            }
            keep
        });
    }
}

#[cfg(test)]
mod tests {
    use super::on_this_network;
    use std::net::{Ipv4Addr, SocketAddr};

    #[test]
    fn only_the_local_network_is_answered() {
        let at = |a: [u8; 4]| SocketAddr::from((Ipv4Addr::from(a), 40000));
        let own = Some(Ipv4Addr::new(130, 1, 2, 3));
        for a in [[192, 168, 1, 9], [10, 0, 0, 2], [172, 16, 5, 5], [169, 254, 1, 1], [127, 0, 0, 1], [130, 1, 2, 200]] {
            assert!(on_this_network(at(a), own), "{a:?}");
        }
        for a in [[8, 8, 8, 8], [130, 1, 3, 4]] {
            assert!(!on_this_network(at(a), own), "{a:?}");
        }
        assert!(!on_this_network(at([130, 1, 2, 200]), None));
    }
}
