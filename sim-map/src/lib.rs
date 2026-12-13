//! Local unofficial map loader for the BTM state block ("play-hack"; conformance not required).
//!
//! `load_map` plays the part of the engine's `los_radar.LoadTntMap`, `AllocateBuckets` and the
//! load-time allocations of the visibility arrays: it fills the state block from `maps/<name>.tnt`
//! and `maps/<name>.ota`. Block pointers (`Ref`) are stored as offsets from `manifest().block_base`
//! (docs/module-abi.md 7.1); `Game.losTable` is a linear address in load data.
//!
//! Rules marked "SPEC" follow specs/map.md or specs/los_radar.md; rules marked "GUESS" are
//! not stated anywhere I read and are listed in the final report.

use files::ota::Ota;
use files::tdf::Section;
use files::tnt::Tnt;
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{cell, frame_table, gaf_frame, game, grid, player};
use sim::mem::Mem;

/// World units per map cell (SPEC map.md 3: `Game.width` in cells, `baseX` in world units;
/// los_radar.md example: baseX 3584 = 224 cells * 16).
pub const CELL_UNITS: i32 = 16;
/// Number of synthesised sight masks (SPEC los_radar.md "The sight masks": 10 in every recording).
pub const LOS_MASKS: usize = 10;

#[derive(Debug, Clone)]
pub struct MapOptions {
    /// Fill `Game.visibilityMask` with 0xFF and every `Player.explored` with 1 so the whole map
    /// is seen (SPEC los_radar.md RECALCULATE steps 1-2 give 0xFF / 1 when mapping is off / LOS off).
    pub reveal_all: bool,
    /// Linear address (load data) where the synthesised sight-mask frame table is written and
    /// `Game.losTable` points. `None`: write nothing and leave `Game.losTable` 0.
    pub los_table_addr: Option<u32>,
}

impl Default for MapOptions {
    fn default() -> Self {
        MapOptions { reveal_all: true, los_table_addr: Some(sim::manifest::manifest().load_data.0) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct MapReport {
    /// Map size in cells.
    pub width: u32,
    pub height: u32,
    /// Map size in world units (`Game.baseX`, `baseY`).
    pub base_x: i32,
    pub base_y: i32,
    pub sea_level: u8,
    /// Start positions in world units `(x, z)`, ordered by StartPosN.
    pub start_positions: Vec<(i32, i32)>,
    pub wind_min: i32,
    pub wind_max: i32,
    pub tidal: i32,
    pub gravity: Option<i32>,
    pub map_name: String,
    // addresses (linear) of what was allocated
    pub cells_addr: u32,
    pub grid1_addr: u32,
    pub grid1_width: u32,
    pub grid1_height: u32,
    pub visibility_mask_addr: u32,
    pub explored_addrs: Vec<u32>,
    pub bucket_grid_addr: u32,
    pub bucket_grid_w: u32,
    pub bucket_grid_h: u32,
    pub bucket_count: u32,
    pub overflow_bucket_addr: u32,
    pub eyes_addr: u32,
    pub los_table_addr: u32,
}

fn block_off(addr: u32) -> u32 {
    addr.wrapping_sub(sim::manifest::manifest().block_base)
}

fn alloc(mem: &mut Mem, heap: &mut SimHeap, size: u32, what: &str) -> Result<u32, String> {
    let a = heap.alloc(mem, size);
    if a == 0 {
        Err(format!("heap out of room allocating {what} ({size} bytes)"))
    } else {
        Ok(a)
    }
}

fn text(v: &[u8]) -> String {
    String::from_utf8_lossy(v).into_owned()
}

fn collect_start_positions(sec: &Section, out: &mut Vec<(u32, i32, i32)>) {
    for s in sec.sections() {
        if let Some(what) = s.first_value("specialwhat") {
            let w = text(what).to_ascii_lowercase();
            if let Some(n) = w.trim().strip_prefix("startpos") {
                if let Ok(n) = n.trim().parse::<u32>() {
                    out.push((n, s.int_value("xpos", 0), s.int_value("zpos", 0)));
                }
            }
        }
        collect_start_positions(s, out);
    }
}

/// Reads `maps/<map_name>.tnt` and `.ota` from `vfs` and fills the block. See the module comment.
pub fn load_map(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    globals_addr: u32,
    vfs: &Fs,
    map_name: &str,
    opts: &MapOptions,
) -> Result<MapReport, String> {
    let tnt_bytes = vfs
        .read_file(format!("maps/{map_name}.tnt"))
        .map_err(|e| format!("maps/{map_name}.tnt: {e}"))?;
    let ota_bytes = vfs
        .read_file(format!("maps/{map_name}.ota"))
        .map_err(|e| format!("maps/{map_name}.ota: {e}"))?;
    let tnt = Tnt::parse(&tnt_bytes).map_err(|e| format!("maps/{map_name}.tnt: {e}"))?;
    let ota = Ota::parse(&ota_bytes).map_err(|e| format!("maps/{map_name}.ota: {e}"))?;
    load_parsed(mem, heap, game_addr, globals_addr, &tnt, &ota, map_name, opts)
}

/// `load_map` on already parsed files (the tests use this and the synthetic fixtures).
#[allow(clippy::too_many_arguments)]
pub fn load_parsed(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    _globals_addr: u32,
    tnt: &Tnt,
    ota: &Ota,
    map_name: &str,
    opts: &MapOptions,
) -> Result<MapReport, String> {
    let w = tnt.width as usize;
    let h = tnt.height as usize;
    if w == 0 || h == 0 || tnt.attributes.len() < w * h {
        return Err(format!("map {map_name}: bad size {w}x{h}"));
    }
    let g = game_addr;
    let mut rep = MapReport { width: w as u32, height: h as u32, map_name: map_name.to_string(), ..Default::default() };

    // 1. Dimensions. SPEC map.md 3 "Read": width/height in cells, baseX/baseY the map in world units.
    // GUESS: mapWidth/mapHeight ("playable" size, world units) = baseX/baseY (TA hides the bottom
    // rows of some maps; not modelled).
    let base_x = w as i32 * CELL_UNITS;
    let base_y = h as i32 * CELL_UNITS;
    let sea = tnt.sea_level.min(255) as u8;
    mem.w32(g + game::WIDTH as u32, w as u32);
    mem.w32(g + game::HEIGHT as u32, h as u32);
    mem.wi32(g + game::BASE_X as u32, base_x);
    mem.wi32(g + game::BASE_Y as u32, base_y);
    mem.wi32(g + game::MAP_WIDTH as u32, base_x);
    mem.wi32(g + game::MAP_HEIGHT as u32, base_y);
    mem.w8(g + game::SEA_LEVEL as u32, sea);
    // MapInfo (Game.info_141fb) overlays Game: its width/height/visibilityMask are the Game fields
    // above and below; its `grid` slot is Game.fog_grid. GUESS: fog_grid = block offset of Game.grid1.
    mem.w32(g + game::FOG_GRID as u32, block_off(g + game::GRID1 as u32));
    rep.base_x = base_x;
    rep.base_y = base_y;
    rep.sea_level = sea;

    // 2. Cells. SPEC map.md 3 / los_radar.md CELL_HEIGHTS:
    //  height = TNT attribute height byte; low/high = least/greatest height of the cell, the cell to
    //  its right (when not the last column), below (when not the last row) and below-right.
    //  DIFFERENCE from the spec's CELL_HEIGHTS (Q6 leaves the last column/row untouched): the last
    //  column and row are filled with the same rule over the neighbours that exist.
    //  feature = 0xffff (none) everywhere (specs/features.md); unit, unit2, metal, flags, yard = 0.
    //  GUESS: Cell.metal = TNT attribute metal byte (0 on canonical files).
    let cells = alloc(mem, heap, (w * h * cell::SIZE) as u32, "Game.cells")?;
    let hgt = |x: usize, y: usize| tnt.attributes[y * w + x].height;
    for y in 0..h {
        for x in 0..w {
            let mut lo = hgt(x, y);
            let mut hi = lo;
            for (dx, dy) in [(1usize, 0usize), (0, 1), (1, 1)] {
                if x + dx < w && y + dy < h {
                    let v = hgt(x + dx, y + dy);
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
            let c = cells + ((y * w + x) * cell::SIZE) as u32;
            mem.w8(c + cell::HEIGHT as u32, hgt(x, y));
            mem.w8(c + cell::HIGH as u32, hi);
            mem.w8(c + cell::LOW as u32, lo);
            mem.w8(c + cell::METAL as u32, tnt.attributes[y * w + x].metal);
            mem.w16(c + cell::FEATURE as u32, 0xffff);
        }
    }
    mem.w32(g + game::CELLS as u32, block_off(cells));
    rep.cells_addr = cells;
    // No features: count 0, table null (specs/features.md; task rule).
    mem.wi32(g + game::FEATURE_COUNT as u32, 0);
    mem.w32(g + game::FEATURES as u32, 0);

    // 3. Half-size grids. SPEC los_radar.md: grid1 is width/2 x height/2 cells of 2 bytes
    //  (byte 0 ground level, byte 1 top); visibilityMask and Player.explored use the same grid.
    //  GUESS: level0 = least Cell.low, level1 = greatest Cell.high of the 2x2 cells.
    let gw = (w >> 1).max(1);
    let gh = (h >> 1).max(1);
    let g1 = alloc(mem, heap, (gw * gh * 2) as u32, "Game.grid1")?;
    for y in 0..gh {
        for x in 0..gw {
            let (mut lo, mut hi) = (255u8, 0u8);
            for (dx, dy) in [(0usize, 0usize), (1, 0), (0, 1), (1, 1)] {
                let (cx, cy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                let c = cells + ((cy * w + cx) * cell::SIZE) as u32;
                lo = lo.min(mem.r8(c + cell::LOW as u32));
                hi = hi.max(mem.r8(c + cell::HIGH as u32));
            }
            let a = g1 + ((y * gw + x) * 2) as u32;
            mem.w8(a, lo);
            mem.w8(a + 1, hi);
        }
    }
    let g1r = g + game::GRID1 as u32;
    mem.w32(g1r + grid::CELLS as u32, block_off(g1));
    mem.w32(g1r + grid::WIDTH as u32, gw as u32);
    mem.w32(g1r + grid::HEIGHT as u32, gh as u32);
    mem.w32(g1r + grid::COUNT as u32, (gw * gh) as u32);
    rep.grid1_addr = g1;
    rep.grid1_width = gw as u32;
    rep.grid1_height = gh as u32;

    // visibilityMask: one u16 per grid cell, bit p = player p has seen it (SPEC los_radar.md).
    let vm = alloc(mem, heap, (gw * gh * 2) as u32, "Game.visibilityMask")?;
    if opts.reveal_all {
        mem.fill(vm, (gw * gh * 2) as u32, 0xff);
    }
    mem.w32(g + game::VISIBILITY_MASK as u32, block_off(vm));
    rep.visibility_mask_addr = vm;

    // Player.explored for all 10 players: gw x gh bytes of sight counts; 1 = explored with LOS off.
    for p in 0..game::PLAYERS_COUNT {
        let pa = g + (game::PLAYERS + p * game::PLAYERS_ELEM) as u32;
        let ex = alloc(mem, heap, (gw * gh) as u32, "Player.explored")?;
        if opts.reveal_all {
            mem.fill(ex, (gw * gh) as u32, 1);
        }
        mem.w32(pa + player::EXPLORED as u32, block_off(ex));
        mem.wi32(pa + player::EXPLORED_WIDTH as u32, gw as i32);
        mem.wi32(pa + player::EXPLORED_HEIGHT as u32, gh as i32);
        mem.wi32(pa + player::EXPLORED_SIZE_2 as u32, (gw * gh) as i32);
        rep.explored_addrs.push(ex);
    }

    // Eye table: 20 Eye records of 36 bytes, none in use (SPEC los_radar.md "Owned").
    let eyes = alloc(mem, heap, 20 * 36, "Game.eyes")?;
    mem.w32(g + game::EYES as u32, block_off(eyes));
    mem.wi32(g + game::COUNT_14277 as u32, 0);
    rep.eyes_addr = eyes;

    // losTable: a frame table of LOS_MASKS circle masks. The spec gives no rule for the masks
    // (they come from a GAF); GUESS: mask i is a filled disc of radius i+5 half cells (los_radar
    // picks mask d/32-5), size (2r+1)^2, centre offset r, transparency 0, disc pixels 1.
    // The frame table layout is also a GUESS: count at 0, `entries` (linear address) at 40 of an
    // array of linear addresses of GafFrame records; the host's GetGafFrame must agree.
    if let Some(base) = opts.los_table_addr {
        let n = LOS_MASKS as u32;
        let ft = base;
        let ents = ft + frame_table::SIZE as u32;
        let frames = ents + 4 * n;
        let mut pix = frames + gaf_frame::SIZE as u32 * n;
        mem.w16(ft + frame_table::COUNT as u32, n as u16);
        mem.w32(ft + frame_table::ENTRIES as u32, ents);
        for i in 0..n {
            let r = (i + 5) as i32;
            let side = (2 * r + 1) as u32;
            let f = frames + gaf_frame::SIZE as u32 * i;
            mem.w32(ents + 4 * i, f);
            mem.w16(f + gaf_frame::WIDTH as u32, side as u16);
            mem.w16(f + gaf_frame::HEIGHT as u32, side as u16);
            mem.w16(f + gaf_frame::X_OFFSET as u32, r as u16);
            mem.w16(f + gaf_frame::Y_OFFSET as u32, r as u16);
            mem.w8(f + gaf_frame::TRANSPARENCY as u32, 0);
            mem.w32(f + gaf_frame::PIXELS_OR_LAYERS as u32, pix);
            for yy in 0..side as i32 {
                for xx in 0..side as i32 {
                    let (dx, dy) = (xx - r, yy - r);
                    let v = u8::from(dx * dx + dy * dy <= r * r + r);
                    mem.w8(pix + (yy as u32) * side + xx as u32, v);
                }
            }
            pix += side * side;
        }
        mem.w32(g + game::LOS_TABLE as u32, ft);
        rep.los_table_addr = ft;
    }

    // 4. Spatial buckets: SPEC map.md `AllocateBuckets`, written out in full (the engine slot).
    let gwb = (base_x.wrapping_mul(65536).wrapping_add(0x7fffff)) >> 23;
    let ghb = (base_y.wrapping_mul(65536).wrapping_add(0x7fffff)) >> 23;
    let cnt = (gwb * ghb + 7) & !7;
    let over = alloc(mem, heap, 10, "off-map bucket")?;
    mem.w32(over + 2, 0x1f);
    let grid_addr = if cnt != 0 { alloc(mem, heap, cnt as u32 * 10, "spatial grid")? } else { 0 };
    mem.w32(g + game::OVERFLOW_BUCKET as u32, block_off(over));
    mem.w32(g + game::FIELD_142AF as u32, base_x.wrapping_mul(65536) as u32);
    mem.w32(g + game::FIELD_142B3 as u32, base_y.wrapping_mul(65536) as u32);
    mem.w32(g + game::WIDTH_142A3 as u32, gwb as u32);
    mem.w32(g + game::HEIGHT_142A7 as u32, ghb as u32);
    mem.w32(g + game::PAD_142AB as u32, cnt as u32);
    mem.w32(g + game::CELLS_1429F as u32, if grid_addr != 0 { block_off(grid_addr) } else { 0 });
    let (gwu, ghu) = (gwb as usize, ghb as usize);
    let mut a = vec![sea; cnt as usize];
    for cy in 0..h {
        for cx in 0..w {
            let e = (cy / 8) * gwu + cx / 8;
            if e < a.len() {
                let hi = mem.r8(cells + ((cy * w + cx) * cell::SIZE) as u32 + cell::HIGH as u32);
                a[e] = a[e].max(hi);
            }
        }
    }
    for e in 0..cnt as usize {
        let b = grid_addr + e as u32 * 10;
        if e >= gwu * ghu {
            mem.w8(b, sea); // padding bucket: a = seaLevel, rest 0
            continue;
        }
        let (x, z): (usize, usize) = (e % gwu, e / gwu);
        let mut flags = 0u32;
        if z == 0 {
            flags |= 1;
        }
        if z == ghu - 1 {
            flags |= 2;
        }
        if x == 0 {
            flags |= 4;
        }
        if x == gwu - 1 {
            flags |= 8;
        }
        let mut bb = 0u8;
        if gwu >= 2 && ghu >= 2 {
            for zz in z.saturating_sub(1)..=(z + 1).min(ghu - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(gwu - 1) {
                    bb = bb.max(a[zz * gwu + xx]);
                }
            }
        }
        mem.w8(b, a[e]);
        mem.w8(b + 1, bb);
        mem.w32(b + 2, flags);
    }
    rep.bucket_grid_addr = grid_addr;
    rep.bucket_grid_w = gwb as u32;
    rep.bucket_grid_h = ghb as u32;
    rep.bucket_count = cnt as u32;
    rep.overflow_bucket_addr = over;

    // 5. OTA: start positions (specialwhat=StartPosN inside Schema 0, XPos/ZPos in world units),
    //  wind, tidal, gravity. GUESS: key names minwindspeed / maxwindspeed / tidalstrength / gravity
    //  of [GlobalHeader] (or Schema 0), stored raw in Game.windSpeedMin/Max, tidal, gravity.
    let mut starts: Vec<(u32, i32, i32)> = Vec::new();
    if let Some(s0) = ota.schemas.first().and_then(|s| ota.schema_section(s)) {
        collect_start_positions(s0, &mut starts);
    }
    if starts.is_empty() {
        if let Some(gl) = ota.global() {
            collect_start_positions(gl, &mut starts);
        }
    }
    starts.sort();
    rep.start_positions = starts.iter().map(|&(_, x, z)| (x, z)).collect();
    let find = |key: &str| -> Option<i32> {
        let s0 = ota.schemas.first().and_then(|s| ota.schema_section(s));
        [ota.global(), s0].into_iter().flatten().find_map(|s| s.int(key)).map(|v| v as i32)
    };
    rep.wind_min = find("minwindspeed").unwrap_or(0);
    rep.wind_max = find("maxwindspeed").unwrap_or(0);
    rep.tidal = find("tidalstrength").unwrap_or(0);
    rep.gravity = find("gravity");
    mem.wi32(g + game::WIND_SPEED_MIN as u32, rep.wind_min);
    mem.wi32(g + game::WIND_SPEED_MAX as u32, rep.wind_max);
    mem.wi32(g + game::TIDAL as u32, rep.tidal);
    if let Some(gr) = rep.gravity {
        mem.wi32(g + game::GRAVITY as u32, gr);
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put32(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A legacy (0x1020) TNT of 4 x 4 cells (8-byte attribute records), height = 10 * y + x,
    /// sea level 3, one tile, one feature record. Modelled on the files crate's own fixture.
    pub(crate) fn tiny_tnt() -> Vec<u8> {
        let mut attr = vec![0u8; 16 * 8];
        for y in 0..4 {
            for x in 0..4 {
                attr[(y * 4 + x) * 8] = (10 * y + x) as u8;
                attr[(y * 4 + x) * 8 + 2] = 0xff; // feature: none
            }
        }
        let mut b = vec![0u8; 0x40];
        put32(&mut b, 0, 0x1020);
        put32(&mut b, 0x04, 4);
        put32(&mut b, 0x08, 4);
        put32(&mut b, 0x0c, 0x40); // tile map, 2 x 2 indices
        put32(&mut b, 0x10, 0x40 + 8); // attributes
        put32(&mut b, 0x14, 0x40 + 8 + 128); // tile graphics
        put32(&mut b, 0x18, 1); // tiles
        put32(&mut b, 0x1c, 1); // feature records
        put32(&mut b, 0x20, 0x40 + 8 + 128 + 1024);
        put32(&mut b, 0x24, 3); // sea level
        put32(&mut b, 0x34, 112);
        put32(&mut b, 0x38, 0x40 + 8 + 128 + 1024 + 132);
        b.extend_from_slice(&[0u8; 8]);
        b.extend_from_slice(&attr);
        b.extend_from_slice(&[0u8; 1024]);
        let mut feat = vec![0u8; 132];
        feat[4..8].copy_from_slice(b"tree");
        b.extend_from_slice(&feat);
        b.extend_from_slice(&[0u8; 8]);
        b
    }

    pub(crate) const TINY_OTA: &[u8] = b"[GlobalHeader]
{
    missionname=Tiny;
    numplayers=2;
    minwindspeed=5;
    maxwindspeed=25;
    tidalstrength=20;
    [Schema 0]
    {
        Type=Network 1;
        [specials]
        {
            [special1]
            {
                specialwhat=StartPos2;
                XPos=48;
                ZPos=40;
            }
            [special0]
            {
                specialwhat=StartPos1;
                XPos=16;
                ZPos=24;
            }
            [special2]
            {
                specialwhat=Metal;
                XPos=1;
                ZPos=1;
            }
        }
    }
}
";

    fn run() -> (Vec<u8>, MapReport, u32) {
        let m = sim::manifest::manifest();
        let mut buf = vec![0u8; m.block_base as usize + 4 * 1024 * 1024];
        let game_addr = m.block_base;
        let heap_base = game_addr + 0x50000;
        let tnt = Tnt::parse(&tiny_tnt()).unwrap();
        let ota = Ota::parse(TINY_OTA).unwrap();
        let rep = {
            let mut mem = Mem::new(&mut buf);
            let mut heap = SimHeap::new(heap_base, 3 * 1024 * 1024);
            let opts = MapOptions { reveal_all: true, los_table_addr: Some(0x1000) };
            load_parsed(&mut mem, &mut heap, game_addr, 0, &tnt, &ota, "tiny", &opts).unwrap()
        };
        (buf, rep, game_addr)
    }

    #[test]
    fn dimensions_and_cells() {
        let (mut buf, rep, g) = run();
        let mem = Mem::new(&mut buf);
        assert_eq!((rep.width, rep.height, rep.base_x, rep.base_y, rep.sea_level), (4, 4, 64, 64, 3));
        assert_eq!(mem.r32(g + game::WIDTH as u32), 4);
        assert_eq!(mem.r32(g + game::HEIGHT as u32), 4);
        assert_eq!(mem.ri32(g + game::BASE_X as u32), 64);
        assert_eq!(mem.r8(g + game::SEA_LEVEL as u32), 3);
        let cells = rep.cells_addr;
        assert_eq!(mem.r32(g + game::CELLS as u32), block_off(cells));
        let c = |x: u32, y: u32| cells + (y * 4 + x) * cell::SIZE as u32;
        assert_eq!(mem.r8(c(1, 2) + cell::HEIGHT as u32), 21);
        // low/high over (1,2) (2,2) (1,3) (2,3) = 21 22 31 32
        assert_eq!(mem.r8(c(1, 2) + cell::LOW as u32), 21);
        assert_eq!(mem.r8(c(1, 2) + cell::HIGH as u32), 32);
        // last cell has no neighbours
        assert_eq!(mem.r8(c(3, 3) + cell::LOW as u32), 33);
        assert_eq!(mem.r8(c(3, 3) + cell::HIGH as u32), 33);
        assert_eq!(mem.r16(c(0, 0) + cell::FEATURE as u32), 0xffff);
        assert_eq!(mem.r16(c(0, 0) + cell::UNIT as u32), 0);
        assert_eq!(mem.r8(c(0, 0) + cell::FLAGS as u32), 0);
    }

    #[test]
    fn grids_buckets_and_report() {
        let (mut buf, rep, g) = run();
        let mem = Mem::new(&mut buf);
        assert_eq!((rep.grid1_width, rep.grid1_height), (2, 2));
        assert_eq!(mem.r32(g + game::GRID1 as u32 + grid::WIDTH as u32), 2);
        assert_eq!(mem.r8(rep.grid1_addr), 0); // level0 of half cell (0,0)
        assert_eq!(mem.r8(rep.grid1_addr + 1), 22); // top of (0,0): max high of cells (0..1,0..1) = 22
        assert_eq!(mem.r16(rep.visibility_mask_addr), 0xffff);
        assert_eq!(mem.r8(rep.explored_addrs[9]), 1);
        assert_eq!(mem.ri32(g + (game::PLAYERS + 9 * game::PLAYERS_ELEM + player::EXPLORED_WIDTH) as u32), 2);
        // 64 world units -> one bucket, padded to 8
        assert_eq!((rep.bucket_grid_w, rep.bucket_grid_h, rep.bucket_count), (1, 1, 8));
        assert_eq!(mem.r8(rep.bucket_grid_addr), 33); // greatest high
        assert_eq!(mem.r8(rep.bucket_grid_addr + 1), 0); // b = 0 when GW == 1
        assert_eq!(mem.r32(rep.bucket_grid_addr + 2), 0xf); // all four edges
        assert_eq!(mem.r8(rep.bucket_grid_addr + 10), 3); // padding: a = sea level
        assert_eq!(mem.r32(rep.overflow_bucket_addr + 2), 0x1f);
        assert_eq!(rep.start_positions, vec![(16, 24), (48, 40)]);
        assert_eq!((rep.wind_min, rep.wind_max, rep.tidal), (5, 25, 20));
        assert_eq!(mem.r16(0x1000), LOS_MASKS as u16);
        assert_eq!(mem.r32(g + game::LOS_TABLE as u32), 0x1000);
    }
}
