//! Joining a match (docs/multiplayer-plan.md, sections 4.3 and 5.4): a guest's `Hello` and the host's `Welcome`.
//!
//! Both are tagged with the key made of the invite's secret alone, since the keys of the link need both nonces, which these two
//! packets carry. A `Hello` or a `Welcome` sent again by a stranger gains nothing: the keys of the link come from both nonces, and
//! without the secret nothing tagged with them can be made.
//!
//! This is the join milestone 3 needs. The lobby, the match configuration and the digests of the build and the data are milestone 4's.
use crate::mac::{self, Key};
use crate::packet::{self, Type};
use crate::wire::{Rd, Wr};

pub const PROTOCOL: u8 = 1;
pub const MAX_NAME: usize = 20;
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
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Welcome {
    Joined {
        nonce: [u8; 16],
        link: u64,
        /// the guest's slot, the hash of the match's text and its length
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
    let mut out = String::new();
    for c in s.chars() {
        if out.len() + c.len_utf8() > MAX_NAME {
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
        let name = clean_name(&self.name);
        w.u8(name.len() as u8);
        w.bytes(name.as_bytes());
        packet::seal(&mac::hello_key(secret), Type::Hello, 0, 0, &w.0).expect("a hello fits a datagram")
    }

    /// The `Hello` of a datagram tagged with the secret's key. `Err(Some(_))` is a `Hello` of someone who has the secret and must be
    /// refused; `Err(None)` is anything else, which gets no answer.
    pub fn open(secret: &[u8], d: &[u8]) -> Result<Hello, Option<Refusal>> {
        let p = packet::open(&mac::hello_key(secret), d).map_err(|_| None)?;
        if p.ty != Type::Hello {
            return Err(None);
        }
        let mut r = Rd::new(p.body);
        let nonce: [u8; 16] = r.bytes(16).ok_or(None)?.try_into().unwrap();
        if r.u8().ok_or(None)? != PROTOCOL {
            return Err(Some(Refusal::Protocol));
        }
        let slot = r.u8().ok_or(None)?;
        let config: [u8; 32] = r.bytes(32).ok_or(None)?.try_into().unwrap();
        let build: [u8; 32] = r.bytes(32).ok_or(None)?.try_into().unwrap();
        let data: [u8; 32] = r.bytes(32).ok_or(None)?.try_into().unwrap();
        let n = r.u8().ok_or(None)? as usize;
        if n > MAX_NAME {
            return Err(None);
        }
        let name = clean_name(&String::from_utf8_lossy(r.bytes(n).ok_or(None)?));
        r.end().ok_or(None)?;
        Ok(Hello { nonce, slot, config, build, data, name })
    }
}

impl Welcome {
    pub fn seal(&self, secret: &[u8], guest_nonce: &[u8; 16]) -> Vec<u8> {
        let mut w = Wr::default();
        // the guest's nonce, so that a welcome is an answer to one hello and to no other
        w.bytes(guest_nonce);
        match self {
            Welcome::Joined { nonce, link, slot, config, text_len, first_tick, delay, hash_every } => {
                w.u8(0);
                w.bytes(nonce);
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
                let (link, slot) = (r.u64()?, r.u8()?);
                let config: [u8; 32] = r.bytes(32)?.try_into().unwrap();
                let (text_len, first_tick, delay, hash_every) = (r.u16()?, r.u32()?, r.u32()?, r.u32()?);
                if hash_every == 0 || delay > 60 || slot >= 10 || text_len as usize > MAX_MATCH_TEXT {
                    return None;
                }
                Welcome::Joined { nonce, link, slot, config, text_len, first_tick, delay, hash_every }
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

/// The keys of a link, from each end: what the guest tags with and what the host tags with.
pub fn link_keys(secret: &[u8], guest_nonce: &[u8; 16], host_nonce: &[u8; 16]) -> (Key, Key) {
    (mac::link_key(secret, guest_nonce, host_nonce, true), mac::link_key(secret, guest_nonce, host_nonce, false))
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
