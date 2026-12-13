//! A writer for the `PlayerView` record (interfaces/view.h, version 3.2) in the module's memory, with the byte offsets of
//! `presentation/src/view.rs`. Any `MatchSource` can use it: it has named setters for the header, the players and the units,
//! and leaves every other table at zero (no pieces, orders, features, projectiles, debris or messages).

/// The address of the view in the module's memory (presentation/src/lib.rs, `VIEW`).
pub const VIEW_ADDR: usize = 0x1410_0000;
/// `sizeof(PlayerView)`.
pub const VIEW_SIZE: usize = 17393816;

pub const MAX_PLAYERS: usize = 10;
/// 500 units a player and the pool's spare entry.
pub const MAX_UNITS: usize = 5001;
pub const MAX_GRID_CELLS: usize = 1048576;

const V_VERSION_MAJOR: usize = 0;
const V_VERSION_MINOR: usize = 2;
const V_TICK: usize = 4;
const V_VIEWER: usize = 8;
const V_CONTROLLER: usize = 9;
const V_GAME_TYPE: usize = 10;
const V_COMMANDER_DEATH: usize = 11;
const V_SIGHT_OPTIONS: usize = 12;
const V_MAX_UNITS: usize = 16;
const V_MAP_WIDTH: usize = 20;
const V_MAP_HEIGHT: usize = 24;
const V_GRID_WIDTH: usize = 28;
const V_GRID_HEIGHT: usize = 32;
const V_SEA_LEVEL: usize = 36;
const V_UNIT_COUNT: usize = 52;
const V_PLAYERS: usize = 104;
const V_ORDER_COUNT: usize = 60;
const V_PIECE_COUNT: usize = 56;
const V_PROJECTILE_COUNT: usize = 72;
const V_PIECES: usize = 421228;
const V_PROJECTILES: usize = 6792700;
const V_UNITS: usize = 1144;
const V_ORDERS: usize = 3042668;
const V_ORDER_FLAGS: usize = 8742716;
const V_CELL_COUNT: usize = 8542672;
const V_CELLS: usize = 9004860;
const MAX_ORDERS: usize = 65536;
const V_SIGHT: usize = 7493768;
const V_BASE_WIDTH: usize = 8542344;
const V_BASE_HEIGHT: usize = 8542348;
const V_PLAY_WIDTH: usize = 17393788;
const V_PLAY_HEIGHT: usize = 17393792;
const V_GAME_SPEED: usize = 17393796;
const V_EFF_SPEED: usize = 17393798;

const P_SIZE: usize = 104;
const U_SIZE: usize = 84;

/// ViewRelation bits.
pub const REL_OWN: u8 = 1;
pub const REL_ALLIED: u8 = 2;
pub const REL_CONTROLLED: u8 = 4;
pub const REL_SELECTABLE: u8 = 8;
/// ViewUnit.flags: the unit is alive.
pub const UNIT_ALIVE: u32 = 0x1000_0000;
/// ViewUnit.flags bits 0 and 1: the unit's mode, 1 on the ground, 2 in the air.
pub const UNIT_ON_GROUND: u32 = 1;
/// ViewUnit.flags: set on the units the controller may select (the sim's bit 0x20).
pub const UNIT_SELECTABLE: u32 = 0x20;

/// ViewSight states.
pub const SIGHT_IN_SIGHT: u8 = 2;

/// One player row (`ViewPlayer`).
#[derive(Clone, Debug, Default)]
pub struct PlayerRow {
    pub active: bool,
    /// 1 human on this machine, 2 computer, 3 a player of another machine.
    pub kind: u8,
    pub side: u8,
    pub color: u8,
    pub allied: bool,
    pub first_unit: u16,
    pub unit_slots: u32,
    pub unit_count: u16,
    pub metal: f32,
    pub energy: f32,
    pub metal_capacity: f32,
    pub energy_capacity: f32,
    /// Only the viewer's row has them.
    pub metal_income: f32,
    pub metal_usage: f32,
    pub energy_income: f32,
    pub energy_usage: f32,
    pub share_metal: f32,
    pub share_energy: f32,
    pub display_timer: u32,
}

/// One unit row (`ViewUnit`); the fields not named stay zero.
#[derive(Clone, Debug, Default)]
pub struct UnitRow {
    pub id: u16,
    pub def_index: u16,
    pub owner: u8,
    pub relation: u8,
    pub ground: bool,
    pub flags: u32,
    /// 16.16 fixed point; `y` is the height.
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// A 16-bit angle.
    pub heading: i16,
    pub health: i16,
    /// 1 when unstarted, 0 when finished.
    pub build_left: f32,
    pub immobile: bool,
    pub moved: bool,
    /// The kind of the first order, and the unit's rows in the order table (`set_orders`).
    pub order_kind: u8,
    pub first_order: u32,
    pub order_count: u32,
    pub first_piece: u32,
    pub piece_count: u32,
}

/// One posed piece of a unit's model (`ViewPiece`): the offset from the parent (16.16) and the three rotations.
#[derive(Clone, Copy, Debug, Default)]
pub struct PieceRow {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub rot: [i16; 3],
    pub shown: bool,
    /// ViewPieceFlags bits (2 cached, 4 shaded).
    pub cache_flags: u8,
}

/// One projectile in flight (`ViewProjectile`).
#[derive(Clone, Debug, Default)]
pub struct ProjectileRow {
    pub weapon_index: u16,
    pub owner: u8,
    pub attacker_owner: u8,
    pub pos: [i32; 3],
    pub start: [i32; 3],
    pub rot: [i16; 3],
    pub spin: i16,
    pub ground_y: i32,
    pub spawn_tick: u32,
    pub time: u32,
}

/// One queued order of a controller's unit (`ViewOrder`) and its flags word (`orderFlags`).
#[derive(Clone, Debug, Default)]
pub struct OrderRow {
    pub kind: u8,
    pub build_def_index: u16,
    /// The id of the target unit plus one, 0 for none.
    pub target: u16,
    pub count: u16,
    pub created: u32,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub flags: u32,
}

pub struct ViewWriter<'a> {
    m: &'a mut [u8],
}

impl<'a> ViewWriter<'a> {
    /// None when the memory does not hold the whole view region.
    pub fn new(mem: &'a mut [u8]) -> Option<ViewWriter<'a>> {
        if mem.len() < VIEW_ADDR + VIEW_SIZE {
            return None;
        }
        Some(ViewWriter { m: mem })
    }

    fn put(&mut self, off: usize, b: &[u8]) {
        let a = VIEW_ADDR + off;
        self.m[a..a + b.len()].copy_from_slice(b);
    }
    fn w8(&mut self, off: usize, v: u8) {
        self.m[VIEW_ADDR + off] = v;
    }
    fn w16(&mut self, off: usize, v: u16) {
        self.put(off, &v.to_le_bytes());
    }
    fn w32(&mut self, off: usize, v: u32) {
        self.put(off, &v.to_le_bytes());
    }
    fn wf(&mut self, off: usize, v: f32) {
        self.put(off, &v.to_le_bytes());
    }

    /// Zeroes the whole record (once, when a match starts; later frames rewrite only what changes).
    pub fn clear_all(&mut self) {
        self.m[VIEW_ADDR..VIEW_ADDR + VIEW_SIZE].fill(0);
    }

    pub fn set_version(&mut self, major: u16, minor: u16) {
        self.w16(V_VERSION_MAJOR, major);
        self.w16(V_VERSION_MINOR, minor);
    }
    pub fn set_tick(&mut self, tick: u32) {
        self.w32(V_TICK, tick);
    }
    pub fn set_viewer(&mut self, viewer: u8, controller: u8) {
        self.w8(V_VIEWER, viewer);
        self.w8(V_CONTROLLER, controller);
    }
    /// 1 campaign, 2 skirmish, 3 multiplayer.
    pub fn set_game_type(&mut self, t: u8) {
        self.w8(V_GAME_TYPE, t);
    }
    pub fn set_commander_death(&mut self, v: u8) {
        self.w8(V_COMMANDER_DEATH, v);
    }
    /// 0x1 mapping on, 0x2 line of sight on, 0x4 true line of sight.
    pub fn set_sight_options(&mut self, v: u16) {
        self.w16(V_SIGHT_OPTIONS, v);
    }
    pub fn set_max_units(&mut self, v: u16) {
        self.w16(V_MAX_UNITS, v);
    }
    /// The map's size in 16 pixel cells (the TNT header's width and height); the sight grid's in cells of 32 pixels; the map's
    /// full size in pixels (`base`) and the playable size (`play`).
    pub fn set_map(&mut self, cells_w: u32, cells_h: u32, grid_w: u32, grid_h: u32, base_w: u32, base_h: u32, play_w: u32, play_h: u32) {
        self.w32(V_MAP_WIDTH, cells_w);
        self.w32(V_MAP_HEIGHT, cells_h);
        self.w32(V_GRID_WIDTH, grid_w);
        self.w32(V_GRID_HEIGHT, grid_h);
        self.w32(V_BASE_WIDTH, base_w);
        self.w32(V_BASE_HEIGHT, base_h);
        self.w32(V_PLAY_WIDTH, play_w);
        self.w32(V_PLAY_HEIGHT, play_h);
    }
    pub fn set_sea_level(&mut self, v: i32) {
        self.w32(V_SEA_LEVEL, v as u32);
    }
    /// The game speed in ticks a second, and the effective one.
    pub fn set_speed(&mut self, game: u16, effective: u16) {
        self.w16(V_GAME_SPEED, game);
        self.w16(V_EFF_SPEED, effective);
    }
    /// Fills the first `w * h` cells of the sight grid with one `ViewSight` state.
    pub fn fill_sight(&mut self, w: usize, h: usize, state: u8) {
        let n = (w * h).min(MAX_GRID_CELLS);
        let a = VIEW_ADDR + V_SIGHT;
        self.m[a..a + n].fill(state);
    }

    pub fn set_player(&mut self, i: usize, p: &PlayerRow) {
        if i >= MAX_PLAYERS {
            return;
        }
        let o = V_PLAYERS + i * P_SIZE;
        self.m[VIEW_ADDR + o..VIEW_ADDR + o + P_SIZE].fill(0);
        self.w8(o, p.active as u8);
        self.w8(o + 1, p.kind);
        self.w8(o + 2, p.side);
        self.w8(o + 3, p.color);
        self.w8(o + 4, p.allied as u8);
        self.w16(o + 20, p.unit_count);
        self.w16(o + 22, p.first_unit);
        self.wf(o + 24, p.metal);
        self.wf(o + 28, p.energy);
        self.wf(o + 32, p.metal_capacity);
        self.wf(o + 36, p.energy_capacity);
        self.wf(o + 40, p.metal_income);
        self.wf(o + 44, p.metal_usage);
        self.wf(o + 48, p.energy_income);
        self.wf(o + 52, p.energy_usage);
        self.wf(o + 56, p.share_metal);
        self.wf(o + 60, p.share_energy);
        self.w32(o + 64, p.display_timer);
        self.w32(o + 68, p.unit_slots);
    }

    /// Writes the unit rows, which must be in ascending id order, and the count.
    pub fn set_units(&mut self, rows: &[UnitRow]) {
        let n = rows.len().min(MAX_UNITS);
        for (i, u) in rows.iter().take(n).enumerate() {
            let o = V_UNITS + i * U_SIZE;
            self.m[VIEW_ADDR + o..VIEW_ADDR + o + U_SIZE].fill(0);
            self.w16(o, u.id);
            self.w16(o + 2, u.def_index);
            self.w8(o + 4, u.owner);
            self.w8(o + 5, u.relation);
            self.w8(o + 7, u.ground as u8);
            self.w32(o + 8, u.flags);
            self.w8(o + 15, u.order_kind);
            self.w8(o + 19, u.immobile as u8);
            self.w32(o + 48, u.first_piece);
            self.w32(o + 52, u.piece_count);
            self.w32(o + 56, u.first_order);
            self.w32(o + 60, u.order_count);
            self.w32(o + 20, u.x as u32);
            self.w32(o + 24, u.y as u32);
            self.w32(o + 28, u.z as u32);
            self.w16(o + 32, u.heading as u16);
            self.w16(o + 36, u.health as u16);
            self.wf(o + 40, u.build_left);
            self.w8(o + 81, u.moved as u8);
        }
        self.w32(V_UNIT_COUNT, n as u32);
    }

    /// Writes the order table and its flags words.
    pub fn set_orders(&mut self, rows: &[OrderRow]) {
        let n = rows.len().min(MAX_ORDERS);
        for (i, r) in rows.iter().take(n).enumerate() {
            let o = V_ORDERS + i * 24;
            self.w8(o, r.kind);
            self.w8(o + 1, 0);
            self.w16(o + 2, r.build_def_index);
            self.w16(o + 4, r.target);
            self.w16(o + 6, r.count);
            self.w32(o + 8, r.created);
            self.w32(o + 12, r.x as u32);
            self.w32(o + 16, r.y as u32);
            self.w32(o + 20, r.z as u32);
            self.w32(V_ORDER_FLAGS + 4 * i, r.flags);
        }
        self.w32(V_ORDER_COUNT, n as u32);
    }

    /// Writes the occupancy cells (`cellCount` entries, each the unit id in the low 15 bits and `0x8000` for the flag).
    pub fn set_cells(&mut self, cells: &[u16]) {
        let n = cells.len().min(4194304);
        let a = VIEW_ADDR + V_CELLS;
        for (i, c) in cells.iter().take(n).enumerate() {
            self.m[a + 2 * i..a + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
        }
        self.w32(V_CELL_COUNT, n as u32);
    }

    /// Writes the pieces of the units (rows in the order of the units' `firstPiece`).
    pub fn set_pieces(&mut self, rows: &[PieceRow]) {
        let n = rows.len().min(131072);
        for (i, r) in rows.iter().take(n).enumerate() {
            let o = V_PIECES + i * 20;
            self.w32(o, r.x as u32);
            self.w32(o + 4, r.y as u32);
            self.w32(o + 8, r.z as u32);
            self.w16(o + 12, r.rot[0] as u16);
            self.w16(o + 14, r.rot[1] as u16);
            self.w16(o + 16, r.rot[2] as u16);
            self.w8(o + 18, r.shown as u8);
            self.w8(o + 19, r.cache_flags);
        }
        self.w32(V_PIECE_COUNT, n as u32);
    }

    /// Writes the projectiles in flight (at most 300).
    pub fn set_projectiles(&mut self, rows: &[ProjectileRow]) {
        let n = rows.len().min(300);
        for (i, r) in rows.iter().take(n).enumerate() {
            let o = V_PROJECTILES + i * 48;
            self.w16(o, r.weapon_index);
            self.w8(o + 2, r.owner);
            self.w8(o + 3, r.attacker_owner);
            for k in 0..3 {
                self.w32(o + 4 + 4 * k, r.pos[k] as u32);
                self.w32(o + 16 + 4 * k, r.start[k] as u32);
                self.w16(o + 28 + 2 * k, r.rot[k] as u16);
            }
            self.w16(o + 34, r.spin as u16);
            self.w32(o + 36, r.ground_y as u32);
            self.w32(o + 40, r.spawn_tick);
            self.w32(o + 44, r.time);
        }
        self.w32(V_PROJECTILE_COUNT, n as u32);
    }
}

/// One feature of the map (`ViewFeature`, 32 bytes): the anchor cell, the definition, a sprite feature (`model` 0, `drawn` 1).
#[derive(Clone, Copy, Debug, Default)]
pub struct FeatureRow {
    pub cell_x: u16,
    pub cell_z: u16,
    pub index: u16,
    /// A 3DO feature (a wreck): its model position (16.16) and the spot number; `model` 1 in the row.
    pub model: bool,
    pub pos: [i32; 3],
    pub spot: u16,
}

impl<'a> ViewWriter<'a> {
    /// Writes the features, in the order of their anchor cells.
    pub fn set_features(&mut self, rows: &[FeatureRow]) {
        const V_FEATURES: usize = 4695548;
        let n = rows.len().min(65536);
        for (i, r) in rows.iter().take(n).enumerate() {
            let o = V_FEATURES + i * 32;
            self.m[VIEW_ADDR + o..VIEW_ADDR + o + 32].fill(0);
            self.w16(o, r.cell_x);
            self.w16(o + 2, r.cell_z);
            self.w16(o + 4, r.index);
            self.w8(o + 10, r.model as u8);
            self.w8(o + 11, 1);
            if r.model {
                for k in 0..3 {
                    self.w32(o + 12 + 4 * k, r.pos[k] as u32);
                }
                self.w16(o + 30, r.spot);
            }
        }
        self.w32(68, n as u32);
    }
}

/// One debris or explosion record (`ViewDebris`, 44 bytes).
#[derive(Clone, Debug, Default)]
pub struct DebrisRow {
    pub sprite: u16,
    pub frame: u16,
    pub shadow_sprite: u16,
    pub shadow_frame: u16,
    pub first_vertex: u32,
    pub vertex_count: u32,
    pub first_face: u32,
    pub face_count: u32,
    pub pos: [i32; 3],
    pub rot: [i16; 3],
}

/// One model piece blown off a unit (`ViewExplodedPiece`, 40 bytes); the host draws it from the model's piece, so no geometry.
#[derive(Clone, Debug, Default)]
pub struct ExplodedRow {
    pub owner: u8,
    pub trail: u8,
    pub piece: u16,
    pub pos: [i32; 3],
    pub rot: [i16; 3],
    pub unit_def: u16,
}

/// One face of a shard (`ViewDebrisFace`, 16 bytes).
#[derive(Clone, Copy, Debug, Default)]
pub struct FaceRow {
    pub first_index: u32,
    pub index_count: u16,
    /// 0 none, 1 filled, 2 textured.
    pub kind: u8,
    pub colour: u32,
    pub texture: u16,
    pub frame: u16,
}

impl<'a> ViewWriter<'a> {
    /// Writes the debris, the exploded pieces and the geometry tables the debris rows point into.
    pub fn set_explosions(&mut self, debris: &[DebrisRow], exploded: &[ExplodedRow], verts: &[[i32; 3]], faces: &[FaceRow], indices: &[u16], textures: &[[u8; 32]]) {
        const V_DEBRIS: usize = 6807100;
        const V_EXPLODED: usize = 6820300;
        const V_VERTS: usize = 6824300;
        const V_FACES: usize = 6953096;
        const V_INDICES: usize = 7215240;
        const V_TEXTURES: usize = 7346312;
        let nd = debris.len().min(300);
        for (i, d) in debris.iter().take(nd).enumerate() {
            let o = V_DEBRIS + i * 44;
            self.m[VIEW_ADDR + o..VIEW_ADDR + o + 44].fill(0);
            self.w16(o, d.sprite);
            self.w16(o + 2, d.frame);
            self.w16(o + 4, d.shadow_sprite);
            self.w16(o + 6, d.shadow_frame);
            self.w32(o + 8, d.first_vertex);
            self.w32(o + 12, d.vertex_count);
            self.w32(o + 16, d.first_face);
            self.w32(o + 20, d.face_count);
            for k in 0..3 {
                self.w32(o + 24 + 4 * k, d.pos[k] as u32);
                self.w16(o + 36 + 2 * k, d.rot[k] as u16);
            }
        }
        self.w32(76, nd as u32);
        let ne = exploded.len().min(100);
        for (i, x) in exploded.iter().take(ne).enumerate() {
            let o = V_EXPLODED + i * 40;
            self.m[VIEW_ADDR + o..VIEW_ADDR + o + 40].fill(0);
            self.w8(o, x.owner);
            self.w8(o + 1, x.trail);
            self.w16(o + 2, x.piece);
            for k in 0..3 {
                self.w32(o + 20 + 4 * k, x.pos[k] as u32);
                self.w16(o + 32 + 2 * k, x.rot[k] as u16);
            }
            self.w16(o + 38, x.unit_def);
        }
        self.w32(80, ne as u32);
        let nv = verts.len().min(10733);
        for (i, v) in verts.iter().take(nv).enumerate() {
            for k in 0..3 {
                self.w32(V_VERTS + i * 12 + 4 * k, v[k] as u32);
            }
        }
        self.w32(84, nv as u32);
        let nf = faces.len().min(16384);
        for (i, f) in faces.iter().take(nf).enumerate() {
            let o = V_FACES + i * 16;
            self.w32(o, f.first_index);
            self.w16(o + 4, f.index_count);
            self.w8(o + 6, f.kind);
            self.w8(o + 7, 0);
            self.w32(o + 8, f.colour);
            self.w16(o + 12, f.texture);
            self.w16(o + 14, f.frame);
        }
        self.w32(88, nf as u32);
        let ni = indices.len().min(65536);
        for (i, x) in indices.iter().take(ni).enumerate() {
            self.w16(V_INDICES + 2 * i, *x);
        }
        self.w32(92, ni as u32);
        let nt = textures.len().min(1024);
        for (i, t) in textures.iter().take(nt).enumerate() {
            self.put(V_TEXTURES + 32 * i, t);
        }
        self.w32(96, nt as u32);
    }
}
