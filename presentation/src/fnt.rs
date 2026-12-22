//! The `.fnt` files (frontend spec 4.A.5.4, "The FNT files"): the line height and the glyph widths of the fonts of `text` items.
//! Layout: byte 0 the line height, byte 3 the first code `first`, from byte 4 a table of 16-bit offsets (from the start of the
//! file) for the codes `first` to 255, 0 for no glyph; at a glyph's offset one byte, its width.

use crate::fs;
use crate::mem::*;

#[derive(Clone, Copy)]
pub struct Fnt {
    data: &'static [u8],
    /// The line height of the font (byte 0).
    pub height: i32,
}

/// The font `fonts/<name>.fnt`, read once for the match; None when the file is missing or too short to have a header.
#[inline(never)]
pub unsafe fn open(name: &[u8]) -> Option<Fnt> {
    let mut p = Sb::new();
    p.s(b"fonts/").lower(name).s(b".fnt");
    let data = fs::cached(p.bytes())?;
    if data.len() < 4 {
        return None;
    }
    Some(Fnt { data, height: data[0] as i32 })
}

impl Fnt {
    /// The width of the glyph of code `c`: 0 below the first code, without a glyph or when the file is cut short.
    pub fn glyph(&self, c: u8) -> i32 {
        let first = self.data[3] as usize;
        let c = c as usize;
        if c < first {
            return 0;
        }
        let at = 4 + 2 * (c - first);
        let off = match (self.data.get(at), self.data.get(at + 1)) {
            (Some(&lo), Some(&hi)) => lo as usize | (hi as usize) << 8,
            _ => return 0,
        };
        if off == 0 {
            return 0;
        }
        self.data.get(off).map_or(0, |&w| w as i32)
    }

    /// The width of a string: the glyph widths of its bytes up to its end or its first line feed.
    pub fn width(&self, text: &[u8]) -> i32 {
        let mut w = 0i32;
        for &c in text {
            if c == 10 {
                break;
            }
            w = w.wrapping_add(self.glyph(c));
        }
        w
    }
}
