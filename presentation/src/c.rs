//! Chapter 4.C: the units and their models (4.C).
//!
//! Memory: a header in the region `R_C` (the pose stamp, the light); in the permanent arena one record for each unit number (< `UCAP`), one
//! for each model feature spot (< `FCAP`) and a scratch record. A record holds the pose angles, the flags (kept picture, full,
//! has a last pose, draw count not 0), the last drawn `buildLeft`, the address of the unit's piece bytes (the cached and
//! shaded bits of each piece of the last drawn pose, one byte each, made from the permanent arena when the unit is first
//! drawn) with its capacity and the piece count of the last draw.

use crate::formats::{walk, Tdo};
use crate::math::{s16, whole};
use crate::mem::*;
use crate::view::*;
use crate::{defs, e, frame};

const UCAP: usize = UNIT_IDS;
const FCAP: usize = 2048;
pub const REC: usize = 40;
const HDR: usize = R_C;
const RECS_LEN: usize = (UCAP + FCAP + 1) * REC;

/// The records: the units', the feature spots', then one for a unit number past them. Made at each match load, 0 before the first.
#[inline]
pub unsafe fn urecs() -> usize {
    r32(HDR + H_RECS) as usize
}
unsafe fn frecs() -> usize {
    urecs() + UCAP * REC
}

// the header
const H_STAMP: usize = 0;
const H_LIGHT_SET: usize = 4;
const H_LIGHT: usize = 8;
const H_RECS: usize = 20;
const H_CARGO: usize = 24; // the frame + 1 `any_cargo` looked in, and its answer

// a record
const R_BANK: usize = 0;
const R_HEADING: usize = 2;
const R_PITCH: usize = 4;
const R_FLAGS: usize = 6;
const R_BUILD: usize = 8;
const R_MEM: usize = 12;
const R_CAP: usize = 16;
const R_CELL: usize = 8; // features: cellX, cellZ (u16 each; the build field is not used)
const R_FIDX: usize = 20; // features: featureIndex + 1
pub const R_PIC: usize = 24; // the start + 1 of the stretch that holds the kept picture, 0 for none (4.C.6a)
pub const R_SHAD: usize = 28; // the same for the shadow picture
pub const R_MASK: usize = 32; // the block of the kept picture's non-key pixels a structure's shadow is cut by (pic::kept_mask)
const R_AUX: usize = 22; // units: the piece count of the last draw; features: the stamp of the last frame that had the row

const F_PIC: u32 = 1; // a kept picture exists
const F_FULL: u32 = 2; // ... and it is full
const F_LAST: u32 = 4; // a last drawn pose exists
const F_COUNT: u32 = 8; // the draw count is not 0

// DisplayModelItem
const I_SIZE: usize = 88;
const PC: usize = 60;

const LIGHT_DEFAULT: [u32; 3] = [0xbf4c_cccd, 0x3f80_0000, 0x3e80_0000];

#[inline]
unsafe fn urec(id: u32) -> usize {
    if (id as usize) < UCAP {
        urecs() + id as usize * REC
    } else {
        let scratch = frecs() + FCAP * REC;
        zero(scratch, REC);
        scratch
    }
}

#[inline]
unsafe fn flags_of(rec: usize) -> u32 {
    r8(rec + R_FLAGS)
}
#[inline]
unsafe fn set_flag(rec: usize, f: u32, on: bool) {
    let v = flags_of(rec);
    w8(rec + R_FLAGS, if on { v | f } else { v & !f });
}

/// A match is set up: every unit's memory is clear (the light is the session's and stays).
pub unsafe fn match_start() {
    crate::pic::mask_reset();
    w32(HDR + H_RECS, alloc(RECS_LEN) as u32);
    w32(HDR + H_STAMP, 0);
    crate::pic::match_start();
}

/// Clears the memory record but keeps the piece bytes for reuse.
/// The record's mask block (`pic::kept_mask`) is made again from the posed item; the old block is given back first.
unsafe fn set_mask(rec: usize, pm: &crate::pic::Posed) {
    crate::pic::release_mask(r32(rec + R_MASK) as usize);
    w32(rec + R_MASK, 0);
    w32(rec + R_MASK, crate::pic::kept_mask(pm) as u32);
}

#[inline(never)]
unsafe fn clear_rec(rec: usize) {
    crate::pic::release_mask(r32(rec + R_MASK) as usize);
    crate::pic::free(rec, false);
    crate::pic::free(rec, true);
    let mem = r32(rec + R_MEM);
    let cap = r32(rec + R_CAP);
    zero(rec, REC);
    w32(rec + R_MEM, mem);
    w32(rec + R_CAP, cap);
}

/// Applies the frame's poses and `SIM_EVENT_REMOVE_UNIT_SPEECH` events in tick order (4.C.5, State 3.C); called once, before
/// the frame's first item, when the frame has a view. Also keeps the model feature spots (3.C).
#[inline(never)]
pub unsafe fn apply_poses() {
    let ne = frame::event_count();
    let np = frame::pose_count();
    let mut i = 0;
    let mut j = 0;
    loop {
        // skip the continuation records and the other kinds
        while i < ne {
            let ev = frame::event_at(i);
            if frame::ev_is_continuation(ev) || frame::ev_kind(ev) != frame::EV_REMOVE_UNIT_SPEECH {
                i += 1;
            } else {
                break;
            }
        }
        if i >= ne && j >= np {
            break;
        }
        let take_event = if i >= ne {
            false
        } else if j >= np {
            true
        } else {
            frame::ev_tick(frame::event_at(i)) <= ri32(frame::pose_at(j))
        };
        if take_event {
            remove_unit(frame::ev_arg(frame::event_at(i), 0) as u32);
            i += 1;
        } else {
            let p = frame::pose_at(j);
            let id = r32(p + 4);
            if (id as usize) < UCAP {
                let rec = urecs() + id as usize * REC;
                w16(rec + R_BANK, r16(p + 8));
                w16(rec + R_HEADING, r16(p + 10));
                w16(rec + R_PITCH, r16(p + 12));
                if r16(p + 14) != 0 {
                    set_flag(rec, F_COUNT, false);
                }
            }
            j += 1;
        }
    }
    sync_feature_spots();
}

/// A `SIM_EVENT_REMOVE_UNIT_SPEECH` of unit `id`: clears its memory.
pub unsafe fn remove_unit(id: u32) {
    if (id as usize) < UCAP {
        clear_rec(urecs() + id as usize * REC);
    }
}

/// The model feature spots of the frame's view (3.C): a spot's memory is made by the first frame whose view has a model row with its
/// number, and dropped when a model row with that number has another `featureIndex`, `cellX` or `cellZ` (the same frame makes it
/// anew), or when no model row has the number and no row with `drawn` 0 stands on the memory's cell with its `featureIndex`.
#[inline(never)]
unsafe fn sync_feature_spots() {
    let stamp = r32(HDR + H_STAMP).wrapping_add(1);
    w32(HDR + H_STAMP, stamp);
    let st = stamp & 0xffff;
    let v = view();
    if v == 0 {
        return;
    }
    let n = r32(v + V_FEATURE_COUNT) as usize;
    // the rows with `model` and `drawn` 1, as the frame's scan of the rows listed them (or all the rows, tested here)
    let models = crate::b::model_rows();
    for i in 0..models.map_or(n, |m| m.1) {
        let k = match models {
            Some((at, _)) => r16(at + i * 2) as usize,
            None => i,
        };
        let f = v + V_FEATURES + k * F_SIZE;
        if r8(f + F_MODEL) != 1 || r8(f + F_DRAWN) != 1 {
            continue;
        }
        let spot = r16(f + F_SPOT);
        if spot & 0x800 == 0 {
            continue;
        }
        let rec = frecs() + (spot as usize & 0x7ff) * REC;
        let fi = r16(f + F_FEATURE_INDEX) + 1;
        let (cx, cz) = (r16(f + F_CELL_X), r16(f + F_CELL_Z));
        if r16(rec + R_FIDX) != 0 && (r16(rec + R_FIDX) != fi || r16(rec + R_CELL) != cx || r16(rec + R_CELL + 2) != cz) {
            drop_feature_memory(rec);
        }
        w16(rec + R_FIDX, fi);
        w16(rec + R_CELL, cx);
        w16(rec + R_CELL + 2, cz);
        w16(rec + R_AUX, st);
    }
    let sorted = crate::b::rows_sorted();
    for k in 0..FCAP {
        let rec = frecs() + k * REC;
        if r16(rec + R_FIDX) == 0 || r16(rec + R_AUX) == st {
            continue;
        }
        // out of the viewer's sight: a row with `drawn` 0 on the memory's cell with its `featureIndex` keeps it. Rows in map
        // order have the cell's rows together, found by halving
        let (cx, cz, fi) = (r16(rec + R_CELL), r16(rec + R_CELL + 2), r16(rec + R_FIDX));
        let (from, to) = if sorted { (crate::b::first_row(v, n, cz << 16 | cx), n) } else { (0, n) };
        let mut keep = false;
        for j in from..to {
            let f = v + V_FEATURES + j * F_SIZE;
            if sorted && crate::b::row_key(f) != cz << 16 | cx {
                break;
            }
            if r8(f + F_DRAWN) == 0 && r16(f + F_CELL_X) == cx && r16(f + F_CELL_Z) == cz && r16(f + F_FEATURE_INDEX) + 1 == fi {
                keep = true;
                break;
            }
        }
        if !keep {
            drop_feature_memory(rec);
        } else {
            // the stamp is 16 bits: a kept record is stamped with this frame's so that none outlives a wrap of it
            w16(rec + R_AUX, st);
        }
    }
}

/// A feature's memory goes (its kept picture stays in its stretch of the picture memory, holding none, 4.C.6a).
unsafe fn drop_feature_memory(rec: usize) {
    crate::pic::release_mask(r32(rec + R_MASK) as usize);
    crate::pic::free(rec, false);
    crate::pic::free(rec, true);
    zero(rec, REC);
}

/// The picture of memory record `idx` (units first, then the feature spots) is lost to a later one (4.C.6a).
#[inline(never)]
pub unsafe fn pic_lost(idx: u32, shadow: bool) {
    let rec = urecs() + idx as usize * REC;
    if shadow {
        w32(rec + R_SHAD, 0);
    } else {
        set_flag(rec, F_PIC | F_FULL, false);
        w32(rec + R_PIC, 0);
    }
}

/// Every kept picture is dropped (the console lines `Shading`, `AntiAlias`, `Shadow`, `RCache`, `light` and the options
/// switches of those names: 4.C.9).
#[inline(never)]
pub unsafe fn drop_pictures() {
    if urecs() == 0 {
        return;
    }
    for k in 0..UCAP + FCAP {
        let rec = urecs() + k * REC;
        set_flag(rec, F_PIC | F_FULL, false);
        w32(rec + R_PIC, 0);
        w32(rec + R_SHAD, 0);
    }
    crate::pic::reset();
}

/// The console line `light a b c` (4.C.9): the singles `a * 0.01f`, `b * 0.01f`, `c * 0.01f`; drops every kept picture.
pub unsafe fn set_light(a: i32, b: i32, c: i32) {
    w32(HDR + H_LIGHT_SET, 1);
    w32(HDR + H_LIGHT, ((a as f32) * 0.01f32).to_bits());
    w32(HDR + H_LIGHT + 4, ((b as f32) * 0.01f32).to_bits());
    w32(HDR + H_LIGHT + 8, ((c as f32) * 0.01f32).to_bits());
    drop_pictures();
}

unsafe fn light(i: usize) -> u32 {
    if r32(HDR + H_LIGHT_SET) != 0 {
        r32(HDR + H_LIGHT + i * 4)
    } else {
        LIGHT_DEFAULT[i]
    }
}

/// The single's bits are not 0.0 (or -0.0).
#[inline]
fn nonzero(bits: u32) -> bool {
    bits << 1 != 0
}

unsafe fn player_colour(owner: u32) -> u32 {
    if owner < 10 {
        r8(view() + V_PLAYERS + owner as usize * P_SIZE + P_COLOR)
    } else {
        0
    }
}

/// The pose-angle step (4.C.5, the draw): true when the unit is turned in this frame.
#[inline(never)]
unsafe fn step_angles(rec: usize, bank: i32, heading: i32, pitch: i32) -> bool {
    let pb = ri16(rec + R_BANK);
    let ph = ri16(rec + R_HEADING);
    let pp = ri16(rec + R_PITCH);
    let turned = s16(pb.wrapping_sub(bank)).unsigned_abs() >= 8
        || s16(ph.wrapping_sub(heading)).unsigned_abs() >= 8
        || s16(pp.wrapping_sub(pitch)).unsigned_abs() >= 8;
    if turned {
        w16(rec + R_BANK, bank as u32);
        w16(rec + R_HEADING, heading as u32);
        w16(rec + R_PITCH, pitch as u32);
    }
    turned
}

/// The number of the unit's view rows that belong to its pose list.
#[inline(never)]
unsafe fn row_count(u: usize, model: Option<&'static defs::Model>) -> usize {
    let cnt = match model {
        Some(m) => m.n as usize,
        None => 0,
    };
    let first = r32(u + U_FIRST_PIECE) as usize;
    let pc = r32(u + U_PIECE_COUNT) as usize;
    let cap = V_PIECE_ROWS.saturating_sub(first);
    pc.min(cnt).min(cap)
}

/// Steps 1 and 2 of 4.C.6 (with the pose-angle step) for the unit whose row is `u`.
#[inline(never)]
unsafe fn prep(u: usize, rec: usize, model: Option<&'static defs::Model>) {
    let turned = step_angles(rec, ri16(u + U_BANK), ri16(u + U_HEADING), ri16(u + U_PITCH));
    let n = row_count(u, model);
    let first = r32(u + U_FIRST_PIECE) as usize;
    let rows = view() + V_PIECES + first * PC_SIZE;
    if n as u32 > r32(rec + R_CAP) {
        let m = alloc(n);
        w32(rec + R_MEM, m as u32);
        w32(rec + R_CAP, n as u32);
        set_flag(rec, F_LAST, false);
    }
    let mem = r32(rec + R_MEM) as usize;
    let build = r32(u + U_BUILD_LEFT);
    let mut lost = false;
    let had = flags_of(rec) & F_LAST != 0;
    let last_n = (r16(rec + R_AUX) as usize).min(n);
    for q in 0..n {
        let b = r8(rows + q * PC_SIZE + PC_CACHE_FLAGS) & 6;
        if had && q < last_n && r8(mem + q) != b {
            lost = true;
        }
        w8(mem + q, b);
    }
    w16(rec + R_AUX, n as u32);
    if had && nonzero(r32(rec + R_BUILD)) && !nonzero(build) {
        lost = true;
    }
    w32(rec + R_BUILD, build);
    set_flag(rec, F_LAST, true);
    if lost {
        set_flag(rec, F_PIC | F_FULL, false);
        crate::pic::free(rec, false);
    }
    // step 2: the root piece's bit 2
    if turned {
        let root_cached = match model {
            Some(m) => {
                let rp = m.root_pos as usize;
                rp >= n || r8(rows + rp * PC_SIZE + PC_CACHE_FLAGS) & 2 != 0
            }
            None => true,
        };
        if root_cached {
            set_flag(rec, F_COUNT, false);
        }
    }
}

/// Step 3 of 4.C.6: 1 (`n`), 2 (`k`) or 0 (`-`).
#[inline(never)]
unsafe fn cache_letter(rec: usize, structure: bool, zbuf: bool, build_nz: bool, uflags: u32) -> u32 {
    let f = flags_of(rec);
    let pic = f & F_PIC != 0;
    let fresh = f & F_COUNT == 0
        || (structure && !pic)
        || (zbuf && !pic)
        || (structure && build_nz && uflags & 0x2000 != 0 && pic && f & F_FULL == 0);
    if fresh {
        1
    } else if pic {
        2
    } else {
        0
    }
}

/// After a `model` item: the picture a fresh item made and the draw count.
unsafe fn after_model(rec: usize) {
    set_flag(rec, F_COUNT, true);
}

/// A kept picture (4.C.6a): the item's picture is made, in the memory, full or plain.
unsafe fn make_kept(rec: usize, bytes: u32, full: bool) {
    crate::pic::make(rec, bytes, false);
    if r32(rec + R_PIC) != 0 {
        set_flag(rec, F_PIC, true);
        set_flag(rec, F_FULL, full);
    }
}

/// The posed model of an item written by `emit` or `draw_feature_model`: `pose` holds the file offset of each piece.
unsafe fn posed(it: usize, tdo: Tdo, pose: usize, n: usize) -> crate::pic::Posed {
    crate::pic::Posed { it, tdo, pose, n }
}

/// The bytes of the picture a `model` or `cargo` item makes (kept: `w * h + 32`, twice for a full one).
unsafe fn item_bytes(p: &crate::pic::Posed, full: bool) -> u32 {
    let (w, h) = crate::pic::measure(p, false);
    crate::pic::kept_bytes(w, h, full)
}

/// The bytes of the shadow picture `32 + L` of a posed model (4.C.6a): `L` the bytes of its pixels compressed row by row.
unsafe fn shadow_bytes(p: &crate::pic::Posed, rec: usize) -> u32 {
    let n = 32 + crate::pic::shadow_len(p, r32(rec + R_MASK) as usize);
    n
}

#[inline]
unsafe fn set_i(it: usize, off: usize, v: i32) {
    wi32(it + off, v);
}

/// The common fields of an item: positions, colour, build, cloak, light, key.
#[inline(never)]
unsafe fn fill_common(it: usize, ux: i32, uy: i32, uz: i32, key_kind: u32, key: u32, cloak: bool, colour: u32, build: u32) {
    let sx = e::scroll_x();
    let sy = e::scroll_y();
    set_i(it, 8, whole(ux.wrapping_sub(sx.wrapping_shl(16))) + 128);
    set_i(it, 12, whole(uz.wrapping_sub(sy.wrapping_shl(16))) - (whole(uy) >> 1) + 32);
    set_i(it, 16, ux);
    set_i(it, 20, uy);
    set_i(it, 24, uz);
    w32(it + 40, colour);
    w32(it + 44, build);
    w32(it + 48, (cloak || crate::a::overlay_mode() != 0) as u32);
    w32(it + 52, light(0));
    w32(it + 56, light(1));
    w32(it + 60, light(2));
    w32(it + 64, key_kind);
    w32(it + 68, key);
}

/// Writes piece `q` of the item from the model's piece `p`; `row` is the view row (0 for none).
#[inline(never)]
unsafe fn fill_piece(dst: usize, p: crate::formats::Piece, row: usize) {
    zero(dst, PC);
    let nm = p.name();
    let n = nm.len().min(31);
    copy(dst, nm.as_ptr() as usize, n);
    if row == 0 {
        let shown = p.vertex_count() >= 3;
        wi32(dst + 32, 6 | shown as i32);
    } else {
        let flags = (r8(row + PC_SHOWN) & 1) | (r8(row + PC_CACHE_FLAGS) & 6);
        w32(dst + 32, flags);
        wi32(dst + 36, ri16(row + PC_ROT_X));
        wi32(dst + 40, ri16(row + PC_ROT_Y));
        wi32(dst + 44, ri16(row + PC_ROT_Z));
        wi32(dst + 48, ri32(row + PC_X));
        wi32(dst + 52, ri32(row + PC_Y));
        wi32(dst + 56, ri32(row + PC_Z));
    }
}

/// Makes the `model` (or `cargo`) item of a unit and calls the display; returns the cache letter.
#[inline(never)]
unsafe fn emit(u: usize, rec: usize, def: u32, cargo: bool) -> (u32, usize) {
    let ud = match defs::unit(def) {
        Some(d) => d,
        None => return (0, 0),
    };
    let model = defs::model(def);
    let cnt = match model {
        Some(m) => m.n as usize,
        None => 0,
    };
    let it = tmp_alloc(I_SIZE + cnt * PC);
    let id = r16(u + U_ID);
    let owner = r8(u + U_OWNER);
    let build = r32(u + U_BUILD_LEFT);
    let build_nz = nonzero(build);
    let structure = r8(u + U_IMMOBILE) == 1;
    let uflags = r32(u + U_FLAGS);
    let act = r8(u + U_ACTIVATE_FLAGS);
    w32(it, ud.name.as_ptr() as u32);
    w32(it + 4, ud.obj.as_ptr() as u32);
    fill_common(it, ri32(u + U_X), ri32(u + U_Y), ri32(u + U_Z), 0, id, act & 4 != 0, player_colour(owner), build);
    set_i(it, 28, ri16(rec + R_BANK));
    set_i(it, 32, ri16(rec + R_HEADING));
    set_i(it, 36, ri16(rec + R_PITCH));
    let zb = ud.zbuffer == 1;
    let letter = cache_letter(rec, structure, zb, build_nz, uflags);
    w32(it + 72, letter);
    let mut draw = 16u32;
    if structure {
        draw |= 1;
    }
    let m = if structure { act & 1 != 0 } else { r8(u + U_MOVED) == 1 };
    if m {
        draw |= 2;
    }
    if uflags & 0x200 != 0 || owner == r8(view() + V_VIEWER) {
        draw |= 4;
    }
    if zb {
        draw |= 8;
    }
    // 4.C.4 `n`: no shadow, by the definition (a), the option shadows (b) or the option unit shadows (c); a `cargo` item has (a) only
    let plane = match letter {
        1 => zb || build_nz,
        2 => flags_of(rec) & F_FULL != 0,
        _ => false,
    };
    let no_shadow = ud.nodraw_shadow == 1
        || (!cargo
            && (!crate::pic::shadows_on()
                || (!crate::pic::tshadows_on() && ((!structure && ud.digger != 1) || (ud.digger == 1 && !plane)))));
    if no_shadow {
        draw |= 32;
    }
    if ud.digger == 1 {
        draw |= 64;
    }
    if ud.hover == 1 {
        draw |= 128;
    }
    // `r` and `p`
    let r_item = !cargo
        && letter == 2
        && structure
        && ud.nodraw_shadow == 0
        && ud.digger == 0
        && crate::pic::shadows_on()
        && r32(rec + R_SHAD) == 0;
    if r_item {
        draw |= 256;
        if let Some(mo) = model {
            // `p` needs the item's pieces, which are written here first
            let n = row_count(u, model);
            let rows = view() + V_PIECES + r32(u + U_FIRST_PIECE) as usize * PC_SIZE;
            for q in 0..cnt {
                let row = if q < n { rows + q * PC_SIZE } else { 0 };
                fill_piece(it + I_SIZE + q * PC, mo.piece(q), row);
            }
            let pm = posed(it, mo.tdo, mo.pose as usize, mo.n as usize);
            if crate::pic::shadow_takes_own(rec, shadow_bytes(&pm, rec)) {
                draw |= 512;
            }
        }
    }
    if structure {
        // 4.C.4: `l` while the shading option is off and `a` while the anti-alias option is off (interface spec 4.8.3)
        if crate::dlg::shading_off() {
            draw |= 1024;
        }
        if crate::dlg::antialias_off() {
            draw |= 2048;
        }
    }
    w32(it + 76, draw);
    w32(it + 80, cnt as u32);
    w32(it + 84, (it + I_SIZE) as u32);
    if let Some(mo) = model {
        let n = row_count(u, model);
        let rows = view() + V_PIECES + r32(u + U_FIRST_PIECE) as usize * PC_SIZE;
        for q in 0..cnt {
            let row = if q < n { rows + q * PC_SIZE } else { 0 };
            fill_piece(it + I_SIZE + q * PC, mo.piece(q), row);
        }
    }
    if cargo {
        crate::display::Cargo(it as i32);
    } else {
        crate::display::Model(it as i32);
        after_model(rec);
    }
    (letter, it)
}

/// Whether any unit of the frame's view is carried, looked for once a frame: the scan of `cargo_chain` is over every unit.
unsafe fn any_cargo() -> bool {
    let frame = g().frame as u32;
    if r32(HDR + H_CARGO) != frame.wrapping_add(1) {
        let v = view();
        let n = r32(v + V_UNIT_COUNT) as usize;
        w32(HDR + H_CARGO, frame.wrapping_add(1));
        w32(HDR + H_CARGO + 4, (0..n).any(|i| r16(v + V_UNITS + i * U_SIZE + U_CARRIER) != 0) as u32);
    }
    r32(HDR + H_CARGO + 4) != 0
}

/// The cargo of the carrier `u` in the chain's order: the row indices are written to `out`; returns their count. `scratch`
/// holds `2 * unit count` words.
#[inline(never)]
unsafe fn cargo_chain(u: usize, scratch: usize, out: usize) -> usize {
    if !any_cargo() {
        return 0;
    }
    let v = view();
    let nu = r32(v + V_UNIT_COUNT) as usize;
    let want = r16(u + U_ID) + 1;
    let mut k = 0;
    for i in 0..nu {
        let row = v + V_UNITS + i * U_SIZE;
        if r16(row + U_CARRIER) == want {
            w32(scratch + k * 4, i as u32);
            k += 1;
        }
    }
    if k == 0 {
        return 0;
    }
    let next = |i: u32| r16(v + V_UNITS_MORE + i as usize * UM_SIZE + UM_NEXT_CARGO);
    let id_of = |i: u32| r16(v + V_UNITS + i as usize * U_SIZE + U_ID);
    // the head: no other cargo of the carrier names it
    let mut head = r32(scratch);
    for a in 0..k {
        let ia = r32(scratch + a * 4);
        let mut named = false;
        for b in 0..k {
            if b != a && next(r32(scratch + b * 4)) == id_of(ia) + 1 {
                named = true;
                break;
            }
        }
        if !named {
            head = ia;
            break;
        }
    }
    let mut n = 0;
    let mut cur = head;
    loop {
        w32(out + n * 4, cur);
        n += 1;
        if n > k {
            break;
        }
        let nx = next(cur);
        if nx == 0 {
            break;
        }
        // the unit whose id is nx - 1
        let mut found = None;
        for b in 0..k {
            let ib = r32(scratch + b * 4);
            if id_of(ib) + 1 == nx {
                found = Some(ib);
                break;
            }
        }
        match found {
            Some(ib) => cur = ib,
            None => break,
        }
    }
    n.min(k)
}

/// Draws the unit whose `ViewUnit` row is at `u`: its `model` item and its `cargo` items (4.C.2 to 4.C.7); the selection box
/// is made by the caller.
#[inline(never)]
pub unsafe fn draw_unit(u: usize) {
    if r16(u + U_CARRIER) != 0 {
        return;
    }
    let def = r16(u + U_UNIT_DEF_INDEX);
    if !defs::has_script(def) {
        return;
    }
    if defs::unit(def).is_none() {
        return;
    }
    let rec = urec(r16(u + U_ID));
    prep(u, rec, defs::model(def));
    // the cargo, in the carrier's chain order; each follows steps 1 and 2 before the carrier's item
    let tm = tmp_mark();
    let v = view();
    let nu = r32(v + V_UNIT_COUNT) as usize;
    let scratch = tmp_alloc(nu * 8 + 8);
    let out = scratch + nu * 4;
    let k = cargo_chain(u, scratch, out);
    for a in 0..k {
        let c = v + V_UNITS + r32(out + a * 4) as usize * U_SIZE;
        let cdef = r16(c + U_UNIT_DEF_INDEX);
        if r32(c + U_FLAGS) & 0x20000 != 0 || defs::unit(cdef).is_none() {
            w32(out + a * 4, u32::MAX);
            continue;
        }
        prep(c, urec(r16(c + U_ID)), defs::model(cdef));
    }
    let (letter, it) = emit(u, rec, def, false);
    let items = tmp_alloc(k * 4 + 4);
    for a in 0..k {
        let ci = r32(out + a * 4);
        if ci == u32::MAX {
            w32(items + a * 4, 0);
            continue;
        }
        let c = v + V_UNITS + ci as usize * U_SIZE;
        let (_, cit) = emit(c, urec(r16(c + U_ID)), r16(c + U_UNIT_DEF_INDEX), true);
        w32(items + a * 4, cit as u32);
    }
    // the pictures (4.C.6a, "When pictures are made"), after the letters of the item and of its cargo items are decided
    if let (Some(ud), Some(mo)) = (defs::unit(def), defs::model(def)) {
        let structure = r8(u + U_IMMOBILE) == 1;
        let full = ud.zbuffer == 1 || nonzero(r32(u + U_BUILD_LEFT));
        let pm = posed(it, mo.tdo, mo.pose as usize, mo.n as usize);
        // 1. an `n` item makes its unit's picture; the picture has no shadow picture yet
        if letter == 1 {
            crate::pic::free(rec, true);
            let bytes = item_bytes(&pm, full);
            make_kept(rec, bytes, full);
            if structure {
                set_mask(rec, &pm);
            }
        }
        // 2. a structure that has a shadow picture, has a kept picture at this item and has none makes it
        if structure
            && ud.nodraw_shadow == 0
            && ud.digger == 0
            && crate::pic::shadows_on()
            && flags_of(rec) & F_PIC != 0
            && r32(rec + R_SHAD) == 0
        {
            crate::pic::make(rec, shadow_bytes(&pm, rec), true);
            // it can take the kept picture of its own unit: that picture is made again at once, from the same item
            if r32(rec + R_PIC) == 0 && r32(rec + R_SHAD) != 0 {
                let was_full = full;
                let bytes = item_bytes(&pm, was_full);
                make_kept(rec, bytes, was_full);
                if r32(rec + R_PIC) != 0 {
                    set_mask(rec, &pm);
                }
            }
        }
        // 3. a unit with a full kept picture makes a full picture of each of its cargo
        if flags_of(rec) & F_PIC != 0 && flags_of(rec) & F_FULL != 0 {
            for a in 0..k {
                let cit = r32(items + a * 4) as usize;
                let ci = r32(out + a * 4);
                if cit == 0 || ci == u32::MAX {
                    continue;
                }
                let c = v + V_UNITS + ci as usize * U_SIZE;
                let cdef = r16(c + U_UNIT_DEF_INDEX);
                if let Some(cm) = defs::model(cdef) {
                    let cp = posed(cit, cm.tdo, cm.pose as usize, cm.n as usize);
                    let crec = urec(r16(c + U_ID));
                    make_kept(crec, item_bytes(&cp, true), true);
                }
            }
        }
    }
    tmp_release(tm);
}

/// Draws the feature row at `f` as a model (4.C.8, 4.B.8).
#[inline(never)]
pub unsafe fn draw_feature_model(f: usize) {
    let (name, obj) = match crate::b::feature_def_names(r16(f + F_FEATURE_INDEX)) {
        Some(x) => x,
        None => return,
    };
    let spot = r16(f + F_SPOT);
    let rec = frecs() + (spot as usize & 0x7ff) * REC;
    let tm = tmp_mark();
    let mut pb = Sb::new();
    pb.s(b"objects3d\\").lower(obj).s(b".3do");
    let tdo = Tdo::open(pb.bytes());
    let mut cnt = 0usize;
    if let Some(t) = tdo {
        walk(&t, &mut |_, _| {
            cnt += 1;
            true
        });
    }
    let it = tmp_alloc(I_SIZE + cnt * PC);
    let mut tn = Sb::new();
    tn.lower(name);
    let mut mn = Sb::new();
    mn.lower(obj);
    w32(it, tn.ptr() as u32);
    w32(it + 4, mn.ptr() as u32);
    fill_common(
        it,
        ri32(f + F_X),
        ri32(f + F_Y),
        ri32(f + F_Z),
        1,
        spot & 0x7ff,
        false,
        player_colour(0),
        0,
    );
    // pose angles: bank = rotZ, heading = rotY, pitch = rotX; the root piece has bit 2, so a turn clears the count
    if step_angles(rec, ri16(f + F_ROT_Z), ri16(f + F_ROT_Y), ri16(f + F_ROT_X)) {
        set_flag(rec, F_COUNT, false);
    }
    set_i(it, 28, ri16(rec + R_BANK));
    set_i(it, 32, ri16(rec + R_HEADING));
    set_i(it, 36, ri16(rec + R_PITCH));
    let letter = cache_letter(rec, true, true, false, 0);
    w32(it + 72, letter);
    w32(it + 80, cnt as u32);
    w32(it + 84, (it + I_SIZE) as u32);
    let pose = tmp_alloc(cnt * 4 + 4);
    if let Some(t) = tdo {
        let mut q = 0usize;
        walk(&t, &mut |p, _| {
            fill_piece(it + I_SIZE + q * PC, p, 0);
            w32(pose + q * 4, p.off as u32);
            q += 1;
            true
        });
    }
    // `n` while the option shadows is off; `r` and `p` (4.C.4)
    let mut fdraw = 13u32;
    if !crate::pic::shadows_on() {
        fdraw |= 32;
    }
    if letter == 2
        && crate::pic::shadows_on()
        && whole(ri32(f + F_Y)) >= ri32(view() + V_SEA_LEVEL)
        && r32(rec + R_SHAD) == 0
    {
        fdraw |= 256;
        if let Some(t) = tdo {
            let pm = posed(it, t, pose, cnt);
            if crate::pic::shadow_takes_own(rec, shadow_bytes(&pm, rec)) {
                fdraw |= 512;
            }
        }
    }
    w32(it + 76, fdraw);
    crate::display::Model(it as i32);
    after_model(rec);
    // the pictures (4.C.6a, 4.C.8): the feature's is full; its shadow picture is made when its height is at the sea level or above
    if let Some(t) = tdo {
        let pm = posed(it, t, pose, cnt);
        if letter == 1 {
            crate::pic::free(rec, true);
            let bytes = item_bytes(&pm, true);
            make_kept(rec, bytes, true);
            set_mask(rec, &pm);
        }
        if crate::pic::shadows_on()
            && whole(ri32(f + F_Y)) >= ri32(view() + V_SEA_LEVEL)
            && flags_of(rec) & F_PIC != 0
            && r32(rec + R_SHAD) == 0
        {
            crate::pic::make(rec, shadow_bytes(&pm, rec), true);
            if r32(rec + R_PIC) == 0 && r32(rec + R_SHAD) != 0 {
                let bytes = item_bytes(&pm, true);
                make_kept(rec, bytes, true);
                if r32(rec + R_PIC) != 0 {
                    set_mask(rec, &pm);
                }
            }
        }
    }
    tmp_release(tm);
}

/// The footprint (fx, fz) in cells and the model height `H` (16.16) of a unit definition (4.C.3).
#[inline(never)]
pub unsafe fn bounds(def: u32) -> (i32, i32, i32) {
    let (fx, fz) = match defs::unit(def) {
        Some(u) => (u.fx as i32, u.fz as i32),
        None => return (0, 0, 0),
    };
    let h = match defs::model(def) {
        Some(m) => m.height,
        None => 0,
    };
    (fx, fz, h)
}
