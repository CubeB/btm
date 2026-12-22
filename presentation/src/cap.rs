//! Captured output: the display and sound calls an input pass makes at the end of a frame are kept and made at the start of the
//! next frame, where the reference's display list and sound column have them (interface spec 4.1, "Input passes": "The items the pass
//! of step 6 draws come first in the next frame's display list, ... and the sounds it asks for are in the next frame's sound
//! column"). Commands, records and requests that no list holds (`Send`, `Speed`, `Pause`, ...) are made at once.

use crate::display;
use crate::mem::*;

// The kept calls and their strings live in the permanent arena, made once for each match (a pass of the stored runs keeps about a
// thousand calls: the buffers hold more than ten times that, and a pass that would still fill them makes its calls early).
const ENT_MAX: usize = 12288;
const STR_MAX: usize = 640 * 1024;
const HDR: usize = R_UI + 0x3_FFE0;

#[repr(C)]
struct C {
    on: i32,
    n: i32,
    str_n: i32,
    ents: u32,
    strs: u32,
    // the sound calls of the pass: they are made after the speech step of the next frame (sound spec 4.1, step 3)
    snd: u32,
    sn: i32,
}
const SND_MAX: usize = 512;

#[inline(always)]
unsafe fn st() -> &'static mut C {
    &mut *(HDR as *mut C)
}

/// The arena was reset (a match load): the buffers are made again at the next capture.
#[inline(never)]
pub unsafe fn match_start() {
    let s = st();
    s.ents = 0;
    s.strs = 0;
    s.snd = 0;
    s.sn = 0;
    s.n = 0;
    s.str_n = 0;
}

#[inline(never)]
unsafe fn ensure() {
    let s = st();
    if s.ents == 0 {
        s.ents = alloc(ENT_MAX * 40) as u32;
        s.strs = alloc(STR_MAX) as u32;
    }
    if s.snd == 0 {
        s.snd = alloc(SND_MAX * 32) as u32;
    }
}

pub const SP: u8 = 1;
pub const SPLIT: u8 = 2;
pub const FADE: u8 = 3;
pub const GRAY: u8 = 4;
pub const FILL: u8 = 5;
pub const BLIT: u8 = 6;
pub const COPY: u8 = 7;
pub const LINE: u8 = 8;
pub const OUTLINE: u8 = 9;
pub const OUTLINELIT: u8 = 10;
pub const TEXT: u8 = 11;
pub const PIXELS: u8 = 13;
pub const PFT: u8 = 14;
pub const TARGET: u8 = 15;
pub const TCREATE: u8 = 16;
pub const TFREE: u8 = 17;
pub const CLIP: u8 = 18;
pub const DITHER: u8 = 19;
pub const CLEAR: u8 = 20;
pub const PLAY: u8 = 21;
pub const PLAYFILE: u8 = 22;
pub const STOPALL: u8 = 23;
pub const QUADA: u8 = 24;
pub const QUADB: u8 = 25;
pub const QUADC: u8 = 26;
// the music requests of a control (music.rs), kept with the pass's sounds
pub const MUS_CAT: u8 = 27;
pub const MUS_TRACK: u8 = 28;
pub const MUS_STOP: u8 = 29;
pub const MUS_PAUSE: u8 = 30;
pub const MUS_RESUME: u8 = 31;
pub const MUS_VOL: u8 = 32;
pub const MUS_NARR: u8 = 33;

/// Makes a music request now.
pub unsafe fn make_music(op: u8, a: i32, b: i32) {
    use crate::musicraw as r;
    match op {
        MUS_CAT => r::SetCategory(a, b),
        MUS_TRACK => r::PlayTrack(a),
        MUS_STOP => r::StopMusic(),
        MUS_PAUSE => r::PauseMusic(),
        MUS_RESUME => r::ResumeMusic(),
        MUS_NARR => r::StartNarration(a),
        _ => r::SetMusicVolume(a),
    }
}

#[inline(always)]
pub fn on() -> bool {
    unsafe { st().on != 0 }
}

pub unsafe fn begin() {
    ensure();
    let s = st();
    s.on = 1;
}

pub unsafe fn end() {
    st().on = 0;
}

/// Makes room for `k` entries that must stay together (a quad's three): flushes first when fewer than `k` are free.
#[inline(never)]
pub unsafe fn reserve(k: usize) {
    if st().n as usize + k > ENT_MAX {
        flush(false);
    }
}

/// Keeps a quad: its three entries, with room reserved for all of them before the first is written.
pub unsafe fn rec_quad(a: [i32; 8], b: [i32; 8], c: i32) {
    reserve(3);
    rec(QUADA, a, 1);
    rec(QUADB, b, 0);
    rec(QUADC, [c, 0, 0, 0, 0, 0, 0, 0], 0);
}

/// Keeps a call: `op`, its eight arguments, and a mask of the arguments that are NUL-ended strings (copied). A full buffer (entries
/// or strings) is made now, in order, and then emptied (the sound calls too, which then fall into the frame that is being made, not
/// the next one: unreachable below 512 sounds in a pass). A quad's entries are reserved by `reserve` before the first, so the
/// buffer may be flushed before it is full (when fewer than three entries are free for a quad).
/// Limit: such an early flush (like the sound one) makes the kept target, clip and TCREATE calls, and puts the flushed items in the
/// frame being made, not the next one (interface spec 4.1); the uncaptured draws of the rest of the pass then see that target and clip.
/// It needs a pass of 12286 captured calls or more; no stored recording comes near it.
#[inline(never)]
pub unsafe fn rec(op: u8, a: [i32; 8], strmask: u32) {
    if matches!(op, PLAY | PLAYFILE | STOPALL | MUS_CAT..=MUS_NARR) {
        // the names are those of the sound table or literals of the module, which stay (a narration's path is in the music state's one buffer, rewritten by each request)
        if st().sn as usize >= SND_MAX {
            // a full buffer is made now, in order
            replay_sound();
        }
        let e = st().snd as usize + st().sn as usize * 32;
        w32(e, op as u32);
        for k in 0..6 {
            wi32(e + 4 + 4 * k, a[k]);
        }
        st().sn += 1;
        return;
    }
    let mut lens = [0usize; 8];
    let mut need = 0usize;
    for k in 0..8 {
        if strmask & (1 << k) != 0 && a[k] != 0 {
            lens[k] = cstr_at(a[k] as usize).len();
            need += lens[k] + 1;
        }
    }
    // a quad's three entries are kept together by `reserve`, called by Quad before the first; QUADB and QUADC carry no string
    if st().n as usize + 1 > ENT_MAX || st().str_n as usize + need > STR_MAX {
        flush(false);
    }
    let s = st();
    let e = s.ents as usize + s.n as usize * 40;
    w32(e, op as u32);
    for k in 0..8 {
        let mut v = a[k];
        if strmask & (1 << k) != 0 {
            // no byte left for the terminator (a first string was cut to the whole buffer): the argument is stored as 0
            if v == 0 || s.str_n as usize >= STR_MAX {
                w32(e + 4 + 4 * k, 0);
                continue;
            }
            // a string longer than the whole buffer is cut so that its terminator stays inside it
            let len = lens[k].min(STR_MAX - 1 - s.str_n as usize);
            let dst = s.strs as usize + s.str_n as usize;
            copy(dst, v as usize, len);
            w8(dst + len, 0);
            v = s.str_n + 1;
            s.str_n += len as i32 + 1;
        }
        wi32(e + 4 + 4 * k, v);
    }
    w32(e + 36, strmask);
    s.n += 1;
}

/// Makes the kept calls (the capture is off), and forgets them. The target is the screen afterwards.
pub unsafe fn replay() {
    flush(true);
}

/// Makes the sound calls that the pass kept, in order.
#[inline(never)]
pub unsafe fn replay_sound() {
    let n = st().sn as usize;
    st().sn = 0;
    for i in 0..n {
        let e = st().snd as usize + i * 32;
        let a = [ri32(e + 4), ri32(e + 8), ri32(e + 12), ri32(e + 16), ri32(e + 20), ri32(e + 24)];
        match r32(e) as u8 {
            PLAY => crate::sound::Play(a[0], a[1], a[2], a[3], a[4], a[5]),
            PLAYFILE => crate::sound::PlayFile(a[0], a[1]),
            op @ MUS_CAT..=MUS_NARR => make_music(op, a[0], a[1]),
            _ => crate::sound::StopAll(),
        }
    }
}

/// Makes the kept calls; the capture stays as it was. `to_screen` ends with the screen as the target and the capture off.
#[inline(never)]
unsafe fn flush(to_screen: bool) {
    let s = st();
    if to_screen {
        s.on = 0;
    }
    let was_on = s.on;
    s.on = 0;
    let n = s.n as usize;
    s.n = 0;
    s.str_n = 0;
    let mut quad = [0i32; 16];
    let mut quad_name = 0i32;
    for i in 0..n {
        let e = st().ents as usize + i * 40;
        let op = r32(e) as u8;
        let mask = r32(e + 36);
        let mut a = [0i32; 8];
        for k in 0..8 {
            let v = ri32(e + 4 + 4 * k);
            a[k] = if mask & (1 << k) != 0 {
                if v == 0 { 0 } else { (st().strs as usize + (v as usize - 1)) as i32 }
            } else {
                v
            };
        }
        match op {
            SP => display::Sprite_now(a[0], a[1], a[2]),
            SPLIT => display::SpriteLit_now(a[0], a[1], a[2], a[3]),
            FADE => display::Fade_now(a[0], a[1], a[2], a[3], a[4]),
            GRAY => display::Gray_now(a[0], a[1], a[2], a[3]),
            FILL => display::Fill_now(a[0], a[1], a[2], a[3], a[4]),
            BLIT => display::Blit_now(a[0], a[1], a[2]),
            COPY => display::Copy_now(a[0], a[1], a[2], a[3], a[4], a[5], a[6]),
            LINE => display::Line_now(a[0], a[1], a[2], a[3], a[4]),
            OUTLINE => display::Outline_now(a[0], a[1], a[2], a[3], a[4]),
            OUTLINELIT => display::OutlineLit_now(a[0], a[1], a[2], a[3], a[4]),
            TEXT => display::Text_now(a[0], a[1], a[2], a[3], a[4], a[5], a[6]),
            PIXELS => display::Pixels_now(a[0], a[1], a[2]),
            PFT => display::PictureFromTarget_now(a[0], a[1], a[2], a[3], a[4], a[5]),
            TARGET => display::Target_now(a[0]),
            TCREATE => display::TargetCreate_now(a[0], a[1], a[2]),
            TFREE => display::TargetFree_now(a[0]),
            CLIP => display::Clip_now(a[0], a[1], a[2], a[3]),
            DITHER => display::Dither_now(a[0], a[1], a[2], a[3], a[4]),
            CLEAR => display::Clear_now(a[0]),
            // a quad: the name and the first seven destination numbers, then the last one and seven source numbers, then the last
            QUADA => {
                quad[0..7].copy_from_slice(&a[1..8]);
                quad_name = a[0];
            }
            QUADB => {
                quad[7] = a[0];
                quad[8..15].copy_from_slice(&a[1..8]);
            }
            QUADC => {
                quad[15] = a[0];
                let p = alloc_tmp_quad(&quad);
                display::Quad_now(quad_name, p as i32, (p + 32) as i32);
            }
            _ => {}
        }
    }
    st().on = was_on;
    if to_screen {
        display::Target_now(cs(b"screen"));
    }
}

/// The quad's numbers in the temporary arena, for the call (the kept calls are made at the start of a frame).
unsafe fn alloc_tmp_quad(q: &[i32; 16]) -> usize {
    let p = tmp_alloc(64);
    for k in 0..16 {
        wi32(p + 4 * k, q[k]);
    }
    p
}
