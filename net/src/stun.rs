//! The client side of a STUN Binding request (RFC 5389), which tells a machine the address its socket has from outside
//! (docs/multiplayer-implementation.md, section 5.3).
//!
//! What is sent is 20 bytes: the fixed header and a random transaction id. No name, no attribute, nothing of the game. The server
//! necessarily sees the public address the request comes from. The answer's XOR-MAPPED-ADDRESS is read, and MAPPED-ADDRESS only when
//! the other is absent. Message integrity and the fingerprint are not checked: the request carries no credential to check them with,
//! and the answer is used only as a hint of an address.
use std::net::{Ipv4Addr, SocketAddrV4};

pub const COOKIE: u32 = 0x2112_a442;
pub type Txid = [u8; 12];

/// The Binding request with this transaction id.
pub fn request(txid: &Txid) -> [u8; 20] {
    let mut b = [0u8; 20];
    b[0..2].copy_from_slice(&0x0001u16.to_be_bytes());
    b[4..8].copy_from_slice(&COOKIE.to_be_bytes());
    b[8..20].copy_from_slice(txid);
    b
}

/// The transaction id of something that has the form of a STUN message, to find the request it may answer.
pub fn txid_of(d: &[u8]) -> Option<Txid> {
    if d.len() < 20 || d[0] & 0xc0 != 0 || d[4..8] != COOKIE.to_be_bytes() {
        return None;
    }
    d[8..20].try_into().ok()
}

/// The address a Binding success response to the request `txid` reports. None for anything else: another transaction, another
/// message type, an error response, a length that is not the datagram's, an attribute that runs past the end, no IPv4 address.
pub fn response(txid: &Txid, d: &[u8]) -> Option<SocketAddrV4> {
    if txid_of(d)? != *txid || d[0..2] != 0x0101u16.to_be_bytes() {
        return None;
    }
    let len = u16::from_be_bytes([d[2], d[3]]) as usize;
    if len % 4 != 0 || d.len() != 20 + len {
        return None;
    }
    let mut at = 20;
    let (mut xor, mut plain) = (None, None);
    while at < d.len() {
        if at + 4 > d.len() {
            return None;
        }
        let ty = u16::from_be_bytes([d[at], d[at + 1]]);
        let n = u16::from_be_bytes([d[at + 2], d[at + 3]]) as usize;
        let v = d.get(at + 4..at + 4 + n)?;
        // an address attribute: a zero byte, the family (1 is IPv4), the port and the address
        if (ty == 0x0020 || ty == 0x0001) && n == 8 && v[1] == 1 {
            let port = u16::from_be_bytes([v[2], v[3]]);
            let addr = u32::from_be_bytes([v[4], v[5], v[6], v[7]]);
            if ty == 0x0020 {
                xor.get_or_insert(SocketAddrV4::new(Ipv4Addr::from(addr ^ COOKIE), port ^ (COOKIE >> 16) as u16));
            } else {
                plain.get_or_insert(SocketAddrV4::new(Ipv4Addr::from(addr), port));
            }
        }
        // attributes are padded to four bytes
        at += 4 + n.div_ceil(4) * 4;
    }
    if at != d.len() {
        return None;
    }
    xor.or(plain).filter(|a| a.port() != 0 && !a.ip().is_unspecified())
}

/// A Binding success response, as a server makes it: for the fake server of the tests.
pub fn make_response(txid: &Txid, seen: SocketAddrV4, xor: bool) -> Vec<u8> {
    let mut b = Vec::with_capacity(32);
    b.extend_from_slice(&0x0101u16.to_be_bytes());
    b.extend_from_slice(&12u16.to_be_bytes());
    b.extend_from_slice(&COOKIE.to_be_bytes());
    b.extend_from_slice(txid);
    let (port, addr) = (seen.port(), u32::from(*seen.ip()));
    if xor {
        b.extend_from_slice(&[0x00, 0x20, 0x00, 0x08, 0x00, 0x01]);
        b.extend_from_slice(&(port ^ (COOKIE >> 16) as u16).to_be_bytes());
        b.extend_from_slice(&(addr ^ COOKIE).to_be_bytes());
    } else {
        b.extend_from_slice(&[0x00, 0x01, 0x00, 0x08, 0x00, 0x01]);
        b.extend_from_slice(&port.to_be_bytes());
        b.extend_from_slice(&addr.to_be_bytes());
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 5769, section 2.2, "Sample IPv4 Response": mapped address 192.0.2.1, port 32853.
    const SAMPLE: [u8; 80] = [
        0x01, 0x01, 0x00, 0x3c, 0x21, 0x12, 0xa4, 0x42, 0xb7, 0xe7, 0xa7, 0x01, 0xbc, 0x34, 0xd6, 0x86, 0xfa, 0x87, 0xdf, 0xae, 0x80, 0x22, 0x00, 0x0b, 0x74, 0x65, 0x73,
        0x74, 0x20, 0x76, 0x65, 0x63, 0x74, 0x6f, 0x72, 0x20, 0x00, 0x20, 0x00, 0x08, 0x00, 0x01, 0xa1, 0x47, 0xe1, 0x12, 0xa6, 0x43, 0x00, 0x08, 0x00, 0x14, 0x2b, 0x91,
        0xf5, 0x99, 0xfd, 0x9e, 0x90, 0xc3, 0x8c, 0x74, 0x89, 0xf9, 0x2a, 0xf9, 0xba, 0x53, 0xf0, 0x6b, 0xe7, 0xd7, 0x80, 0x28, 0x00, 0x04, 0xc0, 0x7d, 0x4c, 0x96,
    ];
    const TXID: Txid = [0xb7, 0xe7, 0xa7, 0x01, 0xbc, 0x34, 0xd6, 0x86, 0xfa, 0x87, 0xdf, 0xae];

    #[test]
    fn the_published_response_gives_its_address() {
        assert_eq!(response(&TXID, &SAMPLE), Some(SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 32853)));
        assert_eq!(txid_of(&SAMPLE), Some(TXID));
        // the request of the same transaction starts as the published request does (RFC 5769, 2.1), with no attribute
        let r = request(&TXID);
        assert_eq!(r[..2], [0x00, 0x01]);
        assert_eq!(r[2..4], [0, 0]);
        assert_eq!(r[4..], SAMPLE[4..20]);
    }

    #[test]
    fn a_response_that_is_cut_changed_or_of_another_request_is_not_taken() {
        let mut other = TXID;
        other[3] ^= 1;
        assert_eq!(response(&other, &SAMPLE), None);
        for n in 0..SAMPLE.len() {
            assert_eq!(response(&TXID, &SAMPLE[..n]), None, "prefix {n}");
        }
        let mut longer = SAMPLE.to_vec();
        longer.push(0);
        assert_eq!(response(&TXID, &longer), None);
        // every flipped bit: never a failure, and an address only when the message still holds together
        let want = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 32853);
        let mut same = 0;
        for i in 0..SAMPLE.len() * 8 {
            let mut e = SAMPLE;
            e[i / 8] ^= 1 << (i % 8);
            if response(&TXID, &e) == Some(want) {
                same += 1;
            }
        }
        // the bits of the software name, the integrity and the fingerprint are not read
        assert!(same > 200 && same < 400, "{same}");
        // an error response, a request, an indication
        for ty in [[0x01, 0x11], [0x00, 0x01], [0x00, 0x11]] {
            let mut e = SAMPLE;
            e[0..2].copy_from_slice(&ty);
            assert_eq!(response(&TXID, &e), None);
        }
        // random bytes with the look of a response
        let mut x = 0x1234_5678_9abc_def0u64;
        for _ in 0..20_000 {
            let mut e = SAMPLE.to_vec();
            for b in e.iter_mut().skip(20) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                *b = x as u8;
            }
            let _ = response(&TXID, &e);
            e.truncate(20 + (x % 60) as usize);
            let _ = response(&TXID, &e);
            let _ = txid_of(&e[..(x % 24) as usize]);
        }
    }

    #[test]
    fn both_address_attributes_are_read_and_the_xored_one_wins() {
        let seen = SocketAddrV4::new(Ipv4Addr::new(198, 51, 100, 7), 40000);
        assert_eq!(response(&TXID, &make_response(&TXID, seen, true)), Some(seen));
        assert_eq!(response(&TXID, &make_response(&TXID, seen, false)), Some(seen));
        // both present and different: the xored one
        let other = SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 1), 5);
        let mut both = make_response(&TXID, other, false);
        both.extend_from_slice(&make_response(&TXID, seen, true)[20..]);
        both[3] = 24;
        assert_eq!(response(&TXID, &both), Some(seen));
        // an IPv6 address alone gives nothing, and a zero port is no address
        let mut v6 = make_response(&TXID, seen, true);
        v6[25] = 2;
        assert_eq!(response(&TXID, &v6), None);
        assert_eq!(response(&TXID, &make_response(&TXID, SocketAddrV4::new(Ipv4Addr::new(198, 51, 100, 7), 0), false)), None);
    }
}
