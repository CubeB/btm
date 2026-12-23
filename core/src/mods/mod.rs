//! Mods (`specs/mods.md`): the manifest, the local store, resolving a list of mods into the resolved mod set, its digest,
//! the mod region and the sync hash with mods. Everything here is behind the `mods` feature.
pub mod check;
pub mod gamedata;
pub mod handler_module;
pub mod hooks;
pub mod input;
pub mod json;
pub mod lua;
pub mod manifest;
pub mod region;
pub mod resolve;
pub mod session;
pub mod store;

#[cfg(test)]
mod check_test;
#[cfg(test)]
mod hooks_test;
#[cfg(test)]
mod lua_test;
#[cfg(test)]
pub(crate) mod machine_test;
#[cfg(test)]
mod raise_test;
#[cfg(test)]
mod resolve_test;

pub type Digest = [u8; 32];

/// The hook points of the `hooks` group, version 1.3 (`specs/hooks.md`, sections 3.5 and 4.9): name, id, the range of the
/// subject, and whether the subject has custom keys.
pub const HOOKS: [(&str, u32, u32, bool); 19] = [
    ("CanTarget", 1, 256, true),
    ("CobGetValue", 2, 65536, false),
    ("CobSetValue", 3, 65536, false),
    ("UnitCreated", 4, 65536, true),
    ("AllowReclaim", 5, 65536, true),
    ("CanFire", 6, 256, true),
    ("CanReachOutOfWater", 7, 256, true),
    ("ProjectileLeavesWater", 8, 256, true),
    ("VeterancyLevel", 9, 65536, true),
    ("DeathWeapon", 10, 65536, true),
    ("GameFrame", 11, 32, false),
    ("UnitFinished", 12, 65536, true),
    ("UnitDestroyed", 13, 65536, true),
    ("UnitTransfer", 14, 65536, true),
    ("UnitDamaged", 15, 65536, true),
    ("DamageAmount", 16, 65536, true),
    ("WeaponFired", 17, 256, true),
    ("WeaponSlotsForOrder", 18, 65536, true),
    ("ResourceIncome", 19, 32, false),
];

pub fn sha256(bytes: &[u8]) -> Digest {
    use sha2::Digest as _;
    sha2::Sha256::digest(bytes).into()
}

/// `H_sync`: BLAKE3 in its default hash mode, 32 bytes.
pub fn h_sync(bytes: &[u8]) -> Digest {
    *blake3::hash(bytes).as_bytes()
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The short form of a digest: its first 12 hexadecimal digits.
pub fn short(d: &Digest) -> String {
    hex(&d[..6])
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

/// 64 hexadecimal digits, either case, as a digest.
pub fn unhex32(s: &str) -> Option<Digest> {
    if s.len() != 64 {
        return None;
    }
    unhex(s)?.try_into().ok()
}

/// A name folded for the data namespace (section 4.4): `\\` becomes `/` and ASCII letters upper case.
pub fn fold(name: &[u8]) -> Vec<u8> {
    name.iter().map(|&b| if b == b'\\' { b'/' } else { b.to_ascii_uppercase() }).collect()
}

/// How a refusal names a mod (section 4.14): `<name> <version> (<short digest>)`, or the short digest alone.
pub fn label(digest: &Digest, who: Option<(&str, &str)>) -> String {
    match who {
        Some((n, v)) => format!("{n} {v} ({})", short(digest)),
        None => short(digest),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_functions_are_sha256_and_blake3() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&h_sync(b"")), "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
        assert_eq!(short(&sha256(b"")), "e3b0c44298fc");
    }
}
