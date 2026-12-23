//! The tables of section 4.6: virtual-key codes, character codes and the pointer in frame coordinates.

use std::sync::atomic::{AtomicBool, Ordering};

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

/// Whether a 640 by 480 frame is shown as large as fits the window, like a frame of another size, instead of at the whole
/// factor of section 4.4. Off unless the program that links the host turns it on (`set_fill`): the spec's rule is the default.
static FILL: AtomicBool = AtomicBool::new(false);

/// Show a 640 by 480 frame as large as fits the window (true), or at the whole factor of section 4.4 (false, the default).
pub fn set_fill(on: bool) {
    FILL.store(on, Ordering::Relaxed);
}

static SCALED: AtomicBool = AtomicBool::new(false);

/// The next frame size is a scaled one (`specs/client-lua.md`, section 4.14): it fills the window whatever it is, and the window
/// doesn't grow to it.
pub fn set_scaled(on: bool) {
    SCALED.store(on, Ordering::Relaxed);
}

pub fn scaled() -> bool {
    SCALED.load(Ordering::Relaxed)
}

/// Where a frame is shown in a window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fit {
    pub frame: (u32, u32),
    /// The size the frame is shown at, in physical pixels.
    pub shown: (u32, u32),
    pub offset: (u32, u32),
}

/// The scale factor of a frame in a window: the largest whole one that fits, and at least 1.
pub fn factor(frame: (u32, u32), window: (u32, u32)) -> u32 {
    (window.0 / frame.0).min(window.1 / frame.1).max(1)
}

impl Fit {
    /// The frame in the middle of the window: 640 by 480 at its whole factor (the spec's rule), another size as large as fits;
    /// 640 by 480 too when `set_fill` turned that on.
    pub fn new(frame: (u32, u32), window: (u32, u32)) -> Fit {
        Fit::with(frame, window, FILL.load(Ordering::Relaxed) || scaled())
    }

    /// As `new`, with `fill` in place of the setting of `set_fill`.
    pub fn with(frame: (u32, u32), window: (u32, u32), fill: bool) -> Fit {
        let f = factor(frame, window);
        let mut shown = (frame.0 * f, frame.1 * f);
        if fill || frame != (640, 480) {
            let (fw, fh, ww, wh) = (
                frame.0 as u64,
                frame.1 as u64,
                window.0 as u64,
                window.1 as u64,
            );
            shown = if ww * fh <= wh * fw {
                (window.0, (ww * fh / fw) as u32)
            } else {
                ((wh * fw / fh) as u32, window.1)
            };
            shown = (shown.0.max(1), shown.1.max(1));
        }
        Fit {
            frame,
            shown,
            offset: (
                window.0.saturating_sub(shown.0) / 2,
                window.1.saturating_sub(shown.1) / 2,
            ),
        }
    }

    /// Whether the frame is shown at one whole factor on both axes (each pixel a block of f by f).
    pub fn is_whole(&self) -> bool {
        let f = self.shown.0 / self.frame.0;
        f >= 1 && self.shown == (self.frame.0 * f, self.frame.1 * f)
    }

    /// The frame position of the pointer at `(px, py)` physical pixels of the window.
    pub fn pointer_to_frame(&self, px: f64, py: f64) -> (i32, i32) {
        let at = |p: f64, o: u32, frame: u32, shown: u32| {
            ((p - o as f64) * frame as f64 / shown as f64)
                .floor()
                .clamp(0.0, frame as f64 - 1.0) as i32
        };
        (
            at(px, self.offset.0, self.frame.0, self.shown.0),
            at(py, self.offset.1, self.frame.1, self.shown.1),
        )
    }

    /// The physical position of the centre of frame pixel `(x, y)`.
    pub fn frame_to_pointer(&self, x: i32, y: i32) -> (f64, f64) {
        let at = |v: i32, o: u32, frame: u32, shown: u32| {
            o as f64 + (v as f64 + 0.5) * shown as f64 / frame as f64
        };
        (
            at(x, self.offset.0, self.frame.0, self.shown.0),
            at(y, self.offset.1, self.frame.1, self.shown.1),
        )
    }

    /// The frame position a pointer move to `(x, y)` is reported at: the pointer cannot leave the frame.
    pub fn clamp_to_frame(&self, x: i32, y: i32) -> (i32, i32) {
        (
            x.clamp(0, self.frame.0 as i32 - 1),
            y.clamp(0, self.frame.1 as i32 - 1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: (u32, u32) = (640, 480);

    #[test]
    fn a_warp_outside_the_frame_is_matched_at_the_edge() {
        let f = Fit::new(SPEC, SPEC);
        assert_eq!(f.clamp_to_frame(-5, 9999), (0, 479));
        assert_eq!(f.clamp_to_frame(320, 240), (320, 240));
    }

    #[test]
    fn pointer_examples_of_the_spec() {
        let fit = |w, h| {
            let f = Fit::new(SPEC, (w, h));
            (f.shown.0 / 640, f.offset)
        };
        let at = |x, y, w, h| Fit::new(SPEC, (w, h)).pointer_to_frame(x, y);
        assert_eq!(fit(1500, 1000), (2, (110, 20)));
        assert_eq!(at(110.0, 20.0, 1500, 1000), (0, 0));
        assert_eq!(at(1389.9, 979.9, 1500, 1000), (639, 479));
        assert_eq!(at(1500.0, 1000.0, 1500, 1000), (639, 479));
        assert_eq!(at(50.0, 500.0, 1500, 1000), (0, 240));
        assert_eq!(fit(1919, 1079), (2, (319, 59)));
        assert_eq!(at(960.0, 540.0, 1919, 1079), (320, 240));
        assert_eq!(fit(640, 480), (1, (0, 0)));
        assert_eq!(fit(300, 200), (1, (0, 0)));
        assert_eq!(at(1000.0, 700.0, 1921, 1441), (333, 233));
        assert_eq!(at(500.0, 500.0, 1000, 1000), (320, 240));
    }

    #[test]
    fn a_larger_frame_fills_the_window_and_keeps_its_shape() {
        let full = Fit::new((1920, 1080), (1920, 1080));
        assert_eq!((full.shown, full.offset), ((1920, 1080), (0, 0)));
        assert_eq!(full.pointer_to_frame(1919.5, 1079.5), (1919, 1079));
        let double = Fit::new((1920, 1080), (3840, 2160));
        assert_eq!((double.shown, double.offset), ((3840, 2160), (0, 0)));
        let wide = Fit::new((1024, 768), (1920, 1080));
        assert_eq!((wide.shown, wide.offset), ((1440, 1080), (240, 0)));
        let small = Fit::new((1920, 1080), (960, 1000));
        assert_eq!((small.shown, small.offset), ((960, 540), (0, 230)));
        assert_eq!(small.pointer_to_frame(959.9, 769.9), (1919, 1079));
        let (px, py) = small.frame_to_pointer(1000, 500);
        assert_eq!(small.pointer_to_frame(px, py), (1000, 500));
    }

    #[test]
    fn a_filled_640_by_480_frame_is_as_large_as_fits() {
        let f = Fit::with(SPEC, (1920, 1080), true);
        assert_eq!((f.shown, f.offset), ((1440, 1080), (240, 0)));
        assert_eq!(f.pointer_to_frame(1679.9, 1079.9), (639, 479));
        let whole = Fit::with(SPEC, (1920, 1080), false);
        assert_eq!((whole.shown, whole.offset), ((1280, 960), (320, 60)));
        let exact = Fit::with(SPEC, (1280, 960), true);
        assert_eq!((exact.shown, exact.offset), ((1280, 960), (0, 0)));
        assert!(!f.is_whole() && whole.is_whole() && exact.is_whole());
        assert!(!Fit::new((2100, 900), (2520, 1080)).is_whole());
        assert!(Fit::new((1920, 1080), (3840, 2160)).is_whole());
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
