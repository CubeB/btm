//! The entry's imports and the effects and sim events a run publishes.

use crate::mem::*;

#[link(wasm_import_module = "economy")]
extern "C" {
    #[link_name = "RequestGranted"]
    pub fn request_granted(u: u32, resources: u32) -> i32;
}

#[link(wasm_import_module = "movement")]
extern "C" {
    #[link_name = "NewPathOrderAt"]
    pub fn new_path_order_at(o: i32, p: u32) -> i32;
    #[link_name = "NewPathOrderToUnit"]
    pub fn new_path_order_to_unit(o: i32, t: u32) -> i32;
    #[link_name = "NewPathOrderToUnitAt"]
    pub fn new_path_order_to_unit_at(o: i32, t: u32, p: u32) -> i32;
    #[link_name = "NewPathOrderToUnitAtAngle"]
    pub fn new_path_order_to_unit_at_angle(o: i32, t: u32, a: i32) -> i32;
    #[link_name = "NewAirManeuverOrder"]
    pub fn new_air_maneuver_order(o: i32, p: u32, v: u32) -> i32;
    #[link_name = "NewApproachRadius"]
    pub fn new_approach_radius(o: i32, x: i32, z: i32, r: i32) -> i32;
    #[link_name = "NewRingApproach"]
    pub fn new_ring_approach(o: i32, x: i32, z: i32, r1: i32, r2: i32) -> i32;
    #[link_name = "NewPointMarker"]
    pub fn new_point_marker(o: i32, cell: u32, size: u32) -> i32;
    #[link_name = "UnitTarget"]
    pub fn unit_target(u: u32) -> i32;
}

#[link(wasm_import_module = "units")]
extern "C" {
    #[link_name = "CreateUnit"]
    pub fn create_unit(p: i32, t: i32, pos: u32, a: i32, b: i32, c: i32) -> u32;
    #[link_name = "FindUnitTypeId"]
    pub fn find_unit_type_id(name: u32) -> i32;
    #[link_name = "AddBuildProgress"]
    pub fn add_build_progress(u: u32, v: u32, a: f32) -> i32;
    #[link_name = "AddRepairProgress"]
    pub fn add_repair_progress(u: u32, v: u32, a: f32) -> i32;
    #[link_name = "CanLoad"]
    pub fn can_load(u: u32, v: u32) -> i32;
    #[link_name = "CanReclaim"]
    pub fn can_reclaim(u: u32, v: u32) -> i32;
    #[link_name = "CanRepair"]
    pub fn can_repair(u: u32, v: u32) -> i32;
    #[link_name = "GetFactoriesInRadius"]
    pub fn get_factories_in_radius(p: i32, pos: u32, r: i32, buf: u32, cap: i32) -> i32;
    #[link_name = "UnitRefInit"]
    pub fn unit_ref_init(l: u32, t: u32, z: u32);
    #[link_name = "UnitRefSetUnit"]
    pub fn unit_ref_set_unit(l: u32, t: u32);
    #[link_name = "UnitRefGet"]
    pub fn unit_ref_get(l: u32) -> u32;
    #[link_name = "UnitRefSetValue"]
    pub fn unit_ref_set_value(l: u32, v: u32);
}

#[link(wasm_import_module = "scripts")]
extern "C" {
    #[link_name = "QueryScript"]
    pub fn query_script(s: u32, name: u32, a: u32, b: u32, c: u32, d: u32) -> i32;
    #[link_name = "FindScript"]
    pub fn find_script(s: u32, name: u32) -> i32;
    #[link_name = "GetPieceOffset"]
    pub fn get_piece_offset(u: u32, p: i32, out: u32);
    #[link_name = "GetPiecePosition"]
    pub fn get_piece_position(u: u32, p: i32, out: u32);
    #[link_name = "GetNanoPiecePosition"]
    pub fn get_nano_piece_position(n: u32, out: u32);
}

#[link(wasm_import_module = "weapons")]
extern "C" {
    #[link_name = "GetWeaponRange"]
    pub fn get_weapon_range(u: u32, w: i32) -> i32;
    #[link_name = "WeaponCanReachUnit"]
    pub fn weapon_can_reach_unit(u: u32, v: u32, w: i32) -> i32;
}

#[link(wasm_import_module = "map")]
extern "C" {
    #[link_name = "PickRandomReclaimableResourcesInRadius"]
    pub fn pick_random_reclaimable(p: u32, r: i32, e: u32, e_amount: u32, m: u32, m_amount: u32) -> i32;
    #[link_name = "UnitsInRange"]
    pub fn units_in_range(p: u32, r: i32, skip: i32, ids: u32, cap: i32) -> i32;
    #[link_name = "CanPlaceUnitFootprint"]
    pub fn can_place_unit_footprint(def: u32, a: i32, cell: u32, b: i32) -> i32;
    #[link_name = "SnapWorldPosToFootprint"]
    pub fn snap_world_pos_to_footprint(def: u32, p: u32);
    #[link_name = "CanPlaceFootprintAt"]
    pub fn can_place_footprint_at(u: u32, p: u32) -> i32;
    #[link_name = "IsPadSlotFree"]
    pub fn is_pad_slot_free(h: u32, s: i32) -> i32;
    #[link_name = "GetGroundHeight"]
    pub fn get_ground_height(p: u32) -> i32;
}

#[link(wasm_import_module = "network")]
extern "C" {
    #[link_name = "SendFeatureReclaimed"]
    pub fn send_feature_reclaimed(u: u32, x: i32, z: i32);
    #[link_name = "SendScriptCall"]
    pub fn send_script_call(u: u32, i: i32, a: i32, b: i32, c: i32, d: i32, e: i32) -> i32;
    #[link_name = "SendScriptCallByName"]
    pub fn send_script_call_by_name(u: u32, name: u32, a: i32, b: i32, c: i32, d: i32, e: i32) -> i32;
}

#[link(wasm_import_module = "los_radar")]
extern "C" {
    #[link_name = "GetMapCellAtPosition"]
    pub fn get_map_cell_at_position(p: u32) -> u32;
    #[link_name = "GetOriginCellAtPosition"]
    pub fn get_origin_cell_at_position(p: u32) -> u32;
    #[link_name = "GetVisibleEnemiesInRadius"]
    pub fn get_visible_enemies_in_radius(p: i32, pos: u32, r: i32, f: i32, buf: u32, cap: i32) -> i32;
}

#[link(wasm_import_module = "features")]
extern "C" {
    #[link_name = "GetCellFeature"]
    pub fn get_cell_feature(c: u32) -> i32;
    #[link_name = "FindFeatureAtPos"]
    pub fn find_feature_at_pos(p: u32, cell: u32, size: u32) -> i32;
}

#[link(wasm_import_module = "targeting")]
extern "C" {
    #[link_name = "GetWeaponTargetUnit"]
    pub fn get_weapon_target_unit(u: u32, w: i32) -> u32;
    #[link_name = "FindBestTargetIfFireAtWill"]
    pub fn find_best_target_if_fire_at_will(u: u32) -> u32;
    #[link_name = "ChooseWeapon"]
    pub fn choose_weapon(u: u32) -> i32;
}

#[link(wasm_import_module = "mission")]
extern "C" {
    #[link_name = "GetGameType"]
    pub fn get_game_type() -> i32;
    #[link_name = "GetMissionParams"]
    pub fn get_mission_params(p: u32);
}

#[link(wasm_import_module = "services")]
extern "C" {
    #[link_name = "RandomInt"]
    pub fn random_int(n: i32) -> i32;
    #[link_name = "SimAlloc"]
    pub fn sim_alloc(n: i32) -> u32;
    #[link_name = "SimFree"]
    pub fn sim_free(p: u32);
    #[link_name = "LoadAlloc"]
    pub fn load_alloc(n: i32) -> u32;
    #[link_name = "RecordSimEvent"]
    pub fn record_sim_event(kind: i32, flags: i32, args: u32, n: i32);
    #[link_name = "Emit"]
    pub fn emit(p: u32, n: i32);
}

// ---- publishes ----

#[inline(always)]
fn pub_words<const N: usize>(w: &[u32; N]) {
    unsafe { emit(w.as_ptr() as u32, (N * 4) as i32) }
}

pub fn clear_net_dirty(u: u32, mask: u32) {
    pub_words(&[314, off(u), mask]);
}
pub fn t_clear(u: u32, w: u32) {
    pub_words(&[98, off(u), w]);
}
pub fn t_set_unit(u: u32, w: u32, v: u32) {
    pub_words(&[96, off(u), w, off(v)]);
}
pub fn t_set_pos(u: u32, w: u32, o: u32) {
    pub_words(&[97, off(u), w, r32(o + O_POS_X), r32(o + O_POS_Y), r32(o + O_POS_Z)]);
}
pub fn claim(u: u32, w: u32) {
    pub_words(&[260, off(u), w]);
}
pub fn release_w(u: u32, w: u32) {
    pub_words(&[259, off(u), w]);
}
pub fn damage(v: u32, u: u32, amount: i32, kind: i32) {
    pub_words(&[256, off(v), off(u), amount as u32, kind as u32, 0]);
}
pub fn add_stockpile(u: u32, w: u32) {
    pub_words(&[269, off(u), w]);
}
pub fn set_state_bits(u: u32, m: u32, s: u32) {
    pub_words(&[304, off(u), m, s]);
}
pub fn set_position(v: u32, p: [i32; 3], mode: u32) {
    pub_words(&[305, off(v), p[0] as u32, p[1] as u32, p[2] as u32, mode]);
}
pub fn attach_to_piece(v: u32, carrier: u32, piece: i32, mode: u32) {
    pub_words(&[306, off(v), off(carrier), piece as u32, mode]);
}
pub fn finish_construction(v: u32, u: u32) {
    pub_words(&[307, off(v), off(u)]);
}
pub fn build_decay(u: u32, n: u32) {
    pub_words(&[308, off(u), n]);
}
pub fn repair(v: u32, u: u32, amount: f32) {
    pub_words(&[309, off(v), off(u), amount.to_bits()]);
}
pub fn unlink(owner_off: u32, ref_off: u32) {
    pub_words(&[310, owner_off, ref_off]);
}
pub fn busy(u: u32, until: i32) {
    pub_words(&[312, off(u), until as u32]);
}
pub fn set_flags(u: u32, clear: u32, set: u32) {
    pub_words(&[313, off(u), clear, set]);
}
pub fn set_stance(v: u32, fields: u32, mv: u32, fi: u32, g: u32) {
    pub_words(&[315, off(v), fields, mv, fi, g]);
}
pub fn set_angles(u: u32, bank: i32, heading: u32, pitch: i32) {
    pub_words(&[316, off(u), bank as u32, heading, pitch as u32]);
}
pub fn set_build_state(u: u32, build_left: f32, health: u32) {
    pub_words(&[317, off(u), build_left.to_bits(), health]);
}
pub fn econ_request(player: u32, u: u32, resources: u32, energy: f32, metal: f32) {
    pub_words(&[2, player, off(u), resources, energy.to_bits(), metal.to_bits()]);
}
pub fn econ_income(player: u32, u: u32, resources: u32, energy: f32, metal: f32) {
    pub_words(&[4, player, off(u), resources, energy.to_bits(), metal.to_bits()]);
}
pub fn features_remove(x: i32, z: i32, force: u32) {
    pub_words(&[33, x as u32, z as u32, force]);
}
pub fn features_reclaim(u: u32, o: u32) {
    pub_words(&[35, off(u), r32(o + O_POS_X), r32(o + O_POS_Y), r32(o + O_POS_Z)]);
}
pub fn give_unit(v: u32, player: u32) {
    pub_words(&[192, off(v), player, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}
pub fn m_set_target(u: u32, t: u32) {
    pub_words(&[326, off(u), t]);
}
pub fn m_destroy_target(u: u32, t: u32) {
    pub_words(&[327, off(u), t]);
}
pub fn m_flight_mode(u: u32, m: u32) {
    pub_words(&[328, off(u), m]);
}
pub fn m_altitude(u: u32, t: u32, v: i32) {
    pub_words(&[329, off(u), t, v as u32]);
}
pub fn m_approach_radius(u: u32, t: u32, v: i32) {
    pub_words(&[330, off(u), t, v as u32]);
}
pub fn m_heading(u: u32, t: u32, v: i32) {
    pub_words(&[331, off(u), t, v as u32]);
}
#[allow(clippy::too_many_arguments)]
pub fn command(u: u32, ty: u32, queue: u32, target: u32, has_pos: bool, pos: [i32; 3], p0: i32, p1: i32) {
    pub_words(&[
        295,
        off(u),
        ty,
        queue,
        off(target),
        has_pos as u32,
        pos[0] as u32,
        pos[1] as u32,
        pos[2] as u32,
        p0 as u32,
        p1 as u32,
    ]);
}

/// START_SCRIPT (76 bytes): `name` is at most 31 bytes, zero padded to 32.
pub fn start_script(u: u32, form: u32, index: i32, name: &[u8], update: u32, count: u32, args: [u32; 4]) {
    let mut w = [0u32; 19];
    w[0] = 311;
    w[1] = off(u);
    w[2] = form;
    w[3] = index as u32;
    let mut b = [0u8; 32];
    let mut i = 0;
    while i < name.len() && i < 31 {
        b[i] = name[i];
        i += 1;
    }
    let mut k = 0;
    while k < 8 {
        w[4 + k] = u32::from_le_bytes([b[4 * k], b[4 * k + 1], b[4 * k + 2], b[4 * k + 3]]);
        k += 1;
    }
    w[12] = 0;
    w[13] = update;
    w[14] = count;
    w[15] = args[0];
    w[16] = args[1];
    w[17] = args[2];
    w[18] = args[3];
    pub_words(&w);
}

// ---- sim events ----

pub fn rec(kind: i32, args: &[u32]) {
    unsafe { record_sim_event(kind, 0, args.as_ptr() as u32, args.len() as i32) }
}

pub fn dirty_mark(u: u32) {
    rec(15, &[uid(u)]);
}
pub fn menu_update(u: u32) {
    rec(16, &[uid(u)]);
}
/// Speech (k, t) for the running unit.
pub fn speech(u: u32, k: u32, t: u32) {
    let f = unit_flags(u);
    if has(f, 0x1000_0000) && !has(f, 0x4000) {
        rec(1, &[uid(u), k, t]);
    }
}
pub fn nano_spray(o: [i32; 3], lo: [i32; 3], hi: [i32; 3]) {
    rec(
        3,
        &[o[0] as u32, o[1] as u32, o[2] as u32, lo[0] as u32, lo[1] as u32, lo[2] as u32, hi[0] as u32, hi[1] as u32, hi[2] as u32, 6],
    );
}
pub fn reverse_spray(lo: [i32; 3], hi: [i32; 3], o: [i32; 3]) {
    rec(
        4,
        &[lo[0] as u32, lo[1] as u32, lo[2] as u32, hi[0] as u32, hi[1] as u32, hi[2] as u32, o[0] as u32, o[1] as u32, o[2] as u32, 6],
    );
}
