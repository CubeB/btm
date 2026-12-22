//! The layout of `PlayerView` (interfaces/view.h, version 3.0) as byte offsets from the base of the view region.
//! Generated from the header's layout; every struct's size and field offsets are constants here.

#![allow(dead_code)]
use crate::mem::*;

pub const V_VERSION_MAJOR: usize = 0;
pub const V_VERSION_MINOR: usize = 2;
pub const V_TICK: usize = 4;
pub const V_VIEWER: usize = 8;
pub const V_CONTROLLER: usize = 9;
pub const V_GAME_TYPE: usize = 10;
pub const V_COMMANDER_DEATH: usize = 11;
pub const V_SIGHT_OPTIONS: usize = 12;
pub const V_END_FLAGS: usize = 14;
pub const V_MAX_UNITS: usize = 16;
pub const V_TRUNCATED: usize = 18;
pub const V_MAP_WIDTH: usize = 20;
pub const V_MAP_HEIGHT: usize = 24;
pub const V_GRID_WIDTH: usize = 28;
pub const V_GRID_HEIGHT: usize = 32;
pub const V_SEA_LEVEL: usize = 36;
pub const V_WIND_X: usize = 40;
pub const V_WIND_Z: usize = 44;
pub const V_GRAVITY: usize = 48;
pub const V_UNIT_COUNT: usize = 52;
pub const V_PIECE_COUNT: usize = 56;
pub const V_ORDER_COUNT: usize = 60;
pub const V_BLIP_COUNT: usize = 64;
pub const V_FEATURE_COUNT: usize = 68;
pub const V_PROJECTILE_COUNT: usize = 72;
pub const V_DEBRIS_COUNT: usize = 76;
pub const V_EXPLODED_PIECE_COUNT: usize = 80;
pub const V_DEBRIS_VERTEX_COUNT: usize = 84;
pub const V_DEBRIS_FACE_COUNT: usize = 88;
pub const V_DEBRIS_INDEX_COUNT: usize = 92;
pub const V_TEXTURE_COUNT: usize = 96;
pub const V_MESSAGE_COUNT: usize = 100;
pub const V_PLAYERS: usize = 104;
pub const V_FEATURES: usize = 4695548;
pub const V_PROJECTILES: usize = 6792700;
pub const V_DEBRIS: usize = 6807100;
pub const V_EXPLODED_PIECES: usize = 6820300;
pub const V_DEBRIS_VERTICES: usize = 6824300;
pub const V_DEBRIS_FACES: usize = 6953096;
pub const V_DEBRIS_INDICES: usize = 7215240;
pub const V_TEXTURES: usize = 7346312;
pub const V_MESSAGES: usize = 7379080;
pub const V_SIGHT: usize = 7493768;
pub const V_BASE_WIDTH: usize = 8542344;
pub const V_BASE_HEIGHT: usize = 8542348;
pub const V_PLAYER_NAMES: usize = 8542352;
pub const V_CELL_COUNT: usize = 8542672;
pub const V_CELLS: usize = 9004860;
pub const V_CHAT_NAMES: usize = 17393468;
pub const V_PLAY_WIDTH: usize = 17393788;
pub const V_PLAY_HEIGHT: usize = 17393792;
pub const V_FOLLOW_SHOT: usize = 17393800;
pub const V_FOLLOW_HOLD: usize = 17393802;
pub const V_FOLLOW_X: usize = 17393804;
pub const V_FOLLOW_Y: usize = 17393808;
pub const V_FOLLOW_Z: usize = 17393812;
pub const V_GAME_SPEED: usize = 17393796;
pub const V_EFF_SPEED: usize = 17393798;

pub const P_SIZE: usize = 104;
pub const P_ACTIVE: usize = 0;
pub const P_TYPE: usize = 1;
pub const P_SIDE: usize = 2;
pub const P_COLOR: usize = 3;
pub const P_ALLIED: usize = 4;
pub const P_WATCHING: usize = 5;
pub const P_RANK: usize = 6;
pub const P_RESERVED: usize = 7;
pub const P_KILLS: usize = 8;
pub const P_LOSSES: usize = 10;
pub const P_COMMANDER_KILLS: usize = 12;
pub const P_COMMANDER_LOSSES: usize = 14;
pub const P_UNITS_CREATED: usize = 16;
pub const P_UNIT_COUNT: usize = 20;
pub const P_FIRST_UNIT: usize = 22;
pub const P_METAL: usize = 24;
pub const P_ENERGY: usize = 28;
pub const P_METAL_CAPACITY: usize = 32;
pub const P_ENERGY_CAPACITY: usize = 36;
pub const P_METAL_INCOME: usize = 40;
pub const P_METAL_USAGE: usize = 44;
pub const P_ENERGY_INCOME: usize = 48;
pub const P_ENERGY_USAGE: usize = 52;
pub const P_SHARE_METAL: usize = 56;
pub const P_SHARE_ENERGY: usize = 60;
pub const P_DISPLAY_TIMER: usize = 64;
pub const P_UNIT_SLOTS: usize = 68;
pub const P_TOTAL_METAL_PRODUCED: usize = 72;
pub const P_TOTAL_ENERGY_PRODUCED: usize = 80;
pub const P_METAL_WASTED: usize = 88;
pub const P_ENERGY_WASTED: usize = 96;

pub const U_SIZE: usize = 84;
pub const U_ID: usize = 0;
pub const U_UNIT_DEF_INDEX: usize = 2;
pub const U_OWNER: usize = 4;
pub const U_RELATION: usize = 5;
pub const U_GROUP: usize = 6;
pub const U_GROUND: usize = 7;
pub const U_FLAGS: usize = 8;
pub const U_ACTIVATE_FLAGS: usize = 12;
pub const U_RECENTLY_DAMAGED: usize = 13;
pub const U_WEAPON_BUILD: usize = 14;
pub const U_ORDER_KIND: usize = 15;
pub const U_MOVE_ORDER: usize = 16;
pub const U_FIRE_ORDER: usize = 17;
pub const U_CLOAK_ORDER: usize = 18;
pub const U_IMMOBILE: usize = 19;
pub const U_X: usize = 20;
pub const U_Y: usize = 24;
pub const U_Z: usize = 28;
pub const U_HEADING: usize = 32;
pub const U_PITCH: usize = 34;
pub const U_HEALTH: usize = 36;
pub const U_KILL_COUNT: usize = 38;
pub const U_BUILD_LEFT: usize = 40;
pub const U_CARRIER: usize = 44;
pub const U_FIRST_PIECE: usize = 48;
pub const U_PIECE_COUNT: usize = 52;
pub const U_FIRST_ORDER: usize = 56;
pub const U_ORDER_COUNT: usize = 60;
pub const U_METAL_MAKE: usize = 64;
pub const U_METAL_USE: usize = 68;
pub const U_ENERGY_MAKE: usize = 72;
pub const U_ENERGY_USE: usize = 76;
pub const U_STOCKPILE: usize = 80;
pub const U_MOVED: usize = 81;
pub const U_BANK: usize = 82;

pub const PC_SIZE: usize = 20;
pub const PC_X: usize = 0;
pub const PC_Y: usize = 4;
pub const PC_Z: usize = 8;
pub const PC_ROT_X: usize = 12;
pub const PC_ROT_Y: usize = 14;
pub const PC_ROT_Z: usize = 16;
pub const PC_SHOWN: usize = 18;
pub const PC_CACHE_FLAGS: usize = 19;

pub const O_SIZE: usize = 24;
pub const O_KIND: usize = 0;
pub const O_RESERVED: usize = 1;
pub const O_BUILD_DEF_INDEX: usize = 2;
pub const O_TARGET: usize = 4;
pub const O_COUNT: usize = 6;
pub const O_CREATED: usize = 8;
pub const O_X: usize = 12;
pub const O_Y: usize = 16;
pub const O_Z: usize = 20;

pub const F_SIZE: usize = 32;
pub const F_CELL_X: usize = 0;
pub const F_CELL_Z: usize = 2;
pub const F_FEATURE_INDEX: usize = 4;
pub const F_FRAME: usize = 6;
pub const F_SHADOW_FRAME: usize = 8;
pub const F_MODEL: usize = 10;
pub const F_DRAWN: usize = 11;
pub const F_X: usize = 12;
pub const F_Y: usize = 16;
pub const F_Z: usize = 20;
pub const F_ROT_X: usize = 24;
pub const F_ROT_Y: usize = 26;
pub const F_ROT_Z: usize = 28;
pub const F_SPOT: usize = 30;

pub const PJ_SIZE: usize = 48;
pub const PJ_WEAPON_INDEX: usize = 0;
pub const PJ_OWNER: usize = 2;
pub const PJ_ATTACKER_OWNER: usize = 3;
pub const PJ_X: usize = 4;
pub const PJ_Y: usize = 8;
pub const PJ_Z: usize = 12;
pub const PJ_START_X: usize = 16;
pub const PJ_START_Y: usize = 20;
pub const PJ_START_Z: usize = 24;
pub const PJ_ROT_X: usize = 28;
pub const PJ_ROT_Y: usize = 30;
pub const PJ_ROT_Z: usize = 32;
pub const PJ_PROPELLER_SPIN: usize = 34;
pub const PJ_GROUND_Y: usize = 36;
pub const PJ_SPAWN_TICK: usize = 40;
pub const PJ_TIME: usize = 44;

pub const D_SIZE: usize = 44;
pub const D_SPRITE: usize = 0;
pub const D_FRAME: usize = 2;
pub const D_SHADOW_SPRITE: usize = 4;
pub const D_SHADOW_FRAME: usize = 6;
pub const D_FIRST_VERTEX: usize = 8;
pub const D_VERTEX_COUNT: usize = 12;
pub const D_FIRST_FACE: usize = 16;
pub const D_FACE_COUNT: usize = 20;
pub const D_X: usize = 24;
pub const D_Y: usize = 28;
pub const D_Z: usize = 32;
pub const D_ROT_X: usize = 36;
pub const D_ROT_Y: usize = 38;
pub const D_ROT_Z: usize = 40;
pub const D_RESERVED2: usize = 42;

pub const X_SIZE: usize = 40;
pub const X_OWNER: usize = 0;
pub const X_TRAIL: usize = 1;
pub const X_PIECE: usize = 2;
pub const X_FIRST_VERTEX: usize = 4;
pub const X_VERTEX_COUNT: usize = 8;
pub const X_FIRST_FACE: usize = 12;
pub const X_FACE_COUNT: usize = 16;
pub const X_X: usize = 20;
pub const X_Y: usize = 24;
pub const X_Z: usize = 28;
pub const X_ROT_X: usize = 32;
pub const X_ROT_Y: usize = 34;
pub const X_ROT_Z: usize = 36;
pub const X_UNIT_DEF_INDEX: usize = 38;

pub const FC_SIZE: usize = 16;
pub const FC_FIRST_INDEX: usize = 0;
pub const FC_INDEX_COUNT: usize = 4;
pub const FC_KIND: usize = 6;
pub const FC_RESERVED: usize = 7;
pub const FC_COLOUR: usize = 8;
pub const FC_TEXTURE: usize = 12;
pub const FC_FRAME: usize = 14;

pub const UM_SIZE: usize = 40;
pub const UM_WEAPONS: usize = 0;
pub const UM_NEXT_CARGO: usize = 24;
pub const UM_RESERVED: usize = 26;
pub const UM_RESERVED2: usize = 28;
pub const UM_RESERVED3: usize = 30;
pub const UM_FIRST_ORDER2: usize = 32;
pub const UM_ORDER_COUNT2: usize = 36;

pub const M_SIZE: usize = 28;
pub const M_KIND: usize = 0;
pub const M_FLAGS: usize = 2;
pub const M_ARGS: usize = 4;

pub const B_SIZE: usize = 16;
pub const B_ID: usize = 0;
pub const B_OWNER: usize = 2;
pub const B_FLAGS: usize = 3;
pub const B_X: usize = 4;
pub const B_Y: usize = 8;
pub const B_Z: usize = 12;

pub const VIEW_UNIT_ALIVE: u32 = 0x1000_0000;
pub const VIEW_UNIT_DYING: u32 = 0x4000;

/// The address of the view (0 when no match is loaded).
#[inline(always)]
pub fn view() -> usize {
    g().view
}

/// The view of the latest frame that had one, 0 before any (what the events of a view-less frame read, 4.D.1).
#[inline(always)]
pub fn latest_view() -> usize {
    g().last_view
}

// The tables that grow with the match's unit limit (engine-play spec 4.14). In a match of the kit's limits, 500 units a player at most,
// they are the arrays of the `PlayerView`. In a larger one the record after the `PlayerView` says where they are and how many rows they
// hold; `locate` reads it in each frame that has a view.
const STOCK_UNITS: usize = 1144;
const STOCK_PIECES: usize = 421228;
const STOCK_ORDERS: usize = 3042668;
const STOCK_BLIPS: usize = 4615532;
const STOCK_UNITS_MORE: usize = 8542676;
const STOCK_ORDER_FLAGS: usize = 8742716;
const STOCK_UNIT_ROWS: usize = 5001;
const STOCK_PIECE_ROWS: usize = 131072;
const STOCK_ORDER_ROWS: usize = 65536;
pub static mut V_UNITS: usize = STOCK_UNITS;
pub static mut V_PIECES: usize = STOCK_PIECES;
pub static mut V_ORDERS: usize = STOCK_ORDERS;
pub static mut V_BLIPS: usize = STOCK_BLIPS;
pub static mut V_UNITS_MORE: usize = STOCK_UNITS_MORE;
pub static mut V_ORDER_FLAGS: usize = STOCK_ORDER_FLAGS;
/// The rows the table of units and the table of blips hold.
pub static mut V_UNIT_ROWS: usize = STOCK_UNIT_ROWS;
/// The rows the table of pieces holds.
pub static mut V_PIECE_ROWS: usize = STOCK_PIECE_ROWS;
/// The rows the table of orders holds.
pub static mut V_ORDER_ROWS: usize = STOCK_ORDER_ROWS;

const RECORD: usize = 17393816; // the size of the `PlayerView`
const MARK: u32 = 0x4c42_5456;

#[inline(never)]
pub unsafe fn locate(v: usize) {
    let r = |i: usize| crate::mem::r32(v + RECORD + 4 * i) as usize;
    // a host of the kit's limits puts nothing after the `PlayerView`: its memory there is not read as a record
    if crate::mem::r16(v + V_MAX_UNITS) > 500 && r(0) == MARK as usize {
        (V_UNIT_ROWS, V_PIECE_ROWS, V_ORDER_ROWS) = (r(1), r(2), r(3));
        (V_UNITS, V_PIECES, V_ORDERS) = (r(4), r(5), r(6));
        (V_BLIPS, V_UNITS_MORE, V_ORDER_FLAGS) = (r(7), r(8), r(9));
    } else {
        (V_UNIT_ROWS, V_PIECE_ROWS, V_ORDER_ROWS) = (STOCK_UNIT_ROWS, STOCK_PIECE_ROWS, STOCK_ORDER_ROWS);
        (V_UNITS, V_PIECES, V_ORDERS) = (STOCK_UNITS, STOCK_PIECES, STOCK_ORDERS);
        (V_BLIPS, V_UNITS_MORE, V_ORDER_FLAGS) = (STOCK_BLIPS, STOCK_UNITS_MORE, STOCK_ORDER_FLAGS);
    }
}
