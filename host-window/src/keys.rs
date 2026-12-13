//! The tables of section 4.6: virtual-key codes, character codes and the pointer in frame coordinates.

use winit::keyboard::KeyCode;

/// The virtual-key code of a key by its position (the table of section 4.6), or `None` for a key the table lacks.
pub fn vk_by_position(code: KeyCode) -> Option<u32> {
    use KeyCode::*;
    Some(match code {
        Backspace => 8,
        Tab => 9,
        Enter | NumpadEnter => 13,
        ShiftLeft | ShiftRight => 16,
        ControlLeft | ControlRight => 17,
        AltLeft | AltRight => 18,
        Pause => 19,
        CapsLock => 20,
        Escape => 27,
        Space => 32,
        PageUp => 33,
        PageDown => 34,
        End => 35,
        Home => 36,
        ArrowLeft => 37,
        ArrowUp => 38,
        ArrowRight => 39,
        ArrowDown => 40,
        PrintScreen => 44,
        Insert => 45,
        Delete => 46,
        Numpad0 => 96,
        Numpad1 => 97,
        Numpad2 => 98,
        Numpad3 => 99,
        Numpad4 => 100,
        Numpad5 => 101,
        Numpad6 => 102,
        Numpad7 => 103,
        Numpad8 => 104,
        Numpad9 => 105,
        NumpadMultiply => 106,
        NumpadAdd => 107,
        NumpadSubtract => 109,
        NumpadDecimal => 110,
        NumpadDivide => 111,
        F1 => 112,
        F2 => 113,
        F3 => 114,
        F4 => 115,
        F5 => 116,
        F6 => 117,
        F7 => 118,
        F8 => 119,
        F9 => 120,
        F10 => 121,
        F11 => 122,
        F12 => 123,
        F13 => 124,
        F14 => 125,
        F15 => 126,
        F16 => 127,
        F17 => 128,
        F18 => 129,
        F19 => 130,
        F20 => 131,
        F21 => 132,
        F22 => 133,
        F23 => 134,
        F24 => 135,
        NumLock => 144,
        ScrollLock => 145,
        Semicolon => 186,
        Equal => 187,
        Comma => 188,
        Minus => 189,
        Period => 190,
        Slash => 191,
        Backquote => 192,
        BracketLeft => 219,
        Backslash => 220,
        BracketRight => 221,
        Quote => 222,
        _ => return None,
    })
}

fn is_numpad(code: KeyCode) -> bool {
    use KeyCode::*;
    matches!(
        code,
        Numpad0
            | Numpad1
            | Numpad2
            | Numpad3
            | Numpad4
            | Numpad5
            | Numpad6
            | Numpad7
            | Numpad8
            | Numpad9
            | NumpadAdd
            | NumpadSubtract
            | NumpadMultiply
            | NumpadDivide
            | NumpadDecimal
            | NumpadEnter
            | NumpadComma
            | NumpadEqual
    )
}

/// The virtual-key code of a key: the code of its layout character when that (with no modifier) is a letter or a digit
/// and the key is not on the numpad, else the table's code by position.
pub fn virtual_key(code: Option<KeyCode>, base_char: Option<char>) -> Option<u32> {
    let numpad = code.map(is_numpad).unwrap_or(false);
    if !numpad {
        if let Some(c) = base_char {
            if c.is_ascii_alphabetic() {
                return Some(c.to_ascii_uppercase() as u32);
            }
            if c.is_ascii_digit() {
                return Some(c as u32);
            }
        }
    }
    code.and_then(vk_by_position)
}

/// The single-byte code of a character (Windows 1252 above 0x7F), or `None` when it has none.
pub fn char_code(c: char) -> Option<u8> {
    let u = c as u32;
    match u {
        0x01..=0x7E => Some(u as u8),
        0xA0..=0xFF => Some(u as u8),
        0x20AC => Some(0x80),
        0x201A => Some(0x82),
        0x0192 => Some(0x83),
        0x201E => Some(0x84),
        0x2026 => Some(0x85),
        0x2020 => Some(0x86),
        0x2021 => Some(0x87),
        0x02C6 => Some(0x88),
        0x2030 => Some(0x89),
        0x0160 => Some(0x8A),
        0x2039 => Some(0x8B),
        0x0152 => Some(0x8C),
        0x017D => Some(0x8E),
        0x2018 => Some(0x91),
        0x2019 => Some(0x92),
        0x201C => Some(0x93),
        0x201D => Some(0x94),
        0x2022 => Some(0x95),
        0x2013 => Some(0x96),
        0x2014 => Some(0x97),
        0x02DC => Some(0x98),
        0x2122 => Some(0x99),
        0x0161 => Some(0x9A),
        0x203A => Some(0x9B),
        0x0153 => Some(0x9C),
        0x017E => Some(0x9E),
        0x0178 => Some(0x9F),
        _ => None,
    }
}

/// The `CHAR` codes a key press makes from the text the window system reports for it.
///
/// `alt` is an Alt key held that does not compose the text (an Alt Gr that does is not `alt`); `ctrl` is a Ctrl key held.
pub fn press_chars(text: Option<&str>, vk: Option<u32>, ctrl: bool, alt: bool) -> Vec<u8> {
    if alt {
        return Vec::new();
    }
    if ctrl {
        if let Some(v) = vk {
            if (65..=90).contains(&v) {
                return vec![(v & 0x1F) as u8];
            }
        }
    }
    let mut out = Vec::new();
    for c in text.unwrap_or("").chars() {
        let Some(code) = char_code(c) else { continue };
        if (code < 32 || ctrl) && !matches!(code, 8 | 9 | 13 | 27) {
            continue;
        }
        out.push(code);
    }
    out
}

/// The scale factor of a window of inner size `w` by `h`: `max(1, min(w div 640, h div 480))`.
pub fn factor(w: u32, h: u32) -> u32 {
    (w / 640).min(h / 480).max(1)
}

/// The offset of the picture in a window of inner size `w` by `h`.
pub fn offset(w: u32, h: u32) -> (u32, u32) {
    let f = factor(w, h);
    (
        (w.saturating_sub(640 * f)) / 2,
        (h.saturating_sub(480 * f)) / 2,
    )
}

/// The frame position of the pointer at `(px, py)` physical pixels of a window of inner size `w` by `h`.
pub fn pointer_to_frame(px: f64, py: f64, w: u32, h: u32) -> (i32, i32) {
    let f = factor(w, h) as f64;
    let (ox, oy) = offset(w, h);
    let x = ((px - ox as f64) / f).floor().clamp(0.0, 639.0);
    let y = ((py - oy as f64) / f).floor().clamp(0.0, 479.0);
    (x as i32, y as i32)
}

/// The frame position a pointer move to `(x, y)` is reported at: the pointer cannot leave the frame.
pub fn clamp_to_frame(x: i32, y: i32) -> (i32, i32) {
    (x.clamp(0, 639), y.clamp(0, 479))
}

/// The physical position of the centre of frame pixel `(x, y)`.
pub fn frame_to_pointer(x: i32, y: i32, w: u32, h: u32) -> (f64, f64) {
    let f = factor(w, h) as f64;
    let (ox, oy) = offset(w, h);
    (
        ox as f64 + f * (x as f64 + 0.5),
        oy as f64 + f * (y as f64 + 0.5),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_warp_outside_the_frame_is_matched_at_the_edge() {
        assert_eq!(clamp_to_frame(-5, 9999), (0, 479));
        assert_eq!(clamp_to_frame(320, 240), (320, 240));
    }

    #[test]
    fn pointer_examples_of_the_spec() {
        assert_eq!((factor(1500, 1000), offset(1500, 1000)), (2, (110, 20)));
        assert_eq!(pointer_to_frame(110.0, 20.0, 1500, 1000), (0, 0));
        assert_eq!(pointer_to_frame(1389.9, 979.9, 1500, 1000), (639, 479));
        assert_eq!(pointer_to_frame(1500.0, 1000.0, 1500, 1000), (639, 479));
        assert_eq!(pointer_to_frame(50.0, 500.0, 1500, 1000), (0, 240));
        assert_eq!((factor(1919, 1079), offset(1919, 1079)), (2, (319, 59)));
        assert_eq!(pointer_to_frame(960.0, 540.0, 1919, 1079), (320, 240));
        assert_eq!((factor(640, 480), offset(640, 480)), (1, (0, 0)));
        assert_eq!((factor(300, 200), offset(300, 200)), (1, (0, 0)));
        assert_eq!(pointer_to_frame(1000.0, 700.0, 1921, 1441), (333, 233));
        assert_eq!(pointer_to_frame(500.0, 500.0, 1000, 1000), (320, 240));
    }

    #[test]
    fn characters() {
        assert_eq!(char_code('é'), Some(0xE9));
        assert_eq!(char_code('€'), Some(0x80));
        assert_eq!(char_code('\u{7f}'), None);
        assert_eq!(char_code('\u{85}'), None);
        assert_eq!(char_code('\u{0}'), None);
        assert_eq!(press_chars(Some("a"), Some(65), false, false), vec![b'a']);
        assert_eq!(press_chars(Some("\u{1}"), Some(65), true, false), vec![1]);
        assert_eq!(
            press_chars(Some("a"), Some(65), false, true),
            Vec::<u8>::new()
        );
        assert_eq!(
            press_chars(Some("\u{1}"), Some(65), false, false),
            Vec::<u8>::new()
        );
        assert_eq!(press_chars(Some("\r"), Some(13), true, false), vec![13]);
        assert_eq!(
            press_chars(Some("5"), Some(53), true, false),
            Vec::<u8>::new()
        );
    }

    #[test]
    fn codes() {
        assert_eq!(virtual_key(Some(KeyCode::KeyA), Some('a')), Some(65));
        assert_eq!(virtual_key(Some(KeyCode::Digit1), Some('1')), Some(49));
        assert_eq!(virtual_key(Some(KeyCode::Digit1), Some('&')), None);
        assert_eq!(virtual_key(Some(KeyCode::Numpad1), Some('1')), Some(97));
        assert_eq!(
            virtual_key(Some(KeyCode::BracketLeft), Some('[')),
            Some(219)
        );
        assert_eq!(virtual_key(Some(KeyCode::F10), None), Some(121));
        assert_eq!(virtual_key(Some(KeyCode::IntlBackslash), Some('<')), None);
    }
}
