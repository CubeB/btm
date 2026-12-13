//! Pure readers of the state block for the `pathworld.*` and `econworld.*` world views. Each takes the whole memory
//! as a byte slice and the record placement; no wasm is involved, so they are unit-tested on a hand-written block.
use crate::host::Where;
use sim::layout::{self, game, unit, unit_def};

pub fn r32(d: &[u8], a: u32) -> u32 {
    u32::from_le_bytes(d[a as usize..a as usize + 4].try_into().unwrap())
}
pub fn r16(d: &[u8], a: u32) -> u32 {
    u16::from_le_bytes(d[a as usize..a as usize + 2].try_into().unwrap()) as u32
}
pub fn ri16(d: &[u8], a: u32) -> i32 {
    u16::from_le_bytes(d[a as usize..a as usize + 2].try_into().unwrap()) as i16 as i32
}
fn w32(d: &mut [u8], a: u32, v: u32) {
    d[a as usize..a as usize + 4].copy_from_slice(&v.to_le_bytes());
}
fn w16(d: &mut [u8], a: u32, v: u32) {
    d[a as usize..a as usize + 2].copy_from_slice(&(v as u16).to_le_bytes());
}

/// Unit flag bits (docs/sim-events.md, "SIM_EVENT_UNIT_SPEECH": alive 0x10000000, dying 0x4000).
pub const UNIT_ALIVE: u32 = 0x1000_0000;
pub const UNIT_DYING: u32 = 0x4000;

fn g(at: &Where, f: usize) -> u32 {
    at.game + f as u32
}
/// A Ref stored in the block (an offset from the block base) as an absolute address; 0 stays 0.
fn rf(d: &[u8], at: &Where, a: u32) -> u32 {
    let v = r32(d, a);
    if v == 0 { 0 } else { at.block_base.wrapping_add(v) }
}
fn in_mem(d: &[u8], a: u32, len: u32) -> bool {
    a != 0 && (a as u64 + len as u64) <= d.len() as u64
}

// ---- movement classes -------------------------------------------------------------------------------------------

/// The class index 0..31 of a class value: an index itself (below 32), or the block offset of an entry of
/// `SimGlobals.g_movementClasses` (the value `UnitMotion.movementClass` holds). None when it is neither.
pub fn class_index(at: &Where, v: i32) -> Option<u32> {
    if (0..32).contains(&v) {
        return Some(v as u32);
    }
    let table = (at.globals - at.block_base) as i64 + layout::sim_globals::G_MOVEMENT_CLASSES as i64;
    let rel = v as u32 as i64 - table;
    let sz = layout::movement_class::SIZE as i64;
    (rel >= 0 && rel % sz == 0 && rel / sz < 32).then(|| (rel / sz) as u32)
}

fn pass_entry(at: &Where, idx: u32) -> u32 {
    at.globals + layout::sim_globals::G_PASS_MAPS as u32 + idx * layout::pass_map::SIZE as u32
}

/// `(width, height, has_cells)` of the pass map of a class; (0, 0, false) before `BuildAllPassMaps`.
pub fn pass_dims(d: &[u8], at: &Where, idx: u32) -> (u32, u32, bool) {
    let e = pass_entry(at, idx);
    (r32(d, e + layout::pass_map::WIDTH as u32), r32(d, e + layout::pass_map::HEIGHT as u32), r32(d, e + layout::pass_map::CELLS as u32) != 0)
}

/// `pathworld.MoveClass(index)`: the block offset of the class's MovementClass record, 0 when the last
/// BuildAllPassMaps did not define it.
pub fn move_class(d: &[u8], at: &Where, i: i32) -> i32 {
    if !(0..32).contains(&i) {
        return 0;
    }
    if r32(d, pass_entry(at, i as u32) + layout::pass_map::DEFINED as u32) == 0 {
        return 0;
    }
    ((at.globals - at.block_base) + layout::sim_globals::G_MOVEMENT_CLASSES as u32 + i as u32 * layout::movement_class::SIZE as u32) as i32
}

/// The map size in cells, for the permissive fallback when no pass map has been built.
pub fn map_size(d: &[u8], at: &Where) -> (i32, i32) {
    (r32(d, g(at, game::WIDTH)) as i32, r32(d, g(at, game::HEIGHT)) as i32)
}

// ---- pathworld --------------------------------------------------------------------------------------------------

/// `pathworld.UnitState`: 0 when the slot holds no live unit or the unit has no movement class.
/// Writes player, cell (x, y as i16), heading, class (the MovementClass block offset), footprint x, y (the class's,
/// in cells).
pub fn unit_state(d: &mut [u8], at: &Where, unit_off: i32, out: u32) -> i32 {
    let ua = at.block_base.wrapping_add(unit_off as u32);
    if unit_off <= 0 || !in_mem(d, ua, unit::SIZE as u32) || !in_mem(d, out, 24) {
        return 0;
    }
    let flags = r32(d, ua + unit::FLAGS as u32);
    if flags & UNIT_ALIVE == 0 || flags & UNIT_DYING != 0 {
        return 0;
    }
    let motion = rf(d, at, ua + unit::MOTION as u32);
    if motion == 0 || !in_mem(d, motion, layout::unit_motion::SIZE as u32) {
        return 0;
    }
    let class_ref = r32(d, motion + layout::unit_motion::MOVEMENT_CLASS as u32);
    if class_ref == 0 {
        return 0;
    }
    let (fx, fz) = match class_index(at, class_ref as i32) {
        Some(_) => {
            let c = at.block_base + class_ref;
            (ri16(d, c + layout::movement_class::FOOTPRINT_X as u32), ri16(d, c + layout::movement_class::FOOTPRINT_Z as u32))
        }
        None => (1, 1),
    };
    let player = d[(ua + unit::PLAYER_INDEX as u32) as usize] as u32;
    let cell = r32(d, ua + unit::CELL as u32);
    let heading = r16(d, ua + unit::HEADING as u32);
    w32(d, out, player);
    w32(d, out + 4, cell);
    w16(d, out + 8, heading);
    w16(d, out + 10, 0);
    w32(d, out + 12, class_ref);
    w32(d, out + 16, fx as u32);
    w32(d, out + 20, fz as u32);
    1
}

/// The visibility grid is the map in 2 x 2 cell steps (los_radar.md: half size = Game.width / 2).
pub fn seen_size(d: &mut [u8], at: &Where, pw: u32, ph: u32) {
    let (w, h) = map_size(d, at);
    if in_mem(d, pw, 4) {
        w32(d, pw, (w / 2) as u32);
    }
    if in_mem(d, ph, 4) {
        w32(d, ph, (h / 2) as u32);
    }
}

/// `pathworld.Seen(player, vx, vy)`, as los_radar.md "visible": the player's explored map when Game.mapFlags bit 1
/// is set, else bit `player` of Game.visibilityMask. Permissive: 1 when a table is not in the block yet or the
/// player is out of range; 0 only for a cell off the player's explored grid.
pub fn seen(d: &[u8], at: &Where, p: i32, vx: i32, vy: i32) -> i32 {
    if !(0..10).contains(&p) {
        return 1;
    }
    let pa = at.game + layout::game::PLAYERS as u32 + p as u32 * layout::player::SIZE as u32;
    let (ew, eh) = (r32(d, pa + layout::player::EXPLORED_WIDTH as u32) as i32, r32(d, pa + layout::player::EXPLORED_HEIGHT as u32) as i32);
    if ew <= 0 || eh <= 0 {
        return 1; // no explored grid yet
    }
    if vx < 0 || vy < 0 || vx >= ew || vy >= eh {
        return 0;
    }
    let e = (ew * vy + vx) as u32;
    if r16(d, g(at, game::MAP_FLAGS)) & 2 != 0 {
        let ex = rf(d, at, pa + layout::player::EXPLORED as u32);
        if !in_mem(d, ex + e, 1) { 1 } else { (d[(ex + e) as usize] != 0) as i32 }
    } else {
        let m = rf(d, at, g(at, game::VISIBILITY_MASK));
        if !in_mem(d, m + 2 * e, 2) { 1 } else { ((r16(d, m + 2 * e) >> p) & 1) as i32 }
    }
}

/// A line of cells from (x0,y0) to (x1,y1) (Bresenham); every cell must pass `ok`.
pub fn line_of_sight(mut ok: impl FnMut(i32, i32) -> bool, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut x, mut y, mut e) = (x0, y0, dx + dy);
    loop {
        if !ok(x, y) {
            return 0;
        }
        if x == x1 && y == y1 {
            return 1;
        }
        let e2 = 2 * e;
        if e2 >= dy {
            e += dy;
            x += sx;
        }
        if e2 <= dx {
            e += dx;
            y += sy;
        }
    }
}

// ---- econworld --------------------------------------------------------------------------------------------------

fn unit_def_of(d: &[u8], at: &Where, ua: u32) -> u32 {
    let def = rf(d, at, ua + unit::DEF as u32);
    if in_mem(d, def, unit_def::SIZE as u32) { def } else { 0 }
}

/// `econworld.UnitInfo`: 0 when the unit is not in play (no live unit in the slot). Fills the 60-byte EconUnitInfo.
pub fn unit_info(d: &mut [u8], at: &Where, unit_off: i32, out: u32) -> i32 {
    let ua = at.block_base.wrapping_add(unit_off as u32);
    if unit_off <= 0 || !in_mem(d, ua, unit::SIZE as u32) || !in_mem(d, out, 60) {
        return 0;
    }
    let flags = r32(d, ua + unit::FLAGS as u32);
    if flags & UNIT_ALIVE == 0 || flags & UNIT_DYING != 0 {
        return 0;
    }
    let def = unit_def_of(d, at, ua);
    let activate = d[(ua + unit::ACTIVATE_FLAGS as u32) as usize] as u32;
    let structure = def != 0 && r32(d, def + unit_def::MAXVELOCITY as u32) == 0;
    let moving = {
        let m = rf(d, at, ua + unit::MOTION as u32);
        in_mem(d, m, layout::unit_motion::SIZE as u32)
            && r32(d, m + layout::unit_motion::LAST_MOVE_TICK as u32) == r32(d, g(at, game::TICKS))
    };
    let (fx, fz) = if def != 0 { (ri16(d, def + unit_def::FOOTPRINTX as u32), ri16(d, def + unit_def::FOOTPRINTZ as u32)) } else { (1, 1) };
    let cell = r32(d, ua + unit::CELL as u32);
    let v: [u32; 15] = [
        d[(ua + unit::PLAYER_INDEX as u32) as usize] as u32,
        r16(d, ua + unit::UNIT_DEF_INDEX as u32),
        structure as u32,
        (activate & 1) as u32,
        ((activate >> 2) & 1) as u32,
        0, // cloakBlocked: economy's own CLOAK effect decides; never blocked here
        moving as u32,
        r32(d, ua + unit::WORK_TIME as u32),
        r32(d, ua + unit::BUILD_LEFT as u32),
        r32(d, ua + unit::EXTRACTION as u32),
        (cell & 0xffff) as i16 as i32 as u32,
        (cell >> 16) as i16 as i32 as u32,
        fx as u32,
        fz as u32,
        (r32(d, ua + unit::SCRIPT as u32) != 0) as u32,
    ];
    for (i, x) in v.iter().enumerate() {
        w32(d, out + 4 * i as u32, *x);
    }
    1
}

/// `econworld.TypeInfo`: the 44-byte EconTypeInfo from `Game.defs[type]`; zeros for a type out of range.
pub fn type_info(d: &mut [u8], at: &Where, ty: i32, out: u32) {
    if !in_mem(d, out, 44) {
        return;
    }
    d[out as usize..out as usize + 44].fill(0);
    let count = r32(d, g(at, game::UNIT_DEF_COUNT));
    let base = rf(d, at, g(at, game::DEFS));
    if ty < 0 || (ty as u32) >= count || base == 0 {
        return;
    }
    let def = base + ty as u32 * unit_def::SIZE as u32;
    if !in_mem(d, def, unit_def::SIZE as u32) {
        return;
    }
    let offs = [
        unit_def::ENERGYMAKE,
        unit_def::ENERGYUSE,
        unit_def::METALMAKE,
        unit_def::EXTRACTS_METAL,
        unit_def::WINDGENERATOR,
        unit_def::TIDALGENERATOR,
        unit_def::CLOAKCOST,
        unit_def::CLOAKCOSTMOVING,
        unit_def::ENERGYSTORAGE,
        unit_def::METALSTORAGE,
    ];
    for (i, o) in offs.iter().enumerate() {
        let v = r32(d, def + *o as u32);
        w32(d, out + 4 * i as u32, v);
    }
    w32(d, out + 40, d[(def + unit_def::MAKES_METAL as u32) as usize] as u32);
}

/// `econworld.CellMetal(x, y)`: `Cell.metal` of `Game.cells[y * Game.width + x]`, -1 off the map. 0 while the cell
/// array is not in the block.
pub fn cell_metal(d: &[u8], at: &Where, x: i32, y: i32) -> i32 {
    let (w, h) = map_size(d, at);
    if x < 0 || y < 0 || x >= w || y >= h {
        return -1;
    }
    let cells = rf(d, at, g(at, game::CELLS));
    let a = cells + (y as u32 * w as u32 + x as u32) * layout::cell::SIZE as u32 + layout::cell::METAL as u32;
    if cells == 0 || !in_mem(d, a, 1) { 0 } else { d[a as usize] as i32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> Where {
        Where { block_base: 0x1000, block_size: 0x100000, game: 0x1000 + 0x1000, globals: 0x1000 + 0x50000, ..Default::default() }
    }
    fn put32(d: &mut [u8], a: u32, v: u32) {
        w32(d, a, v)
    }

    #[test]
    fn units_types_cells() {
        let at = at();
        let mut d = vec![0u8; 0x100000];
        let g0 = at.game;
        put32(&mut d, g0 + game::WIDTH as u32, 10);
        put32(&mut d, g0 + game::HEIGHT as u32, 8);
        // cells at block offset 0x20000: cell (3,2) has metal 77
        put32(&mut d, g0 + game::CELLS as u32, 0x20000);
        d[(at.block_base + 0x20000 + (2 * 10 + 3) * 13 + layout::cell::METAL as u32) as usize] = 77;
        assert_eq!(cell_metal(&d, &at, 3, 2), 77);
        assert_eq!(cell_metal(&d, &at, 10, 0), -1);
        assert_eq!(cell_metal(&d, &at, -1, 0), -1);
        // defs at block offset 0x30000, two types; type 1 makes 20 energy
        put32(&mut d, g0 + game::DEFS as u32, 0x30000);
        put32(&mut d, g0 + game::UNIT_DEF_COUNT as u32, 2);
        let def1 = at.block_base + 0x30000 + unit_def::SIZE as u32;
        put32(&mut d, def1 + unit_def::ENERGYMAKE as u32, 20f32.to_bits());
        d[(def1 + unit_def::MAKES_METAL as u32) as usize] = 1;
        let out = 0x90000;
        type_info(&mut d, &at, 1, out);
        assert_eq!(f32::from_bits(r32(&d, out)), 20.0);
        assert_eq!(r32(&d, out + 40), 1);
        type_info(&mut d, &at, 5, out);
        assert_eq!(r32(&d, out), 0);
        // a unit: block offset 0x40000, alive, type 1, class table entry 3, no script
        let uo = 0x40000u32;
        let ua = at.block_base + uo;
        put32(&mut d, ua + unit::FLAGS as u32, UNIT_ALIVE);
        put32(&mut d, ua + unit::DEF as u32, 0x30000 + unit_def::SIZE as u32);
        w16(&mut d, ua + unit::UNIT_DEF_INDEX as u32, 1);
        w16(&mut d, ua + unit::CELL as u32, (-1i16) as u16 as u32);
        w16(&mut d, ua + unit::CELL as u32 + 2, 5);
        assert_eq!(unit_info(&mut d, &at, uo as i32, out + 100), 1);
        assert_eq!(r32(&d, out + 104), 1);
        assert_eq!(r32(&d, out + 108), 1, "maxvelocity 0 is a structure");
        assert_eq!(r32(&d, out + 140) as i32, -1);
        assert_eq!(r32(&d, out + 144), 5);
        put32(&mut d, ua + unit::FLAGS as u32, 0);
        assert_eq!(unit_info(&mut d, &at, uo as i32, out + 100), 0);
        // unit state: needs a motion with a class
        put32(&mut d, ua + unit::FLAGS as u32, UNIT_ALIVE);
        assert_eq!(unit_state(&mut d, &at, uo as i32, out + 200), 0, "no motion");
        let mo = 0x41000u32;
        put32(&mut d, ua + unit::MOTION as u32, mo);
        let class_off = (at.globals - at.block_base) + layout::sim_globals::G_MOVEMENT_CLASSES as u32 + 3 * 16;
        put32(&mut d, at.block_base + mo + layout::unit_motion::MOVEMENT_CLASS as u32, class_off);
        w16(&mut d, at.block_base + class_off + layout::movement_class::FOOTPRINT_X as u32, 2);
        w16(&mut d, at.block_base + class_off + layout::movement_class::FOOTPRINT_Z as u32, 3);
        assert_eq!(unit_state(&mut d, &at, uo as i32, out + 200), 1);
        assert_eq!(r32(&d, out + 212), class_off);
        assert_eq!(r32(&d, out + 216), 2);
        assert_eq!(r32(&d, out + 220), 3);
        assert_eq!(class_index(&at, class_off as i32), Some(3));
        assert_eq!(class_index(&at, 7), Some(7));
        assert_eq!(class_index(&at, 5000), None);
    }

    #[test]
    fn seen_and_los() {
        let at = at();
        let mut d = vec![0u8; 0x100000];
        assert_eq!(seen(&d, &at, 0, 1, 1), 1, "no explored grid: permissive");
        let pa = at.game + layout::game::PLAYERS as u32;
        put32(&mut d, pa + layout::player::EXPLORED_WIDTH as u32, 4);
        put32(&mut d, pa + layout::player::EXPLORED_HEIGHT as u32, 4);
        put32(&mut d, pa + layout::player::EXPLORED as u32, 0x20000);
        put32(&mut d, at.game + game::VISIBILITY_MASK as u32, 0x21000);
        d[(at.block_base + 0x20000 + 5) as usize] = 1;
        w16(&mut d, at.block_base + 0x21000 + 2 * 6, 1);
        assert_eq!(seen(&d, &at, 0, 1, 1), 0); // mask bit 0 of entry 5 is clear
        assert_eq!(seen(&d, &at, 0, 2, 1), 1); // entry 6 has bit 0
        w16(&mut d, at.game + game::MAP_FLAGS as u32, 2);
        assert_eq!(seen(&d, &at, 0, 1, 1), 1); // explored[5] != 0
        assert_eq!(seen(&d, &at, 0, 4, 0), 0); // off the grid
        let mut cells = 0;
        assert_eq!(line_of_sight(|_, _| { cells += 1; true }, 0, 0, 5, 2), 1);
        assert_eq!(cells, 6);
        assert_eq!(line_of_sight(|x, _| x != 3, 0, 0, 5, 0), 0);
    }
}
