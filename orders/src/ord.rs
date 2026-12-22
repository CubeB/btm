//! Orders: making them, the list operations, the end of an order, and the helpers every kind shares.

use crate::api::*;
use crate::mem::*;
use crate::gettype::kid;
use crate::rt;

/// A run of an order: the unit, the order, the code and the unit's type.
#[derive(Clone, Copy)]
pub struct Run {
    pub u: u32,
    pub o: u32,
    pub c: u32,
    pub d: u32,
}

impl Run {
    pub fn new(u: u32, o: u32, c: u32) -> Run {
        Run { u, o, c, d: unit_def(u) }
    }
}

// ---- scratch space in the module's window ----

pub const IDS_LEN: usize = 256;
pub const BIG_LEN: usize = 5001;
#[repr(C)]
pub struct Scratch {
    pub ids: [u16; IDS_LEN],
    pub words: [u32; 64],
    pub big: [u32; BIG_LEN],
}
pub static mut SCRATCH: Scratch = Scratch { ids: [0; IDS_LEN], words: [0; 64], big: [0; BIG_LEN] };

/// The fields a slot call has asked for since the scratch was last zeroed, one bit each: the others are still zero.
static mut USED: u32 = 0;

/// Raw field pointers: no reference to the whole static is ever formed.
pub fn scratch_ids() -> *mut [u16; IDS_LEN] {
    unsafe {
        USED |= 1;
        core::ptr::addr_of_mut!(SCRATCH.ids)
    }
}
pub fn scratch_words() -> *mut [u32; 64] {
    unsafe {
        USED |= 2;
        core::ptr::addr_of_mut!(SCRATCH.words)
    }
}
pub fn scratch_big() -> *mut [u32; BIG_LEN] {
    unsafe {
        USED |= 4;
        core::ptr::addr_of_mut!(SCRATCH.big)
    }
}
pub static mut DEPTH: u32 = 0;
pub fn enter() {
    unsafe { DEPTH += 1 }
}
/// Leaves a slot call; what was used of the scratch is zeroed when the outermost call ends. Most calls use none of it.
pub fn clear_scratch() {
    unsafe {
        DEPTH -= 1;
        if DEPTH != 0 || USED == 0 {
            return;
        }
        if USED & 1 != 0 {
            core::ptr::write_bytes(core::ptr::addr_of_mut!(SCRATCH.ids), 0, 1);
        }
        if USED & 2 != 0 {
            core::ptr::write_bytes(core::ptr::addr_of_mut!(SCRATCH.words), 0, 1);
        }
        if USED & 4 != 0 {
            core::ptr::write_bytes(core::ptr::addr_of_mut!(SCRATCH.big), 0, 1);
        }
        USED = 0;
    }
}

// ---- vectors ----

pub type V3 = [i32; 3];

#[inline(always)]
pub fn pos3(a: u32) -> V3 {
    [ri32(a), ri32(a + 4), ri32(a + 8)]
}
#[inline(always)]
pub fn upos(u: u32) -> V3 {
    pos3(u + U_POS)
}
#[inline(always)]
pub fn opos(o: u32) -> V3 {
    pos3(o + O_POS)
}
#[inline(always)]
pub fn set_opos(o: u32, p: V3) {
    wi32(o + O_POS_X, p[0]);
    wi32(o + O_POS_Y, p[1]);
    wi32(o + O_POS_Z, p[2]);
}
/// P + Step.
#[inline(always)]
pub fn padd(p: V3, s: (i32, i32, i32)) -> V3 {
    [p[0].wrapping_add(s.0), p[1].wrapping_add(s.1), p[2].wrapping_add(s.2)]
}
/// P - Step.
#[inline(always)]
pub fn psub(p: V3, s: (i32, i32, i32)) -> V3 {
    [p[0].wrapping_sub(s.0), p[1].wrapping_sub(s.1), p[2].wrapping_sub(s.2)]
}
#[inline(always)]
pub fn step(a: i32, s: i32) -> (i32, i32, i32) {
    rt::step(a, s)
}
/// whole(v): the high 16 bits as a signed value.
#[inline(always)]
pub fn whole(v: i32) -> i32 {
    (v >> 16) as i16 as i32
}
/// Head(P, Q): the angle of (P.x - Q.x, P.z - Q.z), kept as a signed 16-bit value.
#[inline(always)]
pub fn head(p: V3, q: V3) -> i32 {
    rt::angle(p[0].wrapping_sub(q[0]), p[2].wrapping_sub(q[2])) as i16 as i32
}
#[inline(always)]
pub fn hi_sq(x: i32) -> i32 {
    (((x as i64) * (x as i64)) >> 32) as i32
}
/// A Vec3 to pass by address.
#[inline(always)]
pub fn addr_of(p: &V3) -> u32 {
    p.as_ptr() as u32
}

pub fn ftol(x: f64) -> i32 {
    rt::ftol(x)
}

/// Division of ints with a zero divisor giving 0 instead of a trap.
#[inline(always)]
pub fn idiv(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        a.wrapping_div(b)
    }
}

// ---- order fields ----

#[inline(always)]
pub fn flags42(o: u32) -> u32 {
    r32(o + O_FLAGS42)
}
#[inline(always)]
pub fn set42(o: u32, v: u32) {
    w32(o + O_FLAGS42, v)
}
#[inline(always)]
pub fn state(o: u32) -> u32 {
    r8(o + O_STATE)
}
#[inline(always)]
pub fn set_state(o: u32, v: u32) {
    w8(o + O_STATE, v)
}
#[inline(always)]
pub fn oflags(o: u32) -> u32 {
    r32(o + O_FLAGS)
}
#[inline(always)]
pub fn set_oflags(o: u32, v: u32) {
    w32(o + O_FLAGS, v)
}
#[inline(always)]
pub fn gain(o: u32, v: u32) {
    w32(o + O_FLAGS, r32(o + O_FLAGS) | v)
}
/// A wake delay of n.
pub fn wake(o: u32, n: i32) {
    gain(o, 1);
    w32(o + O_WAKE, tick().wrapping_add(n as u32));
}
#[inline(always)]
pub fn next_of(o: u32) -> u32 {
    lin(r32(o + O_NEXT))
}
#[inline(always)]
pub fn otick(o: u32) -> i32 {
    ri32(o + O_TICKS)
}
#[inline(always)]
pub fn set_ticks(o: u32, v: i32) {
    wi32(o + O_TICKS, v)
}
#[inline(always)]
pub fn radius(o: u32) -> i32 {
    ri32(o + O_RADIUS)
}
#[inline(always)]
pub fn set_radius(o: u32, v: i32) {
    wi32(o + O_RADIUS, v)
}
#[inline(always)]
pub fn progress(o: u32) -> i32 {
    ri32(o + O_PROGRESS)
}
#[inline(always)]
pub fn set_progress(o: u32, v: i32) {
    wi32(o + O_PROGRESS, v)
}

/// The two words of `Order.start`.
#[inline(always)]
pub fn set_start(o: u32, x: i32, z: i32) {
    w16(o + O_START, x as u32);
    w16(o + O_START + 2, z as u32);
}

/// Unit flags bits.
pub const UF_ALIVE: u32 = 0x1000_0000;
pub const UF_KILL_PENDING: u32 = 0x4000;
pub const UF_ARMED: u32 = 0x8000_0000;
pub const UF_IMMOBILE: u32 = 0x2000_0000;
pub const UF_MOVE_ORDER: u32 = 0xc0000;
pub const UF_FIRE_ORDER: u32 = 0x300000;

#[inline(always)]
pub fn move_order(u: u32) -> u32 {
    (unit_flags(u) >> 18) & 3
}
#[inline(always)]
pub fn fire_order(u: u32) -> u32 {
    (unit_flags(u) >> 20) & 3
}
#[inline(always)]
pub fn live(v: u32) -> bool {
    let f = unit_flags(v);
    has(f, UF_ALIVE) && !has(f, UF_KILL_PENDING)
}
#[inline(always)]
pub fn has_motion(u: u32) -> bool {
    r32(u + U_MOTION) != 0
}
#[inline(always)]
pub fn flying(d: u32) -> bool {
    has(def_flags1(d), 0x800)
}
/// Health below a limit: health sign-extended and compared unsigned.
#[inline(always)]
pub fn health_below(u: u32, limit: u32) -> bool {
    (ri16(u + U_HEALTH) as u32) < limit
}
#[inline(always)]
pub fn max_health(d: u32) -> u32 {
    r32(d + D_MAXHEALTH)
}
pub fn damaged(u: u32) -> bool {
    let d = unit_def(u);
    health_below(u, (max_health(d) >> 2).wrapping_mul(3))
}
pub fn repaired(u: u32) -> bool {
    let d = unit_def(u);
    !health_below(u, max_health(d))
}
/// Player.allied[idx] of the player p.
#[inline(always)]
pub fn allied(p: u32, idx: u32) -> bool {
    r8(p + P_ALLIED + idx) != 0
}
#[inline(always)]
pub fn player_index(p: u32) -> u32 {
    r8(p + P_INDEX)
}
/// Whether a type set at block offset `s` contains type number t (unbounded read).
pub fn set_contains(s: u32, t: u32) -> bool {
    let a = base().wrapping_add(s).wrapping_add(4 * (t >> 5));
    if s == 0 {
        // the reference faults here; nothing to do but read where it reads
        return r32(4 * (t >> 5)) & (1 << (t & 31)) != 0;
    }
    r32(a) & (1u32 << (t & 31)) != 0
}
pub fn def_categories_contain(d: u32, t: u32) -> bool {
    set_contains(r32(d + D_CATEGORIES), t)
}
pub fn def_weapon_cats_contain(d: u32, i: u32, t: u32) -> bool {
    set_contains(r32(d + D_WEAPON_CATS + 4 * i), t)
}

// ---- making orders ----

/// A new order (kind K, target T, position P, a, b, c); T is a linear address or 0.
pub fn new_order(k: u32, t: u32, p: Option<V3>, a: i32, b: i32, c: i32) -> u32 {
    let k = k & 0xff;
    let mut f = table_flags(k);
    if t == 0 {
        f &= !0x200;
    }
    if p.is_none() {
        f &= !0x400;
    }
    let o = unsafe { sim_alloc(86) };
    w32(o, order_class_word());
    let link = o + O_LINK;
    unsafe {
        unit_ref_init(link, t, 0);
        unit_ref_set_value(link, o);
        if f & 0x200 == 0 {
            unit_ref_set_unit(link, 0);
        }
    }
    w8(o + O_KIND, k);
    w8(o + O_STATE, 0);
    w32(o + O_FLAGS, 0);
    w32(o + O_SUB, 0);
    w32(o + O_WAKE, 0xffff_ffff);
    let pp = match p {
        Some(v) => v,
        None => [0, 0, 0],
    };
    set_opos(o, pp);
    w32(o + O_START, 0);
    w32(o + O_CACHED, 0);
    wi32(o + O_TICKS, a);
    wi32(o + O_RADIUS, b);
    wi32(o + O_PROGRESS, c);
    w32(o + O_CREATED, tick());
    w32(o + O_UNIT, 0);
    w32(o + O_NEXT, 0);
    w32(o + O_ATTACHED, 0);
    w32(o + O_FLAGS42, f);
    o
}

// ---- the list operations ----

#[inline(always)]
fn list_cell(u: u32, o: u32) -> u32 {
    if flags42(o) & 0x40000 != 0 {
        u + U_LIST2
    } else {
        u + U_LIST
    }
}

/// The cell holding block offset `target` (or the final 0 when target is 0) in the list starting at `start`.
fn find_cell(start: u32, target: u32) -> u32 {
    let mut cell = start;
    loop {
        let v = r32(cell);
        if v == target || v == 0 {
            return cell;
        }
        cell = lin(v) + O_NEXT;
    }
}

/// Inserting O before B (B 0 for the end of O's list).
pub fn insert_before(u: u32, o: u32, b: u32) {
    let cell = find_cell(list_cell(u, o), off(b));
    w32(o + O_UNIT, off(u));
    w32(o + O_NEXT, off(b));
    if b != 0 {
        set42(o, flags42(o) | (flags42(b) & 0x4000));
    }
    w32(cell, off(o));
}

/// Inserting O at the front of its list.
pub fn insert_front(u: u32, o: u32) {
    let first = lin(r32(list_cell(u, o)));
    insert_before(u, o, first);
}

/// Adding O to the tail of its list.
pub fn add_tail(u: u32, o: u32) {
    let cell = find_cell(list_cell(u, o), 0);
    w32(cell, off(o));
    w32(o + O_UNIT, off(u));
    w32(o + O_NEXT, 0);
}

/// Inserting O after the marked order (first list).
pub fn insert_after_marked(u: u32, o: u32) {
    w32(o + O_UNIT, off(u));
    set42(o, flags42(o) | 0x1000);
    let mut q = lin(r32(u + U_LIST));
    while q != 0 {
        if flags42(q) & 0x1000 != 0 {
            set42(q, flags42(q) & !0x1000);
            w32(o + O_NEXT, r32(q + O_NEXT));
            w32(q + O_NEXT, off(o));
            return;
        }
        q = next_of(q);
    }
    let cell = find_cell(u + U_LIST, 0);
    w32(o + O_NEXT, 0);
    w32(cell, off(o));
}

/// Inserting a command of kind K.
pub fn insert_command(u: u32, k: u32) {
    let o = new_order(k, 0, None, 0, 0, 0);
    set42(o, flags42(o) | 0x4000);
    insert_front(u, o);
}

/// Moving O to the back of the first list.
pub fn move_to_back(u: u32, o: u32) {
    let cell = find_cell(u + U_LIST, off(o));
    w32(cell, r32(o + O_NEXT));
    let last = find_cell(u + U_LIST, 0);
    w32(last, off(o));
    w32(o + O_NEXT, 0);
}

/// Removing O, measured against the order F.
pub fn remove(u: u32, o: u32, f: u32) {
    let mut cell = list_cell(u, o);
    loop {
        let v = r32(cell);
        if v == 0 {
            return;
        }
        if v == off(o) {
            break;
        }
        cell = lin(v) + O_NEXT;
    }
    w32(cell, r32(o + O_NEXT));
    if o != f {
        set42(o, flags42(o) | 0x10000);
    }
    end_of_order(o);
}

/// Deleting an order: removing it measured against the unit's first order.
pub fn delete_order(u: u32, o: u32) {
    let f = first_order(u);
    remove(u, o, f);
}

/// Every order of the first list that does not stay (or every one when `all`) is unlinked and ended.
fn unlink_first_list(u: u32, all: bool) {
    let f = first_order(u);
    let mut cell = u + U_LIST;
    loop {
        let v = r32(cell);
        if v == 0 {
            break;
        }
        let o = lin(v);
        let nx = r32(o + O_NEXT);
        if !all && flags42(o) & 0x4 != 0 {
            cell = o + O_NEXT;
            continue;
        }
        w32(cell, nx);
        if o != f {
            set42(o, flags42(o) | 0x10000);
        }
        end_of_order(o);
    }
}

/// Deleting the unit's orders (all `a`).
pub fn delete_all(u: u32, a: bool) {
    unlink_first_list(u, a);
    if a {
        loop {
            let v = r32(u + U_LIST2);
            if v == 0 {
                break;
            }
            let o = lin(v);
            let f = first_order(u);
            w32(u + U_LIST2, r32(o + O_NEXT));
            if o != f {
                set42(o, flags42(o) | 0x10000);
            }
            end_of_order(o);
        }
    }
}

/// Adding an order (kind K, queue q, target T, position P, a, b).
pub fn add_order(u: u32, k: u32, queue: u32, t: u32, p: Option<V3>, a: i32, b: i32) {
    let o = new_order(k, t, p, a, b, 0);
    if queue == 0 && flags42(o) & 0x40 == 0 {
        unlink_first_list(u, false);
    }
    if flags42(o) & 0x40000 == 0 {
        loop {
            let f = first_order(u);
            if f == 0 || flags42(f) & 0x4000 == 0 {
                break;
            }
            remove(u, f, f);
        }
    }
    let mut f = flags42(o) | 1;
    if queue == 0 {
        f |= 0x2000;
    }
    set42(o, f);
    if f & 0x40020 != 0 {
        insert_front(u, o);
    } else {
        insert_after_marked(u, o);
    }
}

// ---- the end of an order ----

pub fn end_of_order(o: u32) {
    let u = lin(r32(o + O_UNIT));
    if oflags(o) & 2 != 0 {
        let r = Run::new(u, o, 2);
        crate::kinds::run_kind(&r);
    }
    stop_script(&Run::new(u, o, 0));
    if has_motion(u) {
        let t = unsafe { unit_target(u) } as u32;
        let att = r32(o + O_ATTACHED);
        if t != 0 && t == att {
            m_set_target(u, 0);
            m_destroy_target(u, att);
        } else if att != 0 {
            m_destroy_target(u, att);
        }
        w32(o + O_ATTACHED, 0);
    }
    if flags42(o) & 0x10000 == 0 {
        release_w(u, 3);
    }
    unlink(r32(o + O_TARGET), off(o + O_LINK));
    unsafe { sim_free(o) };
}

// ---- targets for movement ----

pub fn release(r: &Run) {
    let att = r32(r.o + O_ATTACHED);
    if has_motion(r.u) && att != 0 {
        m_set_target(r.u, 0);
        m_destroy_target(r.u, att);
        w32(r.o + O_ATTACHED, 0);
    }
}

/// Attach target t (a block offset).
pub fn attach(r: &Run, t: u32) {
    if has_motion(r.u) {
        release(r);
        if t != 0 {
            w32(r.o + O_SUB, r32(r.o + O_SUB) & !0x3e0);
            m_set_target(r.u, t);
            w32(r.o + O_ATTACHED, t);
        }
    }
}

pub fn approach_goal(r: &Run, p: V3, rad: i32) {
    if !flying(r.d) {
        let t = unsafe { new_approach_radius(off(r.o) as i32, p[0], p[2], rad) } as u32;
        attach(r, t);
    } else {
        release(r);
    }
}

pub fn ring_goal(r: &Run, p: V3, r1: i32, r2: i32) {
    if !flying(r.d) {
        let t = unsafe { new_ring_approach(off(r.o) as i32, p[0], p[2], r1, r2) } as u32;
        attach(r, t);
    } else {
        release(r);
    }
}

/// The footprint marker (cell, size): both Point16 values passed by address.
pub fn marker_goal(r: &Run, cell: u32, size: u32) {
    if !flying(r.d) {
        let t = unsafe { new_point_marker(off(r.o) as i32, cell, size) } as u32;
        attach(r, t);
    } else {
        release(r);
    }
}

/// A path target to P.
pub fn path_target(r: &Run, p: V3) -> u32 {
    unsafe { new_path_order_at(off(r.o) as i32, addr_of(&p)) as u32 }
}

/// The move goal (P, rad).
pub fn move_goal(r: &Run, p: V3, rad: i32) {
    let t = path_target(r, p);
    m_approach_radius(r.u, t, rad as i16 as i32);
    attach(r, t);
}

// ---- speech, particles and scripts ----

pub fn announce(r: &Run, t: u32) {
    let f = flags42(r.o);
    if has(f, 0x2000) {
        set42(r.o, f & !0x2000);
        speech(r.u, 5, t);
    }
}

pub fn nano_point(n: u32) -> V3 {
    let mut out: V3 = [0; 3];
    unsafe { get_nano_piece_position(n, addr_of(&out)) };
    out = unsafe { core::ptr::read_volatile(&out) };
    out
}

/// The target box of V: (lo, hi).
pub fn target_box(v: u32) -> (V3, V3) {
    let e = unit_def(v);
    let x = ri32(v + U_POS_X);
    let y = ri32(v + U_POS_Y);
    let z = ri32(v + U_POS_Z);
    (
        [x.wrapping_add(ri32(e + D_MIN_X)), y, z.wrapping_add(ri32(e + D_MIN_Z))],
        [x.wrapping_add(ri32(e + D_MAX_X)), y.wrapping_add(ri32(e + D_MAX_Y)), z.wrapping_add(ri32(e + D_MAX_Z))],
    )
}
/// The model box of V: (lo, hi).
pub fn model_box(v: u32) -> (V3, V3) {
    let (mut lo, hi) = target_box(v);
    let e = unit_def(v);
    lo[1] = ri32(v + U_POS_Y).wrapping_add(ri32(e + D_MIN_Y));
    (lo, hi)
}

/// The build heading to P: the low 16 bits, unsigned, of Head(U.pos, P) - U.heading.
pub fn build_heading(u: u32, p: V3) -> u32 {
    (head(upos(u), p).wrapping_sub(ri16(u + U_HEADING)) as u32) & 0xffff
}

pub fn start_building_script(r: &Run, arg: u32) {
    let arg = arg & 0xffff;
    let idx = unsafe { find_script(r.u_script(), b"StartBuilding\0".as_ptr() as u32) };
    start_script(r.u, 2, idx, b"", 0, 1, [arg, 0, 0, 0]);
    unsafe { send_script_call(r.u, idx, 1, arg as i32, 0, 0, 0) };
    set42(r.o, flags42(r.o) | 0x40_0000);
}

pub fn stop_script(r: &Run) {
    if flags42(r.o) & 0x40_0000 != 0 {
        let idx = unsafe { find_script(r.u_script(), b"StopBuilding\0".as_ptr() as u32) };
        start_script(r.u, 2, idx, b"", 0, 0, [0, 0, 0, 0]);
        unsafe { send_script_call(r.u, idx, 0, 0, 0, 0, 0) };
        set42(r.o, flags42(r.o) & !0x40_0000);
    }
}

impl Run {
    pub fn u_script(&self) -> u32 {
        lin(r32(self.u + U_SCRIPT))
    }
}

/// START_SCRIPT "name" (form, update, count, a0, a1).
pub fn start_named(r: &Run, name: &[u8], form: u32, update: u32, count: u32, a0: u32, a1: u32) {
    start_script(r.u, form, 0, name, update, count, [a0, a1, 0, 0]);
}

/// The build stance wait (code): answer 2 (and flags) or 1.
pub fn stance_wait(r: &Run, code: u32) -> u32 {
    if r8(r.u + U_COB_STATE) & 1 == 0 {
        set_oflags(r.o, code | 0x4);
        2
    } else {
        1
    }
}

/// The script busy wait (code).
pub fn busy_wait(r: &Run, code: u32) -> u32 {
    if r8(r.u + U_COB_STATE) & 2 != 0 {
        set_oflags(r.o, code | 0x4);
        2
    } else {
        1
    }
}

/// The build gap test: out of build range.
pub fn out_of_build_range(r: &Run, p: V3, fx: i32, fy: i32) -> bool {
    let u = r.u;
    let a = ftol(rt::hyp(ri32(u + U_POS_X).wrapping_sub(p[0]), ri32(u + U_POS_Z).wrapping_sub(p[2])));
    let b = ftol(rt::hyp(ri16(u + U_FOOTPRINT), ri16(u + U_FOOTPRINT + 2)) * 8.0);
    let c = ftol(rt::hyp(fx, fy) * -8.0);
    let g = whole(a).wrapping_sub(b).wrapping_add(c);
    g > r16(r.d + D_BUILDRANGE) as i32
}

/// The leash test.
pub fn leash(r: &Run) -> bool {
    let p = progress(r.o);
    if p == 0 {
        return false;
    }
    let dx = ri16(r.u + U_X_WHOLE).wrapping_sub(ri16(r.o + O_START));
    let dz = ri16(r.u + U_Z_WHOLE).wrapping_sub(ri16(r.o + O_START + 2));
    ftol(rt::hyp(dx, dz)) >= p
}

/// The off-map return: when it holds, makes its effects and the caller answers 2.
pub fn off_map_return(r: &Run) -> bool {
    let g = game();
    if r32(r.u + U_SPATIAL) != r32(g + G_OVERFLOW_BUCKET) {
        return false;
    }
    let w = ri32(g + G_MAP_WIDTH);
    let h = ri32(g + G_MAP_HEIGHT);
    let m: V3 = [(w / 2) << 16, 0, (h / 2) << 16];
    let up = upos(r.u);
    let a = head(up, m);
    move_goal(r, padd(up, step(a, 0x3200000)), 0x80);
    gain(r.o, 0xe0);
    true
}

/// The climb preparation.
pub fn climb(r: &Run) {
    claim(r.u, 3);
    if r32(r.u + U_CARRIER) != 0 {
        attach_to_piece(r.u, 0, -1, 2);
    }
    set_state_bits(r.u, 1, 1);
    let m = r32(r.u + U_MOTION);
    if m != 0 && r8(lin(m) + 46) & 3 == 1 {
        m_flight_mode(r.u, 2);
        let t = path_target(r, upos(r.u));
        m_altitude(r.u, t, ri16(r.d + D_ALTITUDE) / 2);
        attach(r, t);
        gain(r.o, 0xe0);
    }
}

// ---- unit lists from imports ----

/// The units in range (P, rad): their records, appended to `out`; returns the count.
pub fn units_in_range(p: u32, rad: i32, out: *mut u32) -> usize {
    let mut n = 0usize;
    let mut skip = 0i32;
    let ids = scratch_ids() as u32;
    loop {
        let got = unsafe { crate::api::units_in_range(p, rad, skip, ids, 256) };
        let g = if got < 0 { 0 } else if got > 256 { 256 } else { got } as usize;
        let mut i = 0;
        while i < g {
            if n < BIG_LEN {
                let id = unsafe { scratch_ids().cast::<u16>().add(i).read() };
                unsafe { out.add(n).write(g_units().wrapping_add(UNIT_SIZE.wrapping_mul(id as u32))) };
                n += 1;
            }
            i += 1;
        }
        if got == 256 {
            skip += got;
        } else {
            break;
        }
    }
    n
}

/// Repairable (V) for the unit u.
pub fn repairable(u: u32, v: u32) -> bool {
    let p = unit_player(u);
    if v == u {
        return false;
    }
    let vp = unit_player(v);
    if !allied(p, player_index(vp)) {
        return false;
    }
    if unit_flags(v) & 3 != 1 {
        return false;
    }
    if repaired(v) && build_left_zero(v) {
        return false;
    }
    if r8(v + U_LAST_ATTACKER_SLOT) == player_index(p) && r8(v + U_LAST_DAMAGE_TYPE) == 5 {
        return false;
    }
    true
}

/// The repairable list (r) of U.
pub fn repairable_list(u: u32, rad: i32, out: *mut u32) -> usize {
    let up = u + U_POS;
    let n = units_in_range(up, rad, out);
    let mut k = 0;
    let mut i = 0;
    while i < n {
        if repairable(u, unsafe { out.add(i).read() }) {
            unsafe { out.add(k).write(out.add(i).read()) };
            k += 1;
        }
        i += 1;
    }
    k
}

/// The ground allies (r) of U.
pub fn ground_allies(u: u32, rad: i32, out: *mut u32) -> usize {
    let n = units_in_range(u + U_POS, rad, out);
    let up = unit_player(u);
    let ui = player_index(up);
    let mut k = 0;
    let mut i = 0;
    while i < n {
        let v = unsafe { out.add(i).read() };
        let vp = unit_player(v);
        if allied(vp, ui) && !has(def_flags1(unit_def(v)), 0x800) && v != u {
            unsafe { out.add(k).write(v) };
            k += 1;
        }
        i += 1;
    }
    k
}

/// The enemy list (P, rad): pointer to the words and their count.
pub fn enemy_list(u: u32, p: u32, rad: i32) -> (u32, usize) {
    let words = scratch_words() as u32;
    let n = unsafe { get_visible_enemies_in_radius(r8(u + U_PLAYER_INDEX) as i32, p, rad, 0, words, 64) };
    if n > 64 {
        let big = scratch_big() as u32;
        let cap = if (n as usize) > BIG_LEN { BIG_LEN } else { n as usize };
        let n2 = unsafe { get_visible_enemies_in_radius(r8(u + U_PLAYER_INDEX) as i32, p, rad, 0, big, cap as i32) };
        let m = if n2 < 0 { 0 } else if (n2 as usize) < cap { n2 as usize } else { cap };
        (big, m)
    } else {
        let m = if n < 0 { 0 } else { n as usize };
        (words, m)
    }
}

/// The enemy count (P, rad) only: one call.
pub fn enemy_count(u: u32, p: u32, rad: i32) -> i32 {
    unsafe { get_visible_enemies_in_radius(r8(u + U_PLAYER_INDEX) as i32, p, rad, 0, scratch_words() as u32, 64) }
}

/// The pad query: (pointer to the pad words, count).
pub fn pad_query(u: u32) -> (u32, usize) {
    let words = scratch_words() as u32;
    let pi = player_index(unit_player(u)) as i32;
    let n = unsafe { get_factories_in_radius(pi, u + U_POS, 0xf00, words, 64) };
    if n > 64 {
        let big = scratch_big() as u32;
        let cap = if (n as usize) > BIG_LEN { BIG_LEN } else { n as usize };
        let n2 = unsafe { get_factories_in_radius(pi, u + U_POS, 0xf00, big, cap as i32) };
        let m = if n2 < 0 { 0 } else if (n2 as usize) < cap { n2 as usize } else { cap };
        (big, m)
    } else {
        let m = if n < 0 { 0 } else { n as usize };
        (words, m)
    }
}

/// The pad diversion; true when it happens.
pub fn pad_diversion(r: &Run) -> bool {
    if !damaged(r.u) {
        return false;
    }
    let (buf, n) = pad_query(r.u);
    if n == 0 {
        return false;
    }
    release(r);
    let k = unsafe { random_int(n as i32) };
    let pad = lin(r32(buf + 4 * (k as u32)));
    let o = new_order(kid(53), pad, None, 0, 0, 0);
    insert_front(r.u, o);
    set_oflags(r.o, 0);
    true
}

/// The landing pad search (H, p): the slot found, or -1.
pub fn landing_pad_search(h: u32, p: i32) -> i32 {
    if p != -1 && unsafe { is_pad_slot_free(h, p) } != 0 {
        return p;
    }
    let mut q = [-1i32; 4];
    unsafe {
        query_script(
            lin(r32(h + U_SCRIPT)),
            b"QueryLandingPad\0".as_ptr() as u32,
            q.as_mut_ptr() as u32,
            q.as_mut_ptr().add(1) as u32,
            q.as_mut_ptr().add(2) as u32,
            q.as_mut_ptr().add(3) as u32,
        );
    }
    let q = unsafe { core::ptr::read_volatile(&q) };
    let mut i = 0;
    while i < 4 {
        if q[i] != -1 && unsafe { is_pad_slot_free(h, q[i]) } != 0 {
            return q[i];
        }
        i += 1;
    }
    -1
}

// ---- the attack and repair orders ----

pub fn attack_order(r: &Run, v: u32, forced: bool) -> bool {
    let u = r.u;
    if v == u {
        return false;
    }
    let f = unit_flags(u);
    if !forced && f & UF_MOVE_ORDER == 0 {
        return false;
    }
    if !forced && f & UF_FIRE_ORDER == 0 {
        return false;
    }
    let k = crate::gettype::get_order_type(3, u, v, 0);
    if k == 0 {
        return false;
    }
    if !forced && f & UF_MOVE_ORDER == 0x40000 {
        let rr = crate::gettype::get_order_type(2, u, 0, u + U_POS);
        let o1 = new_order(rr, 0, Some(upos(u)), 0, 0, 0);
        insert_front(u, o1);
        let o2 = new_order(k, v, None, 0, 0, r16(r.d + D_LEASH) as i32);
        set_start(o2, ri16(u + U_X_WHOLE), ri16(u + U_Z_WHOLE));
        insert_front(u, o2);
    } else {
        let o2 = new_order(k, v, None, 0, 0, 0);
        insert_front(u, o2);
    }
    true
}

pub fn repair_order(r: &Run, v: u32) -> bool {
    let u = r.u;
    let k = crate::gettype::get_order_type(8, u, v, 0);
    if k == 0 {
        return false;
    }
    let m = unit_flags(u) & UF_MOVE_ORDER;
    match m {
        0 | 0x40000 => {
            let rr = crate::gettype::get_order_type(2, u, 0, u + U_POS);
            let o1 = new_order(rr, 0, Some(upos(u)), 0, 0, 0);
            insert_front(u, o1);
            let prog = if m == 0 { ri16(r.d + D_RANGE) } else { r16(r.d + D_LEASH) as i32 };
            let o2 = new_order(k, v, None, 0, 0, prog);
            set_start(o2, ri16(u + U_X_WHOLE), ri16(u + U_Z_WHOLE));
            insert_front(u, o2);
            true
        }
        0x80000 => {
            let o2 = new_order(k, v, None, 0, 0, 0);
            insert_front(u, o2);
            true
        }
        _ => false,
    }
}

/// The free weapons of ATTACKED / the guard kinds. `first_reach` asks WeaponCanReachUnit(U, A, i) first.
pub fn free_weapons(u: u32, a: u32, first_reach: bool) {
    let d = unit_def(u);
    let mut i = 0u32;
    while i < 3 {
        let wf = u_weapon_flags(u, i);
        if wf & 0x2 != 0 && wf & 0x10 != 0 {
            let mut go = true;
            if first_reach {
                go = unsafe { weapon_can_reach_unit(u, a, i as i32) } != 0;
            }
            if go {
                let wd = lin(u_weapon_def(u, i));
                if r32(wd + W_FLAGS) & 0x4000000 == 0 && crate::hooks::can_target(u, i, a) {
                    let w = unsafe { get_weapon_target_unit(u, i as i32) };
                    let mut hit = false;
                    if w == 0 {
                        hit = true;
                    } else if unsafe { weapon_can_reach_unit(u, w, i as i32) } == 0 {
                        hit = true;
                    } else if def_weapon_cats_contain(d, i, r16(w + U_DEF_INDEX)) {
                        hit = true;
                    }
                    if hit {
                        t_set_unit(u, i, a);
                    }
                }
            }
        }
        i += 1;
    }
}
