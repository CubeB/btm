//! The world views of economy and pathfinding, and the network group (no network in a test-mode run).
//!
//! `econworld` (`EconomyWorldView`, interfaces/economy.h) and `pathworld` (`PathWorldView`, interfaces/pathfinding.h) are
//! implemented natively over the state block. Every import is a small function over `&Host` (no allocation, no module call but
//! `BeginSearch`/`EndSearch`), wrapped by the closures of `resolve_econ` / `resolve_path`. The functions are `pub(crate)` so that
//! the test tool at the end of the file can drive them over a synthetic memory.
//!
//! What each field is read from (see the notes on each function; "verified" means against the recordings of
//! /data/tests/replay/{economy,pathfinding}, see the tests):
//!  * a unit is the block offset of its 280-byte `Unit` record; slot k of the pool is `Game.units + 280 k`;
//!  * a player's slots are `Player.unitsBegin ..= Player.unitsEnd` (both inclusive);
//!  * a movement class is the block offset of its `MovementClass` record in `SimGlobals.g_movementClasses` (16 bytes each);
//!    class k's pass map is `SimGlobals.g_passMaps.entries[k]`.
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use crate::wasm::{Caller, Val};

pub fn network_stub(_c: &mut Caller<'_, super::host::Host>, _p: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    if let Some(x) = r.first_mut() {
        *x = Val::I32(0);
    }
    Ok(())
}

const UNIT: u32 = L::Unit::SIZE;

// ---------------------------------------------------------------------------------------------------------------------
// shared helpers

/// The linear address of `Game.players[p]`, for p in 0..=10.
#[inline]
fn player_at(h: &Host, p: i32) -> Option<u32> {
    if (0..=10).contains(&p) {
        Some(h.game + L::Game::players + L::Player::SIZE * p as u32)
    } else {
        None
    }
}

/// `Game.units` (the pool's first record, a block offset).
#[inline]
fn units_base(h: &Host) -> u32 {
    h.g32(L::Game::units)
}

/// Slot of a unit: its index in the pool (negative for a null or foreign offset).
#[inline]
fn slot_of(h: &Host, unit: u32) -> i32 {
    (unit as i32).wrapping_sub(units_base(h) as i32) / UNIT as i32
}

#[inline]
fn zero_words(h: &Host, out: u32, n: u32) {
    for i in 0..n {
        h.mem.w32(out + 4 * i, 0);
    }
}

#[inline]
fn point16(h: &Host, a: u32) -> (i32, i32) {
    (h.mem.r16(a) as i16 as i32, h.mem.r16(a + 2) as i16 as i32)
}

/// FirstUnit / LastUnit of a player 0..=9 (0 for another number).
#[inline]
fn first_unit(h: &Host, p: i32) -> u32 {
    match player_at(h, p) {
        Some(a) if p < 10 => h.mem.r32(a + L::Player::unitsBegin),
        _ => 0,
    }
}
#[inline]
fn last_unit(h: &Host, p: i32) -> u32 {
    match player_at(h, p) {
        Some(a) if p < 10 => h.mem.r32(a + L::Player::unitsEnd),
        _ => 0,
    }
}
#[cfg(test)]
pub(crate) fn next_unit_for_test(unit: u32) -> u32 {
    next_unit(unit)
}

/// The slot after a slot: the next 280-byte record (0 stays 0). The walk is bounded by LastUnit, which the caller compares.
#[inline]
fn next_unit(unit: u32) -> u32 {
    if unit == 0 {
        0
    } else {
        unit.wrapping_add(UNIT)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// econworld

/// `econworld.Tick`: the engine's tick, `Game.ticks` (verified: the recordings' `Tick` equals the call's tick).
pub(crate) fn e_tick(h: &Host) -> u32 {
    h.g32(L::Game::ticks)
}

/// `econworld.Difficulty`: `Game.difficulty`.
pub(crate) fn e_difficulty(h: &Host) -> i32 {
    h.g32(L::Game::difficulty) as i32
}

/// `econworld.SharingEnabled`: a network game (`Game.netGameFlags` bit 0, the flag `UpdateResourceSharing` is gated on).
pub(crate) fn e_sharing(h: &Host) -> i32 {
    // a network game, or a test-mode scenario with a remote slot (docs/scenario-format.md, 3.4)
    (0..10u32).any(|i| h.mem.r8(h.game + L::Game::players + L::Player::SIZE * i + L::Player::type_) == 3) as i32
}

/// `econworld.Wind`: `Game.windStrength` (the float `UpdateWind` keeps in 0..=1; windGenerator multiplies it).
pub(crate) fn e_wind(h: &Host) -> f32 {
    f32::from_bits(h.g32(L::Game::windStrength))
}

/// `econworld.Tide`: `Game.tidal`.
pub(crate) fn e_tide(h: &Host) -> f32 {
    f32::from_bits(h.g32(L::Game::tidal))
}

/// `econworld.PlayerInfo(player, out)`: the nine words of `EconPlayerInfo`.
///  active = `Player.active` != 0; controller = `Player.type` (1 local, 2 computer, 3 remote); index = `Player.index` (10 for none);
///  human = the player's `PlayerInfo.kind` is 1; shareMetal / shareEnergy / shareMapping = bits 1, 2, 5 of `PlayerInfo.flags_97`
///  (human, share and mapping are 0 for an inactive slot); inGame = it has units or never had any
///  (`unitCount` != 0 or `unitsCreated` == 0); storage = active and not remote.
pub(crate) fn e_player_info(h: &Host, p: i32, out: u32) {
    let m = &h.mem;
    let a = match player_at(h, p) {
        Some(a) if p < 10 => a,
        _ => {
            // not a player slot: an inactive one
            let w = [0, 0, 10, 0, 0, 0, 0, 1, 0];
            for (i, v) in w.iter().enumerate() {
                m.w32(out + 4 * i as u32, *v);
            }
            return;
        }
    };
    let active = m.r32(a + L::Player::active) != 0;
    let ty = m.r8(a + L::Player::type_) as u32;
    let index = m.r8(a + L::Player::index) as u32;
    let (mut human, mut sm, mut se, mut smap) = (0u32, 0u32, 0u32, 0u32);
    if active {
        let info = h.blk(m.r32(a + L::Player::info));
        if info != 0 {
            let f = m.r8(info + L::PlayerInfo::flags_97) as u32;
            human = (m.r8(info + L::PlayerInfo::kind) == 1) as u32;
            sm = (f >> 1) & 1;
            se = (f >> 2) & 1;
            smap = (f >> 5) & 1;
        }
    }
    let in_game = (m.r16(a + L::Player::unitCount) != 0 || m.r32(a + L::Player::unitsCreated) == 0) as u32;
    let storage = (active && ty != 3) as u32;
    let w = [active as u32, ty, index, human, sm, se, smap, in_game, storage];
    for (i, v) in w.iter().enumerate() {
        m.w32(out + 4 * i as u32, *v);
    }
}

/// `econworld.Allied(from, to)`: `Game.players[from].allied[to]` != 0.
pub(crate) fn e_allied(h: &Host, from: i32, to: i32) -> i32 {
    match player_at(h, from) {
        Some(a) if (0..=10).contains(&to) => (h.mem.r8(a + L::Player::allied + to as u32) != 0) as i32,
        _ => 0,
    }
}

/// `econworld.UnitInfo(unit, out)`: the fifteen words of `EconUnitInfo`; the result is 1 when the slot holds a unit
/// (`unitDefIndex` != 0). A slot that is empty fills `player` (the slot's `playerIndex`, as recorded) and zeros.
///  player = `playerIndex`; type = `unitDefIndex`; structure = flags 0x20000000 (immobile); active = `activateFlags` bit 0;
///  cloakOn = flags 0x800; cloakBlocked = flags 0x1000 (near an enemy that decloaks it, los_radar step 4); moving = flags
///  0x10000 (`moved`); workTime, buildLeft, extraction as stored; cell and footprint the two `Point16`; hasScript = `script` != 0.
/// The reading of `EconUnitInfo.moving`: 2, the unit's motion has a speed (equal to the stored dump of `edges-economy-targeting` at tick 200); 0 reads bit 16 of the flags and 5 the motion's last move tick (not equal).
pub static MOVING_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(7);

thread_local! {
    /// Diagnostic: what `UnitInfo` said of the first five units at each 30th tick.
    pub static UINFO_DIAG: std::cell::RefCell<Vec<String>> = Default::default();
}

pub(crate) fn e_unit_info(h: &Host, unit: u32, out: u32) -> i32 {
    let m = &h.mem;
    if unit == 0 {
        zero_words(h, out, 15);
        return 0;
    }
    let a = h.blk(unit);
    let player = m.r8(a + L::Unit::playerIndex) as u32;
    let ty = m.r16(a + L::Unit::unitDefIndex) as u32;
    if ty == 0 {
        zero_words(h, out, 15);
        m.w32(out, player);
        return 0;
    }
    let fl = m.r32(a + L::Unit::flags);
    if h.tick % 30 == 0 && h.tick <= 300 {
        let id = m.r16(a + L::Unit::id) as u32;
        if (1..=5).contains(&id) && (m.r8(a + L::Unit::activateFlags) & 1 != 0 || (fl >> 16) & 1 != 0) {
            UINFO_DIAG.with(|d| d.borrow_mut().push(format!("{}:{}{}{}", h.tick / 30, id, if m.r8(a + L::Unit::activateFlags) & 1 != 0 { "a" } else { "" }, if (fl >> 16) & 1 != 0 { "m" } else { "" })));
        }
    }
    let (cx, cy) = point16(h, a + L::Unit::cell);
    let (fx, fy) = point16(h, a + L::Unit::footprint);
    let moving = {
        let mo = h.blk(m.r32(a + L::Unit::motion));
        match MOVING_MODE.load(std::sync::atomic::Ordering::Relaxed) {
            5 => (mo != 0 && m.r32(mo + L::UnitMotion::lastMoveTick) == h.tick) as u32,
            7 => ((fl >> 2) & 3 != 0) as u32,
            2 => (mo != 0 && m.r32(mo + L::UnitMotion::speed) != 0) as u32,
            _ => (fl >> 16) & 1,
        }
    };
    let w = [
        player,
        ty,
        (fl >> 29) & 1,
        (m.r8(a + L::Unit::activateFlags) & 1) as u32,
        (fl >> 11) & 1,
        (fl >> 12) & 1,
        moving,
        m.r32(a + L::Unit::workTime),
        m.r32(a + L::Unit::buildLeft),
        m.r32(a + L::Unit::extraction),
        cx as u32,
        cy as u32,
        fx as u32,
        fy as u32,
        (m.r32(a + L::Unit::script) != 0) as u32,
    ];
    for (i, v) in w.iter().enumerate() {
        m.w32(out + 4 * i as u32, *v);
    }
    1
}

/// `econworld.TypeInfo(type, out)`: the eleven words of `EconTypeInfo`, from `Game.defs[type]` (ten floats copied as they are,
/// then `makesMetal` as an int); zeros for a type outside the table.
pub(crate) fn e_type_info(h: &Host, ty: i32, out: u32) {
    let m = &h.mem;
    let defs = h.blk(h.g32(L::Game::defs));
    if ty < 0 || ty as u32 >= h.g32(L::Game::unitDefCount) || defs == 0 {
        zero_words(h, out, 11);
        return;
    }
    let d = defs + L::UnitDef::SIZE * ty as u32;
    let w = [
        m.r32(d + L::UnitDef::energymake),
        m.r32(d + L::UnitDef::energyuse),
        m.r32(d + L::UnitDef::metalmake),
        m.r32(d + L::UnitDef::extractsMetal),
        m.r32(d + L::UnitDef::windgenerator),
        m.r32(d + L::UnitDef::tidalgenerator),
        m.r32(d + L::UnitDef::cloakcost),
        m.r32(d + L::UnitDef::cloakcostmoving),
        m.r32(d + L::UnitDef::energystorage),
        m.r32(d + L::UnitDef::metalstorage),
        m.r8(d + L::UnitDef::makesMetal) as u32,
    ];
    for (i, v) in w.iter().enumerate() {
        m.w32(out + 4 * i as u32, *v);
    }
}

/// `econworld.CellMetal(x, y)`: `Cell.metal` of cell y * `Game.width` + x, -1 off the map.
pub(crate) fn e_cell_metal(h: &Host, x: i32, y: i32) -> i32 {
    let (w, ht) = (h.g32(L::Game::width) as i32, h.g32(L::Game::height) as i32);
    let cells = h.blk(h.g32(L::Game::cells));
    if x < 0 || y < 0 || x >= w || y >= ht || cells == 0 {
        return -1;
    }
    let i = (y as u32).wrapping_mul(w as u32).wrapping_add(x as u32);
    h.mem.r8(cells.wrapping_add(i.wrapping_mul(L::Cell::SIZE)) + L::Cell::metal) as i32
}

pub fn resolve_econ(name: &str) -> Option<Native> {
    Some(match name {
        "Tick" => |c, _p, r| {
            ret_i32(r, e_tick(host(c)) as i32);
            Ok(())
        },
        "Difficulty" => |c, _p, r| {
            ret_i32(r, e_difficulty(host(c)));
            Ok(())
        },
        "SharingEnabled" => |c, _p, r| {
            ret_i32(r, e_sharing(host(c)));
            Ok(())
        },
        "Wind" => |c, _p, r| {
            r[0] = crate::wasm::val_f32(e_wind(host(c)));
            Ok(())
        },
        "Tide" => |c, _p, r| {
            r[0] = crate::wasm::val_f32(e_tide(host(c)));
            Ok(())
        },
        "PlayerInfo" => |c, p, _r| {
            e_player_info(host(c), ai32(p, 0), au32(p, 1));
            Ok(())
        },
        "Allied" => |c, p, r| {
            ret_i32(r, e_allied(host(c), ai32(p, 0), ai32(p, 1)));
            Ok(())
        },
        "FirstUnit" => |c, p, r| {
            ret_i32(r, first_unit(host(c), ai32(p, 0)) as i32);
            Ok(())
        },
        "LastUnit" => |c, p, r| {
            ret_i32(r, last_unit(host(c), ai32(p, 0)) as i32);
            Ok(())
        },
        "NextUnit" => |_c, p, r| {
            ret_i32(r, next_unit(au32(p, 0)) as i32);
            Ok(())
        },
        "UnitSlot" => |c, p, r| {
            ret_i32(r, slot_of(host(c), au32(p, 0)));
            Ok(())
        },
        "UnitInfo" => |c, p, r| {
            ret_i32(r, e_unit_info(host(c), au32(p, 0), au32(p, 1)));
            Ok(())
        },
        "TypeInfo" => |c, p, _r| {
            e_type_info(host(c), ai32(p, 0), au32(p, 1));
            Ok(())
        },
        "CellMetal" => |c, p, r| {
            ret_i32(r, e_cell_metal(host(c), ai32(p, 0), ai32(p, 1)));
            Ok(())
        },
        // the effect goes out of the calling module's outbox, as services.Emit does
        "Emit" => return super::services::resolve("Emit"),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// pathworld

/// `pathworld.SearchStepLimit`: the match's search steps per tick (`Host::pathfinding_search_steps`, set by a SET_SEARCH event or
/// the scenario's `search_steps`); 0 when none is set, and the module then uses its own default (1333). Verified: every recording
/// answers 0.
pub(crate) fn p_step_limit(h: &Host) -> u32 {
    h.pathfinding_search_steps
}

/// `pathworld.PlayerCount`: `Game.numPlayers` (the slots whose controller is not open).
pub(crate) fn p_player_count(h: &Host) -> i32 {
    h.g16(L::Game::numPlayers) as i32
}

/// `pathworld.IsPlaying(p)`: the player's slot is active.
pub(crate) fn p_is_playing(h: &Host, p: i32) -> i32 {
    match player_at(h, p) {
        Some(a) if p < 10 => (h.mem.r32(a + L::Player::active) != 0) as i32,
        _ => 0,
    }
}

/// `pathworld.UnitsPerPlayer`: `Game.unitsPerPlayer` (250 in the recordings).
pub(crate) fn p_units_per_player(h: &Host) -> i32 {
    h.g16(L::Game::unitsPerPlayer) as i32
}

#[inline]
fn classes_off(h: &Host) -> u32 {
    h.off(h.sim).wrapping_add(L::SimGlobals::g_movementClasses)
}

/// The index 0..=31 of a movement class given as the block offset of its record.
#[inline]
fn class_index(h: &Host, cls: u32) -> Option<u32> {
    let d = cls.wrapping_sub(classes_off(h));
    if d % L::MovementClass::SIZE == 0 && d / L::MovementClass::SIZE < 32 {
        Some(d / L::MovementClass::SIZE)
    } else {
        None
    }
}

/// The class index of a unit's type (`UnitDef.movementclass`), None for a slot with no unit or no class.
fn unit_class(h: &Host, unit: u32) -> Option<u32> {
    if unit == 0 {
        return None;
    }
    let a = h.blk(unit);
    let ty = h.mem.r16(a + L::Unit::unitDefIndex) as u32;
    let defs = h.blk(h.g32(L::Game::defs));
    if ty == 0 || defs == 0 {
        return None;
    }
    let cls = h.mem.r32(defs + L::UnitDef::SIZE * ty + L::UnitDef::movementclass);
    if cls == 0 {
        return None;
    }
    class_index(h, cls)
}

/// `pathworld.UnitState(unit, out)`: 1 and the six words of `PathUnitState` for a slot that holds a unit whose type has a
/// movement class; else 0 and `out` untouched. player = `playerIndex`; cell = `Unit.cell`; heading = `Unit.heading` (unsigned);
/// moveClass = the block offset of the class record; footprintX/Z = the class's `footprintX`/`footprintZ`.
pub(crate) fn p_unit_state(h: &Host, unit: u32, out: u32) -> i32 {
    let k = match unit_class(h, unit) {
        Some(k) => k,
        None => return 0,
    };
    let m = &h.mem;
    let a = h.blk(unit);
    let rec = h.sim + L::SimGlobals::g_movementClasses + L::MovementClass::SIZE * k;
    m.w32(out, m.r8(a + L::Unit::playerIndex) as u32);
    m.w32(out + 4, m.r32(a + L::Unit::cell));
    m.w32(out + 8, m.r16(a + L::Unit::heading) as u32);
    m.w32(out + 12, classes_off(h) + L::MovementClass::SIZE * k);
    m.w32(out + 16, m.r16(rec + L::MovementClass::footprintX) as i16 as i32 as u32);
    m.w32(out + 20, m.r16(rec + L::MovementClass::footprintZ) as i16 as i32 as u32);
    1
}

/// `pathworld.MoveClass(index)`: the block offset of class `index`'s record, 0 when the number is unused (`name` 0).
pub(crate) fn p_move_class(h: &Host, i: i32) -> u32 {
    if !(0..32).contains(&i) {
        return 0;
    }
    let rec = h.sim + L::SimGlobals::g_movementClasses + L::MovementClass::SIZE * i as u32;
    if h.mem.r32(rec + L::MovementClass::name) == 0 {
        0
    } else {
        classes_off(h) + L::MovementClass::SIZE * i as u32
    }
}

#[inline]
fn pass_map(h: &Host, k: u32) -> u32 {
    h.sim + L::SimGlobals::g_passMaps + L::PassMap::SIZE * k
}

/// `pathworld.InBounds(class, x, y)`: x < `width` and y < `height` of the class's pass map, unsigned (the map module's
/// `PassMapInBounds`).
pub(crate) fn p_in_bounds(h: &Host, cls: u32, x: i32, y: i32) -> i32 {
    match class_index(h, cls) {
        Some(k) => {
            let pm = pass_map(h, k);
            ((x as u32) < h.mem.r32(pm + L::PassMap::width) && (y as u32) < h.mem.r32(pm + L::PassMap::height)) as i32
        }
        None => 0,
    }
}

/// `pathworld.Pass(class, x, y)`: the 2-bit pass value of the class's pass map (0 closed, 1 at a cost, 3 open; the map module's
/// `PassMapGet`): word `width` * (y / 16) + x of `cells`, bits 2 * (y mod 16). 0 outside the map.
pub(crate) fn p_pass(h: &Host, cls: u32, x: i32, y: i32) -> i32 {
    let k = match class_index(h, cls) {
        Some(k) => k,
        None => return 0,
    };
    let pm = pass_map(h, k);
    let w = h.mem.r32(pm + L::PassMap::width);
    if (x as u32) >= w || (y as u32) >= h.mem.r32(pm + L::PassMap::height) {
        return 0;
    }
    let cells = h.blk(h.mem.r32(pm + L::PassMap::cells));
    if cells == 0 {
        return 0;
    }
    let word = w.wrapping_mul((y as u32) >> 4).wrapping_add(x as u32);
    ((h.mem.r32(cells.wrapping_add(word.wrapping_mul(4))) >> (2 * ((y as u32) & 15))) & 3) as i32
}

/// `pathworld.SeenSize(&w, &h)`: the visibility grid is half the map in each direction (2 by 2 cells a cell).
pub(crate) fn p_seen_size(h: &Host, pw: u32, ph: u32) {
    h.mem.w32(pw, h.g32(L::Game::width) / 2);
    h.mem.w32(ph, h.g32(L::Game::height) / 2);
}

/// `pathworld.Seen(player, x, y)`: whether the player has ever mapped cell (x, y) of the half-size grid: bit `player` of
/// `Game.visibilityMask`[hw * y + x], whatever the line of sight setting (`Game.mapFlags` bit 1); the `explored` map, the
/// cells in sight now, is never read (pathfinding.md, the cell state, step 3). 0 outside the grid.
pub(crate) fn p_seen(h: &Host, p: i32, x: i32, y: i32) -> i32 {
    let (hw, hh) = ((h.g32(L::Game::width) / 2) as i32, (h.g32(L::Game::height) / 2) as i32);
    if !(0..10).contains(&p) || x < 0 || y < 0 || x >= hw || y >= hh {
        return 0;
    }
    let mask = h.blk(h.g32(L::Game::visibilityMask));
    if mask == 0 {
        return 0;
    }
    ((h.mem.r16(mask + 2 * (hw * y + x) as u32) >> p) & 1) as i32
}

/// `pathworld.LineOfSight(class, x0, y0, x1, y1)`: every cell of the Bresenham segment is in bounds and not blocked (never
/// called by the module; spec only).
pub(crate) fn p_line_of_sight(h: &Host, cls: u32, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut x, mut y, mut err) = (x0, y0, dx + dy);
    loop {
        if p_in_bounds(h, cls, x, y) == 0 || p_pass(h, cls, x, y) == 0 {
            return 0;
        }
        if x == x1 && y == y1 {
            return 1;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// `pathworld.BeginSearch(unit)`: the map module's `RefreshMovedUnits(class, unit)` for the unit's movement class (a unit with
/// no class or no motion does nothing).
fn begin_search(c: &mut Caller<'_, Host>, unit: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    match unit_class(h, unit) {
        Some(k) if h.mem.r32(h.blk(unit) + L::Unit::motion) != 0 => call_void(c, Module::Map, "RefreshMovedUnits", &[k as i32, h.blk(unit) as i32]),
        _ => Ok(()),
    }
}

/// `pathworld.EndSearch(unit)`: the map module's `RefreshUnitIfStale(class, unit)`.
fn end_search(c: &mut Caller<'_, Host>, unit: u32) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    match unit_class(h, unit) {
        Some(k) if h.mem.r32(h.blk(unit) + L::Unit::motion) != 0 => call_void(c, Module::Map, "RefreshUnitIfStale", &[k as i32, h.blk(unit) as i32]),
        _ => Ok(()),
    }
}

pub fn resolve_path(name: &str) -> Option<Native> {
    Some(match name {
        "Tick" => |c, _p, r| {
            ret_i32(r, e_tick(host(c)) as i32);
            Ok(())
        },
        "SearchStepLimit" => |c, _p, r| {
            ret_i32(r, p_step_limit(host(c)) as i32);
            Ok(())
        },
        "PlayerCount" => |c, _p, r| {
            ret_i32(r, p_player_count(host(c)));
            Ok(())
        },
        "IsPlaying" => |c, p, r| {
            ret_i32(r, p_is_playing(host(c), ai32(p, 0)));
            Ok(())
        },
        "UnitsPerPlayer" => |c, _p, r| {
            ret_i32(r, p_units_per_player(host(c)));
            Ok(())
        },
        "FirstUnit" => |c, p, r| {
            ret_i32(r, first_unit(host(c), ai32(p, 0)) as i32);
            Ok(())
        },
        "LastUnit" => |c, p, r| {
            ret_i32(r, last_unit(host(c), ai32(p, 0)) as i32);
            Ok(())
        },
        "NextUnit" => |_c, p, r| {
            ret_i32(r, next_unit(au32(p, 0)) as i32);
            Ok(())
        },
        "UnitState" => |c, p, r| {
            ret_i32(r, p_unit_state(host(c), au32(p, 0), au32(p, 1)));
            Ok(())
        },
        "MoveClass" => |c, p, r| {
            ret_i32(r, p_move_class(host(c), ai32(p, 0)) as i32);
            Ok(())
        },
        "InBounds" => |c, p, r| {
            ret_i32(r, p_in_bounds(host(c), au32(p, 0), ai32(p, 1), ai32(p, 2)));
            Ok(())
        },
        "Pass" => |c, p, r| {
            ret_i32(r, p_pass(host(c), au32(p, 0), ai32(p, 1), ai32(p, 2)));
            Ok(())
        },
        "SeenSize" => |c, p, _r| {
            p_seen_size(host(c), au32(p, 0), au32(p, 1));
            Ok(())
        },
        "Seen" => |c, p, r| {
            ret_i32(r, p_seen(host(c), ai32(p, 0), ai32(p, 1), ai32(p, 2)));
            Ok(())
        },
        "LineOfSight" => |c, p, r| {
            ret_i32(r, p_line_of_sight(host(c), au32(p, 0), ai32(p, 1), ai32(p, 2), ai32(p, 3), ai32(p, 4)));
            Ok(())
        },
        // the pass state from terrain and features alone: the same words as Pass (the stamps of units are not kept apart); never called
        "TerrainPass" => |c, p, r| {
            ret_i32(r, p_pass(host(c), au32(p, 0), ai32(p, 1), ai32(p, 2)));
            Ok(())
        },
        "BeginSearch" => |c, p, _r| begin_search(c, au32(p, 0)),
        "EndSearch" => |c, p, _r| end_search(c, au32(p, 0)),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------------------------------
// The test tool: replays the recorded world-view calls of /data/tests/replay/{economy,pathfinding} against the functions above.
//
// A recording lists only the module's own read set (`r` lines), never the engine state the world view answers from (units'
// flags, defs, pass maps ...). So the tool restores the `r` lines it can resolve (via /data/layout.json), PRIMES each import's
// inputs in the synthetic block from the recorded answer (the inverse of the mapping implemented above), calls the function
// and compares the result, the written struct and the `o` lines. That checks the layout and arithmetic of every answer; the
// mapping choices themselves are verified only where an input comes from an `r` line, the call's tick, or a table's own
// numbering (see `noncircular` in the report).
#[cfg(test)]
mod tests {
    use super::super::mem::Mem;
    use super::*;
    use std::collections::{BTreeMap, HashMap, HashSet};

    const MEM: usize = 24 << 20;
    const GAME: u32 = BLOCK_BASE + 0x1000;
    const SIM: u32 = GAME + 0x40000;
    // block offsets of the synthetic tables (the units are where the recordings' raw unit numbers put them)
    const UNITS_OFF: u32 = 3_315_584;
    const DEFS_OFF: u32 = 4_300_000;
    const CELLS_OFF: u32 = 5_000_000;
    const PASS_OFF: u32 = 5_400_000;
    const VIS_OFF: u32 = 6_000_000;
    const INFO_OFF: u32 = 6_100_000;
    const W: u32 = 224;
    const H: u32 = 102;

    struct Fields(HashMap<String, HashMap<String, (u32, u32, String)>>);

    fn load_layout() -> Option<Fields> {
        let txt = std::fs::read_to_string("/data/layout.json").ok()?;
        let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
        let mut out = HashMap::new();
        for (name, rec) in v["records"].as_object()? {
            let mut f = HashMap::new();
            for fld in rec["fields"].as_array()? {
                if let (Some(n), Some(o), Some(s)) = (fld["name"].as_str(), fld["offset"].as_u64(), fld["size"].as_u64()) {
                    f.entry(n.to_string()).or_insert((o as u32, s as u32, fld["type"].as_str().unwrap_or("").to_string()));
                }
            }
            out.insert(name.clone(), f);
        }
        Some(Fields(out))
    }

    struct Line {
        kind: char,
        text: String,
    }
    struct Call {
        tick: Option<u32>,
        lines: Vec<Line>,
    }

    fn parse(path: &std::path::Path) -> Vec<Call> {
        let txt = std::fs::read_to_string(path).unwrap();
        let mut calls: Vec<Call> = Vec::new();
        for l in txt.lines() {
            if let Some(rest) = l.strip_prefix("call ") {
                let mut it = rest.split_whitespace();
                let t = it.next().and_then(|t| t.parse().ok());
                calls.push(Call { tick: t, lines: Vec::new() });
            } else if let (Some(c), true) = (calls.last_mut(), l.starts_with("  ") && !l.starts_with("    ")) {
                let b = l.trim_start();
                if b.len() > 2 {
                    c.lines.push(Line { kind: b.chars().next().unwrap(), text: b[2..].to_string() });
                }
            }
        }
        calls
    }

    struct World {
        h: Host,
        _mem: Vec<u8>,
        classes: HashMap<u32, u32>, // recorded class number -> class index
        index_known: HashSet<u32>,  // players whose Player.index came from an `r` line
        next_pass_cells: u32,
    }

    impl World {
        fn new() -> World {
            let mut mem = vec![0u8; MEM];
            let mut h = Host::new(Mem::new(mem.as_mut_ptr(), mem.len()));
            h.game = GAME;
            h.sim = SIM;
            h.gw32(L::Game::units, UNITS_OFF);
            h.gw32(L::Game::defs, DEFS_OFF);
            h.gw32(L::Game::unitDefCount, 1024);
            h.gw32(L::Game::cells, CELLS_OFF);
            h.gw32(L::Game::width, W);
            h.gw32(L::Game::height, H);
            h.gw32(L::Game::visibilityMask, VIS_OFF);
            for p in 0..11u32 {
                let a = GAME + L::Game::players + L::Player::SIZE * p;
                h.mem.w32(a + L::Player::info, INFO_OFF + 185 * p);
            }
            World { h, _mem: mem, classes: HashMap::new(), index_known: HashSet::new(), next_pass_cells: PASS_OFF }
        }
        fn unit(&self, k: u32) -> u32 {
            UNITS_OFF + 280 * k
        }
        fn player_addr(&self, p: u32) -> u32 {
            GAME + L::Game::players + L::Player::SIZE * p
        }
        /// The class index of a recorded class number (a new one takes the next free index) and its pass map set up.
        fn class_of(&mut self, rec: u32) -> u32 {
            if let Some(k) = self.classes.get(&rec) {
                return *k;
            }
            let k = self.classes.len() as u32;
            assert!(k < 32);
            self.classes.insert(rec, k);
            let pm = SIM + L::SimGlobals::g_passMaps + L::PassMap::SIZE * k;
            self.h.mem.w32(pm + L::PassMap::width, W);
            self.h.mem.w32(pm + L::PassMap::height, H);
            self.h.mem.w32(pm + L::PassMap::cells, self.next_pass_cells);
            self.next_pass_cells += W * ((H + 15) / 16) * 4;
            // the class record is defined
            let rec = SIM + L::SimGlobals::g_movementClasses + 16 * k;
            self.h.mem.w32(rec + L::MovementClass::name, 0x1234);
            k
        }
        fn class_off(&self, k: u32) -> u32 {
            (SIM - BLOCK_BASE) + L::SimGlobals::g_movementClasses + 16 * k
        }
    }

    /// A word of a recorded tuple or value.
    fn word(s: &str) -> Option<u32> {
        let s = s.trim();
        if let Some(x) = s.strip_prefix("f32:0x") {
            return u32::from_str_radix(x, 16).ok();
        }
        if let Some(x) = s.strip_prefix("0x") {
            return u32::from_str_radix(x, 16).ok();
        }
        if s == "null" {
            return Some(0);
        }
        s.parse::<i64>().ok().map(|v| v as u32)
    }

    /// The top-level items of "(a,(b,c),d)" (the nested group stays a string).
    fn split_tuple(s: &str) -> Vec<String> {
        let s = s.trim();
        let s = s.strip_prefix('(').and_then(|x| x.strip_suffix(')')).unwrap_or(s);
        let (mut out, mut depth, mut cur) = (Vec::new(), 0, String::new());
        for ch in s.chars() {
            match ch {
                '(' => {
                    depth += 1;
                    cur.push(ch)
                }
                ')' => {
                    depth -= 1;
                    cur.push(ch)
                }
                ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
                _ => cur.push(ch),
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }

    /// The words of a tuple; a nested "(x,y)" is a `Point16` word.
    fn tuple_words(s: &str) -> Option<Vec<u32>> {
        let mut v = Vec::new();
        for it in split_tuple(s) {
            if it.starts_with('(') {
                let p = split_tuple(&it);
                let (x, y) = (word(p.first()?)? as u16 as u32, word(p.get(1)?)? as u16 as u32);
                v.push(x | (y << 16));
            } else {
                v.push(word(&it)?);
            }
        }
        Some(v)
    }

    /// A unit as the block offset: `Unit#k` or a raw number.
    fn unit_ref(w: &World, s: &str) -> Option<u32> {
        let s = s.trim();
        if let Some(k) = s.strip_prefix("Unit#") {
            return k.parse::<u32>().ok().map(|k| w.unit(k));
        }
        if s == "null" {
            return Some(0);
        }
        s.parse::<u32>().ok()
    }

    #[derive(Default)]
    struct Stat {
        ok: u32,
        bad: u32,
        examples: Vec<String>,
    }
    #[derive(Default)]
    struct Report {
        stats: BTreeMap<String, Stat>,
        skipped_r: BTreeMap<String, u32>,
        unparsed: BTreeMap<String, u32>,
        notes: Vec<String>,
    }
    impl Report {
        fn rec(&mut self, name: &str, ok: bool, what: impl FnOnce() -> String) {
            let s = self.stats.entry(name.to_string()).or_default();
            if ok {
                s.ok += 1;
            } else {
                s.bad += 1;
                if s.examples.len() < 4 {
                    s.examples.push(what());
                }
            }
        }
    }

    /// Writes an `r` line's value into the synthetic block; false when the field or the value cannot be resolved.
    fn restore(w: &mut World, f: &Fields, line: &str, rep: &mut Report) {
        let (name, val) = match line.split_once(' ') {
            Some(x) => x,
            None => return,
        };
        let skip = |rep: &mut Report, why: &str| {
            *rep.skipped_r.entry(format!("{} ({})", name.split('#').next().unwrap_or(name).split('.').next().unwrap_or(""), why)).or_default() += 1;
        };
        let (kind, field, idx) = if let Some((obj, field)) = name.split_once('.') {
            match obj.split_once('#') {
                Some((k, n)) => (k, field, n.parse::<u32>().unwrap_or(0)),
                None => (obj, field, 0),
            }
        } else {
            skip(rep, "no field");
            return;
        };
        let base = match kind {
            "Game" => GAME,
            "SimGlobals" => SIM,
            "Player" => w.player_addr(idx),
            "Unit" => BLOCK_BASE + w.unit(idx),
            "UnitDef" => BLOCK_BASE + DEFS_OFF + 585 * idx,
            "Cell" => BLOCK_BASE + CELLS_OFF + 13 * idx,
            "PassMap" => SIM + L::SimGlobals::g_passMaps + 32 * idx,
            "MovementClass" => SIM + L::SimGlobals::g_movementClasses + 16 * idx,
            other => {
                skip(rep, &format!("record {other} is the module's"));
                return;
            }
        };
        let (off, size, _ty) = match f.0.get(kind).and_then(|m| m.get(field)) {
            Some(x) => x.clone(),
            None => {
                skip(rep, "field not in layout.json");
                return;
            }
        };
        let v = val.trim();
        let a = base + off;
        // Refs to objects
        if let Some((k, n)) = v.split_once('#') {
            if k == "Unit" {
                if let Ok(n) = n.parse::<u32>() {
                    w.h.mem.w32(a, w.unit(n));
                    return;
                }
            }
            skip(rep, "object ref");
            return;
        }
        if let Some(x) = v.strip_prefix("f64:0x") {
            if let Ok(b) = u64::from_str_radix(x, 16) {
                w.h.mem.w64(a, b);
                return;
            }
        }
        if v.starts_with('(') {
            if let Some(ws) = tuple_words(v) {
                if ws.len() == 1 && size == 4 {
                    w.h.mem.w32(a, ws[0]);
                    return;
                }
            }
            skip(rep, "tuple");
            return;
        }
        if v.starts_with("x:") || v.starts_with('"') || v.starts_with('[') || v.contains('/') {
            skip(rep, "bytes/array/string");
            return;
        }
        match word(v) {
            Some(x) => {
                match size {
                    1 => w.h.mem.w8(a, x as u8),
                    2 => w.h.mem.w16(a, x as u16),
                    4 => w.h.mem.w32(a, x),
                    _ => {
                        skip(rep, "size");
                        return;
                    }
                }
                if kind == "Player" && field == "index" {
                    w.index_known.insert(idx);
                }
                if kind == "Game" && (field == "width" || field == "height") {
                    // the synthetic tables are laid out for 224 x 102
                    assert!(x == if field == "width" { W } else { H }, "a map of another size: {x}");
                }
            }
            None => skip(rep, "value form"),
        }
    }

    fn out_line<'a>(lines: &'a [Line], i: usize, name: &str) -> Option<&'a str> {
        let l = lines.get(i + 1)?;
        if l.kind == 'o' {
            let (n, v) = l.text.split_once(' ')?;
            if n == name {
                return Some(v);
            }
        }
        None
    }

    fn words_at(h: &Host, a: u32, n: u32) -> Vec<u32> {
        (0..n).map(|i| h.mem.r32(a + 4 * i)).collect()
    }

    const OUT: u32 = BLOCK_BASE + 0x3000; // scratch for out structs (inside the unused start of the block)

    fn replay(w: &mut World, f: &Fields, calls: &[Call], rep: &mut Report, group: &str) {
        for call in calls {
            if let Some(t) = call.tick {
                w.h.set_game_tick(t);
            }
            for (i, l) in call.lines.iter().enumerate() {
                if l.kind == 'r' {
                    restore(w, f, &l.text, rep);
                    continue;
                }
                if l.kind != 'i' {
                    continue;
                }
                let (left, result) = match l.text.split_once(" = ") {
                    Some((a, b)) => (a, Some(b.trim())),
                    None => (l.text.as_str(), None),
                };
                let mut toks = left.splitn(2, ' ');
                let imp = toks.next().unwrap_or("");
                let args: Vec<&str> = toks.next().unwrap_or("").split_whitespace().collect();
                let short = match imp.strip_prefix(group) {
                    Some(s) => s.trim_start_matches('.'),
                    None => continue,
                };
                let key = format!("{group}.{short}");
                let ia = |k: usize| -> Option<i64> { args.get(k).and_then(|s| s.parse::<i64>().ok()) };
                let res_word = result.and_then(word);
                let res_unit = result.and_then(|s| unit_ref(w, s));
                let tick = call.tick.unwrap_or(0);
                macro_rules! unparsed {
                    () => {{
                        *rep.unparsed.entry(key.clone()).or_default() += 1;
                        continue;
                    }};
                }
                match (group, short) {
                    (_, "Tick") => {
                        // not primed: the answer is the call's tick
                        let got = e_tick(&w.h);
                        rep.rec(&key, Some(got) == res_word && got == tick, || format!("tick {tick}: got {got}, recorded {result:?}"));
                    }
                    ("econworld", "Difficulty") => {
                        let v = match res_word {
                            Some(v) => v,
                            None => unparsed!(),
                        };
                        w.h.gw32(L::Game::difficulty, v);
                        let got = e_difficulty(&w.h);
                        rep.rec(&key, got as u32 == v, || format!("got {got}, recorded {v}"));
                    }
                    ("econworld", "SharingEnabled") => {
                        let v = match res_word {
                            Some(v) => v,
                            None => unparsed!(),
                        };
                        w.h.gw8(L::Game::netGameFlags, v as u8);
                        let got = e_sharing(&w.h);
                        rep.rec(&key, got as u32 == v, || format!("got {got}, recorded {v}"));
                    }
                    ("econworld", "Wind") | ("econworld", "Tide") => {
                        let v = match res_word {
                            Some(v) => v,
                            None => unparsed!(),
                        };
                        let got = if short == "Wind" {
                            w.h.gw32(L::Game::windStrength, v);
                            e_wind(&w.h)
                        } else {
                            w.h.gw32(L::Game::tidal, v);
                            e_tide(&w.h)
                        };
                        rep.rec(&key, got.to_bits() == v, || format!("got {:#x}, recorded {v:#x}", got.to_bits()));
                    }
                    ("econworld", "PlayerInfo") => {
                        let (p, exp) = match (ia(0), result.and_then(tuple_words)) {
                            (Some(p), Some(e)) if e.len() == 9 => (p as u32, e),
                            _ => unparsed!(),
                        };
                        let a = w.player_addr(p);
                        let known = w.index_known.contains(&p);
                        // prime: active, type, (index unless an `r` line gave it), PlayerInfo kind and share bits, unit counters
                        w.h.mem.w32(a + L::Player::active, exp[0]);
                        w.h.mem.w8(a + L::Player::type_, exp[1] as u8);
                        if !known {
                            w.h.mem.w8(a + L::Player::index, exp[2] as u8);
                        }
                        let info = INFO_OFF + 185 * p + BLOCK_BASE;
                        w.h.mem.w8(info + L::PlayerInfo::kind, if exp[3] != 0 { 1 } else { 2 });
                        w.h.mem.w8(info + L::PlayerInfo::flags_97, ((exp[4] << 1) | (exp[5] << 2) | (exp[6] << 5)) as u8);
                        w.h.mem.w16(a + L::Player::unitCount, 0);
                        w.h.mem.w32(a + L::Player::unitsCreated, if exp[7] != 0 { 0 } else { 5 });
                        e_player_info(&w.h, p as i32, OUT);
                        let got = words_at(&w.h, OUT, 9);
                        rep.rec(&key, got == exp, || format!("player {p}: got {got:?}, recorded {exp:?}"));
                        if known {
                            rep.rec("econworld.PlayerInfo.index (from `r Player#p.index`)", got[2] == exp[2], || format!("player {p}: got {}, recorded {}", got[2], exp[2]));
                        }
                    }
                    ("econworld", "Allied") => {
                        let (f, t, v) = match (ia(0), ia(1), res_word) {
                            (Some(f), Some(t), Some(v)) => (f as u32, t as u32, v),
                            _ => unparsed!(),
                        };
                        w.h.mem.w8(w.player_addr(f) + L::Player::allied + t, v as u8);
                        let got = e_allied(&w.h, f as i32, t as i32);
                        rep.rec(&key, got as u32 == v, || format!("got {got}, recorded {v}"));
                    }
                    (_, "FirstUnit") | (_, "LastUnit") => {
                        let (p, u) = match (ia(0), res_unit) {
                            (Some(p), Some(u)) => (p as u32, u),
                            _ => unparsed!(),
                        };
                        let a = w.player_addr(p);
                        let (fld, got_fn): (u32, fn(&Host, i32) -> u32) = if short == "FirstUnit" { (L::Player::unitsBegin, first_unit) } else { (L::Player::unitsEnd, last_unit) };
                        w.h.mem.w32(a + fld, u);
                        let got = got_fn(&w.h, p as i32);
                        rep.rec(&key, got == u, || format!("player {p}: got {got}, recorded {u}"));
                        // a player's range is `unitsPerPlayer` slots, both ends inclusive
                        let (b, e) = (w.h.mem.r32(a + L::Player::unitsBegin), w.h.mem.r32(a + L::Player::unitsEnd));
                        if b != 0 && e != 0 {
                            rep.rec("noncircular: Last - First = 249 records (250 slots, inclusive)", e - b == 249 * 280, || format!("player {p}: {} records", (e as i64 - b as i64) / 280));
                        }
                    }
                    (_, "NextUnit") => {
                        let (u, v) = match (args.first().and_then(|s| unit_ref(w, s)), res_unit) {
                            (Some(u), Some(v)) => (u, v),
                            _ => unparsed!(),
                        };
                        let got = next_unit(u);
                        rep.rec(&key, got == v, || format!("got {got}, recorded {v}"));
                    }
                    ("econworld", "UnitSlot") => {
                        let (u, v) = match (args.first().and_then(|s| unit_ref(w, s)), res_word) {
                            (Some(u), Some(v)) => (u, v),
                            _ => unparsed!(),
                        };
                        let got = slot_of(&w.h, u);
                        rep.rec(&key, got as u32 == v, || format!("unit {u}: got {got}, recorded {v}"));
                    }
                    ("econworld", "UnitInfo") => {
                        let (u, v) = match (args.first().and_then(|s| unit_ref(w, s)), res_word) {
                            (Some(u), Some(v)) => (u, v),
                            _ => unparsed!(),
                        };
                        let exp = match out_line(&call.lines, i, "uinfo").and_then(tuple_words) {
                            Some(e) if e.len() == 15 => e,
                            _ => unparsed!(),
                        };
                        let a = BLOCK_BASE + u;
                        let m = &w.h.mem;
                        m.w8(a + L::Unit::playerIndex, exp[0] as u8);
                        m.w16(a + L::Unit::unitDefIndex, exp[1] as u16);
                        let fl = (exp[2] << 29) | (exp[4] << 11) | (exp[5] << 12) | (exp[6] << 16);
                        m.w32(a + L::Unit::flags, fl);
                        m.w8(a + L::Unit::activateFlags, exp[3] as u8);
                        m.w32(a + L::Unit::workTime, exp[7]);
                        m.w32(a + L::Unit::buildLeft, exp[8]);
                        m.w32(a + L::Unit::extraction, exp[9]);
                        m.w32(a + L::Unit::cell, (exp[10] & 0xffff) | (exp[11] << 16));
                        m.w32(a + L::Unit::footprint, (exp[12] & 0xffff) | (exp[13] << 16));
                        m.w32(a + L::Unit::script, if exp[14] != 0 { 0x777 } else { 0 });
                        let got_r = e_unit_info(&w.h, u, OUT);
                        let got = words_at(&w.h, OUT, 15);
                        rep.rec(&key, got_r as u32 == v && got == exp, || format!("unit {}: got {got_r} {got:?}, recorded {v} {exp:?}", slot_of(&w.h, u)));
                        // the result is "the slot holds a unit" exactly when the type is not 0
                        rep.rec("noncircular: UnitInfo result == (type != 0) in every recording", (v != 0) == (exp[1] != 0), || format!("result {v}, type {}", exp[1]));
                    }
                    ("econworld", "TypeInfo") => {
                        let (t, exp) = match (ia(0), result.and_then(tuple_words)) {
                            (Some(t), Some(e)) if e.len() == 11 => (t as u32, e),
                            _ => unparsed!(),
                        };
                        let d = BLOCK_BASE + DEFS_OFF + 585 * t;
                        let fl = [L::UnitDef::energymake, L::UnitDef::energyuse, L::UnitDef::metalmake, L::UnitDef::extractsMetal, L::UnitDef::windgenerator, L::UnitDef::tidalgenerator, L::UnitDef::cloakcost, L::UnitDef::cloakcostmoving, L::UnitDef::energystorage, L::UnitDef::metalstorage];
                        for (k, o) in fl.iter().enumerate() {
                            w.h.mem.w32(d + o, exp[k]);
                        }
                        w.h.mem.w8(d + L::UnitDef::makesMetal, exp[10] as u8);
                        e_type_info(&w.h, t as i32, OUT);
                        let got = words_at(&w.h, OUT, 11);
                        rep.rec(&key, got == exp, || format!("type {t}: got {got:?}, recorded {exp:?}"));
                    }
                    ("econworld", "CellMetal") => {
                        let (x, y, v) = match (ia(0), ia(1), result.and_then(|s| s.parse::<i32>().ok())) {
                            (Some(x), Some(y), Some(v)) => (x as i32, y as i32, v),
                            _ => unparsed!(),
                        };
                        if v >= 0 {
                            w.h.mem.w8(BLOCK_BASE + CELLS_OFF + 13 * (y as u32 * W + x as u32) + L::Cell::metal, v as u8);
                        }
                        let got = e_cell_metal(&w.h, x, y);
                        rep.rec(&key, got == v, || format!("({x},{y}): got {got}, recorded {v}"));
                    }
                    ("econworld", "Emit") => { /* forwards to services.Emit; needs a module to run */ }
                    ("pathworld", "SearchStepLimit") => {
                        let v = match res_word {
                            Some(v) => v,
                            None => unparsed!(),
                        };
                        // not primed: no SET_SEARCH in a recorded match, the host field is 0
                        let got = p_step_limit(&w.h);
                        rep.rec(&key, got == v, || format!("got {got}, recorded {v}"));
                    }
                    ("pathworld", "PlayerCount") => {
                        let v = match res_word {
                            Some(v) => v,
                            None => unparsed!(),
                        };
                        w.h.gw16(L::Game::numPlayers, v as u16);
                        let got = p_player_count(&w.h);
                        rep.rec(&key, got as u32 == v, || format!("got {got}, recorded {v}"));
                    }
                    ("pathworld", "IsPlaying") => {
                        let (p, v) = match (ia(0), res_word) {
                            (Some(p), Some(v)) => (p as u32, v),
                            _ => unparsed!(),
                        };
                        w.h.mem.w32(w.player_addr(p) + L::Player::active, v);
                        let got = p_is_playing(&w.h, p as i32);
                        rep.rec(&key, got as u32 == v, || format!("got {got}, recorded {v}"));
                    }
                    ("pathworld", "UnitsPerPlayer") => {
                        let v = match res_word {
                            Some(v) => v,
                            None => unparsed!(),
                        };
                        w.h.gw16(L::Game::unitsPerPlayer, v as u16);
                        let got = p_units_per_player(&w.h);
                        rep.rec(&key, got as u32 == v, || format!("got {got}, recorded {v}"));
                    }
                    ("pathworld", "UnitState") => {
                        let (u, v) = match (ia(0), res_word) {
                            (Some(u), Some(v)) => (u as u32, v),
                            _ => unparsed!(),
                        };
                        let exp = match out_line(&call.lines, i, "out").and_then(tuple_words) {
                            Some(e) if e.len() == 6 => e,
                            _ => {
                                if v == 0 {
                                    vec![]
                                } else {
                                    unparsed!()
                                }
                            }
                        };
                        let a = BLOCK_BASE + u;
                        if v != 0 {
                            let k = w.class_of(exp[3]);
                            let m = &w.h.mem;
                            m.w8(a + L::Unit::playerIndex, exp[0] as u8);
                            m.w32(a + L::Unit::cell, exp[1]);
                            m.w16(a + L::Unit::heading, exp[2] as u16);
                            m.w16(a + L::Unit::unitDefIndex, 7);
                            m.w32(BLOCK_BASE + DEFS_OFF + 585 * 7 + L::UnitDef::movementclass, w.class_off(k));
                            let rec = SIM + L::SimGlobals::g_movementClasses + 16 * k;
                            m.w16(rec + L::MovementClass::footprintX, exp[4] as u16);
                            m.w16(rec + L::MovementClass::footprintZ, exp[5] as u16);
                        } else {
                            w.h.mem.w16(a + L::Unit::unitDefIndex, 0);
                        }
                        zero_words(&w.h, OUT, 6);
                        let got_r = p_unit_state(&w.h, u, OUT);
                        let got = words_at(&w.h, OUT, 6);
                        let mut want = exp.clone();
                        if v != 0 {
                            want[3] = w.class_off(w.classes[&exp[3]]);
                        }
                        rep.rec(&key, got_r as u32 == v && (v == 0 || got == want), || format!("unit {u}: got {got_r} {got:?}, recorded {v} {want:?}"));
                    }
                    ("pathworld", "InBounds") | ("pathworld", "Pass") => {
                        let (c, x, y, v) = match (ia(0), ia(1), ia(2), res_word) {
                            (Some(c), Some(x), Some(y), Some(v)) => (c as u32, x as i32, y as i32, v),
                            _ => unparsed!(),
                        };
                        let k = w.class_of(c);
                        let co = w.class_off(k);
                        if short == "Pass" {
                            let pm = SIM + L::SimGlobals::g_passMaps + 32 * k;
                            let cells = BLOCK_BASE + w.h.mem.r32(pm + L::PassMap::cells);
                            let wa = cells + 4 * (W * (y as u32 >> 4) + x as u32);
                            let sh = 2 * (y as u32 & 15);
                            let cur = w.h.mem.r32(wa);
                            w.h.mem.w32(wa, (cur & !(3 << sh)) | ((v & 3) << sh));
                            let got = p_pass(&w.h, co, x, y);
                            rep.rec(&key, got as u32 == v, || format!("({x},{y}): got {got}, recorded {v}"));
                        } else {
                            let got = p_in_bounds(&w.h, co, x, y);
                            rep.rec(&key, got as u32 == v, || format!("({x},{y}): got {got}, recorded {v}"));
                            // not primed: the pass map is the size of the map (Game.width x Game.height from the `r` lines)
                            rep.rec("noncircular: InBounds = inside Game.width x Game.height", ((x as u32) < W && (y as u32) < H) as u32 == v, || format!("({x},{y}) recorded {v}"));
                        }
                    }
                    ("pathworld", "SeenSize") => {
                        let (ew, eh) = match (out_line(&call.lines, i, "width").and_then(word), call.lines.get(i + 2).and_then(|l| l.text.strip_prefix("height ")).and_then(word)) {
                            (Some(a), Some(b)) => (a, b),
                            _ => unparsed!(),
                        };
                        p_seen_size(&w.h, OUT, OUT + 4);
                        let (gw, gh) = (w.h.mem.r32(OUT), w.h.mem.r32(OUT + 4));
                        // not primed: Game.width / Game.height come from the `r` lines
                        rep.rec(&key, (gw, gh) == (ew, eh), || format!("got {gw}x{gh}, recorded {ew}x{eh}"));
                    }
                    ("pathworld", "Seen") => {
                        let (p, x, y, v) = match (ia(0), ia(1), ia(2), res_word) {
                            (Some(p), Some(x), Some(y), Some(v)) => (p as u32, x as i32, y as i32, v),
                            _ => unparsed!(),
                        };
                        w.h.gw16(L::Game::mapFlags, 0);
                        let wa = BLOCK_BASE + VIS_OFF + 2 * ((W / 2) * y as u32 + x as u32);
                        let cur = w.h.mem.r16(wa);
                        w.h.mem.w16(wa, (cur & !(1 << p)) | ((v as u16 & 1) << p));
                        let got = p_seen(&w.h, p as i32, x, y);
                        rep.rec(&key, got as u32 == v, || format!("p{p} ({x},{y}): got {got}, recorded {v}"));
                    }
                    ("pathworld", "BeginSearch") | ("pathworld", "EndSearch") => { /* calls the map module; needs one */ }
                    _ => {
                        *rep.unparsed.entry(format!("{key} (no handler)")).or_default() += 1;
                    }
                }
            }
        }
    }

    /// `Seen` reads `visibilityMask` whatever the line of sight setting: a mapped cell out of sight is seen, a cell in sight
    /// that the mask does not have is not (btm#206: units shuttled when cells that left sight counted as open again).
    #[test]
    fn seen_is_the_visibility_mask_whatever_the_line_of_sight() {
        const EXPLORED_OFF: u32 = 6_080_000;
        let w = World::new();
        let (hw, hh) = (W / 2, H / 2);
        let p = 2u32;
        let a = w.player_addr(p);
        w.h.mem.w32(a + L::Player::explored, EXPLORED_OFF);
        w.h.mem.w32(a + L::Player::exploredWidth, hw);
        w.h.mem.w32(a + L::Player::exploredHeight, hh);
        let mask_at = |x: u32, y: u32| BLOCK_BASE + VIS_OFF + 2 * (hw * y + x);
        // (5, 7) mapped and out of sight; (6, 7) in sight and not in the mask; (8, 7) mapped by player 3 only
        w.h.mem.w16(mask_at(5, 7), 1 << p);
        w.h.mem.w8(BLOCK_BASE + EXPLORED_OFF + hw * 7 + 6, 1);
        w.h.mem.w16(mask_at(8, 7), 1 << 3);
        for flags in [0u16, 2] {
            w.h.gw16(L::Game::mapFlags, flags);
            assert_eq!(p_seen(&w.h, p as i32, 5, 7), 1, "mapFlags {flags}: mapped, out of sight");
            assert_eq!(p_seen(&w.h, p as i32, 6, 7), 0, "mapFlags {flags}: in sight, not mapped");
            assert_eq!(p_seen(&w.h, p as i32, 8, 7), 0, "mapFlags {flags}: another player's");
            assert_eq!(p_seen(&w.h, 3, 8, 7), 1, "mapFlags {flags}: player 3's own");
            assert_eq!(p_seen(&w.h, p as i32, hw as i32, 7), 0, "mapFlags {flags}: outside the grid");
        }
    }

    #[test]
    fn world_views_against_recordings() {
        let f = match load_layout() {
            Some(f) => f,
            None => {
                eprintln!("no /data/layout.json: skipped");
                return;
            }
        };
        let mut rep = Report::default();
        for (dir, group) in [("economy", "econworld"), ("pathfinding", "pathworld")] {
            let mut files: Vec<_> = match std::fs::read_dir(format!("/data/tests/replay/{dir}")) {
                Ok(d) => d.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect(),
                Err(_) => {
                    eprintln!("no recordings of {dir}: skipped");
                    continue;
                }
            };
            files.sort();
            for p in files {
                let calls = parse(&p);
                let mut w = World::new();
                replay(&mut w, &f, &calls, &mut rep, group);
            }
        }
        eprintln!("\n=== world views against the recordings (ok / bad) ===");
        let mut bad = 0;
        for (k, s) in &rep.stats {
            eprintln!("{k:<90} {:>7} / {}", s.ok, s.bad);
            for e in &s.examples {
                eprintln!("      {e}");
            }
            bad += s.bad;
        }
        eprintln!("--- `r` lines not restored (the module's own records, arrays, refs) ---");
        for (k, n) in &rep.skipped_r {
            eprintln!("{k:<80} {n}");
        }
        for (k, n) in &rep.unparsed {
            eprintln!("could not parse / handle: {k} x{n}");
        }
        for n in &rep.notes {
            eprintln!("{n}");
        }
        assert_eq!(bad, 0, "world view answers differ from the recordings");
    }
}
