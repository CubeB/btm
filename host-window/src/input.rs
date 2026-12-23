//! The event queue and the held state of the keys and the buttons (sections 4.5 and 4.6).
//!
//! Everything here is plain data driven by calls, so it needs neither a window nor a thread; the window code feeds it.

use std::collections::{HashMap, VecDeque};

use winit::keyboard::KeyCode;

pub const EVENT_DESTROY: u32 = 0x002;
pub const EVENT_FOCUS: u32 = 0x006;
pub const EVENT_CLOSE: u32 = 0x010;
pub const EVENT_KEY_DOWN: u32 = 0x100;
pub const EVENT_KEY_UP: u32 = 0x101;
pub const EVENT_CHAR: u32 = 0x102;
pub const EVENT_SYS_KEY_DOWN: u32 = 0x104;
pub const EVENT_SYS_KEY_UP: u32 = 0x105;
pub const EVENT_MOUSE_MOVE: u32 = 0x200;
pub const EVENT_LBUTTON_DOWN: u32 = 0x201;
pub const EVENT_LBUTTON_UP: u32 = 0x202;
pub const EVENT_RBUTTON_DOWN: u32 = 0x204;
pub const EVENT_RBUTTON_UP: u32 = 0x205;
pub const EVENT_MBUTTON_DOWN: u32 = 0x207;
pub const EVENT_MBUTTON_UP: u32 = 0x208;
/// `a` holds the wheel's whole steps, an i32: positive away from the player.
pub const EVENT_WHEEL: u32 = 0x20a;
pub const EVENT_MEDIA_NOTIFY: u32 = 0x3b9;

pub const BUTTON_LEFT: u32 = 0x01;
pub const BUTTON_RIGHT: u32 = 0x02;
pub const BUTTON_SHIFT: u32 = 0x04;
pub const BUTTON_CONTROL: u32 = 0x08;
pub const BUTTON_MIDDLE: u32 = 0x10;

/// The queue holds at least this many events.
const QUEUE_DEPTH: usize = 1024;

/// `struct host_event` of `interfaces/host.h`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostEvent {
    pub kind: u32,
    pub a: u32,
    pub b: u32,
    pub x: i32,
    pub y: i32,
    pub buttons: u32,
    pub time_ms: u32,
}

impl HostEvent {
    pub fn simple(kind: u32, a: u32, time_ms: u32) -> HostEvent {
        HostEvent {
            kind,
            a,
            time_ms,
            ..HostEvent::default()
        }
    }
}

/// An event that is never dropped at a full queue.
fn is_kept(kind: u32) -> bool {
    matches!(
        kind,
        EVENT_CLOSE | EVENT_DESTROY | EVENT_FOCUS | EVENT_MEDIA_NOTIFY
    )
}

/// The vk codes `host_key_state` answers for.
const POLLED: [u32; 8] = [16, 17, 18, 32, 37, 38, 39, 40];

pub struct Input {
    queue: VecDeque<HostEvent>,
    /// The keys held, by position, each with its virtual-key code when it has one.
    held: HashMap<KeyCode, Option<u32>>,
    /// For each polled vk, whether it was pressed since the last `host_key_state` of it.
    pressed: [bool; 256],
    buttons: u32,
    pos: (i32, i32),
    /// The part of a wheel step turned so far.
    wheel: f64,
    scripts: bool,
    focus: bool,
    /// An Alt Gr is held (the right Alt key where the layout names it so).
    altgr: bool,
}

impl Default for Input {
    fn default() -> Input {
        Input::new()
    }
}

impl Input {
    pub fn new() -> Input {
        Input {
            queue: VecDeque::new(),
            held: HashMap::new(),
            pressed: [false; 256],
            buttons: 0,
            pos: (320, 240),
            focus: false,
            altgr: false,
            wheel: 0.0,
            scripts: false,
        }
    }

    /// Whether client scripts run, which take the wheel and the middle button; the game itself gets no event of theirs.
    pub fn set_scripts(&mut self, on: bool) {
        self.scripts = on;
    }

    pub fn scripts(&self) -> bool {
        self.scripts
    }

    /// Queue an event: dropped at a full queue unless it is a kept kind. A move that follows a move replaces it.
    pub fn push(&mut self, ev: HostEvent) {
        if ev.kind == EVENT_MOUSE_MOVE {
            if let Some(last) = self.queue.back_mut() {
                if last.kind == EVENT_MOUSE_MOVE {
                    *last = ev;
                    return;
                }
            }
        }
        if self.queue.len() >= QUEUE_DEPTH && !is_kept(ev.kind) {
            return;
        }
        self.queue.push_back(ev);
    }

    pub fn pop(&mut self) -> Option<HostEvent> {
        self.queue.pop_front()
    }

    pub fn queued(&self) -> usize {
        self.queue.len()
    }

    fn mods(&self) -> u32 {
        let mut b = 0;
        if self.is_held(|v| v == 16) {
            b |= BUTTON_SHIFT;
        }
        if self.is_held(|v| v == 17) {
            b |= BUTTON_CONTROL;
        }
        b
    }

    fn is_held(&self, f: impl Fn(u32) -> bool) -> bool {
        self.held.values().any(|v| v.map(&f).unwrap_or(false))
    }

    /// The `buttons` field of a mouse event: the mouse buttons and the modifiers as held.
    pub fn buttons(&self) -> u32 {
        self.buttons | self.mods()
    }

    /// An Alt key is held (Alt Gr excepted, for the rule of characters).
    fn alt_held(&self) -> bool {
        self.is_held(|v| v == 18)
    }

    pub fn position(&self) -> (i32, i32) {
        self.pos
    }

    /// The pointer's position changes with no event (`host_cursor_set`).
    pub fn set_position(&mut self, x: i32, y: i32) {
        self.pos = (x, y);
    }

    pub fn focus(&self) -> bool {
        self.focus
    }

    /// The window's focus changes. A change queues `FOCUS`; losing the focus releases every key and button silently.
    pub fn set_focus(&mut self, gained: bool, now: u32) {
        if self.focus == gained {
            return;
        }
        self.focus = gained;
        if !gained {
            self.held.clear();
            self.buttons = 0;
            self.altgr = false;
            self.pressed = [false; 256];
        }
        self.push(HostEvent::simple(EVENT_FOCUS, gained as u32, now));
    }

    /// The window is gone: no focus, no key and no button held, with no event for it.
    pub fn window_closed(&mut self) {
        self.focus = false;
        self.held.clear();
        self.buttons = 0;
        self.altgr = false;
        self.pressed = [false; 256];
    }

    /// The pointer moved to frame position `(x, y)`.
    pub fn mouse_move(&mut self, x: i32, y: i32, now: u32) {
        self.pos = (x, y);
        let b = self.buttons();
        self.push(HostEvent {
            kind: EVENT_MOUSE_MOVE,
            x,
            y,
            buttons: b,
            time_ms: now,
            ..HostEvent::default()
        });
    }

    /// The wheel turned by `steps`, whose fractions add up to whole ones.
    pub fn wheel(&mut self, steps: f64, now: u32) {
        if !self.scripts {
            return;
        }
        self.wheel += steps;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        if whole != 0.0 {
            let (x, y) = self.pos;
            let buttons = self.buttons();
            self.push(HostEvent { kind: EVENT_WHEEL, a: whole as i32 as u32, x, y, buttons, time_ms: now, ..HostEvent::default() });
        }
    }

    /// A mouse button changed. Left and right queue an event with the state after it; the middle one only keeps its bit, but for
    /// client scripts.
    pub fn mouse_button(&mut self, button: MouseKey, down: bool, now: u32) {
        let bit = match button {
            MouseKey::Left => BUTTON_LEFT,
            MouseKey::Right => BUTTON_RIGHT,
            MouseKey::Middle => BUTTON_MIDDLE,
        };
        if down {
            self.buttons |= bit;
        } else {
            self.buttons &= !bit;
        }
        let kind = match (button, down) {
            (MouseKey::Left, true) => EVENT_LBUTTON_DOWN,
            (MouseKey::Left, false) => EVENT_LBUTTON_UP,
            (MouseKey::Right, true) => EVENT_RBUTTON_DOWN,
            (MouseKey::Right, false) => EVENT_RBUTTON_UP,
            (MouseKey::Middle, _) if !self.scripts => return,
            (MouseKey::Middle, true) => EVENT_MBUTTON_DOWN,
            (MouseKey::Middle, false) => EVENT_MBUTTON_UP,
        };
        let (x, y) = self.pos;
        let b = self.buttons();
        self.push(HostEvent {
            kind,
            x,
            y,
            buttons: b,
            time_ms: now,
            ..HostEvent::default()
        });
    }

    /// A key changed. `code` is its position, `vk` its virtual-key code (when it has one), `text` the text the press makes,
    /// `altgr` that this key is an Alt Gr (its logical key says so).
    pub fn key(
        &mut self,
        code: Option<KeyCode>,
        vk: Option<u32>,
        down: bool,
        text: Option<&str>,
        altgr: bool,
        now: u32,
    ) {
        let alt_before = self.alt_held();
        if let Some(c) = code {
            if down {
                self.held.insert(c, vk);
                if altgr {
                    self.altgr = true;
                }
            } else {
                self.held.remove(&c);
                if altgr {
                    self.altgr = false;
                }
            }
        }
        if let Some(v) = vk {
            if down && (v as usize) < 256 {
                self.pressed[v as usize] = true;
            }
        }
        if let Some(v) = vk {
            let sys = if down {
                self.alt_held() || alt_before || v == 18 || v == 121
            } else {
                alt_before || v == 121
            };
            let kind = match (down, sys) {
                (true, false) => EVENT_KEY_DOWN,
                (true, true) => EVENT_SYS_KEY_DOWN,
                (false, false) => EVENT_KEY_UP,
                (false, true) => EVENT_SYS_KEY_UP,
            };
            self.push(HostEvent::simple(kind, v, now));
        }
        if down {
            // An Alt key blocks the text, unless it is an Alt Gr that composed it.
            let alt_blocks = self.alt_held() && !(self.altgr && text.is_some());
            let ctrl = self.is_held(|c| c == 17);
            for c in crate::keys::press_chars(text, vk, ctrl, alt_blocks) {
                self.push(HostEvent::simple(EVENT_CHAR, c as u32, now));
            }
        }
    }

    /// `host_key_state`.
    pub fn key_state(&mut self, vk: i32) -> i32 {
        if vk < 0 || !POLLED.contains(&(vk as u32)) {
            return 0;
        }
        let v = vk as u32;
        let mut r = 0;
        if self.is_held(|k| k == v) {
            r |= 0x8000;
        }
        if std::mem::replace(&mut self.pressed[v as usize], false) {
            r |= 1;
        }
        r
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKey {
    Left,
    Right,
    Middle,
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_default_input_answers_key_state() {
        assert_eq!(super::Input::default().key_state(16), 0);
    }

    use super::*;

    #[test]
    fn focus_loss_and_close_clear_the_pressed_flags() {
        for close in [false, true] {
            let mut i = Input::new();
            i.set_focus(true, 0);
            i.key(Some(KeyCode::ShiftLeft), Some(16), true, None, false, 1);
            if close {
                i.window_closed();
            } else {
                i.set_focus(false, 2);
            }
            assert_eq!(i.key_state(16), 0);
        }
    }

    fn kinds(i: &mut Input) -> Vec<(u32, u32)> {
        let mut v = Vec::new();
        while let Some(e) = i.pop() {
            v.push((e.kind, e.a));
        }
        v
    }

    #[test]
    fn a_closed_window_forgets_the_focus_and_the_held_keys() {
        let mut i = Input::new();
        i.set_focus(true, 0);
        i.mouse_button(MouseKey::Left, true, 1);
        i.window_closed();
        assert!(!i.focus());
        assert_eq!(i.buttons() & BUTTON_LEFT, 0);
        kinds(&mut i);
        // The next window's focus is news again.
        i.set_focus(true, 2);
        assert_eq!(kinds(&mut i), vec![(EVENT_FOCUS, 1)]);
    }

    #[test]
    fn alt_makes_sys_events_and_no_chars() {
        let mut i = Input::new();
        i.key(Some(KeyCode::AltLeft), Some(18), true, None, false, 0);
        i.key(Some(KeyCode::Digit1), Some(49), true, Some("1"), false, 0);
        i.key(Some(KeyCode::Digit1), Some(49), false, None, false, 0);
        i.key(Some(KeyCode::AltLeft), Some(18), false, None, false, 0);
        assert_eq!(
            kinds(&mut i),
            vec![
                (EVENT_SYS_KEY_DOWN, 18),
                (EVENT_SYS_KEY_DOWN, 49),
                (EVENT_SYS_KEY_UP, 49),
                (EVENT_SYS_KEY_UP, 18)
            ]
        );
    }

    #[test]
    fn f10_is_a_system_key_and_a_character_follows_a_plain_key() {
        let mut i = Input::new();
        i.key(Some(KeyCode::F10), Some(121), true, None, false, 0);
        i.key(Some(KeyCode::F10), Some(121), false, None, false, 0);
        i.key(Some(KeyCode::KeyA), Some(65), true, Some("a"), false, 0);
        assert_eq!(
            kinds(&mut i),
            vec![
                (EVENT_SYS_KEY_DOWN, 121),
                (EVENT_SYS_KEY_UP, 121),
                (EVENT_KEY_DOWN, 65),
                (EVENT_CHAR, 97)
            ]
        );
    }

    #[test]
    fn buttons_carry_the_state_after_the_event() {
        let mut i = Input::new();
        i.key(Some(KeyCode::ShiftLeft), Some(16), true, None, false, 0);
        i.mouse_move(5, 6, 1);
        i.mouse_button(MouseKey::Left, true, 2);
        i.mouse_button(MouseKey::Middle, true, 3);
        i.mouse_button(MouseKey::Left, false, 4);
        let _ = i.pop();
        let _ = i.pop();
        let d = i.pop().unwrap();
        assert_eq!(
            (d.kind, d.x, d.y, d.buttons),
            (EVENT_LBUTTON_DOWN, 5, 6, BUTTON_LEFT | BUTTON_SHIFT)
        );        let u = i.pop().unwrap();
        assert_eq!(
            (u.kind, u.buttons),
            (EVENT_LBUTTON_UP, BUTTON_MIDDLE | BUTTON_SHIFT)
        );
        assert!(i.pop().is_none());
    }

    #[test]
    fn scripts_get_the_middle_button_and_whole_wheel_steps() {
        let mut i = Input::new();
        i.wheel(1.0, 0);
        assert!(i.pop().is_none());
        i.set_scripts(true);
        i.mouse_button(MouseKey::Middle, true, 0);
        i.mouse_button(MouseKey::Middle, false, 0);
        assert_eq!([i.pop(), i.pop()].map(|e| e.map(|e| e.kind)), [Some(EVENT_MBUTTON_DOWN), Some(EVENT_MBUTTON_UP)]);
        for steps in [0.5, 0.5, -2.25, -0.75] {
            i.wheel(steps, 0);
        }
        let got = [i.pop(), i.pop(), i.pop(), i.pop()].map(|e| e.map(|e| (e.kind, e.a as i32)));
        assert_eq!(got, [Some((EVENT_WHEEL, 1)), Some((EVENT_WHEEL, -2)), Some((EVENT_WHEEL, -1)), None]);
    }

    #[test]
    fn focus_loss_releases_everything_silently() {
        let mut i = Input::new();
        i.set_focus(true, 0);
        i.key(Some(KeyCode::ControlLeft), Some(17), true, None, false, 0);
        assert_eq!(i.key_state(17), 0x8001);
        assert_eq!(i.key_state(17), 0x8000);
        i.set_focus(false, 0);
        assert_eq!(i.key_state(17), 0);
        i.set_focus(false, 0);
        let k = kinds(&mut i);
        assert_eq!(
            k,
            vec![(EVENT_FOCUS, 1), (EVENT_KEY_DOWN, 17), (EVENT_FOCUS, 0)]
        );
        assert_eq!(i.key_state(65), 0);
    }

    #[test]
    fn queue_drops_but_keeps_close() {
        let mut i = Input::new();
        for n in 0..2000 {
            i.push(HostEvent::simple(EVENT_KEY_DOWN, n, 0));
        }
        i.push(HostEvent::simple(EVENT_CLOSE, 0, 0));
        assert_eq!(i.queued(), 1025);
    }

    #[test]
    fn ctrl_letter_makes_a_control_character() {
        let mut i = Input::new();
        i.key(Some(KeyCode::ControlLeft), Some(17), true, None, false, 0);
        i.key(Some(KeyCode::KeyC), Some(67), true, Some("\u{3}"), false, 0);
        assert_eq!(
            kinds(&mut i),
            vec![(EVENT_KEY_DOWN, 17), (EVENT_KEY_DOWN, 67), (EVENT_CHAR, 3)]
        );
    }
}
