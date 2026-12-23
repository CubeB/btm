//! Chapter 4.A: the frame, its terrain and its overlays (specs/presentation-battle.md, 4.A).

use crate::a_msg::{self, Msg, MSG_SLOTS};
use crate::defs;
use crate::display;
use crate::frame;
use crate::mem::*;
use crate::view::*;
use crate::{b, c, d, e};

/// The palette indices the interface draws in (4.A, `UiColour[0..15]`).
pub const UI: [u8; 16] = [0, 4, 2, 6, 213, 5, 203, 85, 90, 9, 233, 32, 211, 253, 194, 255];

#[repr(C)]
pub struct A {
    // the debug keys (4.A.4)
    pub debug: u8,
    pub info: u8,
    pub overlay: u8,
    pub paused: u8,
    /// The options panel and the dialogs over it (#1289): 0 none, 1 the options panel, 2 its exit menu, 3 the confirmation
    pub sel_boxes: u8,
    pub dmg_bars: u8,
    pub clock: u8,
    pub show_ranges: u8,
    pub space: u8,
    pub slide: i32,
    pub text_lines: i32,
    pub text_scroll: i32,
    pub screenchat: i32,
    // the frame-rate counter
    pub fr_read: i32,
    pub fr_accum: i32,
    pub fr_frames: i32,
    pub fr_rate: i32,
    // the message log
    pub head: i32,
    pub tail: i32,
    pub msgs: [Msg; MSG_SLOTS],
    // the visible list of the frame being drawn and of the one before (unit ids)
    pub vis_n: u32,
    pub vis_prev_n: u32,
    pub vis_prev: [u16; UNIT_IDS],
    pub vis: [u16; UNIT_IDS],
    // the unit rows: `unit_rows()` rows of `row_slots()` units (row address of each unit)
    pub row_n: [u16; MAX_ROWS],
    pub rows: [u32; MAX_ROWS * MAX_SLOTS + 64],
    // the places the order markers saw their targets last (per order row of the view), allocated when the first view comes
    pub seen: u32,
    // the map overlay's state (4.A.4): the metal of each cell (mode 3), made when the first view comes, and a bit for each cell at
    // which a row of `features` has been anchored in a frame of the match
    pub metal: u32,
    pub anch: u32,
    // the chat line being typed
    pub chat_open: u8,
    // the game speed (4.A.8): the speed held, whether the first view has given it, whether the panel shows the held speed in this
    // and the stopped frames after it, and the speed whose line a speed key adds after the frame's expiry (0 for none)
    pub speed_held: i32,
    pub speed_first: u8,
    pub speed_use_held: u8,
    pub speed_line: i32,
    // the speed of the last view of a frame of ticks, and the module's requests that no view has shown yet, oldest first
    pub speed_seen: i32,
    pub speed_pending: [i32; SPEED_PENDING],
    pub speed_n: usize,
    pub speed_push_frame: i32,
    pub speed_ask_tick: i32,
    // the watch flag (frontend spec 4.D.4, "Watch mode on the speed page"): the controller is in watch mode
    pub watch: u8,
}

const _: () = assert!(core::mem::size_of::<A>() <= R_B - R_A);

const SPEED_PENDING: usize = 64;
const SPEED_STALE_TICKS: i32 = 300;

const MAX_ROWS: usize = ((crate::screen::MAX_H - 64) / 16 + 32) as usize;
const MAX_SLOTS: usize = ((crate::screen::MAX_W - 128) / 16 + 12) as usize;

/// The view's height in cells plus 32, and its width in cells plus 12 (4.A.2.1): 58 and 44 at 640 by 480.
pub fn unit_rows() -> i32 {
    crate::screen::vh() / 16 + 32
}
pub fn row_slots() -> i32 {
    crate::screen::vw() / 16 + 12
}

/// The unit in slot `k` of row `r`; a row's slots past its own run on into the next row's.
unsafe fn row_unit(r: usize, k: usize) -> Option<usize> {
    let i = r * row_slots() as usize + k;
    if i < unit_rows() as usize * row_slots() as usize + 64 {
        Some(st().rows[i] as usize)
    } else {
        None
    }
}

#[inline(always)]
pub fn st() -> &'static mut A {
    unsafe { &mut *(R_A as *mut A) }
}

/// `Load`: the session's start: the options take their defaults.
#[inline(never)]
pub unsafe fn load() {
    zero(R_A, core::mem::size_of::<A>());
    let s = st();
    s.sel_boxes = 1;
    s.text_lines = 10;
    s.text_scroll = 10;
    s.screenchat = 1;
}

/// A match is set up: the message log is emptied, the debug state kept (it is the session's).
#[inline(never)]
pub unsafe fn match_start() {
    let s = st();
    s.head = 0;
    s.tail = 0;
    s.vis_n = 0;
    s.vis_prev_n = 0;
    s.paused = 0;
    s.slide = 0;
    s.chat_open = 0;
    s.speed_first = 0;
    s.speed_use_held = 0;
    s.speed_line = 0;
    s.speed_n = 0;
    s.speed_push_frame = -1;
    s.seen = 0;
    s.metal = 0;
    s.anch = 0;
    b::rows_forget();
}

/// The first frame with a view: the metal of every cell (4.A.4, mode 3) and the anchor memory.
#[inline(never)]
pub unsafe fn first_view() {
    let s = st();
    let v = view();
    s.seen = alloc(V_ORDER_ROWS * 8 + V_ORDER_ROWS + 8) as u32;
    let mw = r32(v + V_MAP_WIDTH) as usize;
    let mh = r32(v + V_MAP_HEIGHT) as usize;
    if mw == 0 || mh == 0 || mw.checked_mul(mh).map_or(true, |c| c > crate::defs::MAP_CELLS_MAX) {
        return;
    }
    let n = mw * mh;
    s.metal = alloc(n) as u32;
    s.anch = alloc(n / 8 + 1) as u32;
    b::rows_forget();
    // 1. every cell takes the low 8 bits of the schema's `SurfaceMetal`
    let mut base = 0u32;
    let dd = defs::d();
    if dd.schema != 0 {
        if let Some(t) = defs::ota() {
            if let Some(m) = t.get(dd.schema, b"surfacemetal") {
                let k = atoi(m);
                if k >= 0 {
                    base = (k & 255) as u32;
                }
            }
        }
    }
    if base != 0 {
        for i in 0..n {
            w8(s.metal as usize + i, base);
        }
    }
    // 2. the features of the first view that are indestructible and carry metal
    let nf = r32(v + V_FEATURE_COUNT) as usize;
    for i in 0..nf {
        let f = v + V_FEATURES + i * F_SIZE;
        let idx = r16(f + F_FEATURE_INDEX);
        if b::feature_int(idx, b"indestructible") & 1 == 0 {
            continue;
        }
        let m = b::feature_int(idx, b"metal") & 0xffff;
        if m == 0 {
            continue;
        }
        let (fx, fz) = b::footprint(idx);
        let (cx, cz) = (r16(f + F_CELL_X) as i32, r16(f + F_CELL_Z) as i32);
        // only the footprint's cells inside the map count
        for j in 0..fz.min(mh as i32 - cz).max(0) {
            for k in 0..fx.min(mw as i32 - cx).max(0) {
                let (x, z) = (cx + k, cz + j);
                if x >= 0 && z >= 0 && (x as usize) < mw && (z as usize) < mh {
                    w8(s.metal as usize + z as usize * mw + x as usize, (m & 255) as u32);
                }
            }
        }
    }
}

/// The metal of cell `(x, y)` (mode 3).
#[inline(never)]
pub unsafe fn cell_metal(x: i32, y: i32, mw: i32, mh: i32) -> u32 {
    let s = st();
    if s.metal == 0 || x < 0 || y < 0 || x >= mw || y >= mh {
        return 0;
    }
    r8(s.metal as usize + (y * mw + x) as usize)
}

/// The cells at which a row of `features` has been anchored, up to this frame.
#[inline(never)]
pub unsafe fn note_anchors() {
    let s = st();
    if s.anch == 0 {
        return;
    }
    let v = view();
    let mw = r32(v + V_MAP_WIDTH) as usize;
    let mh = r32(v + V_MAP_HEIGHT) as usize;
    let nf = r32(v + V_FEATURE_COUNT) as usize;
    // the rows of the last frame that noted them, again: their bits are set
    if b::rows_kept((mw as u32, mh as u32)) {
        return;
    }
    let anch = s.anch as usize;
    for i in 0..nf {
        let key = b::row_key(v + V_FEATURES + i * F_SIZE);
        let (x, z) = ((key & 0xffff) as usize, (key >> 16) as usize);
        if x < mw && z < mh {
            // a bit once set stays: most rows find theirs set
            let c = z * mw + x;
            let (at, bit) = (anch + c / 8, 1 << (c % 8));
            let old = r8(at);
            if old & bit == 0 {
                w8(at, old | bit);
            }
        }
    }
    b::rows_keep((mw as u32, mh as u32));
}

#[inline(never)]
pub unsafe fn was_anchored(x: i32, y: i32, mw: i32, mh: i32) -> bool {
    let s = st();
    if s.anch == 0 || x < 0 || y < 0 || x >= mw || y >= mh {
        return false;
    }
    let c = (y * mw + x) as usize;
    r8(s.anch as usize + c / 8) & (1 << (c % 8)) != 0
}

/// The debug overlay's mode (4.A.4, 4.C.9): 0 to 4; while it is not 0 every model item says `cloak` 1.
pub unsafe fn overlay_mode() -> i32 {
    st().overlay as i32
}

/// True when the unit with this id was in the visible list of the latest frame that drew (4.A.2.1): the events of a frame are
/// acted on before its own drawing makes the new list, so the list held is the one of the frame before.
pub unsafe fn was_visible(id: u32) -> bool {
    is_visible_now(id)
}

/// True when the unit is in the visible list of the frame being drawn.
#[inline(never)]
pub unsafe fn is_visible_now(id: u32) -> bool {
    let s = st();
    for i in 0..s.vis_n as usize {
        if s.vis[i] as u32 == id {
            return true;
        }
    }
    false
}

/// The frame's `SIM_EVENT_*` kinds that write the message log.
#[inline(never)]
pub unsafe fn event(ev: usize, tick: i32) {
    let kind = frame::ev_kind(ev);
    match kind {
        21 => {
            // SIM_EVENT_PLAYER_TOOK_LEAD (player, kills)
            let p = frame::ev_arg(ev, 0);
            let k = frame::ev_arg(ev, 1);
            if (0..10).contains(&p) {
                let mut b = Sb::new();
                b.s(player_name(p as usize)).s(b" has taken the lead with ").i(k).s(b" kills");
                a_msg::add(b.bytes(), 2, 0, 10, tick);
            }
        }
        33 => {
            let n = frame::ev_arg(ev, 0);
            let v = frame::ev_arg(ev, 1);
            let mut b = Sb::new();
            match n {
                0..=4 => {
                    let names: [&[u8]; 5] = [b"ShareMetal", b"ShareEnergy", b"ShareMapping", b"ShareLOS", b"ShareRadar"];
                    b.s(b"Toggled ").s(names[n as usize]).s(b" to: ").s(if v != 0 { b"ON" } else { b"OFF" });
                }
                5 => {
                    b.s(b"OK.  Will share metal if above ").i(v);
                }
                6 => {
                    b.s(b"OK.  Will share energy if above ").i(v);
                }
                _ => return,
            }
            a_msg::add(b.bytes(), 2, 0, 10, tick);
        }
        _ => {}
    }
}

unsafe fn player_name(p: usize) -> &'static [u8] {
    cstr_at(latest_view() + V_PLAYER_NAMES + p * 32)
}

/// A forces-destroyed or player-left announcement (4.A.7): `kind` is the event's kind, `arg` its first argument and `draw`
/// the value drawn from the view stream.
#[inline(never)]
pub unsafe fn announce(kind: u32, arg: i32, draw: u32) {
    let tick = g().tick;
    if latest_view() == 0 {
        return;
    }
    let t = event_tick_hint(tick);
    if kind == 13 {
        let p = arg;
        if !(0..10).contains(&p) {
            return;
        }
        let side = r8(latest_view() + V_PLAYERS + p as usize * P_SIZE + P_SIDE);
        let words: [&[u8]; 3] = [b"forces have been obliterated", b"vermin have been exterminated", b"forces have gone to a better place"];
        let mut b = Sb::new();
        b.s(if side == 0 { b"Arm " } else { b"Core" }).s(if side == 0 { b"" } else { b" " }).s(words[(draw % 3) as usize]);
        a_msg::add(b.bytes(), 4, 0, p, t);
    } else if kind == 22 {
        let q = arg;
        if !(0..10).contains(&q) {
            return;
        }
        let words: [&[u8]; 8] = [
            b"has left the scene",
            b"has been shown the door",
            b"has gone to a better place",
            b"has bowed out",
            b"has terminated",
            b"has been eradicated",
            b"has been liquidated",
            b"has been obliterated",
        ];
        let mut b = Sb::new();
        b.s(player_name(q as usize)).c(b' ').s(words[(draw & 7) as usize]);
        a_msg::add(b.bytes(), 4, 0, q, t);
    }
}

/// The tick a message made by the event being acted on counts for (the frame part sets it per event).
pub static mut EVENT_TICK: i32 = 0;
#[inline(never)]
unsafe fn event_tick_hint(default: i32) -> i32 {
    if EVENT_TICK != 0 {
        EVENT_TICK
    } else {
        default
    }
}

/// A speech line the queue plays (4.A.7): "`<unit definition name>: <text>`".
#[inline(never)]
pub unsafe fn speech_message(def: u32, unit: i32, text: &[u8], tick: i32) {
    let u = match defs::unit(def) {
        Some(u) => u,
        None => return,
    };
    let name = u.key(b"name").unwrap_or(b"");
    let mut b = Sb::new();
    b.s(name).s(b": ").s(text);
    a_msg::add(b.bytes(), 1, unit, 10, tick);
}

/// A key the key queue gives (4.A.4); true when it is this part's.
#[inline(never)]
pub unsafe fn key(is_char: bool, code: u32, ctrl: bool) -> bool {
    let s = st();
    if !is_char {
        if code == 122 && !ctrl {
            if s.debug != 0 {
                s.debug = 0;
                s.info = 0;
                s.overlay = 0;
            } else {
                s.debug = 1;
            }
            return true;
        }
        if code == 0x7b && !ctrl {
            a_msg::clear_log();
            return true;
        }
        if code == 0x72 && !ctrl {
            a_msg::message_key();
            return true;
        }
        return false;
    }
    if matches!(code as u8, b'!' | b'#' | b'*' | b'`') {
        // the view option "damage bars" (and the group digits) is turned over, in debug mode too
        s.dmg_bars ^= 1;
        return true;
    }
    if s.debug != 0 {
        let c = code as u8;
        if c == b'i' {
            s.info ^= 1;
            return true;
        }
        if c == b'm' {
            s.overlay = (s.overlay + 1) % 5;
            return true;
        }
        if c == b'=' || c == b']' || c == b'+' || c == b'-' || c == b'_' {
            return true;
        }
    }
    let c = code as u8;
    if matches!(c, b'-' | b'_' | b'+' | b'=') {
        speed_key(c == b'+' || c == b'=');
        return true;
    }
    false
}

/// The speed keys (4.A.8): one up or one down from the speed held, a `Speed` call and a speed line after the frame's expiry.
#[inline(never)]
unsafe fn speed_key(up: bool) {
    let s = st();
    let held = s.speed_held;
    if (up && held >= 20) || (!up && held <= 1) {
        return;
    }
    let new = if up { held + 1 } else { held - 1 };
    crate::interface::Speed(new);
    speed_asked(new);
    s.speed_use_held = 1;
    s.speed_line = new;
}

/// A `Speed` or `RestoreSpeed` request the module has made: `sp` becomes the speed held. Until the request reaches the ticks
/// (a network match carries it there only after the input delay and the link), the views hold an older speed.
pub unsafe fn speed_asked(sp: i32) {
    let s = st();
    let gg = g();
    s.speed_held = sp;
    s.speed_ask_tick = gg.tick;
    // the requests of one frame reach the same tick, so no view shows any but the last; past the cap the newest is replaced, as
    // dropping an older one would make its arrival look like a change the module did not ask for
    let mut n = s.speed_n;
    if n > 0 && (s.speed_push_frame == gg.frame || n == SPEED_PENDING) {
        n -= 1;
        s.speed_push_frame = -1;
    }
    let prev = if n > 0 { s.speed_pending[n - 1] } else { s.speed_seen };
    if sp != prev {
        s.speed_pending[n] = sp;
        n += 1;
        s.speed_push_frame = gg.frame;
    }
    s.speed_n = n;
}

/// The start of a frame that has a view (4.A.8, "The speed held"): the first view gives the speed held. A later frame of ticks
/// whose view still holds the speed of the last view while requests are on their way waits for them; one that holds a request's
/// speed has had it and those before it applied; any other speed than the one held is a change the module did not ask for,
/// which it takes and adds its line.
#[inline(never)]
pub unsafe fn speed_frame_start() {
    let s = st();
    let gg = g();
    if gg.view == 0 {
        return;
    }
    let sp = r16(gg.view + V_GAME_SPEED) as i32;
    if s.speed_first == 0 {
        s.speed_first = 1;
        s.speed_held = sp;
        s.speed_seen = sp;
        s.speed_n = 0;
        s.speed_push_frame = -1;
        return;
    }
    if gg.steps > 0 {
        s.speed_use_held = 0;
        let n = s.speed_n;
        if n > 0 {
            if sp == s.speed_seen {
                // the views passed over the kept requests within one frame's steps, or a request never reached the ticks
                if gg.tick - s.speed_ask_tick <= SPEED_STALE_TICKS {
                    return;
                }
                s.speed_n = 0;
            } else if let Some(k) = s.speed_pending[..n].iter().position(|&p| p == sp) {
                s.speed_pending.copy_within(k + 1..n, 0);
                s.speed_n = n - k - 1;
                s.speed_seen = sp;
                s.speed_push_frame = -1;
                return;
            }
        }
        if s.speed_n == 0 && sp == s.speed_held {
            s.speed_seen = sp;
            return;
        }
        s.speed_held = sp;
        s.speed_seen = sp;
        s.speed_n = 0;
        a_msg::speed_line(sp, gg.tick - gg.steps + 1);
    }
}

/// A line the chat dialog sends (4.7, "The chat line and `Console`"): a line that starts with `+` is run as a console line; the
/// line is added to the message log like any other (4.A.7).
#[inline(never)]
pub unsafe fn chat_line(line: &[u8]) {
    let mut line = line;
    while !line.is_empty() && line[0] == b' ' {
        line = &line[1..];
    }
    if line.is_empty() {
        return;
    }
    let mut sb = Sb::new();
    if line[0] == b'+' {
        crate::interface::Console(cs(line));
        console_line(line);
    }
    let viewp = latest_view();
    if viewp == 0 {
        return;
    }
    let ctrl = r8(viewp + V_CONTROLLER) as usize;
    let name = cstr_at(viewp + V_CHAT_NAMES + ctrl.min(9) * 32);
    let mut recipient: Option<&[u8]> = None;
    if line.len() >= 2 && matches!(line[1], b',' | b':' | b';') {
        let c = line[0];
        let mut addressed = true;
        if c.is_ascii_digit() {
            let gt = r8(viewp + V_GAME_TYPE);
            if c == b'0' && (gt == 1 || gt == 2) {
                return;
            }
            recipient = Some(cstr_at(viewp + V_PLAYER_NAMES + (c - b'0') as usize * 32));
        } else if c == b'a' || c == b'A' {
            recipient = Some(b"Allies");
        } else if c == b'e' || c == b'E' {
            recipient = Some(b"Enemies");
        } else {
            addressed = false;
        }
        if addressed {
            line = &line[2..];
        }
    }
    sb.c(b'<').s(name);
    if let Some(r) = recipient {
        sb.s(b"->").s(r);
    }
    sb.s(b"> ").s(line);
    let gg = g();
    a_msg::add(sb.bytes(), 4, 0, 10, gg.tick);
}

/// The console lines that set the battle view's own options (4.A State, 4.B.6, 4.C.9): the core takes the line too.
#[inline(never)]
unsafe fn console_line(line: &[u8]) {
    let rest = &line[1..];
    let mut n = 0;
    while n < rest.len() && rest[n] > b' ' && rest[n] != b'#' {
        n += 1;
    }
    let word = &rest[..n];
    let s = st();
    if eq_ci(word, b"dither") {
        b::set_dither(!b::dither());
    } else if eq_ci(word, b"switchalt") {
        crate::SWITCHALT = true;
    } else if eq_ci(word, b"showranges") {
        s.show_ranges ^= 1;
    } else if eq_ci(word, b"clock") {
        s.clock ^= 1;
    } else if eq_ci(word, b"noshake") {
        e::set_shake(e::shake_off());
    } else if eq_ci(word, b"selboxes") {
        s.sel_boxes ^= 1;
    } else if eq_ci(word, b"screenchat") {
        s.screenchat ^= 1;
    } else if eq_ci(word, b"tshadow") {
        crate::pic::set_tshadows(!crate::pic::tshadows_on());
    } else if eq_ci(word, b"fshadow") {
        b::set_feature_shadows(!b::feature_shadows());
    } else if eq_ci(word, b"light") {
        let mut v = [0i32; 3];
        let mut k = 0;
        let mut i = n;
        while k < 3 {
            while i < rest.len() && rest[i] <= b' ' && rest[i] != 0 {
                i += 1;
            }
            if i >= rest.len() || rest[i] == b'#' {
                break;
            }
            v[k] = atoi(&rest[i..]);
            while i < rest.len() && rest[i] > b' ' {
                i += 1;
            }
            k += 1;
        }
        c::set_light(v[0], v[1], v[2]);
    } else if eq_ci(word, b"shading") || eq_ci(word, b"antialias") || eq_ci(word, b"rcache") || eq_ci(word, b"logo") {
        c::drop_pictures();
    } else if eq_ci(word, b"shadow") {
        crate::pic::set_shadows(!crate::pic::shadows_on());
        c::drop_pictures();
    }
}

/// After the frame's ticks and before its drawing (4.A.7: the expiry of the message log, one message at most, in a frame that
/// has ticks; the frame's own stage 22 already shows the log without it: `orders-tier2-core` frame 587).
#[inline(never)]
pub unsafe fn expire_messages() {
    let gg = g();
    if gg.steps > 0 {
        a_msg::expire(gg.tick);
    }
    let s = st();
    if s.speed_line != 0 {
        a_msg::speed_line(s.speed_line, gg.tick);
        s.speed_line = 0;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The visible list and the unit rows (4.A.2.1).

#[inline(never)]
pub unsafe fn make_visible() {
    let s = st();
    let v = view();
    s.vis_n = 0;
    s.row_n = [0; MAX_ROWS];
    let (rows, slots) = (unit_rows() as usize, row_slots() as usize);
    let sx = e::scroll_x();
    let sy = e::scroll_y();
    let n = r32(v + V_UNIT_COUNT) as usize;
    let mw = r32(v + V_MAP_WIDTH) as i32;
    let mh = r32(v + V_MAP_HEIGHT) as i32;
    for i in 0..n {
        let u = v + V_UNITS + i * U_SIZE;
        let def = r16(u + U_UNIT_DEF_INDEX);
        if def == 0 || r8(u + U_RELATION) & 16 != 0 {
            continue;
        }
        let (fx, fz, hh) = c::bounds(def);
        if fx >= 2048 || fz >= 2048 || fx < 0 || fz < 0 {
            continue;
        }
        let ux = crate::math::whole(ri32(u + U_X));
        let uy = crate::math::whole(ri32(u + U_Y));
        let uz = crate::math::whole(ri32(u + U_Z));
        let (mx0, mx1, mz0, mz1) = (-8 * fx, 8 * fx, -8 * fz, 8 * fz);
        let my1 = crate::math::whole(hh);
        let x1 = mx0 + ux - sx;
        let x2 = mx1 + ux - sx;
        let z1 = mz0 + uz - sy;
        let z2 = mz1 + uz - sy;
        let y2 = my1 + uy;
        let mut y1 = uy;
        if r8(u + U_GROUND) == 0 {
            let cx = ux >> 4;
            let cz = uz >> 4;
            if cx >= 0 && cz >= 0 && cx < mw && cz < mh {
                let h = defs::cell_h(cx, cz);
                if y1 > h {
                    y1 = h;
                }
            }
        }
        let left = x1 + 128;
        let right = x2 + 128;
        let top = z1 + 32 - (y2 >> 1);
        let bottom = z2 + 32 - (y1 >> 1);
        if !(left < crate::screen::bw() && right >= 128 && top < crate::screen::bh() - 32 && bottom >= 32) {
            continue;
        }
        if (s.vis_n as usize) < s.vis.len() {
            s.vis[s.vis_n as usize] = r16(u + U_ID) as u16;
            s.vis_n += 1;
        }
        let row = (uz - sy) / 16 + 16;
        if row >= 0 && row < rows as i32 {
            let r = row as usize;
            // 4.A.2.1: slot `row * slots + n` of one array, whatever `n` (past `slots` it is the next row's slot)
            let n = s.row_n[r] as usize;
            if r * slots + n < rows * slots + 64 {
                s.rows[r * slots + n] = u as u32;
            }
            s.row_n[r] += 1;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The selection box (4.A.5).

unsafe fn selected(id: u32) -> bool {
    crate::sel_has(id)
}

/// The model boxes (low and high corner of the root piece's vertices) of the unit types met, kept by the type's index; a match
/// load clears them.
static mut HULL_BOX: [(u32, [i32; 6]); 128] = [(0, [0; 6]); 128];

pub unsafe fn hull_cache_clear() {
    HULL_BOX = [(0, [0; 6]); 128];
}

#[inline(never)]
unsafe fn model_box(def: u32) -> Option<([i32; 3], [i32; 3])> {
    let key = def;
    let slot = key as usize % 128;
    let e = HULL_BOX[slot];
    if e.0 == key + 1 {
        return Some(([e.1[0], e.1[1], e.1[2]], [e.1[3], e.1[4], e.1[5]]));
    }
    let ud = defs::unit(def)?;
    let mut nb = Sb::new();
    nb.s(b"objects3d\\").s(ud.obj()).s(b".3do");
    let tdo = crate::formats::Tdo::open(nb.bytes())?;
    let root = tdo.root();
    let off = root.offset();
    let off = (off.0.wrapping_neg(), off.1, off.2.wrapping_neg());
    let mut lo = (0i32, 0i32, 0i32);
    let mut hi = (0i32, 0i32, 0i32);
    let vc = root.vertex_count();
    if vc > 2 {
        for k in 0..vc as usize {
            let v = root.vertex(k);
            let p = (v.0.wrapping_neg().wrapping_add(off.0), v.1.wrapping_add(off.1), v.2.wrapping_neg().wrapping_add(off.2));
            if p.0 > hi.0 {
                hi.0 = p.0;
            }
            if p.1 > hi.1 {
                hi.1 = p.1;
            }
            if p.2 > hi.2 {
                hi.2 = p.2;
            }
            if p.0 < lo.0 {
                lo.0 = p.0;
            }
            if p.1 < lo.1 {
                lo.1 = p.1;
            }
            if p.2 < lo.2 {
                lo.2 = p.2;
            }
        }
    }
    HULL_BOX[slot] = (key + 1, [lo.0, lo.1, lo.2, hi.0, hi.1, hi.2]);
    Some(([lo.0, lo.1, lo.2], [hi.0, hi.1, hi.2]))
}

/// The four screen corners of the unit's hull (4.A.5, 4.7 "The screen hull"): the bounding box of the root piece's vertices rotated
/// by the unit's angles; None when the unit's type or its model is unknown.
#[inline(never)]
pub unsafe fn hull_points(u: usize) -> Option<[(i32, i32); 4]> {
    let def = r16(u + U_UNIT_DEF_INDEX);
    let (lo, hi) = model_box(def as u32)?;
    let (lo, hi) = ((lo[0], lo[1], lo[2]), (hi[0], hi[1], hi[2]));
    let corners = [(lo.0, lo.1, lo.2), (hi.0, lo.1, lo.2), (hi.0, lo.1, hi.2), (lo.0, lo.1, hi.2)];
    let bank = ri16(u + U_BANK);
    let heading = ri16(u + U_HEADING);
    let pitch = ri16(u + U_PITCH);
    let (ux, uy, uz) = (ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z));
    let sxp = e::scroll_x().wrapping_shl(16);
    let syp = e::scroll_y().wrapping_shl(16);
    let mut pts = [(0i32, 0i32); 4];
    for k in 0..4 {
        let (sx, sy, sz) = crate::math::turn3(corners[k], bank, heading, pitch);
        let xx = crate::math::s16(sx.wrapping_add(ux.wrapping_sub(sxp)) >> 16);
        let yy = crate::math::s16(sy.wrapping_add(uy) >> 16);
        let zz = crate::math::s16(uz.wrapping_sub(syp).wrapping_sub(sz) >> 16);
        pts[k] = (xx + 128, zz - (yy >> 1) + 32);
    }
    Some(pts)
}

/// The four lines of the selection box of the unit at `u`.
#[inline(never)]
unsafe fn selection_box(u: usize) {
    let pts = match hull_points(u) {
        Some(p) => p,
        None => return,
    };
    let col = UI[10] as i32; #[cfg(feature = "mods")] if crate::mods::selection(r16(u + U_ID), &pts) { return; }
    for k in 0..4 {
        let p = pts[k];
        let q = pts[(k + 1) % 4];
        display::Line(p.0, p.1, q.0, q.1, col);
    }
}

/// A unit's items: its selection box, then its model.
#[inline(never)]
unsafe fn unit_items(u: usize) {
    let s = st();
    if s.sel_boxes != 0 && selected(r16(u + U_ID)) {
        selection_box(u);
    }
    if defs::has_script(r16(u + U_UNIT_DEF_INDEX)) {
        c::draw_unit(u);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The drag box (4.A.5, stage 18).

#[inline(never)]
unsafe fn drag_box() {
    // the interface part keeps the box and the build site (4.9)
    if let Some((xa, ya, xb, yb, col)) = crate::ui::placement() {
        display::Outline(xa, ya, xb, yb, col);
        display::Outline(xa + 1, ya + 1, xb - 1, yb - 1, col);
        return;
    }
    if crate::ui::order_mode() == 14 || !crate::ui::drag_active() {
        return;
    }
    let (xa, ya, xb, yb) = crate::ui::box_corners();
    display::Outline(xa, ya, xb, yb, UI[15] as i32);
    display::Outline(xa + 1, ya + 1, xb - 1, yb - 1, UI[0] as i32);
}

// ---------------------------------------------------------------------------------------------------------------------
// The frame (4.A.2).

/// The whole battle frame in the order of 4.A.2, when the frame has a view.
#[inline(never)]
pub unsafe fn draw_frame() {
    let s = st();
    let gg = g();
    let (sw, sh) = (crate::screen::w(), crate::screen::h()); let (bw, bh) = (crate::screen::bw(), crate::screen::bh());
    display::Target(cs(b"screen")); #[cfg(feature = "mods")] crate::mods::view_start();
    display::Clip(128, 32, bw, bh - 32); #[cfg(feature = "mods")] if crate::mods::covered() { return draw_covered(sw, sh); }
    let sx = e::scroll_x();
    let sy = e::scroll_y();
    // 1. the terrain
    // A session that starts at the menus has the map of the match its frontend part starts (`StartMatch`, #1289); this part has
    // no name for it and draws no terrain (4.A.3 draws the map the session plays, and the host refuses any other).
    if gg.map[0] != 0 {
        display::Terrain(gg.map.as_ptr() as i32, sx, sy, 128, 32, bw, bh - 32);
    } #[cfg(feature = "mods")] crate::mods::draw_ground();
    // 2, 3. the map debug overlay
    note_anchors();
    if s.overlay != 0 && s.debug != 0 {
        crate::a_dbg::draw_overlay();
    }
    // 4. the panels (other parts: the minimap's items), then the clip of the battle view again
    #[cfg(feature = "mods")] crate::mods::view_target(false); display::Clip(0, 0, sw, sh);
    crate::panels::draw_bars();
    crate::radar::panel_items();
    #[cfg(feature = "mods")] crate::mods::view_target(true); display::Clip(128, 32, bw, bh - 32);
    make_visible();
    // 6. particle layers 0, 1, 2
    d::draw_layer(0);
    d::draw_layer(1);
    d::draw_layer(2);
    // 7. the features that are not tall
    let tall = b::stage_f1();
    // 8. particle layers 3, 4
    d::draw_layer(3);
    d::draw_layer(4);
    // 9. the ground units row by row, with the tall features of the row
    let (_x0, y0, _w, h, skip) = b::window();
    let mut i = 0;
    while i < h {
        let r = (i + skip) as usize;
        if r < unit_rows() as usize {
            for k in 0..s.row_n[r] as usize {
                let Some(u) = row_unit(r, k) else { break };
                if r8(u + U_GROUND) != 0 {
                    unit_items(u);
                }
            }
        }
        b::stage_f2(&tall, y0 + i);
        i += 1;
    }
    // 10. particle layer 5
    d::draw_layer(5);
    // 11. layer 6, the projectiles, the explosions, layer 7
    d::draw_layer(6);
    d::draw_projectiles();
    d::draw_explosions();
    d::draw_layer(7);
    // 12. the other units
    for r in 0..unit_rows() as usize {
        for k in 0..s.row_n[r] as usize {
            let Some(u) = row_unit(r, k) else { break };
            if r8(u + U_GROUND) == 0 {
                unit_items(u);
            }
        }
    }
    // 13. particle layer 8
    d::draw_layer(8);
    // 14. the order overlays
    if crate::shift_held() {
        crate::a_orders::draw();
    }
    // 15. the hit point bars, then layer 9
    if s.dmg_bars != 0 {
        crate::a_orders::draw_bars();
    }
    d::draw_layer(9); #[cfg(feature = "mods")] crate::mods::draw(4);
    // 17. the fog
    b::stage_fog();
    off_map(bw, bh);
    // 18. the drag box
    drag_box();
    #[cfg(feature = "mods")]
    { crate::mods::draw(1); crate::mods::view_end(); }
    draw_over(sw, sh);
}

/// The frame of a covered view (specs/client-lua.md, section 4.6): the battle rect without the battle.
#[cfg(feature = "mods")]
#[inline(never)]
unsafe fn draw_covered(sw: i32, sh: i32) {
    let (bw, bh) = (crate::screen::bw(), crate::screen::bh()); display::Fill(128, 32, bw, bh - 32, 0);
    note_anchors();
    crate::mods::view_target(false); display::Clip(0, 0, sw, sh);
    crate::panels::draw_bars();
    crate::radar::panel_items();
    crate::mods::view_target(true); display::Clip(128, 32, bw, bh - 32);
    make_visible();
    // the smoke of the pieces that fly while the view is covered, and the fog's masks, are there when it is uncovered
    d::frame_creations();
    b::fog_touch();
    crate::mods::follow_site();
    { crate::mods::draw(1); crate::mods::view_end(); }
    draw_over(sw, sh);
}

/// Stages 19 to 25: what lies over the battle.
#[inline(always)]
unsafe fn draw_over(sw: i32, sh: i32) {
    let s = st();
    // 19. the score panel (the whole screen as the clip)
    display::Clip(0, 0, sw, sh);
    crate::panels::draw_score_panel();
    display::Clip(128, 32, sw, sh - 32);
    // 20. the status panel
    a_msg::draw_status_panel();
    // 22. the message log
    a_msg::draw_log();
    // 23. the debug text
    if s.debug != 0 {
        a_msg::draw_debug(g().frame);
    }
    // 24. the pause picture and the banners
    a_msg::draw_banners();
    a_msg::draw_clock();
    // 25. the layers' copies to the screen, then the options light bar
    display::Clip(0, 0, sw, sh);
    crate::gui::blit_layers();
    crate::dlg::light_bar();
    #[cfg(feature = "mods")]
    crate::mods::draw(2);
}

/// A view larger than the map shows black where the map ends.
#[inline(never)]
unsafe fn off_map(sw: i32, sh: i32) {
    let (mw, mh) = e::map_size();
    if mw < crate::screen::vw() {
        display::Fill(128 + mw, 32, sw, sh - 32, 0);
    }
    if mh < crate::screen::vh() {
        display::Fill(128, 32 + mh, sw, sh - 32, 0);
    }
}

/// The speed page is in watch mode (frontend spec 4.D.4, "Watch mode on the speed page"): the watch flag is 1 and the latest view's
/// `ViewPlayer.active` of the controller is not 0 (with no view it is not).
pub unsafe fn page_watching() -> bool {
    let v = g().view;
    if v == 0 || st().watch == 0 {
        return false;
    }
    r8(v + V_PLAYERS + (r8(v + V_CONTROLLER) as usize).min(9) * P_SIZE + P_ACTIVE) != 0
}
