//! The invite code (docs/multiplayer-implementation.md, section 5.2): `BTM-` and 20 characters of Crockford's base32, in groups of
//! four, which hold 100 bits:
//!
//! | Bits | Content |
//! | --- | --- |
//! | 2 | the format, 1 (a code of the earlier form, 32 characters, is refused as "of another version") |
//! | 1 | the host's router forwards the port to it: no reply code is needed |
//! | 1 | the host's router maps per destination |
//! | 32 | the host's IPv4 address |
//! | 16 | the host's UDP port |
//! | 40 | the session secret |
//! | 8 | a check: the CRC-8 (polynomial 0x07) of the 92 bits before it, so that every slip of one character is refused before anything is sent |
//!
//! Base32 is an encoding, not encryption: whoever sees the code sees the address and the secret. A reply code (section 5.4) has the
//! same form, with the guest's address and the same secret. The secret is never a key itself: `mac::stretch` makes the session's key
//! of it, slowly, once a session.
use std::net::Ipv4Addr;

/// The format of the code (2 bits).
pub const VERSION: u8 = 1;
/// The bytes of the secret.
pub const SECRET: usize = 5;
/// The characters of a code after `BTM`, and of a code of the earlier form.
pub const CHARS: usize = 20;
const OLD_CHARS: usize = 32;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub addr: Ipv4Addr,
    pub port: u16,
    pub secret: [u8; SECRET],
    /// the host's router gives a different outside port for each destination: only a guest the host can reach will get in
    pub symmetric: bool,
    /// the host's router was asked to forward the port to the host, and did: a guest that cannot get through has no use for a reply
    /// code
    pub mapped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    /// not 20 characters after `BTM`
    Length,
    /// a character that is in no code
    Character(char),
    /// a character was mistyped
    Check,
    /// a code of another version of the program
    Version,
    /// an address nothing can be sent to
    Address,
}

impl Bad {
    pub fn text(self) -> String {
        match self {
            Bad::Length => "the code is not complete: it is BTM- and 20 more characters".to_string(),
            Bad::Character(c) => format!("the code has a character no code has: {c:?}"),
            Bad::Check => "the code was mistyped somewhere".to_string(),
            Bad::Version => "this code is from another version of the program".to_string(),
            Bad::Address => "the code holds an address nothing can be sent to".to_string(),
        }
    }
}

/// An address of a private network, of this machine or of a link: one that only means something near the host.
pub fn is_private(a: Ipv4Addr) -> bool {
    a.is_private() || a.is_loopback() || a.is_link_local()
}

/// The CRC-8 (polynomial x^8 + x^2 + x + 1, from 0) of the first `n` bits of `v`, the first bit the highest: it finds every error
/// within 8 bits of each other, so every slip of one character (5 bits) of the code.
fn crc8(v: u128, n: u32) -> u8 {
    let mut c = 0u8;
    for i in (0..n).rev() {
        let bit = ((v >> i) & 1) as u8;
        let top = (c >> 7) ^ bit;
        c <<= 1;
        if top != 0 {
            c ^= 0x07;
        }
    }
    c
}

impl Invite {
    /// The 100 bits, in the low bits of a number.
    fn bits(&self) -> u128 {
        let mut v: u128 = VERSION as u128;
        v = v << 1 | self.mapped as u128;
        v = v << 1 | self.symmetric as u128;
        v = v << 32 | u32::from(self.addr) as u128;
        v = v << 16 | self.port as u128;
        for b in self.secret {
            v = v << 8 | b as u128;
        }
        v << 8 | crc8(v, 92) as u128
    }

    /// `BTM-XXXX-XXXX-XXXX-XXXX-XXXX`.
    pub fn encode(&self) -> String {
        let v = self.bits();
        let mut out = String::from("BTM");
        for i in 0..CHARS {
            if i % 4 == 0 {
                out.push('-');
            }
            out.push(ALPHABET[((v >> (5 * (CHARS - 1 - i))) & 31) as usize] as char);
        }
        out
    }

    /// Reads a code as a person may have typed it: in either case, with or without the dashes and spaces, `O` for 0 and `I` or `L`
    /// for 1.
    pub fn decode(s: &str) -> Result<Invite, Bad> {
        let mut chars: Vec<char> = s.chars().filter(|c| !c.is_whitespace() && *c != '-').map(|c| c.to_ascii_uppercase()).collect();
        if (chars.len() == 3 + CHARS || chars.len() == 3 + OLD_CHARS) && chars[..3] == ['B', 'T', 'M'] {
            chars.drain(..3);
        }
        if chars.len() == OLD_CHARS {
            return Err(Bad::Version);
        }
        if chars.len() != CHARS {
            return Err(Bad::Length);
        }
        let mut v: u128 = 0;
        for c in &chars {
            let c2 = match c {
                'O' => '0',
                'I' | 'L' => '1',
                c => *c,
            };
            let d = ALPHABET.iter().position(|a| *a as char == c2).ok_or(Bad::Character(*c))? as u128;
            v = v << 5 | d;
        }
        if crc8(v >> 8, 92) != (v & 0xff) as u8 {
            return Err(Bad::Check);
        }
        let v = v >> 8;
        let mut secret = [0u8; SECRET];
        for (i, b) in secret.iter_mut().enumerate() {
            *b = (v >> (8 * (SECRET - 1 - i))) as u8;
        }
        let v = v >> (8 * SECRET);
        let port = v as u16;
        let addr = Ipv4Addr::from((v >> 16) as u32);
        let (symmetric, mapped, version) = ((v >> 48) & 1 != 0, (v >> 49) & 1 != 0, (v >> 50) as u8);
        if version != VERSION {
            return Err(Bad::Version);
        }
        if port == 0 || addr.is_unspecified() || addr.is_broadcast() || addr.is_multicast() {
            return Err(Bad::Address);
        }
        Ok(Invite { addr, port, secret, symmetric, mapped })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Invite {
        Invite { addr: Ipv4Addr::new(203, 0, 113, 5), port: 4711, secret: [1, 2, 3, 4, 5], symmetric: false, mapped: false }
    }

    #[test]
    fn a_code_round_trips_in_the_forms_a_person_types() {
        for inv in [
            sample(),
            Invite { addr: Ipv4Addr::new(192, 168, 1, 20), port: 65535, secret: [0xff; 5], symmetric: true, mapped: false },
            Invite { addr: Ipv4Addr::new(203, 0, 113, 9), port: 50123, secret: [5; 5], symmetric: false, mapped: true },
            Invite { addr: Ipv4Addr::new(127, 0, 0, 1), port: 1, secret: [0; 5], symmetric: true, mapped: true },
        ] {
            let code = inv.encode();
            assert_eq!(code.len(), 3 + 5 + 20);
            assert!(code.starts_with("BTM-"));
            assert_eq!(Invite::decode(&code), Ok(inv.clone()));
            assert_eq!(Invite::decode(&code.to_lowercase()), Ok(inv.clone()));
            assert_eq!(Invite::decode(&code.replace('-', "")), Ok(inv.clone()));
            assert_eq!(Invite::decode(&code.replace('-', " ")), Ok(inv.clone()));
            assert_eq!(Invite::decode(&format!("  {code}\n")), Ok(inv.clone()));
            // without the prefix
            assert_eq!(Invite::decode(&code[4..]), Ok(inv.clone()));
            // the look-alikes
            let alike: String = code[4..].chars().map(|c| if c == '0' { 'o' } else if c == '1' { 'l' } else { c }).collect();
            assert_eq!(Invite::decode(&alike), Ok(inv.clone()));
            let alike: String = code[4..].chars().map(|c| if c == '1' { 'I' } else { c }).collect();
            assert_eq!(Invite::decode(&alike), Ok(inv));
        }
    }

    #[test]
    fn every_single_slip_is_refused() {
        for inv in [sample(), Invite { addr: Ipv4Addr::new(10, 1, 2, 3), port: 40000, secret: [0x5a, 0xa5, 0, 0xff, 9], symmetric: false, mapped: true }] {
            let code = inv.encode();
            let body: Vec<char> = code[4..].chars().filter(|c| *c != '-').collect();
            let mut tried = 0;
            for i in 0..body.len() {
                for a in ALPHABET.iter().map(|a| *a as char) {
                    if a == body[i] {
                        continue;
                    }
                    let mut b = body.clone();
                    b[i] = a;
                    let s: String = b.into_iter().collect();
                    assert_eq!(Invite::decode(&s), Err(Bad::Check), "position {i} as {a}");
                    tried += 1;
                }
            }
            assert_eq!(tried, 20 * 31);
            // two neighbours swapped: nearly always refused (a CRC of 8 bits misses about one in 256 of these)
            let mut missed = 0;
            for i in 0..body.len() - 1 {
                if body[i] != body[i + 1] {
                    let mut b = body.clone();
                    b.swap(i, i + 1);
                    missed += Invite::decode(&b.into_iter().collect::<String>()).is_ok() as u32;
                }
            }
            assert!(missed <= 1, "{missed}");
        }
    }

    #[test]
    fn what_is_not_a_code() {
        let code = sample().encode();
        assert_eq!(Invite::decode(""), Err(Bad::Length));
        assert_eq!(Invite::decode("BTM-"), Err(Bad::Length));
        assert_eq!(Invite::decode(&code[..code.len() - 1]), Err(Bad::Length));
        assert_eq!(Invite::decode(&format!("{code}0")), Err(Bad::Length));
        assert_eq!(Invite::decode(&code.replacen('-', "U", 1)), Err(Bad::Length));
        let with_u: String = code[4..].chars().enumerate().map(|(i, c)| if i == 6 { 'U' } else { c }).collect();
        assert_eq!(Invite::decode(&with_u), Err(Bad::Character('U')));
        let with_sign: String = code[4..].chars().enumerate().map(|(i, c)| if i == 6 { '!' } else { c }).collect();
        assert_eq!(Invite::decode(&with_sign), Err(Bad::Character('!')));
        // a code of the earlier form (32 characters): of another version, not mistyped
        assert_eq!(Invite::decode("BTM-25ZG-0001-XT3P-MHTP-ZXSX-SGR8-AZZP-PG0C"), Err(Bad::Version));
        assert_eq!(Invite::decode("25ZG0001XT3PMHTPZXSXSGR8AZZPPG0C"), Err(Bad::Version));
        assert!(Bad::Version.text().contains("another version"));
        // a code made by hand with a right check and a wrong content
        let made = |version: u128, addr: u32, port: u16| {
            let mut v = version << 2;
            v = v << 32 | addr as u128;
            v = v << 16 | port as u128;
            v <<= 40;
            v = v << 8 | crc8(v, 92) as u128;
            let mut out = String::new();
            for i in 0..20 {
                out.push(ALPHABET[((v >> (5 * (19 - i))) & 31) as usize] as char);
            }
            out
        };
        assert!(Invite::decode(&made(1, 0xcb00_7105, 4711)).is_ok());
        assert_eq!(Invite::decode(&made(2, 0xcb00_7105, 4711)), Err(Bad::Version));
        assert_eq!(Invite::decode(&made(0, 0xcb00_7105, 4711)), Err(Bad::Version));
        assert_eq!(Invite::decode(&made(1, 0xcb00_7105, 0)), Err(Bad::Address));
        assert_eq!(Invite::decode(&made(1, 0, 4711)), Err(Bad::Address));
        assert_eq!(Invite::decode(&made(1, 0xffff_ffff, 4711)), Err(Bad::Address));
        assert_eq!(Invite::decode(&made(1, 0xe000_0001, 4711)), Err(Bad::Address));
        for b in [Bad::Length, Bad::Character('x'), Bad::Check, Bad::Version, Bad::Address] {
            assert!(!b.text().is_empty());
        }
    }

    #[test]
    fn the_known_code() {
        // a fixed code, for the test tools that need a well-formed one
        let inv = Invite { addr: Ipv4Addr::new(127, 0, 0, 1), port: 9, secret: [1, 2, 3, 4, 5], symmetric: false, mapped: false };
        println!("known code: {}", inv.encode());
        assert_eq!(Invite::decode(&inv.encode()), Ok(inv));
    }
}
