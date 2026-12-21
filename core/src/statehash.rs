// NOTES (statehash.rs)
//
// What this is: the per-tick trace rows computed directly from the live linear memory (docs/trace-format.md sections
// 3 to 8, 11), without a dump. Port of the walks that src/hash.rs does over dump lines; the field plans come from
// data/trace_schema.json (copied to src/statehash/trace_schema.json and parsed once, on first use).
//
// API: `compute` (all nine rows), `compute_tick` (the fast variant: phase rows + tick row, `world` left 0).
//   * The seven phase fields of `Rows` all carry the SAME value: the phase-row hash (tick, random words, sections
//     1 2 6 7 8 9) of the state AT THE CALL.  Called at the end of phase P it is the trace's row P exactly;
//     called at the end of the tick it is not any of the trace's phase rows (those were read earlier in the tick).
//   * `world` is the world row of the state at the call (compute only; it re-walks the world sections from the
//     offset basis, i.e. roughly doubles the cost, so use compute_tick for the gate).
//   * `tick` is the judged row.
//
// Memory interpretation decisions (the doc describes the reference's native build; the block holds Refs):
//   * every field the schema calls `ref` is block_base + value; `pointer` fields are plain addresses.
//   * Fields the doc calls "plain address" but layout.json types as Ref<..> are read as Refs (block offsets), with a
//     fallback to the plain reading when base+value leaves the block and the value itself is inside it:
//     feature definitions (game+0x1426f), weapon damage table (WeaponDef+0x64) and its vector words, category masks
//     of a UnitDef, the element refs of the los_radar/units unit vectors (those are hashed with is_ref=false in the
//     doc, but the elements are Ref<Unit>: they are tried as Refs first, then as plain addresses).
//   * Pointers into load data (script table at CobScript+8, damage entry names) are absolute addresses.
//   * Section 24/25 entry i is hashed when the index entry's `live` word is non-zero (and the index ref is non-null);
//     the doc's "player has an AI record" is not tested separately (ambiguity, see report).
//   * Order effect class: the first word of the effect compared with the class word table at load_base (+4*21
//     PathOrder; +4*1 AirManeuverOrder, +4*2 ApproachRadius, +4*26 PointMarker, +4*27 RingApproach hash nothing;
//     any other word = "unknown": H32(id) H32(0) H32(word), the doc gives no formula for the type number).
//   * Out-of-range reads return Err(String); counts follow the clamps of the doc.
//
// VERIFIED (tools/statehash_check.py DUMP VECTOR; builds a synthetic image of every block of a dump, runs this code on
// it and compares with /data/reference/core/hash.json): all 9 rows of the 6 dumps with a stored vector that hash
// (orders-air-fights-700, orders-guard-attacked-300, pathfinder-no-section-17, edges-economy-targeting-200,
// orders-attack-nomove-1 (tick 1: sections 29-31 too), meteors-earthquake-102): each phase block gives its phase row,
// the `meteors` block also `world`, the `tick` block `tick`.  Per-section running hashes also equal /data/tools/
// tracerehash.py (tools/statehash_cmp.sh).  Covered by those images: sections 1 2 6 7 8 9 10-14 18-25 27 29-31 (the
// features list/anim split, spatial overflow, pass maps with tail rows, order chains with link/order id maps, path order
// effects, script transforms, unit vectors, defs/weapons/damage tables/mission).  The two error vectors
// (order-effect-class-6, condition-class-0) are dump failures with no memory counterpart; blocks-reordered repeats blocks.
// READ ONLY, not exercised by any dump: the goal-target registration of the numbering walk (the dumps print the goal
// target as `heap`), order effect class "unknown", chains shared between units, section 7 with a null feature
// definition table, counts beyond the clamps, memory with the doc's "plain" fields really plain.
// The synthetic images set what layout.json says (Refs as block offsets), so a Ref/plain mistake of mine would not
// show in them: see the list of decisions above.
//
// SPEC DISCREPANCY (important): the stored hash dumps predate reference-traces-v91 (#1613): in them an order of kind 0x19
// (Reclaim) has no `pos.y` line, so the vectors only match when OrderPosY is skipped for kind 0x19.  The doc (8.9) and
// the current traces hash it for every kind, which is the default of this code.  `set_legacy_order_posy(true)` (test
// runner only) reproduces the old dumps.
//
// PERFORMANCE (release, this machine, noisy: runs came out either ~2.1 ms or ~4.4 ms): worst case 512x512 map, 5000 live
// units with two orders each, 32 pass maps of 512x512 words: compute_tick 2.1-4.4 ms; the typical test scenarios
// (a few dozen units, small maps) 70-250 us.  Largest parts of the big case: units 0.6 ms, id maps 0.35 ms, cells 0.4 ms,
// orders 0.35 ms, pass maps 0.2 ms.  The cells (3.4 MB), the pass maps and the explored grids change rarely, but they
// are hashed as one run in a chain (the hash is not composable), so any cache would have to hold the hash state in front
// of the section, which depends on everything hashed before: not cached here.  `compute` (all nine rows) walks the world
// sections a second time for the `world` row (about 1.5x the cost); use `compute_tick` in the game loop.
//
// Debug aids: STATEHASH_TRACE=1 prints the running hash after each section on stderr (=2: per unit and per order too).

#![allow(dead_code)]

use std::sync::OnceLock;

pub struct Ctx<'a> {
    pub mem: &'a [u8],
    pub game: u32,
    pub sim: u32,
    pub block_base: u32,
    pub block_end: u32,
    pub load_base: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    pub units: u64,
    pub projectiles: u64,
    pub explosions: u64,
    pub players: u64,
    pub features: u64,
    pub wind: u64,
    pub meteors: u64,
    pub world: u64,
    pub tick: u64,
}

type R<T> = Result<T, String>;

const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

// ---- offsets in the game record
const G_PLAYERS: u32 = 0x1b63;
const G_WEAPONS: u32 = 0x2cf3;
const G_PROJ_COUNT: u32 = 0x141f3;
const G_PROJ: u32 = 0x141f7;
const G_SPOTS: u32 = 0x1420b;
const G_SPOT_USED: u32 = 0x14213;
const G_SPOT_REST: u32 = 0x14217;
const G_WIDTH: u32 = 0x14233;
const G_HEIGHT: u32 = 0x14237;
const G_FEAT_COUNT: u32 = 0x14253;
const G_FEATS: u32 = 0x1426f;
const G_VIS: u32 = 0x14273;
const G_CELLS: u32 = 0x14287;
const G_GRID: u32 = 0x1429f;
const G_GRID_W: u32 = 0x142a3;
const G_GRID_H: u32 = 0x142a7;
const G_GRID_N: u32 = 0x142ab;
const G_OVF: u32 = 0x142b7;
const G_POOL: u32 = 0x14351;
const G_UNITS: u32 = 0x14357;
const G_DEF_COUNT: u32 = 0x1438f;
const G_DEFS: u32 = 0x1439b;
const G_END_FLAGS: u32 = 0x3923b;
const G_END_VICTORY: u32 = 0x3924d;
const G_TICK: u32 = 0x38a47;
const G_MISSION: u32 = 0x391e9;

// ---- offsets in SimGlobals (layout.json)
const S_METEORS: [(u32, u32); 13] = [
    (564, 4),
    (572, 32),
    (604, 4),
    (608, 4),
    (612, 4),
    (616, 4),
    (620, 4),
    (624, 4),
    (628, 4), // weapon: a ref, target weapondef
    (632, 4),
    (636, 4),
    (640, 4),
    (644, 4),
];
const S_ECON_TICK: u32 = 48140;
const S_FACTORY: u32 = 48180;
const S_LOS_INDEX: u32 = 48184;
const S_PASSMAPS: u32 = 48188;

// pointer tags
const T_HEAP: u8 = 1;
const T_UNIT: u8 = 2;
const T_PLAYER: u8 = 3;
const T_UNITDEF: u8 = 4;
const T_WEAPONDEF: u8 = 5;
const T_PROJECTILE: u8 = 6;
const T_REC: u8 = 9;
const T_MOVECLASS: u8 = 11;
const T_ORDER: u8 = 12;
const T_ORDERFX: u8 = 13;
const T_LINK: u8 = 14;

// ------------------------------------------------------------------------------------------------ hasher

#[derive(Clone, Copy)]
struct H(u64);

static LEGACY_POSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Test aid only. The stored dumps of the `hash` gate group predate reference-traces-v91 (#1613): in them an order of
/// kind 0x19 (Reclaim) has no `pos.y` line, so its `OrderPosY` is not hashed.  The format of docs/trace-format.md
/// section 8.9 (and the stored traces since v91) hashes `pos.y` of every kind, which is the default here.
#[allow(dead_code)]
pub fn set_legacy_order_posy(on: bool) {
    LEGACY_POSY.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn trace_fine() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| std::env::var_os("STATEHASH_TRACE").map_or(false, |v| v == "2"))
}

fn trace_on() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| std::env::var_os("STATEHASH_TRACE").is_some())
}

static SPLIT_CLASSES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A core that hosts the modules keeps the movement classes in two tables (`SimGlobals.g_movementClasses`, 16-byte `MovementClass` records
/// that `UnitDef.movementclass` and `UnitMotion.movementClass` point at, and `g_passMaps`, 32-byte `PassMap` records), where the reference has
/// one table of 32-byte records (the schema's `MoveClass`): with this set, a record is read as the 16 bytes of the first table followed by the
/// last 16 bytes of the second, and a ref to a class is an element of the first.
pub fn set_split_classes(on: bool) {
    SPLIT_CLASSES.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn split_classes() -> bool {
    SPLIT_CLASSES.load(std::sync::atomic::Ordering::Relaxed)
}

const S_MOVEMENT_CLASSES: u32 = 676;

static COLLECT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
thread_local! {
    static SECTIONS: std::cell::RefCell<Vec<(String, u64)>> = Default::default();
}

/// Diagnostic: the standalone hash of each section of the `tick` row (the hash restarts after each section, so the final row is not the
/// real one), for comparison with the sections of a dump (`tools/statehash_secdump.py`, RESET=1).
pub fn sections_standalone(ctx: &Ctx, park_miller: u32, crt_holdrand: u32) -> Vec<(String, u64)> {
    SECTIONS.with(|v| v.borrow_mut().clear());
    COLLECT.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = compute_tick(ctx, park_miller, crt_holdrand);
    COLLECT.store(false, std::sync::atomic::Ordering::Relaxed);
    SECTIONS.with(|v| std::mem::take(&mut *v.borrow_mut()))
}

/// Diagnostic: a mark with an index, only while sections are collected.
#[inline(always)]
fn mark_i(h: &mut H, name: &str, i: u32) {
    if COLLECT.load(std::sync::atomic::Ordering::Relaxed) {
        mark(h, &format!("{name}{i}"));
    }
}

/// Debug aid: with STATEHASH_TRACE set, prints the running hash after each section (to compare with tools/statehash_secdump.py).
#[inline(always)]
fn mark(h: &mut H, name: &str) {
    if COLLECT.load(std::sync::atomic::Ordering::Relaxed) {
        SECTIONS.with(|v| v.borrow_mut().push((name.to_string(), h.0)));
        h.0 = 0xcbf2_9ce4_8422_2325;
        return;
    }
    if trace_on() {
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        let t = START.get_or_init(std::time::Instant::now).elapsed();
        eprintln!("SEC {name} {:016x} @{}us", h.0, t.as_micros());
        if std::env::var_os("STATEHASH_TRACE").is_some_and(|v| v == "3") {
            h.0 = 0xcbf2_9ce4_8422_2325;
        }
    }
}

impl H {
    #[inline(always)]
    fn run(&mut self, d: &[u8]) {
        let mut h = self.0;
        let mut it = d.chunks_exact(8);
        for c in &mut it {
            let w = u64::from_le_bytes(c.try_into().unwrap());
            h = (h ^ w).wrapping_mul(PRIME);
        }
        for &b in it.remainder() {
            h = (h ^ b as u64).wrapping_mul(PRIME);
        }
        self.0 = h;
    }
    #[inline(always)]
    fn h8(&mut self, x: u8) {
        self.0 = (self.0 ^ x as u64).wrapping_mul(PRIME);
    }
    #[inline(always)]
    fn h32(&mut self, x: u32) {
        let mut h = self.0;
        for b in x.to_le_bytes() {
            h = (h ^ b as u64).wrapping_mul(PRIME);
        }
        self.0 = h;
    }
    #[inline(always)]
    fn end(&mut self) {
        self.h32(0xffff_ffff);
    }
}

// ------------------------------------------------------------------------------------------------ schema

#[derive(Clone, Copy, Debug)]
enum Ent {
    Bytes(u32, u32),
    Ptr(u32, u8, bool),
    Mask(u32, u8, u32),
}

#[derive(Default, Debug)]
struct Plan {
    ents: Vec<Ent>,
    extent: u32,
}

impl Plan {
    fn finish(mut self) -> Plan {
        self.extent = self
            .ents
            .iter()
            .map(|e| match *e {
                Ent::Bytes(o, l) => o + l,
                Ent::Ptr(o, _, _) => o + 4,
                Ent::Mask(o, s, _) => o + s as u32,
            })
            .max()
            .unwrap_or(0);
        self
    }
}

struct Schema {
    unit: Plan,
    projectile: Plan,
    player: Plan,
    spot_anim: Plan,
    spot_object: Plan,
    rec: Plan,
    move_class: Plan,
    order: Plan,
    order_pos_y: Plan,
    unit_motion: Plan,
    path_order_ref: Plan,
    piece_transform: Plan,
    unit_resources: Plan,
    unit_def: Plan,
    weapon_def: Plan,
    mission_data: Plan,
    mission_start_rest: Plan,
    game_scalars: Plan,
    wind: Plan,
}

fn tag_of(name: &str) -> R<u8> {
    Ok(match name {
        "heap" => 1,
        "unit" => 2,
        "player" => 3,
        "unitdef" => 4,
        "weapondef" => 5,
        "projectile" => 6,
        "feature" => 7,
        "piece" => 8,
        "rec" => 9,
        "node" => 10,
        "moveclass" => 11,
        "order" => 12,
        "orderfx" => 13,
        "link" => 14,
        _ => return Err(format!("schema: unknown target {name}")),
    })
}

fn ent_of(v: &serde_json::Value, flat: bool) -> R<Ent> {
    let off = v.get("offset").and_then(|x| x.as_u64()).ok_or("schema: offset")? as u32;
    let size = v.get("size").and_then(|x| x.as_u64()).ok_or("schema: size")? as u32;
    let kind = v.get("kind").and_then(|x| x.as_str()).unwrap_or("");
    let _ = flat;
    if kind == "pointer" || kind == "ref" {
        let t = v.get("target").and_then(|x| x.as_str()).unwrap_or("heap");
        return Ok(Ent::Ptr(off, tag_of(t)?, kind == "ref"));
    }
    if let Some(m) = v.get("mask").and_then(|x| x.as_u64()) {
        return Ok(Ent::Mask(off, size as u8, m as u32));
    }
    Ok(Ent::Bytes(off, size))
}

fn plan_of(t: &serde_json::Value) -> R<Plan> {
    let mut p = Plan::default();
    for e in t.get("plan").and_then(|x| x.as_array()).ok_or("schema: plan")? {
        p.ents.push(ent_of(e, false)?);
    }
    Ok(p.finish())
}

fn flat_of(v: &serde_json::Value) -> R<Plan> {
    let mut p = Plan::default();
    for e in v.as_array().ok_or("schema: list")? {
        p.ents.push(ent_of(e, true)?);
    }
    Ok(p.finish())
}

fn schema() -> R<&'static Schema> {
    static S: OnceLock<Result<Schema, String>> = OnceLock::new();
    S.get_or_init(|| {
        let d: serde_json::Value =
            serde_json::from_str(include_str!("statehash/trace_schema.json")).map_err(|e| e.to_string())?;
        let tables = d.get("tables").ok_or("schema: tables")?;
        let t = |n: &str| -> R<Plan> { plan_of(tables.get(n).ok_or_else(|| format!("schema: table {n}"))?) };
        Ok(Schema {
            unit: t("Unit")?,
            projectile: t("Projectile")?,
            player: t("Player")?,
            spot_anim: t("SpotAnim")?,
            spot_object: t("SpotObject")?,
            rec: t("Rec")?,
            move_class: t("MoveClass")?,
            order: t("Order")?,
            order_pos_y: t("OrderPosY")?,
            unit_motion: t("UnitMotion")?,
            path_order_ref: t("PathOrderRef")?,
            piece_transform: t("PieceTransform")?,
            unit_resources: t("UnitResources")?,
            unit_def: t("UnitDefData")?,
            weapon_def: t("WeaponDefData")?,
            mission_data: t("MissionData")?,
            mission_start_rest: t("MissionStartRest")?,
            game_scalars: flat_of(d.get("game_scalars").ok_or("schema: game_scalars")?)?,
            wind: flat_of(d.get("wind").ok_or("schema: wind")?)?,
        })
    })
    .as_ref()
    .map_err(|e| e.clone())
}

// ------------------------------------------------------------------------------------------------ id maps

/// Open addressing map u32 -> u32 (key 0 is never stored).
struct IdMap {
    keys: Vec<u32>,
    vals: Vec<u32>,
    len: usize,
}

impl IdMap {
    fn with_capacity(n: usize) -> IdMap {
        let c = (n * 2).next_power_of_two().max(64);
        IdMap { keys: vec![0; c], vals: vec![0; c], len: 0 }
    }
    #[inline]
    fn slot(&self, k: u32) -> usize {
        let m = self.keys.len() - 1;
        let mut i = (k.wrapping_mul(0x9e37_79b1) >> 7) as usize & m;
        loop {
            let kk = self.keys[i];
            if kk == k || kk == 0 {
                return i;
            }
            i = (i + 1) & m;
        }
    }
    fn insert(&mut self, k: u32, v: u32) {
        if (self.len + 1) * 2 > self.keys.len() {
            let n = self.keys.len() * 2;
            let ok = std::mem::replace(&mut self.keys, vec![0; n]);
            let ov = std::mem::replace(&mut self.vals, vec![0; n]);
            for (k, v) in ok.into_iter().zip(ov) {
                if k != 0 {
                    let s = self.slot(k);
                    self.keys[s] = k;
                    self.vals[s] = v;
                }
            }
        }
        let s = self.slot(k);
        if self.keys[s] == 0 {
            self.len += 1;
            self.keys[s] = k;
        }
        self.vals[s] = v;
    }
    fn get(&self, k: u32) -> Option<u32> {
        let s = self.slot(k);
        if self.keys[s] == k {
            Some(self.vals[s])
        } else {
            None
        }
    }
}

struct Maps {
    order: IdMap,
    fx: IdMap,
    /// links embedded in path order effects (key f+0x16); the links embedded in orders are `order` at key-0x12
    fx_link: IdMap,
    fx_list: Vec<u32>,
}

// ------------------------------------------------------------------------------------------------ env

#[inline(always)]
fn rd32(r: &[u8], o: u32) -> u32 {
    let o = o as usize;
    u32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]])
}

struct Env<'a> {
    m: &'a [u8],
    game: u32,
    sim: u32,
    base: u32,
    end: u32,
    load: u32,
    unit_base: u32,
    unit_count: u32,
    proj_base: u32,
    proj_count: u32,
    def_base: u32,
    def_count: u32,
    rec_base: u32,
    rec_count: u32,
    ovf: u32,
    mc_base: u32,
    mc_head: u32,
    maps: Option<Maps>,
}

fn arr(a: u32, base: u32, stride: u64, count: u64, tag: u8) -> (u8, u32) {
    if base != 0 && a >= base {
        let d = (a - base) as u64;
        if d < stride * count && d % stride == 0 {
            return (tag, (d / stride) as u32);
        }
    }
    (T_HEAP, 0)
}

impl<'a> Env<'a> {
    fn slice(&self, a: u32, n: usize) -> R<&'a [u8]> {
        let s = a as usize;
        match s.checked_add(n) {
            Some(e) if e <= self.m.len() => Ok(&self.m[s..e]),
            _ => Err(format!("read of {n} bytes at {a:#x} is outside the memory")),
        }
    }
    fn u8_at(&self, a: u32) -> R<u8> {
        Ok(self.slice(a, 1)?[0])
    }
    fn u16_at(&self, a: u32) -> R<u16> {
        let s = self.slice(a, 2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32_at(&self, a: u32) -> R<u32> {
        Ok(rd32(self.slice(a, 4)?, 0))
    }
    fn g32(&self, off: u32) -> R<u32> {
        self.u32_at(self.game.wrapping_add(off))
    }
    /// A ref stored at address `a`, as an address (0 stays 0).
    fn ref_at(&self, a: u32) -> R<u32> {
        Ok(self.rf(self.u32_at(a)?))
    }
    #[inline(always)]
    fn rf(&self, v: u32) -> u32 {
        if v == 0 {
            0
        } else {
            v.wrapping_add(self.base)
        }
    }
    /// A word the doc calls plain but layout.json types as a Ref: a Ref first, the plain reading when that
    /// leaves the block and the value itself is inside it.
    fn rflex(&self, v: u32) -> u32 {
        if v == 0 {
            return 0;
        }
        let a = v.wrapping_add(self.base);
        if (a < self.base || a >= self.end) && v >= self.base && v < self.end {
            v
        } else {
            a
        }
    }

    fn resolve(&self, v: u32, tgt: u8, is_ref: bool) -> (u8, u32) {
        if v == 0 {
            return (0, 0);
        }
        let a = if is_ref { v.wrapping_add(self.base) } else { v };
        match tgt {
            T_UNIT => arr(a, self.unit_base, 0x118, self.unit_count as u64, T_UNIT),
            T_PLAYER => arr(a, self.game.wrapping_add(G_PLAYERS), 0x14b, 11, T_PLAYER),
            T_UNITDEF => arr(a, self.def_base, 0x249, self.def_count as u64, T_UNITDEF),
            T_WEAPONDEF => arr(a, self.game.wrapping_add(G_WEAPONS), 0x115, 256, T_WEAPONDEF),
            T_PROJECTILE => arr(a, self.proj_base, 0x6b, self.proj_count as u64, T_PROJECTILE),
            T_REC => {
                if self.ovf != 0 && a == self.ovf {
                    return (T_REC, 0xffff_ffff);
                }
                arr(a, self.rec_base, 10, self.rec_count as u64, T_REC)
            }
            T_MOVECLASS if split_classes() => arr(a, self.mc_head, 16, 32, T_MOVECLASS),
            T_MOVECLASS => arr(a, self.mc_base, 0x20, 32, T_MOVECLASS),
            T_ORDER | T_ORDERFX | T_LINK => {
                if let Some(mp) = &self.maps {
                    let r = match tgt {
                        T_ORDER => mp.order.get(a).map(|id| (T_ORDER, id)),
                        T_ORDERFX => mp.fx.get(a).map(|id| (T_ORDERFX, id)),
                        _ => mp
                            .fx_link
                            .get(a)
                            .or_else(|| mp.order.get(a.wrapping_sub(0x12)))
                            .map(|id| (T_LINK, id)),
                    };
                    if let Some(r) = r {
                        return r;
                    }
                }
                (T_HEAP, 0)
            }
            _ => (T_HEAP, 0),
        }
    }

    /// HT(table, record): `rec` holds the record's bytes.
    #[inline]
    fn table_rec(&self, h: &mut H, p: &Plan, rec: &[u8]) {
        self.table_rec_by(h, p, rec, |_, v| v);
    }

    /// `table_rec`, with `word(offset, value)` giving the word a masked field is hashed as before its mask.
    #[inline(always)]
    fn table_rec_by(&self, h: &mut H, p: &Plan, rec: &[u8], word: impl Fn(u32, u32) -> u32) {
        for e in &p.ents {
            match *e {
                Ent::Bytes(o, l) => h.run(&rec[o as usize..(o + l) as usize]),
                Ent::Ptr(o, t, r) => {
                    let v = rd32(rec, o);
                    if t == T_HEAP {
                        // the common case: null or "some address"
                        h.run(&[(v != 0) as u8, 0, 0, 0, 0]);
                    } else {
                        let (tag, idx) = self.resolve(v, t, r);
                        h.h8(tag);
                        h.h32(idx);
                    }
                }
                Ent::Mask(o, s, m) => {
                    let mut v = 0u32;
                    for k in 0..s.min(4) as u32 {
                        v |= (rec[(o + k) as usize] as u32) << (8 * k);
                    }
                    h.h32(word(o, v) & m);
                }
            }
        }
    }

    fn table(&self, h: &mut H, p: &Plan, a: u32) -> R<()> {
        let rec = self.slice(a, p.extent as usize)?;
        self.table_rec(h, p, rec);
        Ok(())
    }

    /// A flat list of fields at the game record (game_scalars, wind).
    fn game_list(&self, h: &mut H, p: &Plan) -> R<()> {
        self.table(h, p, self.game)
    }

    /// The game scalars: `endGameFlags` is hashed with bit 4 set while `endGameVictory` is not 0 (engine-core, section 5).
    fn game_scalars(&self, h: &mut H, p: &Plan) -> R<()> {
        let rec = self.slice(self.game, p.extent as usize)?;
        let won = self.u8_at(self.game + G_END_VICTORY)? != 0;
        self.table_rec_by(h, p, rec, |o, v| if o == G_END_FLAGS && won { v | 0x10 } else { v });
        Ok(())
    }

    /// The string of the doc: H8(p != null); len up to 255; H32(len); HB.
    fn string(&self, h: &mut H, p: u32) -> R<()> {
        if p == 0 {
            h.h8(0);
            return Ok(());
        }
        h.h8(1);
        let mut len = 0usize;
        while len < 255 {
            if self.u8_at(p.wrapping_add(len as u32))? == 0 {
                break;
            }
            len += 1;
        }
        h.h32(len as u32);
        h.run(self.slice(p, len)?);
        Ok(())
    }
}

// ------------------------------------------------------------------------------------------------ the walks

struct Walk<'a, 's> {
    e: Env<'a>,
    s: &'s Schema,
    live: Vec<u32>,
}

impl<'a, 's> Walk<'a, 's> {
    fn new(ctx: &Ctx<'a>, s: &'s Schema) -> R<Walk<'a, 's>> {
        let mut e = Env {
            m: ctx.mem,
            game: ctx.game,
            sim: ctx.sim,
            base: ctx.block_base,
            end: ctx.block_end,
            load: ctx.load_base,
            unit_base: 0,
            unit_count: 0,
            proj_base: 0,
            proj_count: 0,
            def_base: 0,
            def_count: 0,
            rec_base: 0,
            rec_count: 0,
            ovf: 0,
            mc_base: ctx.sim.wrapping_add(S_PASSMAPS),
            mc_head: ctx.sim.wrapping_add(S_MOVEMENT_CLASSES),
            maps: None,
        };
        e.unit_base = e.ref_at(e.game.wrapping_add(G_UNITS))?;
        e.unit_count = e.slice(e.game.wrapping_add(G_POOL), 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as u32)?;
        e.proj_base = e.ref_at(e.game.wrapping_add(G_PROJ))?;
        e.proj_count = e.g32(G_PROJ_COUNT)?;
        e.def_base = e.ref_at(e.game.wrapping_add(G_DEFS))?;
        e.def_count = e.g32(G_DEF_COUNT)?;
        e.rec_base = e.ref_at(e.game.wrapping_add(G_GRID))?;
        e.rec_count = e.g32(G_GRID_N)?;
        e.ovf = e.ref_at(e.game.wrapping_add(G_OVF))?;
        // the sim globals must be readable
        e.slice(e.sim, (S_PASSMAPS + 1024) as usize)?;
        e.slice(e.game, 0x391f1)?;
        let mut w = Walk { e, s, live: Vec::new() };
        w.find_live()?;
        Ok(w)
    }

    fn unit_addr(&self, i: u32) -> u32 {
        self.e.unit_base.wrapping_add(i.wrapping_mul(0x118))
    }

    fn find_live(&mut self) -> R<()> {
        let n = self.e.unit_count;
        if self.e.unit_base == 0 || n == 0 {
            return Ok(());
        }
        let units = self.e.slice(self.e.unit_base, n as usize * 0x118)?;
        for i in 0..n {
            let o = i as usize * 0x118 + 0xa6;
            if units[o] != 0 || units[o + 1] != 0 {
                self.live.push(i);
            }
        }
        Ok(())
    }

    // ---- phase row

    fn phase(&self, h: &mut H, pm: u32, crt: u32) -> R<()> {
        let e = &self.e;
        h.h32(e.g32(G_TICK)?);
        h.h32(pm);
        h.h32(crt);
        self.units(h)?;
        mark(h, "units");
        self.projectiles(h)?;
        mark(h, "projectiles");
        self.players(h)?;
        mark(h, "players");
        self.features(h)?;
        mark(h, "features");
        // wind (section 8)
        h.h8(8);
        e.game_list(h, &self.s.wind)?;
        h.end();
        mark(h, "wind");
        // meteors (section 9)
        h.h8(9);
        for (k, &(off, size)) in S_METEORS.iter().enumerate() {
            let a = e.sim + off;
            if k == 8 {
                let (t, i) = e.resolve(e.u32_at(a)?, T_WEAPONDEF, true);
                h.h8(t);
                h.h32(i);
            } else {
                h.run(e.slice(a, size as usize)?);
            }
        }
        h.end();
        mark(h, "meteors");
        Ok(())
    }

    fn units(&self, h: &mut H) -> R<()> {
        h.h8(1);
        let e = &self.e;
        if e.unit_base != 0 && e.unit_count != 0 {
            let units = e.slice(e.unit_base, e.unit_count as usize * 0x118)?;
            for &i in &self.live {
                let u = &units[i as usize * 0x118..(i as usize + 1) * 0x118];
                h.h32(i);
                e.table_rec(h, &self.s.unit, u);
                if trace_fine() {
                    eprintln!("UNIT {i} {:016x}", h.0);
                }
            }
        }
        h.end();
        Ok(())
    }

    fn projectiles(&self, h: &mut H) -> R<()> {
        h.h8(2);
        let e = &self.e;
        if e.proj_base != 0 && e.proj_count != 0 {
            let ps = e.slice(e.proj_base, e.proj_count as usize * 0x6b)?;
            for i in 0..e.proj_count as usize {
                let p = &ps[i * 0x6b..(i + 1) * 0x6b];
                if p[0x69] & 2 != 0 {
                    continue;
                }
                h.h32(i as u32);
                e.table_rec(h, &self.s.projectile, p);
            }
        }
        h.end();
        Ok(())
    }

    fn players(&self, h: &mut H) -> R<()> {
        h.h8(6);
        let e = &self.e;
        for i in 0..11u32 {
            h.h32(i);
            e.table(h, &self.s.player, e.game + G_PLAYERS + i * 0x14b)?;
        }
        h.end();
        Ok(())
    }

    fn features(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        let pool = e.ref_at(e.game + G_SPOTS)?;
        h.h8(7);
        if pool != 0 {
            let spots = e.slice(pool, 0x800 * 0x30)?;
            let mut list = [0u8; 0x800];
            for (which, head_off) in [(1u8, G_SPOT_USED), (2u8, G_SPOT_REST)] {
                let mut idx = e.g32(head_off)? as i32;
                let mut guard = 0;
                while (0..0x800).contains(&idx) && guard < 0x800 {
                    list[idx as usize] = which;
                    let o = idx as usize * 0x30;
                    idx = i16::from_le_bytes([spots[o], spots[o + 1]]) as i32;
                    guard += 1;
                }
            }
            let feat_count = e.g32(G_FEAT_COUNT)?;
            let defs = e.rflex(e.g32(G_FEATS)?);
            for i in 0..0x800usize {
                if list[i] == 0 {
                    continue;
                }
                let spot = &spots[i * 0x30..(i + 1) * 0x30];
                let feature = u16::from_le_bytes([spot[0x2c], spot[0x2d]]) as u32;
                let anim = feature < feat_count
                    && defs != 0
                    && (e.u16_at(defs.wrapping_add(feature.wrapping_mul(0x100)).wrapping_add(0xfe))? & 1) != 0;
                h.h32(i as u32);
                h.h8(list[i]);
                e.table_rec(h, if anim { &self.s.spot_anim } else { &self.s.spot_object }, spot);
            }
        }
        h.end();
        Ok(())
    }

    // ---- world row

    fn build_maps(&mut self) -> R<()> {
        let e = &self.e;
        let est = self.live.len() * 4;
        let mut mp = Maps {
            order: IdMap::with_capacity(est),
            fx: IdMap::with_capacity(est / 2),
            fx_link: IdMap::with_capacity(16),
            fx_list: Vec::new(),
        };
        let path_word = e.u32_at(e.load.wrapping_add(4 * 21))?;
        let mut order_count = 0u32;
        let reg_fx = |mp: &mut Maps, f: u32| -> R<()> {
            if f == 0 || mp.fx.get(f).is_some() {
                return Ok(());
            }
            let id = mp.fx_list.len() as u32;
            if id >= 65536 {
                return Err("more than 65536 order effects".into());
            }
            mp.fx.insert(f, id);
            mp.fx_list.push(f);
            let w = e.u32_at(f)?;
            if path_word != 0 && w == path_word {
                mp.fx_link.insert(f.wrapping_add(0x16), id | 0x8000_0000);
            }
            Ok(())
        };
        for &i in &self.live {
            let u = self.unit_addr(i);
            for chain_off in [0x5cu32, 0x60] {
                let mut o = e.ref_at(u + chain_off)?;
                let mut steps = 0;
                while o != 0 && steps < 4096 {
                    if order_count >= 65536 {
                        return Err("more than 65536 orders".into());
                    }
                    mp.order.insert(o, order_count);
                    order_count += 1;
                    let rec = e.slice(o, 0x56)?;
                    reg_fx(&mut mp, e.rf(rd32(rec, 0x52)))?;
                    o = e.rf(rd32(rec, 0x4a));
                    steps += 1;
                }
            }
            let m = e.ref_at(u)?;
            if m != 0 {
                let goal = e.ref_at(m)?;
                if goal != 0 {
                    let t = e.ref_at(goal.wrapping_add(4))?;
                    reg_fx(&mut mp, t)?;
                }
            }
        }
        self.e.maps = Some(mp);
        Ok(())
    }

    fn world(&self, h: &mut H, tick1: bool) -> R<()> {
        let e = &self.e;
        let s = self.s;
        // 10 game scalars
        h.h8(10);
        e.game_scalars(h, &s.game_scalars)?;
        h.run(e.slice(e.sim + S_ECON_TICK, 4)?);
        h.end();
        mark(h, "game");
        // 11 cells, 12 visibility
        let width = e.g32(G_WIDTH)?;
        let height = e.g32(G_HEIGHT)?;
        let mut n = width.wrapping_mul(height);
        if n > (1 << 22) {
            n = 0;
        }
        self.cells(h, n)?;
        mark(h, "cells");
        h.h8(12);
        let m = n / 4;
        h.h32(m);
        let vis = e.ref_at(e.game + G_VIS)?;
        if vis != 0 {
            h.run(e.slice(vis, m as usize * 2)?);
        }
        h.end();
        mark(h, "visibility");
        // 13 explored grids
        h.h8(13);
        for who in 0..10u32 {
            let p = e.game + G_PLAYERS + who * 0x14b;
            let cells = e.ref_at(p + 0x7c)?;
            let mut size = e.u32_at(p + 0x88)?;
            if cells == 0 || size > (1 << 22) {
                size = 0;
            }
            h.h32(size);
            if size != 0 {
                h.run(e.slice(cells, size as usize)?);
            }
        }
        h.end();
        mark(h, "explored");
        // 14 spatial grid
        h.h8(14);
        h.h32(e.g32(G_GRID_W)?);
        h.h32(e.g32(G_GRID_H)?);
        let recs = e.rec_base;
        let mut count = e.rec_count;
        if recs == 0 || count > (1 << 20) {
            count = 0;
        }
        h.h32(count);
        if count != 0 {
            let r = e.slice(recs, count as usize * 10)?;
            for k in 0..count as usize {
                h.h8(r[k * 10 + 1]);
            }
        }
        h.h8((e.ovf != 0) as u8);
        if e.ovf != 0 {
            e.table(h, &s.rec, e.ovf)?;
        }
        h.end();
        mark(h, "spatial");
        // 18, 19 move classes and pass maps
        h.h8(18);
        for c in 0..32u32 {
            if split_classes() {
                let mut rec = e.slice(e.mc_head + c * 16, 16)?.to_vec();
                rec.extend_from_slice(e.slice(e.mc_base + c * 0x20 + 16, 16)?);
                e.table_rec(h, &s.move_class, &rec);
            } else {
                e.table(h, &s.move_class, e.mc_base + c * 0x20)?;
            }
        }
        h.end();
        mark(h, "mc18");
        self.pass_maps(h)?;
        mark(h, "move_classes");
        // 20 orders
        self.orders(h)?;
        mark(h, "orders");
        // 21 motions
        h.h8(21);
        for &i in &self.live {
            let u = self.unit_addr(i);
            let m = e.ref_at(u)?;
            h.h32(i);
            h.h8((m != 0) as u8);
            if m != 0 {
                e.table(h, &s.unit_motion, m)?;
            }
            mark_i(h, "mo", i);
        }
        h.end();
        mark(h, "motions");
        // 22 order effects
        self.order_effects(h)?;
        mark(h, "order_effects");
        // 23 scripts
        self.scripts(h)?;
        mark(h, "scripts");
        // 24, 25 unit indexes
        self.indexes(h)?;
        // 27 unit resources
        h.h8(27);
        for i in 0..11u32 {
            let p = e.game + G_PLAYERS + i * 0x14b;
            let econ = e.ref_at(p + 0xec)?;
            h.h32(i);
            h.h8((econ != 0) as u8);
            if econ != 0 {
                e.table(h, &s.unit_resources, econ)?;
            }
        }
        h.end();
        mark(h, "unit_resources");
        if tick1 {
            self.unit_definitions(h)?;
            mark(h, "unit_definitions");
            self.weapon_definitions(h)?;
            mark(h, "weapon_definitions");
            self.mission(h)?;
            mark(h, "mission");
        }
        Ok(())
    }

    fn cells(&self, h: &mut H, n: u32) -> R<()> {
        let e = &self.e;
        h.h8(11);
        h.h32(n);
        let cells = e.ref_at(e.game + G_CELLS)?;
        if cells != 0 {
            let all = e.slice(cells, n as usize * 13)?;
            // 8 cells are 104 bytes = 13 words, so a group is a whole number of word steps of the one run
            let mut groups = all.chunks_exact(104);
            for g in &mut groups {
                let mut b = [0u8; 104];
                b.copy_from_slice(g);
                for j in 0..8 {
                    let c = 13 * j;
                    let f = u16::from_le_bytes([b[c + 8], b[c + 9]]);
                    // zero bytes 10 and 11 when feature >= 0xfffb and != 0xfffe
                    let keep = (((f >= 0xfffb) & (f != 0xfffe)) as u8).wrapping_sub(1);
                    b[c + 10] &= keep;
                    b[c + 11] &= keep;
                    b[c + 12] &= !0x84;
                }
                h.run(&b);
            }
            let rest = groups.remainder();
            if !rest.is_empty() {
                let mut b = [0u8; 104];
                b[..rest.len()].copy_from_slice(rest);
                for c in b[..rest.len()].chunks_exact_mut(13) {
                    let f = u16::from_le_bytes([c[8], c[9]]);
                    let keep = (((f >= 0xfffb) & (f != 0xfffe)) as u8).wrapping_sub(1);
                    c[10] &= keep;
                    c[11] &= keep;
                    c[12] &= !0x84;
                }
                h.run(&b[..rest.len()]);
            }
        }
        h.end();
        Ok(())
    }

    fn pass_maps(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        h.h8(19);
        let mut row: Vec<u8> = Vec::new();
        for c in 0..32u32 {
            let a = e.mc_base + c * 0x20;
            let cells = e.ref_at(a + 0x18)?;
            let width = e.u32_at(a + 0x10)? as u64;
            let height = e.u32_at(a + 0x14)? as u64;
            if cells == 0 || width == 0 || height == 0 || width > 4096 || width * ((height + 15) / 16) > (1 << 22) {
                continue;
            }
            let full = height / 16;
            let tail = height & 15;
            h.h32(c);
            h.run(e.slice(cells, (full * width * 4) as usize)?);
            if tail != 0 {
                let mask = ((1u64 << (2 * tail)) - 1) as u32;
                let src = e.slice(cells.wrapping_add((full * width * 4) as u32), (width * 4) as usize)?;
                row.clear();
                for w in src.chunks_exact(4) {
                    row.extend_from_slice(&(rd32(w, 0) & mask).to_le_bytes());
                }
                h.run(&row);
            }
            mark_i(h, "pm", c);
        }
        h.end();
        Ok(())
    }

    fn orders(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        let s = self.s;
        h.h8(20);
        let legacy = LEGACY_POSY.load(std::sync::atomic::Ordering::Relaxed);
        for &i in &self.live {
            let u = self.unit_addr(i);
            h.h32(i);
            for (which, off) in [0x5cu32, 0x60].into_iter().enumerate() {
                let mut o = e.ref_at(u + off)?;
                h.h8(which as u8 + 1);
                let mut n = 0;
                while o != 0 && n < 4096 {
                    let rec = e.slice(o, 0x56)?;
                    e.table_rec(h, &s.order, rec);
                    if !(legacy && rec[4] == 0x19) {
                        e.table_rec(h, &s.order_pos_y, rec);
                    }
                    if trace_fine() {
                        eprintln!("ORDER unit {i} {which} {n} {:016x}", h.0);
                    }
                    o = e.rf(rd32(rec, 0x4a));
                    n += 1;
                }
                h.h8(0);
            }
        }
        h.end();
        Ok(())
    }

    fn order_effects(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        h.h8(22);
        if let Some(mp) = &e.maps {
            if trace_on() {
                eprintln!("FX {:x?} orders {}", mp.fx_list, mp.order.len);
            }
            let w = |idx: u32| e.u32_at(e.load.wrapping_add(4 * idx));
            let path_word = w(21)?;
            let nothing = [w(1)?, w(2)?, w(26)?, w(27)?];
            for (id, &f) in mp.fx_list.iter().enumerate() {
                let word = e.u32_at(f)?;
                if path_word != 0 && word == path_word {
                    e.table(h, &self.s.path_order_ref, f)?;
                } else if word != 0 && nothing.contains(&word) {
                    // approach radius, ring approach, point marker, air maneuver: nothing
                } else {
                    h.h32(id as u32);
                    h.h32(0);
                    h.h32(word);
                }
            }
        }
        h.end();
        Ok(())
    }

    fn scripts(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        h.h8(23);
        for &i in &self.live {
            let u = self.unit_addr(i);
            let sc = e.ref_at(u + 0x9a)?;
            h.h32(i);
            h.h8((sc != 0) as u8);
            if sc != 0 {
                let table = e.u32_at(sc + 8)?;
                let pieces = e.ref_at(sc + 0x14)?;
                let obj = e.ref_at(sc + 0x540)?;
                let mut count = 0;
                if table != 0 {
                    count = e.u32_at(table.wrapping_add(8))?;
                }
                if count > 512 || pieces == 0 || obj == 0 {
                    count = 0;
                }
                if count != 0 {
                    let tr = e.slice(obj + 0x22, count as usize * 0x36)?;
                    for q in 0..count as usize {
                        e.table_rec(h, &self.s.piece_transform, &tr[q * 0x36..(q + 1) * 0x36]);
                    }
                }
            }
        }
        h.end();
        Ok(())
    }

    /// n elements of a BlockVector of Ref<Unit> at address `v`, then each hashed as a unit pointer.
    fn unit_vector(&self, h: &mut H, v: u32) -> R<()> {
        let e = &self.e;
        let first = e.u32_at(v + 4)?;
        let last = e.u32_at(v + 8)?;
        let n = if first == 0 || last < first { 0 } else { (last - first) / 4 };
        h.h32(n);
        if n != 0 {
            let els = e.slice(e.rflex(first), n as usize * 4)?;
            for k in 0..n as usize {
                let val = rd32(els, k as u32 * 4);
                let (mut t, mut i) = e.resolve(val, T_UNIT, true);
                if t == T_HEAP {
                    let r = e.resolve(val, T_UNIT, false);
                    t = r.0;
                    i = r.1;
                }
                h.h8(t);
                h.h32(i);
            }
        }
        Ok(())
    }

    fn indexes(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        let los = e.ref_at(e.sim + S_LOS_INDEX)?;
        if los != 0 {
            for i in 0..10u32 {
                let en = los + i * 44;
                if e.u32_at(en)? == 0 {
                    continue;
                }
                h.h8(24);
                h.h32(i);
                h.h32(e.u32_at(en + 8)?);
                self.unit_vector(h, en + 12)?;
                self.unit_vector(h, en + 28)?;
                h.end();
            }
        }
        mark(h, "los_radar_index");
        let fac = e.ref_at(e.sim + S_FACTORY)?;
        if fac != 0 {
            for i in 0..10u32 {
                let en = fac + i * 24;
                if e.u32_at(en)? == 0 {
                    continue;
                }
                h.h8(25);
                h.h32(i);
                self.unit_vector(h, en + 8)?;
                h.end();
            }
        }
        mark(h, "factory_index");
        Ok(())
    }

    fn unit_definitions(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        h.h8(29);
        let mut count = e.g32(G_DEF_COUNT)?;
        if e.def_base == 0 || count > (1 << 14) {
            count = 0;
        }
        h.h32(count);
        for i in 0..count {
            let d = e.def_base + i * 0x249;
            let rec = e.slice(d, 0x249)?;
            let yardmap = e.rf(rd32(rec, 0x14e));
            let ids = e.rf(rd32(rec, 0x156));
            let id_count = rd32(rec, 0x152);
            let fx = i16::from_le_bytes([rec[0x14a], rec[0x14b]]) as i32 as u32;
            let fz = i16::from_le_bytes([rec[0x14c], rec[0x14d]]) as i32 as u32;
            let mut yard = fx.wrapping_mul(fz);
            e.table_rec(h, &self.s.unit_def, rec);
            if yardmap == 0 || yard > 65536 {
                yard = 0;
            }
            h.h32(yard);
            if yard != 0 {
                h.run(e.slice(yardmap, yard as usize)?);
            }
            let mut idc = id_count;
            if ids == 0 || idc > 30 {
                idc = 0;
            }
            h.h32(idc);
            if idc != 0 {
                h.run(e.slice(ids, idc as usize * 2)?);
            }
            for m in 0..4u32 {
                let off = if m < 3 { 0x231 + m * 4 } else { 0x23d };
                let mask = e.rflex(rd32(rec, off));
                h.h8((mask != 0) as u8);
                if mask != 0 {
                    h.run(e.slice(mask, 0x40)?);
                }
            }
            mark_i(h, "df", i);
        }
        h.end();
        Ok(())
    }

    fn weapon_definitions(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        h.h8(30);
        for i in 0..256u32 {
            let w = e.game + G_WEAPONS + i * 0x115;
            let rec = e.slice(w, 0x115)?;
            e.table_rec(h, &self.s.weapon_def, rec);
            let table = e.rflex(rd32(rec, 0x64));
            h.h8((table != 0) as u8);
            if table != 0 {
                let first_raw = e.u32_at(table + 5)?;
                let last_raw = e.u32_at(table + 9)?;
                let mut n = if first_raw != 0 && last_raw >= first_raw && (last_raw - first_raw) % 8 == 0 {
                    (last_raw - first_raw) / 8
                } else {
                    0
                };
                if n > (1 << 20) {
                    n = 0;
                }
                h.h32(n);
                if n != 0 {
                    let first = e.rflex(first_raw);
                    let ents = e.slice(first, n as usize * 8)?;
                    for k in 0..n as usize {
                        e.string(h, rd32(ents, k as u32 * 8))?;
                        h.h32(rd32(ents, k as u32 * 8 + 4));
                    }
                }
            }
        }
        h.end();
        Ok(())
    }

    fn mission(&self, h: &mut H) -> R<()> {
        let e = &self.e;
        h.h8(31);
        let m = e.ref_at(e.game + G_MISSION)?;
        h.h8((m != 0) as u8);
        if m != 0 {
            let rec = e.slice(m, 0xec4)?;
            e.table_rec(h, &self.s.mission_data, rec);
            if i32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]) == 1 {
                e.table_rec(h, &self.s.mission_start_rest, rec);
            }
            let clamp = |arr: u32, n: u32| if arr == 0 || n > 65536 { 0 } else { n };
            let units = e.rf(rd32(rec, 0xdac));
            let unit_count = clamp(units, rd32(rec, 0xdb0));
            let rules = e.rf(rd32(rec, 0xdb4));
            let rule_count = clamp(rules, rd32(rec, 0xdb8));
            let feats = e.rf(rd32(rec, 0xdbc));
            let feat_count = clamp(feats, rd32(rec, 0xdc0));
            h.h32(unit_count);
            if unit_count != 0 {
                let us = e.slice(units, unit_count as usize * 0x24)?;
                for k in 0..unit_count as usize {
                    let u = &us[k * 0x24..(k + 1) * 0x24];
                    for off in [0u32, 4, 8] {
                        e.string(h, e.rf(rd32(u, off)))?;
                    }
                    h.run(&u[0xc..0xc + 0x18]);
                }
            }
            h.h32(rule_count);
            if rule_count != 0 {
                h.run(e.slice(rules, rule_count as usize * 12)?);
            }
            h.h32(feat_count);
            if feat_count != 0 {
                let fs = e.slice(feats, feat_count as usize * 0x88)?;
                for k in 0..feat_count as usize {
                    e.string(h, feats + k as u32 * 0x88)?;
                    h.run(&fs[k * 0x88 + 0x80..k * 0x88 + 0x88]);
                }
            }
        }
        h.end();
        Ok(())
    }
}

// ------------------------------------------------------------------------------------------------ API

fn run(ctx: &Ctx, pm: u32, crt: u32, want_world: bool) -> R<Rows> {
    let s = schema()?;
    mark(&mut H(0), "start");
    let mut w = Walk::new(ctx, s)?;
    mark(&mut H(0), "walk_new");
    if trace_on() {
        eprintln!("PLAN unit {:?}", s.unit.ents);
        eprintln!("units base {:#x} count {} live {}", w.e.unit_base, w.e.unit_count, w.live.len());
    }
    let tick1 = w.e.g32(G_TICK)? == 1;
    w.build_maps()?;
    mark(&mut H(0), "maps");
    let mut h = H(BASIS);
    w.phase(&mut h, pm, crt)?;
    let p = h.0;
    w.world(&mut h, tick1)?;
    let tick = h.0;
    let mut rows = Rows {
        units: p,
        projectiles: p,
        explosions: p,
        players: p,
        features: p,
        wind: p,
        meteors: p,
        world: 0,
        tick,
    };
    if want_world {
        let mut hw = H(BASIS);
        w.world(&mut hw, tick1)?;
        rows.world = hw.0;
    }
    Ok(rows)
}

/// All nine rows of the state in `ctx` (the phase rows are the phase-row hash of this state, see the notes).
pub fn compute(ctx: &Ctx, park_miller: u32, crt_holdrand: u32) -> Result<Rows, String> {
    run(ctx, park_miller, crt_holdrand, true)
}

/// The fast variant: the phase-row hash and the `tick` row; `world` is 0.
pub fn compute_tick(ctx: &Ctx, park_miller: u32, crt_holdrand: u32) -> Result<Rows, String> {
    run(ctx, park_miller, crt_holdrand, false)
}
