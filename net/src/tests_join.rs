//! The join's packets.
use crate::join::{clean_name, link_keys, Hello, Refusal, Welcome, PROTOCOL};
use crate::mac;
use crate::packet::{self, Type};

#[test]
fn a_hello_of_another_protocol_is_refused_with_its_own_nonce() {
    let secret = b"a secret..";
    let mut body = vec![7u8; 16];
    body.push(PROTOCOL + 1);
    let d = packet::seal(&mac::hello_key(secret), Type::Hello, 0, 0, &body).unwrap();
    let Err(Some((nonce, why))) = Hello::open(secret, &d) else { panic!("not refused") };
    assert_eq!((nonce, why), ([7; 16], Refusal::Protocol));
    let w = Welcome::Refused(why).seal(secret, &nonce);
    assert_eq!(Welcome::open(secret, &[7; 16], &w), Some(Welcome::Refused(Refusal::Protocol)));
}

#[test]
fn a_hello_and_a_welcome_need_the_secret_and_answer_each_other() {
    let secret = b"a secret..";
    let hello = Hello { nonce: [7; 16], slot: 1, config: [9; 32], build: [4; 32], data: [5; 32], key: [6; 32], name: "Guest".to_string() };
    let d = hello.seal(secret);
    assert_eq!(Hello::open(secret, &d), Ok(hello.clone()));
    // another secret, a changed byte, a cut datagram: no answer at all
    assert_eq!(Hello::open(b"b secret..", &d), Err(None));
    for i in 0..d.len() {
        let mut e = d.clone();
        e[i] ^= 0x40;
        assert_eq!(Hello::open(secret, &e), Err(None), "byte {i}");
        assert_eq!(Hello::open(secret, &d[..i]), Err(None), "prefix {i}");
    }
    // a name is cut to 20 bytes and loses its control characters, on the way out and on the way in
    assert_eq!(clean_name("a\u{1b}[31mred\nname that is far too long"), "a [31mred name that ");
    let long = Hello { name: "x".repeat(50), ..hello.clone() };
    assert_eq!(Hello::open(secret, &long.seal(secret)).unwrap().name, "x".repeat(20));

    let joined = Welcome::Joined { nonce: [8; 16], key: [2; 32], link: 0xfeed, slot: 1, config: [3; 32], text_len: 2500, first_tick: 1, delay: 2, hash_every: 30 };
    let w = joined.seal(secret, &hello.nonce);
    assert_eq!(Welcome::open(secret, &hello.nonce, &w), Some(joined));
    // a welcome answers one hello: not another guest's, and not without the secret
    assert_eq!(Welcome::open(secret, &[6; 16], &w), None);
    assert_eq!(Welcome::open(b"b secret..", &hello.nonce, &w), None);
    for i in 0..w.len() {
        assert_eq!(Welcome::open(secret, &hello.nonce, &w[..i]), None);
    }
    for why in [Refusal::Protocol, Refusal::Config, Refusal::Slot, Refusal::Closed, Refusal::Build, Refusal::Data] {
        let w = Welcome::Refused(why).seal(secret, &hello.nonce);
        assert_eq!(Welcome::open(secret, &hello.nonce, &w), Some(Welcome::Refused(why)));
        assert!(!why.text().is_empty());
    }
    // a hello is not a welcome and a welcome is not a hello
    assert_eq!(Welcome::open(secret, &hello.nonce, &d), None);
    assert_eq!(Hello::open(secret, &w), Err(None));
    // the two ends make the same two keys, one for each direction
    let (a, b) = link_keys(secret, &[7; 16], &[8; 16], &[1; 32]);
    assert_ne!(a, b);
    assert_eq!((a, b), link_keys(secret, &[7; 16], &[8; 16], &[1; 32]));
}

#[test]
fn a_lobby_answers_one_guest_and_keeps_its_bounds() {
    use crate::join::{here, Lobby, LobbyState, Seat, MAX_MAP};
    let secret = b"a secret..";
    let nonce = [7u8; 16];
    let seats = vec![
        Seat { slot: 0, taken: true, name: "Alice".to_string() },
        Seat { slot: 1, taken: true, name: "Bob".to_string() },
        Seat { slot: 2, taken: false, name: String::new() },
    ];
    for state in [LobbyState::Waiting, LobbyState::Kicked, LobbyState::Started { config: [3; 32], text_len: 2500, slot: 1 }] {
        let l = Lobby { rev: 12, seats: seats.clone(), map: "Red Hot Lava".to_string(), state, extra: vec![1, 0, 1, 2, 2, 0, 1] };
        let d = l.seal(secret, &nonce);
        assert_eq!(Lobby::open(secret, &nonce, &d), Some(l.clone()));
        // not another guest's, not without the secret, not a changed byte, not a cut datagram
        assert_eq!(Lobby::open(secret, &[6; 16], &d), None);
        assert_eq!(Lobby::open(b"b secret..", &nonce, &d), None);
        for i in 0..d.len() {
            let mut e = d.clone();
            e[i] ^= 0x40;
            assert_eq!(Lobby::open(secret, &nonce, &e), None, "byte {i}");
            assert_eq!(Lobby::open(secret, &nonce, &d[..i]), None, "prefix {i}");
        }
    }
    // the names and the map are cut and lose their control characters, on the way out and on the way in
    let wild = Lobby {
        rev: 1,
        seats: vec![Seat { slot: 3, taken: true, name: "a\u{1b}[31mred\nname that is far too long".to_string() }],
        map: format!("map\r\n{}", "m".repeat(100)),
        state: LobbyState::Waiting,
        extra: Vec::new(),
    };
    let got = Lobby::open(secret, &nonce, &wild.seal(secret, &nonce)).unwrap();
    assert_eq!(got.seats[0].name, clean_name(&wild.seats[0].name));
    assert_eq!(got.seats[0].name, "a [31mred name that ");
    assert_eq!(got.map.len(), MAX_MAP);
    assert!(got.map.starts_with("map  m"));
    // more than ten seats are not sent
    let many = Lobby { rev: 1, seats: (0..12).map(|i| Seat { slot: i % 10, taken: false, name: String::new() }).collect(), map: String::new(), state: LobbyState::Waiting, extra: Vec::new() };
    assert_eq!(Lobby::open(secret, &nonce, &many.seal(secret, &nonce)).unwrap().seats.len(), 10);
    // a body tagged rightly but out of bounds is refused: a slot of 10, a taken flag of 2, a started match of no text or of a slot of 10
    let raw = |body: Vec<u8>| crate::packet::seal(&crate::mac::hello_key(secret), crate::packet::Type::Lobby, 0, 0, &body).unwrap();
    let mut good = nonce.to_vec();
    good.extend_from_slice(&5u32.to_le_bytes());
    good.push(0);
    good.extend_from_slice(&[1, 4, 1, 0, 0]);
    assert!(Lobby::open(secret, &nonce, &raw(good.clone())).is_some());
    for (at, v) in [(22, 10u8), (23, 2)] {
        let mut b = good.clone();
        b[at] = v;
        assert_eq!(Lobby::open(secret, &nonce, &raw(b)), None, "byte {at} = {v}");
    }
    for (len, slot) in [(0u16, 0u8), (100, 10), (5000, 0)] {
        let mut b = nonce.to_vec();
        b.extend_from_slice(&5u32.to_le_bytes());
        b.push(2);
        b.extend_from_slice(&[0; 32]);
        b.extend_from_slice(&len.to_le_bytes());
        b.push(slot);
        b.extend_from_slice(&[0, 0]);
        assert_eq!(Lobby::open(secret, &nonce, &raw(b)), None, "text of {len}, slot {slot}");
    }
    // random bodies tagged rightly, some starting with the guest's nonce: read without a failure
    let mut x: u64 = 0x9e3779b97f4a7c15;
    for i in 0..20_000 {
        let mut b = if i % 2 == 0 { nonce.to_vec() } else { Vec::new() };
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        for k in 0..(x % 120) {
            b.push((x >> (k % 56)) as u8);
        }
        let _ = Lobby::open(secret, &nonce, &raw(b));
    }
    // a lobby is no welcome and no hello, and the guest's note that it is here is its nonce alone
    let d = Lobby { rev: 1, seats: vec![], map: String::new(), state: LobbyState::Waiting, extra: Vec::new() }.seal(secret, &nonce);
    assert_eq!(Welcome::open(secret, &nonce, &d), None);
    assert_eq!(Hello::open(secret, &d), Err(None));
    assert_eq!(here(&nonce), nonce.to_vec());
}

#[test]
fn the_text_of_a_match_travels_in_parts() {
    use crate::join::{chunk, read_chunk, want_chunk, wanted_chunk, CHUNK};
    let text: Vec<u8> = (0..2500u32).map(|i| (i % 251) as u8).collect();
    let mut got = Vec::new();
    for i in 0..3u8 {
        assert_eq!(wanted_chunk(&want_chunk(i)), Some(i));
        let b = chunk(&text, i).unwrap();
        assert!(b.len() <= 1 + CHUNK);
        let (index, part) = read_chunk(&b).unwrap();
        assert_eq!(index, i);
        got.extend_from_slice(part);
    }
    assert_eq!(got, text);
    assert_eq!(chunk(&text, 3), None);
    assert_eq!(chunk(&[], 0), None);
    assert_eq!(read_chunk(&[]), None);
    assert_eq!(read_chunk(&[0]), None);
    assert_eq!(read_chunk(&vec![0; CHUNK + 2]), None);
    assert_eq!(wanted_chunk(&[]), None);
    assert_eq!(wanted_chunk(&[1, 2]), None);
}
