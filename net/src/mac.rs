//! The keys of a session and the tag of a datagram (docs/multiplayer-implementation.md, section 6).
//!
//! The invite code holds a secret of 40 bits, which `stretch` makes the session's key material of. A guest's first packet is tagged with a key made of the secret alone. Every later packet of a link
//! is tagged with a key made of the secret, the nonce each end chose, an X25519 exchange between the two ends, and the direction, so
//! that a packet of one link or one direction is not a packet of another. Every member of a session has the secret, and the nonces
//! travel in the clear: the exchange is what keeps a member who sees another's join from making that link's keys. The tag is the first 8 bytes of a keyed BLAKE3 hash of the datagram before it. ("The secret" below is
//! what `stretch` gave.)

pub type Key = [u8; 32];

/// The rounds of `stretch`: fixed, the same on every machine; about 30 ms in a release build on an ordinary machine.
pub const STRETCH_ROUNDS: u32 = 400_000;

/// The session's key material made of the invite's secret (40 bits), deliberately slowly: `STRETCH_ROUNDS` rounds of keyed BLAKE3,
/// each over the secret and its number, from a key derived from the code's format and the secret. Done once a session by the host
/// and once a join by a guest. Someone who captured a session's packets and tries every secret pays this for each (2^40 of them),
/// and a stranger guessing online pays it for each hello. Every key of the session (`hello_key`, `link_key`) is made of what this
/// gives, never of the secret itself.
pub fn stretch(secret: &[u8], version: u8) -> Key {
    let mut seed = Vec::with_capacity(secret.len() + 2);
    seed.push(version);
    seed.push(secret.len() as u8);
    seed.extend_from_slice(secret);
    let mut k = blake3::derive_key("btm-net 2 stretch", &seed);
    let mut m = seed.clone();
    m.extend_from_slice(&[0; 4]);
    let n = m.len();
    for i in 0..STRETCH_ROUNDS {
        m[n - 4..].copy_from_slice(&i.to_le_bytes());
        k = *blake3::keyed_hash(&k, &m).as_bytes();
    }
    k
}

/// The bytes of a tag.
pub const TAG: usize = 8;

/// The key of a guest's `Hello`, which is sent before the two nonces are known to both ends.
pub fn hello_key(secret: &[u8]) -> Key {
    blake3::derive_key("btm-net 1 hello", secret)
}

/// The bytes of an X25519 key.
pub const DH: usize = 32;

/// The public key of an X25519 secret (32 random bytes, used for one link and dropped).
pub fn dh_public(secret: &[u8; DH]) -> [u8; DH] {
    x25519_dalek::x25519(*secret, x25519_dalek::X25519_BASEPOINT_BYTES)
}

/// What the two ends of a link share: X25519 of one end's secret and the other's public key. None when the other's key is a point
/// of small order, which makes the result all zeros, a value anyone could compute.
pub fn dh_shared(secret: &[u8; DH], theirs: &[u8; DH]) -> Option<[u8; DH]> {
    let s = x25519_dalek::x25519(*secret, *theirs);
    (s != [0; DH]).then_some(s)
}

/// The key of one direction of a link. `shared` is `dh_shared` of the link's exchange; `to_host` is the direction of the packets it
/// tags.
pub fn link_key(secret: &[u8], guest_nonce: &[u8; 16], host_nonce: &[u8; 16], shared: &[u8; DH], to_host: bool) -> Key {
    let mut m = Vec::with_capacity(secret.len() + 66);
    // the secret's length first, so that no two inputs of different shapes give the same bytes
    m.push(secret.len() as u8);
    m.extend_from_slice(secret);
    m.extend_from_slice(guest_nonce);
    m.extend_from_slice(host_nonce);
    m.extend_from_slice(shared);
    m.push(to_host as u8);
    blake3::derive_key("btm-net 2 link", &m)
}

pub fn tag(key: &Key, data: &[u8]) -> [u8; TAG] {
    let h = blake3::keyed_hash(key, data);
    let mut t = [0u8; TAG];
    t.copy_from_slice(&h.as_bytes()[..TAG]);
    t
}

/// Whether `given` is the tag of `data`, compared without stopping at the first byte that differs.
pub fn tag_ok(key: &Key, data: &[u8], given: &[u8]) -> bool {
    if given.len() != TAG {
        return false;
    }
    let want = tag(key, data);
    want.iter().zip(given).fold(0u8, |d, (a, b)| d | (a ^ b)) == 0
}

#[cfg(test)]
mod stretch_tests {
    use super::*;

    #[test]
    fn stretch_is_fixed_and_takes_its_time() {
        let a = stretch(&[1, 2, 3, 4, 5], 1);
        assert_eq!(a, stretch(&[1, 2, 3, 4, 5], 1));
        assert_ne!(a, stretch(&[1, 2, 3, 4, 6], 1));
        assert_ne!(a, stretch(&[1, 2, 3, 4, 5], 2));
        let t = std::time::Instant::now();
        let _ = stretch(&[9; 5], 1);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        println!("stretch: {ms:.1} ms");
        // in a release build: not instant, and not a wait a player notices
        if !cfg!(debug_assertions) {
            assert!(ms > 5.0 && ms < 500.0, "{ms} ms");
        }
    }
}
