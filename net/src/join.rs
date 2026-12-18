//! Joining a match (docs/multiplayer-implementation.md, sections 4.3 and 5.4): a guest's `Hello` and the host's `Welcome`.
//!
//! Both are tagged with the key made of the invite's secret alone, since the keys of the link need both nonces, which these two
//! packets carry. A `Hello` or a `Welcome` sent again by a stranger gains nothing: the keys of the link come from both nonces, and
//! without the secret nothing tagged with them can be made.
//!
//! After the `Welcome` a guest waits in the lobby: it says it is still there with a `Ready` that holds its nonce alone, and the host
//! answers with a `Lobby`: who has joined, the map, and whether the match is fixed. The match's text is fixed when the host starts it,
//! and only then does the guest fetch it.
use crate::mac::{self, Key};
use crate::packet::{self, Type};
use crate::wire::{Rd, Wr};

/// 2: the guest waits in a lobby after the welcome, and the match's text is fixed at the start, not at the welcome. 3: a guest sets
/// its own seat (`Seat`), a seat may be a computer player's, the lobby's extra bytes hold each seat's side, colour, team and kind,
/// and the host's `Bye` reaches a guest in the lobby. 4: the keys are made of the stretched secret of a code of 20 characters
/// (`mac::stretch`). 5: the keys of a link mix in an X25519 exchange (`Hello::key`, `Welcome::Joined::key`).
pub const PROTOCOL: u8 = 5;
pub const MAX_NAME: usize = 20;
/// The most bytes of a map's name in a `Lobby`.
pub const MAX_MAP: usize = 64;
pub const ANY_SLOT: u8 = 255;
/// The bytes of the match's text in one `Start` packet, and the most text a match may have (section 7: 4 KiB).
pub const CHUNK: usize = 1000;
pub const MAX_MATCH_TEXT: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hello {
    pub nonce: [u8; 16],
    /// the slot the guest asks for; `ANY_SLOT` leaves the choice to the host
    pub slot: u8,
    /// the hash of the match the guest was given, so that two machines given different matches do not begin; all zero when the guest
    /// was given none and takes the host's
    pub config: [u8; 32],
    /// the digests of the guest's build (its module binaries) and of its game data (section 7)
    pub build: [u8; 32],
    pub data: [u8; 32],
    /// the guest's X25519 public key for this link (`mac::dh_public`)
    pub key: [u8; 32],
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Welcome {
    Joined {
        nonce: [u8; 16],
        /// the host's X25519 public key for this link
        key: [u8; 32],
        link: u64,
        /// the guest's slot in the lobby, the hash of the match's text and its length. The text is fixed only when the match starts,
        /// so the host sends zeros here and the `Lobby` of the start names the text
        slot: u8,
        config: [u8; 32],
        text_len: u16,
        /// the tick of the first bundle, the input delay and the hash interval of the match
        first_tick: u32,
        delay: u32,
        hash_every: u32,
    },
    Refused(Refusal),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Refusal {
    Protocol = 1,
    /// the guest was given another match
    Config = 2,
    /// the slot is not a free slot of a person
    Slot = 3,
    /// the match has begun or is full
    Closed = 4,
    /// the guest's program is of another build
    Build = 5,
    /// the guest's game data is not the host's
    Data = 6,
}

impl Refusal {
    pub fn text(self) -> &'static str {
        match self {
            Refusal::Protocol => "the host speaks another version",
            Refusal::Config => "the host was given another match",
            Refusal::Slot => "the slot is taken or is not a person's",
            Refusal::Closed => "the match has begun or is full",
            Refusal::Build => "the host's program is of another build (its modules differ from this one's)",
            Refusal::Data => "the host's game data differs from this machine's",
        }
    }
}

/// A name as it may be shown: at most `MAX_NAME` bytes, no control character.
pub fn clean_name(s: &str) -> String {
    clean_text(s, MAX_NAME)
}

/// A text as it may be shown: at most `max` bytes, cut at a character, no control character.
pub fn clean_text(s: &str, max: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if out.len() + c.len_utf8() > max {
            break;
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    out
}

impl Hello {
    pub fn seal(&self, secret: &[u8]) -> Vec<u8> {
        let mut w = Wr::default();
        w.bytes(&self.nonce);
        w.u8(PROTOCOL);
        w.u8(self.slot);
        w.bytes(&self.config);
        w.bytes(&self.build);
        w.bytes(&self.data);
        w.bytes(&self.key);
        let name = clean_name(&self.name);
        w.u8(name.len() as u8);
        w.bytes(name.as_bytes());
        packet::seal(&mac::hello_key(secret), Type::Hello, 0, 0, &w.0).expect("a hello fits a datagram")
    }

    /// The `Hello` of a datagram tagged with the secret's key. `Err(Some((nonce, why)))` is a `Hello` of someone who has the secret
    /// and must be refused, with the nonce the refusal answers; `Err(None)` is anything else, which gets no answer.
    pub fn open(secret: &[u8], d: &[u8]) -> Result<Hello, Option<([u8; 16], Refusal)>> {
        let p = packet::open(&mac::hello_key(secret), d).map_err(|_| None)?;
        if p.ty != Type::Hello {
            return Err(None);
        }
        let mut r = Rd::new(p.body);
        let nonce: [u8; 16] = r.bytes(16).ok_or(None)?.try_into().unwrap();
        if r.u8().ok_or(None)? != PROTOCOL {
            return Err(Some((nonce, Refusal::Protocol)));
        }
        let slot = r.u8().ok_or(None)?;
        let config: [u8; 32] = r.bytes(32).ok_or(None)?.try_into().unwrap();
        let build: [u8; 32] = r.bytes(32).ok_or(None)?.try_into().unwrap();
        let data: [u8; 32] = r.bytes(32).ok_or(None)?.try_into().unwrap();
        let key: [u8; 32] = r.bytes(32).ok_or(None)?.try_into().unwrap();
        let n = r.u8().ok_or(None)? as usize;
        if n > MAX_NAME {
            return Err(None);
        }
        let name = clean_name(&String::from_utf8_lossy(r.bytes(n).ok_or(None)?));
        r.end().ok_or(None)?;
        Ok(Hello { nonce, slot, config, build, data, key, name })
    }
}

impl Welcome {
    pub fn seal(&self, secret: &[u8], guest_nonce: &[u8; 16]) -> Vec<u8> {
        let mut w = Wr::default();
        // the guest's nonce, so that a welcome is an answer to one hello and to no other
        w.bytes(guest_nonce);
        match self {
            Welcome::Joined { nonce, key, link, slot, config, text_len, first_tick, delay, hash_every } => {
                w.u8(0);
                w.bytes(nonce);
                w.bytes(key);
                w.u64(*link);
                w.u8(*slot);
                w.bytes(config);
                w.u16(*text_len);
                w.u32(*first_tick);
                w.u32(*delay);
                w.u32(*hash_every);
            }
            Welcome::Refused(why) => w.u8(*why as u8),
        }
        packet::seal(&mac::hello_key(secret), Type::Welcome, 0, 0, &w.0).expect("a welcome fits a datagram")
    }

    /// The `Welcome` that answers the `Hello` with `guest_nonce`.
    pub fn open(secret: &[u8], guest_nonce: &[u8; 16], d: &[u8]) -> Option<Welcome> {
        let p = packet::open(&mac::hello_key(secret), d).ok()?;
        if p.ty != Type::Welcome {
            return None;
        }
        let mut r = Rd::new(p.body);
        if r.bytes(16)? != guest_nonce {
            return None;
        }
        let v = match r.u8()? {
            0 => {
                let nonce: [u8; 16] = r.bytes(16)?.try_into().unwrap();
                let key: [u8; 32] = r.bytes(32)?.try_into().unwrap();
                let (link, slot) = (r.u64()?, r.u8()?);
                let config: [u8; 32] = r.bytes(32)?.try_into().unwrap();
                let (text_len, first_tick, delay, hash_every) = (r.u16()?, r.u32()?, r.u32()?, r.u32()?);
                if hash_every == 0 || delay > 60 || slot >= 10 || text_len as usize > MAX_MATCH_TEXT {
                    return None;
                }
                Welcome::Joined { nonce, key, link, slot, config, text_len, first_tick, delay, hash_every }
            }
            1 => Welcome::Refused(Refusal::Protocol),
            2 => Welcome::Refused(Refusal::Config),
            3 => Welcome::Refused(Refusal::Slot),
            4 => Welcome::Refused(Refusal::Closed),
            5 => Welcome::Refused(Refusal::Build),
            6 => Welcome::Refused(Refusal::Data),
            _ => return None,
        };
        r.end()?;
        Some(v)
    }
}

/// A slot of a person in the lobby: whether somebody has it, and that player's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub slot: u8,
    pub taken: bool,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyState {
    /// the host has not started the match
    Waiting,
    /// the host removed this guest from the match
    Kicked,
    /// the match is fixed: the hash of its text, its length, and the slot this guest plays in it (it may differ from the slot it
    /// joined in, when the match was made again for the people present)
    Started { config: [u8; 32], text_len: u16, slot: u8 },
}

/// The host's answer to a guest that waits: who is in the lobby, the map, and the state. `rev` changes whenever anything of it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lobby {
    pub rev: u32,
    pub seats: Vec<Seat>,
    pub map: String,
    pub state: LobbyState,
    /// What else the host shows its guests of the match it is making (the sides, the options), at most `MAX_LOBBY_EXTRA` bytes the
    /// host and its guests agree on; empty when there is none. The lobby only carries it.
    pub extra: Vec<u8>,
}

/// The most bytes of `Lobby::extra`.
pub const MAX_LOBBY_EXTRA: usize = 64;

impl Lobby {
    /// The `Lobby` packet for the guest of `guest_nonce`, tagged with the secret's key as the join's packets are.
    pub fn seal(&self, secret: &[u8], guest_nonce: &[u8; 16]) -> Vec<u8> {
        let mut w = Wr::default();
        // the guest's nonce first, as in a `Start`: the answer is to one guest
        w.bytes(guest_nonce);
        w.u32(self.rev);
        match self.state {
            LobbyState::Waiting => w.u8(0),
            LobbyState::Kicked => w.u8(1),
            LobbyState::Started { config, text_len, slot } => {
                w.u8(2);
                w.bytes(&config);
                w.u16(text_len);
                w.u8(slot);
            }
        }
        let seats = &self.seats[..self.seats.len().min(10)];
        w.u8(seats.len() as u8);
        for s in seats {
            w.u8(s.slot);
            w.u8(s.taken as u8);
            let name = clean_name(&s.name);
            w.u8(name.len() as u8);
            w.bytes(name.as_bytes());
        }
        let map = clean_text(&self.map, MAX_MAP);
        w.u8(map.len() as u8);
        w.bytes(map.as_bytes());
        // the extra bytes, after everything else, only when there are some: a lobby with none is as it was
        let extra = &self.extra[..self.extra.len().min(MAX_LOBBY_EXTRA)];
        if !extra.is_empty() {
            w.u8(extra.len() as u8);
            w.bytes(extra);
        }
        packet::seal(&mac::hello_key(secret), Type::Lobby, 0, 0, &w.0).expect("a lobby fits a datagram")
    }

    /// The `Lobby` of a datagram, when it is one for the guest of `guest_nonce`.
    pub fn open(secret: &[u8], guest_nonce: &[u8; 16], d: &[u8]) -> Option<Lobby> {
        let p = packet::open(&mac::hello_key(secret), d).ok()?;
        if p.ty != Type::Lobby {
            return None;
        }
        let mut r = Rd::new(p.body);
        if r.bytes(16)? != guest_nonce {
            return None;
        }
        let rev = r.u32()?;
        let state = match r.u8()? {
            0 => LobbyState::Waiting,
            1 => LobbyState::Kicked,
            2 => {
                let config: [u8; 32] = r.bytes(32)?.try_into().unwrap();
                let (text_len, slot) = (r.u16()?, r.u8()?);
                if text_len as usize > MAX_MATCH_TEXT || text_len == 0 || slot >= 10 {
                    return None;
                }
                LobbyState::Started { config, text_len, slot }
            }
            _ => return None,
        };
        let n = r.u8()? as usize;
        if n > 10 {
            return None;
        }
        let mut seats = Vec::with_capacity(n);
        for _ in 0..n {
            let (slot, taken, len) = (r.u8()?, r.u8()?, r.u8()? as usize);
            if slot >= 10 || taken > 1 || len > MAX_NAME {
                return None;
            }
            let name = clean_name(&String::from_utf8_lossy(r.bytes(len)?));
            seats.push(Seat { slot, taken: taken == 1, name });
        }
        let len = r.u8()? as usize;
        if len > MAX_MAP {
            return None;
        }
        let map = clean_text(&String::from_utf8_lossy(r.bytes(len)?), MAX_MAP);
        let mut extra = Vec::new();
        if r.end().is_none() {
            let n = r.u8()? as usize;
            if n == 0 || n > MAX_LOBBY_EXTRA {
                return None;
            }
            extra = r.bytes(n)?.to_vec();
        }
        r.end()?;
        Some(Lobby { rev, seats, map, state, extra })
    }
}

/// The body of a guest's `Ready` that says it is still in the lobby: its nonce alone. A `Ready` that asks for a part of the match's
/// text has one byte more.
pub fn here(guest_nonce: &[u8; 16]) -> Vec<u8> {
    guest_nonce.to_vec()
}

/// What a guest's `Seat` asks for: its side (0 ARM, 1 CORE), its colour (0 to 9) or its team (0 none, 1 to 4).
pub const SEAT_SIDE: u8 = 1;
pub const SEAT_COLOR: u8 = 2;
pub const SEAT_TEAM: u8 = 3;

/// The body of a guest's `Seat`: what it changes and the value.
pub fn seat_request(what: u8, value: u8) -> Vec<u8> {
    vec![what, value]
}

pub fn read_seat_request(body: &[u8]) -> Option<(u8, u8)> {
    match body {
        [w @ (SEAT_SIDE | SEAT_COLOR | SEAT_TEAM), v] => Some((*w, *v)),
        _ => None,
    }
}

/// The keys of a link, from each end: what the guest tags with and what the host tags with. `shared` is `mac::dh_shared` of the
/// link's exchange.
pub fn link_keys(secret: &[u8], guest_nonce: &[u8; 16], host_nonce: &[u8; 16], shared: &[u8; 32]) -> (Key, Key) {
    (mac::link_key(secret, guest_nonce, host_nonce, shared, true), mac::link_key(secret, guest_nonce, host_nonce, shared, false))
}

/// The body of a guest's `Ready`: the part of the match's text it wants next.
pub fn want_chunk(index: u8) -> Vec<u8> {
    vec![index]
}

pub fn wanted_chunk(body: &[u8]) -> Option<u8> {
    (body.len() == 1).then(|| body[0])
}

/// The body of the host's `Start`: part `index` of the match's text, `CHUNK` bytes a part.
pub fn chunk(text: &[u8], index: u8) -> Option<Vec<u8>> {
    let at = index as usize * CHUNK;
    if at >= text.len() {
        return None;
    }
    let mut b = vec![index];
    b.extend_from_slice(&text[at..text.len().min(at + CHUNK)]);
    Some(b)
}

/// The part a `Start` carries: its index and its bytes.
pub fn read_chunk(body: &[u8]) -> Option<(u8, &[u8])> {
    let (i, rest) = body.split_first()?;
    (!rest.is_empty() && rest.len() <= CHUNK).then_some((*i, rest))
}
