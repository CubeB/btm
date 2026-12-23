//! The tests of docs/multiplayer-implementation.md, section 9.2, that need no socket.
use crate::mac::{self, Key};
use crate::msg::{self, Bundle, Bundles, Command, Input, State, Verdict};
use crate::packet::{self, Reject, Type, Window};
use crate::reliable::{Inbox, Outbox};
use crate::sequencer::{Sequencer, LEAVE, MAX_PER_SLOT};
use crate::session::{Event, Guest, Host};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A seeded generator, so that a failing run can be run again.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.next() as u8).collect()
    }
}

fn key(n: u8) -> Key {
    [n; 32]
}

const TYPES: [Type; 15] = [
    Type::Hello,
    Type::Welcome,
    Type::Lobby,
    Type::Ready,
    Type::Start,
    Type::Loaded,
    Type::Input,
    Type::Bundles,
    Type::State,
    Type::Verdict,
    Type::Ping,
    Type::Pong,
    Type::Punch,
    Type::Bye,
    Type::Seat,
];

// ---- mac

#[test]
fn keys_differ_by_secret_nonce_and_direction() {
    let (g, h, s) = ([1u8; 16], [2u8; 16], [3u8; 32]);
    let a = mac::link_key(b"0123456789", &g, &h, &s, true);
    assert_ne!(a, mac::link_key(b"0123456789", &g, &h, &s, false));
    assert_ne!(a, mac::link_key(b"0123456780", &g, &h, &s, true));
    assert_ne!(a, mac::link_key(b"0123456789", &[9u8; 16], &h, &s, true));
    assert_ne!(a, mac::link_key(b"0123456789", &g, &[9u8; 16], &s, true));
    assert_ne!(a, mac::link_key(b"0123456789", &g, &h, &[4u8; 32], true));
    assert_ne!(a, mac::hello_key(b"0123456789"));
    assert_eq!(a, mac::link_key(b"0123456789", &g, &h, &s, true));
    // both ends of the exchange share the same value; a key of small order is refused
    let (gs, hs) = ([0x11u8; 32], [0x22u8; 32]);
    let (gp, hp) = (mac::dh_public(&gs), mac::dh_public(&hs));
    assert_eq!(mac::dh_shared(&gs, &hp), mac::dh_shared(&hs, &gp));
    assert!(mac::dh_shared(&gs, &hp).is_some());
    assert_eq!(mac::dh_shared(&gs, &[0u8; 32]), None);
    let mut one = [0u8; 32];
    one[0] = 1;
    assert_eq!(mac::dh_shared(&gs, &one), None);
    let t = mac::tag(&a, b"data");
    assert!(mac::tag_ok(&a, b"data", &t));
    assert!(!mac::tag_ok(&a, b"datb", &t));
    assert!(!mac::tag_ok(&key(3), b"data", &t));
    assert!(!mac::tag_ok(&a, b"data", &t[..7]));
}

// ---- packet

#[test]
fn a_packet_of_every_type_round_trips() {
    for (i, ty) in TYPES.iter().enumerate() {
        let body: Vec<u8> = (0..i * 7).map(|x| x as u8).collect();
        let d = packet::seal(&key(1), *ty, 0x1122334455667788, 42 + i as u64, &body).unwrap();
        let p = packet::open(&key(1), &d).unwrap();
        assert_eq!((p.ty, p.link, p.number, p.body), (*ty, 0x1122334455667788, 42 + i as u64, &body[..]));
        assert_eq!(packet::peek(&d), Ok((*ty, 0x1122334455667788)));
    }
    assert_eq!(TYPES.iter().filter(|t| Type::from_u8(**t as u8) == Some(**t)).count(), 15);
    assert_eq!(Type::from_u8(0), None);
    assert_eq!(Type::from_u8(16), None);
}

#[test]
fn a_packet_that_was_changed_cut_or_made_by_another_is_refused() {
    let d = packet::seal(&key(1), Type::Input, 7, 1, b"some body").unwrap();
    assert_eq!(packet::open(&key(2), &d), Err(Reject::Tag));
    // every bit of it
    for i in 0..d.len() * 8 {
        let mut e = d.clone();
        e[i / 8] ^= 1 << (i % 8);
        assert!(packet::open(&key(1), &e).is_err(), "bit {i}");
    }
    // every prefix, and one byte more
    for n in 0..d.len() {
        assert!(packet::open(&key(1), &d[..n]).is_err(), "prefix {n}");
    }
    let mut longer = d.clone();
    longer.push(0);
    assert!(packet::open(&key(1), &longer).is_err());
    // sizes
    assert!(packet::seal(&key(1), Type::Input, 7, 1, &vec![0; packet::MAX_BODY]).is_some());
    assert!(packet::seal(&key(1), Type::Input, 7, 1, &vec![0; packet::MAX_BODY + 1]).is_none());
    assert_eq!(packet::peek(&vec![0; packet::MAX_DATAGRAM + 1]), Err(Reject::Size));
    assert_eq!(packet::peek(&[]), Err(Reject::Size));
    let mut e = d.clone();
    e[0] = b'x';
    assert_eq!(packet::peek(&e), Err(Reject::Magic));
    let mut e = d.clone();
    e[2] = 9;
    assert_eq!(packet::peek(&e), Err(Reject::Version));
    let mut e = d;
    e[3] = 200;
    assert_eq!(packet::peek(&e), Err(Reject::Type));
}

#[test]
fn a_packet_number_is_taken_once() {
    let mut w = Window::default();
    assert!(w.accept(5));
    assert!(!w.accept(5));
    assert!(w.accept(7));
    assert!(w.accept(6));
    assert!(!w.accept(6));
    assert!(!w.accept(7));
    assert!(w.accept(4));
    assert!(w.accept(100));
    // within 64 below the highest and not yet taken; then too old
    assert!(w.accept(37));
    assert!(!w.accept(37));
    assert!(!w.accept(36));
    assert!(!w.accept(5));
    assert!(w.accept(10_000));
    assert!(!w.accept(100));
    // in order, every one is new, and each is refused the second time
    let mut w = Window::default();
    for n in 0..1000 {
        assert!(w.accept(n));
        assert!(!w.accept(n));
        if n > 3 {
            assert!(!w.accept(n - 3));
        }
    }
}

#[test]
fn nothing_random_is_a_packet_or_makes_a_decoder_fail() {
    let mut r = Rng(0x9e3779b97f4a7c15);
    for _ in 0..20_000 {
        let n = r.below(80) as usize;
        let mut b = r.bytes(n);
        // half of them with a plausible start, to get past the first tests
        if r.below(2) == 0 && b.len() >= 4 {
            b[0..2].copy_from_slice(&packet::MAGIC);
            b[2] = packet::VERSION;
            b[3] = 1 + r.below(14) as u8;
        }
        assert!(packet::open(&key(1), &b).is_err());
        let _ = packet::peek(&b);
        let _ = Input::decode(&b);
        let _ = Bundles::decode(&b);
        let _ = State::decode(&b);
        let _ = Verdict::decode(&b);
        let _ = msg::decode_time(&b);
    }
}

// ---- bodies

fn cmd(slot: u8, n: u32) -> Command {
    let mut c = vec![0xc0, slot];
    c.extend_from_slice(&n.to_le_bytes());
    c
}

#[test]
fn bodies_round_trip_and_no_cut_body_is_taken() {
    let input = Input { ack_tick: 77, first: 5, cmds: vec![cmd(1, 5), cmd(1, 6), vec![9; msg::MAX_COMMAND]] };
    let (b, n) = Input::encode(input.ack_tick, input.first, &input.cmds, packet::MAX_BODY);
    assert_eq!(n, 3);
    assert_eq!(Input::decode(&b), Some(input));
    for k in 0..b.len() {
        assert_eq!(Input::decode(&b[..k]), None, "input cut at {k}");
    }

    let e = Bundle::default();
    let full = Bundle(vec![(0, cmd(0, 1)), (0, cmd(0, 2)), (3, cmd(3, 1))]);
    let list = [&e, &e, &full, &e, &full, &e, &e, &e];
    let (b, n) = Bundles::encode(4, 900, 893, &list, packet::MAX_BODY);
    assert_eq!(n, 8);
    let m = Bundles::decode(&b).unwrap();
    assert_eq!((m.ack_cmd, m.host_tick, m.first), (4, 900, 893));
    assert_eq!(m.bundles, list.iter().map(|b| (*b).clone()).collect::<Vec<_>>());
    for k in 0..b.len() {
        assert_eq!(Bundles::decode(&b[..k]), None, "bundles cut at {k}");
    }
    // a run of empty bundles costs four bytes whatever its length
    let empties: Vec<&Bundle> = (0..900).map(|_| &e).collect();
    let (b, n) = Bundles::encode(0, 900, 1, &empties, packet::MAX_BODY);
    assert_eq!((n, b.len()), (900, 14 + 4));
    assert_eq!(Bundles::decode(&b).unwrap().bundles.len(), 900);

    let state = State { tick: 300, pause_rev: 2, paused: true, ack: 9, first: 4, hashes: vec![(270, 1), (300, u64::MAX)] };
    let b = state.encode();
    assert_eq!(State::decode(&b), Some(state));
    for k in 0..b.len() {
        assert_eq!(State::decode(&b[..k]), None);
    }

    for v in [Verdict::Desync { tick: 60, hashes: vec![(0, 1), (1, 2)] }, Verdict::Drop { slot: 2, tick: 99 }, Verdict::End { reason: "the host left".to_string() }] {
        let b = v.encode();
        assert_eq!(Verdict::decode(&b), Some(v));
        for k in 0..b.len() {
            assert_eq!(Verdict::decode(&b[..k]), None);
        }
    }
    // a reason never carries a control character to a terminal
    let mut b = Verdict::End { reason: "a\u{1b}[2Jb\n".to_string() }.encode();
    assert_eq!(Verdict::decode(&b), Some(Verdict::End { reason: "a [2Jb ".to_string() }));
    b.push(0);
    assert_eq!(Verdict::decode(&b), None);
    assert_eq!(msg::decode_time(&msg::encode_time(123456789)), Some(123456789));
}

#[test]
fn a_packet_takes_only_what_fits_and_a_body_keeps_its_bounds() {
    // commands of 114 bytes: only so many fit a body
    let cmds: Vec<Command> = (0..50).map(|_| vec![7; msg::MAX_COMMAND]).collect();
    let (b, n) = Input::encode(0, 0, &cmds, packet::MAX_BODY);
    assert!(n < 50 && n >= 9 && b.len() <= packet::MAX_BODY);
    assert_eq!(Input::decode(&b).unwrap().cmds.len(), n);
    let big = Bundle((0..8).map(|i| (i as u8, vec![7; msg::MAX_COMMAND])).collect());
    let list: Vec<&Bundle> = (0..5).map(|_| &big).collect();
    let (b, n) = Bundles::encode(0, 0, 1, &list, packet::MAX_BODY);
    assert_eq!(n, 1);
    assert!(b.len() <= packet::MAX_BODY);
    // what a decoder refuses: a command of no bytes or too many, a slot that is none, more bundles than a packet may stand for
    assert_eq!(Input::decode(&[0, 0, 0, 0, 0, 0, 0, 0, 1, 0]), None);
    let mut long = vec![0, 0, 0, 0, 0, 0, 0, 0, 1, 115];
    long.extend(vec![0; 115]);
    assert_eq!(Input::decode(&long), None);
    let head = |n: u16| {
        let mut b = vec![0u8; 12];
        b.extend_from_slice(&n.to_le_bytes());
        b
    };
    let mut b = head(1);
    b.extend_from_slice(&[1, 0, 10, 1, 0]);
    assert_eq!(Bundles::decode(&b), None, "slot 10");
    let mut b = head(2000);
    b.extend_from_slice(&[0xff, 0xff, 0xd0, 0x07]);
    assert_eq!(Bundles::decode(&b), None, "2000 bundles");
    let mut b = head(1);
    b.extend_from_slice(&[0xff, 0xff, 5, 0]);
    assert_eq!(Bundles::decode(&b), None, "a run past the count");
    let mut b = head(1);
    b.extend_from_slice(&[0, 0]);
    assert_eq!(Bundles::decode(&b), None, "an empty bundle not written as a run");
}

// ---- reliability

#[test]
fn items_are_taken_once_and_in_order() {
    let mut out: Outbox<u32> = Outbox::new(10, 4);
    assert_eq!(out.push(100), Ok(10));
    assert_eq!(out.push(101), Ok(11));
    assert_eq!(out.push(102), Ok(12));
    assert_eq!(out.push(103), Ok(13));
    assert_eq!(out.push(104), Err(104));
    let mut inb = Inbox::new(10);
    assert_eq!(inb.accept(10, vec![100, 101]), vec![100, 101]);
    // the same packet again, an older one, and one that overlaps
    assert_eq!(inb.accept(10, vec![100, 101]), Vec::<u32>::new());
    assert_eq!(inb.accept(10, vec![100]), Vec::<u32>::new());
    assert_eq!(inb.accept(11, vec![101, 102, 103]), vec![102, 103]);
    // one that leaves a gap gives nothing
    assert_eq!(inb.accept(20, vec![1, 2]), Vec::<u32>::new());
    assert_eq!(inb.next(), 14);
    out.ack(12);
    assert_eq!((out.first(), out.len()), (12, 2));
    // an acknowledgement of what was never sent, and an old one, change nothing
    out.ack(99);
    out.ack(11);
    assert_eq!((out.first(), out.len()), (12, 2));
    out.ack(14);
    assert!(out.is_empty());
    assert_eq!(out.push(105), Ok(14));
}

// ---- the sequencer

#[test]
fn a_bundle_is_ordered_by_slot_then_by_each_players_own_order() {
    let mut s = Sequencer::new(1, 0, 0);
    s.push(2, cmd(2, 1));
    s.push(1, cmd(1, 1));
    s.push(2, cmd(2, 2));
    s.push_host(cmd(0, 1));
    s.push(1, cmd(1, 2));
    let (t, b) = s.close();
    assert_eq!(t, 1);
    assert_eq!(b.0, vec![(0, cmd(0, 1)), (1, cmd(1, 1)), (1, cmd(1, 2)), (2, cmd(2, 1)), (2, cmd(2, 2))]);
    // a command that comes after the tick closed is in a later bundle
    s.push(1, cmd(1, 3));
    assert_eq!(s.close(), (2, Bundle(vec![(1, cmd(1, 3))])));
    assert_eq!(s.close(), (3, Bundle::default()));
}

#[test]
fn the_hosts_own_commands_are_held_back() {
    let mut s = Sequencer::new(1, 3, 0);
    s.push_host(cmd(0, 1));
    s.push(1, cmd(1, 1));
    assert_eq!(s.close().1 .0, vec![(1, cmd(1, 1))]);
    assert!(s.close().1 .0.is_empty());
    assert!(s.close().1 .0.is_empty());
    assert_eq!(s.close(), (4, Bundle(vec![(0, cmd(0, 1))])));
}

#[test]
fn a_bundle_keeps_its_bounds_and_shares_its_room() {
    // more of one slot than a bundle takes: the rest follow, in order, none lost
    let mut s = Sequencer::new(1, 0, 0);
    for i in 0..200 {
        s.push(1, cmd(1, i));
    }
    let mut got = Vec::new();
    for _ in 0..4 {
        let (_, b) = s.close();
        assert!(b.0.len() <= MAX_PER_SLOT);
        assert!(b.wire_len() <= msg::MAX_BUNDLE_BYTES);
        got.extend(b.0.into_iter().map(|(_, c)| c));
    }
    assert_eq!(got, (0..200).map(|i| cmd(1, i)).collect::<Vec<_>>());
    // a player who floods with large commands does not keep another's out of the bundle
    let mut s = Sequencer::new(1, 0, 0);
    for _ in 0..60 {
        s.push(1, vec![7; msg::MAX_COMMAND]);
    }
    s.push(4, cmd(4, 1));
    let (_, b) = s.close();
    assert!(b.wire_len() <= msg::MAX_BUNDLE_BYTES);
    assert!(b.0.contains(&(4, cmd(4, 1))));
    assert!(b.0.iter().filter(|(s, _)| *s == 1).count() >= 7);
    // and the bundle fits a packet
    let (body, n) = Bundles::encode(0, 1, 1, &[&b], packet::MAX_BODY);
    assert_eq!(n, 1);
    assert!(packet::seal(&key(1), Type::Bundles, 1, 1, &body).is_some());
}

#[test]
fn a_leave_does_not_wait_for_a_large_armys_commands() {
    use crate::sequencer::{LEAVE, MAX_BEFORE_LEAVE, MAX_PER_SLOT};
    for by_command in [false, true] {
        let mut s = Sequencer::new(1, 0, 0);
        for _ in 0..crate::session::MAX_WAITING_COMMANDS {
            s.push(2, vec![9]);
        }
        if by_command {
            s.push(2, LEAVE.to_vec());
        } else {
            s.leave(2);
        }
        let mut given = 0;
        let ticks = (1..).find(|_| {
            let (_, b) = s.close();
            given += b.0.iter().filter(|(_, c)| *c != LEAVE).count();
            b.0.iter().any(|(slot, c)| *slot == 2 && *c == LEAVE)
        });
        assert_eq!(given, MAX_BEFORE_LEAVE);
        assert!(ticks.unwrap() <= MAX_BEFORE_LEAVE / MAX_PER_SLOT + 1);
    }
}

#[test]
fn a_leave_comes_once_after_what_the_player_gave() {
    let mut s = Sequencer::new(1, 0, 0);
    s.push(2, cmd(2, 1));
    s.leave(2);
    s.push(2, cmd(2, 2));
    s.leave(2);
    let (_, b) = s.close();
    assert_eq!(b.0, vec![(2, cmd(2, 1)), (2, LEAVE.to_vec())]);
    assert!(s.has_left(2));
    s.push(2, cmd(2, 3));
    assert!(s.close().1 .0.is_empty());
}

// ---- a match over a simulated link

type Addr = usize;

/// Datagrams in flight between peers, each lost, doubled or delayed by the generator.
struct Net {
    rng: Rng,
    /// lost and doubled, in thousandths
    loss: u64,
    dup: u64,
    /// the delay is `min_delay` plus up to `jitter` milliseconds, so two datagrams can arrive in the other order
    min_delay: u64,
    jitter: u64,
    seq: u64,
    flying: BinaryHeap<Reverse<(u64, u64, Addr, Addr, Vec<u8>)>>,
    /// every datagram that was sent to the host, for the test that sends them again
    seen_by_host: Vec<Vec<u8>>,
}

impl Net {
    fn new(seed: u64, loss: u64, dup: u64, min_delay: u64, jitter: u64) -> Net {
        Net { rng: Rng(seed), loss, dup, min_delay, jitter, seq: 0, flying: BinaryHeap::new(), seen_by_host: Vec::new() }
    }
    fn send(&mut self, now: u64, from: Addr, to: Addr, d: Vec<u8>) {
        if to == 0 {
            self.seen_by_host.push(d.clone());
        }
        if self.rng.below(1000) < self.loss {
            return;
        }
        let copies = if self.rng.below(1000) < self.dup { 2 } else { 1 };
        for _ in 0..copies {
            let at = now + self.min_delay + self.rng.below(self.jitter + 1);
            self.seq += 1;
            self.flying.push(Reverse((at, self.seq, to, from, d.clone())));
        }
    }
    fn due(&mut self, now: u64) -> Vec<(Addr, Addr, Vec<u8>)> {
        let mut v = Vec::new();
        while self.flying.peek().is_some_and(|Reverse((at, ..))| *at <= now) {
            let Reverse((_, _, to, from, d)) = self.flying.pop().unwrap();
            v.push((to, from, d));
        }
        v
    }
}

struct Match {
    net: Net,
    host: Host<Addr>,
    guests: Vec<Guest<Addr>>,
    /// which guests still run (a stopped one sends and reads nothing)
    alive: Vec<bool>,
    /// the bundles each peer played, the host first
    played: Vec<Vec<(u32, Bundle)>>,
    /// what each peer gave, in its order
    gave: Vec<Vec<Command>>,
    now: u64,
    events: Vec<Event>,
    /// a peer whose sync hash is made wrong from this tick
    wrong: Option<(usize, u32)>,
}

const DELAY: u32 = 2;

fn keys(i: usize) -> (Key, Key) {
    let (g, h) = ([i as u8; 16], [0x80 | i as u8; 16]);
    let s = [0x40 | i as u8; 32];
    (mac::link_key(b"a secret..", &g, &h, &s, true), mac::link_key(b"a secret..", &g, &h, &s, false))
}

impl Match {
    /// A host in slot 0 and `guests` guests in the slots after it.
    fn new(guests: usize, net: Net) -> Match {
        let mut host = Host::new(1, DELAY, 0);
        let mut gs = Vec::new();
        for i in 1..=guests {
            let (to_host, to_guest) = keys(i);
            host.add_link(i as u8, 1000 + i as u64, i, to_host, to_guest, 0);
            gs.push(Guest::new(1000 + i as u64, 0, to_guest, to_host, 1, 0));
        }
        Match { net, host, guests: gs, alive: vec![true; guests], played: vec![Vec::new(); guests + 1], gave: vec![Vec::new(); guests + 1], now: 0, events: Vec::new(), wrong: None }
    }

    fn sync(&self, peer: usize, tick: u32) -> u64 {
        let h = 0xabc0_0000 + tick as u64;
        match self.wrong {
            Some((p, from)) if p == peer && tick >= from => h ^ 1,
            _ => h,
        }
    }

    /// One millisecond. `ticking` is whether the host closes ticks; `giving` whether the players give commands.
    fn step(&mut self, ticking: bool, giving: bool) {
        self.now += 1;
        let now = self.now;
        for (to, from, d) in self.net.due(now) {
            if to == 0 {
                self.host.receive(&from, &d, now);
            } else if self.alive[to - 1] {
                self.guests[to - 1].receive(&from, &d, now);
            }
        }
        if giving && self.net.rng.below(40) == 0 {
            let who = self.net.rng.below(self.guests.len() as u64 + 1) as usize;
            let c = cmd(who as u8, self.gave[who].len() as u32);
            if who == 0 {
                self.host.submit(c.clone());
                self.gave[0].push(c);
            } else if self.alive[who - 1] && self.guests[who - 1].submit(c.clone()) {
                self.gave[who].push(c);
            }
        }
        // 30 ticks a second
        if now % 33 == 0 {
            if ticking && self.host.stalled().is_none() {
                let (t, b) = self.host.close_tick();
                self.played[0].push((t, b));
                if t % 30 == 0 {
                    let h = self.sync(0, t);
                    self.host.hash(t, h);
                }
            }
            for i in 0..self.guests.len() {
                if !self.alive[i] {
                    continue;
                }
                // a guest that fell behind plays up to five ticks a pass
                for _ in 0..5 {
                    let Some((t, b)) = self.guests[i].take_bundle() else { break };
                    self.played[i + 1].push((t, b));
                    if t % 30 == 0 {
                        let h = self.sync(i + 1, t);
                        self.guests[i].hash(t, h);
                    }
                }
            }
        }
        for (to, d) in self.host.poll(now) {
            // a link that was turned towards a stranger sends there, and nobody is there
            if to <= self.guests.len() {
                self.net.send(now, 0, to, d);
            }
        }
        for i in 0..self.guests.len() {
            if self.alive[i] {
                for (to, d) in self.guests[i].poll(now, false) {
                    self.net.send(now, i + 1, to, d);
                }
            }
        }
        self.events.extend(self.host.take_events());
    }

    fn run(&mut self, ms: u64, ticking: bool, giving: bool) {
        for _ in 0..ms {
            self.step(ticking, giving);
        }
    }

    /// Every command of a peer, in the order the bundles deliver them.
    fn delivered(&self, peer: usize, slot: u8) -> Vec<Command> {
        self.played[peer].iter().flat_map(|(_, b)| b.0.iter().filter(move |(s, _)| *s == slot).map(|(_, c)| c.clone())).collect()
    }
}

fn check_all_equal(m: &Match, peers: &[usize]) {
    let host = &m.played[0];
    assert!(!host.is_empty());
    // the ticks are 1, 2, 3 and so on, each once
    assert!(host.iter().enumerate().all(|(i, (t, _))| *t == i as u32 + 1));
    for p in peers {
        assert_eq!(m.played[*p].len(), host.len(), "peer {p} played another number of ticks");
        assert!(m.played[*p] == *host, "peer {p} played other bundles");
    }
}

#[test]
fn three_peers_get_the_same_bundles_through_loss_doubling_and_reordering() {
    for seed in 1..=6u64 {
        // up to 30% lost, 10% doubled, 20 to 140 ms on the way
        let loss = 50 * seed;
        let mut m = Match::new(2, Net::new(seed * 7919, loss, 100, 20, 120));
        m.run(20_000, true, true);
        // the players stop giving and the host stops closing ticks; what is on the way arrives
        m.run(3_000, true, false);
        m.run(6_000, false, false);
        check_all_equal(&m, &[1, 2]);
        assert!(m.played[0].len() > 400, "seed {seed}: only {} ticks", m.played[0].len());
        // every command given is delivered exactly once, each player's in its own order
        for who in 0..3 {
            assert!(m.gave[who].len() > 20);
            assert_eq!(m.delivered(0, who as u8), m.gave[who], "seed {seed}, the commands of {who}");
        }
        assert!(m.events.is_empty(), "seed {seed}: {:?}", m.events);
        assert!(m.guests.iter().all(|g| g.ended.is_none() && g.verdict.is_none()));
    }
}

#[test]
fn a_late_command_lands_in_a_later_bundle_for_everyone() {
    let mut m = Match::new(2, Net::new(11, 0, 0, 80, 0));
    m.run(1_000, true, false);
    let before = m.played[0].len() as u32;
    let c = cmd(1, 0);
    assert!(m.guests[0].submit(c.clone()));
    m.run(2_000, true, false);
    m.run(1_000, false, false);
    check_all_equal(&m, &[1, 2]);
    let at: Vec<u32> = m.played[0].iter().filter(|(_, b)| b.0.contains(&(1, c.clone()))).map(|(t, _)| *t).collect();
    assert_eq!(at.len(), 1);
    // it took the 80 ms of the way: at least two ticks after it was given
    assert!(at[0] >= before + 2, "given after tick {before}, delivered in {}", at[0]);
}

#[test]
fn a_guest_that_stops_is_dropped_at_one_tick_for_everyone() {
    let mut m = Match::new(2, Net::new(5, 100, 0, 10, 30));
    m.host.drop_ms = 2_000;
    m.run(3_000, true, true);
    m.alive[1] = false;
    m.run(8_000, true, true);
    m.run(2_000, false, false);
    check_all_equal(&m, &[1]);
    let drops: Vec<&Event> = m.events.iter().filter(|e| matches!(e, Event::Dropped { slot: 2, .. })).collect();
    assert_eq!(drops.len(), 1, "{:?}", m.events);
    // its leave is in one bundle, after everything it gave, on the host and on the guest that stayed
    for peer in [0, 1] {
        let leaves: Vec<u32> = m.played[peer].iter().filter(|(_, b)| b.0.contains(&(2, LEAVE.to_vec()))).map(|(t, _)| *t).collect();
        assert_eq!(leaves.len(), 1);
        let d = m.delivered(peer, 2);
        assert_eq!(d.last(), Some(&LEAVE.to_vec()));
        assert!(d[..d.len() - 1].iter().all(|c| m.gave[2].contains(c)));
    }
    // the host went on after the drop
    let ticks = m.played[0].len();
    assert!(ticks > 300, "{ticks} ticks");
    assert!(m.guests[0].ended.is_none());
}

#[test]
fn a_wrong_sync_hash_is_named_at_its_first_tick() {
    let mut m = Match::new(2, Net::new(3, 100, 50, 10, 40));
    m.wrong = Some((2, 100));
    m.run(8_000, true, true);
    let want = Event::Desync { tick: 120, hashes: vec![(0, 0xabc0_0000 + 120), (2, (0xabc0_0000 + 120) ^ 1)] };
    let got: Vec<&Event> = m.events.iter().filter(|e| matches!(e, Event::Desync { .. })).collect();
    assert_eq!(got.len(), 1, "{:?}", m.events);
    // the host names the first hash tick at or after the change, with its own hash and the guest's (the other guest's when it had it)
    match got[0] {
        Event::Desync { tick, hashes } => {
            assert_eq!(*tick, 120);
            assert!(hashes.contains(&(0, 0xabc0_0000 + 120)) && hashes.contains(&(2, (0xabc0_0000 + 120) ^ 1)), "{want:?} in {hashes:?}");
        }
        _ => unreachable!(),
    }
    // and every guest is told the same tick
    for g in &m.guests {
        assert!(matches!(&g.verdict, Some(Verdict::Desync { tick: 120, .. })), "{:?}", g.verdict);
    }
}

#[test]
fn garbage_and_packets_sent_again_change_nothing() {
    let run = |attack: bool| {
        let mut m = Match::new(2, Net::new(77, 100, 50, 10, 40));
        let mut noise = Rng(4242);
        for _ in 0..12_000 {
            m.step(true, true);
            if attack {
                let now = m.now;
                // a stranger sends noise, packets with a known link id and a wrong tag, and packets it captured, from its own address
                let n = noise.below(60) as usize;
                m.host.receive(&99, &noise.bytes(n), now);
                let forged = packet::seal(&key(9), Type::Input, 1001, noise.next(), &noise.bytes(12)).unwrap();
                m.host.receive(&99, &forged, now);
                if !m.net.seen_by_host.is_empty() {
                    let k = noise.below(m.net.seen_by_host.len() as u64) as usize;
                    let d = m.net.seen_by_host[k].clone();
                    m.host.receive(&99, &d, now);
                }
            }
        }
        // the players stop giving, then the host stops closing ticks; what is on the way arrives
        m.run(3_000, true, false);
        m.run(3_000, false, false);
        check_all_equal(&m, &[1, 2]);
        assert!(m.events.is_empty(), "{:?}", m.events);
        // nothing is added, lost, doubled or put out of a player's order
        for who in 0..3 {
            assert!(m.gave[who].len() > 20);
            assert_eq!(m.delivered(0, who as u8), m.gave[who], "the commands of {who}");
        }
        m.host.rejected
    };
    let rejected_quiet = run(false);
    let rejected = run(true);
    // the noise and the forgeries are all refused; so is nearly every packet sent again. One that never arrived the first time is
    // taken: it is the guest's own packet, late, and it carries nothing the guest's next packet would not, so the match can only get a
    // command sooner, never another command
    assert!(rejected >= rejected_quiet + 24_000, "{rejected} refused, {rejected_quiet} without the stranger");
}

#[test]
fn a_guest_that_cannot_keep_up_is_told_and_the_command_limit_holds() {
    // a guest that never plays its bundles: the host stalls for it, and its own limit on waiting commands holds
    let (to_host, to_guest) = keys(1);
    let mut g: Guest<Addr> = Guest::new(1001, 0, to_guest, to_host, 1, 0);
    let mut taken = 0;
    for i in 0..400 {
        if g.submit(cmd(1, i)) {
            taken += 1;
        }
    }
    assert_eq!(taken, crate::session::MAX_PENDING_COMMANDS);
    // packets of a guest fit a datagram whatever waits
    for (_, d) in g.poll(1, true) {
        assert!(d.len() <= packet::MAX_DATAGRAM);
    }
    assert!(!g.lost(crate::session::DROP_MS));
    assert!(g.lost(crate::session::DROP_MS + 1));
    // a host whose guest acknowledges nothing stops closing ticks
    let mut h: Host<Addr> = Host::new(1, 0, 0);
    h.add_link(1, 1001, 1, to_host, to_guest, 0);
    let mut closed = 0;
    while h.stalled().is_none() && closed < 1000 {
        h.close_tick();
        closed += 1;
    }
    // the guest has acknowledged tick 0: at tick 91 it is more than 90 behind
    assert_eq!(closed, crate::session::BEHIND_TICKS + 1);
    assert_eq!(h.stalled(), Some(1));
}

#[test]
fn a_pause_is_acted_on_by_the_host_and_is_in_no_bundle() {
    use crate::sequencer::PAUSE;
    let mut m = Match::new(2, Net::new(21, 100, 0, 10, 30));
    m.run(1_000, true, true);
    // a guest asks, then the host
    assert!(m.guests[1].submit(PAUSE.to_vec()));
    m.run(500, true, false);
    assert_eq!(m.host.take_pause_requests(), 1);
    m.host.submit(PAUSE.to_vec());
    assert_eq!(m.host.take_pause_requests(), 1);
    assert_eq!(m.host.take_pause_requests(), 0);
    m.run(2_000, true, true);
    m.run(3_000, true, false);
    m.run(3_000, false, false);
    check_all_equal(&m, &[1, 2]);
    assert!(m.played[0].iter().all(|(_, b)| b.0.iter().all(|(_, c)| *c != PAUSE.to_vec())));
}

/// The pause after each player's requests in turn (0 is the host), and whether `gone`'s going ends it.
fn pause_after(asked: &[u8], gone: u8) -> (bool, bool) {
    use crate::sequencer::PAUSE;
    let mut m = Match::new(3, Net::new(21, 0, 0, 10, 0));
    m.run(500, true, true);
    let mut paused = false;
    for &who in asked {
        match who {
            0 => m.host.submit(PAUSE.to_vec()),
            g => assert!(m.guests[g as usize - 1].submit(PAUSE.to_vec())),
        }
        m.run(300, true, false);
        paused ^= m.host.take_pause_requests() % 2 == 1;
    }
    (paused, m.host.pause_left(gone))
}

#[test]
fn a_pause_ends_with_the_guest_who_made_it() {
    assert_eq!(pause_after(&[1], 1), (true, true));
    assert_eq!(pause_after(&[1], 2), (true, false));
    assert_eq!(pause_after(&[0], 1), (true, false));
    // guest 2 opens and closes a menu while guest 1 has the match paused: it is still guest 1's pause
    assert_eq!(pause_after(&[1, 2, 2], 2), (true, false));
    assert_eq!(pause_after(&[1, 2, 2], 1), (true, true));
    // guest 1's pause was ended, and the pause there is now is another player's
    assert_eq!(pause_after(&[1, 2, 3], 1), (true, false));
    assert_eq!(pause_after(&[1, 2, 0], 1), (true, false));
    assert_eq!(pause_after(&[1, 2, 3], 3), (true, true));
    // guest 1 pauses again after guest 2 let the match go on
    assert_eq!(pause_after(&[1, 2, 1], 1), (true, true));
    assert_eq!(pause_after(&[1, 2, 1], 2), (true, false));
    // the match runs, and nobody's going pauses it
    assert_eq!(pause_after(&[1, 2], 1), (false, false));
    assert_eq!(pause_after(&[1, 1], 1), (false, false));
    assert_eq!(pause_after(&[], 1), (false, false));
}

#[test]
fn a_bye_tells_the_other_end_at_once() {
    // a guest that leaves is dropped as soon as its bye arrives, not after the silence that drops a dead one
    let mut m = Match::new(2, Net::new(31, 0, 0, 10, 0));
    m.run(1_000, true, true);
    for (to, d) in m.guests[1].leave(m.now) {
        m.net.send(m.now, 2, to, d);
    }
    m.alive[1] = false;
    m.run(300, true, true);
    assert!(m.events.iter().any(|e| matches!(e, Event::Dropped { slot: 2, why: "it left", .. })), "{:?}", m.events);
    assert!(m.host.is_here(1) && !m.host.is_here(2) && !m.host.is_here(3));
    // the host leaves: a guest that has every bundle is told, and one that has not is told only when forced
    m.run(500, false, false);
    assert!(m.guests[0].ended.is_none());
    for (to, d) in m.host.bye(false) {
        m.net.send(m.now, 0, to, d);
    }
    m.run(100, false, false);
    assert_eq!(m.guests[0].ended, Some("the host ended the match"));
    // the pause is told in the host's state
    let mut m = Match::new(1, Net::new(32, 0, 0, 10, 0));
    m.run(500, true, false);
    assert!(!m.guests[0].host_paused);
    m.host.paused = true;
    m.run(300, false, false);
    assert!(m.guests[0].host_paused);
}

#[test]
fn what_a_leaving_peer_still_owes_goes_before_its_bye() {
    let (to_host, to_guest) = keys(1);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(1, 1001, 1, to_host, to_guest, 0);
    let mut g = Guest::new(1001, 0, to_guest, to_host, 1, 0);
    for _ in 0..30 {
        host.close_tick();
    }
    for (_, d) in host.poll(1) {
        g.receive(&0, &d, 1);
    }
    for (_, d) in g.poll(2, false) {
        host.receive(&1, &d, 2);
    }
    // the guest plays its last tick, gives one more order and leaves within SEND_MIN_MS of its last send, so that no poll would
    // carry the hash and the order; the host has closed that tick but not yet played it
    while g.take_bundle().is_some() {}
    g.hash(30, 0xbad);
    assert!(g.submit(cmd(1, 7)));
    let mut out = g.leave(3);
    assert_eq!(out.iter().map(|(_, d)| packet::peek(d).unwrap().0).collect::<Vec<_>>(), [Type::Input, Type::State, Type::Bye]);
    out.extend(g.bye());
    out.extend(g.bye());
    assert!(g.poll(200, true).is_empty(), "nothing but a bye after the bye");
    for (_, d) in out {
        host.receive(&1, &d, 4);
    }
    // the Byes after the first find the link closed, and are not refused datagrams
    assert_eq!(host.rejected, 0);
    let (_, b) = host.close_tick();
    assert_eq!(b.0, vec![(1, cmd(1, 7)), (1, LEAVE.to_vec())]);
    // the host that lags compares the guest's last hash when it plays that tick
    host.hash(30, 0x900d);
    let ev = host.take_events();
    assert!(ev.iter().any(|e| matches!(e, Event::Desync { tick: 30, .. })), "{ev:?}");

    // the host leaves: a guest is sent its last state, then the Bye, and then nothing but Byes
    let (to_host, to_guest) = keys(2);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(2, 1002, 2, to_host, to_guest, 0);
    let mut g = Guest::new(1002, 0, to_guest, to_host, 1, 0);
    host.close_tick();
    for (_, d) in host.poll(1) {
        g.receive(&0, &d, 1);
    }
    while g.take_bundle().is_some() {}
    for (_, d) in g.poll(2, false) {
        host.receive(&2, &d, 2);
    }
    let out = host.leave(false, 3, 1);
    let kinds: Vec<Type> = out.iter().map(|(_, d)| packet::peek(d).unwrap().0).collect();
    assert_eq!(kinds.last(), Some(&Type::Bye));
    assert!(kinds[..kinds.len() - 1].contains(&Type::State) && !kinds[..kinds.len() - 1].contains(&Type::Bye), "{kinds:?}");
    assert!(host.poll(500).is_empty());
    let again: Vec<Type> = host.leave(false, 501, 1).iter().map(|(_, d)| packet::peek(d).unwrap().0).collect();
    assert_eq!(again, [Type::Bye]);
    for (_, d) in out {
        g.receive(&0, &d, 4);
    }
    assert_eq!((g.rejected, g.ended), (0, Some("the host ended the match")));

    // a Bye forced on a guest that lacks a bundle: the bundle is still sent until the guest has it
    let (to_host, to_guest) = keys(3);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(3, 1003, 3, to_host, to_guest, 0);
    let mut g = Guest::new(1003, 0, to_guest, to_host, 1, 0);
    host.close_tick();
    let lost = host.leave(true, 1, 1);
    assert_eq!(lost.iter().map(|(_, d)| packet::peek(d).unwrap().0).next_back(), Some(Type::Bye));
    let resent = host.poll(200);
    assert!(resent.iter().any(|(_, d)| packet::peek(d).unwrap().0 == Type::Bundles), "the bundle is sent again");
    for (_, d) in resent {
        g.receive(&0, &d, 200);
    }
    assert_eq!(g.take_bundle().map(|(t, _)| t), Some(1));
    for (_, d) in g.poll(201, false) {
        host.receive(&3, &d, 201);
    }
    assert!(host.poll(400).is_empty(), "nothing but Byes once it has every bundle");
}

#[test]
fn a_bye_that_overtakes_the_last_hash_and_commands_waits_for_them() {
    let kinds = [Type::Input, Type::State, Type::Bye];
    let orders = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for order in orders {
        let (to_host, to_guest) = keys(1);
        let mut host = Host::<Addr>::new(1, DELAY, 0);
        host.add_link(1, 1001, 1, to_host, to_guest, 0);
        let mut g = Guest::new(1001, 0, to_guest, to_host, 1, 0);
        for _ in 0..30 {
            host.close_tick();
        }
        for (_, d) in host.poll(1) {
            g.receive(&0, &d, 1);
        }
        while g.take_bundle().is_some() {}
        g.hash(30, 0xbad);
        assert!(g.submit(cmd(1, 7)));
        let out = g.leave(2);
        assert_eq!(out.iter().map(|(_, d)| packet::peek(d).unwrap().0).collect::<Vec<_>>(), kinds);
        let mut late = order.iter().map(|&k| out[k].1.clone()).collect::<Vec<_>>();
        late.extend(g.bye().into_iter().map(|(_, d)| d));
        for d in late {
            host.receive(&1, &d, 3);
        }
        assert_eq!(host.rejected, 0, "{order:?}");
        assert!(host.take_events().iter().any(|e| matches!(e, Event::Dropped { slot: 1, why: "it left", .. })), "{order:?}");
        let (_, b) = host.close_tick();
        assert_eq!(b.0, vec![(1, cmd(1, 7)), (1, LEAVE.to_vec())], "{order:?}");
        host.hash(30, 0x900d);
        assert!(host.take_events().iter().any(|e| matches!(e, Event::Desync { tick: 30, .. })), "{order:?}");
    }

    // what the Bye says was sent first never comes: the guest is dropped after BYE_WAIT_MS, and is not waited for meanwhile
    let (to_host, to_guest) = keys(1);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(1, 1001, 1, to_host, to_guest, 0);
    let mut g = Guest::new(1001, 0, to_guest, to_host, 1, 0);
    g.hash(0, 1);
    let out = g.leave(1);
    host.receive(&1, &out.last().unwrap().1, 2);
    assert!(host.poll(3).is_empty(), "nothing is sent to a guest that said Bye");
    assert!(host.take_events().is_empty());
    host.poll(2 + crate::session::BYE_WAIT_MS);
    assert!(host.take_events().iter().any(|e| matches!(e, Event::Dropped { slot: 1, why: "it left", .. })));
}

#[test]
fn a_guest_told_bye_with_every_bundle_gets_nothing_but_byes() {
    let (to_host, to_guest) = keys(1);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(1, 1001, 1, to_host, to_guest, 0);
    let mut g = Guest::new(1001, 0, to_guest, to_host, 1, 0);
    host.close_tick();
    for (_, d) in host.poll(1) {
        g.receive(&0, &d, 1);
    }
    while g.take_bundle().is_some() {}
    for (_, d) in g.poll(2, false) {
        host.receive(&1, &d, 2);
    }
    let kinds = |o: &[(Addr, Vec<u8>)]| o.iter().map(|(_, d)| packet::peek(d).unwrap().0).collect::<Vec<_>>();
    let first = host.leave(false, 3, 1);
    assert_eq!(kinds(&first).last(), Some(&Type::Bye));
    // a tick closed after the Bye, while the host's socket stays open: it is not sent, and the Bye, which may have been lost, still is
    host.close_tick();
    for now in [100, 250, 399] {
        assert!(host.poll(now).is_empty(), "at {now}");
        assert_eq!(kinds(&host.leave(false, now, 1)), [Type::Bye], "at {now}");
    }
}

#[test]
fn a_guest_told_bye_plays_to_the_hosts_last_tick_first() {
    let (to_host, to_guest) = keys(1);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(1, 1001, 1, to_host, to_guest, 0);
    let mut g = Guest::new(1001, 0, to_guest, to_host, 1, 0);
    host.close_tick();
    host.close_tick();
    for (_, d) in host.poll(1) {
        g.receive(&0, &d, 1);
    }
    // the last tick is closed and the host leaves at once (a forced Bye); the Bye overtakes the bundle on the way
    host.close_tick();
    let out = host.leave(true, 2, 3);
    let (bye, rest): (Vec<_>, Vec<_>) = out.into_iter().partition(|(_, d)| packet::peek(d).unwrap().0 == Type::Bye);
    for (_, d) in bye {
        g.receive(&0, &d, 3);
    }
    assert_eq!(g.poll(4, false).len(), 1, "it still acknowledges");
    assert_eq!(g.ended, None, "tick 3 is not here yet");
    for (_, d) in rest {
        g.receive(&0, &d, 5);
    }
    assert_eq!(g.ended, Some("the host ended the match"));
    let mut played = Vec::new();
    while let Some((t, _)) = g.take_bundle() {
        played.push(t);
    }
    assert_eq!(played, [1, 2, 3]);

    // the bundle the Bye names never comes: the match ends END_WAIT_MS after the Bye
    let (to_host, to_guest) = keys(2);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(2, 1002, 2, to_host, to_guest, 0);
    let mut g = Guest::new(1002, 0, to_guest, to_host, 1, 0);
    host.close_tick();
    for (_, d) in host.bye(true) {
        g.receive(&0, &d, 10);
    }
    g.poll(10 + crate::session::END_WAIT_MS - 1, false);
    assert_eq!(g.ended, None);
    g.poll(10 + crate::session::END_WAIT_MS, false);
    assert_eq!(g.ended, Some("the host ended the match"));

    // an empty Bye names no tick: the guest waits only for what the host said it closed
    let (to_host, to_guest) = keys(3);
    let mut g = Guest::new(1003, 0usize, to_guest, to_host, 1, 0);
    g.receive(&0, &packet::seal(&to_guest, Type::Bye, 1003, 0, &[]).unwrap(), 1);
    assert_eq!(g.ended, Some("the host ended the match"));

    // ticks closed after the host started to leave: every Bye names the last tick of its match, and the guest, holding the bundles
    // up to it, ends at once and plays nothing after it
    let (to_host, to_guest) = keys(4);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(4, 1004, 4, to_host, to_guest, 0);
    let mut g = Guest::new(1004, 0, to_guest, to_host, 1, 0);
    for _ in 0..5 {
        host.close_tick();
    }
    let first = host.leave(true, 1, 3);
    host.close_tick();
    let mut later = host.leave(true, 2, 6);
    later.extend(host.poll(200));
    for (_, d) in first.into_iter().chain(later) {
        let p = packet::open(&to_guest, &d).unwrap();
        if p.ty == Type::Bye {
            assert_eq!(msg::decode_end(p.body), Some(3));
        }
        g.receive(&0, &d, 201);
    }
    assert_eq!(g.ended, Some("the host ended the match"), "well before END_WAIT_MS");
    let mut played = Vec::new();
    while let Some((t, _)) = g.take_bundle() {
        played.push(t);
    }
    assert_eq!(played, [1, 2, 3]);
    // later Byes do not move what the guest waits for
    let (to_host, to_guest) = keys(5);
    let mut g = Guest::new(1005, 0usize, to_guest, to_host, 1, 0);
    g.receive(&0, &packet::seal(&to_guest, Type::Bye, 1005, 0, &msg::encode_end(2)).unwrap(), 1);
    g.receive(&0, &packet::seal(&to_guest, Type::Bye, 1005, 1, &msg::encode_end(9)).unwrap(), 2);
    let b = Bundles { ack_cmd: 0, host_tick: 2, first: 1, bundles: vec![Bundle(Vec::new()), Bundle(Vec::new())] };
    let (body, _) = Bundles::encode(b.ack_cmd, b.host_tick, b.first, &b.bundles.iter().collect::<Vec<_>>(), packet::MAX_BODY);
    g.receive(&0, &packet::seal(&to_guest, Type::Bundles, 1005, 2, &body).unwrap(), 3);
    assert_eq!(g.ended, Some("the host ended the match"));
}

#[test]
fn a_guest_that_played_past_the_hosts_last_tick_keeps_it_and_ends_at_once() {
    // the host's player quit with ticks closed ahead of what the host played; the guest has played some of them
    let (to_host, to_guest) = keys(1);
    let mut host = Host::<Addr>::new(1, DELAY, 0);
    host.add_link(1, 1001, 1, to_host, to_guest, 0);
    let mut g = Guest::new(1001, 0, to_guest, to_host, 1, 0);
    for _ in 0..6 {
        host.close_tick();
    }
    for (_, d) in host.poll(1) {
        g.receive(&0, &d, 1);
    }
    for t in 1..=4 {
        assert_eq!(g.take_bundle().map(|(t, _)| t), Some(t));
    }
    for (_, d) in host.leave(true, 2, 2) {
        g.receive(&0, &d, 3);
    }
    assert_eq!(g.ended, Some("the host ended the match"));
    assert_eq!(g.tick, 4, "what it played stays played");
    assert!(g.take_bundle().is_none(), "and nothing more is played");
}

#[test]
fn a_guest_dropped_before_it_loaded_is_not_waited_for() {
    let mut m = Match::new(2, Net::new(41, 0, 0, 10, 0));
    m.host.drop_ms = 1_000;
    assert!(!m.host.all_loaded());
    // one guest says it has loaded, the other dies before it does
    m.guests[0].hash(0, 7);
    m.alive[1] = false;
    m.host.hash(0, 7);
    m.run(500, false, false);
    assert!(!m.host.all_loaded());
    m.run(1_500, false, false);
    // the match had not begun: the drop names tick 0, and no leave is in the first bundle
    assert!(m.events.iter().any(|e| matches!(e, Event::Dropped { slot: 2, tick: 0, .. })), "{:?}", m.events);
    assert!(m.host.all_loaded());
    let (_, b) = m.host.close_tick();
    assert!(b.0.is_empty());
}

#[test]
fn a_guest_in_the_lobby_is_kept_moved_or_removed() {
    let mut m = Match::new(2, Net::new(43, 0, 0, 10, 0));
    m.host.drop_ms = 1_000;
    // the guests send nothing of the session (no packet is carried here), but say in the lobby that they are there: they stay
    for t in (0..3_000).step_by(250) {
        m.host.heard(1001, t);
        m.host.heard(1002, t);
        m.host.poll(t);
    }
    assert!(m.host.take_events().is_empty());
    // one that stops saying so is dropped for silence
    for t in (3_000..4_500).step_by(250) {
        m.host.heard(1001, t);
        m.host.poll(t);
    }
    assert!(m.host.take_events().iter().any(|e| matches!(e, Event::Dropped { slot: 2, tick: 0, .. })));
    let mut m = Match::new(2, Net::new(43, 0, 0, 10, 0));
    // before the first tick a guest's slot can be moved; the host knows where it is
    assert!(m.host.set_slot(1002, 5));
    assert!(m.host.addr_of(5).is_some() && m.host.addr_of(2).is_none());
    // the host removes it: dropped at tick 0, the slot free and no leave to follow
    assert!(m.host.kick(5));
    assert!(!m.host.kick(5));
    assert!(m.host.take_events().iter().any(|e| matches!(e, Event::Dropped { slot: 5, tick: 0, why: "the host removed it" })));
    let (_, b) = m.host.close_tick();
    assert!(b.0.is_empty());
    // once the match has begun a slot stays where it is
    assert!(!m.host.set_slot(1001, 7));
}

#[test]
fn a_peer_with_the_secret_cannot_make_a_session_fail() {
    // what the fuzz target does (net/fuzz), with a seeded generator in the fuzzer's place: bodies of random bytes, and bodies that are
    // nearly right, in packets tagged rightly, of every type, into a host and a guest
    let (to_host, to_guest) = keys(1);
    let mut r = Rng(0x0dd_ba11);
    let good_input = Input::encode(3, 0, &[cmd(1, 0), cmd(1, 1)], packet::MAX_BODY).0;
    let b = Bundle(vec![(0, cmd(0, 1))]);
    let good_bundles = Bundles::encode(0, 5, 1, &[&b, &Bundle::default()], packet::MAX_BODY).0;
    let good_state = State { tick: 3, pause_rev: 0, paused: false, ack: 0, first: 0, hashes: vec![(0, 9)] }.encode();
    for round in 0..3_000u64 {
        let mut host: Host<Addr> = Host::new(1, 2, 0);
        host.add_link(1, 1001, 1, to_host, to_guest, 0);
        let mut guest: Guest<Addr> = Guest::new(1001, 0, to_guest, to_host, 1, 0);
        for n in 0..20u64 {
            let ty = Type::from_u8(1 + r.below(14) as u8).unwrap();
            let mut body = match r.below(4) {
                0 => good_input.clone(),
                1 => good_bundles.clone(),
                2 => good_state.clone(),
                _ => {
                    let n = r.below(60) as usize;
                    r.bytes(n)
                }
            };
            // a few bytes changed, a tail cut or added
            for _ in 0..r.below(4) {
                if !body.is_empty() {
                    let i = r.below(body.len() as u64) as usize;
                    body[i] = r.next() as u8;
                }
            }
            if r.below(4) == 0 {
                let keep = r.below(body.len() as u64 + 1) as usize;
                body.truncate(keep);
            }
            if let Some(d) = packet::seal(&to_host, ty, 1001, round * 100 + n, &body) {
                host.receive(&1, &d, n);
            }
            if let Some(d) = packet::seal(&to_guest, ty, 1001, round * 100 + n, &body) {
                guest.receive(&0, &d, n);
            }
        }
        for (_, d) in host.poll(200) {
            assert!(d.len() <= packet::MAX_DATAGRAM);
        }
        let (_, bundle) = host.close_tick();
        assert!(bundle.wire_len() <= msg::MAX_BUNDLE_BYTES);
        let _ = host.take_events();
        while guest.take_bundle().is_some() {}
        for (_, d) in guest.poll(200, true) {
            assert!(d.len() <= packet::MAX_DATAGRAM);
        }
    }
}

#[test]
fn a_guest_hash_of_a_tick_the_host_has_not_closed_is_not_kept() {
    let (to_host, to_guest) = keys(1);
    let mut host: Host<u8> = Host::new(1, DELAY, 0);
    host.add_link(1, 7, 1, to_host, to_guest, 0);
    let hashes: Vec<(u32, u64)> = vec![(0, 5), (1_000_000, 1), (1_000_001, 2)];
    let state = State { tick: 0, pause_rev: 0, paused: false, ack: 0, first: 0, hashes };
    host.receive(&1, &packet::seal(&to_host, Type::State, 7, 1, &state.encode()).unwrap(), 1);
    assert_eq!(host.reported(0), 1);
    assert_eq!(host.reported(1_000_000), 0);
    assert_eq!(host.reported(1_000_001), 0);
}
