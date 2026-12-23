//! The presentation module, as a no_std WebAssembly module: the sound part (specs/presentation-sound.md, this file) and the battle
//! view (specs/presentation-battle.md, chapters `a` to `e` and their helpers).
//!
//! The module makes the sound requests of a frame from the frame's input (the sim events, the raw input, the view and the game's
//! files) and draws the battle view of every frame that has a view. It imports every call of its manifest entry, as the ABI asks
//! (docs/module-abi.md, sections 9.1 and 17); the calls of the other parts of the module are linked by `keep_all` only.
#![no_std]
#![allow(static_mut_refs, non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

use core::ptr::{read_unaligned, read_volatile};

mod a;
mod a_dbg;
mod a_msg;
mod a_orders;
mod b;
mod c;
mod cap;
mod dlg;
mod d;
mod defs;
mod e;
mod formats;
mod fe;
mod fe_camp;
mod fe_end;
mod fe_main;
mod fe_mp;
mod fe_msg; #[cfg(feature = "mp")] mod fe_net;
mod fe_opt;
mod fe_save;
mod fe_skirm;
mod fnt;
mod frame;
mod gaffont;
mod gui;
mod gui_in;
mod fs;
mod math;
mod pic;
mod rast;
mod send;
mod screen;
mod side;
mod site;
mod mem;
mod music; #[cfg(feature = "mods")] mod mods;
mod ordercur;
mod panels;
mod radar;
mod tdf;
mod ui;
mod ui_keys;
mod ui_mouse;
mod uinfo;
mod view;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

// ---------------------------------------------------------------------------------------------------------------------
// The imports: the groups of the manifest entry `presentation`, each call as the manifest lists it.

macro_rules! zero {
    ($_a:ident) => {
        0
    };
}

macro_rules! import_group {
    ($m:ident, $name:literal, { $( $f:ident ( $($a:ident),* ) $(-> $r:ty)? ; )* }) => {
        mod $m {
            #[link(wasm_import_module = $name)]
            extern "C" {
                $( pub fn $f($($a: i32),*) $(-> $r)?; )*
            }
            /// Calls every import once, so that the linker keeps them all; never run.
            pub unsafe fn keep() {
                $( let _ = $f($(zero!($a)),*); )*
            }
        }
    };
}

import_group!(dispraw, "display", {
    FrameBegin(a, b, c);
    FrameEnd();
    Palette(a);
    TargetCreate(a, b, c);
    TargetFree(a);
    Target(a);
    Clip(a, b, c, d);
    Picture(a, b, c, d, e, f, g);
    Cursor(a, b, c);
    Sprite(a, b, c);
    SpriteOpaque(a, b, c);
    SpriteBlend(a, b, c);
    SpriteGray(a, b, c);
    SpriteShadow(a, b, c);
    SpriteLit(a, b, c, d);
    SpriteErase(a, b, c, d);
    Lens(a, b, c);
    Quad(a, b, c);
    Blit(a, b, c);
    Copy(a, b, c, d, e, f, g);
    Clear(a);
    Fill(a, b, c, d, e);
    Fade(a, b, c, d, e);
    Gray(a, b, c, d);
    Dither(a, b, c, d, e);
    Outline(a, b, c, d, e);
    OutlineLit(a, b, c, d, e);
    Line(a, b, c, d, e);
    Pixel(a, b, c);
    Circle(a, b, c, d);
    CircleDashed(a, b, c, d, e, f);
    Polygon(a, b, c);
    Text(a, b, c, d, e, f, g);
    Pixels(a, b, c);
    Terrain(a, b, c, d, e, f, g);
    Model(a);
    Cargo(a);
    Projectile(a, b, c, d, e, f, g, h);
    Debris(a, b, c, d, e, f, g, h);
    Shard(a, b, c, d, e, f, g, h, i);
    PictureFromTarget(a, b, c, d, e, f);
});


/// The display calls as the rest of the module makes them: a name or a text goes to the host spelled (spec section 2:
/// a byte below 0x21 or above 0x7e, and `%`, as `%` and two upper-case hexadecimal digits), whatever its source.
pub mod display {
    use crate::dispraw as r;
    pub use crate::dispraw::{Circle, CircleDashed, Cursor as CursorRaw, FrameBegin, FrameEnd, Palette, Pixel, Polygon};
    use crate::cap;
    /// The spelled copy of the NUL-ended string at `p` (the string itself when it needs none).
    pub unsafe fn sp(p: i32) -> i32 {
        crate::mem::spell(p)
    }
    /// Spells the names of a model item in place: its type, its model and the names of its pieces.
    unsafe fn spell_item(it: i32) {
        let w = it as usize as *mut i32;
        *w = sp(*w);
        *w.add(1) = sp(*w.add(1));
        let n = *w.add(20) as usize;
        let pcs = *w.add(21) as usize;
        for k in 0..n {
            let p = pcs + k * 60;
            let mut plain = true;
            let mut i = 0;
            while i < 32 && *((p + i) as *const u8) != 0 {
                let c = *((p + i) as *const u8);
                if c < 0x21 || c > 0x7e || c == b'%' {
                    plain = false;
                }
                i += 1;
            }
            if !plain {
                let t = crate::mem::spell(p as i32) as usize;
                let mut i = 0;
                while i < 31 && *((t + i) as *const u8) != 0 {
                    *((p + i) as *mut u8) = *((t + i) as *const u8);
                    i += 1;
                }
                *((p + i) as *mut u8) = 0;
            }
        }
    }
    pub unsafe fn Model(a: i32) { spell_item(a); r::Model(a) }
    pub unsafe fn Cargo(a: i32) { spell_item(a); r::Cargo(a) }
    pub unsafe fn TargetCreate_now(a: i32, b: i32, c: i32) { r::TargetCreate(sp(a), b, c) }
    pub unsafe fn TargetCreate(a: i32, b: i32, c: i32) { if cap::on() { return cap::rec(cap::TCREATE, [a, b, c, 0, 0, 0, 0, 0], 1) } TargetCreate_now(a, b, c) }
    pub unsafe fn TargetFree_now(a: i32) { r::TargetFree(sp(a)) }
    pub unsafe fn TargetFree(a: i32) { if cap::on() { return cap::rec(cap::TFREE, [a, 0, 0, 0, 0, 0, 0, 0], 1) } TargetFree_now(a) }
    pub unsafe fn Target_now(a: i32) { r::Target(sp(a)) }
    pub unsafe fn Target(a: i32) { if cap::on() { return cap::rec(cap::TARGET, [a, 0, 0, 0, 0, 0, 0, 0], 1) } Target_now(a) }
    pub unsafe fn Clip_now(a: i32, b: i32, c: i32, d: i32) { r::Clip(a, b, c, d) }
    pub unsafe fn Clip(a: i32, b: i32, c: i32, d: i32) { if cap::on() { return cap::rec(cap::CLIP, [a, b, c, d, 0, 0, 0, 0], 0) } Clip_now(a, b, c, d) }
    pub unsafe fn Fade_now(a: i32, b: i32, c: i32, d: i32, e: i32) { r::Fade(a, b, c, d, e) }
    pub unsafe fn Fade(a: i32, b: i32, c: i32, d: i32, e: i32) { if cap::on() { return cap::rec(cap::FADE, [a, b, c, d, e, 0, 0, 0], 0) } Fade_now(a, b, c, d, e) }
    pub unsafe fn Gray_now(a: i32, b: i32, c: i32, d: i32) { r::Gray(a, b, c, d) }
    pub unsafe fn Gray(a: i32, b: i32, c: i32, d: i32) { if cap::on() { return cap::rec(cap::GRAY, [a, b, c, d, 0, 0, 0, 0], 0) } Gray_now(a, b, c, d) }
    pub unsafe fn Fill_now(a: i32, b: i32, c: i32, d: i32, e: i32) { r::Fill(a, b, c, d, e) }
    pub unsafe fn Fill(a: i32, b: i32, c: i32, d: i32, e: i32) { if cap::on() { return cap::rec(cap::FILL, [a, b, c, d, e, 0, 0, 0], 0) } Fill_now(a, b, c, d, e) }
    pub unsafe fn Dither_now(a: i32, b: i32, c: i32, d: i32, e: i32) { r::Dither(a, b, c, d, e) }
    pub unsafe fn Dither(a: i32, b: i32, c: i32, d: i32, e: i32) { if cap::on() { return cap::rec(cap::DITHER, [a, b, c, d, e, 0, 0, 0], 0) } Dither_now(a, b, c, d, e) }
    pub unsafe fn Outline_now(a: i32, b: i32, c: i32, d: i32, e: i32) { r::Outline(a, b, c, d, e) }
    pub unsafe fn Outline(a: i32, b: i32, c: i32, d: i32, e: i32) { if cap::on() { return cap::rec(cap::OUTLINE, [a, b, c, d, e, 0, 0, 0], 0) } Outline_now(a, b, c, d, e) }
    pub unsafe fn OutlineLit_now(a: i32, b: i32, c: i32, d: i32, e: i32) { r::OutlineLit(a, b, c, d, e) }
    pub unsafe fn OutlineLit(a: i32, b: i32, c: i32, d: i32, e: i32) { if cap::on() { return cap::rec(cap::OUTLINELIT, [a, b, c, d, e, 0, 0, 0], 0) } OutlineLit_now(a, b, c, d, e) }
    pub unsafe fn Line_now(a: i32, b: i32, c: i32, d: i32, e: i32) { r::Line(a, b, c, d, e) }
    pub unsafe fn Line(a: i32, b: i32, c: i32, d: i32, e: i32) { if cap::on() { return cap::rec(cap::LINE, [a, b, c, d, e, 0, 0, 0], 0) } Line_now(a, b, c, d, e) }
    pub unsafe fn Clear_now(a: i32) { r::Clear(a) }
    pub unsafe fn Clear(a: i32) { if cap::on() { return cap::rec(cap::CLEAR, [a, 0, 0, 0, 0, 0, 0, 0], 0) } Clear_now(a) }
    pub unsafe fn PictureFromTarget_now(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) { r::PictureFromTarget(sp(a), sp(b), c, d, e, f) }
    pub unsafe fn PictureFromTarget(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) { if cap::on() { return cap::rec(cap::PFT, [a, b, c, d, e, f, 0, 0], 3) } PictureFromTarget_now(a, b, c, d, e, f) }
    pub unsafe fn Picture(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { r::Picture(sp(a), b, c, d, e, f, g) }
    pub unsafe fn Cursor(a: i32, b: i32, c: i32) { r::Cursor(if a == 0 { 0 } else { sp(a) }, b, c) }
    pub unsafe fn Sprite_now(a: i32, b: i32, c: i32) { r::Sprite(sp(a), b, c) }
    pub unsafe fn Sprite(a: i32, b: i32, c: i32) { if cap::on() { return cap::rec(cap::SP, [a, b, c, 0, 0, 0, 0, 0], 1) } Sprite_now(a, b, c) }
    pub unsafe fn SpriteOpaque(a: i32, b: i32, c: i32) { r::SpriteOpaque(sp(a), b, c) }
    pub unsafe fn SpriteBlend(a: i32, b: i32, c: i32) { r::SpriteBlend(sp(a), b, c) }
    pub unsafe fn SpriteGray(a: i32, b: i32, c: i32) { r::SpriteGray(sp(a), b, c) }
    pub unsafe fn SpriteShadow(a: i32, b: i32, c: i32) { r::SpriteShadow(sp(a), b, c) }
    pub unsafe fn SpriteLit_now(a: i32, b: i32, c: i32, d: i32) { r::SpriteLit(sp(a), b, c, d) }
    pub unsafe fn SpriteLit(a: i32, b: i32, c: i32, d: i32) { if cap::on() { return cap::rec(cap::SPLIT, [a, b, c, d, 0, 0, 0, 0], 1) } SpriteLit_now(a, b, c, d) }
    pub unsafe fn SpriteErase(a: i32, b: i32, c: i32, d: i32) { r::SpriteErase(sp(a), b, c, d) }
    // The same calls for a name the caller knows needs no spelling (`sp` would give it back as it is), without `sp`'s scan of it.
    pub unsafe fn Sprite_plain(a: i32, b: i32, c: i32) { if cap::on() { return cap::rec(cap::SP, [a, b, c, 0, 0, 0, 0, 0], 1) } r::Sprite(a, b, c) }
    pub unsafe fn SpriteBlend_plain(a: i32, b: i32, c: i32) { r::SpriteBlend(a, b, c) }
    pub unsafe fn SpriteGray_plain(a: i32, b: i32, c: i32) { r::SpriteGray(a, b, c) }
    pub unsafe fn SpriteErase_plain(a: i32, b: i32, c: i32, d: i32) { r::SpriteErase(a, b, c, d) }
    pub unsafe fn Lens(a: i32, b: i32, c: i32) { r::Lens(sp(a), b, c) }
    pub unsafe fn Quad_now(a: i32, b: i32, c: i32) { r::Quad(sp(a), b, c) }
    pub unsafe fn Quad(a: i32, b: i32, c: i32) {
        if cap::on() {
            // 16 numbers and a name: three kept calls, put together again when they are made (cap.rs)
            let d = |k: usize| crate::mem::ri32(b as usize + 4 * k);
            let e = |k: usize| crate::mem::ri32(c as usize + 4 * k);
            return cap::rec_quad([a, d(0), d(1), d(2), d(3), d(4), d(5), d(6)], [d(7), e(0), e(1), e(2), e(3), e(4), e(5), e(6)], e(7));
        }
        Quad_now(a, b, c)
    }
    pub unsafe fn Blit_now(a: i32, b: i32, c: i32) { r::Blit(sp(a), b, c) }
    pub unsafe fn Blit(a: i32, b: i32, c: i32) { if cap::on() { return cap::rec(cap::BLIT, [a, b, c, 0, 0, 0, 0, 0], 1) } Blit_now(a, b, c) }
    pub unsafe fn Copy_now(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { r::Copy(sp(a), b, c, d, e, f, g) }
    pub unsafe fn Copy(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { if cap::on() { return cap::rec(cap::COPY, [a, b, c, d, e, f, g, 0], 1) } Copy_now(a, b, c, d, e, f, g) }
    pub unsafe fn Text_now(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { r::Text(sp(a), b, c, d, e, f, sp(g)) }
    pub unsafe fn Text(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) {
        if cap::on() { return cap::rec(cap::TEXT, [a, b, c, d, e, f, g, 0], 0x41) }
        Text_now(a, b, c, d, e, f, g)
    }
    pub unsafe fn Pixels_now(a: i32, b: i32, c: i32) { r::Pixels(a, b, sp(c)) }
    pub unsafe fn Pixels(a: i32, b: i32, c: i32) { if cap::on() { return cap::rec(cap::PIXELS, [a, b, c, 0, 0, 0, 0, 0], 4) } Pixels_now(a, b, c) }
    pub unsafe fn Terrain(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32) { r::Terrain(sp(a), b, c, d, e, f, g) }
    pub unsafe fn Projectile(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) { r::Projectile(sp(a), b, c, d, e, f, g, h) }
    pub unsafe fn Debris(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32) { r::Debris(sp(a), b, c, d, e, f, g, h) }
    pub unsafe fn Shard(a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32, i: i32) {
        r::Shard(if a == 0 { 0 } else { sp(a) }, b, c, d, e, f, g, h, i)
    }
}

import_group!(sound, "sound", {
    Play(a, b, c, d, e, f);
    Loop(a, b, c, d, e, f);
    PlayFile(a, b);
    Wav(a);
    WavLoop(a);
    WavFile(a);
    StopAll();
    StopStream();
});

import_group!(interface, "interface", {
    Scroll(a, b, c);
    View(a, b);
    Select(a, b);
    Group(a, b, c);
    Groupsel(a, b, c);
    Pause(a);
    Console(a);
    StartMatch(a) -> i32;
    Speed(a);
    RestoreSpeed(a);
    LeaveMatch();
    GraphicsRuntimeTooOld() -> i32;
});

import_group!(commands, "commands", {
    Send(a, b);
});

import_group!(musicraw, "music", {
    TrackCount() -> i32;
    Playing() -> i32;
    SetCategory(a, b);
    PlayTrack(a);
    StartNarration(a);
    StopMusic();
    PauseMusic();
    ResumeMusic();
    SetMusicVolume(a);
});

import_group!(files, "files", {
    OpenRead(a) -> i32;
    Close(a) -> i32;
    Seek(a, b) -> i32;
    Tell(a) -> i32;
    Read(a, b, c) -> i32;
    Length(a) -> i32;
    LengthByName(a) -> i32;
    ReadAt(a, b, c, d) -> i32;
    MatchWildcard(a, b) -> i32;
    FindFirst(a, b, c, d) -> i32;
    FindNext(a, b) -> i32;
    FindClose(a) -> i32;
    CountDirectoryEntries(a, b) -> i32;
});

static mut KEEP: u32 = 0; #[cfg(feature = "mp")] import_group!(netlobby, "netlobby", { State(a, b) -> i32; Act(a, b, c, d, e) -> i32; ClipboardGet(a, b) -> i32; ClipboardSet(a, b) -> i32; }); // the multiplayer build only (docs/multiplayer-implementation.md, 10.3): the host program's network side, as fe_net.rs asks it
static TABLE: [unsafe extern "C" fn(); 1] = [keep_all];

unsafe extern "C" fn keep_all() {
    dispraw::keep();
    sound::keep();
    interface::keep();
    commands::keep();
    musicraw::keep();
    files::keep(); #[cfg(feature = "mp")] netlobby::keep(); #[cfg(feature = "mods")] client::keep();
}

// ---------------------------------------------------------------------------------------------------------------------
// Small helpers.

const VIEW: u32 = 0x1410_0000;
const VIEW_VIEWER: u32 = 8;
const VIEW_UNIT_COUNT: u32 = 52;
const UNIT_SIZE: u32 = 84;
const UNIT_ALIVE: u32 = 0x1000_0000;

unsafe fn rd32(a: u32) -> u32 {
    read_unaligned(a as *const u32)
}
unsafe fn rd16(a: u32) -> u32 {
    read_unaligned(a as *const u16) as u32
}
unsafe fn rd8(a: u32) -> u32 {
    *(a as *const u8) as u32
}

fn lc(c: u8) -> u8 {
    if c.wrapping_sub(b'A') < 26 {
        c + 32
    } else {
        c
    }
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| lc(*x) == lc(*y))
}

fn cut(s: &[u8], n: usize) -> &[u8] {
    &s[..s.len().min(n)]
}

fn trim(s: &[u8]) -> &[u8] {
    let mut a = 0;
    let mut b = s.len();
    while a < b && s[a] <= b' ' {
        a += 1;
    }
    while b > a && s[b - 1] <= b' ' {
        b -= 1;
    }
    &s[a..b]
}

fn atoi(s: &[u8]) -> u32 {
    let mut v = 0u32;
    for &c in s {
        if c.wrapping_sub(b'0') > 9 {
            break;
        }
        v = v.wrapping_mul(10).wrapping_add((c - b'0') as u32);
    }
    v
}

// ---------------------------------------------------------------------------------------------------------------------
// The module's own memory (specs/presentation-sound.md, section 3).

const MAX_SOUNDS: usize = 255;
const NO_SOUND: u32 = 65535;

pub(crate) static mut OPT_EFFECTS: i32 = 27;
pub(crate) static mut OPT_MODE: i32 = 1;
pub(crate) static mut OPT_SPEECH: i32 = 1;
pub(crate) static mut OPT_CHAT: i32 = 10;
pub(crate) static mut OPT_TEXT: i32 = 5;
/// The swapped digits option (interface 4.7): off at `Load`, turned on by the chat line `+switchalt`.
pub(crate) static mut SWITCHALT: bool = false;

static mut RNG: u32 = 0;

// The sound table: the strings live in a pool, an entry holds the offsets of its logical name (0 for none) and file name.
const POOL_ADDR: usize = mem::R_G + 0xc000;
static mut POOL: *mut [u8; 6144] = POOL_ADDR as *mut [u8; 6144];
static mut POOL_N: usize = 0;
const E_LOG_ADDR: usize = mem::R_G + 0xd800;
static mut E_LOG: *mut [u16; MAX_SOUNDS] = E_LOG_ADDR as *mut [u16; MAX_SOUNDS];
const E_FILE_ADDR: usize = mem::R_G + 0xdc00;
static mut E_FILE: *mut [u16; MAX_SOUNDS] = E_FILE_ADDR as *mut [u16; MAX_SOUNDS];
static mut N_ENT: usize = 0;

// The speech queue.
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct QEnt {
    unit: u32,
    def: u32,
    kind: u32,
    tick: u32,
    prio: u32,
    text: u32,
}
static mut QUEUE: [QEnt; 8] = [QEnt { unit: 0, def: 0, kind: 0, tick: 0, prio: 0, text: 0 }; 8];

/// The texts of the speech lines (`docs/sim-events.md`, "Speech line kinds" and "Speech texts"), `|` between them.
const KIND_TEXTS: &[u8] = b"||Under Attack||||Arrived|Cannot Comply|Nanolathe Complete||||||Cloaked|Visible||five|four|three|two|one|zero|Self destruct terminated";
const LINE_TEXTS: &[u8] = b"Attacking|Building|Building complete|Capture failed|Capturing|Construction stopped|Construction terminated|\
Construction terminated by hostile action|Guarding|I can't get there|I can't reach the construction site|Landing|Landing aborted|\
Landing aborted: all pads are occupied|Landing aborted: no pads available|Landing failed|Loading|Loading unit|Patrolling|\
Preparing for transport|Reclaiming|Reclamation failed|Repair aborted.|Repairing|Repair mission failed|Repairs unsuccessful.|\
Ressurection failed|Resurrection complete|Resurrection failed|Starting construction|Target area was blocked|That unit cannot be captured|\
That unit cannot be reclaimed|That unit is a cloud of vapor and cannot be captured|Transport mission failed|\
Unable to create any more units|Unable to unload unit|Unit is too heavy to transport|Unit is too large to transport|Unit repaired|\
Unloading|Unloading process is proceeding non-optimally|Waiting for target area to clear";

/// The `n`th (from 0) of the `|`-separated texts; empty when there is none.
fn nth_text(table: &'static [u8], n: usize) -> &'static [u8] {
    let mut k = 0;
    let mut from = 0;
    for i in 0..=table.len() {
        if i == table.len() || table[i] == b'|' {
            if k == n {
                return &table[from..i];
            }
            k += 1;
            from = i + 1;
        }
    }
    b""
}
static mut QLEN: usize = 0;
static mut COOLDOWN: [u32; 24] = [0; 24];
static mut LAST_SPEECH: u32 = 0;

static mut LOADED: bool = false;
static mut AT_MENUS: bool = false;
const PRIO: [u32; 24] = [0, 10, 9, 4, 4, 5, 3, 8, 3, 4, 3, 2, 7, 7, 7, 7, 4, 10, 10, 10, 10, 10, 10, 10];
const COOL: [u32; 24] = [0, 0, 20, 2, 2, 1, 4, 1, 3, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
const SLOT: [&[u8]; 24] = [
    b"", b"select", b"underattack", b"activate", b"deactivate", b"ok", b"arrived", b"cant", b"unitcomplete", b"build",
    b"repair", b"working", b"load", b"unload", b"cloak", b"uncloak", b"capture", b"count5", b"count4", b"count3",
    b"count2", b"count1", b"count0", b"canceldestruct",
];

// ---------------------------------------------------------------------------------------------------------------------
// Reading the game's files: one file open at a time, read in chunks, and a streaming reader of the TDF syntax.

static mut PATH: [u8; 128] = [0; 128];
const RBUF_ADDR: usize = mem::R_G + 0xe900;
static mut RBUF: *mut [u8; 512] = RBUF_ADDR as *mut [u8; 512];
static mut RPOS: usize = 0;
static mut RLEN: usize = 0;
static mut RH: i32 = 0;
static mut PB: i32 = -2;
static mut UNG: i32 = -2;
static mut TN: [u8; 64] = [0; 64];
static mut TK: [u8; 64] = [0; 64];
static mut TV: [u8; 64] = [0; 64];
const FD_ADDR: usize = mem::R_G + 0xe000;
static mut FD: *mut [u8; 700] = FD_ADDR as *mut [u8; 700];

/// Writes `a` then `b` and a NUL in PATH and returns its address.
unsafe fn set_path(a: &[u8], b: &[u8]) -> i32 {
    let mut n = 0;
    for &c in a.iter().chain(b.iter()) {
        if n < PATH.len() - 1 {
            PATH[n] = c;
            n += 1;
        }
    }
    PATH[n] = 0;
    PATH.as_ptr() as i32
}

unsafe fn rd_open(path: i32) -> bool {
    RH = files::OpenRead(path);
    RPOS = 0;
    RLEN = 0;
    PB = -2;
    UNG = -2;
    RH != 0
}

unsafe fn rd_close() {
    if RH != 0 {
        files::Close(RH);
        RH = 0;
    }
}

unsafe fn raw() -> i32 {
    if PB != -2 {
        let c = PB;
        PB = -2;
        return c;
    }
    if RPOS >= RLEN {
        if RH == 0 {
            return -1;
        }
        let n = files::Read(RH, (*RBUF).as_mut_ptr() as i32, (*RBUF).len() as i32);
        if n <= 0 {
            RPOS = 0;
            RLEN = 0;
            return -1;
        }
        RLEN = n as usize;
        RPOS = 0;
    }
    let c = (*RBUF)[RPOS];
    RPOS += 1;
    c as i32
}

/// The next byte with the comments (`//` to the end of the line and `/* */`) taken out.
unsafe fn getc() -> i32 {
    let c = raw();
    if c != b'/' as i32 {
        return c;
    }
    let n = raw();
    if n == b'/' as i32 {
        loop {
            let d = raw();
            if d < 0 {
                return -1;
            }
            if d == 10 {
                return 10;
            }
        }
    }
    if n == b'*' as i32 {
        let mut prev = 0;
        loop {
            let d = raw();
            if d < 0 {
                return -1;
            }
            if prev == b'*' as i32 && d == b'/' as i32 {
                return 32;
            }
            prev = d;
        }
    }
    PB = n;
    c
}

unsafe fn pc() -> i32 {
    if UNG != -2 {
        let c = UNG;
        UNG = -2;
        return c;
    }
    getc()
}

unsafe fn skip_ws() -> i32 {
    loop {
        let c = pc();
        if c < 0 || c > 32 {
            return c;
        }
    }
}

const EV_OPEN: u8 = 0;
const EV_FIELD: u8 = 1;
const EV_CLOSE: u8 = 2;

type Cb<'a> = &'a mut dyn FnMut(u8, usize, &[u8], &[u8]) -> bool;

unsafe fn slice(p: &'static mut [u8; 64], n: usize) -> &'static [u8] {
    core::slice::from_raw_parts(p.as_ptr(), n)
}

/// Reads the open file as a TDF file: `[name] { key=value; [inner] { ... } }`. The callback gets the event, the depth
/// (1 inside a record of the file, 2 inside one of its sections), and the name, or the key and the value; it returns
/// false to stop. The file is closed at the end.
unsafe fn tdf(cb: Cb) {
    let mut depth = 0usize;
    'outer: loop {
        let c = skip_ws();
        if c < 0 {
            break;
        }
        let c = c as u8;
        match c {
            b'[' => {
                let mut n = 0;
                loop {
                    let d = pc();
                    if d < 0 || d == b']' as i32 {
                        break;
                    }
                    if n < TN.len() {
                        TN[n] = d as u8;
                        n += 1;
                    }
                }
                let d = skip_ws();
                if d == b'{' as i32 {
                    depth += 1;
                    if !cb(EV_OPEN, depth, trim(slice(&mut TN, n)), &[]) {
                        break 'outer;
                    }
                } else {
                    UNG = d;
                }
            }
            b'{' => depth += 1,
            b'}' => {
                if depth > 0 {
                    if !cb(EV_CLOSE, depth, &[], &[]) {
                        break 'outer;
                    }
                    depth -= 1;
                }
            }
            b';' => {}
            _ => {
                TK[0] = c;
                let mut kn = 1;
                let term;
                loop {
                    let d = pc();
                    if d < 0 {
                        term = -1;
                        break;
                    }
                    let d8 = d as u8;
                    if d8 == b'=' || d8 == b';' || d8 == b'}' || d8 == b'{' || d8 == b'[' {
                        term = d;
                        break;
                    }
                    if kn < TK.len() {
                        TK[kn] = d8;
                        kn += 1;
                    }
                }
                if term == b'=' as i32 {
                    let mut vn = 0;
                    loop {
                        let d = pc();
                        if d < 0 || d == b';' as i32 {
                            break;
                        }
                        if d == b'}' as i32 {
                            UNG = d;
                            break;
                        }
                        if vn < TV.len() {
                            TV[vn] = d as u8;
                            vn += 1;
                        }
                    }
                    if !cb(EV_FIELD, depth, trim(slice(&mut TK, kn)), trim(slice(&mut TV, vn))) {
                        break 'outer;
                    }
                } else if term == b'}' as i32 || term == b'{' as i32 || term == b'[' as i32 {
                    UNG = term;
                }
            }
        }
    }
    rd_close();
}

/// Opens `dir` + `name` and reads it as a TDF file; false when it is missing.
unsafe fn tdf_file(dir: &[u8], name: &[u8], cb: Cb) -> bool {
    if !rd_open(set_path(dir, name)) {
        return false;
    }
    tdf(cb);
    true
}

// ---------------------------------------------------------------------------------------------------------------------
// The sound table (section 4.3).

unsafe fn pool_add(s: &[u8]) -> u16 {
    if POOL_N == 0 {
        POOL_N = 1;
    }
    if POOL_N + s.len() + 1 > (*POOL).len() {
        return 0;
    }
    let off = POOL_N;
    for (i, &c) in s.iter().enumerate() {
        (*POOL)[off + i] = c;
    }
    (*POOL)[off + s.len()] = 0;
    POOL_N += s.len() + 1;
    off as u16
}

unsafe fn pstr(off: u16) -> &'static [u8] {
    let p = (*POOL).as_ptr().add(off as usize);
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    core::slice::from_raw_parts(p, n)
}

unsafe fn find_logical(name: &[u8]) -> Option<usize> {
    let name = cut(name, 32);
    (0..N_ENT).find(|&i| (*E_LOG)[i] != 0 && eq_ci(pstr((*E_LOG)[i]), name))
}

unsafe fn find_file(name: &[u8]) -> Option<usize> {
    let name = cut(name, 32);
    (0..N_ENT).find(|&i| eq_ci(pstr((*E_FILE)[i]), name))
}

unsafe fn add_entry(logical: Option<&[u8]>, file: &[u8]) {
    if N_ENT >= MAX_SOUNDS {
        return;
    }
    let l = match logical {
        Some(n) => pool_add(cut(n, 32)),
        None => 0,
    };
    let f = pool_add(cut(file, 32));
    if f == 0 || (logical.is_some() && l == 0) {
        return;
    }
    (*E_LOG)[N_ENT] = l;
    (*E_FILE)[N_ENT] = f;
    N_ENT += 1;
}

/// Step 1 of the table: the named sounds of gamedata\allsound.tdf.
unsafe fn build_named() {
    let mut name = [0u8; 33];
    let mut nlen = 0usize;
    let mut file = [0u8; 33];
    let mut flen = 0usize;
    let mut has = false;
    tdf_file(b"gamedata\\", b"allsound.tdf", &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => {
                    let a = cut(a, 32);
                    name[..a.len()].copy_from_slice(a);
                    nlen = a.len();
                    has = false;
                }
                EV_FIELD => {
                    if eq_ci(a, b"sound") {
                        let b = cut(b, 32);
                        file[..b.len()].copy_from_slice(b);
                        flen = b.len();
                        has = true;
                    }
                }
                _ => {
                    if has && find_logical(&name[..nlen]).is_none() {
                        add_entry(Some(&name[..nlen]), &file[..flen]);
                    }
                }
            }
        }
        true
    });
}

/// The directory entry's name, from the record FindFirst or FindNext filled (`docs/module-abi.md`, "The find record": five 32-bit
/// words, the attributes first, then the NUL-ended name at byte 20). A directory is no file.
unsafe fn fd_name() -> Option<&'static [u8]> {
    let fd = (*FD).as_ptr() as usize;
    if rd32(fd as u32) & 0x10 != 0 {
        return None;
    }
    let name = mem::cstr_at(fd + 20);
    if name.is_empty() || name.len() > 63 {
        None
    } else {
        Some(name)
    }
}

unsafe fn fd_clear() {
    for b in (*FD).iter_mut() {
        *b = 0;
    }
}

/// Step 2 of the table: the weapons' sounds, from weapons\*.tdf in the order of the files listing.
unsafe fn build_weapons() {
    fd_clear();
    let h = files::FindFirst(set_path(b"weapons\\*.tdf", b""), (*FD).as_ptr() as i32, -1, 1);
    if h < 0 {
        return;
    }
    loop {
        if let Some(name) = fd_name() {
            let mut nm = [0u8; 64];
            nm[..name.len()].copy_from_slice(name);
            weapon_file(&nm[..name.len()]);
        }
        fd_clear();
        if files::FindNext(h, (*FD).as_ptr() as i32) != 0 {
            break;
        }
    }
    files::FindClose(h);
}

unsafe fn weapon_file(name: &[u8]) {
    const KEYS: [&[u8]; 3] = [b"soundstart", b"soundhit", b"soundwater"];
    let mut f = [[0u8; 33]; 3];
    let mut fl = [0usize; 3];
    let mut has = [false; 3];
    tdf_file(b"weapons\\", name, &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => has = [false; 3],
                EV_FIELD => {
                    for k in 0..3 {
                        if eq_ci(a, KEYS[k]) {
                            let b = cut(b, 32);
                            f[k][..b.len()].copy_from_slice(b);
                            fl[k] = b.len();
                            has[k] = true;
                        }
                    }
                }
                _ => {
                    for k in 0..3 {
                        if has[k] && find_file(&f[k][..fl[k]]).is_none() {
                            add_entry(None, &f[k][..fl[k]]);
                        }
                    }
                }
            }
        }
        true
    });
}

// ---------------------------------------------------------------------------------------------------------------------
// Requests (sections 4.2 and 4.5).

unsafe fn gates() -> bool {
    OPT_EFFECTS != 0 && OPT_MODE != 0
}

unsafe fn request(idx: usize, vol: i32, has_pos: i32, x: i32, y: i32, z: i32) {
    if idx >= N_ENT || !gates() {
        return;
    }
    let off = if (*E_LOG)[idx] != 0 { (*E_LOG)[idx] } else { (*E_FILE)[idx] };
    let name = (*POOL).as_ptr().add(off as usize) as i32;
    if cap::on() {
        return cap::rec(cap::PLAY, [name, vol, has_pos, x, y, z, 0, 0], 1);
    }
    sound::Play(name, vol, has_pos, x, y, z);
}

pub(crate) unsafe fn request_loop_named(name: &[u8], vol: i32) {
    if let Some(i) = find_logical(name) {
        if i < N_ENT && gates() {
            let off = if (*E_LOG)[i] != 0 { (*E_LOG)[i] } else { (*E_FILE)[i] };
            sound::Loop((*POOL).as_ptr().add(off as usize) as i32, vol, 0, 0, 0, 0);
        }
    }
}

/// `StopAll` (the options page, frontend spec 4.D.5), kept with the pass's other calls while a pass is captured.
pub(crate) unsafe fn stop_all() {
    if cap::on() {
        return cap::rec(cap::STOPALL, [0; 8], 0);
    }
    sound::StopAll();
}

/// The sound page's `TEST` (frontend spec 4.D.5): `PlayFile` of the raw path `sounds\explode.wav` at -585, under the gates.
pub(crate) unsafe fn play_test_file() {
    if !gates() {
        return;
    }
    let name = b"sounds\\explode.wav\0";
    if cap::on() {
        return cap::rec(cap::PLAYFILE, [name.as_ptr() as i32, -585, 0, 0, 0, 0, 0, 0], 1);
    }
    sound::PlayFile(name.as_ptr() as i32, -585);
}

pub(crate) unsafe fn request_named(name: &[u8], vol: i32) {
    if let Some(i) = find_logical(name) {
        request(i, vol, 0, 0, 0, 0);
    }
}

/// A sound asked for by its name as the table holds it: a logical name, else a file's (the weapons' and the explosions' sounds have no
/// logical name in the sound spec's table).
pub(crate) unsafe fn request_file_named(name: &[u8], vol: i32) {
    if let Some(i) = find_logical(name).or_else(|| find_file(name)) {
        request(i, vol, 0, 0, 0, 0);
    }
}

unsafe fn sound_at(idx: u32, args: u32) {
    let viewer = rd8(VIEW + VIEW_VIEWER);
    if idx == NO_SOUND || idx as usize >= N_ENT || !gates() {
        return;
    }
    let set = rd32(args + 16);
    if viewer >= 32 || (set >> viewer) & 1 == 0 {
        return;
    }
    let px = (rd32(args + 4) as i32) >> 16;
    let py = (rd32(args + 8) as i32) >> 16;
    let pz = (rd32(args + 12) as i32) >> 16;
    if OPT_MODE == 2 {
        request(idx as usize, -585, 1, px - e::scroll_x() - screen::vw() / 16 / 2 * 16, 0, e::scroll_y() + screen::vh() / 16 / 2 * 16 + (py >> 1) - pz);
    } else {
        let (sx, sz) = (e::scroll_x(), e::scroll_y());
        let off = sx > px || sz > pz || sx + screen::vw() < px || sz + screen::vh() < pz;
        request(idx as usize, if off { -1585 } else { -585 }, 0, 0, 0, 0);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Unit speech (section 4.6).

static mut BASE: u32 = 0;

/// A draw from the view stream: its value, counted for the `View` record of the tick that is being stepped (or the next one).
pub(crate) unsafe fn draw() -> u32 {
    RNG = RNG.wrapping_mul(214013).wrapping_add(2531011);
    let r = (RNG >> 16) & 0x7fff;
    let gg = mem::g();
    gg.draws += 1;
    gg.last_draw = r;
    r
}

/// The address of the view's unit with this id, or 0.
unsafe fn find_unit(view: u32, id: u32) -> u32 {
    if view == 0 {
        return 0;
    }
    let n = rd32(view + VIEW_UNIT_COUNT);
    let mut lo = 0u32;
    let mut hi = n;
    while lo < hi {
        let mid = (lo + hi) / 2;
        let u = view + view::V_UNITS as u32 + mid * UNIT_SIZE;
        let uid = rd16(u);
        if uid == id {
            return u;
        }
        if uid < id {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    0
}

unsafe fn on_screen(u: u32) -> bool {
    a::was_visible(rd16(u))
}

const CACHE_N: usize = 48;
#[derive(Clone, Copy)]
struct CacheEnt {
    cat: u16,
    kind: u8,
    n: u16,
    s: u8,
}
static mut CACHE: [CacheEnt; CACHE_N] = [CacheEnt { cat: 0, kind: 0, n: 0, s: 0 }; CACHE_N];
static mut CACHE_NEXT: usize = 0;
/// The category record of each unit definition, plus one; 0 for not resolved yet.
static mut DEFCAT: [u16; UD_MAX + 1] = [0; UD_MAX + 1];
static mut CAT_NAME: [u8; 40] = [0; 40];
/// What the unit definition's file says besides the category: 1 resolved, plus 1 for a builder; 0 not resolved yet.

/// Byte offset of `PresentationLoad.map` (seven ints before it, interfaces/presentation.h).
const LOAD_MAP_OFFSET: usize = 28;
const UD_MAX: usize = crate::defs::MAX_DEFS;

/// The `soundcategory` field of the unit definition with this index (4.C.3's unit type table).
unsafe fn unit_category(def: u32) -> Option<usize> {
    let u = defs::unit(def)?;
    let v = u.key(b"soundcategory")?;
    let b = cut(v, 38);
    CAT_NAME[..b.len()].copy_from_slice(b);
    Some(b.len())
}

/// The record of gamedata\sound.tdf that is the sound category of the unit definition.
unsafe fn category_of(def: u32) -> u32 {
    if (def as usize) < DEFCAT.len() && DEFCAT[def as usize] != 0 {
        return DEFCAT[def as usize] as u32 - 1;
    }
    let rec = match unit_category(def) {
        None => 0,
        Some(len) => {
            let mut nm = [0u8; 40];
            nm[..len].copy_from_slice(&CAT_NAME[..len]);
            let nm = &nm[..len];
            let mut idx = 0u32;
            let mut found = None;
            tdf_file(b"gamedata\\", b"sound.tdf", &mut |ev, depth, a, _| {
                if ev == EV_OPEN && depth == 1 {
                    if eq_ci(a, nm) {
                        found = Some(idx);
                        return false;
                    }
                    idx += 1;
                }
                true
            });
            match found {
                Some(i) => i,
                None => atoi(nm),
            }
        }
    };
    if (def as usize) < DEFCAT.len() {
        DEFCAT[def as usize] = (rec + 1) as u16;
    }
    rec
}

/// `slot` followed by a number: the index of the file of the field, 0 for `slot` alone.
fn slot_index(key: &[u8], slot: &[u8]) -> Option<usize> {
    if key.len() < slot.len() || !eq_ci(&key[..slot.len()], slot) {
        return None;
    }
    let rest = &key[slot.len()..];
    if rest.is_empty() {
        return Some(0);
    }
    if rest.len() > 4 || rest[0] == b'0' || rest.iter().any(|c| c.wrapping_sub(b'0') > 9) {
        return None;
    }
    Some(atoi(rest) as usize)
}

/// Reads the name of file `j` of a line kind in a category record into `name` (zero-ended); false when it is missing.
unsafe fn file_name(cat: u32, kind: usize, j: usize, name: &mut [u8; 32]) -> bool {
    let mut cur = 0u32;
    let mut inrec = false;
    let mut found = false;
    tdf_file(b"gamedata\\", b"sound.tdf", &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => {
                    inrec = cur == cat;
                    cur += 1;
                }
                EV_FIELD => {
                    if inrec && slot_index(a, SLOT[kind]) == Some(j) {
                        let b = cut(b, 31);
                        *name = [0; 32];
                        name[..b.len()].copy_from_slice(b);
                        found = true;
                    }
                }
                _ => {
                    if inrec {
                        return false;
                    }
                }
            }
        }
        true
    });
    found
}

/// The first file index and the count of files of a line kind in a category record.
unsafe fn category_files(cat: u32, kind: usize) -> CacheEnt {
    for e in CACHE.iter() {
        if e.cat == cat as u16 && e.kind == kind as u8 {
            return *e;
        }
    }
    let mut ent = CacheEnt { cat: cat as u16, kind: kind as u8, n: 0, s: 0 };
    let mut scratch = [0u8; 32];
    // `<name>` when the field exists, else the run `<name>1`, `<name>2`, ...
    let st = if file_name(cat, kind, 0, &mut scratch) { 0 } else { 1 };
    let mut n = 0;
    while n < 0xffff && file_name(cat, kind, st + n, &mut scratch) {
        n += 1;
    }
    ent.n = n as u16;
    ent.s = st as u8;
    CACHE[CACHE_NEXT] = ent;
    CACHE_NEXT = (CACHE_NEXT + 1) % CACHE_N;
    ent
}

static mut WAVNAME: [u8; 48] = [0; 48];

/// The file `i` of a category's line kind: its name with `.WAV`, in WAVNAME; its count of files.
unsafe fn category_file(cat: u32, kind: usize, r: u32) -> (u32, bool) {
    let ent = category_files(cat, kind);
    let n = ent.n as u32;
    if n == 0 {
        return (0, false);
    }
    let i = ((r as u64 * n as u64) / 32768) as usize;
    let mut name = [0u8; 32];
    file_name(cat, kind, i + ent.s as usize, &mut name);
    let mut l = 0;
    while l < 32 && name[l] != 0 && name[l] != b'.' {
        WAVNAME[l] = name[l];
        l += 1;
    }
    for (k, &c) in b".WAV\0".iter().enumerate() {
        WAVNAME[l + k] = c;
    }
    (n, true)
}

/// The text of file `j` of a line kind in a category record (`<slot>[j]text`); empty when missing.
unsafe fn file_text(cat: u32, kind: usize, j: usize, out: &mut [u8; 64]) -> usize {
    let mut cur = 0u32;
    let mut inrec = false;
    let mut len = 0usize;
    tdf_file(b"gamedata\\", b"sound.tdf", &mut |ev, depth, a, b| {
        if depth == 1 {
            match ev {
                EV_OPEN => {
                    inrec = cur == cat;
                    cur += 1;
                }
                EV_FIELD => {
                    if inrec && a.len() > 4 && eq_ci(&a[a.len() - 4..], b"text") && slot_index(&a[..a.len() - 4], SLOT[kind]) == Some(j) {
                        let b = cut(b, 63);
                        out[..b.len()].copy_from_slice(b);
                        len = b.len();
                    }
                }
                _ => {
                    if inrec {
                        return false;
                    }
                }
            }
        }
        true
    });
    len
}

/// Plays a speech line: one draw, then the sound when `with_sound` and the settings allow it, and the text.
unsafe fn play_line(e: QEnt, with_sound: bool, tick: u32) {
    let mut e = e;
    if e.def == 0 {
        let u = find_unit(mem::g().view as u32, e.unit);
        if u != 0 {
            e.def = rd16(u + 2);
        } else if let Some((d, _)) = find_prev(e.unit) {
            e.def = d;
        }
    }
    let r = draw();
    let k = e.kind as usize;
    let cat = category_of(e.def);
    let (n, ok) = category_file(cat, k, r);
    if with_sound && OPT_SPEECH != 0 && (e.prio as i32) > 10 - OPT_CHAT && n != 0 && ok {
        if gates() {
            sound::PlayFile(WAVNAME.as_ptr() as i32, -585);
        }
        COOLDOWN[k] = tick.wrapping_add(30 * COOL[k]);
    }
    if (e.prio as i32) > 10 - OPT_TEXT {
        // the line's own text (its event's, else its kind's), else text `i` of the category's files
        let mut text = [0u8; 64];
        let own = if e.text > 0 { nth_text(LINE_TEXTS, e.text as usize - 1) } else { nth_text(KIND_TEXTS, k) };
        let mut len = own.len().min(63);
        text[..len].copy_from_slice(&own[..len]);
        if len == 0 && n != 0 {
            let ent = category_files(cat, k);
            let i = ((r as u64 * n as u64) / 32768) as usize;
            len = file_text(cat, k, i + ent.s as usize, &mut text);
        }
        // the unit is alive for the line of the speech step as the frame before left it (the ticks of the frame come after the step:
        // `eight-full-moon` frame 8024, where the speaker dies at tick 8021 and its line still shows); a line played at an event is
        // tested in this frame's view
        let v = mem::g().view as u32;
        let u = find_unit(v, e.unit);
        let alive = if IN_STEP {
            matches!(find_prev(e.unit), Some((_, true))) || (u != 0 && rd32(u + 8) & UNIT_ALIVE != 0 && find_prev(e.unit).is_none())
        } else {
            u != 0 && rd32(u + 8) & UNIT_ALIVE != 0
        };
        if len > 0 && alive {
            a::speech_message(e.def, e.unit as i32, &text[..len], tick as i32);
        }
    }
}

unsafe fn queue_line(unit: u32, def: u32, kind: u32, tick: u32, text: u32) {
    let k = kind as usize;
    if tick < COOLDOWN[k] {
        return;
    }
    for i in 0..QLEN {
        if QUEUE[i].kind == kind {
            return;
        }
    }
    if QLEN == 8 {
        let last = QUEUE[7];
        QLEN = 7;
        play_line(last, false, tick);
    }
    let prio = PRIO[k];
    let mut at = QLEN;
    for i in 0..QLEN {
        if QUEUE[i].prio < prio {
            at = i;
            break;
        }
    }
    let mut i = QLEN;
    while i > at {
        QUEUE[i] = QUEUE[i - 1];
        i -= 1;
    }
    QUEUE[at] = QEnt { unit, def, kind, tick, prio, text };
    QLEN += 1;
}

unsafe fn remove_unit(unit: u32) {
    let mut w = 0;
    for i in 0..QLEN {
        if QUEUE[i].unit != unit {
            QUEUE[w] = QUEUE[i];
            w += 1;
        }
    }
    QLEN = w;
}

static mut IN_STEP: bool = false;

unsafe fn speech_step(tick: u32) {
    if QLEN == 0 {
        return;
    }
    let first = QUEUE[0];
    for i in 1..QLEN {
        QUEUE[i - 1] = QUEUE[i];
    }
    QLEN -= 1;
    let with_sound = tick >= LAST_SPEECH.wrapping_add(30);
    if with_sound {
        LAST_SPEECH = tick;
    }
    IN_STEP = true;
    play_line(first, with_sound, tick);
    IN_STEP = false;
}

// ---------------------------------------------------------------------------------------------------------------------
// What the battle part reads of the interface part's state (ui.rs).

pub(crate) unsafe fn sel_has(id: u32) -> bool {
    ui::sel_has(id)
}

/// The commander focus's selection (4.E.7): the interface clears the selection and selects that unit alone.
pub(crate) unsafe fn select_only(id: u32) {
    ui::focus_commander_select(id);
}

pub(crate) unsafe fn shift_held() -> bool {
    ui::shift_held()
}

pub(crate) unsafe fn primary_selected() -> Option<u32> {
    ui::primary_selected()
}

pub(crate) unsafe fn hovered_unit() -> Option<u32> {
    ui::hover_unit()
}

/// The number the group digit of a unit shows in a frame whose squad key decided it (4.9).
pub(crate) unsafe fn group_of(id: u32) -> Option<u32> {
    ui_keys::group_of(id)
}

/// The select speech of a unit that a click or a box selected (4.7): kind 1, with the tick counter of the pass.
pub(crate) unsafe fn queue_select(id: u32, tick: u32) {
    let view = mem::g().view as u32;
    if view == 0 {
        return;
    }
    let u = find_unit(view, id);
    if u == 0 || rd8(u + 4) != rd8(view + VIEW_VIEWER) || rd32(u + 8) & UNIT_ALIVE == 0 || rd32(u + 8) & 0x4000 != 0 {
        return;
    }
    queue_line(id, rd16(u + 2), 1, tick, 0);
}

// The build queue of a factory of the controller's: a queue order that has appeared since the last frame asks for the
// "addbuild" sound, except where a click of the build menu has asked for it already.
const VIEW_ORDER_COUNT: u32 = 60;
const ORDER_SIZE: u32 = 24;
const ORDER_QUEUE_BUILD: u32 = 12;
static mut SCAN_TICK: u32 = 0;
static mut SCAN_SEEN: bool = false;
static mut CLICK_ADDS: [u32; 8] = [0; 8];

unsafe fn note_click_add(tick: u32) {
    let mut at = 0;
    for i in 0..CLICK_ADDS.len() {
        if CLICK_ADDS[i] == 0 {
            at = i;
            break;
        }
    }
    CLICK_ADDS[at] = tick + 1;
}

unsafe fn new_build_orders(view: u32, tick: u32) {
    let n = rd32(view + VIEW_ORDER_COUNT).min(view::V_ORDER_ROWS as u32);
    let prev = SCAN_TICK;
    let seen = SCAN_SEEN;
    SCAN_TICK = tick;
    SCAN_SEEN = true;
    if !seen {
        return;
    }
    for i in 0..n {
        let o = view + view::V_ORDERS as u32 + i * ORDER_SIZE;
        if rd8(o) != ORDER_QUEUE_BUILD {
            continue;
        }
        let created = rd32(o + 8);
        if created <= prev || created > tick {
            continue;
        }
        let mut explained = false;
        for k in 0..CLICK_ADDS.len() {
            let t = CLICK_ADDS[k];
            if t != 0 && t + 2 >= created + 1 && t <= created + 3 {
                CLICK_ADDS[k] = 0;
                explained = true;
                break;
            }
        }
        if !explained {
            request_named(b"addbuild", -585);
        }
    }
    for k in 0..CLICK_ADDS.len() {
        if CLICK_ADDS[k] != 0 && CLICK_ADDS[k] + 6 < tick {
            CLICK_ADDS[k] = 0;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The events of a frame (section 4.4).

pub(crate) unsafe fn sound_event(ev: usize) {
    let view = mem::g().view as u32;
    let ev = ev as u32;
    let tick = rd32(ev);
    let kind = rd16(ev + 4);
    let flags = rd16(ev + 6);
    let args = ev + 8;
    let a0 = rd32(args);
    match kind {
        1 => {
            let k = rd32(args + 4);
            let text = rd32(args + 8);
            if k == 0 || k > 23 || text > 43 {
                return;
            }
            if view == 0 {
                // the match load's events (tick 0, a frame with no view): queued, their unit is looked up when they play
                queue_line(a0, 0, k, tick, text);
                return;
            }
            // an event of step 0 (raised before the frame's ticks) takes its unit in the earlier frame's view first, then in this one's
            // (4.D.1); an event of one of the ticks, in this frame's view
            if (tick as i32) <= mem::g().base {
                if let Some((def, alive, owner)) = find_prev_row(a0) {
                    if !alive || owner != rd8(view + VIEW_VIEWER) {
                        return;
                    }
                    if flags & 1 != 0 && a::was_visible(a0) {
                        return;
                    }
                    queue_line(a0, def, k, tick, text);
                    return;
                }
            }
            let u = find_unit(view, a0);
            if u == 0 || rd8(u + 4) != rd8(view + VIEW_VIEWER) || rd32(u + 8) & UNIT_ALIVE == 0 {
                return;
            }
            if flags & 1 != 0 && on_screen(u) {
                return;
            }
            queue_line(a0, rd16(u + 2), k, tick, text);
        }
        2 => match a0 {
            0 => request_named(b"Victory Condition", -585),
            1 => request_named(b"treeburn", -585),
            _ => {}
        },
        13 => {
            // the draw of the announcement is made by the particle part (4.D.3)
            request_named(b"MessageArrived", -585);
        }
        22 => {
            if view != 0 && a0 < 10 && rd8(view + 104 + a0 * 104) != 0 {
                request_named(b"MessageArrived", -585);
            }
        }
        23 => {
            if view != 0 && a0 == rd8(view + VIEW_VIEWER) {
                let add = (rd32(args + 4) as i32) > 0;
                request_named(if add { b"addbuild" } else { b"subbuild" }, -585);
                note_click_add(tick);
            }
        }
        30 => sound_at(a0, args),
        31 => match a0 {
            0 => sound_at_name(b"Victory Condition", args),
            1 => sound_at_name(b"treeburn", args),
            _ => {}
        },
        32 => remove_unit(a0),
        _ => {}
    }
}

unsafe fn sound_at_name(name: &[u8], args: u32) {
    if let Some(i) = find_logical(name) {
        sound_at(i as u32, args);
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The match, the camera and the entries.

/// The load of a match the menus started (frontend spec 4.A.6.2): the stop of all sounds is counted in the load's frame.
pub(crate) unsafe fn match_load_menus() {
    LOADED = false;
    match_load();
}

unsafe fn match_load() {
    if LOADED {
        return;
    }
    LOADED = true;
    // the watch flag is 0 at each match load (frontend spec 4.D.4)
    a::st().watch = 0;
    sound::StopAll();
    QLEN = 0;
    COOLDOWN = [0; 24];
    LAST_SPEECH = 0;
    DEFCAT = [0; UD_MAX + 1];
    CACHE = [CacheEnt { cat: 0, kind: 0, n: 0, s: 0 }; CACHE_N];
    CACHE_NEXT = 0;
    // the saved camera places are the match's (4.E, State): a place that is not saved holds nothing to restore
    build_weapons();
}

/// The load's frame (the events of tick 0 of a match, no view yet): the battle's state of the match is made.
/// The unit rows of the frame's view (id, definition, flags), kept for the next frame's step 0 (4.D.1).
unsafe fn save_prev_units(view: u32) {
    let gg = mem::g();
    if gg.prev_rows == 0 {
        return;
    }
    let n = rd32(view + VIEW_UNIT_COUNT).min(mem::UNIT_IDS as u32);
    for i in 0..n {
        let u = view + view::V_UNITS as u32 + i * UNIT_SIZE;
        let d = gg.prev_rows + i as usize * 12;
        mem::w16(d, rd16(u));
        mem::w16(d + 2, rd16(u + 2));
        mem::w32(d + 4, rd32(u + 8));
        mem::w32(d + 8, rd8(u + 4));
    }
    gg.prev_n = n;
}

/// The row of unit `id` in the earlier frame's view: (definition, alive); `find_prev_row` gives the owner too.
unsafe fn find_prev(id: u32) -> Option<(u32, bool)> {
    find_prev_row(id).map(|r| (r.0, r.1))
}

unsafe fn find_prev_row(id: u32) -> Option<(u32, bool, u32)> {
    let gg = mem::g();
    let (mut lo, mut hi) = (0u32, gg.prev_n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        let d = gg.prev_rows + mid as usize * 12;
        let uid = mem::r16(d);
        if uid == id {
            return Some((mem::r16(d + 2), mem::r32(d + 4) & UNIT_ALIVE != 0, mem::r32(d + 8)));
        }
        if uid < id {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

pub(crate) unsafe fn battle_load_frame() {
    let gg = mem::g();
    let (w, h) = fe_opt::display_size();
    #[cfg(feature = "mods")] mods::scale_start(); screen::set_logical(w, h);
    gg.tables = 0;
    gg.in_match = 0;
    mem::perm_reset(mem::R_ARENA);
    fs::cache_clear();
    mem::zero(mem::R_DEFS, core::mem::size_of::<defs::Defs>());
    gg.prev_rows = mem::alloc(mem::UNIT_IDS * 12);
    gg.prev_n = 0;
    if gg.file_kept == 0 && gg.map[0] != 0 {
        // a run that began in a match chooses its files by the name alone (4.B.2): the mission's when a campaign has it with a file
        // (the radar picture of the load frame needs them before the first view)
        let mut file = [0u8; 256];
        fe_camp::mission_stem_by_name(fe_camp::cz(&gg.map), &mut file);
        if file[0] != 0 {
            gg.map_file = file;
        }
    }
    a::match_start();
    d::match_start();
    e::match_start();
    radar::match_start();
    c::match_start();
    panels::match_start();
    ui::match_start();
    gg.in_match = 1;
}

/// The first frame with a view: the tables that need the match's game type.
pub(crate) unsafe fn battle_first_view() {
    let gg = mem::g();
    if gg.in_match == 0 {
        // a run with no frame before it that carries the load's events: the state is made now
        battle_load_frame();
    }
    gg.tables = 1;
    gg.t0 = gg.base;
    defs::build_all();
    b::match_start();
    e::first_view();
    a::first_view();
}

/// The speech step (the sound part's order, after the events from before the ticks).
pub(crate) unsafe fn speech_and_inputs() {
    let gg = mem::g();
    let tick = gg.tick as u32;
    let steps = gg.steps as u32;
    BASE = tick.wrapping_sub(steps);
    speech_step(BASE);
    music::ends_late();
}

#[no_mangle]
pub unsafe extern "C" fn Load(load: *const u32) -> i32 {
    OPT_EFFECTS = 27;
    OPT_MODE = 1;
    OPT_SPEECH = 1;
    OPT_CHAT = 10;
    OPT_TEXT = 5;
    SWITCHALT = false;
    RNG = *load;
    mem::zero(mem::R_G, 0x1_0000);
    {
        let gg = mem::g();
        gg.view_seed = *load;
        (gg.width, gg.height) = screen::limit(*load.add(1) as i32, *load.add(2) as i32);
        gg.crt_seed = *load.add(3);
        gg.from_save = *load.add(4) as i32;
        gg.camera_x = *load.add(5) as i32;
        gg.camera_z = *load.add(6) as i32;
        let map = (load as *const u8).add(LOAD_MAP_OFFSET);
        let mut n = 0;
        while n < 255 && *map.add(n) != 0 {
            gg.map[n] = *map.add(n);
            gg.map_file[n] = *map.add(n);
            n += 1;
        }
        gg.file_kept = 0;
        gg.interface_type = *load.add(7 + 64) as i32;
        gg.difficulty = *load.add(7 + 64 + 3) as i32;
        gg.side = *load.add(7 + 64 + 4) as i32;
        gg.debug_keys = *load.add(7 + 64 + 5) as i32;
    }
    math::init_tables();
    CACHE = [CacheEnt { cat: 0, kind: 0, n: 0, s: 0 }; CACHE_N];
    CACHE_NEXT = 0;
    // PresentationLoad.map starts at byte 28; it is empty exactly when the session starts at the menus (spec 4.8).
    AT_MENUS = *((load as *const u8).add(LOAD_MAP_OFFSET)) == 0;
    mem::g().at_menus = AT_MENUS as i32;
    music::load(AT_MENUS);
    QLEN = 0;
    COOLDOWN = [0; 24];
    LAST_SPEECH = 0;
    POOL_N = 1;
    N_ENT = 0;
    LOADED = false;
    SCAN_TICK = 0;
    SCAN_SEEN = false;
    CLICK_ADDS = [0; 8];
    ui::load();
    gui::w().drop_keys = AT_MENUS as i32;
    dlg::load();
    side::keep_page_bits(*load.add(7 + 64 + 1) as usize, *load.add(7 + 64 + 2) as usize);
    a::load();
    panels::load();
    d::load();
    e::load();
    build_named();
    fe::load();
    if !AT_MENUS && fe_opt::display_size() != (screen::MENU_W, screen::MENU_H) {
        screen::loading_size();
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn Frame(inp: *const u32) -> i32 {
    let p = inp as u32;
    let frame = rd32(p);
    let tick = rd32(p + 4);
    // after a leave the module is in the menus' state: the view, the match event and the events of the frames are ignored (4.F.1)
    let left = mem::g().left != 0;
    let steps = if left { 0 } else { rd32(p + 8) };
    let view = if left { 0 } else { rd32(p + 28) };
    let match_event = if left { 0 } else { rd32(p + 32) };
    {
        let gg = mem::g();
        gg.frame = frame as i32;
        gg.tick = tick as i32;
        gg.steps = steps as i32;
        gg.view = view as usize;
        if view != 0 {
            gg.last_view = view as usize;
            view::locate(view as usize);
        }
        gg.match_event = match_event as i32;
        gg.input = p as usize;
        gg.base = (tick as i32).wrapping_sub(steps as i32);
        // nothing of the temporary arena lives from one frame to the next
        gg.tmp_top = mem::R_TMP;
    }

    display::FrameBegin(frame as i32, tick as i32, steps as i32);
    #[cfg(feature = "mods")]
    mods::frame_start();
    frame::note_time();
    music::frame_start();

    if match_event == 1 && mem::g().tables != 0 {
        LOADED = false;
    }
    if ((frame == 2 && !AT_MENUS) || match_event == 1) && !LOADED {
        match_load();
    }
    frame::run();
    if view != 0 && mem::g().left == 0 {
        new_build_orders(view, tick);
        save_prev_units(view);
    }
    e::menus_sync();
    music::frame_end();
    display::FrameEnd();
    // 4.8.4: the module is done in the frame that handles the yes of the exit question
    (ui::quitting() || fe::quitting()) as i32
}

#[no_mangle]
pub unsafe extern "C" fn Shutdown() {
    music::shutdown();
    let k = read_volatile(&KEEP);
    if k == 7 {
        keep_all();
    }
    if k == 8 {
        (read_volatile(&TABLE[0]))();
    }
}

#[cfg(feature = "mods")]
import_group!(client, "client", {
    Input(a, b, c) -> i32;
    Actions(a, b) -> i32;
    Covers(a) -> i32;
    Draw(a, b);
    BuildSite(a, b, c) -> i32;
    OrderPoint(a, b, c) -> i32;
    BuildCount(a, b, c) -> i32;
    Selection(a) -> i32;
    Nano(a) -> i32;
    View(a, b);
});
