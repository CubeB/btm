//! The join's packets.
use crate::join::{clean_name, link_keys, Hello, Refusal, Welcome};

#[test]
fn a_hello_and_a_welcome_need_the_secret_and_answer_each_other() {
    let secret = b"a secret..";
    let hello = Hello { nonce: [7; 16], slot: 1, config: [9; 32], build: [4; 32], data: [5; 32], name: "Guest".to_string() };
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

    let joined = Welcome::Joined { nonce: [8; 16], link: 0xfeed, slot: 1, config: [3; 32], text_len: 2500, first_tick: 1, delay: 2, hash_every: 30 };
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
    let (a, b) = link_keys(secret, &[7; 16], &[8; 16]);
    assert_ne!(a, b);
    assert_eq!((a, b), link_keys(secret, &[7; 16], &[8; 16]));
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
