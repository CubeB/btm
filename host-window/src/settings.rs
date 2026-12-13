//! `host_setting_get` and `host_setting_set`: settings that live in memory for the life of the program.

use std::collections::HashMap;

pub const TYPE_INT: i32 = 1;
pub const TYPE_STRING: i32 = 2;
pub const TYPE_BLOB: i32 = 3;

type Key = (i32, String, Option<String>, i32);

#[derive(Default)]
pub struct Settings {
    values: HashMap<Key, Vec<u8>>,
}

/// What a get did.
#[derive(Debug, PartialEq, Eq)]
pub enum Got {
    /// Not found (or of another type): the call returns 0 and writes nothing.
    Missing,
    /// Found and it fits: the bytes, to be copied, and their length.
    Value(Vec<u8>),
    /// Found and it does not fit the capacity: the call returns 0 and stores this length.
    TooBig(usize),
}

impl Settings {
    fn key(scope: i32, section: &str, name: Option<&str>, kind: i32) -> Key {
        (
            scope,
            section.to_string(),
            name.map(|s| s.to_string()),
            kind,
        )
    }

    /// Store a value. A string is kept with its terminator.
    pub fn set(&mut self, scope: i32, section: &str, name: Option<&str>, kind: i32, bytes: &[u8]) {
        let mut v = bytes.to_vec();
        if kind == TYPE_STRING {
            v.push(0);
        }
        self.values.insert(Self::key(scope, section, name, kind), v);
    }

    /// Read a value for a buffer of `capacity` bytes (`None` for an integer, which is 4 bytes whatever the capacity).
    pub fn get(
        &self,
        scope: i32,
        section: &str,
        name: Option<&str>,
        kind: i32,
        capacity: usize,
    ) -> Got {
        match self.values.get(&Self::key(scope, section, name, kind)) {
            None => Got::Missing,
            Some(v) if kind == TYPE_INT => Got::Value(v.clone()),
            Some(v) if v.len() <= capacity => Got::Value(v.clone()),
            Some(v) => Got::TooBig(v.len()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_keep_their_terminator() {
        let mut s = Settings::default();
        s.set(0, "sec", Some("n"), TYPE_STRING, b"abc");
        assert_eq!(
            s.get(0, "sec", Some("n"), TYPE_STRING, 4),
            Got::Value(b"abc\0".to_vec())
        );
        assert_eq!(s.get(0, "sec", Some("n"), TYPE_STRING, 3), Got::TooBig(4));
        assert_eq!(s.get(0, "sec", Some("n"), TYPE_BLOB, 8), Got::Missing);
        assert_eq!(s.get(1, "sec", Some("n"), TYPE_STRING, 8), Got::Missing);
        assert_eq!(s.get(0, "sec", None, TYPE_STRING, 8), Got::Missing);
    }

    #[test]
    fn integers_are_four_bytes() {
        let mut s = Settings::default();
        s.set(0, "a", Some("b"), TYPE_INT, &7i32.to_le_bytes());
        assert_eq!(
            s.get(0, "a", Some("b"), TYPE_INT, 0),
            Got::Value(vec![7, 0, 0, 0])
        );
    }
}
