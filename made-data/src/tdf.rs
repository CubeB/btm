//! TDF text: sections of keys and further sections.

use std::fmt::Display;

#[derive(Default)]
pub struct Tdf {
    text: String,
    depth: usize,
}

impl Tdf {
    pub fn section(&mut self, name: impl Display, body: impl FnOnce(&mut Tdf)) {
        let tabs = "\t".repeat(self.depth);
        self.text += &format!("{tabs}[{name}]\n{tabs}{{\n");
        self.depth += 1;
        body(self);
        self.depth -= 1;
        self.text += &format!("{tabs}}}\n");
    }

    pub fn key(&mut self, name: impl Display, value: impl Display) {
        self.text += &format!("{}{name}={value};\n", "\t".repeat(self.depth));
    }

    /// Keys written as `name=value` words.
    pub fn keys(&mut self, words: &str) {
        for w in words.split_whitespace() {
            let (name, value) = w.split_once('=').unwrap_or((w, "1"));
            self.key(name, value);
        }
    }

    pub fn bytes(self) -> Vec<u8> {
        self.text.into_bytes()
    }
}

/// The text of one file.
pub fn file(body: impl FnOnce(&mut Tdf)) -> Vec<u8> {
    let mut t = Tdf::default();
    body(&mut t);
    t.bytes()
}
