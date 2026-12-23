//! Chapter 4.D: the sim events, the particles, the projectiles, the explosions and the debris (4.D). The screen shake is
//! chapter E's (`e::event`, `e::camera_step`).

use crate::formats::{Gaf, Tdo};
use crate::math::*;
use crate::mem::*;
use crate::view::*;
use crate::{b, defs, display, e, files, frame, fs};

// ---------------------------------------------------------------------------------------------------------------------
// The state (region R_D): the state struct, then the pool of systems.

const LISTS: usize = 10;
const LIST_CAP: usize = 402; // a list holds at most 401 systems
const SYS_MAX: usize = 1000;
const REC_CAP: usize = 48;
const FX_N: usize = 17;
const FX_NAME: usize = 24;
const TEX_CACHE: usize = 48;
const TEX_MAX: usize = 8192;

const K_SMOKE: i32 = 1;
const K_PLUME: i32 = 2;
const K_NANO: i32 = 3;
const K_TELEPORT: i32 = 4;
const K_THRUST: i32 = 5;
const K_WAKE: i32 = 6;

/// A system: its kind, deadline and the values its kind keeps.
#[repr(C)]
struct Sys {
    kind: i32,
    deadline: i32,
    /// The tick of the next emission.
    time: i32,
    /// The emit period.
    e: i32,
    /// The hold period.
    h: i32,
    /// The frame-limit bound.
    m: i32,
    /// 1 `smoke 1`, 2 `smoke 2`.
    anim: i32,
    /// The number of records.
    n: i32,
    /// The system's point (the spark's, flame's, wake's start).
    ax: i32,
    ay: i32,
    az: i32,
    /// The step vector (spark, thrust, wake).
    dx: i32,
    dy: i32,
    dz: i32,
    /// The period (thrust, wake), or the end offset.
    p: i32,
    /// The colour step of a wake (+1) or of bubbles (-1); the teleport's `step`.
    wstep: i32,
    aux: [i32; 16],
}

/// A record or particle: every kind uses the fields it needs.
#[repr(C)]
#[derive(Clone, Copy)]
struct Rec {
    x: i32,
    y: i32,
    z: i32,
    vx: i32,
    vy: i32,
    vz: i32,
    end: i32,
    val: i32,
    frame: i32,
    timer: i32,
    lim: i32,
    cnt: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Shadow {
    size: u32,
    pix: u32,
    hash: u64,
    defined: u32,
    pad: u32,
}

#[repr(C)]
struct D {
    alive: i32,
    ann_draw: u32,
    list_n: [u32; LISTS],
    lists: [[u16; LIST_CAP]; LISTS],
    used: [u8; SYS_MAX],
    fx_ok: u32,
    fx_name: [[u8; FX_NAME]; FX_N],
    fx_frames: [u32; FX_N],
    uic_ok: u32,
    uic: [u8; 256],
    shadow: [Shadow; 42],
    tex_state: u32,
    tex_n: u32,
    tex_files: u32,
    tex_nfiles: u32,
    tex_ents: u32,
    tex_cache: [[u8; 96]; TEX_CACHE],
    corners: [i32; 24],
}

const SYS_SIZE: usize = core::mem::size_of::<Sys>();
const REC_SIZE: usize = core::mem::size_of::<Rec>();
const SLOT: usize = SYS_SIZE + REC_CAP * REC_SIZE;
const POOL: usize = R_D + 0x4_0000;
const _: () = assert!(POOL + SYS_MAX * SLOT <= crate::mem::R_SEL);

#[inline(always)]
unsafe fn st() -> &'static mut D {
    &mut *(R_D as *mut D)
}
#[inline(always)]
unsafe fn sys_of(slot: usize) -> &'static mut Sys {
    &mut *((POOL + slot * SLOT) as *mut Sys)
}
#[inline(always)]
unsafe fn rec_of(slot: usize, k: usize) -> &'static mut Rec {
    &mut *((POOL + slot * SLOT + SYS_SIZE + k * REC_SIZE) as *mut Rec)
}

/// The names of the entries of `anims/fx.gaf` the module draws, with the spelling to use when the file does not hold one.
const FX_DEFAULT: [&[u8]; FX_N] = [
    b"smoke 1",
    b"smoke 2",
    b"flamestream",
    b"shadow",
    b"cannonshell",
    b"plasmasm",
    b"plasmamd",
    b"ultrashell",
    b"H2oBoom2",
    b"lavasplash",
    b"flamestream",
    b"Explosion",
    b"Explode2",
    b"Explode3",
    b"Explode4",
    b"Explode5",
    b"Nuke1",
];
const FX_SMOKE1: usize = 0;
const FX_SMOKE2: usize = 1;
const FX_FLAME: usize = 2;
const FX_SHADOW: usize = 3;
const FX_SHELL: usize = 4; // 4 to 7: cannonshell, plasmasm, plasmamd, ultrashell
/// The table row of the catalogue index 0 to 8 (4.D.6.1).
const CATALOG: [usize; 9] = [8, 9, 2, 11, 12, 13, 14, 15, 16];
const FX_DEFAULT_FRAMES: [u32; FX_N] = [12, 16, 20, 1, 1, 1, 1, 1, 1, 1, 20, 1, 1, 1, 1, 1, 1];

// ---------------------------------------------------------------------------------------------------------------------
// The hooks.

/// `Load`: the session's start.
pub unsafe fn load() {}

/// A match is set up: empty lists, the explosion shadow pictures.
#[inline(never)]
pub unsafe fn match_start() {
    let s = st();
    s.alive = 0;
    s.ann_draw = 0;
    s.list_n = [0; LISTS];
    s.used = [0; SYS_MAX];
    s.fx_ok = 0;
    s.uic_ok = 0;
    s.tex_state = 0;
    s.tex_n = 0;
    for i in 0..TEX_CACHE {
        s.tex_cache[i][0] = 0;
    }
    fx_init();
    make_shadows();
}

/// The match has ended: every system is dropped.
pub unsafe fn match_end() {
    let s = st();
    s.alive = 0;
    s.list_n = [0; LISTS];
    s.used = [0; SYS_MAX];
}

/// The draw of an announcement event (kind 13 or 22) with its first argument; made by `event`, and by the frame after a match's
/// end for the players left (4.D.1). Calls `a::announce` with the drawn value.
#[inline(never)]
pub unsafe fn announce_draw(kind: u32, a0: i32) {
    if kind == frame::EV_PLAYER_LEFT {
        let view = latest_view();
        if view == 0 || a0 < 0 || a0 >= 10 || r8(view + V_PLAYERS + a0 as usize * P_SIZE + P_ACTIVE) == 0 {
            return;
        }
    }
    let r = crate::draw();
    st().ann_draw = r;
    crate::a::announce(kind, a0, r);
}

/// A sim event (the kinds of 4.D.3 that this part acts on) at `tick`; `ev` is the address of its `PresentationEvent`.
#[inline(never)]
pub unsafe fn event(ev: usize, tick: i32) {
    let kind = frame::ev_kind(ev);
    let a = |i: usize| frame::ev_arg(ev, i);
    match kind {
        frame::EV_NANO => nano_new(a(9), (a(0), a(1), a(2)), (a(0), a(1), a(2)), (a(3), a(4), a(5)), (a(6), a(7), a(8)), tick),
        frame::EV_REVERSE_NANO => nano_new(a(9), (a(0), a(1), a(2)), (a(3), a(4), a(5)), (a(6), a(7), a(8)), (a(6), a(7), a(8)), tick),
        frame::EV_TELEPORT => teleport_new(a(7), (a(0), a(1), a(2)), (a(3), a(4), a(5)), a(6), tick),
        frame::EV_THRUST => thrust_new(a(8), (a(0), a(1), a(2)), (a(3), a(4), a(5)), a(6), a(7), tick),
        frame::EV_WAKE => wake_new(a(7), (a(0), a(1), a(2)), (a(3), a(4), a(5)), a(6), 1, tick),
        frame::EV_BUBBLES => wake_new(a(7), (a(0), a(1), a(2)), (a(3), a(4), a(5)), a(6), -1, tick),
        frame::EV_WEAPON_SMOKE => smoke_new(a(3), (a(0), a(1), a(2)), 3, 1, 30, 0, 1, tick),
        frame::EV_TIMED_SUB => plume_new(a(3), (a(0), a(1), a(2)), tick),
        frame::EV_FORCES_DESTROYED => announce_draw(kind, a(0)),
        frame::EV_PLAYER_LEFT => announce_draw(kind, a(0)),
        frame::EV_SMOKE => smoke_new(a(5), (a(0), a(1), a(2)), 0, a(3), 0, a(4), 1, tick),
        frame::EV_WHITE_SMOKE => smoke_new(a(3), (a(0), a(1), a(2)), 0, 1, 0, 0, 1, tick),
        frame::EV_BLACK_SMOKE => smoke_new(a(3), (a(0), a(1), a(2)), 0, 1, 0, 0, 2, tick),
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The view stream's helpers.

/// `scale(n)`: a draw `r` taken to `0 .. n - 1`.
#[inline]
unsafe fn scale(n: i32) -> i32 {
    let r = crate::draw() as i64;
    (r * n as i64 / 32768) as i32
}

#[inline]
fn sx_of(wx: i32, scroll: i32) -> i32 {
    s16(whole(wx) - scroll + 128)
}
#[inline]
fn sy_of(wy: i32, wz: i32, scroll: i32) -> i32 {
    s16(whole(wz) - (whole(wy) >> 1) - scroll + 32)
}

/// The length of a vector whose components are rounded to single precision, the squares, sum and root in double precision,
/// truncated (4.D.4.5), as a 64-bit number.
fn len_single(x: i32, y: i32, z: i32) -> i64 {
    let (a, b, c) = (x as f32 as f64, y as f32 as f64, z as f32 as f64);
    sqrt(a * a + b * b + c * c) as i64
}

/// The length of a vector with double-precision squares, truncated (4.D.4.8, lightning).
fn len_double(x: i32, y: i32, z: i32) -> i64 {
    let (a, b, c) = (x as f64, y as f64, z as f64);
    sqrt(a * a + b * b + c * c) as i64
}

/// `s` of 4.D.4.5: the low 32 bits of `len * 65536 / div`, read through its high 16 bits as a signed number.
fn tick_count(len: i64, div: i64) -> i32 {
    let q = len.wrapping_mul(65536) / div;
    ((q as u32) >> 16) as u16 as i16 as i32
}

// ---------------------------------------------------------------------------------------------------------------------
// The lists and the systems (4.D.4.1).

/// Makes room for a system in `list` (dropping the list's first one when it holds more than 400) and returns its slot, or None
/// at the cap of 1000 (no system, none of the draws).
#[inline(never)]
unsafe fn new_system(list: i32, kind: i32, deadline: i32) -> Option<usize> {
    if !(0..LISTS as i32).contains(&list) {
        return None;
    }
    let l = list as usize;
    let s = st();
    if s.list_n[l] > 400 {
        let first = s.lists[l][0] as usize;
        s.used[first] = 0;
        s.alive -= 1;
        let n = s.list_n[l] as usize;
        for i in 1..n {
            s.lists[l][i - 1] = s.lists[l][i];
        }
        s.list_n[l] -= 1;
    }
    if s.alive >= SYS_MAX as i32 {
        return None;
    }
    let mut slot = SYS_MAX;
    for i in 0..SYS_MAX {
        if s.used[i] == 0 {
            slot = i;
            break;
        }
    }
    if slot == SYS_MAX {
        return None;
    }
    s.used[slot] = 1;
    s.alive += 1;
    zero(POOL + slot * SLOT, SYS_SIZE);
    let n = s.list_n[l] as usize;
    s.lists[l][n] = slot as u16;
    s.list_n[l] += 1;
    let sy = sys_of(slot);
    sy.kind = kind;
    sy.deadline = deadline;
    Some(slot)
}

/// Adds a record to a system (a full system drops the record: its draws were made all the same).
#[inline(never)]
unsafe fn add_rec(slot: usize, r: Rec) -> bool {
    let s = sys_of(slot);
    if s.n as usize >= REC_CAP {
        return false;
    }
    *rec_of(slot, s.n as usize) = r;
    s.n += 1;
    true
}

type V3 = (i32, i32, i32);

const REC0: Rec = Rec { x: 0, y: 0, z: 0, vx: 0, vy: 0, vz: 0, end: 0, val: 0, frame: 0, timer: 0, lim: 0, cnt: 0 };

/// Removes the records for which `keep` says false, in place, keeping the order.
#[inline(never)]
unsafe fn compact(slot: usize, keep: &mut dyn FnMut(&mut Rec) -> bool) {
    let n = sys_of(slot).n as usize;
    let mut w = 0usize;
    for i in 0..n {
        let r = rec_of(slot, i);
        if keep(r) {
            if w != i {
                *rec_of(slot, w) = *rec_of(slot, i);
            }
            w += 1;
        }
    }
    sys_of(slot).n = w as i32;
}

// --- the creations ---------------------------------------------------------------------------------------------------

fn fx_frames_of(anim: i32) -> i32 {
    unsafe { st().fx_frames[if anim == 2 { FX_SMOKE2 } else { FX_SMOKE1 }] as i32 }
}

/// A smoke system (4.D.4.3): `L`, `E`, `h` and `Lt` as 4.D.3 names them.
#[inline(never)]
unsafe fn smoke_new(list: i32, p: (i32, i32, i32), l: i32, e: i32, h: i32, lt: i32, anim: i32, t: i32) {
    let slot = match new_system(list, K_SMOKE, t.wrapping_add(lt)) {
        Some(s) => s,
        None => return,
    };
    let s = sys_of(slot);
    s.e = e;
    let mut m = fx_frames_of(anim) - 1;
    if l != 0 && l < m {
        m = l;
    }
    s.m = m;
    s.h = if h != 0 { h } else { 7 };
    s.anim = anim;
    s.ax = p.0;
    s.ay = p.1;
    s.az = p.2;
    smoke_emit(slot, t);
}

/// A timed plume (4.D.4.4).
#[inline(never)]
unsafe fn plume_new(list: i32, p: (i32, i32, i32), t: i32) {
    let slot = match new_system(list, K_PLUME, t) {
        Some(s) => s,
        None => return,
    };
    let s = sys_of(slot);
    s.e = 5;
    s.h = 7;
    s.m = 11;
    s.anim = 1;
    s.ax = p.0;
    s.ay = p.1;
    s.az = p.2;
    smoke_emit(slot, t);
}

/// An emission of a smoke system or a plume at tick `t`.
unsafe fn smoke_emit(slot: usize, t: i32) {
    let s = sys_of(slot);
    let lim = scale(s.m - 2) + 2;
    let r = Rec { x: s.ax, y: s.ay, z: s.az, timer: s.h, frame: 0, lim, ..REC0 };
    add_rec(slot, r);
    sys_of(slot).time = t.wrapping_add(s.e);
}

unsafe fn nano_new(list: i32, a1: V3, b1: V3, a2: V3, b2: V3, t: i32) {
    let slot = match new_system(list, K_NANO, t.wrapping_add(1)) {
        Some(s) => s,
        None => return,
    };
    nano_boxes(slot, a1, b1, a2, b2);
    nano_emit(slot, t);
}

/// The segments of 4.D.4.5: for each end, `start = a + d * 4 / 11` and `extent = (a + d * 7 / 11) - start`.
#[inline(never)]
unsafe fn nano_boxes(slot: usize, a1: (i32, i32, i32), b1: (i32, i32, i32), a2: (i32, i32, i32), b2: (i32, i32, i32)) {
    let s = sys_of(slot);
    let ends = [(a1, b1), (a2, b2)];
    for k in 0..2 {
        let (a, b) = ends[k];
        let av = [a.0, a.1, a.2];
        let bv = [b.0, b.1, b.2];
        for i in 0..3 {
            let d = bv[i].wrapping_sub(av[i]);
            let start = av[i].wrapping_add(d.wrapping_mul(4) / 11);
            let end = av[i].wrapping_add(d.wrapping_mul(7) / 11);
            s.aux[k * 6 + i] = start;
            s.aux[k * 6 + 3 + i] = end.wrapping_sub(start);
        }
    }
}

#[inline(never)]
unsafe fn nano_emit(slot: usize, t: i32) {
    let aux = sys_of(slot).aux;
    for i in 0..5i32 {
        let mut pos = [0i32; 3];
        let mut tgt = [0i32; 3];
        for c in 0..3 {
            pos[c] = aux[c].wrapping_add(scale(aux[3 + c]));
        }
        for c in 0..3 {
            tgt[c] = aux[6 + c].wrapping_add(scale(aux[9 + c]));
        }
        let vx = tgt[0].wrapping_sub(pos[0]);
        let vy = tgt[1].wrapping_sub(pos[1]);
        let vz = tgt[2].wrapping_sub(pos[2]);
        let len = len_single(vx, vy, vz);
        let sct = tick_count(len, 0x40000);
        if sct == 0 {
            continue;
        }
        let r = Rec {
            x: pos[0],
            y: pos[1],
            z: pos[2],
            vx: vx.wrapping_div(sct),
            vy: vy.wrapping_div(sct),
            vz: vz.wrapping_div(sct),
            end: t.wrapping_add(sct),
            val: 0xa1 + (i % 7),
            ..REC0
        };
        add_rec(slot, r);
    }
    sys_of(slot).time = t.wrapping_add(1);
}

#[inline(never)]
unsafe fn teleport_new(list: i32, a: (i32, i32, i32), b: (i32, i32, i32), life: i32, t: i32) {
    let dir = (b.0.wrapping_sub(a.0), b.1.wrapping_sub(a.1), b.2.wrapping_sub(a.2));
    let dist = len_single(dir.0, dir.1, dir.2);
    let step = tick_count(dist, 327680);
    if step == 0 {
        return;
    }
    let slot = match new_system(list, K_TELEPORT, t.wrapping_add(life)) {
        Some(s) => s,
        None => return,
    };
    let s = sys_of(slot);
    s.ax = a.0;
    s.ay = a.1;
    s.az = a.2;
    s.dx = dir.0.wrapping_div(step);
    s.dy = dir.1.wrapping_div(step);
    s.dz = dir.2.wrapping_div(step);
    s.wstep = step;
    teleport_emit(slot, t);
}

unsafe fn teleport_emit(slot: usize, t: i32) {
    let s = sys_of(slot);
    let fr = scale(19);
    let r = Rec { x: s.ax, y: s.ay, z: s.az, end: t.wrapping_add(s.wstep), frame: fr, ..REC0 };
    add_rec(slot, r);
    sys_of(slot).time = t.wrapping_add(10);
}

#[inline(never)]
unsafe fn thrust_new(list: i32, a: (i32, i32, i32), b: (i32, i32, i32), period: i32, life: i32, t: i32) {
    if life <= 0 {
        return;
    }
    let slot = match new_system(list, K_THRUST, t.wrapping_add(life)) {
        Some(s) => s,
        None => return,
    };
    thrust_init(slot, a, b, period, life, t);
}

/// Fills a thrust system whose slot is made (4.D.4.7) and makes its first emission.
#[inline(never)]
unsafe fn thrust_init(slot: usize, a: (i32, i32, i32), b: (i32, i32, i32), period: i32, life: i32, t: i32) {
    let g = (1i64 << 32) / (life as i64 * 65536);
    let s = sys_of(slot);
    s.ax = a.0;
    s.ay = a.1;
    s.az = a.2;
    s.dx = ((b.0.wrapping_sub(a.0) as i64 * g) >> 16) as i32;
    s.dy = ((b.1.wrapping_sub(a.1) as i64 * g) >> 16) as i32;
    s.dz = ((b.2.wrapping_sub(a.2) as i64 * g) >> 16) as i32;
    s.p = period;
    thrust_emit(slot, t);
}

unsafe fn thrust_emit(slot: usize, t: i32) {
    let s = sys_of(slot);
    let r = Rec { x: s.ax, y: s.ay, z: s.az, end: s.deadline, ..REC0 };
    add_rec(slot, r);
    sys_of(slot).time = t.wrapping_add(1);
}

#[inline(never)]
unsafe fn wake_new(list: i32, a: (i32, i32, i32), b: (i32, i32, i32), period: i32, cstep: i32, t: i32) {
    let dir = (b.0.wrapping_sub(a.0), b.1.wrapping_sub(a.1), b.2.wrapping_sub(a.2));
    let len = len_double(dir.0, dir.1, dir.2);
    let n = (len.wrapping_mul(0x20000)) >> 16;
    if n == 0 {
        return;
    }
    let slot = match new_system(list, K_WAKE, t.wrapping_add(1)) {
        Some(s) => s,
        None => return,
    };
    let g = (1i64 << 32) / n;
    let s = sys_of(slot);
    s.ax = a.0;
    s.ay = a.1;
    s.az = a.2;
    s.dx = ((dir.0 as i64 * g) >> 16) as i32;
    s.dy = ((dir.1 as i64 * g) >> 16) as i32;
    s.dz = ((dir.2 as i64 * g) >> 16) as i32;
    s.p = period;
    s.wstep = cstep;
    wake_emit(slot, t);
}

#[inline(never)]
unsafe fn wake_emit(slot: usize, t: i32) {
    let s = sys_of(slot);
    let dx = scale(7) - 3;
    let dy = scale(7) - 3;
    let dz = scale(7) - 3;
    let r = Rec {
        x: s.ax.wrapping_add(dx << 16),
        y: s.ay.wrapping_add(dy << 16),
        z: s.az.wrapping_add(dz << 16),
        end: t.wrapping_add(s.p.wrapping_mul(6)),
        val: if s.wstep > 0 { 0x61 } else { 0x67 },
        ..REC0
    };
    add_rec(slot, r);
    sys_of(slot).time = t.wrapping_add(1);
}

// ---------------------------------------------------------------------------------------------------------------------
// The step (4.D.4.2).

/// The particle step of one tick (4.D.4.2).
#[inline(never)]
pub unsafe fn step(tick: i32) {
    let view = g().view;
    let (wx, wz, gr, sea) = if view != 0 {
        (ri32(view + V_WIND_X), ri32(view + V_WIND_Z), ri32(view + V_GRAVITY), ri32(view + V_SEA_LEVEL))
    } else {
        (0, 0, 0, 0)
    };
    for l in 0..LISTS {
        let n = st().list_n[l] as usize;
        let mut w = 0usize;
        for i in 0..n {
            let slot = st().lists[l][i] as usize;
            if finished(slot, tick) {
                st().used[slot] = 0;
                st().alive -= 1;
                continue;
            }
            update(slot, tick, wx, wz, gr, sea);
            st().lists[l][w] = slot as u16;
            w += 1;
        }
        st().list_n[l] = w as u32;
    }
}

unsafe fn finished(slot: usize, t: i32) -> bool {
    let s = sys_of(slot);
    match s.kind {
        K_SMOKE => s.n == 0 && s.deadline < t,
        K_PLUME => false,
        _ => s.n == 0,
    }
}

#[inline(never)]
unsafe fn update(slot: usize, t: i32, wx: i32, wz: i32, gr: i32, sea: i32) {
    let kind = sys_of(slot).kind;
    match kind {
        K_SMOKE | K_PLUME => {
            let h = sys_of(slot).h;
            let yk = if kind == K_PLUME { 16 } else { 4 };
            compact(slot, &mut |r| {
                r.x = r.x.wrapping_add(wx.wrapping_mul(8));
                r.y = r.y.wrapping_add(gr.wrapping_mul(yk));
                r.z = r.z.wrapping_add(wz.wrapping_mul(8));
                r.timer = r.timer.wrapping_sub(1);
                if r.timer == 0 {
                    r.frame += 1;
                    let half = h / 2;
                    r.timer = scale(half) + half;
                }
                r.frame < r.lim
            });
            let s = sys_of(slot);
            if (kind == K_PLUME || s.time <= s.deadline) && s.time <= t {
                smoke_emit(slot, t);
            }
        }
        K_NANO => {
            compact(slot, &mut |r| {
                r.x = r.x.wrapping_add(r.vx);
                r.y = r.y.wrapping_add(r.vy);
                r.z = r.z.wrapping_add(r.vz);
                let mut n = (r.val & 15) + 1;
                if n >= 8 {
                    n = 1;
                }
                r.val = (r.val & !15) | n;
                t <= r.end
            });
            let s = sys_of(slot);
            if s.time <= s.deadline && s.time <= t {
                nano_emit(slot, t);
            }
        }
        K_TELEPORT => {
            let (dx, dy, dz) = (sys_of(slot).dx, sys_of(slot).dy, sys_of(slot).dz);
            compact(slot, &mut |r| {
                r.x = r.x.wrapping_add(dx);
                r.y = r.y.wrapping_add(dy);
                r.z = r.z.wrapping_add(dz);
                r.frame = (r.frame + 1) % 19;
                t <= r.end
            });
            let s = sys_of(slot);
            if s.time <= s.deadline && s.time <= t {
                teleport_emit(slot, t);
            }
        }
        K_THRUST => {
            let (dx, dy, dz, p) = (sys_of(slot).dx, sys_of(slot).dy, sys_of(slot).dz, sys_of(slot).p.max(1));
            compact(slot, &mut |r| {
                r.x = r.x.wrapping_add(dx);
                r.y = r.y.wrapping_add(dy);
                r.z = r.z.wrapping_add(dz);
                r.cnt = (r.cnt + 1) % p;
                if r.cnt == 0 {
                    r.frame = (r.frame + 1) % 19;
                }
                t <= r.end
            });
            let s = sys_of(slot);
            if s.time <= s.deadline && s.time <= t {
                thrust_emit(slot, t);
            }
        }
        K_WAKE => {
            let (dx, dy, dz, p, cs) = (sys_of(slot).dx, sys_of(slot).dy, sys_of(slot).dz, sys_of(slot).p.max(1), sys_of(slot).wstep);
            compact(slot, &mut |r| {
                r.x = r.x.wrapping_add(dx);
                r.y = r.y.wrapping_add(dy);
                r.z = r.z.wrapping_add(dz);
                r.cnt = (r.cnt + 1) % p;
                if r.cnt == 0 {
                    r.val += cs;
                    if r.val > 0x67 {
                        r.val = 0x61;
                    } else if r.val < 0x61 {
                        r.val = 0x67;
                    }
                }
                if t > r.end {
                    return false;
                }
                defs::ground(whole(r.x), whole(r.z)) < sea
            });
            let s = sys_of(slot);
            if s.time <= s.deadline && s.time <= t {
                wake_emit(slot, t);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The names of the entries of `anims/fx.gaf`.

#[inline(never)]
unsafe fn fx_init() {
    let s = st();
    let gaf = Gaf::open(b"anims\\fx.gaf");
    for i in 0..FX_N {
        let mut name = FX_DEFAULT[i];
        let mut frames = FX_DEFAULT_FRAMES[i];
        if let Some(gf) = gaf {
            if let Some(en) = gf.entry(name) {
                name = en.name();
                frames = en.frames as u32;
            }
        }
        let n = name.len().min(FX_NAME - 1);
        s.fx_name[i] = [0; FX_NAME];
        s.fx_name[i][..n].copy_from_slice(&name[..n]);
        s.fx_frames[i] = frames;
    }
    s.fx_ok = 1;
}

unsafe fn fx_entry(i: usize) -> &'static [u8] {
    let n = &st().fx_name[i];
    let mut l = 0;
    while l < FX_NAME && n[l] != 0 {
        l += 1;
    }
    bytes(n.as_ptr() as usize, l)
}

/// `anims/fx.gaf:<entry>:<frame>` as a NUL ended name.
unsafe fn fx_pic(i: usize, frame: i32) -> i32 {
    let mut b = Sb::new();
    b.s(b"anims/fx.gaf:").s(fx_entry(i)).c(b':').i(frame);
    b.ptr()
}

// ---------------------------------------------------------------------------------------------------------------------
// The drawing of the lists (4.D.4.3 to 4.D.4.9).

/// Draws particle layer `n` (0 to 9).
#[inline(never)]
pub unsafe fn draw_layer(n: u32) {
    if n as usize >= LISTS {
        return;
    }
    let scx = s16(e::scroll_x());
    let scy = s16(e::scroll_y());
    let cnt = st().list_n[n as usize] as usize;
    for k in 0..cnt {
        let slot = st().lists[n as usize][k] as usize;
        let (kind, anim, nrec) = {
            let s = sys_of(slot);
            (s.kind, s.anim, s.n as usize)
        };
        for i in 0..nrec {
            let r = *rec_of(slot, i);
            match kind {
                K_PLUME => {
                    let (x, y) = (sx_of(r.x, scx), sy_of(r.y, r.z, scy));
                    display::SpriteBlend(fx_pic(FX_SMOKE1, r.frame), x, y);
                }
                K_SMOKE => {
                    if b::in_sight(r.x, r.y, r.z) {
                        let (x, y) = (sx_of(r.x, scx), sy_of(r.y, r.z, scy));
                        display::SpriteBlend(fx_pic(if anim == 2 { FX_SMOKE2 } else { FX_SMOKE1 }, r.frame), x, y);
                    }
                }
                K_NANO | K_WAKE => {
                    if b::in_sight(r.x, r.y, r.z) {
                        let x0 = s16(whole(r.x) - scx) + 128;
                        let y0 = s16(whole(r.z) - scy) - (whole(r.y) >> 1) + 32; #[cfg(feature = "mods")] let r = Rec { val: if kind == K_NANO { crate::mods::nano(r.val) } else { r.val }, ..r };
                        display::Fill(x0, y0, x0 + 2, y0 + 2, r.val);
                    }
                }
                K_TELEPORT | K_THRUST => {
                    if b::in_sight(r.x, r.y, r.z) {
                        let (x, y) = (sx_of(r.x, scx), sy_of(r.y, r.z, scy));
                        display::SpriteBlend(fx_pic(FX_FLAME, r.frame), x, y);
                    }
                }
                _ => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The exploded pieces' creations (4.D.6.3, steps 1 and 2).

/// The draws a frame's own drawing makes before it draws the lists (4.D.6.3: the creations for the exploded pieces).
#[inline(never)]
pub unsafe fn frame_creations() {
    let view = g().view;
    if view == 0 {
        return;
    }
    let n = r32(view + V_EXPLODED_PIECE_COUNT) as usize;
    let t = g().tick;
    for i in 0..n {
        let p = view + V_EXPLODED_PIECES + i * X_SIZE;
        let trail = r8(p + X_TRAIL);
        let pos = (ri32(p + X_X), ri32(p + X_Y), ri32(p + X_Z));
        if trail & 1 != 0 {
            smoke_new(9, pos, 0, 1, 0, 0, 1, t);
        }
        if trail & 2 != 0 {
            if let Some(slot) = new_system(9, K_THRUST, 0) {
                let x = pos.0.wrapping_add((scale(3) - 1) << 16);
                let y = pos.1.wrapping_add((scale(3) - 1) << 16);
                let z = pos.2.wrapping_add((scale(3) - 1) << 16);
                let life = scale(3) + 1;
                sys_of(slot).deadline = t.wrapping_add(life);
                thrust_init(slot, (x, y, z), (x, y, z), 1, life, t);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The projectiles (4.D.5).

/// The colour table of area A taken over 256 entries: the palette index nearest to entry `n` of `palettes/guipal.pal`.
#[inline(never)]
unsafe fn ui_colour(n: u32) -> i32 {
    let s = st();
    if s.uic_ok == 0 {
        s.uic_ok = 1;
        let gui = fs::cached(b"palettes\\guipal.pal");
        let pal = fs::cached(b"palettes\\palette.pal");
        for k in 0..256usize {
            let mut best = k as u8;
            if let (Some(gu), Some(pa)) = (gui, pal) {
                if gu.len() >= 1024 && pa.len() >= 1024 {
                    let mut bd = i32::MAX;
                    for i in 0..256usize {
                        let d = (gu[k * 4] as i32 - pa[i * 4] as i32).abs()
                            + (gu[k * 4 + 1] as i32 - pa[i * 4 + 1] as i32).abs()
                            + (gu[k * 4 + 2] as i32 - pa[i * 4 + 2] as i32).abs();
                        if d < bd {
                            bd = d;
                            best = i as u8;
                        }
                    }
                }
            }
            s.uic[k] = best;
        }
    }
    s.uic[(n & 255) as usize] as i32
}

/// `<model>:<piece>` as a NUL ended name.
unsafe fn piece_name(model: &[u8], piece: &[u8]) -> i32 {
    let mut b = Sb::new();
    b.s(model).c(b':').s(piece);
    b.ptr()
}

/// The projectiles (stage 11).
#[inline(never)]
pub unsafe fn draw_projectiles() {
    let view = g().view;
    if view == 0 {
        return;
    }
    let n = r32(view + V_PROJECTILE_COUNT) as usize;
    for i in 0..n {
        let p = view + V_PROJECTILES + i * PJ_SIZE;
        if !draw_projectile(p) {
            return;
        }
    }
}

/// One row; false when no further row of the frame is drawn (a lens out of the view).
#[inline(never)]
unsafe fn draw_projectile(p: usize) -> bool {
    let wid = r16(p + PJ_WEAPON_INDEX) as i32;
    let (tdf, node) = match defs::weapon(wid) {
        Some(w) => w,
        None => return true,
    };
    let kind = tdf.int(node, b"rendertype") as u32;
    if kind > 7 {
        return true;
    }
    let scx = e::scroll_x();
    let scy = e::scroll_y();
    let (x, y, z) = (ri32(p + PJ_X), ri32(p + PJ_Y), ri32(p + PJ_Z));
    let ox = x.wrapping_sub(scx.wrapping_shl(16));
    let oz = z.wrapping_sub(scy.wrapping_shl(16));
    let sx = whole(ox) + 128;
    let sy = whole(oz) - (whole(y) >> 1) + 32;
    let shadow_sy = whole(oz) - (r16(p + PJ_GROUND_Y) as i32 >> 1) + 32;
    let rot_x = ri16(p + PJ_ROT_X);
    let rot_y = ri16(p + PJ_ROT_Y);
    let rot_z = ri16(p + PJ_ROT_Z);
    let tick = g().tick;
    match kind {
        0 => {
            let c1 = ui_colour((tdf.int(node, b"color") & 0xff) as u32);
            let c2 = ui_colour((tdf.int(node, b"color2") & 0xff) as u32);
            let color2 = tdf.int(node, b"color2") & 0xff;
            let (mut x1, mut y1) = (whole(x) - s16(scx) + 128, whole(z) - (whole(y) >> 1) - s16(scy) + 32);
            let (mut x2, mut y2) = (
                whole(ri32(p + PJ_START_X)) - s16(scx) + 128,
                whole(ri32(p + PJ_START_Z)) - (whole(ri32(p + PJ_START_Y)) >> 1) - s16(scy) + 32,
            );
            if color2 == 0 {
                display::Line(x1, y1, x2, y2, c1);
            } else if (x1 - x2).abs() > (y1 - y2).abs() {
                if x1 > x2 {
                    core::mem::swap(&mut x1, &mut x2);
                    core::mem::swap(&mut y1, &mut y2);
                }
                display::Line(x1, y1 - 1, x2, y2 - 1, c2);
                display::Line(x1, y1, x2, y2, c1);
            } else {
                if y1 > y2 {
                    core::mem::swap(&mut x1, &mut x2);
                    core::mem::swap(&mut y1, &mut y2);
                }
                display::Line(x1 - 1, y1, x2 + 1, y2, c2);
                display::Line(x1, y1, x2, y2, c1);
            }
        }
        1 | 3 | 6 => {
            display::SpriteBlend(fx_pic(FX_SHADOW, 0), sx, shadow_sy);
            let model = match tdf.get(node, b"model") {
                Some(m) => m,
                None => return true,
            };
            let mut mb = Sb::new();
            mb.lower(trim(model));
            let mname = mb.bytes();
            let mut pb = Sb::new();
            pb.s(b"objects3d\\").s(mname).s(b".3do");
            let tdo = match Tdo::open(pb.bytes()) {
                Some(t) => t,
                None => return true,
            };
            let root = tdo.root();
            let (ax, ay, az, has) = match kind {
                1 => (s16(rot_z), s16(rot_y + 0x8000), s16(rot_x + 0x8000), 1),
                6 => (rot_z, rot_y, rot_x, 1),
                _ => (0, 0, 0, 1),
            };
            display::Projectile(piece_name(mname, root.name()), ox, y, oz, has, ax, ay, az);
            if kind == 1 && tick < ri32(p + PJ_TIME) {
                if let Some(ch) = root.child() {
                    let ax = if tdf.int(node, b"propeller") == 1 { ri16(p + PJ_PROPELLER_SPIN) } else { ax };
                    display::Projectile(piece_name(mname, ch.name()), ox, y, oz, 1, ax, ay, az);
                }
            }
        }
        2 => {
            let (x, y) = (sx_of(x, s16(scx)), sy_of(y, z, s16(scy)));
            if !in_view(x, y) {
                return false;
            }
            // GAP-D10: the game's lens picture is not known; no item
        }
        4 => {
            let color = tdf.int(node, b"color");
            if color >= 255 {
                return true;
            }
            display::SpriteBlend(fx_pic(FX_SHADOW, 0), sx, shadow_sy);
            let which = match color {
                0 => FX_SHELL,
                1 => FX_SHELL + 1,
                2 => FX_SHELL + 2,
                3 => FX_SHELL + 3,
                4 => FX_SHELL + 1,
                _ => return true,
            };
            let nf = st().fx_frames[which] as i32;
            if nf > 0 {
                let fr = tick.wrapping_sub(ri32(p + PJ_SPAWN_TICK)).rem_euclid(nf);
                display::Sprite(fx_pic(which, fr), sx, sy);
            }
        }
        5 => {
            let nf = st().fx_frames[FX_FLAME] as i32;
            let wt = atof(tdf.get(node, b"weapontimer").unwrap_or(b"0"));
            let life = ((wt * 30.0) as i64 as u32 & 0xffff) as i32;
            if life != 0 {
                let fr = nf - ((ri32(p + PJ_TIME).wrapping_sub(tick)).wrapping_mul(nf)) / life;
                if fr >= 0 && fr < nf {
                    let (x, y) = (sx_of(x, s16(scx)), sy_of(y, z, s16(scy)));
                    display::SpriteBlend(fx_pic(FX_FLAME, fr), x, y);
                }
            }
        }
        _ => lightning(p, tdf.int(node, b"color") & 0xff),
    }
    true
}

/// Shot kind 7 (4.D.5, "Lightning").
#[inline(never)]
unsafe fn lightning(p: usize, color: i32) {
    let c = ui_colour(color as u32);
    let st_ = (ri32(p + PJ_START_X), ri32(p + PJ_START_Y), ri32(p + PJ_START_Z));
    let d = (ri32(p + PJ_X).wrapping_sub(st_.0), ri32(p + PJ_Y).wrapping_sub(st_.1), ri32(p + PJ_Z).wrapping_sub(st_.2));
    let len = len_double(d.0, d.1, d.2);
    let seg = (len.wrapping_mul(65536) / 0x50000) as i32;
    if seg == 0 {
        return;
    }
    let n = (seg >> 16) as i16 as i32;
    let dd = [
        (d.0 as i64 * 65536 / seg as i64) as i32,
        (d.1 as i64 * 65536 / seg as i64) as i32,
        (d.2 as i64 * 65536 / seg as i64) as i32,
    ];
    let scx = s16(e::scroll_x());
    let scy = s16(e::scroll_y());
    for _pass in 0..2 {
        let mut prev = st_;
        for k in 1..=n {
            let mut pt = [
                st_.0.wrapping_add(dd[0].wrapping_mul(k)),
                st_.1.wrapping_add(dd[1].wrapping_mul(k)),
                st_.2.wrapping_add(dd[2].wrapping_mul(k)),
            ];
            for c3 in 0..3 {
                pt[c3] = pt[c3].wrapping_add((scale(11) - 5) << 16);
            }
            let cur = (pt[0], pt[1], pt[2]);
            let x1 = whole(prev.0) - scx + 128;
            let y1 = whole(prev.2) - (whole(prev.1) >> 1) - scy + 32;
            let x2 = whole(cur.0) - scx + 128;
            let y2 = whole(cur.2) - (whole(cur.1) >> 1) - scy + 32;
            display::Line(x1, y1, x2, y2, c);
            prev = cur;
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The explosions, the debris and the exploded pieces (4.D.6).

/// "The point is in the view" (4.D.6).
unsafe fn in_view(x: i32, y: i32) -> bool {
    crate::screen::in_battle(x, y)
}

/// The picture of the explosion catalogue (4.D.6.1) as a NUL ended name, or 0.
#[inline(never)]
unsafe fn explosion_pic(idx: u32, frame: i32) -> i32 {
    if idx <= 8 {
        return fx_pic(CATALOG[idx as usize], frame);
    }
    let w = ((idx - 9) / 2) as i32;
    let splash = (idx - 9) % 2 == 0;
    let (tdf, node) = match defs::weapon(w) {
        Some(x) => x,
        None => return 0,
    };
    let (gk, ak) = if splash {
        let lava = match defs::ota() {
            Some(o) => {
                let gh = o.sec(0, b"globalheader");
                let v = if gh != 0 { o.get(gh, b"lavaworld") } else { None };
                let v = match v {
                    Some(v) => Some(v),
                    None => o.get(0, b"lavaworld"),
                };
                v.map(|s| atoi(s) != 0).unwrap_or(false)
            }
            None => false,
        };
        if lava {
            (&b"lavaexplosiongaf"[..], &b"lavaexplosionart"[..])
        } else {
            (&b"waterexplosiongaf"[..], &b"waterexplosionart"[..])
        }
    } else {
        (&b"explosiongaf"[..], &b"explosionart"[..])
    };
    let gaf = match tdf.get(node, gk) {
        Some(v) => trim(v),
        None => return 0,
    };
    let art = match tdf.get(node, ak) {
        Some(v) => trim(v),
        None => return 0,
    };
    let mut pb = Sb::new();
    pb.s(b"anims\\").s(gaf).s(b".gaf");
    let mut entry = art;
    if let Some(gf) = Gaf::open(pb.bytes()) {
        if let Some(en) = gf.entry(art) {
            entry = en.name();
        }
    }
    let mut b = Sb::new();
    b.s(b"anims/").lower(gaf).s(b".gaf:").s(entry).c(b':').i(frame);
    b.ptr()
}

/// The explosions: exploded pieces, debris shadows, shards and sprites (stage 11).
#[inline(never)]
pub unsafe fn draw_explosions() {
    let view = g().view;
    if view == 0 {
        return;
    }
    let scx = e::scroll_x();
    let scy = e::scroll_y();
    // the pieces' creations (4.D.6.3, 1 and 2) draw after the lightning of the projectiles (4.D.2.1) and before the lists of 9 are drawn
    frame_creations();
    // 1. the exploded pieces
    let n = r32(view + V_EXPLODED_PIECE_COUNT) as usize;
    for i in 0..n {
        let p = view + V_EXPLODED_PIECES + i * X_SIZE;
        let (px, py, pz) = (ri32(p + X_X), ri32(p + X_Y), ri32(p + X_Z));
        let ox = px.wrapping_sub(scx.wrapping_shl(16));
        let oz = pz.wrapping_sub(scy.wrapping_shl(16));
        let x = whole(ox) + 128;
        let y = whole(oz) - (whole(py) >> 1) + 32;
        if !in_view(x, y) {
            continue;
        }
        let def = r16(p + X_UNIT_DEF_INDEX);
        let ud = match defs::unit(def) {
            Some(u) => u,
            None => continue,
        };
        let m = match defs::model(def) {
            Some(m) => m,
            None => continue,
        };
        let piece = r16(p + X_PIECE);
        if piece >= m.n {
            continue;
        }
        let name = piece_name(ud.obj(), m.piece(piece as usize).name());
        let owner = r8(p + X_OWNER) as usize;
        let colour = if owner < 10 { r8(view + V_PLAYERS + owner * P_SIZE + P_COLOR) as i32 } else { 0 };
        display::Debris(name, colour, ox, py, oz, ri16(p + X_ROT_Z), ri16(p + X_ROT_Y), ri16(p + X_ROT_X));
    }
    // 2. the shadows
    let nd = r32(view + V_DEBRIS_COUNT) as usize;
    for i in 0..nd {
        let p = view + V_DEBRIS + i * D_SIZE;
        let (x, y) = debris_xy(p, scx, scy);
        if !in_view(x, y) {
            continue;
        }
        let sh = r16(p + D_SHADOW_SPRITE);
        if sh == 0xffff {
            continue;
        }
        let fr = r16(p + D_SHADOW_FRAME) as usize;
        if let Some(nm) = shadow_name(sh as usize, fr) {
            display::SpriteShadow(nm, x, y);
        }
    }
    // 3. the shards and the sprites
    for i in 0..nd {
        let p = view + V_DEBRIS + i * D_SIZE;
        let (x, y) = debris_xy(p, scx, scy);
        if !in_view(x, y) {
            continue;
        }
        if r32(p + D_VERTEX_COUNT) != 0 {
            draw_shard(p, scx, scy);
        }
        let sp = r16(p + D_SPRITE);
        if sp != 0xffff {
            let nm = explosion_pic(sp, r16(p + D_FRAME) as i32);
            if nm != 0 {
                display::Sprite(nm, x, y);
            }
        }
    }
}

unsafe fn debris_xy(p: usize, scx: i32, scy: i32) -> (i32, i32) {
    let ox = ri32(p + D_X).wrapping_sub(scx.wrapping_shl(16));
    let oz = ri32(p + D_Z).wrapping_sub(scy.wrapping_shl(16));
    (whole(ox) + 128, whole(oz) - (whole(ri32(p + D_Y)) >> 1) + 32)
}

/// The face field of a shard (4.D.6.2): (picture address or 0, colour), or None.
#[inline(never)]
unsafe fn shard_face(p: usize) -> Option<(i32, i32)> {
    let view = g().view;
    let first = r32(p + D_FIRST_FACE) as usize;
    let count = r32(p + D_FACE_COUNT) as usize;
    let nfaces = r32(view + V_DEBRIS_FACE_COUNT) as usize;
    for k in 0..count {
        if first + k >= nfaces {
            break;
        }
        let f = view + V_DEBRIS_FACES + (first + k) * FC_SIZE;
        let kind = r8(f + FC_KIND);
        if kind == 1 {
            return Some((0, ri32(f + FC_COLOUR)));
        }
        if kind == 2 {
            let tex = r16(f + FC_TEXTURE) as usize;
            if tex == 0xffff || tex >= r32(view + V_TEXTURE_COUNT) as usize {
                continue;
            }
            let name = cstr_n(view + V_TEXTURES + tex * 32, 32);
            let file = match tex_file(name) {
                Some(f) => f,
                None => continue,
            };
            let mut b = Sb::new();
            b.s(file).c(b':').s(name).c(b':').i(r16(f + FC_FRAME) as i32);
            return Some((b.ptr(), 0));
        }
    }
    None
}

/// The NUL ended text at `a` of at most `max` bytes.
unsafe fn cstr_n(a: usize, max: usize) -> &'static [u8] {
    let mut n = 0;
    while n < max && r8(a + n) != 0 {
        n += 1;
    }
    bytes(a, n)
}

#[inline(never)]
unsafe fn draw_shard(p: usize, scx: i32, scy: i32) {
    let (picture, colour) = match shard_face(p) {
        Some(x) => x,
        None => return,
    };
    let view = g().view;
    let ox = ri32(p + D_X).wrapping_sub(scx.wrapping_shl(16));
    let oz = ri32(p + D_Z).wrapping_sub(scy.wrapping_shl(16));
    let first = r32(p + D_FIRST_VERTEX) as usize;
    let s = st();
    for k in 0..24 {
        s.corners[k] = ri32(view + V_DEBRIS_VERTICES + first * 12 + k * 4);
    }
    display::Shard(picture, colour, ox, ri32(p + D_Y), oz, ri16(p + D_ROT_X), ri16(p + D_ROT_Y), ri16(p + D_ROT_Z), s.corners.as_ptr() as i32);
}

// ---------------------------------------------------------------------------------------------------------------------
// The textures of the shards (4.D.6.2): the GAF file that holds a texture's entry.

/// Reads the directory of every texture file once: `textures/*.gaf` in the listing's order, `logos.gaf` last.
#[inline(never)]
unsafe fn tex_build() {
    let s = st();
    s.tex_state = 1;
    let ents = alloc(TEX_MAX * 36);
    let files_ = alloc(64 * 64);
    s.tex_ents = ents as u32;
    s.tex_files = files_ as u32;
    s.tex_nfiles = 0;
    s.tex_n = 0;
    let tm = tmp_mark();
    let (arr, n) = fs::list(b"textures\\*.gaf");
    let mut order = [0usize; 64];
    let mut cnt = 0usize;
    let mut logos = usize::MAX;
    for i in 0..n {
        if cnt >= 63 {
            break;
        }
        if eq_ci(fs::list_name(arr, i), b"logos.gaf") {
            logos = i;
        } else {
            order[cnt] = i;
            cnt += 1;
        }
    }
    if logos != usize::MAX {
        order[cnt] = logos;
        cnt += 1;
    } else if fs::exists(b"textures\\logos.gaf") {
        // the logos' file, when a listing does not hold it
    }
    for k in 0..cnt {
        let fname = fs::list_name(arr, order[k]);
        tex_scan(fname);
    }
    tmp_release(tm);
}

#[inline(never)]
unsafe fn tex_scan(fname: &[u8]) {
    let s = st();
    if s.tex_nfiles >= 64 || fname.len() > 40 {
        return;
    }
    let fi = s.tex_nfiles as usize;
    let rec = s.tex_files as usize + fi * 64;
    let mut pb = Sb::new();
    pb.s(b"textures/").lower(fname);
    let plen = pb.n;
    copy(rec, pb.bytes().as_ptr() as usize, plen);
    w8(rec + plen, 0);
    s.tex_nfiles += 1;
    let mut path = Sb::new();
    path.s(b"textures\\").s(fname);
    let h = files::OpenRead(path.ptr());
    if h == 0 {
        return;
    }
    let tm = tmp_mark();
    let hdr = tmp_alloc(16);
    files::Seek(h, 0);
    if files::Read(h, hdr as i32, 12) == 12 {
        let n = ri16(hdr + 4).max(0) as usize;
        let tab = tmp_alloc(n * 4 + 8);
        let got = files::Read(h, tab as i32, (n * 4) as i32);
        let n = if got > 0 { (got as usize / 4).min(n) } else { 0 };
        let one = tmp_alloc(48);
        for i in 0..n {
            if (s.tex_n as usize) >= TEX_MAX {
                break;
            }
            files::Seek(h, r32(tab + i * 4) as i32);
            zero(one, 48);
            if files::Read(h, one as i32, 40) < 40 {
                continue;
            }
            let e = s.tex_ents as usize + s.tex_n as usize * 36;
            copy(e, one + 8, 32);
            w8(e + 31, 0);
            w32(e + 32, fi as u32);
            s.tex_n += 1;
        }
    }
    tmp_release(tm);
    files::Close(h);
}

/// The path (`textures/<file>.gaf`) of the first texture file that holds the entry `name`.
#[inline(never)]
unsafe fn tex_file(name: &[u8]) -> Option<&'static [u8]> {
    let s = st();
    // the cache
    for i in 0..TEX_CACHE {
        let c = &s.tex_cache[i];
        if c[0] != 0 {
            let nl = c[1] as usize;
            if nl == name.len() && eq_ci(bytes(c.as_ptr() as usize + 4, nl), name) {
                return if c[0] == 1 { Some(bytes(c.as_ptr() as usize + 36, c[2] as usize)) } else { None };
            }
        }
    }
    if s.tex_state == 0 {
        tex_build();
    }
    let mut found: Option<usize> = None;
    for i in 0..s.tex_n as usize {
        let e = s.tex_ents as usize + i * 36;
        if eq_ci(cstr_n(e, 32), name) {
            found = Some(r32(e + 32) as usize);
            break;
        }
    }
    let mut slot = TEX_CACHE;
    for i in 0..TEX_CACHE {
        if s.tex_cache[i][0] == 0 {
            slot = i;
            break;
        }
    }
    let path = found.map(|fi| cstr_n(s.tex_files as usize + fi * 64, 63));
    if slot < TEX_CACHE && name.len() < 32 {
        let c = &mut s.tex_cache[slot];
        c[1] = name.len() as u8;
        c[4..4 + name.len()].copy_from_slice(name);
        match path {
            Some(pth) if pth.len() < 60 => {
                c[2] = pth.len() as u8;
                c[36..36 + pth.len()].copy_from_slice(pth);
                c[0] = 1;
            }
            _ => c[0] = 2,
        }
    }
    path
}

// ---------------------------------------------------------------------------------------------------------------------
// The shadow pictures of the explosions (4.D.6.4).

const ANIMS: [(usize, i32, i32); 3] = [(12, 64, 4), (15, 128, 7), (15, 200, 11)];

/// The 42 pictures, made from the load stream seeded with `crtSeed`.
#[inline(never)]
unsafe fn make_shadows() {
    // the table of sqrt(1.33 * a^2 + b^2) for a, b in 0 ..= 100 (the same for every frame)
    let tm = tmp_mark();
    let tab = tmp_alloc(101 * 101 * 8) as *mut f64;
    for a in 0..101usize {
        let a2 = 1.33 * ((a * a) as f64);
        for b in 0..101usize {
            *tab.add(a * 101 + b) = sqrt(a2 + ((b * b) as f64));
        }
    }
    let mut state = g().crt_seed;
    let mut idx = 0usize;
    for &(frames, base, stepv) in ANIMS.iter() {
        for i in 0..frames as i32 {
            let size = (base - stepv * i) as usize;
            let pix = alloc(size * size);
            let half = (size / 2) as i32;
            let hd = half as f64;
            for y in 0..size as i32 {
                let ay = (half - y).unsigned_abs() as usize;
                for x in 0..size as i32 {
                    let ax = (half - x).unsigned_abs() as usize;
                    state = state.wrapping_mul(214013).wrapping_add(2531011);
                    let r = ((state >> 16) & 0x7fff) as i64;
                    let nn = (r * 10 / 32768) as f64;
                    let d = *tab.add(ay * 101 + ax) + nn;
                    let v = ((32.0 * (d / hd)) as i64 & 0xff) as i32;
                    let c = (32 - v) & 0xff;
                    let px = if c >= 0x22 {
                        255
                    } else if c >= 0x20 {
                        0x6e
                    } else {
                        (c + 0x4f) & 0xff
                    };
                    w8(pix + (y as usize) * size + x as usize, px as u32);
                }
            }
            let hash = hb(bytes(pix, size * size));
            st().shadow[idx] = Shadow { size: size as u32, pix: pix as u32, hash, defined: 0, pad: 0 };
            idx += 1;
        }
    }
    tmp_release(tm);
}

/// The name of shadow picture (`anim`, `frame`), defined to the host at its first use; None for a number out of range.
#[inline(never)]
unsafe fn shadow_name(anim: usize, frame: usize) -> Option<i32> {
    if anim >= 3 || frame >= ANIMS[anim].0 {
        return None;
    }
    let mut idx = frame;
    for a in 0..anim {
        idx += ANIMS[a].0;
    }
    let sh = &mut st().shadow[idx];
    if sh.pix == 0 {
        return None;
    }
    let mut b = Sb::new();
    b.s(b"@ExplosionFrame:").i(sh.size as i32).c(b'x').i(sh.size as i32).c(b':').hex(sh.hash, 16);
    if sh.defined == 0 {
        sh.defined = 1;
        let sz = sh.size as i32;
        display::Picture(b.ptr(), sz, sz, sz / 2, sz / 2, 255, sh.pix as i32);
    }
    Some(b.ptr())
}
