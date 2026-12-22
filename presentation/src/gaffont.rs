//! The widgets' GAF fonts (interface spec 4.3.2): `anims/hattfont12.gaf` (the large font) and `anims/hattfont11.gaf` (the small
//! font), each the file's first entry; the glyph of the character code `c` is frame `c`. Every frame's y offset is lowered by the
//! height of frame 73 (`I`) of the font; the x offsets are kept.

use crate::display;
use crate::formats::{Gaf, GafEntry};
use crate::mem::*;

#[derive(Clone, Copy)]
pub struct GFont {
    pub gaf: Gaf,
    pub entry: GafEntry,
    /// The height of frame 73.
    pub h73: i32,
    large: bool,
}

/// The font: the large one when `large`, else the small one. None when the file or its first entry is missing.
pub unsafe fn font(large: bool) -> Option<GFont> {
    let path: &[u8] = if large { b"anims/hattfont12.gaf" } else { b"anims/hattfont11.gaf" };
    let gaf = Gaf::open(path)?;
    let entry = gaf.entry_at(0)?;
    let h73 = entry.frame(&gaf, 73).map(|f| f.1).unwrap_or(0);
    Some(GFont { gaf, entry, h73, large })
}

impl GFont {
    /// LH, the line height: the height of frame 73 plus 2.
    pub fn lh(&self) -> i32 {
        self.h73 + 2
    }
    /// The width of glyph `c`; 0 when the frame is missing.
    pub unsafe fn glyph_width(&self, c: u8) -> i32 {
        match self.entry.frame(&self.gaf, c as usize) {
            Some(f) => f.0,
            None => 0,
        }
    }
    /// The width of a string: the sum of the glyph widths of its bytes, every byte counted (a byte without a frame counts 0).
    pub unsafe fn width(&self, text: &[u8]) -> i32 {
        let mut w = 0i32;
        for &c in text {
            w = w.wrapping_add(self.glyph_width(c));
        }
        w
    }
    /// The glyph's picture name, as the display list names it: `anims/<file>.gaf:<entry>:<frame>:<xo>,<yo>`.
    pub unsafe fn glyph_name(&self, c: u8) -> Option<Sb> {
        let f = self.entry.frame(&self.gaf, c as usize)?;
        let mut nb = Sb::new();
        nb.s(if self.large { b"anims/hattfont12.gaf:" } else { b"anims/hattfont11.gaf:" });
        nb.s(self.entry.name()).c(b':').i(c as i32).c(b':').i(f.2).c(b',').i(f.3 - self.h73);
        Some(nb)
    }
    /// Draws a string at (x, y) (4.3.2, "Drawing a string") with the width limit `limit` (None for none) and the light row `row` (0
    /// for none: `Sprite`, else `SpriteLit`). Returns the x after the last glyph.
    pub unsafe fn draw(&self, x0: i32, y: i32, text: &[u8], limit: Option<i32>, row: i32) -> i32 {
        let mut x = x0;
        let mut m = limit.unwrap_or(i32::MAX);
        for &c in text {
            if c < 32 {
                continue;
            }
            let f = match self.entry.frame(&self.gaf, c as usize) {
                Some(f) => f,
                None => continue,
            };
            if limit.is_some() && f.0 > m {
                break;
            }
            if c != 32 {
                if let Some(nb) = self.glyph_name(c) {
                    if row != 0 {
                        display::SpriteLit(nb.ptr(), x, y, row);
                    } else {
                        display::Sprite(nb.ptr(), x, y);
                    }
                }
            }
            if limit.is_some() {
                m -= f.0;
                if m < 0 {
                    break;
                }
            }
            x += f.0;
        }
        x
    }
}
