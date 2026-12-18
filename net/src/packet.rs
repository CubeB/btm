//! The frame of a datagram (docs/multiplayer-implementation.md, section 4.3): `magic` (2 bytes), `version` (1), `type` (1), `link id` (8),
//! `packet number` (8), the body, and the tag (8). All integers little endian, at most 1200 bytes.
use crate::mac::{self, Key, TAG};

pub const MAGIC: [u8; 2] = *b"bT";
pub const VERSION: u8 = 1;
pub const MAX_DATAGRAM: usize = 1200;
pub const HEADER: usize = 20;
/// The most a body can hold.
pub const MAX_BODY: usize = MAX_DATAGRAM - HEADER - TAG;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Type {
    Hello = 1,
    Welcome = 2,
    Lobby = 3,
    Ready = 4,
    Start = 5,
    Loaded = 6,
    Input = 7,
    Bundles = 8,
    State = 9,
    Verdict = 10,
    Ping = 11,
    Pong = 12,
    Punch = 13,
    Bye = 14,
    /// a guest's change to its own seat in the lobby (its side, colour or team), tagged with the key of its link
    Seat = 15,
}

impl Type {
    pub fn from_u8(v: u8) -> Option<Type> {
        use Type::*;
        Some(match v {
            1 => Hello,
            2 => Welcome,
            3 => Lobby,
            4 => Ready,
            5 => Start,
            6 => Loaded,
            7 => Input,
            8 => Bundles,
            9 => State,
            10 => Verdict,
            11 => Ping,
            12 => Pong,
            13 => Punch,
            14 => Bye,
            15 => Seat,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    /// shorter than a frame or longer than a datagram may be
    Size,
    Magic,
    Version,
    Type,
    Tag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet<'a> {
    pub ty: Type,
    pub link: u64,
    pub number: u64,
    pub body: &'a [u8],
}

/// The datagram of a packet. None when the body does not fit.
pub fn seal(key: &Key, ty: Type, link: u64, number: u64, body: &[u8]) -> Option<Vec<u8>> {
    if body.len() > MAX_BODY {
        return None;
    }
    let mut d = Vec::with_capacity(HEADER + body.len() + TAG);
    d.extend_from_slice(&MAGIC);
    d.push(VERSION);
    d.push(ty as u8);
    d.extend_from_slice(&link.to_le_bytes());
    d.extend_from_slice(&number.to_le_bytes());
    d.extend_from_slice(body);
    let t = mac::tag(key, &d);
    d.extend_from_slice(&t);
    Some(d)
}

/// The type and the link id a datagram claims, read before its tag is checked: they say which key to check it with. Nothing else may
/// be done on their word.
pub fn peek(d: &[u8]) -> Result<(Type, u64), Reject> {
    if d.len() < HEADER + TAG || d.len() > MAX_DATAGRAM {
        return Err(Reject::Size);
    }
    if d[0..2] != MAGIC {
        return Err(Reject::Magic);
    }
    if d[2] != VERSION {
        return Err(Reject::Version);
    }
    let ty = Type::from_u8(d[3]).ok_or(Reject::Type)?;
    Ok((ty, u64::from_le_bytes(d[4..12].try_into().unwrap())))
}

/// The packet of a datagram whose tag is `key`'s.
pub fn open<'a>(key: &Key, d: &'a [u8]) -> Result<Packet<'a>, Reject> {
    let (ty, link) = peek(d)?;
    let (data, tag) = d.split_at(d.len() - TAG);
    if !mac::tag_ok(key, data, tag) {
        return Err(Reject::Tag);
    }
    Ok(Packet { ty, link, number: u64::from_le_bytes(d[12..20].try_into().unwrap()), body: &data[HEADER..] })
}

/// Which packet numbers of a link and direction have been taken: a number is taken once, and one more than 64 below the highest
/// taken is refused, so a captured packet sent again does nothing.
#[derive(Clone, Debug, Default)]
pub struct Window {
    top: u64,
    /// bit *i* is set when `top` − *i* was taken
    seen: u64,
    any: bool,
}

impl Window {
    /// Whether `n` is above every number taken: the newest packet of the link so far.
    pub fn newest(&self, n: u64) -> bool {
        !self.any || n > self.top
    }
    /// Whether `n` is new; when it is, it is taken.
    pub fn accept(&mut self, n: u64) -> bool {
        if !self.any {
            self.any = true;
            self.top = n;
            self.seen = 1;
            return true;
        }
        if n > self.top {
            let up = n - self.top;
            self.seen = if up >= 64 { 0 } else { self.seen << up };
            self.seen |= 1;
            self.top = n;
            return true;
        }
        let back = self.top - n;
        if back >= 64 || self.seen & (1 << back) != 0 {
            return false;
        }
        self.seen |= 1 << back;
        true
    }
}
