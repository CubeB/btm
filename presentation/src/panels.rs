//! Interface spec 4.5: the top bar, the bottom panel (with the debug panel) and the score panel.
//!
//! State lives in the region `R_UI + 0x1_0000 * K_PANELS` (`S` below). The side data is read at run time from
//! `gamedata/sidedata.tdf`, the fonts from `fonts/<font>.fnt` (fnt.rs) and the GAF frames for their sizes and offsets.

use crate::a::UI;
use crate::defs;
use crate::display;
use crate::fnt::{self, Fnt};
use crate::formats::Gaf;
use crate::mem::*;
use crate::tdf::{self, Tdf};
use crate::ui;
use crate::view::*;

/// The region of this file inside the interface part's memory (`R_UI + 0x1_0000 * k`).
const K_PANELS: usize = 11;
/// `SIM_EVENT_SCORE_FLASH` (docs/sim-events.md).
const EV_SCORE_FLASH: u32 = 14;
/// The key colour of every text of this part and the bottom panel's fore colour.
const KEY: i32 = 254;
const PANEL_FORE: i32 = 83;

// The side data's subsections (4.5, "Side data") in the order of `SUB`.
const LOGO: usize = 0;
const LOGO2: usize = 1;
const ENERGYBAR: usize = 2;
const METALBAR: usize = 3;
const ENERGYNUM: usize = 4;
const METALNUM: usize = 5;
const ENERGY0: usize = 6;
const METAL0: usize = 7;
const ENERGYMAX: usize = 8;
const METALMAX: usize = 9;
const ENERGYPRODUCED: usize = 10;
const METALPRODUCED: usize = 11;
const ENERGYCONSUMED: usize = 12;
const METALCONSUMED: usize = 13;
const UNITNAME: usize = 14;
const UNITNAME2: usize = 15;
const DAMAGEBAR: usize = 16;
const DAMAGEBAR2: usize = 17;
const UNITMETALMAKE: usize = 18;
const UNITENERGYMAKE: usize = 19;
const UNITMETALUSE: usize = 20;
const UNITENERGYUSE: usize = 21;
const MISSIONTEXT: usize = 22;
const NAME: usize = 23;
const DESCRIPTION: usize = 24;
const NSUB: usize = 25;
const SUB: [&[u8]; NSUB] = [
    b"LOGO",
    b"LOGO2",
    b"ENERGYBAR",
    b"METALBAR",
    b"ENERGYNUM",
    b"METALNUM",
    b"ENERGY0",
    b"METAL0",
    b"ENERGYMAX",
    b"METALMAX",
    b"ENERGYPRODUCED",
    b"METALPRODUCED",
    b"ENERGYCONSUMED",
    b"METALCONSUMED",
    b"UNITNAME",
    b"UNITNAME2",
    b"DAMAGEBAR",
    b"DAMAGEBAR2",
    b"UNITMETALMAKE",
    b"UNITENERGYMAKE",
    b"UNITMETALUSE",
    b"UNITENERGYUSE",
    b"MISSIONTEXT",
    b"NAME",
    b"DESCRIPTION",
];

/// The side's data (4.5, "Side data"), resolved for the viewer's side.
#[repr(C)]
struct Sd {
    /// 0 not resolved, 1 resolved, 2 the file or the side is missing (nothing is drawn)
    ok: u32,
    side: u32,
    gaf_n: u32,
    font_n: u32,
    gaf: [u8; 32],
    font: [u8; 32],
    ecol: i32,
    mcol: i32,
    yoff: i32,
    r: [[i32; 4]; NSUB],
}

/// The bottom panel's snapshot (4.5, "The change test"); every field is 32 bits and the struct has no padding, so it is
/// compared by its bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Snap {
    button: [u8; 16],
    /// Whether a gadget is hovered (one with no name is not none: the end buttons of a slider have none).
    has_button: u32,
    unit: u32,
    feature: i32,
    health: i32,
    kills: u32,
    order: u32,
    reload: [i32; 3],
    make: [u32; 4],
    target: u32,
    target_health: i32,
}

#[repr(C)]
struct S {
    /// The shown record: owner, energy, energy income, energy use, metal, metal income, metal use, energy capacity, metal
    /// capacity (the singles as their bits).
    shown: [u32; 9],
    marks: [u32; 11],
    snap_ok: u32,
    snap: Snap,
    slide: i32,
    fk: [i32; 11],
    fl: [i32; 11],
    fmark: i32,
    rank: [i32; 11],
    sd_tdf: u32,
    sd_n: u32,
    /// 0 not read, 1 read, 2 missing
    sd_state: u32,
    sd: Sd,
}

#[inline(always)]
fn st() -> &'static mut S {
    unsafe { &mut *((R_UI + 0x1_0000 * K_PANELS) as *mut S) }
}

/// `Load`: the session's start (the top bar's readout marks start at 0xFFFFFFFF, the shown record at 0).
#[inline(never)]
pub unsafe fn load() {
    let s = st();
    zero(s as *mut S as usize, core::mem::size_of::<S>());
    s.marks = [0xFFFF_FFFF; 11];
}

/// The match load (4.5, "State"): the shown energy, metal and capacities, the slide, the flashes and the panel ranks reset; the
/// owner, the incomes and uses, the marks, the snapshot and the flash mark stay. The side data is read again (the arena resets).
#[inline(never)]
pub unsafe fn match_start() {
    let s = st();
    s.shown[1] = 0;
    s.shown[4] = 0;
    s.shown[7] = 0;
    s.shown[8] = 0;
    s.slide = 0;
    s.fk = [0; 11];
    s.fl = [0; 11];
    s.rank = [0; 11];
    s.sd_state = 0;
    s.sd.ok = 0;
}

/// A sim event of the frame (`SIM_EVENT_SCORE_FLASH` while the score option is on).
#[inline(never)]
pub unsafe fn event(ev: usize, _tick: i32) {
    if crate::frame::ev_kind(ev) != EV_SCORE_FLASH || !ui::score_option() {
        return;
    }
    let k = crate::frame::ev_arg(ev, 0);
    let l = crate::frame::ev_arg(ev, 1);
    let s = st();
    if (0..11).contains(&k) {
        s.fk[k as usize] = 30;
    }
    if (0..11).contains(&l) {
        s.fl[l as usize] = 30;
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Side data.

/// The side data of the viewer's side, read when first needed after a load; None when it cannot be had.
#[inline(never)]
unsafe fn side_data(side: u32) -> Option<&'static Sd> {
    let s = st();
    if s.sd_state == 0 {
        match tdf::load_perm(b"gamedata/sidedata.tdf") {
            Some(t) => {
                s.sd_tdf = t.nodes as u32;
                s.sd_n = t.n as u32;
                s.sd_state = 1;
            }
            None => s.sd_state = 2,
        }
    }
    if s.sd_state != 1 {
        return None;
    }
    if s.sd.ok != 0 && s.sd.side == side {
        return if s.sd.ok == 1 { Some(&s.sd) } else { None };
    }
    let t = Tdf { nodes: s.sd_tdf as usize, n: s.sd_n as usize };
    let d = &mut s.sd;
    zero(d as *mut Sd as usize, core::mem::size_of::<Sd>());
    d.side = side;
    d.ok = 2;
    let sec = t.sec(0, Sb::new().s(b"SIDE").i(side as i32).bytes());
    if sec == 0 {
        return None;
    }
    let copy_name = |dst: &mut [u8; 32], key: &[u8]| -> u32 {
        let v = t.get(sec, key).unwrap_or(b"");
        let n = v.len().min(31);
        dst[..n].copy_from_slice(&v[..n]);
        n as u32
    };
    d.gaf_n = copy_name(&mut d.gaf, b"intgaf");
    d.font_n = copy_name(&mut d.font, b"font");
    d.ecol = t.int(sec, b"energycolor");
    d.mcol = t.int(sec, b"metalcolor");
    for k in 0..NSUB {
        let ss = t.sec(sec, SUB[k]);
        if ss != 0 {
            d.r[k] = [t.int(ss, b"x1"), t.int(ss, b"y1"), t.int(ss, b"x2"), t.int(ss, b"y2")];
        }
    }
    let base = match t.sec(0, b"GENERAL") {
        0 => 480,
        gs => match t.get(gs, b"baseheight") {
            Some(v) => atoi(v),
            None => 480,
        },
    };
    d.yoff = crate::screen::h().wrapping_sub(base);
    d.ok = 1;
    Some(&s.sd)
}

impl Sd {
    fn gaf(&self) -> &[u8] {
        &self.gaf[..self.gaf_n as usize]
    }
    fn font(&self) -> &[u8] {
        &self.font[..self.font_n as usize]
    }
}

/// Frame 0 of the entry of the side's panel GAF, drawn at (x, y) plus the frame's offsets; its width (0 when it cannot be drawn).
#[inline(never)]
unsafe fn panel_sprite(sd: &Sd, entry: &[u8], x: i32, y: i32) -> i32 {
    let mut p = Sb::new();
    p.s(b"anims/").lower(sd.gaf()).s(b".gaf");
    let gaf = match Gaf::open(p.bytes()) {
        Some(g) => g,
        None => return 0,
    };
    let e = match gaf.entry(entry) {
        Some(e) => e,
        None => return 0,
    };
    let f = match e.frame(&gaf, 0) {
        Some(f) => f,
        None => return 0,
    };
    p.c(b':').s(e.name()).s(b":0");
    display::Sprite(p.ptr(), x.wrapping_add(f.2), y.wrapping_add(f.3));
    f.0
}

/// The tiles of a bar: x from 129 growing by the frame's width while below W; `top` makes the first one `PANELTOP`.
#[inline(never)]
unsafe fn tiles(sd: &Sd, top: bool, y: i32) {
    let w = crate::screen::w();
    let mut x = 129;
    let mut first = top;
    let mut n = 0;
    while x < w && n < 64 {
        let fw = panel_sprite(sd, if first { b"PANELTOP" } else { b"PANELBOT" }, x, y);
        if fw <= 0 {
            break;
        }
        first = false;
        x = x.wrapping_add(fw);
        n += 1;
    }
}

/// The logo of colour `c` as a quad onto the corners (x1, y1) (x2, y2) (as the corners of the quad, both included); `inset`
/// takes the picture from (1, 1) to (w - 1, h - 1) (the score panel), else the whole frame.
#[inline(never)]
unsafe fn logo(c: i32, x1: i32, y1: i32, x2: i32, y2: i32, inset: bool) {
    let mut nb = Sb::new();
    nb.s(b"textures/logos.gaf:32xlogos:").i(c);
    let gaf = match Gaf::open(b"textures/logos.gaf") {
        Some(g) => g,
        None => return,
    };
    let f = match gaf.entry(b"32xlogos").and_then(|e| e.frame(&gaf, c as usize)) {
        Some(f) => f,
        None => return,
    };
    let (w, h) = (f.0, f.1);
    let a = tmp_alloc(64);
    let b = a + 32;
    let cv = [x1, y1, x2, y1, x2, y2, x1, y2];
    let sv = if inset { [1, 1, w - 1, 1, w - 1, h - 1, 1, h - 1] } else { [0, 0, w, 0, w, h, 0, h] };
    for k in 0..8 {
        wi32(a + k * 4, cv[k]);
        wi32(b + k * 4, sv[k]);
    }
    display::Quad(nb.ptr(), a as i32, b as i32);
}

// ---------------------------------------------------------------------------------------------------------------------
// Numbers and text.

/// The 22 singles that print a last digit one less than the nearest (5, "Exactness").
const LOW17: [u32; 22] = [
    0x6b7b8099, 0x6bc841c9, 0x6c2ea261, 0x6d402b8c, 0x703fde96, 0x712812dd, 0x7137f003, 0x72040114, 0x729a0142, 0x72f201fa, 0x74802b2f,
    0x75dbc100, 0x76004b95, 0x7612b6aa, 0x76378cd4, 0x764a99e7, 0x778958a0, 0x781bc3b5, 0x792baec8, 0x7ad69a7a, 0x7afcb0a5, 0x7f60c510,
];

/// Appends a `u128` in decimal.
#[inline(never)]
unsafe fn put_u128(sb: &mut Sb, mut v: u128) {
    let mut t = [0u8; 40];
    let mut n = 0;
    if v == 0 {
        t[0] = b'0';
        n = 1;
    }
    while v > 0 {
        t[n] = b'0' + (v % 10) as u8;
        v /= 10;
        n += 1;
    }
    while n > 0 {
        n -= 1;
        sb.c(t[n]);
    }
}

/// `%.<dec>f` (dec 0 or 1) of the single with these bits, converted to double (5, "Exactness"): the value rounded to nearest with
/// an exact tie away from zero, the sign printed apart; 17 significant digits and zeros from 10^17.
#[inline(never)]
unsafe fn put_f(sb: &mut Sb, bits: u32, dec: u32) {
    if bits >> 31 != 0 {
        sb.c(b'-');
    }
    let exp = ((bits >> 23) & 0xff) as i32;
    let man = (bits & 0x7f_ffff) as u128;
    if exp == 255 {
        sb.s(if man == 0 { b"inf" } else { b"nan" });
        return;
    }
    let (m, e) = if exp == 0 { (man, -149) } else { (man | 0x80_0000, exp - 150) };
    let scale: u128 = if dec == 0 { 1 } else { 10 };
    if e >= 0 {
        let n = m << e as u32;
        let big: u128 = 100_000_000_000_000_000;
        if n >= big {
            // the digits of n: 17 significant ones (the nearest, or one less for the 22 singles), then zeros
            let mut d = 0u32;
            let mut t = n;
            while t > 0 {
                d += 1;
                t /= 10;
            }
            let mut p: u128 = 1;
            for _ in 0..d - 17 {
                p *= 10;
            }
            let mut q = n / p;
            if (n % p) * 2 >= p {
                q += 1;
            }
            if LOW17.contains(&(bits & 0x7fff_ffff)) {
                q -= 1;
            }
            put_u128(sb, q);
            for _ in 0..d - 17 {
                sb.c(b'0');
            }
        } else {
            put_u128(sb, n);
        }
        if dec > 0 {
            sb.s(b".0");
        }
        return;
    }
    let sh = (-e) as u32;
    let num = m * scale;
    let q = if sh >= 100 { 0 } else { (num + (1u128 << (sh - 1))) >> sh };
    if dec == 0 {
        put_u128(sb, q);
    } else {
        put_u128(sb, q / 10);
        sb.c(b'.');
        sb.c(b'0' + (q % 10) as u8);
    }
}

/// A decimal text read as the nearest double (a sign, digits, a fraction); 0 for no number.
#[inline(never)]
pub(crate) fn parse_f64(s: &[u8]) -> f64 {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || (9..=13).contains(&s[i])) {
        i += 1;
    }
    let mut neg = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        neg = s[i] == b'-';
        i += 1;
    }
    let mut m: u64 = 0;
    let mut k = 0i32;
    let mut frac = false;
    while i < s.len() {
        let c = s[i];
        if c == b'.' && !frac {
            frac = true;
        } else if c.wrapping_sub(b'0') <= 9 {
            if m < 1_000_000_000_000_000_000 {
                m = m * 10 + (c - b'0') as u64;
                if frac {
                    k += 1;
                }
            } else if !frac {
                k -= 1;
            }
        } else {
            break;
        }
        i += 1;
    }
    let mut p = 1f64;
    let mut r = m as f64;
    if k >= 0 {
        for _ in 0..k.min(22) {
            p *= 10.0;
        }
        r /= p;
    } else {
        for _ in 0..(-k).min(22) {
            r *= 10.0;
        }
    }
    if neg {
        -r
    } else {
        r
    }
}

/// A `text` item in the panel font.
struct Ctx {
    font: Fnt,
    /// the font's name
    fname: &'static [u8],
    yo: i32,
}

#[inline(never)]
unsafe fn text(c: &Ctx, colour: i32, x: i32, y: i32, s: &[u8]) {
    let mut t = Sb::new();
    t.s(s);
    display::Text(cs(c.fname), colour, KEY, KEY, x, y, t.ptr());
}

unsafe fn text_sb(c: &Ctx, colour: i32, x: i32, y: i32, sb: &Sb) {
    display::Text(cs(c.fname), colour, KEY, KEY, x, y, sb.ptr());
}

/// A text centred at x (the left edge x - width / 2).
unsafe fn centred(c: &Ctx, colour: i32, x: i32, y: i32, s: &[u8]) {
    text(c, colour, x.wrapping_sub(c.font.width(s) / 2), y, s);
}

// ---------------------------------------------------------------------------------------------------------------------
// The top bar.

/// The approach from `c` to `t` (4.5, "The top bar", step 2): whole numbers, a step of an eighth of the difference, at least one.
#[inline(never)]
fn approach(c: f32, t: f32) -> f32 {
    let ci = c as i32 as i64;
    let ti = t as i32 as i64;
    let d = ti - ci;
    let mut q = d / 8;
    if q == 0 {
        q = if d > 0 {
            1
        } else if d < 0 {
            -1
        } else {
            0
        };
    }
    (ci + q) as i32 as f32
}

fn fl(b: u32) -> f32 {
    f32::from_bits(b)
}

/// The bar of a store: `r = trunc((x2 - x1) * shown / capacity + x1)`, the fill and the share mark.
#[inline(never)]
unsafe fn store_bar(sd: &Sd, k: usize, col: i32, shown: f32, cap: f32, share: f32, have: f32) {
    if !(cap > 0.0) {
        return;
    }
    let [x1, y1, x2, y2] = sd.r[k];
    let w = x2.wrapping_sub(x1) as f64;
    let r = (w * shown as f64 / cap as f64 + x1 as f64) as i32;
    display::Fill(x1, y1, r.wrapping_add(1), y2.wrapping_add(1), col);
    if share > 0.0 && have > share {
        let m = (w * share as f64 / cap as f64 + x1 as f64) as i32;
        display::Fill(m, y1, m.wrapping_add(3), y2.wrapping_add(1), UI[12] as i32);
    }
}

#[inline(never)]
unsafe fn top_bar(sd: &Sd, c: &Ctx, n: &[u32; 9], p: usize) {
    tiles(sd, true, 0);
    logo(rd_color(p), sd.r[LOGO][0], sd.r[LOGO][1], sd.r[LOGO][2], sd.r[LOGO][3], false);
    let (en, ei, eu, me, mi, mu, ec, mc) = (fl(n[1]), fl(n[2]), fl(n[3]), fl(n[4]), fl(n[5]), fl(n[6]), fl(n[7]), fl(n[8]));
    let white = UI[15] as i32;
    // energy
    store_bar(sd, ENERGYBAR, sd.ecol, en, ec, rf32(p + P_SHARE_ENERGY), rf32(p + P_ENERGY));
    text_sb(c, white, sd.r[ENERGYNUM][0], sd.r[ENERGYNUM][1], Sb::new().i(en as i32));
    text(c, white, sd.r[ENERGY0][0], sd.r[ENERGY0][1], b"0");
    max_text(c, sd.r[ENERGYMAX], ec as i32);
    let mut t = Sb::new();
    if ei > 99999.0 {
        t.i((ei as i32) / 1000).c(b'K');
    } else {
        t.i(ei as i32);
    }
    text_sb(c, UI[10] as i32, sd.r[ENERGYPRODUCED][0], sd.r[ENERGYPRODUCED][1], &t);
    let mut t = Sb::new();
    if eu < -99999.0 {
        t.i((eu as i32) / 1000).c(b'K');
    } else {
        t.i((eu as i32).wrapping_abs());
    }
    text_sb(c, UI[12] as i32, sd.r[ENERGYCONSUMED][0], sd.r[ENERGYCONSUMED][1], &t);
    // metal
    store_bar(sd, METALBAR, sd.mcol, me, mc, rf32(p + P_SHARE_METAL), rf32(p + P_METAL));
    text_sb(c, white, sd.r[METALNUM][0], sd.r[METALNUM][1], Sb::new().i(me as i32));
    text(c, white, sd.r[METAL0][0], sd.r[METAL0][1], b"0");
    max_text(c, sd.r[METALMAX], mc as i32);
    let mut t = Sb::new();
    put_f(&mut t, mi.to_bits(), 1);
    text_sb(c, UI[10] as i32, sd.r[METALPRODUCED][0], sd.r[METALPRODUCED][1], &t);
    let mut t = Sb::new();
    put_f(&mut t, (f32::from_bits(mu.to_bits() & 0x7fff_ffff)).to_bits(), 1);
    text_sb(c, UI[12] as i32, sd.r[METALCONSUMED][0], sd.r[METALCONSUMED][1], &t);
}

/// The capacity's text, its right edge at the subsection's x1.
#[inline(never)]
unsafe fn max_text(c: &Ctx, r: [i32; 4], v: i32) {
    let mut t = Sb::new();
    t.i(v);
    let x = r[0].wrapping_sub(c.font.width(t.bytes()));
    text_sb(c, UI[15] as i32, x, r[1], &t);
}

unsafe fn rd_color(p: usize) -> i32 {
    r8(p + P_COLOR) as i32
}

// ---------------------------------------------------------------------------------------------------------------------
// The bottom panel.

/// The names of the order kinds (4.5, "The bottom panel", item 4), NUL separated.
const ORDER_NAMES: &[u8] = b"Ready\0Activate\0Airstrike\0Engaging target\0Attacking\0Annihilating\0Being transported\0Nanolathing\0\
Capturing\0Decloaking\0Cloaking\0Deactivate\0Guarding\0Under construction\0Loading\0Unloading\0Unit is available\0Moving\0\
Paralyzed\0Parking\0Patrolling\0Ready with orders\0Reclaiming\0Repair patrol\0Repairing\0Resurrecting\0SELF DESTRUCT ENGAGED\0\
Standby\0Acknowledged\0Stopping\0Suppressing fire\0Teleporting\0Evading\0Under repair\0Seeking to land\0Landing\0\
Seeking to attack\0Seeking to guard\0Waiting\0Waiting for attack\0";
/// The name (an index of `ORDER_NAMES`) of each order kind.
const ORDER_KIND: [u8; 68] = [
    0, 1, 2, 3, 3, 3, 4, 4, 4, 5, 4, 6, 7, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0, 7, 16, 7, 17, 18, 19, 20, 21, 21, 22, 22, 23, 24, 24, 25, 26,
    26, 24, 27, 27, 28, 28, 29, 30, 31, 32, 12, 33, 7, 34, 35, 7, 17, 20, 14, 22, 22, 23, 24, 36, 37, 27, 15, 38, 39,
];

/// The name of the order kind, as the index in the table; 255 for a kind past the table.
fn order_idx(kind: u32) -> u32 {
    ORDER_KIND.get(kind as usize).map_or(255, |&i| i as u32)
}

#[inline(never)]
fn order_name(idx: u32) -> &'static [u8] {
    let mut k = 0;
    for part in ORDER_NAMES.split(|&c| c == 0) {
        if k == idx {
            return part;
        }
        k += 1;
    }
    b""
}

/// The row of unit `id` in the view's units.
#[inline(never)]
unsafe fn find_unit(v: usize, id: u32) -> Option<usize> {
    let n = (r32(v + V_UNIT_COUNT) as usize).min(V_UNIT_ROWS);
    for i in 0..n {
        if r16(v + V_UNITS + i * U_SIZE + U_ID) == id {
            return Some(i);
        }
    }
    None
}

#[inline(never)]
pub(crate) unsafe fn find_blip(v: usize, id: u32) -> Option<usize> {
    let n = (r32(v + V_BLIP_COUNT) as usize).min(V_UNIT_ROWS);
    for i in 0..n {
        if r16(v + V_BLIPS + i * B_SIZE + B_ID) == id {
            return Some(v + V_BLIPS + i * B_SIZE);
        }
    }
    None
}

/// The reload timer of weapon slot `k` of the unit in row `row` for the snapshot: -1 unless the slot's weapon reloads in more than
/// 30 ticks and bit 0x2 of the slot's flags is set.
#[inline(never)]
unsafe fn slot_reload(v: usize, row: usize, def: Option<&defs::UnitDef>, k: usize) -> i32 {
    let w = v + V_UNITS_MORE + row * UM_SIZE + UM_WEAPONS + k * 8;
    if r8(w + 4) & 2 == 0 {
        return -1;
    }
    let key: &[u8] = [b"weapon1", b"weapon2", b"weapon3"][k];
    let name = match def.and_then(|d| d.key(key)) {
        Some(n) => n,
        None => return -1,
    };
    if let Some((t, node)) = defs::weapon_by_name(name) {
        if let Some(rt) = t.get(node, b"reloadtime") {
            if (parse_f64(rt) * 30.0) as i32 > 30 {
                return r32(w) as i32;
            }
        }
    }
    -1
}

#[inline(never)]
unsafe fn snapshot(v: usize, viewer: u32) -> Snap {
    let mut s = Snap {
        button: [0; 16],
        has_button: crate::gui::w().hover.max(-1).wrapping_add(1).min(1) as u32,
        unit: 0,
        feature: ui::hover_feature(),
        health: 0,
        kills: 0,
        order: 0,
        reload: [-1; 3],
        make: [0; 4],
        target: 0,
        target_health: 0,
    };
    let b = ui::hover_button();
    let n = b.len().min(16);
    for i in 0..n {
        if b[i] == 0 {
            break;
        }
        s.button[i] = b[i];
    }
    if let Some(id) = ui::hover_unit() {
        s.unit = id.wrapping_add(1);
        if let Some(row) = find_unit(v, id) {
            let u = v + V_UNITS + row * U_SIZE;
            s.health = ri16(u + U_HEALTH);
            s.kills = r16(u + U_KILL_COUNT);
            s.order = order_idx(r8(u + U_ORDER_KIND));
            let def: Option<&defs::UnitDef> = defs::unit(r16(u + U_UNIT_DEF_INDEX)).map(|d| &*d);
            for k in 0..3 {
                s.reload[k] = slot_reload(v, row, def, k);
            }
            s.make = [r32(u + U_METAL_MAKE), r32(u + U_METAL_USE), r32(u + U_ENERGY_MAKE), r32(u + U_ENERGY_USE)];
            if r8(u + U_OWNER) == viewer {
                let t = first_order_target(v, u);
                s.target = t;
                if t != 0 {
                    if let Some(tr) = find_unit(v, t - 1) {
                        s.target_health = ri16(v + V_UNITS + tr * U_SIZE + U_HEALTH);
                    }
                }
            }
        }
    }
    s
}

unsafe fn snap_bytes(s: &Snap) -> &[u8] {
    core::slice::from_raw_parts(s as *const Snap as *const u8, core::mem::size_of::<Snap>())
}

/// The bar of a rectangle for `v` out of `m` (4.5, "The bar").
#[inline(never)]
unsafe fn unit_bar(sd: &Sd, c: &Ctx, k: usize, v: i32, m: i32) {
    let [x1, y1, x2, y2] = sd.r[k];
    let v = v.max(0).min(m.max(0));
    let r = if m > 0 { x1.wrapping_add(x2.wrapping_sub(x1).wrapping_mul(v) / m) } else { x1 };
    let (ya, yb) = (y1.wrapping_add(c.yo), y2.wrapping_add(c.yo));
    display::Fill(x1, ya, r.wrapping_add(1), yb.wrapping_add(1), UI[10] as i32);
    if r != x2 {
        display::Fill(r.wrapping_add(1), ya, x2.wrapping_add(1), yb.wrapping_add(1), UI[4] as i32);
    }
}

/// A unit definition's text key.
#[inline(never)]
unsafe fn dkey(d: Option<&defs::UnitDef>, k: &[u8]) -> &'static [u8] {
    match d.and_then(|d| d.key(k)) {
        Some(v) => v,
        None => b"",
    }
}

#[inline(never)]
unsafe fn dint(d: Option<&defs::UnitDef>, k: &[u8]) -> i32 {
    match d {
        Some(d) => d.int(k),
        None => 0,
    }
}

/// `+`/`-` and a value that is not above 0 as 0.
#[inline(never)]
unsafe fn make_use(c: &Ctx, sd: &Sd, k: usize, colour: i32, sign: u8, bits: u32, dec: u32) {
    let v = fl(bits);
    let b = if v > 0.0 { bits } else { 0 };
    let mut t = Sb::new();
    t.c(sign);
    put_f(&mut t, b, dec);
    text_sb(c, colour, sd.r[k][0], sd.r[k][1].wrapping_add(c.yo), &t);
}

#[inline(never)]
unsafe fn bottom_panel(sd: &Sd, c: &Ctx, v: usize, viewer: u32) {
    let h = crate::screen::h();
    tiles(sd, false, h - 32);
    let hb = ui::hover_button();
    let hb = &hb[..hb.iter().position(|&x| x == 0).unwrap_or(hb.len()).min(16)];
    // a hovered button: a unit type's name gives its cost and description; any other name gives nothing, and the unit and the
    // feature are not drawn in both cases
    if crate::gui::w().hover >= 0 {
        let mut found = None;
        if !eq_ci(hb, b"CORBUILD") {
            for i in 1..=defs::unit_count() as u32 {
                if let Some(d) = defs::unit(i) {
                    if eq_ci(d.name(), hb) {
                        found = Some(d);
                        break;
                    }
                }
            }
        }
        if let Some(d) = found {
            let d: &defs::UnitDef = d;
            let m = parse_f64(dkey(Some(d), b"buildcostmetal")) as i32;
            let e = parse_f64(dkey(Some(d), b"buildcostenergy")) as i32;
            let mut t = Sb::new();
            t.s(dkey(Some(d), b"Name")).s(b"  M:").i(m).s(b" E:").i(e);
            text_sb(c, PANEL_FORE, sd.r[NAME][0], sd.r[NAME][1].wrapping_add(c.yo), &t);
            if let Some(ds) = d.key(b"description") {
                text(c, PANEL_FORE, sd.r[DESCRIPTION][0], sd.r[DESCRIPTION][1].wrapping_add(c.yo), ds);
            }
        }
        return;
    }
    if let Some(id) = ui::hover_unit() {
        hover_unit_items(sd, c, v, viewer, id);
        return;
    }
    let f = ui::hover_feature();
    if f >= 0 && (f as usize) < crate::b::feature_count() {
        let f = f as u32;
        let dbg = ui::debug_mode();
        if crate::b::feature_int(f, b"nodisplayinfo") != 1 || dbg {
            let mut t = Sb::new();
            if dbg {
                t.s(crate::b::feature_name(f));
            } else {
                t.s(crate::b::feature_str(f, b"description").unwrap_or(b""));
            }
            if crate::b::feature_int(f, b"indestructible") != 1 {
                t.c(b' ');
                let m = crate::b::feature_int(f, b"metal");
                if m != 0 {
                    t.s(b" M:").i(m);
                }
                let e = crate::b::feature_int(f, b"energy");
                if e != 0 {
                    t.s(b" E:").i(e);
                }
            }
            text_sb(c, PANEL_FORE, sd.r[NAME][0], sd.r[NAME][1].wrapping_add(c.yo), &t);
        }
    }
}

#[inline(never)]
unsafe fn hover_unit_items(sd: &Sd, c: &Ctx, v: usize, viewer: u32, id: u32) {
    let row = find_unit(v, id);
    // a hover unit that is not in `units` is dead: the panel is its tile alone (4.5)
    if row.is_none() {
        return;
    }
    let seen = row.map_or(false, |r| r8(v + V_UNITS + r * U_SIZE + U_RELATION) & 16 == 0);
    if !seen {
        let sonar = find_blip(v, id).map_or(false, |b| r8(b + B_FLAGS) & 2 != 0);
        let s: &[u8] = if sonar { b"S: Unidentified object" } else { b"R: Unidentified object" };
        centred(c, PANEL_FORE, sd.r[UNITNAME][0], sd.r[UNITNAME][1].wrapping_add(c.yo), s);
        return;
    }
    let u = v + V_UNITS + row.unwrap_or(0) * U_SIZE;
    let defi = r16(u + U_UNIT_DEF_INDEX);
    if defi == 0 {
        return;
    }
    let def: Option<&defs::UnitDef> = defs::unit(defi).map(|d| &*d);
    let owner = r8(u + U_OWNER);
    // 1. the title
    let named = r8(v + V_GAME_TYPE) == 3 && (dint(def, b"showplayername") == 1 || dint(def, b"commander") == 1);
    let title: &[u8] = if named {
        let n = bytes(v + V_PLAYER_NAMES + (owner as usize).min(9) * 32, 32);
        &n[..n.iter().position(|&x| x == 0).unwrap_or(32)]
    } else {
        dkey(def, b"Name")
    };
    centred(c, PANEL_FORE, sd.r[UNITNAME][0], sd.r[UNITNAME][1].wrapping_add(c.yo), title);
    // 2. the health bar
    if owner == viewer || dint(def, b"hidedamage") != 1 {
        unit_bar(sd, c, DAMAGEBAR, ri16(u + U_HEALTH), dint(def, b"maxdamage"));
    }
    // 3. the owner's logo
    if owner < 10 {
        let r = sd.r[LOGO2];
        logo(rd_color(v + V_PLAYERS + owner as usize * P_SIZE), r[0], r[1].wrapping_add(c.yo), r[2], r[3].wrapping_add(c.yo), false);
    }
    // 4. the unit's own figures
    if owner == viewer || ui::debug_mode() {
        make_use(c, sd, UNITMETALMAKE, UI[10] as i32, b'+', r32(u + U_METAL_MAKE), 1);
        make_use(c, sd, UNITENERGYMAKE, UI[10] as i32, b'+', r32(u + U_ENERGY_MAKE), 0);
        make_use(c, sd, UNITMETALUSE, UI[12] as i32, b'-', r32(u + U_METAL_USE), 1);
        make_use(c, sd, UNITENERGYUSE, UI[12] as i32, b'-', r32(u + U_ENERGY_USE), 0);
        let kills = r16(u + U_KILL_COUNT);
        if r32(u + U_FLAGS) & 0x8000_0000 != 0 && kills != 0 {
            let mut t = Sb::new();
            t.i(kills as i32).s(b" kill");
            if kills >= 2 {
                t.c(b's');
            }
            if kills > 4 {
                t.s(b" - Veteran");
            }
            let r = sd.r[DAMAGEBAR];
            text_sb(c, UI[15] as i32, r[0], r[3].wrapping_add(c.yo).wrapping_add(2), &t);
        }
        let idx = order_idx(r8(u + U_ORDER_KIND));
        if idx != 255 {
            centred(c, PANEL_FORE, sd.r[MISSIONTEXT][0], sd.r[MISSIONTEXT][1].wrapping_add(c.yo), order_name(idx));
        }
    }
    // 5. a weapon being built
    let wb = r8(u + U_WEAPON_BUILD) as i32;
    if wb != 0 {
        if owner == viewer {
            centred(c, PANEL_FORE, sd.r[UNITNAME2][0], sd.r[UNITNAME2][1].wrapping_add(c.yo), b"Weapon");
            unit_bar(sd, c, DAMAGEBAR2, wb, 100);
        }
        return;
    }
    // 6. the target of the first order (4.5, item 6 of the snapshot: read from the order table, every order kind)
    let t = first_order_target(v, u);
    if t != 0 {
        let tr = match find_unit(v, t - 1) {
            Some(r) => v + V_UNITS + r * U_SIZE,
            None => return,
        };
        if r8(tr + U_RELATION) & 16 != 0 || r16(tr + U_UNIT_DEF_INDEX) == 0 {
            return;
        }
        let td: Option<&defs::UnitDef> = defs::unit(r16(tr + U_UNIT_DEF_INDEX)).map(|d| &*d);
        centred(c, PANEL_FORE, sd.r[UNITNAME2][0], sd.r[UNITNAME2][1].wrapping_add(c.yo), dkey(td, b"Name"));
        if r8(tr + U_OWNER) == viewer || dint(td, b"hidedamage") != 1 {
            unit_bar(sd, c, DAMAGEBAR2, ri16(tr + U_HEALTH), dint(td, b"maxdamage"));
        }
    }
}

/// The target of a unit's first order, an id plus one, 0 for none: `ViewOrder.target` of the order at `firstOrder`, whatever
/// `ViewUnit.orderTarget` holds (4.5, "The change test").
unsafe fn first_order_target(v: usize, u: usize) -> u32 {
    let fo = r32(u + U_FIRST_ORDER) as usize;
    if r32(u + U_ORDER_COUNT) == 0 || fo >= r32(v + V_ORDER_COUNT) as usize {
        return 0;
    }
    r16(v + V_ORDERS + fo * O_SIZE + O_TARGET)
}

/// The debug panel (4.5, "The debug panel"): the tiles and eight texts in `comix`.
#[inline(never)]
unsafe fn debug_panel(sd: &Sd, v: usize) {
    let h = crate::screen::h();
    tiles(sd, false, h - 32);
    let f = match fnt::open(b"comix") {
        Some(f) => f,
        None => return,
    };
    let c = Ctx { font: f, fname: b"comix", yo: 0 };
    let y1 = h - 1 - f.height;
    let y2 = y1 - 16;
    let gg = g();
    let mut t = Sb::new();
    t.s(b"PFSTATE 0, PFABLE 0\n");
    text_sb(&c, PANEL_FORE, 130, y1, &t);
    if let Some(id) = ui::hover_unit() {
        let (m, fo) = match find_unit(v, id) {
            Some(r) => {
                let u = v + V_UNITS + r * U_SIZE;
                (r8(u + U_MOVE_ORDER), r8(u + U_FIRE_ORDER))
            }
            None => (0, 0),
        };
        let mut t = Sb::new();
        t.s(b"MOVEORD: ").i(m as i32).s(b" FIREORD: ").i(fo as i32).c(b'\n');
        text_sb(&c, PANEL_FORE, 264, y1, &t);
    }
    let mut t = Sb::new();
    t.s(b"DELTATIME: ").i(gg.steps).c(b'\n');
    text_sb(&c, PANEL_FORE, 400, y1, &t);
    let mut t = Sb::new();
    t.s(b"GAMETIME: ").i(gg.tick).c(b'\n');
    text_sb(&c, PANEL_FORE, 520, y1, &t);
    let mut t = Sb::new();
    t.s(b"X: ").i(crate::e::scroll_x()).s(b"  Y: ").i(crate::e::scroll_y()).c(b'\n');
    text_sb(&c, PANEL_FORE, 130, y2, &t);
    // the live units of the players in the match, and the visible list
    let mut u = 0i32;
    for p in 0..10 {
        let r = v + V_PLAYERS + p * P_SIZE;
        if r8(r + P_ACTIVE) != 0 && (1..=3).contains(&r8(r + P_TYPE)) {
            u += r16(r + P_UNIT_COUNT) as i32;
        }
    }
    let mut t = Sb::new();
    t.s(b"UNITS ").i(u).c(b'\\').i(crate::a::st().vis_n as i32).c(b'\n');
    text_sb(&c, PANEL_FORE, 264, y2, &t);
    let mut t = Sb::new();
    t.s(b"PACKETS: 0 0 0\n");
    text_sb(&c, PANEL_FORE, 400, y2, &t);
    let (px, pz, _) = crate::e::cursor_world();
    let (cx, cz) = (px >> 4, pz >> 4);
    let mut t = Sb::new();
    t.s(b"XYH: ").i(cx).c(b' ').i(cz).c(b' ').i(defs::cell_h(cx, cz)).c(b'\n');
    text_sb(&c, PANEL_FORE, 520, y2, &t);
}

/// Stage 4 of the battle frame: the top bar and the bottom panel (4.5), each with its own change test.
#[inline(never)]
pub unsafe fn draw_bars() {
    let v = view();
    if v == 0 {
        return;
    }
    let viewer = r8(v + V_VIEWER);
    if viewer >= 10 {
        return;
    }
    let p = v + V_PLAYERS + viewer as usize * P_SIZE;
    let s = st();
    // the new record of the top bar
    let old = s.shown;
    let mut n = old;
    n[0] = viewer;
    n[1] = approach(fl(old[1]), rf32(p + P_ENERGY)).to_bits();
    n[4] = approach(fl(old[4]), rf32(p + P_METAL)).to_bits();
    n[7] = r32(p + P_ENERGY_CAPACITY);
    n[8] = r32(p + P_METAL_CAPACITY);
    if fl(n[1]) > fl(n[7]) {
        n[1] = n[7];
    }
    if fl(n[4]) > fl(n[8]) {
        n[4] = n[8];
    }
    let dt = r32(p + P_DISPLAY_TIMER);
    if dt != s.marks[viewer as usize] {
        s.marks[viewer as usize] = dt;
        n[2] = r32(p + P_ENERGY_INCOME);
        n[3] = r32(p + P_ENERGY_USAGE);
        n[5] = r32(p + P_METAL_INCOME);
        n[6] = r32(p + P_METAL_USAGE);
    }
    let top = n != old;
    s.shown = n;
    // the bottom panel's snapshot
    let debug = ui::debug_mode() && ui::debug_info();
    let mut bottom = false;
    if !debug {
        let snap = snapshot(v, viewer);
        // 4.6: the frames of the options menu's opening animation have the panel's tile, the screen copy follows it
        if s.snap_ok == 0 || ui::minimap_again() || snap_bytes(&snap) != snap_bytes(&s.snap) {
            s.snap = snap;
            s.snap_ok = 1;
            bottom = true;
        }
    }
    if !top && !bottom && !debug {
        return;
    }
    let sd = match side_data(r8(p + P_SIDE)) {
        Some(sd) => sd,
        None => return,
    };
    let font = match fnt::open(sd.font()) {
        Some(f) => f,
        None => return,
    };
    let c = Ctx { font, fname: sd.font(), yo: sd.yoff };
    if top {
        top_bar(sd, &c, &n, p);
    }
    if debug {
        debug_panel(sd, v);
    } else if bottom {
        bottom_panel(sd, &c, v, viewer);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The score panel.

unsafe fn counted(r: usize) -> bool {
    r8(r + P_ACTIVE) != 0
        && (1..=3).contains(&r8(r + P_TYPE))
        && !(r16(r + P_UNIT_COUNT) == 0 && r32(r + P_UNITS_CREATED) != 0)
}

/// A string of the panel in the large GAF font with the width limit 119.
unsafe fn gtext(f: &Option<crate::gaffont::GFont>, x: i32, y: i32, s: &[u8], row: i32) {
    if let Some(f) = f {
        f.draw(x, y, s, Some(119), row);
    }
}

#[inline(never)]
unsafe fn gwidth(f: &Option<crate::gaffont::GFont>, s: &[u8]) -> i32 {
    match f {
        Some(f) => f.width(s),
        None => 0,
    }
}

/// Stage 19: the score panel (4.5, "The score panel"): the decay step, the slide with its sounds, the rows and the rank command.
#[inline(never)]
pub unsafe fn draw_score_panel() {
    let v = view();
    let gg = g();
    if v == 0 || !(2..=3).contains(&r8(v + V_GAME_TYPE)) {
        return;
    }
    let s = st();
    // 1. the decay step (the flash clock counts thirtieths of a second of the frame clock)
    let clock = ((33i64 * (gg.frame as i64 - 1) * 30) / 1000).max(0) as i32;
    if s.fmark < clock {
        s.fmark = clock + 1;
        for i in 0..11 {
            s.fk[i] = (s.fk[i] - 2).max(0);
            s.fl[i] = (s.fl[i] - 2).max(0);
        }
    }
    // the panel ranks of a frame with ticks
    if gg.steps > 0 {
        for p in 0..10 {
            s.rank[p] = r8(v + V_PLAYERS + p * P_SIZE + P_RANK) as i32;
        }
    }
    // 2. the slide
    let wanted = ui::score_option() || (ui::space_held() && !ui::text_focus());
    if !wanted {
        if s.slide == 0 {
            return;
        }
        if s.slide == 125 {
            crate::request_named(b"Panel", -585);
        }
        s.slide -= (s.slide / 4).max(1);
        if s.slide <= 0 {
            s.slide = 0;
            crate::request_named(b"Options", -585);
        }
    } else if s.slide < 125 {
        if s.slide == 0 {
            crate::request_named(b"Panel", -585);
        }
        s.slide += ((125 - s.slide) / 4).max(1);
        if s.slide >= 125 {
            s.slide = 125;
            crate::request_named(b"Options", -585);
        }
    }
    // 3. the rows
    let shown = s.slide > 0;
    let l = crate::screen::w() - s.slide;
    let mut n = 0i32;
    for p in 0..10 {
        let r = v + V_PLAYERS + p * P_SIZE;
        if r8(r + P_ACTIVE) != 0 && (1..=3).contains(&r8(r + P_TYPE)) {
            n += 1;
        }
    }
    let font = if shown { crate::gaffont::font(true) } else { None };
    if shown {
        display::Fade(l, 32, l + 126, 40 * n + 47, -24);
        gtext(&font, l + 2, 32, b"Kills", 0);
        let lw = gwidth(&font, b"Losses");
        gtext(&font, l + 123 - lw, 32, b"Losses", 0);
    }
    let controller = r8(v + V_CONTROLLER) as usize;
    let cdeath = r8(v + V_COMMANDER_DEATH) == 2;
    let mut y = 47;
    let mut moved = false;
    for i in 0..n {
        let mut holder = None;
        for p in 0..10 {
            if counted(v + V_PLAYERS + p * P_SIZE) && s.rank[p] == i {
                holder = Some(p);
                break;
            }
        }
        match holder {
            Some(p) => {
                if shown {
                    let r = v + V_PLAYERS + p * P_SIZE;
                    if p == controller {
                        display::Fade(l + 4, y - 1, l + 122, y + 39, 31);
                        display::Fade(l + 4, y - 1, l + 122, y + 39, 20);
                    }
                    logo(rd_color(r), l + 7, y + 1, l + 119, y + 37, true);
                    let nm = bytes(v + V_PLAYER_NAMES + p * 32, 32);
                    gtext(&font, l + 9, y + 6, &nm[..nm.iter().position(|&x| x == 0).unwrap_or(32)], 0);
                    let (k, ls) = if cdeath { (r16(r + P_COMMANDER_KILLS), r16(r + P_COMMANDER_LOSSES)) } else { (r16(r + P_KILLS), r16(r + P_LOSSES)) };
                    let mut t = Sb::new();
                    t.i(k as i32);
                    gtext(&font, l + 9, y + 21, t.bytes(), s.fk[p]);
                    let mut t = Sb::new();
                    t.i(ls as i32);
                    let w = gwidth(&font, t.bytes());
                    gtext(&font, l + 117 - w, y + 21, t.bytes(), s.fl[p]);
                }
                y += 40;
            }
            None => {
                for q in 0..10 {
                    // "above" the gap is a higher place number; "down" is towards place 0
                    if counted(v + V_PLAYERS + q * P_SIZE) && s.rank[q] > i {
                        s.rank[q] -= 1;
                        moved = true;
                    }
                }
            }
        }
    }
    if moved {
        crate::send::header(crate::send::PLAYERS_COMPACT_RANKS, None);
    }
}

/// The screen is blank at another size: both bars are drawn whole in the next frame, the bottom one at its new place.
#[cfg(feature = "mods")]
pub unsafe fn draw_again() {
    let s = st();
    s.shown[0] = u32::MAX;
    s.snap_ok = 0;
    s.sd.ok = 0;
}
