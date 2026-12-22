//! The host's own font for `host_frame_text`: 8 by 8, one byte a row, the lowest bit the leftmost pixel.

pub fn glyph(c: u8) -> [u8; 8] {
    if c < 128 {
        font8x8::legacy::BASIC_LEGACY[c as usize]
    } else {
        font8x8::legacy::NOTHING_TO_DISPLAY
    }
}
