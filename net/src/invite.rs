//! The invite code (docs/multiplayer-plan.md, section 5.2): `BTM-` and 32 characters of Crockford's base32, which hold 20 bytes.
//!
//! | Bytes | Content |
//! | --- | --- |
//! | 1 | the version (high 4 bits) and flags (bit 0: a private address; bit 1: the host's router maps per destination) |
//! | 4 | the host's IPv4 address |
//! | 2 | the host's UDP port, big endian |
//! | 10 | the session secret |
//! | 3 | a check: the first 3 bytes of a hash of the 17 before, so that a slip is refused before anything is sent |
//!
//! Base32 is an encoding, not encryption: whoever sees the code sees the address and the secret. A reply code (section 5.4) has the
//! same form, with the guest's address and the same secret.
use std::net::Ipv4Addr;

pub const VERSION: u8 = 1;
pub const SECRET: usize = 10;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub addr: Ipv4Addr,
    pub port: u16,
    pub secret: [u8; SECRET],
    /// the host's router gives a different outside port for each destination: only a guest the host can reach will get in
    pub symmetric: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    /// not 32 characters after `BTM`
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
            Bad::Length => "the code is not complete: it is BTM- and 32 more characters".to_string(),
            Bad::Character(c) => format!("the code has a character no code has: {c:?}"),
            Bad::Check => "the code was mistyped somewhere".to_string(),
            Bad::Version => "the code is of another version of the program".to_string(),
            Bad::Address => "the code holds an address nothing can be sent to".to_string(),
        }
    }
}

/// An address of a private network, of this machine or of a link: one that only means something near the host.
pub fn is_private(a: Ipv4Addr) -> bool {
    a.is_private() || a.is_loopback() || a.is_link_local()
}

fn check(first17: &[u8]) -> [u8; 3] {
    let h = blake3::derive_key("btm-net 1 invite", first17);
    [h[0], h[1], h[2]]
}

impl Invite {
    fn bytes(&self) -> [u8; 20] {
        let mut b = [0u8; 20];
        b[0] = VERSION << 4 | (self.symmetric as u8) << 1 | is_private(self.addr) as u8;
        b[1..5].copy_from_slice(&self.addr.octets());
        b[5..7].copy_from_slice(&self.port.to_be_bytes());
        b[7..17].copy_from_slice(&self.secret);
        let c = check(&b[..17]);
        b[17..].copy_from_slice(&c);
        b
    }

    /// `BTM-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX`.
    pub fn encode(&self) -> String {
        let b = self.bytes();
        let mut out = String::from("BTM");
        // 160 bits, five at a time from the first bit
        for i in 0..32 {
            let bit = i * 5;
            let two = (b[bit / 8] as u16) << 8 | *b.get(bit / 8 + 1).unwrap_or(&0) as u16;
            let v = (two >> (11 - bit % 8)) & 31;
            if i % 4 == 0 {
                out.push('-');
            }
            out.push(ALPHABET[v as usize] as char);
        }
        out
    }

    /// Reads a code as a person may have typed it: in either case, with or without the dashes and spaces, `O` for 0 and `I` or `L`
    /// for 1.
    pub fn decode(s: &str) -> Result<Invite, Bad> {
        let mut chars: Vec<char> = s.chars().filter(|c| !c.is_whitespace() && *c != '-').map(|c| c.to_ascii_uppercase()).collect();
        if chars.len() == 35 && chars[..3] == ['B', 'T', 'M'] {
            chars.drain(..3);
        }
        if chars.len() != 32 {
            return Err(Bad::Length);
        }
        let mut b = [0u8; 20];
        for (i, c) in chars.iter().enumerate() {
            let c2 = match c {
                'O' => '0',
                'I' | 'L' => '1',
                c => *c,
            };
            let v = ALPHABET.iter().position(|a| *a as char == c2).ok_or(Bad::Character(*c))? as u16;
            let bit = i * 5;
            let two = v << (11 - bit % 8);
            b[bit / 8] |= (two >> 8) as u8;
            if bit / 8 + 1 < 20 {
                b[bit / 8 + 1] |= two as u8;
            }
        }
        if check(&b[..17]) != b[17..] {
            return Err(Bad::Check);
        }
        if b[0] >> 4 != VERSION {
            return Err(Bad::Version);
        }
        let addr = Ipv4Addr::new(b[1], b[2], b[3], b[4]);
        let port = u16::from_be_bytes([b[5], b[6]]);
        // the flag must say what the address is: a code that calls an outside address private, or the reverse, was not made by us
        if port == 0 || addr.is_unspecified() || addr.is_broadcast() || addr.is_multicast() || (b[0] & 1 != 0) != is_private(addr) || b[0] & 0x0c != 0 {
            return Err(Bad::Address);
        }
        let mut secret = [0u8; SECRET];
        secret.copy_from_slice(&b[7..17]);
        Ok(Invite { addr, port, secret, symmetric: b[0] & 2 != 0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Invite {
        Invite { addr: Ipv4Addr::new(203, 0, 113, 5), port: 4711, secret: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10], symmetric: false }
    }

    #[test]
    fn a_code_round_trips_in_the_forms_a_person_types() {
        for inv in [
            sample(),
            Invite { addr: Ipv4Addr::new(192, 168, 1, 20), port: 65535, secret: [0xff; 10], symmetric: true },
            Invite { addr: Ipv4Addr::new(127, 0, 0, 1), port: 1, secret: [0; 10], symmetric: false },
        ] {
            let code = inv.encode();
            assert_eq!(code.len(), 3 + 8 + 32);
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
        let code = sample().encode();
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
                assert!(Invite::decode(&s).is_err(), "position {i} as {a}");
                tried += 1;
            }
        }
        assert_eq!(tried, 32 * 31);
        // two neighbours swapped
        for i in 0..body.len() - 1 {
            if body[i] != body[i + 1] {
                let mut b = body.clone();
                b.swap(i, i + 1);
                assert!(Invite::decode(&b.into_iter().collect::<String>()).is_err(), "swap at {i}");
            }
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
        // a code made by hand with a right check and a wrong content
        let made = |first: u8, addr: [u8; 4], port: u16| {
            let mut b = [0u8; 20];
            b[0] = first;
            b[1..5].copy_from_slice(&addr);
            b[5..7].copy_from_slice(&port.to_be_bytes());
            let c = check(&b[..17]);
            b[17..].copy_from_slice(&c);
            let mut out = String::new();
            for i in 0..32 {
                let bit = i * 5;
                let two = (b[bit / 8] as u16) << 8 | *b.get(bit / 8 + 1).unwrap_or(&0) as u16;
                out.push(ALPHABET[((two >> (11 - bit % 8)) & 31) as usize] as char);
            }
            out
        };
        assert!(Invite::decode(&made(0x10, [203, 0, 113, 5], 4711)).is_ok());
        assert_eq!(Invite::decode(&made(0x20, [203, 0, 113, 5], 4711)), Err(Bad::Version));
        assert_eq!(Invite::decode(&made(0x10, [203, 0, 113, 5], 0)), Err(Bad::Address));
        assert_eq!(Invite::decode(&made(0x10, [0, 0, 0, 0], 4711)), Err(Bad::Address));
        assert_eq!(Invite::decode(&made(0x10, [255, 255, 255, 255], 4711)), Err(Bad::Address));
        assert_eq!(Invite::decode(&made(0x10, [224, 0, 0, 1], 4711)), Err(Bad::Address));
        // the private flag must say what the address is, and the unused flag bits must be clear
        assert_eq!(Invite::decode(&made(0x11, [203, 0, 113, 5], 4711)), Err(Bad::Address));
        assert_eq!(Invite::decode(&made(0x10, [192, 168, 0, 9], 4711)), Err(Bad::Address));
        assert!(Invite::decode(&made(0x11, [192, 168, 0, 9], 4711)).is_ok());
        assert_eq!(Invite::decode(&made(0x14, [203, 0, 113, 5], 4711)), Err(Bad::Address));
        for b in [Bad::Length, Bad::Character('x'), Bad::Check, Bad::Version, Bad::Address] {
            assert!(!b.text().is_empty());
        }
    }
}
