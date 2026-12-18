//! Finding the games hosted on the local network (docs/multiplayer-implementation.md, section 5.8): a guest asks, every host that hosts "on the
//! local network" answers it with one small record. Nothing here opens a socket; `btm-netplay` owns them.
//!
//! A guest sends a query to the broadcast address on UDP port `PORT`; each such host listens on that port and answers the address the
//! query came from, from that port. A host "over the internet" does not listen: its code is for the people it gives it to.
//!
//! The query, exactly `QUERY_LEN` bytes:
//!
//! | Bytes | What |
//! | --- | --- |
//! | 4 | `MAGIC`, `BTMD` (the match's datagrams begin with `bT`) |
//! | 1 | `VERSION`, 1 |
//! | 1 | 1, a query |
//! | 8 | a number the guest chose; the answer carries it back |
//! | 146 | zeros: the query is as long as the longest answer, so that an answer is never a bigger datagram than the query it answers |
//!
//! The answer, at most `MAX_ANSWER` bytes, every byte accounted for:
//!
//! | Bytes | What |
//! | --- | --- |
//! | 4, 1, 1 | `MAGIC`, `VERSION`, 2 (an answer) |
//! | 8 | the query's number |
//! | 1, 1 | the seats taken (by people and computer players) and the seats in all (1 to 10) |
//! | 1 + n | the host's player name: n (at most `MAX_NAME`) bytes of UTF-8, no control character |
//! | 1 + n | the map's name: n (at most `MAX_MAP`) bytes of UTF-8, no control character |
//! | 1 + n | the invite code (n is 28), which a guest joins with as with a code it was given |
//!
//! Every field is read with its bounds checked: these datagrams come from anyone on the network.
use crate::invite::Invite;
use crate::join::MAX_NAME;

/// The UDP port a host on the local network listens on for queries.
pub const PORT: u16 = 40917;
pub const MAGIC: [u8; 4] = *b"BTMD";
pub const VERSION: u8 = 1;
const QUERY: u8 = 1;
const ANSWER: u8 = 2;
/// The length of a query, and the most an answer may be.
pub const QUERY_LEN: usize = 160;
pub const MAX_ANSWER: usize = QUERY_LEN;
/// The most bytes of a map's name an answer carries.
pub const MAX_MAP: usize = 32;
/// The length of an invite code as `Invite::encode` writes it.
const CODE_LEN: usize = 28;

/// A query: its number.
pub fn query(nonce: u64) -> [u8; QUERY_LEN] {
    let mut q = [0u8; QUERY_LEN];
    q[..4].copy_from_slice(&MAGIC);
    q[4] = VERSION;
    q[5] = QUERY;
    q[6..14].copy_from_slice(&nonce.to_le_bytes());
    q
}

/// The number of a datagram that is a query of this version; None for anything else (which is not answered).
pub fn read_query(d: &[u8]) -> Option<u64> {
    if d.len() != QUERY_LEN || d[..4] != MAGIC || d[4] != VERSION || d[5] != QUERY {
        return None;
    }
    Some(u64::from_le_bytes(d[6..14].try_into().ok()?))
}

/// What a host says of its game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub name: String,
    pub map: String,
    pub taken: u8,
    pub total: u8,
    pub code: String,
}

/// A text cut to at most `max` bytes at a character, control characters made spaces.
fn fit(s: &str, max: usize) -> String {
    crate::join::clean_text(s, max)
}

fn text_ok(b: &[u8], max: usize) -> Option<String> {
    if b.len() > max {
        return None;
    }
    let s = std::str::from_utf8(b).ok()?;
    if s.chars().any(|c| c.is_control()) {
        return None;
    }
    Some(s.to_string())
}

/// The answer to the query numbered `nonce`: the name and the map are cut to fit; None when the game is not one to tell (no valid
/// code, no seat, more taken than there are).
pub fn answer(nonce: u64, g: &Game) -> Option<Vec<u8>> {
    if g.total == 0 || g.total > 10 || g.taken > g.total || g.code.len() != CODE_LEN || Invite::decode(&g.code).is_err() {
        return None;
    }
    let name = fit(&g.name, MAX_NAME);
    let map = fit(&g.map, MAX_MAP);
    let mut a = Vec::with_capacity(MAX_ANSWER);
    a.extend_from_slice(&MAGIC);
    a.push(VERSION);
    a.push(ANSWER);
    a.extend_from_slice(&nonce.to_le_bytes());
    a.push(g.taken);
    a.push(g.total);
    for t in [name.as_bytes(), map.as_bytes(), g.code.as_bytes()] {
        a.push(t.len() as u8);
        a.extend_from_slice(t);
    }
    debug_assert!(a.len() <= MAX_ANSWER);
    Some(a)
}

/// An answer of this version: its number and the game. None for anything that is not exactly one well-formed answer.
pub fn read_answer(d: &[u8]) -> Option<(u64, Game)> {
    if d.len() < 16 || d.len() > MAX_ANSWER || d[..4] != MAGIC || d[4] != VERSION || d[5] != ANSWER {
        return None;
    }
    let nonce = u64::from_le_bytes(d[6..14].try_into().ok()?);
    let (taken, total) = (d[14], d[15]);
    if total == 0 || total > 10 || taken > total {
        return None;
    }
    let mut p = 16;
    let mut field = |max: usize| -> Option<String> {
        let n = *d.get(p)? as usize;
        let b = d.get(p + 1..p + 1 + n)?;
        p += 1 + n;
        text_ok(b, max)
    };
    let name = field(MAX_NAME)?;
    let map = field(MAX_MAP)?;
    let code = field(CODE_LEN)?;
    if p != d.len() || code.len() != CODE_LEN || Invite::decode(&code).is_err() {
        return None;
    }
    Some((nonce, Game { name, map, taken, total, code }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn code() -> String {
        Invite { addr: Ipv4Addr::new(192, 168, 1, 20), port: 50123, secret: [7; 5], symmetric: false, mapped: false }.encode()
    }

    fn game() -> Game {
        Game { name: "Alice".into(), map: "Painted Desert".into(), taken: 1, total: 4, code: code() }
    }

    #[test]
    fn a_query_reads_back_and_nothing_else_is_one() {
        let q = query(0x1122_3344_5566_7788);
        assert_eq!(q.len(), QUERY_LEN);
        assert_eq!(read_query(&q), Some(0x1122_3344_5566_7788));
        // a byte short, a byte long, another magic, another version, an answer's kind
        assert_eq!(read_query(&q[..QUERY_LEN - 1]), None);
        let mut long = q.to_vec();
        long.push(0);
        assert_eq!(read_query(&long), None);
        for (i, v) in [(0, b'b'), (4, 2), (5, 2)] {
            let mut x = q;
            x[i] = v;
            assert_eq!(read_query(&x), None, "byte {i}");
        }
        // the match's frame is not a query
        let mut m = q;
        m[..2].copy_from_slice(&crate::packet::MAGIC);
        assert_eq!(read_query(&m), None);
        assert_eq!(read_query(&[]), None);
    }

    #[test]
    fn an_answer_reads_back_and_is_never_longer_than_a_query() {
        let a = answer(42, &game()).unwrap();
        assert_eq!(read_answer(&a), Some((42, game())));
        // the longest name and map there may be
        let g = Game { name: "W".repeat(40), map: "M".repeat(80), taken: 10, total: 10, code: code() };
        let a = answer(1, &g).unwrap();
        assert!(a.len() <= QUERY_LEN, "{}", a.len());
        let (_, back) = read_answer(&a).unwrap();
        assert_eq!((back.name.len(), back.map.len()), (MAX_NAME, MAX_MAP));
        // a name of characters of several bytes is cut at a character
        let g = Game { name: "é".repeat(15), ..game() };
        let (_, back) = read_answer(&answer(1, &g).unwrap()).unwrap();
        assert_eq!(back.name, "é".repeat(10));
    }

    #[test]
    fn no_answer_for_a_game_not_to_tell() {
        assert!(answer(1, &Game { code: String::new(), ..game() }).is_none());
        assert!(answer(1, &Game { code: "BTM-0000-0000-0000-0000-0000".into(), ..game() }).is_none());
        assert!(answer(1, &Game { total: 0, taken: 0, ..game() }).is_none());
        assert!(answer(1, &Game { total: 11, ..game() }).is_none());
        assert!(answer(1, &Game { taken: 5, ..game() }).is_none());
    }

    #[test]
    fn a_malformed_answer_is_refused() {
        let good = answer(9, &game()).unwrap();
        // every cut of it
        for n in 0..good.len() {
            assert_eq!(read_answer(&good[..n]), None, "cut to {n}");
        }
        // a byte more
        let mut x = good.clone();
        x.push(0);
        assert_eq!(read_answer(&x), None);
        // another magic, version, kind; seats that cannot be
        for (i, v) in [(0, b'X'), (4, 9), (5, 1), (14, 5), (15, 0), (15, 11)] {
            let mut x = good.clone();
            x[i] = v;
            assert_eq!(read_answer(&x), None, "byte {i} = {v}");
        }
        // a length that runs past the end
        let mut x = good.clone();
        x[16] = 200;
        assert_eq!(read_answer(&x), None);
        // a name with a control character, or not UTF-8
        for bad in [&b"Al\x07ce"[..], &b"Al\xffce"[..]] {
            let mut x = good[..16].to_vec();
            x.push(bad.len() as u8);
            x.extend_from_slice(bad);
            x.extend_from_slice(&good[16 + 1 + 5..]);
            assert_eq!(read_answer(&x), None);
        }
        // a code that was changed by one character, so that its check fails
        let mut x = good.clone();
        let last = x.len() - 1;
        x[last] = if x[last] == b'0' { b'1' } else { b'0' };
        assert_eq!(read_answer(&x), None);
        // a query is not an answer, nor an answer a query
        assert_eq!(read_answer(&query(9)), None);
        assert_eq!(read_query(&good), None);
        // longer than any answer may be
        assert_eq!(read_answer(&[0u8; MAX_ANSWER + 1]), None);
    }

    #[test]
    fn random_bytes_never_make_an_answer_or_a_panic() {
        // a small generator of bytes, so that the test needs nothing more
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s
        };
        let good = answer(3, &game()).unwrap();
        for _ in 0..20000 {
            let n = (next() % 200) as usize;
            let mut d: Vec<u8> = (0..n).map(|_| next() as u8).collect();
            if next() % 2 == 0 && n >= 16 {
                d[..6].copy_from_slice(&good[..6]);
            }
            let _ = read_query(&d);
            if let Some((_, g)) = read_answer(&d) {
                // only a well-formed answer: it is written back the same
                assert_eq!(answer(u64::from_le_bytes(d[6..14].try_into().unwrap()), &g).unwrap(), d);
            }
        }
        // one byte of a good answer changed at a time: never a panic
        for i in 0..good.len() {
            for v in [0u8, 1, 0x7f, 0x80, 0xff] {
                let mut x = good.clone();
                x[i] = v;
                let _ = read_answer(&x);
            }
        }
    }
}
