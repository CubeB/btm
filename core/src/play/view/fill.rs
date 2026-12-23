//! Fills the `PlayerView` in the view region from the simulation's state (docs/view.md): one function, `ViewCtl::fill_region`.
//!
//! The memory is split once at `VIEW_BASE`: the state is read through `Rd` (an address outside the memory reads 0) and the view is written
//! through `Wr`, with the offsets of `layout.rs`. Every row is zeroed and then written whole, so the padding bytes of S are zero.
use super::layout::{self as lay, PlayerView as PV};
use super::rd::{Rd, Wr};
use super::tables::{self, Tables};
use super::ViewCtl;
use crate::play::host::{BLOCK_BASE, LOAD_MORE_BASE, VIEW_BASE};
use crate::play::layout_gen as G;
use std::collections::HashMap;

const UNIT: u32 = G::Unit::SIZE;
const WEAPON_DEF: u32 = G::WeaponDef::SIZE;
const MAX_PIECES_PER_UNIT: u32 = 512;
const MAX_ORDERS_PER_LIST: u32 = 4096;
// the enum values of interfaces/view.h (the `#define`s are in layout.rs)
const REL_OWN: u32 = 1;
const REL_ALLIED: u32 = 2;
const REL_CONTROLLED: u32 = 4;
const REL_SELECTABLE: u32 = 8;
const REL_UNSEEN: u32 = 16;
const BLIP_RADAR: u32 = 1;
const BLIP_SONAR: u32 = 2;
const BLIP_OWN: u32 = 4;
const BLIP_DAMAGED: u32 = 8;
const TR_PIECES: u32 = 1;
const TR_ORDERS: u32 = 2;
const TR_FEATURES: u32 = 4;
const TR_SIGHT: u32 = 8;
const TR_DEBRIS: u32 = 16;
const TR_CELLS: u32 = 32;
const FACE_NONE: u32 = 0;
const FACE_FILLED: u32 = 1;
const FACE_TEXTURED: u32 = 2;
const SPOT_BURN: u32 = 1;
const SPOT_DIE: u32 = 2;
const SPOT_RECLAMATE: u32 = 3;

#[inline]
pub(super) fn blk(off: u32) -> u32 {
    if off == 0 {
        0
    } else {
        BLOCK_BASE.wrapping_add(off)
    }
}

/// What a fill reads besides the memory.
pub(super) struct Env {
    pub game: u32,
    pub sim: u32,
    /// The linear address of the economy module's region (0 when it has none): the account of unit slot k is at `48 * k`.
    pub econ_region: u32,
}

/// The sight of the viewer, for the tests of "in sight" (docs/view.md, "Words").
struct Sight {
    gw: i32,
    gh: i32,
    /// The cells the view holds: `min(gw * gh, VIEW_MAX_GRID_CELLS)`.
    n: usize,
    los_on: bool,
}

impl Sight {
    /// Whether the point whose whole 16-bit coordinates are `xw`, `yw`, `zw` is in sight.
    #[inline]
    fn in_sight(&self, w: &Wr, xw: i16, yw: i16, zw: i16) -> bool {
        let col = (xw as i32) >> 5;
        let row = ((zw as i32) - ((yw as i32) >> 1)) >> 5;
        if col < 0 || col >= self.gw || row < 0 || row >= self.gh {
            return false;
        }
        let k = row as usize * self.gw as usize + col as usize;
        if k >= self.n {
            return false;
        }
        let s = w.r8(PV::sight + k) & 3;
        if self.los_on {
            s == 2
        } else {
            s != 0
        }
    }
    #[inline]
    fn in_sight_fixed(&self, w: &Wr, x: i32, y: i32, z: i32) -> bool {
        self.in_sight(w, (x >> 16) as i16, (y >> 16) as i16, (z >> 16) as i16)
    }
}

/// The names of the textures of the faces, in the order of first use.
#[derive(Default, Clone)]
pub(super) struct TexTab {
    names: Vec<[u8; 32]>,
    map: HashMap<[u8; 32], u16>,
}

impl TexTab {
    fn clear(&mut self) {
        self.names.clear();
        self.map.clear();
    }
    fn index(&mut self, name: [u8; 32]) -> Option<u16> {
        if let Some(i) = self.map.get(&name) {
            return Some(*i);
        }
        if self.names.len() >= PV::textures_N {
            return None;
        }
        let i = self.names.len() as u16;
        self.names.push(name);
        self.map.insert(name, i);
        Some(i)
    }
    fn truncate(&mut self, n: usize) {
        while self.names.len() > n {
            let nm = self.names.pop().unwrap();
            self.map.remove(&nm);
        }
    }
}

/// How many rows each geometry table holds so far.
#[derive(Clone, Copy, Default)]
struct Geo {
    v: usize,
    f: usize,
    i: usize,
}

/// A frame of a GAF animation file the debris faces may name, found by the address of the frame (docs/view.md, "Explosions and debris").
#[derive(Clone)]
pub(super) struct PicMap {
    key: Vec<u32>,
    map: HashMap<u32, (u32, u16)>,
}

impl PicMap {
    pub(super) fn empty() -> PicMap {
        PicMap { key: Vec::new(), map: HashMap::new() }
    }
    fn build(&mut self, rd: &Rd, bases: &[u32]) {
        if self.key == bases {
            return;
        }
        self.key = bases.to_vec();
        self.map.clear();
        for &base in bases {
            if base == 0 {
                continue;
            }
            let count = (rd.r32(base + 4) & 0xffff) as i16;
            for e in 0..count.max(0) as u32 {
                let entry = rd.r32(base + 12 + 4 * e);
                if entry == 0 {
                    continue;
                }
                let frames = rd.r16(entry) as u32;
                for k in 0..frames.min(4096) {
                    let pic = rd.r32(entry + 40 + 8 * k);
                    if pic != 0 {
                        self.map.entry(pic).or_insert((entry, k as u16));
                    }
                }
            }
        }
    }
}

fn units_base(rd: &Rd, g: u32) -> u32 {
    blk(rd.r32(g + G::Game::units))
}

fn pool_count(rd: &Rd, g: u32) -> u32 {
    rd.r16(g + G::Game::poolCount) as u32
}

/// The id plus one of the unit a `Ref<Unit>` names, 0 for none.
fn unit_id_plus_one(rd: &Rd, off: u32) -> u16 {
    let u = blk(off);
    if u == 0 {
        0
    } else {
        rd.r16(u + G::Unit::id).wrapping_add(1)
    }
}

/// The sight byte of each cell of the grid, into `out`: 0 for a cell the viewer has not seen, 1 for a seen one, 2 for one in the
/// viewer's sight, and with `eye` the bit of a cell in the controller's sight. `vis` holds a 16-bit mask a cell, whose bit `bit` is the
/// viewer's, `vexp` and `cexp` a byte a cell; a cell past the end of one reads 0.
fn fill_sight(out: &mut [u8], vis: &[u8], vexp: &[u8], cexp: &[u8], eye: bool, bit: u32) {
    let n = out.len();
    if vis.len() >= 2 * n && vexp.len() >= n {
        // every cell is inside: no test of an index in the loop, which the compiler then turns into vector code
        for ((o, m), e) in out.iter_mut().zip(vis.chunks_exact(2)).zip(vexp) {
            let seen = (u16::from_le_bytes([m[0], m[1]]) >> bit) as u8 & 1;
            *o = seen + (seen & (*e != 0) as u8);
        }
    } else {
        for (k, o) in out.iter_mut().enumerate() {
            let seen = vis.get(2 * k + (bit as usize >> 3)).map_or(false, |b| (b >> (bit & 7)) & 1 != 0);
            *o = if !seen { 0 } else { 1 + (vexp.get(k).copied().unwrap_or(0) != 0) as u8 };
        }
    }
    if eye {
        for (o, c) in out.iter_mut().zip(cexp) {
            if *c != 0 {
                *o |= lay::C::VIEW_SIGHT_CONTROLLER_EYE as u8;
            }
        }
    }
}

/// One pass over the occupancy grid (13 bytes a cell): the unit and the flag of each cell into `out`, two bytes a cell, and the numbers
/// of the cells whose feature is below `limit` (at most 0xfffb) into `at`, in order. Most of a frame's fill is this pass, over a few
/// megabytes on a large map, so where the processor is known to have it eight cells are read at a time.
fn scan_cells(cells: &[u8], out: &mut [u8], limit: u16, at: &mut Vec<u32>) {
    #[cfg(target_arch = "x86_64")]
    let done = scan_cells_by_eight(cells, out, limit, at);
    #[cfg(not(target_arch = "x86_64"))]
    let done = 0;
    let (cells, out) = (cells[13 * done..].chunks_exact(13), out[2 * done..].chunks_exact_mut(2));
    for (i, (c, o)) in cells.zip(out).enumerate() {
        let unit = u16::from_le_bytes([c[0], c[1]]) & 0x7fff;
        let flag = if c[12] & 2 != 0 { lay::C::VIEW_CELL_FLAG as u16 } else { 0 };
        o.copy_from_slice(&(unit | flag).to_le_bytes());
        if u16::from_le_bytes([c[8], c[9]]) < limit {
            at.push((done + i) as u32);
        }
    }
}

/// `scan_cells` for as many cells as whole groups of eight hold, with the vector instructions every x86-64 processor has. Returns how many.
#[cfg(target_arch = "x86_64")]
fn scan_cells_by_eight(cells: &[u8], out: &mut [u8], limit: u16, at: &mut Vec<u32>) -> usize {
    use std::arch::x86_64::*;
    const { assert!(lay::C::VIEW_CELL_FLAG == 1 << 15) };
    // SAFETY: SSE2 is part of x86-64, and each load and store is of a 16-byte array that a checked slice gave
    unsafe {
        let load = |b: &[u8; 107], k: usize| {
            let a: &[u8; 16] = b[13 * k..].first_chunk().unwrap();
            _mm_loadu_si128(a.as_ptr().cast())
        };
        // the first two, four and eight of the eight cells' 16-bit words, side by side
        let pairs = |f: unsafe fn(__m128i, __m128i) -> __m128i, x: &[__m128i; 8]| [f(x[0], x[1]), f(x[2], x[3]), f(x[4], x[5]), f(x[6], x[7])];
        let limit = _mm_set1_epi16(limit as i16);
        let mut i = 0;
        // the last load of a group ends 3 bytes past it
        while let (Some(b), Some(o)) = (cells.get(13 * i..).and_then(|c| c.first_chunk::<107>()), out.get_mut(2 * i..).and_then(|o| o.first_chunk_mut::<16>())) {
            let x: [__m128i; 8] = std::array::from_fn(|k| load(b, k));
            let low = pairs(_mm_unpacklo_epi16, &x);
            let high = pairs(_mm_unpackhi_epi16, &x);
            // word 0 of each cell (the unit), word 4 (the feature) and word 6 (its low byte is byte 12, the flags)
            let unit = _mm_unpacklo_epi64(_mm_unpacklo_epi32(low[0], low[1]), _mm_unpacklo_epi32(low[2], low[3]));
            let feature = _mm_unpacklo_epi64(_mm_unpacklo_epi32(high[0], high[1]), _mm_unpacklo_epi32(high[2], high[3]));
            let flags = _mm_unpacklo_epi64(_mm_unpackhi_epi32(high[0], high[1]), _mm_unpackhi_epi32(high[2], high[3]));
            let v = _mm_or_si128(_mm_and_si128(unit, _mm_set1_epi16(0x7fff)), _mm_slli_epi16::<15>(_mm_srli_epi16::<1>(flags)));
            _mm_storeu_si128(o.as_mut_ptr().cast(), v);
            // limit - feature, 0 when it would be below 0: 0 for a cell with no feature
            let none = _mm_cmpeq_epi16(_mm_subs_epu16(limit, feature), _mm_setzero_si128());
            let mut has = !(_mm_movemask_epi8(none) as u32) & 0x5555;
            while has != 0 {
                at.push(i as u32 + has.trailing_zeros() / 2);
                has &= has - 1;
            }
            i += 8;
        }
        i
    }
}

impl ViewCtl {
    /// Fills the whole `PlayerView` of the view region from the state. See the module's header.
    pub(super) fn fill_region(&mut self, mem: crate::play::mem::Mem, env: &Env) {
        let all = mem.all_mut();
        if all.len() < VIEW_BASE as usize {
            return;
        }
        let (lo, above) = all.split_at_mut(VIEW_BASE as usize);
        // the view and the presentation memory are written; the load data's second region above them is only read
        let (hi, more) = above.split_at_mut(above.len().min((LOAD_MORE_BASE - VIEW_BASE) as usize));
        let g = env.game;
        // above the stock unit limit the view's larger tables are at the end of the second region
        let limit = Rd { b: &*lo, more: &*more }.r16(g + G::Game::maxUnits) as u32;
        let tab = Tables::of_limit(limit);
        let far_at = tables::far_base(limit) - VIEW_BASE;
        let (more, far) = more.split_at_mut(more.len().min((tables::far_base(limit) - LOAD_MORE_BASE) as usize));
        let rd = Rd { b: lo, more };
        let mut w = Wr { b: hi, far, far_at: far_at as usize };
        let mut truncated: u16 = 0;

        let viewer = rd.r8(g + G::Game::playerIndex);
        let controller = rd.r8(g + G::Game::localPlayer);
        let pl_addr = |i: u32| g + G::Game::players + G::Player::SIZE * i.min(10);
        let vp = pl_addr(viewer as u32);
        let cp = pl_addr(controller as u32);
        let map_flags = rd.r16(g + G::Game::mapFlags);
        let los_on = map_flags & 2 != 0;
        let map_w = rd.r32(g + G::Game::width);
        let map_h = rd.r32(g + G::Game::height);

        // ---- the header, the tail header and the trailer start from zero
        w.zero(0, PV::players);
        w.zero(PV::baseWidth, PV::unitsMore - PV::baseWidth);
        for (i, v) in tab.record().into_iter().enumerate() {
            w.w32(tables::RECORD + 4 * i, v);
        }
        w.zero(PV::chatNames, PV::SIZE - PV::chatNames);
        w.zero(PV::players, PV::players_N * lay::ViewPlayer::SIZE);

        w.w16(PV::versionMajor, lay::C::VIEW_VERSION_MAJOR as u16);
        w.w16(PV::versionMinor, lay::C::VIEW_VERSION_MINOR as u16);
        w.w32(PV::tick, rd.r32(g + G::Game::ticks));
        w.w8(PV::viewer, viewer);
        w.w8(PV::controller, controller);
        let net = blk(rd.r32(g + G::Game::net));
        let game_type = if net == 0 { 2 } else { rd.r32(net + G::Mission::type_) };
        w.w8(PV::gameType, game_type as u8);
        w.w8(PV::commanderDeath, rd.r32(g + G::Game::commanderDeath) as u8);
        w.w16(PV::sightOptions, map_flags & 7);
        w.w16(PV::endFlags, rd.r16(g + G::Game::endGameFlags) & (0x4 | 0x20 | 0x40));
        w.w16(PV::maxUnits, rd.r16(g + G::Game::maxUnitsSetting));
        w.w32(PV::mapWidth, map_w);
        w.w32(PV::mapHeight, map_h);
        let gw = rd.r32(vp + G::Player::exploredWidth);
        let gh = rd.r32(vp + G::Player::exploredHeight);
        w.w32(PV::gridWidth, gw);
        w.w32(PV::gridHeight, gh);
        w.w32(PV::seaLevel, rd.r8(g + G::Game::seaLevel) as u32);
        w.w32(PV::windX, rd.r32(g + G::Game::windX));
        w.w32(PV::windZ, rd.r32(g + G::Game::windZ));
        w.w32(PV::gravity, rd.r32(g + G::Game::gravity));

        // ---- the players
        for i in 0..10u32 {
            let p = pl_addr(i);
            let o = PV::players + i as usize * lay::ViewPlayer::SIZE;
            let info = {
                let a = blk(rd.r32(p + G::Player::info));
                if a != 0 {
                    a
                } else {
                    blk(rd.r32(g + G::Game::infos + 4 * i))
                }
            };
            use lay::ViewPlayer as VP;
            w.w8(o + VP::active, (rd.r32(p + G::Player::active) != 0) as u8);
            w.w8(o + VP::type_, rd.r8(p + G::Player::type_));
            w.w8(o + VP::side, rd.r8(info + G::PlayerInfo::side));
            w.w8(o + VP::color, rd.r8(info + G::PlayerInfo::color));
            w.w8(o + VP::allied, (rd.r8(vp + G::Player::allied + i) != 0) as u8);
            w.w8(o + VP::watching, (rd.r8(info + G::PlayerInfo::flags_9b) >> 7) & 1);
            w.w8(o + VP::rank, rd.r8(p + G::Player::rank));
            if controller != viewer {
                w.w8(o + VP::controllerAllied, (rd.r8(cp + G::Player::allied + i) != 0) as u8);
            }
            w.w16(o + VP::kills, rd.r16(p + G::Player::kills));
            w.w16(o + VP::losses, rd.r16(p + G::Player::losses));
            w.w16(o + VP::commanderKills, rd.r16(p + G::Player::commanderKills));
            w.w16(o + VP::commanderLosses, rd.r16(p + G::Player::commanderLosses));
            w.w32(o + VP::unitsCreated, rd.r32(p + G::Player::unitsCreated));
            w.w16(o + VP::unitCount, rd.r16(p + G::Player::unitCount));
            let (first, last) = (rd.r16(p + G::Player::firstIndex), rd.r16(p + G::Player::lastIndex));
            if (first != 0 || last != 0) && last >= first {
                w.w16(o + VP::firstUnit, first);
                w.w32(o + VP::unitSlots, last as u32 - first as u32 + 1);
            }
            if i == viewer as u32 || i == controller as u32 {
                w.w32(o + VP::metal, rd.r32(p + G::Player::metal));
                w.w32(o + VP::energy, rd.r32(p + G::Player::energy));
            }
            w.w32(o + VP::metalCapacity, rd.r32(p + G::Player::metalCapacity));
            w.w32(o + VP::energyCapacity, rd.r32(p + G::Player::energyCapacity));
            if i == viewer as u32 {
                w.w32(o + VP::metalIncome, rd.r32(p + G::Player::metalIncome));
                w.w32(o + VP::metalUsage, rd.r32(p + G::Player::metalUsage));
                w.w32(o + VP::energyIncome, rd.r32(p + G::Player::energyIncome));
                w.w32(o + VP::energyUsage, rd.r32(p + G::Player::energyUsage));
                w.w32(o + VP::shareMetal, rd.r32(p + G::Player::shareMetal));
                w.w32(o + VP::shareEnergy, rd.r32(p + G::Player::shareEnergy));
                w.w32(o + VP::displayTimer, rd.r32(p + G::Player::displayTimer));
            }
            w.w64(o + VP::totalMetalProduced, rd.r64(p + G::Player::totalMetalProduced));
            w.w64(o + VP::totalEnergyProduced, rd.r64(p + G::Player::totalEnergyProduced));
            w.w64(o + VP::metalWasted, rd.r64(p + G::Player::metalWasted));
            w.w64(o + VP::energyWasted, rd.r64(p + G::Player::energyWasted));
            // the names
            let nm = rd.field_str(p + G::Player::name, 30);
            w.put(PV::playerNames + i as usize * lay::ViewPlayerName::SIZE, &nm);
            // an open slot below the count (active, type 0) shows its name as chat name (stored view of view-acid-plants: `Player 1 First`)
            let fnm = if rd.r8(p + G::Player::type_) == 0 && rd.r32(p + G::Player::active) != 0 { rd.field_str(p + G::Player::name, 30) } else { rd.field_str(p + G::Player::fullName, 30) };
            w.put(PV::chatNames + i as usize * lay::ViewPlayerName::SIZE, &fnm);
        }

        // ---- the sight grid
        let n_grid = ((gw as u64 * gh as u64).min(PV::sight_N as u64)) as usize;
        if (gw as u64 * gh as u64) > PV::sight_N as u64 {
            truncated |= TR_SIGHT as u16;
        }
        {
            let vis = blk(rd.r32(g + G::Game::visibilityMask));
            let vexp = blk(rd.r32(vp + G::Player::explored));
            let cexp = if controller != viewer { blk(rd.r32(cp + G::Player::explored)) } else { 0 };
            let csize = (rd.r32(cp + G::Player::exploredWidth) as u64 * rd.r32(cp + G::Player::exploredHeight) as u64) as usize;
            let vis_s = rd.slice(vis, 2 * n_grid);
            let vexp_s = rd.slice(vexp, n_grid);
            let cexp_s = if cexp != 0 { rd.slice(cexp, csize.min(n_grid)) } else { &[] };
            let eye = controller != viewer;
            let bit = (viewer & 15) as u32;
            if let Some(out) = w.b.get_mut(PV::sight..PV::sight + n_grid) {
                fill_sight(out, vis_s, vexp_s, cexp_s, eye, bit);
            }
        }
        let sight = Sight { gw: gw as i32, gh: gh as i32, n: n_grid, los_on };

        // ---- the units, their pieces, orders and more fields
        let ub = units_base(&rd, g);
        let pool = pool_count(&rd, g);
        let defs = blk(rd.r32(g + G::Game::defs));
        let sea = rd.r8(g + G::Game::seaLevel) as i32;
        let viewer_allied = |owner: u8| owner < 11 && rd.r8(vp + G::Player::allied + owner as u32) != 0;
        let mut n_units = 0usize;
        let mut n_pieces = 0usize;
        let mut n_orders = 0usize;
        let mut pieces_full = false;
        let mut orders_full = false;
        for slot in 0..pool {
            let u = ub + slot * UNIT;
            let def_index = rd.r16(u + G::Unit::unitDefIndex);
            if def_index == 0 {
                continue;
            }
            if n_units >= tab.units_n {
                break;
            }
            let owner = rd.r8(u + G::Unit::playerIndex);
            let mine = owner == viewer;
            let ctl = owner == controller;
            let flags = rd.r32(u + G::Unit::flags);
            let (px, py, pz) = (rd.i32(u + G::Unit::pos), rd.i32(u + G::Unit::pos + 4), rd.i32(u + G::Unit::pos + 8));
            let act = rd.r8(u + G::Unit::activateFlags);

            let mut visible = mine || ctl;
            let mut passes3 = false;
            if !mine {
                // the third rule (a unit not the viewer's): not cloaked, not under water without sonar, one corner in sight
                passes3 = act & 4 == 0 && {
                    let d = if defs != 0 { defs + G::UnitDef::SIZE * def_index as u32 } else { blk(rd.r32(u + G::Unit::def)) };
                    let (min_x, min_z, max_y) = (rd.i32(d + G::UnitDef::modelMinX), rd.i32(d + G::UnitDef::modelMinZ), rd.i32(d + G::UnitDef::modelMaxY));
                    let (sx, sy, sz) = (rd.i32(d + G::UnitDef::modelSizeX), rd.i32(d + G::UnitDef::modelSizeY), rd.i32(d + G::UnitDef::modelSizeZ));
                    let lo_x = px.wrapping_add(min_x);
                    let lo_z = pz.wrapping_add(min_z);
                    let hi_y = py.wrapping_add(max_y);
                    let under = flags & 0x200 == 0 && (hi_y as i64) < (sea as i64) << 16;
                    !under
                        && (sight.in_sight_fixed(&w, lo_x, hi_y, lo_z)
                            || sight.in_sight_fixed(&w, lo_x.wrapping_add(sx), hi_y, lo_z)
                            || sight.in_sight_fixed(&w, lo_x.wrapping_add(sx), hi_y.wrapping_sub(sy), lo_z.wrapping_add(sz))
                            || sight.in_sight_fixed(&w, lo_x, hi_y.wrapping_sub(sy), lo_z.wrapping_add(sz)))
                };
                visible |= passes3;
            }
            if !visible {
                continue;
            }
            let unseen = ctl && !mine && !passes3;
            let vo = tab.units + n_units * lay::ViewUnit::SIZE;
            let mo = tab.units_more + n_units * lay::ViewUnitMore::SIZE;
            w.zero(vo, lay::ViewUnit::SIZE);
            w.zero(mo, lay::ViewUnitMore::SIZE);
            use lay::ViewUnit as VU;
            let owned = mine || ctl;
            let build_left = rd.rf32_bits(u + G::Unit::buildLeft);
            let carrier_off = rd.r32(u + G::Unit::carrier);
            let carrier = blk(carrier_off);
            let mut relation = 0u8;
            if mine {
                relation |= REL_OWN as u8;
            }
            if viewer_allied(owner) {
                relation |= REL_ALLIED as u8;
            }
            if ctl {
                relation |= REL_CONTROLLED as u8;
            }
            if flags & 0x20 != 0
                && f32::from_bits(build_left) == 0.0
                && rd.r32(u + G::Unit::postTransferHoldoff) == 0
                && (carrier == 0 || rd.r32(carrier + G::Unit::flags) & 0x4000_0000 != 0)
            {
                relation |= REL_SELECTABLE as u8;
            }
            if unseen {
                relation |= REL_UNSEEN as u8;
            }
            w.w16(vo + VU::id, rd.r16(u + G::Unit::id));
            w.w16(vo + VU::unitDefIndex, def_index);
            w.w8(vo + VU::owner, owner);
            w.w8(vo + VU::relation, relation);
            if owned {
                w.w8(vo + VU::group, rd.r32(u + G::Unit::group) as u8);
            }
            w.w8(vo + VU::ground, (flags & 3 == 1) as u8);
            let vflags = if owned { flags & !(0x10 | 0xc0 | 0x03c0_0000) } else { flags & (3 | 0x200 | 0x1000_0000) };
            w.w32(vo + VU::flags, vflags);
            w.w8(vo + VU::activateFlags, act);
            w.w8(vo + VU::recentlyDamaged, rd.r8(u + G::Unit::recentlyDamagedTimer));
            // the first order
            let first = blk(rd.r32(u + G::Unit::list));
            let first_flags = if first != 0 { rd.r32(first + G::Order::flags_42) } else { 0 };
            w.w8(vo + VU::orderKind, if first != 0 { rd.r8(first + G::Order::kind) } else { 0 });
            if owned {
                // weaponBuild: the first order of the two lists whose flags have 0x80000
                let mut wb = 0u8;
                'lists: for list in [G::Unit::list, G::Unit::list2] {
                    let mut o = blk(rd.r32(u + list));
                    let mut n = 0;
                    while o != 0 && n < MAX_ORDERS_PER_LIST {
                        if rd.r32(o + G::Order::flags_42) & 0x80000 != 0 {
                            let slot_k = rd.i32(o + G::Order::ticks);
                            if (0..=2).contains(&slot_k) {
                                let wd = blk(rd.r32(u + G::Unit::weapon + 28 * slot_k as u32));
                                let reload = if wd != 0 { rd.r16(wd + G::WeaponDef::reloadTime) as i64 } else { 0 };
                                let progress = rd.i32(o + G::Order::progress) as i64;
                                if wd != 0 && reload != 0 && progress > 0 {
                                    wb = (progress * 100 / reload).clamp(0, 255) as u8;
                                }
                            }
                            break 'lists;
                        }
                        o = blk(rd.r32(o + G::Order::next));
                        n += 1;
                    }
                }
                w.w8(vo + VU::weaponBuild, wb);
                w.w8(vo + VU::moveOrder, ((flags >> 18) & 3) as u8);
                w.w8(vo + VU::fireOrder, ((flags >> 20) & 3) as u8);
                w.w8(vo + VU::cloakOrder, ((flags >> 11) & 1) as u8);
                if first != 0 && first_flags & 0x8 != 0 {
                    w.w16(vo + VU::orderTarget, unit_id_plus_one(&rd, rd.r32(first + G::Order::target)));
                }
                w.w8(vo + VU::stockpile, rd.r8(u + G::Unit::field_1e));
            }
            w.w8(vo + VU::immobile, ((flags >> 29) & 1) as u8);
            w.w32(vo + VU::x, px as u32);
            w.w32(vo + VU::y, py as u32);
            w.w32(vo + VU::z, pz as u32);
            w.w16(vo + VU::heading, rd.r16(u + G::Unit::heading));
            w.w16(vo + VU::pitch, rd.r16(u + G::Unit::pitch));
            w.w16(vo + VU::health, rd.r16(u + G::Unit::health));
            w.w16(vo + VU::killCount, rd.r16(u + G::Unit::killCount));
            w.w32(vo + VU::buildLeft, build_left);
            if carrier != 0 {
                w.w16(vo + VU::carrier, rd.r16(carrier + G::Unit::id).wrapping_add(1));
            }
            // the resources: the unit's account of the last settlement (economy's region, 48 bytes a unit slot)
            if env.econ_region != 0 {
                let acc = env.econ_region + 48 * slot;
                w.w32(vo + VU::energyMake, rd.r32(acc + 16));
                w.w32(vo + VU::energyUse, rd.r32(acc + 20));
                w.w32(vo + VU::metalMake, rd.r32(acc + 40));
                w.w32(vo + VU::metalUse, rd.r32(acc + 44));
            }
            // moved: the unit's motion moved it in the tick that has just ended (its `lastMoveTick` is the tick counter); 0 for a unit with
            // no motion (a structure) and for a carried unit, whose position the carrier sets. (Checked against the recorded views: between two
            // frames of one tick, the flag is set exactly when the unit's position changed, but for the carried and the blocked.)
            let motion = blk(rd.r32(u + G::Unit::motion));
            let moved = motion != 0 && rd.r32(motion + G::UnitMotion::lastMoveTick) == rd.r32(g + G::Game::ticks);
            w.w8(vo + VU::moved, moved as u8);
            w.w16(vo + VU::bank, rd.r16(u + G::Unit::bank));

            // the pieces
            if !unseen && !pieces_full {
                let s = blk(rd.r32(u + G::Unit::script));
                let mut count = 0u32;
                let mut object_state = 0u32;
                if s != 0 {
                    let table = rd.r32(s + 8);
                    let pieces = rd.r32(s + 0x14);
                    object_state = blk(rd.r32(s + 0x540));
                    if table != 0 {
                        count = rd.r32(table + 8);
                    }
                    if count > MAX_PIECES_PER_UNIT || pieces == 0 || object_state == 0 {
                        count = 0;
                    }
                }
                if count > 0 {
                    if n_pieces + count as usize > tab.pieces_n {
                        pieces_full = true;
                        truncated |= TR_PIECES as u16;
                    } else {
                        w.w32(vo + VU::firstPiece, n_pieces as u32);
                        w.w32(vo + VU::pieceCount, count);
                        for q in 0..count {
                            let pc = object_state + 0x22 + q * 54;
                            let po = tab.pieces + (n_pieces + q as usize) * lay::ViewPiece::SIZE;
                            use lay::ViewPiece as VPc;
                            w.zero(po, lay::ViewPiece::SIZE);
                            w.w32(po + VPc::x, rd.r32(pc + 4));
                            w.w32(po + VPc::y, rd.r32(pc + 8));
                            w.w32(po + VPc::z, rd.r32(pc + 12));
                            w.w16(po + VPc::rotX, rd.r16(pc + 16));
                            w.w16(po + VPc::rotY, rd.r16(pc + 18));
                            w.w16(po + VPc::rotZ, rd.r16(pc + 20));
                            let pf = rd.r16(pc + 40);
                            w.w8(po + VPc::shown, (pf & 1) as u8);
                            w.w8(po + VPc::cacheFlags, (pf & 6) as u8);
                        }
                        n_pieces += count as usize;
                    }
                }
            }

            // the orders of the controller's units (both lists)
            if ctl {
                if !orders_full {
                    let start = n_orders;
                    let mut ok = true;
                    let mut counts = [0u32; 2];
                    'walk: for (li, list) in [G::Unit::list, G::Unit::list2].into_iter().enumerate() {
                        let mut o = blk(rd.r32(u + list));
                        let mut n = 0u32;
                        while o != 0 && n < MAX_ORDERS_PER_LIST {
                            if n_orders >= tab.orders_n {
                                ok = false;
                                break 'walk;
                            }
                            let of = rd.r32(o + G::Order::flags_42) & !0x20_0000;
                            let kind = rd.r8(o + G::Order::kind);
                            let oo = tab.orders + n_orders * lay::ViewOrder::SIZE;
                            use lay::ViewOrder as VO;
                            w.zero(oo, lay::ViewOrder::SIZE);
                            w.w8(oo + VO::kind, kind);
                            if of & 0x100 != 0 || kind == 25 || kind == 54 {
                                w.w16(oo + VO::buildDefIndex, rd.r32(o + G::Order::ticks) as u16);
                            }
                            w.w16(oo + VO::target, unit_id_plus_one(&rd, rd.r32(o + G::Order::target)));
                            w.w16(oo + VO::count, rd.r32(o + G::Order::count) as u16);
                            w.w32(oo + VO::created, rd.r32(o + G::Order::created));
                            w.w32(oo + VO::x, rd.r32(o + G::Order::pos));
                            w.w32(oo + VO::y, rd.r32(o + G::Order::pos + 4));
                            w.w32(oo + VO::z, rd.r32(o + G::Order::pos + 8));
                            w.w32(tab.order_flags + n_orders * 4, of);
                            n_orders += 1;
                            n += 1;
                            o = blk(rd.r32(o + G::Order::next));
                        }
                        counts[li] = n;
                    }
                    if !ok {
                        n_orders = start;
                        orders_full = true;
                        truncated |= TR_ORDERS as u16;
                    } else {
                        if counts[0] > 0 {
                            w.w32(vo + VU::firstOrder, start as u32);
                            w.w32(vo + VU::orderCount, counts[0]);
                        }
                        if counts[1] > 0 {
                            w.w32(mo + lay::ViewUnitMore::firstOrder2, start as u32 + counts[0]);
                            w.w32(mo + lay::ViewUnitMore::orderCount2, counts[1]);
                        }
                    }
                }
            }

            // unitsMore
            for k in 0..3u32 {
                let wo = mo + lay::ViewUnitMore::weapons + k as usize * lay::ViewWeaponSlot::SIZE;
                use lay::ViewWeaponSlot as VW;
                w.w32(wo + VW::reload, rd.r16(u + 24 + 28 * k) as u32);
                w.w8(wo + VW::flags, rd.r8(u + G::Unit::f_1f + 28 * k));
                if owned {
                    w.w8(wo + VW::stockpile, rd.r8(u + G::Unit::field_1e + 28 * k));
                }
            }
            w.w16(mo + lay::ViewUnitMore::nextCargo, unit_id_plus_one(&rd, rd.r32(u + G::Unit::cargoNext)));
            n_units += 1;
        }
        w.w32(PV::unitCount, n_units as u32);
        w.w32(PV::pieceCount, n_pieces as u32);
        w.w32(PV::orderCount, n_orders as u32);

        // ---- the blips
        {
            let enabled = map_flags & 3 == 0 || rd.r8(g + G::Game::matchFlags) & 2 != 0;
            let mut n = 0usize;
            for slot in 0..pool {
                let u = ub + slot * UNIT;
                if rd.r16(u + G::Unit::unitDefIndex) == 0 {
                    continue;
                }
                let flags = rd.r32(u + G::Unit::flags);
                let owner = rd.r8(u + G::Unit::playerIndex);
                if !(enabled || flags & 0x300 != 0 || owner == viewer) {
                    continue;
                }
                if n >= tab.units_n {
                    break;
                }
                let bo = tab.blips + n * lay::ViewBlip::SIZE;
                use lay::ViewBlip as VB;
                w.zero(bo, lay::ViewBlip::SIZE);
                w.w16(bo + VB::id, rd.r16(u + G::Unit::id));
                w.w8(bo + VB::owner, owner);
                let mut bf = 0u8;
                if flags & 0x100 != 0 {
                    bf |= BLIP_RADAR as u8;
                }
                if flags & 0x200 != 0 {
                    bf |= BLIP_SONAR as u8;
                }
                if owner == viewer {
                    bf |= BLIP_OWN as u8;
                }
                if rd.r8(u + G::Unit::recentlyDamagedTimer) != 0 {
                    bf |= BLIP_DAMAGED as u8;
                }
                w.w8(bo + VB::flags, bf);
                w.w32(bo + VB::x, rd.r32(u + G::Unit::pos));
                w.w32(bo + VB::y, rd.r32(u + G::Unit::pos + 4));
                w.w32(bo + VB::z, rd.r32(u + G::Unit::pos + 8));
                n += 1;
            }
            w.w32(PV::blipCount, n as u32);
        }

        // ---- the features, and the cells of the occupancy grid
        let cells = blk(rd.r32(g + G::Game::cells));
        let n_cells_all = (map_w as u64 * map_h as u64) as u64;
        let n_cells = if cells == 0 { 0 } else { n_cells_all.min(PV::cells_N as u64) as usize };
        if cells != 0 && n_cells_all > PV::cells_N as u64 {
            truncated |= TR_CELLS as u16;
        }
        {
            let feat_defs = blk(rd.r32(g + G::Game::features));
            let feat_count = rd.r32(g + G::Game::featureCount);
            let spots = blk(rd.r32(g + G::Game::spots));
            let cell_bytes = rd.slice(cells, n_cells * G::Cell::SIZE as usize);
            let mut nf = 0usize;
            // the cells: the unit and the flag, and which of them hold a feature
            let mut at = std::mem::take(&mut self.feature_cells);
            at.clear();
            if let Some(out) = w.b.get_mut(PV::cells..PV::cells + 2 * n_cells) {
                scan_cells(&cell_bytes[..n_cells * 13], out, feat_count.min(0xfffb) as u16, &mut at);
            }
            if map_w > 0 && cell_bytes.len() == n_cells * 13 {
                for &i in &at {
                    let i = i as usize;
                    let c = &cell_bytes[i * 13..i * 13 + 13];
                    let feature = u16::from_le_bytes([c[8], c[9]]) as u32;
                    if nf >= PV::features_N {
                        truncated |= TR_FEATURES as u16;
                        break;
                    }
                    let (cx, cz) = ((i as u32 % map_w) as u16, (i as u32 / map_w) as u16);
                    let d = feat_defs + feature * G::Feature::SIZE;
                    let fo = PV::features + nf * lay::ViewFeature::SIZE;
                    use lay::ViewFeature as VF;
                    w.zero(fo, lay::ViewFeature::SIZE);
                    w.w16(fo + VF::cellX, cx);
                    w.w16(fo + VF::cellZ, cz);
                    w.w16(fo + VF::featureIndex, feature as u16);
                    let cflags = c[12];
                    let height = c[4] as i32;
                    let nodraw = rd.r8(d + G::Feature::flagsHigh) & 8 != 0;
                    let cell_owner = (cflags >> 3) & 15;
                    let mut drawn = true;
                    if nodraw && cell_owner != viewer {
                        let (fx, fz) = (rd.i16(d + G::Feature::footprintX) as i32, rd.i16(d + G::Feature::footprintZ) as i32);
                        let a = sight.in_sight(&w, (16 * cx as i32) as i16, height as i16, (16 * cz as i32) as i16);
                        let b = sight.in_sight(&w, (16 * (cx as i32 + fx)) as i16, height as i16, (16 * (cz as i32 + fz)) as i16);
                        drawn = a || b;
                    }
                    w.w8(fo + VF::drawn, drawn as u8);
                    if drawn && cflags & 1 != 0 {
                        let sp = u16::from_le_bytes([c[10], c[11]]) as u32;
                        if sp < 0x800 && spots != 0 {
                            let s = spots + sp * G::FeatureSpot::SIZE;
                            let sprite = rd.r16(d + G::Feature::flags16) & 1 != 0;
                            if sprite {
                                w.w16(fo + VF::frame, rd.r16(s + G::FeatureSpot::anim));
                                w.w16(fo + VF::shadowFrame, rd.r16(s + G::FeatureSpot::shadow));
                                let sf = rd.r8(s + G::FeatureSpot::spotFlags);
                                let kind = if sf & 1 != 0 {
                                    SPOT_BURN
                                } else if sf & 2 != 0 {
                                    SPOT_RECLAMATE
                                } else {
                                    SPOT_DIE
                                };
                                w.w16(fo + VF::spot, (sp as u16 & 0x7ff) | 0x800 | ((kind as u16) << 12));
                            } else {
                                w.w8(fo + VF::model, 1);
                                w.w32(fo + VF::x, rd.r32(s + G::FeatureSpot::pos));
                                w.w32(fo + VF::y, rd.r32(s + G::FeatureSpot::pos + 4));
                                w.w32(fo + VF::z, rd.r32(s + G::FeatureSpot::pos + 8));
                                let rot = s + G::FeatureSpot::rot;
                                w.w16(fo + VF::rotX, rd.r16(rot + 4));
                                w.w16(fo + VF::rotY, rd.r16(rot + 2));
                                w.w16(fo + VF::rotZ, rd.r16(rot));
                                w.w16(fo + VF::spot, (sp as u16 & 0x7ff) | 0x800);
                            }
                        }
                    }
                    nf += 1;
                }
            }
            self.feature_cells = at;
            w.w32(PV::featureCount, nf as u32);
        }
        w.w32(PV::cellCount, n_cells as u32);

        // ---- the projectiles
        {
            let count = rd.r32(g + G::Game::projectileCount);
            let pb = blk(rd.r32(g + G::Game::projectiles));
            let weapons = g + G::Game::weapons;
            let mut n = 0usize;
            for j in 0..count.min(4096) {
                let p = pb + j * G::Projectile::SIZE;
                if rd.r16(p + G::Projectile::flags) & 2 != 0 || rd.i16(p + G::Projectile::active) != 0 {
                    continue;
                }
                let (x, y, z) = (rd.i32(p + G::Projectile::position), rd.i32(p + G::Projectile::position + 4), rd.i32(p + G::Projectile::position + 8));
                if !sight.in_sight_fixed(&w, x, y, z) {
                    continue;
                }
                if n >= PV::projectiles_N {
                    break;
                }
                use lay::ViewProjectile as VP;
                let po = PV::projectiles + n * lay::ViewProjectile::SIZE;
                w.zero(po, lay::ViewProjectile::SIZE);
                let wd = blk(rd.r32(p + G::Projectile::type_));
                let widx = if wd >= weapons { (wd - weapons) / WEAPON_DEF } else { 0 };
                w.w16(po + VP::weaponIndex, widx as u16);
                w.w8(po + VP::owner, rd.r8(p + G::Projectile::owner));
                let att = blk(rd.r32(p + G::Projectile::attacker));
                w.w8(po + VP::attackerOwner, if att != 0 { rd.r8(att + G::Unit::playerIndex) } else { 10 });
                w.w32(po + VP::x, x as u32);
                w.w32(po + VP::y, y as u32);
                w.w32(po + VP::z, z as u32);
                w.w32(po + VP::startX, rd.r32(p + G::Projectile::start));
                w.w32(po + VP::startY, rd.r32(p + G::Projectile::start + 4));
                w.w32(po + VP::startZ, rd.r32(p + G::Projectile::start + 8));
                let ang = p + G::Projectile::angles;
                w.w16(po + VP::rotX, rd.r16(ang + 4));
                w.w16(po + VP::rotY, rd.r16(ang + 2));
                w.w16(po + VP::rotZ, rd.r16(ang));
                w.w16(po + VP::propellerSpin, rd.r16(p + G::Projectile::propellerSpin));
                w.w32(po + VP::groundY, rd.i16(p + G::Projectile::groundHeightAvg) as i32 as u32);
                w.w32(po + VP::spawnTick, rd.r32(p + G::Projectile::spawnTick));
                w.w32(po + VP::time, rd.r32(p + G::Projectile::time));
                n += 1;
            }
            w.w32(PV::projectileCount, n as u32);
        }

        // ---- debris, exploded pieces and their geometry
        truncated |= self.fill_debris(&rd, &mut w, env);

        // ---- the messages
        {
            let n = self.cur_msgs.len().min(PV::messages_N);
            for (i, m) in self.cur_msgs.iter().take(n).enumerate() {
                w.put(PV::messages + i * lay::ViewMessage::SIZE, m);
            }
            w.w32(PV::messageCount, n as u32);
        }

        // ---- the trailer and the rest of the tail
        w.w16(PV::truncated, truncated);
        w.w32(PV::baseWidth, rd.r32(g + G::Game::baseX));
        w.w32(PV::baseHeight, rd.r32(g + G::Game::baseY));
        w.w32(PV::playWidth, rd.r32(g + G::Game::mapWidth));
        w.w32(PV::playHeight, rd.r32(g + G::Game::mapHeight));
        w.w16(PV::gameSpeed, rd.r16(g + G::Game::gameSpeed));
        w.w16(PV::effectiveGameSpeed, rd.r16(g + G::Game::effectiveGameSpeed));
        let f = self.follow;
        crate::play::present::display::FOLLOW_DIAG.with(|d| *d.borrow_mut() = format!(" F{}/{}/{}/{}/{}", f.shot as u8, f.hold, f.x, f.y, f.z));
        w.w16(PV::followShot, f.shot as u16);
        w.w16(PV::followHold, f.hold);
        w.w32(PV::followX, f.x as u32);
        w.w32(PV::followY, f.y as u32);
        w.w32(PV::followZ, f.z as u32);
    }

    /// The debris, the exploded pieces, their vertices, faces, indices and textures. Returns the `truncated` bits it sets.
    fn fill_debris(&mut self, rd: &Rd, w: &mut Wr, env: &Env) -> u16 {
        let g = env.game;
        let mut truncated = 0u16;
        let n_debris = rd.r32(g + G::Game::count_1491b).min(PV::debris_N as u32) as usize;
        // the exploded pieces that hold a block
        let mut blocks: Vec<(u32, u32)> = Vec::new();
        for s in 0..100u32 {
            let b = blk(rd.r32(env.sim + G::SimGlobals::g_explodedPieces + 4 * s));
            if b != 0 {
                blocks.push((s, b));
            }
        }
        self.tex.clear();
        let mut geo = Geo::default();
        let mut dead = false;
        if n_debris == 0 && blocks.is_empty() {
            w.w32(PV::debrisCount, 0);
            w.w32(PV::explodedPieceCount, 0);
            w.w32(PV::debrisVertexCount, 0);
            w.w32(PV::debrisFaceCount, 0);
            w.w32(PV::debrisIndexCount, 0);
            w.w32(PV::textureCount, 0);
            return 0;
        }
        // the catalogues of the sprites and the shadow animations
        let mut sprites: HashMap<u32, u16> = HashMap::new();
        for k in 0..9u32 {
            let p = rd.r32(g + G::Game::src1 + 4 * k);
            if p != 0 {
                sprites.entry(p).or_insert(k as u16);
            }
        }
        for wi in 0..256u32 {
            let wd = g + G::Game::weapons + wi * WEAPON_DEF;
            let (sp, ex) = (rd.r32(wd + G::WeaponDef::splash), rd.r32(wd + G::WeaponDef::explosionSeq));
            if sp != 0 {
                sprites.entry(sp).or_insert((9 + 2 * wi) as u16);
            }
            if ex != 0 {
                sprites.entry(ex).or_insert((10 + 2 * wi) as u16);
            }
        }
        let shadows = [rd.r32(g + G::Game::lists), rd.r32(g + G::Game::lists + 4), rd.r32(g + G::Game::lists + 8)];
        let mut gafs = self.tex_gafs.clone();
        let logos = rd.r32(g + G::Game::logos);
        if logos != 0 && !gafs.contains(&logos) {
            gafs.push(logos);
        }
        let slots = g + G::Game::slots;
        let colour_of = |owner: u8| -> u16 {
            let info = blk(rd.r32(g + G::Game::players + G::Player::SIZE * (owner as u32).min(10) + G::Player::info));
            rd.r8(info + G::PlayerInfo::color) as u16
        };

        let mut dd = format!(" D{}", n_debris);
        crate::play::present::display::DEBRIS_DIAG.with(|x| *x.borrow_mut() = dd.clone());
        for d in 0..n_debris {
            let e = g + G::Game::debris + d as u32 * G::Debris::SIZE;
            let (r1, _ob) = (rd.r32(e + G::Debris::ref1 + 8), rd.r32(e + G::Debris::obj));
            if r1 != 0 && dd.len() < 190 {
                dd.push_str(&format!(" s{}f{}t{}l{}n{}", sprites.get(&r1).copied().unwrap_or(0xfff), rd.r16(e + G::Debris::ref1), rd.r16(e + G::Debris::ref1 + 2), rd.r8(e + G::Debris::ref1 + 4), rd.r16(r1)));
                crate::play::present::display::DEBRIS_DIAG.with(|x| *x.borrow_mut() = dd.clone());
            }
            let o = PV::debris + d * lay::ViewDebris::SIZE;
            use lay::ViewDebris as VD;
            w.zero(o, lay::ViewDebris::SIZE);
            let r1 = rd.r32(e + G::Debris::ref1 + 8);
            let r2 = rd.r32(e + G::Debris::ref2 + 8);
            w.w16(o + VD::sprite, if r1 == 0 { 0xffff } else { sprites.get(&r1).copied().unwrap_or(0xffff) });
            w.w16(o + VD::frame, rd.r16(e + G::Debris::ref1));
            w.w16(o + VD::shadowSprite, if r2 == 0 { 0xffff } else if let Some(v) = std::env::var_os("CORE_FORCE_SHADOW") { v.to_string_lossy().parse().unwrap_or(0) } else { shadows.iter().position(|s| *s == r2).map_or(0xffff, |p| p as u16) });
            w.w16(o + VD::shadowFrame, rd.r16(e + G::Debris::ref2));
            w.w32(o + VD::x, rd.r32(e + G::Debris::pos));
            w.w32(o + VD::y, rd.r32(e + G::Debris::pos + 4));
            w.w32(o + VD::z, rd.r32(e + G::Debris::pos + 8));
            w.w16(o + VD::rotX, rd.r16(e + G::Debris::angle_x));
            w.w16(o + VD::rotY, rd.r16(e + G::Debris::angle_y));
            w.w16(o + VD::rotZ, rd.r16(e + G::Debris::angle_z));
            // the slot's geometry
            let obj = blk(rd.r32(e + G::Debris::obj));
            if obj < slots || dead {
                continue;
            }
            let rel = obj - slots;
            if rel % G::DebrisPiece::SIZE != 0 || rel / G::DebrisPiece::SIZE >= 300 {
                continue;
            }
            let idx = rel / G::DebrisPiece::SIZE;
            let vcount = (rd.i32(obj + G::DebrisPiece::vertexCount)).clamp(0, 8) as usize;
            if vcount == 0 {
                continue;
            }
            let fcount = (rd.i32(obj + G::DebrisPiece::faceCount)).clamp(0, 6) as u32;
            let start = if rd.i32(obj + G::DebrisPiece::firstFace) != -1 { 1 } else { 0 };
            let verts = g + G::Game::vertices + idx * 96;
            let faces: Vec<u32> = (start..fcount).map(|k| g + G::Game::frames + idx * 6 * 32 + k * 32).collect();
            match self.emit_geometry(rd, w, &mut geo, verts, vcount, &faces, None, &gafs) {
                Some((fv, ff)) => {
                    w.w32(o + VD::firstVertex, fv as u32);
                    w.w32(o + VD::vertexCount, vcount as u32);
                    w.w32(o + VD::firstFace, ff as u32);
                    w.w32(o + VD::faceCount, faces.len() as u32);
                }
                None => {
                    dead = true;
                    truncated |= TR_DEBRIS as u16;
                }
            }
        }
        w.w32(PV::debrisCount, n_debris as u32);

        let ub = units_base(rd, g);
        let pool = pool_count(rd, g);
        for (n, (slot, b)) in blocks.iter().enumerate() {
            let o = PV::explodedPieces + n * lay::ViewExplodedPiece::SIZE;
            use lay::ViewExplodedPiece as VE;
            w.zero(o, lay::ViewExplodedPiece::SIZE);
            let unit = blk(rd.r32(*b + G::ExplodedPiece::unit));
            let mut owner = 0u8;
            if unit >= ub && (unit - ub) % UNIT == 0 && (unit - ub) / UNIT < pool.max(1) && ub != 0 {
                owner = rd.r8(unit + G::Unit::playerIndex);
            }
            w.w8(o + VE::owner, owner);
            let bits = rd.r32(*b + G::ExplodedPiece::bits);
            w.w8(o + VE::trail, ((bits & 2 != 0) as u8) | (((bits & 1 != 0) as u8) << 1));
            w.w16(o + VE::piece, rd.r32(*b + G::ExplodedPiece::index) as u16);
            let rec = blk(rd.r32(*b + G::ExplodedPiece::rec));
            w.w32(o + VE::x, rd.r32(rec + G::PieceRec::pos));
            w.w32(o + VE::y, rd.r32(rec + G::PieceRec::pos + 4));
            w.w32(o + VE::z, rd.r32(rec + G::PieceRec::pos + 8));
            w.w16(o + VE::rotX, rd.r16(rec + G::PieceRec::angle_10));
            w.w16(o + VE::rotY, rd.r16(rec + G::PieceRec::angle_12));
            w.w16(o + VE::rotZ, rd.r16(rec + G::PieceRec::angle_14));
            w.w16(o + VE::unitDefIndex, self.exp_def[*slot as usize].def);
            // the geometry of the model piece the record names
            let desc = rd.r32(rec + G::PieceRec::desc);
            if desc == 0 || dead {
                continue;
            }
            let vcount = rd.i32(desc + G::Object3D::vertexCount);
            if !(1..=65536).contains(&vcount) {
                continue;
            }
            let fcount = rd.i32(desc + G::Object3D::faceCount).clamp(0, 65536) as u32;
            let start = if rd.i32(desc + G::Object3D::firstFace) != -1 { 1 } else { 0 };
            let verts = rd.r32(desc + G::Object3D::verts);
            let fbase = rd.r32(desc + G::Object3D::faces);
            let faces: Vec<u32> = (start..fcount).map(|k| fbase + k * 32).collect();
            match self.emit_geometry(rd, w, &mut geo, verts, vcount as usize, &faces, Some(colour_of(owner)), &gafs) {
                Some((fv, ff)) => {
                    w.w32(o + VE::firstVertex, fv as u32);
                    w.w32(o + VE::vertexCount, vcount as u32);
                    w.w32(o + VE::firstFace, ff as u32);
                    w.w32(o + VE::faceCount, faces.len() as u32);
                }
                None => {
                    dead = true;
                    truncated |= TR_DEBRIS as u16;
                }
            }
        }
        crate::play::present::display::DEBRIS_DIAG.with(|x| {
            let mut t = x.borrow().clone();
            t.push_str(&format!(" E{}", blocks.len()));
            for (slot, b) in blocks.iter().take(2) {
                let ur = rd.r32(*b + G::ExplodedPiece::unit);
                let u = blk(ur);
                t.push_str(&format!(" d{} ur{:x} ub{:x} p{} ud{}", self.exp_def[*slot as usize].def, ur, units_base(rd, g), pool_count(rd, g), rd.r16(u + G::Unit::unitDefIndex)));
            }
            *x.borrow_mut() = t;
        });
        w.w32(PV::explodedPieceCount, blocks.len() as u32);
        w.w32(PV::debrisVertexCount, geo.v as u32);
        w.w32(PV::debrisFaceCount, geo.f as u32);
        w.w32(PV::debrisIndexCount, geo.i as u32);
        w.w32(PV::textureCount, self.tex.names.len() as u32);
        for (i, nm) in self.tex.names.iter().enumerate() {
            w.put(PV::textures + i * lay::ViewTexture::SIZE, nm);
        }
        truncated
    }

    /// Appends one row's vertices (`vcount` 12-byte vertices at `verts`) and faces (the `faces` records) to the tables. Returns the row's
    /// `(firstVertex, firstFace)`, or None, with the tables as they were, when the row does not fit one of the four.
    /// `exploded_colour` is the owner's colour of an exploded piece (None for a debris row).
    #[allow(clippy::too_many_arguments)]
    fn emit_geometry(
        &mut self,
        rd: &Rd,
        w: &mut Wr,
        geo: &mut Geo,
        verts: u32,
        vcount: usize,
        faces: &[u32],
        exploded_colour: Option<u16>,
        gafs: &[u32],
    ) -> Option<(usize, usize)> {
        let save = (*geo, self.tex.names.len());
        let fail = |this: &mut ViewCtl, geo: &mut Geo| -> Option<(usize, usize)> {
            *geo = save.0;
            this.tex.truncate(save.1);
            None
        };
        if geo.v + vcount > PV::debrisVertices_N || geo.f + faces.len() > PV::debrisFaces_N {
            return fail(self, geo);
        }
        let (first_v, first_f) = (geo.v, geo.f);
        for k in 0..vcount {
            let o = PV::debrisVertices + (geo.v + k) * lay::ViewDebrisVertex::SIZE;
            for c in 0..3u32 {
                w.w32(o + 4 * c as usize, rd.r32(verts + 12 * k as u32 + 4 * c));
            }
        }
        geo.v += vcount;
        for (fi, &face) in faces.iter().enumerate() {
            let nverts = rd.i32(face + G::Face::nverts).clamp(0, 4096) as usize;
            if geo.i + nverts > PV::debrisIndices_N {
                return fail(self, geo);
            }
            let fo = PV::debrisFaces + (geo.f + fi) * lay::ViewDebrisFace::SIZE;
            use lay::ViewDebrisFace as VF;
            w.zero(fo, lay::ViewDebrisFace::SIZE);
            let flags = rd.r32(face + G::Face::flags);
            let vindex = rd.r32(face + G::Face::vindex);
            if nverts > 0 {
                w.w32(fo + VF::firstIndex, geo.i as u32);
                for a in 0..nverts {
                    w.w16(PV::debrisIndices + 2 * (geo.i + a), rd.r16(vindex + 2 * a as u32));
                }
            }
            w.w16(fo + VF::indexCount, nverts as u16);
            let mut texture = 0xffffu16;
            if flags & 1 != 0 {
                w.w8(fo + VF::kind, FACE_FILLED as u8);
                w.w32(fo + VF::colour, rd.r32(face + G::Face::color) & 0xff);
                w.w16(fo + VF::texture, 0xffff);
            } else if nverts != 4 {
                w.w8(fo + VF::kind, FACE_NONE as u8);
                w.w16(fo + VF::texture, 0xffff);
            } else {
                w.w8(fo + VF::kind, FACE_TEXTURED as u8);
                let mut frame = 0u16;
                let mut name: Option<[u8; 32]> = None;
                let tex = face + G::Face::tex;
                if flags & 2 != 0 {
                    let seq = rd.r32(tex + G::GafRef::src);
                    if seq != 0 {
                        name = Some(seq_name(rd, seq));
                        frame = match exploded_colour {
                            Some(c) if flags & 4 != 0 => c,
                            _ => rd.r16(tex),
                        };
                    }
                } else {
                    let pic = rd.r32(tex);
                    if pic != 0 {
                        self.pics.build(rd, gafs);
                        if let Some((seq, k)) = self.pics.map.get(&pic) {
                            name = Some(seq_name(rd, *seq));
                            frame = *k;
                        }
                    }
                }
                if let Some(nm) = name {
                    match self.tex.index(nm) {
                        Some(t) => texture = t,
                        None => return fail(self, geo),
                    }
                }
                w.w16(fo + VF::texture, texture);
                w.w16(fo + VF::frame, if texture == 0xffff { 0 } else { frame });
            }
            geo.i += nverts;
        }
        geo.f += faces.len();
        Some((first_v, first_f))
    }
}

/// The name of the GAF animation at `seq` (32 bytes at +8), zero padded.
fn seq_name(rd: &Rd, seq: u32) -> [u8; 32] {
    let mut out = [0u8; 32];
    let s = rd.slice(seq + 8, 32);
    let n = s.iter().position(|b| *b == 0).unwrap_or(s.len());
    out[..n].copy_from_slice(&s[..n]);
    out
}

impl Rd<'_> {
    #[inline]
    pub fn rf32_bits(&self, a: u32) -> u32 {
        self.r32(a)
    }
    pub fn field_str(&self, a: u32, n: usize) -> Vec<u8> {
        let s = self.slice(a, n);
        let e = s.iter().position(|b| *b == 0).unwrap_or(s.len());
        s[..e].to_vec()
    }
}

#[cfg(test)]
mod grid_tests {
    use super::*;

    fn bytes(n: usize, seed: u32) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
                if x >> 30 == 0 { 0 } else { (x >> 16) as u8 }
            })
            .collect()
    }

    /// The loop `fill_sight` replaced: every array read with its own test.
    fn sight_by_cell(n: usize, vis: &[u8], vexp: &[u8], cexp: &[u8], eye: bool, bit: u32) -> Vec<u8> {
        (0..n)
            .map(|k| {
                let seen = vis.get(2 * k + (bit as usize >> 3)).map_or(false, |b| (b >> (bit & 7)) & 1 != 0);
                let mut v = if !seen {
                    0u8
                } else if vexp.get(k).copied().unwrap_or(0) != 0 {
                    2
                } else {
                    1
                };
                if eye && cexp.get(k).copied().unwrap_or(0) != 0 {
                    v |= lay::C::VIEW_SIGHT_CONTROLLER_EYE as u8;
                }
                v
            })
            .collect()
    }

    #[test]
    fn the_sight_grid_is_that_of_the_cell_by_cell_loop() {
        for n in [0usize, 1, 7, 64, 1003] {
            let (vis, vexp, cexp) = (bytes(2 * n, 1), bytes(n, 2), bytes(n, 3));
            for bit in 0..16 {
                for eye in [false, true] {
                    for (vi, ve, ce) in [(2 * n, n, n), (0, n, n), (2 * n, 0, n), (2 * n, n, 0), (2 * n, n, n / 2)] {
                        let mut out = bytes(n, 4);
                        fill_sight(&mut out, &vis[..vi], &vexp[..ve], &cexp[..ce], eye, bit);
                        assert_eq!(out, sight_by_cell(n, &vis[..vi], &vexp[..ve], &cexp[..ce], eye, bit), "{n} cells, bit {bit}, eye {eye}, {vi} {ve} {ce}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_cells_are_those_of_the_two_loops() {
        for n in [0usize, 1, 7, 8, 9, 15, 16, 17, 2003] {
            let mut cells = bytes(13 * n, 9);
            for (i, c) in cells.chunks_exact_mut(13).enumerate() {
                match i % 5 {
                    0 => c[8..10].copy_from_slice(&0xffffu16.to_le_bytes()),
                    1 => c[8..10].copy_from_slice(&(0xfff9 + (i % 7) as u16).to_le_bytes()),
                    2 => c[8..10].copy_from_slice(&((i % 60) as u16).to_le_bytes()),
                    _ => {}
                }
            }
            for count in [0u32, 1, 40, 0xfffa, 0xfffb, 0xfffc, 0x10000, u32::MAX] {
                let (mut out, mut at) = (vec![0xaau8; 2 * n], Vec::new());
                scan_cells(&cells, &mut out, count.min(0xfffb) as u16, &mut at);
                let (mut want, mut want_at) = (Vec::new(), Vec::new());
                for (i, c) in cells.chunks_exact(13).enumerate() {
                    let unit = u16::from_le_bytes([c[0], c[1]]) & 0x7fff;
                    let v = unit | if c[12] & 2 != 0 { lay::C::VIEW_CELL_FLAG as u16 } else { 0 };
                    want.extend_from_slice(&v.to_le_bytes());
                    let feature = u16::from_le_bytes([c[8], c[9]]) as u32;
                    if !(feature >= 0xfffb || feature >= count) {
                        want_at.push(i as u32);
                    }
                }
                assert_eq!((out, at), (want, want_at), "{count} features");
            }
        }
    }
}
