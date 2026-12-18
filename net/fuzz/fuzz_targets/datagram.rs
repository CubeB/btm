//! Whatever arrives on the socket is read by one of these. None may fail, whatever the bytes: a reader that panics is a way for a
//! stranger to end a match. The keys are fixed, so a datagram the fuzzer builds is almost never tagged rightly; the bodies' decoders
//! are therefore also given the bytes directly, as they would get them from a peer that has the secret.
#![no_main]
use btm_net::invite::Invite;
use btm_net::join::{Hello, Lobby, Welcome};
use btm_net::msg::{self, Bundles, Input, State, Verdict};
use btm_net::session::{Guest, Host};
use btm_net::{discover, mac, packet, stun};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let secret = b"0123456789";
    let key = mac::hello_key(secret);
    let _ = packet::peek(data);
    let _ = packet::open(&key, data);
    let _ = Hello::open(secret, data);
    let _ = Welcome::open(secret, &[7; 16], data);
    let _ = Lobby::open(secret, &[7; 16], data);
    let _ = Input::decode(data);
    let _ = Bundles::decode(data);
    let _ = State::decode(data);
    let _ = Verdict::decode(data);
    let _ = msg::decode_time(data);
    let _ = stun::response(&[1; 12], data);
    let _ = stun::txid_of(data);
    let _ = discover::read_query(data);
    let _ = discover::read_answer(data);
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = Invite::decode(text);
    }
    // a host and a guest of one link, given the bytes as a datagram from anywhere
    let (to_host, to_guest) = (mac::link_key(secret, &[1; 16], &[2; 16], &[3; 32], true), mac::link_key(secret, &[1; 16], &[2; 16], &[3; 32], false));
    let mut host: Host<u8> = Host::new(1, 2, 0);
    host.add_link(1, 99, 1, to_host, to_guest, 0);
    host.receive(&9, data, 5);
    let _ = host.poll(10);
    let mut guest: Guest<u8> = Guest::new(99, 0, to_guest, to_host, 1, 0);
    guest.receive(&9, data, 5);
    let _ = guest.poll(10, true);
    // and as the body of a packet that is tagged rightly, of each type: what a peer with the secret could send
    for ty in 1..=14u8 {
        let Some(ty) = packet::Type::from_u8(ty) else { continue };
        let body = &data[..data.len().min(packet::MAX_BODY)];
        if let Some(d) = packet::seal(&to_host, ty, 99, 1 + ty as u64, body) {
            host.receive(&1, &d, 20);
        }
        if let Some(d) = packet::seal(&to_guest, ty, 99, 1 + ty as u64, body) {
            guest.receive(&0, &d, 20);
        }
    }
    let _ = host.poll(200);
    let _ = host.close_tick();
    let _ = guest.take_bundle();
    let _ = guest.poll(200, false);
});
