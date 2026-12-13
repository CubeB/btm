//! Builds the minimal `PlayerView` from the live state block of the simulation (docs/view.md gives each field's source). The
//! block's pointers are offsets from `block_base`; `game_addr` is the absolute address of the Game record.

use sim::layout::{debris as dbg, exploded_piece as xp, cell as c, model_piece as mp, model_state as ms, projectile as pj, game as g, order as o, player as p, unit as u, unit_def as ud};
use sim::mem::Mem;

use crate::view::*;

/// What the host adds to the block's own words: the side and colour of each player when the block does not hold them
/// where `fill_view` looks.
pub type Overrides<'a> = &'a [(u8, u8)];

const SLOTS_MAX: usize = 500;

fn ptr(m: &Mem, block_base: u32, word: u32) -> Option<u32> {
    let a = block_base.checked_add(m.r32(word))?;
    if m.r32(word) == 0 || a as usize >= m.bytes.len() {
        None
    } else {
        Some(a)
    }
}

pub fn fill_view(sim_mem: &mut Mem, game_addr: u32, block_base: u32, viewer: u32, w: &mut ViewWriter) {
    fill_view_with(sim_mem, game_addr, block_base, viewer, w, &[])
}

/// `fill_view`, with `(side, colour)` for the players the block does not tell (`over[i]` for slot `i`).
pub fn fill_view_with(sim_mem: &mut Mem, game_addr: u32, block_base: u32, viewer: u32, w: &mut ViewWriter, over: Overrides) {
    let m: &Mem = sim_mem;
    let ga = |o: usize| game_addr + o as u32;
    let viewer = viewer.min(9);
    let pa = |i: u32, o: usize| ga(g::PLAYERS) + i * p::SIZE as u32 + o as u32;

    // the world
    // the map's size in cells is `game.width`/`height`; `baseX`/`baseY` (= `mapWidth`/`mapHeight` of the record) are pixels
    let (mut mw, mut mh) = (m.r32(ga(g::WIDTH)), m.r32(ga(g::HEIGHT)));
    let mut base = (m.r32(ga(g::BASE_X)), m.r32(ga(g::BASE_Y)));
    if mw == 0 || mh == 0 {
        mw = base.0 / 16;
        mh = base.1 / 16;
    }
    if base.0 == 0 || base.1 == 0 {
        base = (mw * 16, mh * 16);
    }
    let play = base;
    let (mut gw, mut gh) = (m.r32(pa(viewer, p::EXPLORED_WIDTH)), m.r32(pa(viewer, p::EXPLORED_HEIGHT)));
    if gw == 0 || gh == 0 || gw as usize * gh as usize > MAX_GRID_CELLS {
        gw = mw / 2;
        gh = mh / 2;
    }
    w.set_version(3, 2);
    w.set_tick(m.r32(ga(g::TICKS)));
    w.set_viewer(viewer as u8, viewer as u8);
    w.set_game_type(2);
    w.set_commander_death(m.r32(ga(g::COMMANDER_DEATH)).min(255) as u8);
    w.set_sight_options(m.r16(ga(g::MAP_FLAGS)) & 7);
    w.set_max_units(m.r16(ga(g::MAX_UNITS_SETTING)).clamp(1, SLOTS_MAX as u16));
    w.set_map(mw, mh, gw, gh, base.0, base.1, play.0, play.1);
    w.set_sea_level(m.r8(ga(g::SEA_LEVEL)) as i32);
    w.set_speed(10, 10);
    // sight: the whole grid in sight
    w.fill_sight(gw as usize, gh as usize, SIGHT_IN_SIGHT);

    // the units: each active player's range of slots of the unit table
    let table = ptr(m, block_base, ga(g::UNITS));
    let mut rows: Vec<UnitRow> = Vec::new();
    let mut orders: Vec<OrderRow> = Vec::new();
    let mut pieces: Vec<PieceRow> = Vec::new();
    let mut counts = [0u16; 10];
    let mut ranges = [(0u32, 0u32); 10];
    for i in 0..10u32 {
        if m.r32(pa(i, p::ACTIVE)) == 0 {
            continue;
        }
        // the range of slots: `unitsBegin`/`unitsEnd` (block pointers into the unit table) when set, else firstIndex/lastIndex
        let (mut first, mut last) = (m.r16(pa(i, p::FIRST_INDEX)) as u32, m.r16(pa(i, p::LAST_INDEX)) as u32);
        let (ub, ue, ut) = (m.r32(pa(i, p::UNITS_BEGIN)), m.r32(pa(i, p::UNITS_END)), m.r32(ga(g::UNITS)));
        if ub != 0 && ue >= ub && ub >= ut {
            first = (ub - ut) / u::SIZE as u32;
            last = (ue - ut) / u::SIZE as u32;
        }
        if last >= first {
            ranges[i as usize] = (first, (last - first + 1).min(SLOTS_MAX as u32));
        }
    }
    if let Some(table) = table {
        for i in 0..10usize {
            let (first, n) = ranges[i];
            for slot in first..first + n {
                let ua = table + slot * u::SIZE as u32;
                if (ua as usize) + u::SIZE > m.bytes.len() {
                    break;
                }
                let at = |o: usize| ua + o as u32;
                let def = m.r16(at(u::UNIT_DEF_INDEX));
                if def == 0 {
                    continue;
                }
                let owner = m.r8(at(u::PLAYER_INDEX)) as u32;
                let own = owner == viewer;
                let raw_flags = m.r32(at(u::FLAGS));
                let build_left = f32::from_bits(m.r32(at(u::BUILD_LEFT)));
                let holdoff = m.r32(at(u::POST_TRANSFER_HOLDOFF));
                let carrier = m.r32(at(u::CARRIER));
                // the selection (0x10), the visit mark (bits 6, 7) and the build menu's page bits (22 to 25) are not the view's
                let mut flags = raw_flags & !(0x10 | 0xC0 | (0xF << 22));
                if !own {
                    flags &= 3 | 0x200 | UNIT_ALIVE;
                }
                let mut relation = 0u8;
                if own {
                    relation |= REL_OWN | REL_CONTROLLED;
                    if raw_flags & UNIT_SELECTABLE != 0 && build_left == 0.0 && holdoff == 0 && carrier == 0 {
                        relation |= REL_SELECTABLE;
                    }
                }
                if m.r8(pa(viewer, p::ALLIED) + owner.min(10)) != 0 && !own {
                    relation |= REL_ALLIED;
                }
                counts[i] = counts[i].saturating_add(1);
                // `immobile` is the definition's `mobile == 0`
                let immobile = match ptr(m, block_base, at(u::DEF)) {
                    Some(d) if (d as usize) + ud::SIZE <= m.bytes.len() => m.r8(d + ud::MOBILE as u32) == 0,
                    _ => false,
                };
                // the orders of the controller's units (the viewer's own), in the order they run
                let (first_order, mut order_count, mut order_kind) = (orders.len() as u32, 0u32, 0u8);
                if own {
                    let mut cur = ptr(m, block_base, at(u::LIST));
                    while let Some(oa) = cur {
                        if order_count >= 64 || (oa as usize) + o::SIZE > m.bytes.len() || orders.len() >= 65536 {
                            break;
                        }
                        let kind = m.r8(oa + o::KIND as u32);
                        let oflags = m.r32(oa + o::FLAGS as u32);
                        let id = m.r32(oa + o::ID as u32);
                        // a MobileBuild or VTOL_MobileBuild order names its unit type; so does one whose flags have 0x100
                        let build = if kind == 25 || kind == 54 || oflags & 0x100 != 0 { id as u16 } else { 0 };
                        // the target, only when bit 0x8 of the order's flags is set
                        let target = match ptr(m, block_base, oa + o::TARGET as u32) {
                            Some(t) if oflags & 8 != 0 && (t as usize) + u::SIZE <= m.bytes.len() => m.r16(t + u::ID as u32).wrapping_add(1),
                            _ => 0,
                        };
                        if order_count == 0 {
                            order_kind = kind;
                        }
                        orders.push(OrderRow {
                            kind,
                            build_def_index: build,
                            target,
                            count: m.r32(oa + o::COUNT as u32).min(65535) as u16,
                            created: m.r32(oa + o::CREATED as u32),
                            x: m.ri32(oa + o::POS as u32),
                            y: m.ri32(oa + o::POS as u32 + 4),
                            z: m.ri32(oa + o::POS as u32 + 8),
                            flags: oflags,
                        });
                        order_count += 1;
                        cur = ptr(m, block_base, oa + o::NEXT as u32);
                    }
                }
                // the posed pieces: the unit's model state (`unit.state`), `count` records of 54 bytes from +34, in the
                // model's piece order: the translation (`rot_x/y/z`), the angles (`short_10/12/14`) and the flags
                let first_piece = pieces.len() as u32;
                if let Some(st) = ptr(m, block_base, at(u::STATE)) {
                    if (st as usize) + ms::SIZE <= m.bytes.len() {
                        let n = m.r32(st + ms::COUNT as u32) as usize;
                        let end = st as usize + ms::PIECES + n * mp::SIZE;
                        if n > 0 && n <= 512 && end <= m.bytes.len() && pieces.len() + n <= 131072 {
                            for q in 0..n {
                                let pa = st + (ms::PIECES + q * mp::SIZE) as u32;
                                let fl = m.r16(pa + mp::FLAGS as u32);
                                pieces.push(PieceRow {
                                    x: m.ri32(pa + mp::ROT_X as u32),
                                    y: m.ri32(pa + mp::ROT_Y as u32),
                                    z: m.ri32(pa + mp::ROT_Z as u32),
                                    rot: [m.ri16(pa + mp::SHORT_10 as u32), m.ri16(pa + mp::SHORT_12 as u32), m.ri16(pa + mp::SHORT_14 as u32)],
                                    shown: fl & 1 != 0,
                                    cache_flags: (fl & 6) as u8,
                                });
                            }
                        }
                    }
                }
                let piece_count = pieces.len() as u32 - first_piece;
                rows.push(UnitRow {
                    first_piece: if piece_count == 0 { 0 } else { first_piece },
                    piece_count,
                    id: m.r16(at(u::ID)),
                    def_index: def,
                    owner: owner as u8,
                    relation,
                    ground: flags & 3 == 1,
                    flags,
                    x: m.ri32(at(u::X_FRACTION)),
                    y: m.ri32(at(u::Y_FRACTION)),
                    z: m.ri32(at(u::Z_FRACTION)),
                    heading: m.ri16(at(u::HEADING)),
                    health: m.ri16(at(u::HEALTH)),
                    build_left,
                    immobile,
                    moved: false,
                    order_kind,
                    first_order: if order_count == 0 { 0 } else { first_order },
                    order_count,
                });
                if rows.len() >= MAX_UNITS {
                    break;
                }
            }
        }
    }
    rows.sort_by_key(|r| r.id);
    w.set_units(&rows);
    w.set_orders(&orders);
    w.set_pieces(&pieces);

    // the projectiles in flight: `game.projectiles` is 300 records of 107 bytes, live when `active` is not 0; the weapon index
    // is the position of the weapon definition in `game.weapons` (277 bytes each), a guess
    let mut shots: Vec<ProjectileRow> = Vec::new();
    if let Some(pt) = ptr(m, block_base, ga(g::PROJECTILES)) {
        if pt as usize + 300 * pj::SIZE <= m.bytes.len() {
            // live: among the first `game.projectileCount` entries, `active` (shots of the burst still to fire) 0, not dead (flags bit 1)
            let live = m.r32(ga(g::PROJECTILE_COUNT)).min(300);
            for k in 0..live {
                let pa = pt + k * pj::SIZE as u32;
                if m.r16(pa + pj::ACTIVE as u32) != 0 || m.r16(pa + pj::FLAGS as u32) & 2 != 0 {
                    continue;
                }
                let wdef = m.r32(pa + pj::TYPE as u32);
                let widx = wdef.wrapping_sub(ga(g::WEAPONS) - block_base) / 277;
                let attacker = match ptr(m, block_base, pa + pj::ATTACKER as u32) {
                    Some(a) if (a as usize) + u::SIZE <= m.bytes.len() => m.r8(a + u::PLAYER_INDEX as u32),
                    _ => 10,
                };
                let i3 = |o: usize| [m.ri32(pa + o as u32), m.ri32(pa + o as u32 + 4), m.ri32(pa + o as u32 + 8)];
                shots.push(ProjectileRow {
                    weapon_index: widx as u16,
                    owner: m.r8(pa + pj::OWNER as u32),
                    attacker_owner: attacker,
                    pos: i3(pj::POSITION),
                    start: i3(pj::START),
                    rot: [m.ri16(pa + pj::ANGLES as u32), m.ri16(pa + pj::ANGLES as u32 + 2), m.ri16(pa + pj::ANGLES as u32 + 4)],
                    spin: m.ri16(pa + pj::PROPELLER_SPIN as u32),
                    ground_y: {
                        // the ground height under the shot, a whole number (the cell's `height`)
                        let (cx, cz) = ((m.ri32(pa + pj::POSITION as u32) >> 20).max(0) as u32, (m.ri32(pa + pj::POSITION as u32 + 8) >> 20).max(0) as u32);
                        match ptr(m, block_base, ga(g::CELLS)) {
                            Some(cells) if cx < mw && cz < mh => m.r8(cells + (cz * mw + cx) * c::SIZE as u32 + c::HEIGHT as u32) as i32,
                            _ => 0,
                        }
                    },
                    spawn_tick: m.r32(pa + pj::SPAWN_TICK as u32),
                    time: m.r32(pa + pj::TIME as u32),
                });
            }
        }
    }
    w.set_projectiles(&shots);

    // the explosions: `game.debris` (the first `count_1491b` of 300 records of 84 bytes) and the exploded pieces
    // (`SimGlobals.g_explodedPieces`, 100 block pointers); the sprites compare `ref.src` with the animation pointers of the game record
    {
        let globals = block_base + 0x50000;
        let slots = ga(g::SLOTS);
        let mut debris: Vec<DebrisRow> = Vec::new();
        let (mut verts, mut faces, mut indices): (Vec<[i32; 3]>, Vec<FaceRow>, Vec<u16>) = (Vec::new(), Vec::new(), Vec::new());
        let mut textures: Vec<[u8; 32]> = Vec::new();
        let count = m.r32(ga(g::COUNT_1491B)).min(300);
        let anim = |src: u32, base: usize, n: u32| -> u16 {
            if src == 0 {
                return 0xffff;
            }
            if let Some(f) = (0..n).find(|i| m.r32(ga(base) + 4 * i) == src) {
                return f as u16;
            }
            if base == 0x147eb {
                // a weapon's own art: 9 + 2w its splash (+124), 10 + 2w its explosionSeq (+120)
                for wi in 0..256u32 {
                    let wa = ga(g::WEAPONS) + wi * 277;
                    if m.r32(wa + 124) == src {
                        return (9 + 2 * wi) as u16;
                    }
                    if m.r32(wa + 120) == src {
                        return (10 + 2 * wi) as u16;
                    }
                }
            }
            0xffff
        };
        for d in 0..count {
            let da = ga(g::DEBRIS) + d * dbg::SIZE as u32;
            let r1 = da + dbg::REF1 as u32;
            let r2 = da + dbg::REF2 as u32;
            let (first_vertex, first_face) = (verts.len() as u32, faces.len() as u32);
            let (mut vc, mut fc) = (0u32, 0u32);
            // the shard: the pool piece `obj` names (one of 300 slots of 52 bytes), its 8 vertices and up to 6 faces
            if let Some(o) = ptr(m, block_base, da + dbg::OBJ as u32) {
                if o >= slots && (o - slots) % 52 == 0 && (o - slots) / 52 < 300 && faces.len() + 6 <= 16384 && verts.len() + 8 <= 10733 {
                    let k = (o - slots) / 52;
                    let va = ga(g::VERTICES) + k * 96;
                    for q in 0..8u32 {
                        let f = |off: u32| (f32::from_bits(m.r32(va + q * 12 + off)) * 65536.0) as i32;
                        verts.push([f(0), f(4), f(8)]);
                    }
                    vc = 8;
                    let fa = ga(g::FRAMES) + k * 192;
                    let first = if m.ri32(o + 12) == -1 { 0 } else { 1 };
                    for q in first..6u32 {
                        let f = fa + q * 32;
                        let (nv, fl) = (m.r32(f + 4), m.r32(f + 28));
                        let first_index = indices.len() as u32;
                        for j in 0..nv.min(8) {
                            indices.push(j as u16);
                        }
                        let mut row = FaceRow { first_index, index_count: nv.min(8) as u16, kind: 0, colour: 0, texture: 0xffff, frame: 0 };
                        if fl & 1 != 0 {
                            row.kind = 1;
                            row.colour = m.r32(f + 24) & 0xff;
                        } else if nv == 4 {
                            row.kind = 2;
                            // a textured face keeps a pointer to its texture's name (sim-loaddata)
                            let t = m.r32(f + 16);
                            if t != 0 && (t as usize) + 32 < m.bytes.len() {
                                let nm: Vec<u8> = (0..31).map(|i| m.r8(t + i)).take_while(|&b| b != 0).collect();
                                if !nm.is_empty() && nm.iter().all(|b| b.is_ascii_graphic()) {
                                    let mut name = [0u8; 32];
                                    name[..nm.len()].copy_from_slice(&nm);
                                    row.texture = match textures.iter().position(|x| *x == name) {
                                        Some(i) => i as u16,
                                        None => {
                                            textures.push(name);
                                            (textures.len() - 1) as u16
                                        }
                                    };
                                    row.frame = (m.r32(f + 20) & 0xffff) as u16;
                                }
                            }
                        }
                        faces.push(row);
                        fc += 1;
                    }
                }
            }
            debris.push(DebrisRow {
                sprite: anim(m.r32(r1 + 8), 0x147eb, 9),
                frame: m.r16(r1),
                shadow_sprite: anim(m.r32(r2 + 8), 0x1ab8f, 3),
                shadow_frame: m.r16(r2),
                first_vertex: if vc == 0 { 0 } else { first_vertex },
                vertex_count: vc,
                first_face: if fc == 0 { 0 } else { first_face },
                face_count: fc,
                pos: [m.ri32(da + dbg::POS as u32), m.ri32(da + dbg::POS as u32 + 4), m.ri32(da + dbg::POS as u32 + 8)],
                rot: [m.ri16(da + dbg::ANGLE_X as u32), m.ri16(da + dbg::ANGLE_Y as u32), m.ri16(da + dbg::ANGLE_Z as u32)],
            });
        }
        let mut exploded: Vec<ExplodedRow> = Vec::new();
        for i in 0..100u32 {
            let Some(ea) = ptr(m, block_base, globals + 140 + i * 4) else { continue };
            if (ea as usize) + xp::SIZE > m.bytes.len() {
                continue;
            }
            let Some(rec) = ptr(m, block_base, ea + xp::REC as u32) else { continue };
            if (rec as usize) + 54 > m.bytes.len() {
                continue;
            }
            // the unit the piece broke off: a block pointer into the unit table (or a slot number)
            let uv = m.r32(ea + xp::UNIT as u32);
            let (owner, def) = match table {
                Some(t) => {
                    let ua = if uv != 0 && uv.wrapping_add(block_base) >= t && (uv.wrapping_add(block_base) - t) % u::SIZE as u32 == 0 { uv + block_base } else { t + uv.min(5000) * u::SIZE as u32 };
                    if (ua as usize) + u::SIZE <= m.bytes.len() {
                        (m.r8(ua + u::PLAYER_INDEX as u32), m.r16(ua + u::UNIT_DEF_INDEX as u32))
                    } else {
                        (0, 0)
                    }
                }
                None => (0, 0),
            };
            let bits = m.r32(ea + xp::BITS as u32);
            exploded.push(ExplodedRow {
                owner: if uv == 0 { 0 } else { owner },
                trail: (if bits & 2 != 0 { 1 } else { 0 }) | (if bits & 1 != 0 { 2 } else { 0 }),
                piece: m.r32(ea + xp::INDEX as u32) as u16,
                pos: [m.ri32(rec + 22), m.ri32(rec + 26), m.ri32(rec + 30)],
                rot: [m.ri16(rec + 16), m.ri16(rec + 18), m.ri16(rec + 20)],
                unit_def: def,
            });
        }
        w.set_explosions(&debris, &exploded, &verts, &faces, &indices, &textures);
    }

    // the occupancy cells: the unit id in the low 15 bits and 0x8000 when the cell's flags have mask 2
    if let Some(cells) = ptr(m, block_base, ga(g::CELLS)) {
        let n = (mw as usize * mh as usize).min(4194304);
        if cells as usize + n * c::SIZE <= m.bytes.len() {
            let src = m.slice(cells, (n * c::SIZE) as u32);
            let v: Vec<u16> = (0..n)
                .map(|i| {
                    let r = &src[i * c::SIZE..(i + 1) * c::SIZE];
                    (u16::from_le_bytes([r[c::UNIT], r[c::UNIT + 1]]) & 0x7fff) | if r[c::FLAGS] & 2 != 0 { 0x8000 } else { 0 }
                })
                .collect();
            w.set_cells(&v);
            // the map's features: a cell that holds a type number is the anchor of one (0xffff none, 0xfffe covered, 0xfffc/d void)
            let mut feats: Vec<FeatureRow> = Vec::new();
            for i in 0..n {
                let f = u16::from_le_bytes([src[i * c::SIZE + c::FEATURE], src[i * c::SIZE + c::FEATURE + 1]]);
                if f < 0xfffc {
                    let (cx, cz) = ((i % mw as usize) as u16, (i / mw as usize) as u16);
                    let mut row = FeatureRow { cell_x: cx, cell_z: cz, index: f, ..Default::default() };
                    // a type whose definition is a 3DO object (a wreck) draws as a model: the presentation reads the 3DO from the
                    // definition, so the row carries the position and a spot number
                    if let Some(ft) = ptr(m, block_base, ga(g::FEATURES)) {
                        let fa = ft + f as u32 * sim::layout::feature::SIZE as u32;
                        if (fa as usize) + 256 <= m.bytes.len() && f < 4096 {
                            let nm: String = (0..16).map(|k| m.r8(fa + sim::layout::feature::FILENAME as u32 + k)).take_while(|&b| b != 0).map(|b| (b as char).to_ascii_lowercase()).collect();
                            if !nm.is_empty() && MODEL_NAMES.with(|s| s.borrow().contains(&nm)) {
                                let (fx, fz) = (m.r16(fa + sim::layout::feature::FOOTPRINT_X as u32) as i32, m.r16(fa + sim::layout::feature::FOOTPRINT_Z as u32) as i32);
                                let h = src[i * c::SIZE + c::HEIGHT] as i32;
                                row.model = true;
                                row.pos = [(cx as i32 * 16 + fx * 8) << 16, h << 16, (cz as i32 * 16 + fz * 8) << 16];
                                row.spot = 0x800 | ((i % 2047) as u16 + 1);
                            }
                        }
                    }
                    feats.push(row);
                }
            }
            w.set_features(&feats);
        }
    }

    // the players
    for i in 0..10u32 {
        let active = m.r32(pa(i, p::ACTIVE)) != 0;
        let (mut side, mut color) = over.get(i as usize).copied().unwrap_or((0, i as u8));
        // PlayerInfo (`player.info`, a block pointer) holds the setup's side and colour
        if let Some(info) = ptr(m, block_base, pa(i, p::INFO)) {
            if (info as usize) + 185 <= m.bytes.len() && over.get(i as usize).is_none() {
                let (sd, co) = (m.r8(info + 149), m.r8(info + 150));
                if sd < 8 && co < 16 {
                    side = sd;
                    color = co;
                }
            }
        }
        let (first, n) = ranges[i as usize];
        let shown = i == viewer;
        w.set_player(
            i as usize,
            &PlayerRow {
                active,
                kind: if active { m.r8(pa(i, p::TYPE)) } else { 0 },
                side,
                color,
                allied: m.r8(pa(viewer, p::ALLIED) + i) != 0 || i == viewer,
                first_unit: first as u16,
                unit_slots: n,
                unit_count: counts[i as usize],
                metal: if shown { f32::from_bits(m.r32(pa(i, p::METAL))) } else { 0.0 },
                energy: if shown { f32::from_bits(m.r32(pa(i, p::ENERGY))) } else { 0.0 },
                metal_income: if shown { f32::from_bits(m.r32(pa(i, p::METAL_INCOME))) } else { 0.0 },
                metal_usage: if shown { f32::from_bits(m.r32(pa(i, p::METAL_USAGE))) } else { 0.0 },
                energy_income: if shown { f32::from_bits(m.r32(pa(i, p::ENERGY_INCOME))) } else { 0.0 },
                energy_usage: if shown { f32::from_bits(m.r32(pa(i, p::ENERGY_USAGE))) } else { 0.0 },
                share_metal: if shown { f32::from_bits(m.r32(pa(i, p::SHARE_METAL))) } else { 0.0 },
                share_energy: if shown { f32::from_bits(m.r32(pa(i, p::SHARE_ENERGY))) } else { 0.0 },
                // the readout refreshes when this changes; the sim leaves it 0, so it changes once a second here
                display_timer: if shown {
                    match m.r32(pa(i, p::DISPLAY_TIMER)) {
                        0 => m.r32(ga(g::TICKS)) / 30 + 1,
                        t => t,
                    }
                } else {
                    0
                },
                metal_capacity: f32::from_bits(m.r32(pa(i, p::METAL_CAPACITY))),
                energy_capacity: f32::from_bits(m.r32(pa(i, p::ENERGY_CAPACITY))),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hand_made_block() {
        let bb = 1048576u32;
        let mut sim = vec![0u8; 4 << 20];
        let ga = bb + 0x1000;
        let table = bb + 0x100000;
        {
            let mut m = Mem::new(&mut sim);
            m.w32(ga + g::WIDTH as u32, 128);
            m.w32(ga + g::HEIGHT as u32, 96);
            m.w32(ga + g::TICKS as u32, 7);
            m.w8(ga + g::SEA_LEVEL as u32, 40);
            m.w32(ga + g::UNITS as u32, table - bb);
            for i in 0..2u32 {
                let pa = ga + g::PLAYERS as u32 + i * p::SIZE as u32;
                m.w32(pa + p::ACTIVE as u32, 1);
                m.w8(pa + p::TYPE as u32, (i + 1) as u8);
                m.w32(pa + p::UNITS_BEGIN as u32, table - bb + (i * 500 + 1) * u::SIZE as u32);
                m.w32(pa + p::UNITS_END as u32, table - bb + (i * 500 + 500) * u::SIZE as u32);
                m.w32(pa + p::METAL as u32, 1000f32.to_bits());
                m.w32(pa + p::METAL_CAPACITY as u32, 1500f32.to_bits());
                let ua = table + (i * 500 + 1) * u::SIZE as u32;
                m.w16(ua + u::UNIT_DEF_INDEX as u32, 34);
                m.w16(ua + u::ID as u32, (i * 500 + 1) as u16);
                m.w8(ua + u::PLAYER_INDEX as u32, i as u8);
                m.w32(ua + u::FLAGS as u32, UNIT_ALIVE | 1 | 0x20 | 0x10);
                m.w32(ua + u::X_FRACTION as u32, 100 << 16);
                m.w32(ua + u::Z_FRACTION as u32, 200 << 16);
                m.w16(ua + u::HEALTH as u32, 3000);
            }
        }
        let mut pres = vec![0u8; VIEW_ADDR + VIEW_SIZE];
        {
            let mut m = Mem::new(&mut sim);
            let mut w = ViewWriter::new(&mut pres).unwrap();
            fill_view(&mut m, ga, bb, 0, &mut w);
        }
        let r32 = |o: usize| u32::from_le_bytes(pres[VIEW_ADDR + o..VIEW_ADDR + o + 4].try_into().unwrap());
        assert_eq!(r32(4), 7);
        assert_eq!(r32(20), 128);
        assert_eq!(r32(52), 2, "two units");
        assert_eq!(pres[VIEW_ADDR + 1144 + 5], 1 | 4 | 8, "own relation");
        assert_eq!(pres[VIEW_ADDR + 1144 + 84 + 5], 0, "enemy relation");
        assert_eq!(r32(1144 + 8) & 0x10, 0, "selection bit cleared");
        assert_eq!(r32(1144 + 20), 100 << 16);
        assert_eq!(r32(1144 + 84 + 8) & !3, UNIT_ALIVE, "enemy flags cut");
        assert_eq!(pres[VIEW_ADDR + 7493768], 2, "sight");
    }
}

thread_local! {
    /// Lower-case names of the feature definitions that are 3DO objects and not sprites (`objects3d/<name>.3do` with no
    /// `anims/<name>.gaf`): their rows are model rows.
    pub static MODEL_NAMES: std::cell::RefCell<std::collections::HashSet<String>> = std::cell::RefCell::new(std::collections::HashSet::new());
}
