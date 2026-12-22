//! Chapter 4.A.7 to 4.A.9: the message log, the glyph text, the debug text, the pause picture and the banners.

use crate::a::{st, UI};
use crate::display;
use crate::formats::Gaf;
use crate::mem::*;
use crate::view::*;

pub const MSG_SLOTS: usize = 30;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Msg {
    pub text: [u8; 64],
    pub time: i32,
    pub kind: u32,
    pub unit: i32,
    pub player: i32,
    /// the message mark of the key F3 (4.E.6): stays with the slot
    pub mark: u32,
}

/// An added message (4.A.7): `key` is the kind bits, `last` the player slot of the logo (10 for none).
#[inline(never)]
pub unsafe fn add(text: &[u8], key: u32, unit: i32, last: i32, time: i32) {
    let s = st();
    if text.is_empty() || s.text_lines <= 0 {
        return;
    }
    if (s.tail + 1) % s.text_lines == s.head {
        s.head = (s.head + 1) % MSG_SLOTS as i32;
    }
    let m = &mut s.msgs[s.tail as usize];
    let n = text.len().min(63);
    m.text = [0; 64];
    m.text[..n].copy_from_slice(&text[..n]);
    m.time = time;
    m.kind = key;
    m.unit = unit;
    m.player = last;
    s.tail = (s.tail + 1) % MSG_SLOTS as i32;
}

/// The key F12 (4.E.6): the log is emptied, the marks stay.
pub unsafe fn clear_log() {
    let s = st();
    s.head = 0;
    s.tail = 0;
}

/// The message key F3 (4.E.6, "The message key"): the first entry from the oldest that names a unit whose slot has no mark and
/// whose unit the frame's view has a row of is marked and centred on; when none is taken the marks are cleared and the log is
/// gone through once more.
#[inline(never)]
pub unsafe fn message_key() {
    for pass in 0..2 {
        let s = st();
        let mut i = s.head;
        while i != s.tail {
            let m = &mut s.msgs[i as usize];
            if m.unit != 0 && m.mark == 0 {
                let u = crate::a_orders::find_unit(m.unit as u32);
                if u != 0 {
                    m.mark = 1;
                    crate::e::focus_point(crate::math::whole(ri32(u + U_X)), crate::math::whole(ri32(u + U_Z)));
                    return;
                }
            }
            i = (i + 1) % MSG_SLOTS as i32;
        }
        if pass == 0 {
            for m in s.msgs.iter_mut() {
                m.mark = 0;
            }
        }
    }
}

/// The speed line of a speed `sp` (4.A.8): `Game Speed Normal`, or `Game Speed`, two spaces, the sign and the difference.
#[inline(never)]
pub unsafe fn speed_line(sp: i32, time: i32) {
    let mut t = Sb::new();
    if sp == 10 {
        t.s(b"Game Speed Normal");
    } else {
        t.s(b"Game Speed  ");
        if sp > 10 {
            t.c(b'+');
        } else {
            t.c(b' ');
        }
        t.i(sp - 10);
    }
    t.c(10);
    add(t.bytes(), 2, 0, 10, time);
}

/// The expiry of one frame that has ticks (after its ticks).
#[inline(never)]
pub unsafe fn expire(tick: i32) {
    let s = st();
    if s.tail != s.head {
        let m = &s.msgs[s.head as usize];
        if m.time + (s.text_scroll + 1) * 30 < tick {
            s.head = (s.head + 1) % MSG_SLOTS as i32;
        }
    }
}

/// `GlyphText`: the text in the font `anims/hattfont12.gaf`, entry `Haettenschweiler (120)`, from (x, y).
pub unsafe fn glyph_text(x0: i32, y: i32, text: &[u8]) {
    // No width limit is applied: `view-bars-builds` frame 253 lacks the period of speech text 43, which a limit of 361 to 365 pixels
    // would also explain (host-display.md 4.5, "Text drawn from pictures"); the text table has no period instead (SPEC-QUESTIONS B-Q1).
    glyph_text_lim(b"hattfont12", x0, y, text, false)
}

/// The width limit of the message log's strings, in pixels.
const LOG_WIDTH: i32 = 362;

/// The glyph text in another font file of `anims/` (`hattfont11` for the status panel).
pub unsafe fn glyph_text_in(font: &[u8], x0: i32, y: i32, text: &[u8]) {
    glyph_text_lim(font, x0, y, text, false)
}

#[inline(never)]
pub unsafe fn glyph_text_lim(font: &[u8], x0: i32, y: i32, text: &[u8], limit: bool) {
    let mut fp = Sb::new();
    fp.s(b"anims\\").s(font).s(b".gaf");
    let gaf = match Gaf::open(fp.bytes()) {
        Some(g) => g,
        None => return,
    };
    let e = match gaf.entry(b"Haettenschweiler (120)") {
        Some(e) => e,
        None => return,
    };
    let hi = e.frame(&gaf, 73).map(|f| f.1).unwrap_or(0);
    let mut x = x0;
    let mut left = if limit { LOG_WIDTH } else { i32::MAX };
    for &c in text {
        if c < 32 {
            continue;
        }
        let f = match e.frame(&gaf, c as usize) {
            Some(f) => f,
            None => continue,
        };
        // a character wider than the width left ends the string; the space is tested too
        if f.0 > left {
            break;
        }
        left -= f.0;
        if c != 32 {
            let mut nb = Sb::new();
            nb.s(b"anims/").s(font).s(b".gaf:").s(e.name()).c(b':').i(c as i32).c(b':').i(f.2).c(b',').i(f.3 - hi);
            display::Sprite(nb.ptr(), x, y);
        }
        x += f.0;
    }
}

/// Stage 22: the message log.
#[inline(never)]
pub unsafe fn draw_log() {
    let s = st();
    let n = s.text_lines;
    if n == 0 {
        return;
    }
    let view = view();
    let mut i = s.tail;
    for _ in 0..(n - 1) {
        if i == s.head {
            break;
        }
        i = (i + MSG_SLOTS as i32 - 1) % MSG_SLOTS as i32;
    }
    if i == s.tail {
        return;
    }
    let mut y = 52;
    while i != s.tail {
        let m = s.msgs[i as usize];
        let shown = s.screenchat != 0 || matches!(m.kind & 0xf, 1 | 4 | 8);
        if shown {
            let mut x = 138;
            if m.player != 10 {
                let t = 11;
                let p = view + V_PLAYERS + (m.player as usize & 15) * P_SIZE;
                let col = r8(p + P_COLOR) as i32;
                let mut nb = Sb::new();
                nb.s(b"textures/logos.gaf:32xlogos:").i(col);
                let corners = tmp_alloc(64);
                let src = corners + 32;
                let cv: [i32; 8] = [138, y, 138 + t, y, 138 + t, y + t, 138, y + t];
                let sv: [i32; 8] = [0, 0, 32, 0, 32, 32, 0, 32];
                for k in 0..8 {
                    wi32(corners + k * 4, cv[k]);
                    wi32(src + k * 4, sv[k]);
                }
                display::Quad(nb.ptr(), corners as i32, src as i32);
                x = 154;
            }
            let len = m.text.iter().position(|&c| c == 0).unwrap_or(64);
            glyph_text(x, y, &m.text[..len]);
            y += 14;
        }
        i = (i + 1) % MSG_SLOTS as i32;
    }
}

/// Stage 23: the debug text (debug mode on). `frame` is the frame's number.
#[inline(never)]
pub unsafe fn draw_debug(frame: i32) {
    let s = st();
    // the frame rate: counted in frames of 33 ms, read when the text is drawn
    let clock = 33 * (frame - 1);
    s.fr_accum += clock - s.fr_read;
    s.fr_read = clock;
    s.fr_frames += 1;
    if s.fr_accum > 2000 {
        s.fr_accum = 1000;
    }
    if s.fr_accum > 1000 {
        s.fr_rate = s.fr_frames;
        s.fr_accum -= 1000;
        s.fr_frames = 0;
    }
    let font = cs(b"comix");
    let mut t = Sb::new();
    t.s(b"FRATE: ").i(s.fr_rate).c(10);
    display::Text(font, UI[15] as i32, 254, 254, 131, 32, t.ptr());
    display::Text(font, UI[15] as i32, 254, 254, 188, 32, cs(b"[Release]"));
    let info: &[u8] = if s.info != 0 { b"MODE DEBUG INFO ON" } else { b"MODE DEBUG INFO OFF" };
    display::Text(font, UI[15] as i32, 254, 254, 494, 32, cs(info));
}

/// Stage 24: the pause picture and the banners.
#[inline(never)]
pub unsafe fn draw_banners() {
    let s = st();
    let (x, y) = ((crate::screen::w() + 128) / 2, crate::screen::h() / 2); #[cfg(feature = "mp")] let s = &crate::fe_net::draw_notice(x, y, s.paused); // a match between people: the session's notice
    if s.paused != 0 {
        display::Sprite(cs(b"anims/igtitles.gaf:igpaused:0"), x, y);
    }
    let end = r16(view() + V_END_FLAGS);
    if end & 0x20 != 0 {
        display::Sprite(cs(b"anims/igtitles.gaf:igvictory:0"), x, y);
    }
    if end & 0x40 != 0 {
        display::Sprite(cs(b"anims/igtitles.gaf:igdefeat:0"), x, y);
    }
}

/// The game clock (stage 24, the option "clock" on): `Game Time : HH:MM:SS` of the view's tick.
#[inline(never)]
pub unsafe fn draw_clock() {
    if st().clock == 0 {
        return;
    }
    let tick = r32(view() + V_TICK) as i32;
    let mut t = Sb::new();
    t.s(b"Game Time : ");
    clock_digits(&mut t, tick);
    display::Text(cs(b"comix"), UI[15] as i32, 254, 254, 130, crate::screen::h() - 48, t.ptr());
}

/// `HH:MM:SS` of a tick (30 ticks to the second).
#[inline(never)]
pub unsafe fn clock_digits(t: &mut Sb, tick: i32) {
    let hh = tick / 108000;
    let mm = (tick % 108000) / 1800;
    let ss = ((tick % 108000) % 1800) / 30;
    for (k, v) in [hh, mm, ss].iter().enumerate() {
        if k > 0 {
            t.c(b':');
        }
        t.c(b'0' + (v / 10 % 10) as u8).c(b'0' + (v % 10) as u8);
    }
}

/// `%+d`.
#[inline(never)]
unsafe fn signed(t: &mut Sb, v: i32) {
    if v >= 0 {
        t.c(b'+');
    }
    t.i(v);
}

/// Stage 20: the status panel (4.A.8): the slide steps once in every battle frame; while it is not 0 the panel is drawn.
#[inline(never)]
pub unsafe fn draw_status_panel() {
    let s = st();
    // the sounds of the slide (sound spec 4.7): "Panel" when a frame moves the panel from its fully hidden or fully shown place, "Options"
    // when it reaches the one or the other
    if s.space != 0 && s.chat_open == 0 {
        if s.slide > -31 {
            if s.slide == 0 {
                crate::request_named(b"Panel", -585);
            }
            s.slide -= 1.max((s.slide + 31) / 3);
            if s.slide <= -31 {
                crate::request_named(b"Options", -585);
            }
        }
    } else if s.slide < 0 {
        if s.slide == -31 {
            crate::request_named(b"Panel", -585);
        }
        s.slide += 1.max((-s.slide) / 3);
        if s.slide >= 0 {
            crate::request_named(b"Options", -585);
        }
    }
    if s.slide == 0 {
        return;
    }
    let bottom = crate::screen::h() - 33 + s.slide;
    display::Sprite(cs(b"anims/commongui.gaf:LIGHTBAR:1:0,0"), 128, bottom);
    let v = view();
    let y = bottom + 10;
    let mut t = Sb::new();
    t.s(b"Game Time : ");
    clock_digits(&mut t, r32(v + V_TICK) as i32);
    glyph_text_in(b"hattfont11", 153, y, t.bytes());
    let ctrl = (r8(v + V_CONTROLLER) as usize).min(9);
    let n = r16(v + V_PLAYERS + ctrl * P_SIZE + P_UNIT_COUNT) as i32;
    let m = r16(v + V_MAX_UNITS) as i32;
    let mut t = Sb::new();
    t.s(b"Total Units : ").i(n).s(b"  (Max ").i(m).c(b')');
    glyph_text_in(b"hattfont11", 318, y, t.bytes());
    let (gs, es) = if s.speed_use_held != 0 {
        (s.speed_held, s.speed_held)
    } else {
        (r16(v + V_GAME_SPEED) as i32, r16(v + V_EFF_SPEED) as i32)
    };
    let mut t = Sb::new();
    t.s(b"Game Speed ");
    if es == 10 {
        t.s(b"Normal");
    } else {
        signed(&mut t, es - 10);
    }
    if gs != es {
        t.s(b" (");
        signed(&mut t, gs - 10);
        t.c(b')');
    }
    glyph_text_in(b"hattfont11", 508, y, t.bytes());
}
