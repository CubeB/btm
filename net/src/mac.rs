//! The keys of a session and the tag of a datagram (docs/multiplayer-plan.md, section 6).
//!
//! The invite code holds a secret. A guest's first packet is tagged with a key made of the secret alone. Every later packet of a link
//! is tagged with a key made of the secret, the nonce each end chose, and the direction, so that a packet of one link or one direction
//! is not a packet of another. The tag is the first 8 bytes of a keyed BLAKE3 hash of the datagram before it.

pub type Key = [u8; 32];

/// The bytes of a tag.
pub const TAG: usize = 8;

/// The key of a guest's `Hello`, which is sent before the two nonces are known to both ends.
pub fn hello_key(secret: &[u8]) -> Key {
    blake3::derive_key("btm-net 1 hello", secret)
}

/// The key of one direction of a link. `to_host` is the direction of the packets it tags.
pub fn link_key(secret: &[u8], guest_nonce: &[u8; 16], host_nonce: &[u8; 16], to_host: bool) -> Key {
    let mut m = Vec::with_capacity(secret.len() + 34);
    // the secret's length first, so that no two inputs of different shapes give the same bytes
    m.push(secret.len() as u8);
    m.extend_from_slice(secret);
    m.extend_from_slice(guest_nonce);
    m.extend_from_slice(host_nonce);
    m.push(to_host as u8);
    blake3::derive_key("btm-net 1 link", &m)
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
