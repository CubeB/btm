//! Fills the state block with the weapon definitions (`Game.weapons`, 256 records of 277 bytes), and
//! resolves each unit type's weapon, explosion and category references. Local play-hack, conformance
//! is not the goal. Run it right after `sim_defs::load_defs` (which zeroes the weapon table shell).
//!
//! Numbering and encodings (all from the specs unless marked GUESS):
//! - A weapon's index is its TDF `ID` key (`presentation-battle` 4.E: "the weapon definition whose `ID`
//!   key is `weaponIndex`"; stock `[NOWEAPON]` has ID 0). Records without an ID (none in stock data) get
//!   the lowest free index from 1; a repeated ID or one outside 0..=255 is skipped with a warning.
//!   `WeaponDef.index` (byte 266) holds the same number.
//! - `UnitDef.weapons[w]`, `explodeas`, `selfdestructas`: the block offset of the `WeaponDef` record
//!   (`Game.weapons` + 277 * index). A key that is absent or names no record gives the offset of record
//!   0, the "no weapon" record (weapons `INIT_SLOTS` tests `weapons[w] != record 0`; the presentation
//!   spec says the same for `explodeas`).
//! - `UnitDef.categories` and `UnitDef.weaponCategories[w]` are block offsets of a 64-byte
//!   `UnitTypeSet` (bit t of the 512 is unit type t). They are NOT the unit's own Category: the targeting
//!   spec reads `categories` as the types a unit does not chase (FBI `NoChaseCategory`) and
//!   `weaponCategories[w]` as the weapon's fallback targets (FBI `wpri_`/`wsec_`/`wspe_badTargetCategory`,
//!   else `BadTargetCategory`). A type is in the set named by a category word when its own FBI `Category`
//!   (first 99 characters, white-space separated words, case-insensitive) holds that word; the word `ALL`
//!   holds every type (presentation-interface 4.7, "Select a category"). No number table is involved.
//!   An absent key gives an allocated empty set (a null set would read outside the block).
//! - `UnitDef.flags1` bit 0x10000 (`armed`) is set when any of the three weapons is not record 0.
//! - A weapon's `WeaponDef.table` is the block offset of a `DamageTable` (17 bytes) whose `v.firstWord`
//!   and `v.lastWord` are block offsets of 8-byte entries sorted ascending by lower-cased name; an
//!   entry's name field holds the LINEAR address of its zero-terminated name (module-abi 7.1). The
//!   `[DAMAGE]` key `default` is `WeaponDef.damage` (u16) and is not an entry. No `[DAMAGE]` section
//!   (or only `default`) gives table 0.

pub mod art;
use files::tdf::{Document, Section};
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{
    block_vector as bv, damage_table as dt, debris_cache as dc, debris_cache_chunk as dcc, game, sim_globals,
    unit_def as ud, unit_type_set as uts, weapon_def as wd,
};
use sim::mem::Mem;
use std::collections::{BTreeSet, HashMap};

/// Bits of `WeaponDef.flags`, with the TDF key that sets each. Bit positions from the weapons module
/// (bits 0, 1, 3, 4, 5, 7 to 30). Bits 2, 6 and 31 are not named anywhere and stay clear.
pub const FLAG_KEYS: &[(&str, u32)] = &[
    ("lineofsight", 0),
    ("ballistic", 1),
    ("beamweapon", 3),
    ("vlaunch", 4),
    ("meteor", 5),
    ("paralyzer", 7),
    ("dropped", 8),
    ("startsmoke", 9),
    ("endsmoke", 10),
    ("soundtrigger", 11),
    ("guidance", 12),
    ("tracks", 13),
    ("unitsonly", 14),
    ("groundbounce", 15),
    ("waterweapon", 16),
    ("toairweapon", 17),
    ("smoketrail", 18),
    ("turret", 19),
    ("selfprop", 20),
    ("propeller", 21),
    ("noexplode", 22),
    ("burnblow", 23),
    ("twophase", 24),
    ("cruise", 25),
    ("commandfire", 26),
    ("noautorange", 27),
    ("stockpile", 28),
    ("targetable", 29),
    ("interceptor", 30),
];

/// The flags that select a fire handler (`WeaponDef.fire` is nonzero when any is set).
const FIRE_MASK: u32 = (1 << 19) | (1 << 4) | (1 << 0) | (1 << 20) | (1 << 8);

/// World units per second to 16.16 per tick (presentation-interface 4.7, the launch test: V = truncate(
/// `weaponvelocity` * 2184.5333333333333)).
const SPEED_SCALE: f64 = 2184.5333333333333;

#[derive(Debug, Clone, Default)]
pub struct WeaponsOptions {
    /// Build the exploded-piece arena (`SimGlobals.g_debrisMemCache`, 100000 bytes as one free block)
    /// when it is not set up yet, so a unit's EXPLODE_PIECE opcode can allocate pieces. Off: pieces are
    /// silently not made (the allocator answers 0 for a cache of capacity 0), nothing traps.
    pub init_debris_cache: bool,
}

impl WeaponsOptions {
    pub fn standard() -> Self {
        WeaponsOptions { init_debris_cache: true }
    }
}

/// One unit type as `sim_defs::load_defs` wrote it.
#[derive(Debug, Clone)]
pub struct UnitIn {
    /// The type number (1-based index in `Game.defs`), also its bit in a `UnitTypeSet`.
    pub index: u32,
    /// The FBI `UnitName`.
    pub name: String,
    /// Linear address of the `UnitDef` record.
    pub def_addr: u32,
}

#[derive(Debug, Clone, Default)]
pub struct UnitsIn {
    pub units: Vec<UnitIn>,
}

impl UnitsIn {
    /// What `sim_match` has: the report of `load_defs` (names, `unit_def_addr`).
    pub fn from_defs(rep: &sim_defs::DefsReport) -> UnitsIn {
        UnitsIn {
            units: (1..=rep.unit_count)
                .map(|i| UnitIn { index: i, name: rep.names[i as usize].clone(), def_addr: rep.unit_def_addr(i) })
                .collect(),
        }
    }
}

/// The raw files `load_weapons_from` works on.
#[derive(Default)]
pub struct Sources {
    /// `(logical path, bytes)` of each `weapons/*.tdf`, in the order the namespace lists them.
    pub weapons: Vec<(String, Vec<u8>)>,
    /// `(logical path, bytes)` of each `units/*.fbi`.
    pub units: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, Default)]
pub struct UnitWeapons {
    pub unit: String,
    /// The names of the three weapon slots, `None` for record 0 (no weapon).
    pub weapons: [Option<String>; 3],
    pub explodeas: Option<String>,
    pub selfdestructas: Option<String>,
    pub armed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct WeaponsReport {
    /// Records written to `Game.weapons`.
    pub count: u32,
    /// Linear address of `Game.weapons[0]`.
    pub table_addr: u32,
    /// `names[i]` is the name of record `i`, "" for an unused index.
    pub names: Vec<String>,
    pub units: Vec<UnitWeapons>,
    /// Damage table entries written in all.
    pub damage_entries: u32,
    /// Distinct `UnitTypeSet`s allocated.
    pub type_sets: u32,
    /// Linear address of the exploded-piece arena, 0 when not built.
    pub debris_arena: u32,
    /// The explosion animations each weapon names (TDF `explosiongaf`/`explosionart` and the water and lava pairs), for `art::load_weapon_art`.
    pub art: Vec<WeaponArt>,
    pub warnings: Vec<String>,
}

/// The animation files and entries a weapon record names.
#[derive(Debug, Clone, Default)]
pub struct WeaponArt {
    /// the weapon record index
    pub index: u32,
    /// (gaf file name without `.gaf`, entry name)
    pub explosion: Option<(String, String)>,
    pub water: Option<(String, String)>,
    pub lava: Option<(String, String)>,
}

impl WeaponsReport {
    /// The record index of a weapon name (the first record of that name, case-insensitive; what
    /// `FindWeaponByName` answers).
    pub fn weapon_index(&self, name: &str) -> Option<u32> {
        if name.is_empty() {
            return None;
        }
        self.names.iter().position(|n| !n.is_empty() && n.eq_ignore_ascii_case(name)).map(|i| i as u32)
    }
    /// Linear address of `Game.weapons[index]`.
    pub fn weapon_addr(&self, index: u32) -> u32 {
        self.table_addr + index * wd::SIZE as u32
    }
    pub fn unit_weapons(&self, unit: &str) -> Option<&UnitWeapons> {
        self.units.iter().find(|u| u.unit.eq_ignore_ascii_case(unit))
    }
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

fn s_str(s: &Section, key: &str) -> String {
    latin1(s.string_value(key, b"").0)
}

/// Reads `weapons/*.tdf` and `units/*.fbi` from the namespace and calls `load_weapons_from`.
#[allow(clippy::too_many_arguments)]
pub fn load_weapons(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    globals_addr: u32,
    block_base: u32,
    vfs: &Fs,
    units: &UnitsIn,
    opts: &WeaponsOptions,
) -> Result<WeaponsReport, String> {
    let list = |dir: &str, ext: &str| -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        if let Ok(v) = vfs.read_dir(dir) {
            for e in v {
                if e.is_dir || e.name.len() <= ext.len() || !e.name[e.name.len() - ext.len()..].eq_ignore_ascii_case(ext.as_bytes()) {
                    continue;
                }
                if let Ok(b) = vfs.read_file(&e.path) {
                    out.push((latin1(&e.path), b));
                }
            }
        }
        out
    };
    let src = Sources { weapons: list("weapons", ".tdf"), units: list("units", ".fbi") };
    if src.weapons.is_empty() {
        return Err("no weapons/*.tdf found in the file namespace".into());
    }
    load_weapons_from(mem, heap, game_addr, globals_addr, block_base, &src, units, opts)
}

struct Rec<'a> {
    name: String,
    sec: &'a Section,
}

fn trunc_u16(v: f64) -> u16 {
    (v as i64) as u16
}

/// seconds to ticks, "the value read as the nearest double, multiplied by 30 in double precision"
fn ticks(s: &Section, key: &str, default: f64) -> u16 {
    trunc_u16(s.float_value(key, default) * 30.0)
}

#[allow(clippy::too_many_arguments)]
pub fn load_weapons_from(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    globals_addr: u32,
    base: u32,
    src: &Sources,
    units: &UnitsIn,
    opts: &WeaponsOptions,
) -> Result<WeaponsReport, String> {
    let off = |a: u32| a.wrapping_sub(base);
    let mut rep = WeaponsReport::default();
    let table = game_addr + game::WEAPONS as u32;
    rep.table_addr = table;
    rep.names = vec![String::new(); game::WEAPONS_COUNT];
    mem.fill(table, game::WEAPONS_SIZE as u32, 0);

    // --- the records, in file order (files in the listing's order, sections in file order)
    let mut docs: Vec<Document> = Vec::new();
    for (path, bytes) in &src.weapons {
        match Document::parse(bytes) {
            Ok(d) => docs.push(d),
            Err(e) => rep.warnings.push(format!("{path}: {e}")),
        }
    }
    let mut recs: Vec<Rec> = Vec::new();
    for d in &docs {
        for s in d.root().sections() {
            recs.push(Rec { name: latin1(s.original_name()), sec: s });
        }
    }

    // --- index = ID key
    let mut slot: Vec<Option<usize>> = vec![None; game::WEAPONS_COUNT];
    let mut unplaced: Vec<usize> = Vec::new();
    for (i, r) in recs.iter().enumerate() {
        match r.sec.first_value("id") {
            None => unplaced.push(i),
            Some(_) => {
                let id = r.sec.int_value("id", 0);
                if !(0..game::WEAPONS_COUNT as i32).contains(&id) {
                    rep.warnings.push(format!("weapon {}: ID {id} is outside 0..255, skipped", r.name));
                } else if let Some(prev) = slot[id as usize] {
                    rep.warnings.push(format!("weapon {}: ID {id} already used by {}, skipped", r.name, recs[prev].name));
                } else {
                    slot[id as usize] = Some(i);
                }
            }
        }
    }
    for i in unplaced {
        match (1..game::WEAPONS_COUNT).find(|&k| slot[k].is_none()) {
            Some(k) => {
                rep.warnings.push(format!("weapon {}: no ID, given index {k}", recs[i].name));
                slot[k] = Some(i);
            }
            None => rep.warnings.push(format!("weapon {}: no ID and no free index, skipped", recs[i].name)),
        }
    }

    for (k, s) in slot.iter().enumerate() {
        let Some(&i) = s.as_ref() else { continue };
        let r = &recs[i];
        write_weapon(mem, heap, base, table + (k * wd::SIZE) as u32, k as u32, r, &mut rep);
        rep.names[k] = r.name.clone();
        let pair = |g: &str, a: &str| {
            let (g, a) = (s_str(r.sec, g), s_str(r.sec, a));
            if g.trim().is_empty() || a.trim().is_empty() { None } else { Some((g.trim().to_string(), a.trim().to_string())) }
        };
        rep.art.push(WeaponArt {
            index: k as u32,
            explosion: pair("explosiongaf", "explosionart"),
            water: pair("waterexplosiongaf", "waterexplosionart"),
            lava: pair("lavaexplosiongaf", "lavaexplosionart"),
        });
        rep.count += 1;
    }
    let weapon_off = |k: u32| off(table) + k * wd::SIZE as u32;

    // --- the units' FBI files
    let mut fbis: Vec<Document> = Vec::new();
    for (path, bytes) in &src.units {
        match Document::parse(bytes) {
            Ok(d) => fbis.push(d),
            Err(e) => rep.warnings.push(format!("{path}: {e}")),
        }
    }
    let mut by_unit: HashMap<String, &Section> = HashMap::new();
    for d in &fbis {
        if let Some(ui) = d.root().section("unitinfo") {
            by_unit.entry(s_str(ui, "unitname").to_ascii_lowercase()).or_insert(ui);
        }
    }

    // --- category membership: word -> unit type numbers
    let mut members: HashMap<String, BTreeSet<u32>> = HashMap::new();
    let mut all_types: BTreeSet<u32> = BTreeSet::new();
    let mut too_many = false;
    for u in &units.units {
        if u.index >= 512 {
            too_many = true;
            continue;
        }
        all_types.insert(u.index);
        if let Some(ui) = by_unit.get(&u.name.to_ascii_lowercase()) {
            let cat = s_str(ui, "category");
            let cat: String = cat.chars().take(99).collect();
            for w in cat.split_whitespace() {
                members.entry(w.to_ascii_lowercase()).or_default().insert(u.index);
            }
        }
    }
    if too_many {
        rep.warnings.push("unit types numbered 512 or more are left out of the type sets (a set holds 512 bits)".into());
    }
    members.insert("all".into(), all_types);
    let mut sets: HashMap<String, u32> = HashMap::new(); // normalised word list -> block offset
    let mut make_set = |mem: &mut Mem, heap: &mut SimHeap, value: &str, rep: &mut WeaponsReport| -> u32 {
        let words: BTreeSet<String> = value.chars().take(99).collect::<String>().split_whitespace().map(|w| w.to_ascii_lowercase()).collect();
        let key = words.iter().cloned().collect::<Vec<_>>().join(" ");
        if let Some(&o) = sets.get(&key) {
            return o;
        }
        let p = heap.alloc(mem, uts::SIZE as u32);
        if p == 0 {
            rep.warnings.push("the heap has no room for a unit type set".into());
            return 0;
        }
        for w in &words {
            if let Some(m) = members.get(w) {
                for &t in m {
                    let a = p + (t >> 3);
                    mem.w8(a, mem.r8(a) | (1 << (t & 7)));
                }
            }
        }
        let o = off(p);
        sets.insert(key, o);
        rep.type_sets += 1;
        o
    };

    // --- per unit
    let mut by_name: HashMap<String, u32> = HashMap::new();
    for k in 0..game::WEAPONS_COUNT {
        if !rep.names[k].is_empty() {
            by_name.entry(rep.names[k].to_ascii_lowercase()).or_insert(k as u32);
        }
    }
    for u in &units.units {
        let d = u.def_addr;
        let mut uw = UnitWeapons { unit: u.name.clone(), ..Default::default() };
        let Some(ui) = by_unit.get(&u.name.to_ascii_lowercase()).copied() else {
            rep.warnings.push(format!("{}: no units/*.fbi with that UnitName; weapons left at record 0", u.name));
            for w in 0..3 {
                mem.w32(d + (ud::WEAPONS + 4 * w) as u32, weapon_off(0));
            }
            mem.w32(d + ud::EXPLODEAS as u32, weapon_off(0));
            mem.w32(d + ud::SELFDESTRUCTAS as u32, weapon_off(0));
            let e0 = make_set(mem, heap, "", &mut rep);
            mem.w32(d + ud::CATEGORIES as u32, e0);
            for w in 0..3 {
                mem.w32(d + (ud::WEAPON_CATEGORIES + 4 * w) as u32, e0);
            }
            rep.units.push(uw);
            continue;
        };
        let resolve = |key: &str, rep: &mut WeaponsReport| -> (u32, Option<String>) {
            let n = s_str(ui, key);
            if n.is_empty() {
                return (0, None);
            }
            match by_name.get(&n.to_ascii_lowercase()) {
                Some(&k) if k != 0 => (k, Some(rep.names[k as usize].clone())),
                Some(_) => (0, None),
                None => {
                    rep.warnings.push(format!("{}: {key}={n} names no weapon record", u.name));
                    (0, None)
                }
            }
        };
        let mut armed = false;
        for w in 0..3 {
            let (k, nm) = resolve(&format!("weapon{}", w + 1), &mut rep);
            mem.w32(d + (ud::WEAPONS + 4 * w) as u32, weapon_off(k));
            armed |= k != 0;
            uw.weapons[w] = nm;
        }
        let (k, nm) = resolve("explodeas", &mut rep);
        mem.w32(d + ud::EXPLODEAS as u32, weapon_off(k));
        uw.explodeas = nm;
        let (k, nm) = resolve("selfdestructas", &mut rep);
        mem.w32(d + ud::SELFDESTRUCTAS as u32, weapon_off(k));
        uw.selfdestructas = nm;
        uw.armed = armed;
        if armed {
            let f = mem.r32(d + ud::FLAGS1 as u32);
            mem.w32(d + ud::FLAGS1 as u32, f | 0x1_0000);
        }
        // category sets
        let nochase = s_str(ui, "nochasecategory");
        let o = make_set(mem, heap, &nochase, &mut rep);
        mem.w32(d + ud::CATEGORIES as u32, o);
        let generic = s_str(ui, "badtargetcategory");
        for (w, pfx) in ["wpri_", "wsec_", "wspe_"].iter().enumerate() {
            let key = format!("{pfx}badtargetcategory");
            let v = if ui.first_value(&key).is_some() { s_str(ui, &key) } else { generic.clone() };
            let o = make_set(mem, heap, &v, &mut rep);
            mem.w32(d + (ud::WEAPON_CATEGORIES + 4 * w) as u32, o);
        }
        rep.units.push(uw);
    }

    // --- the exploded-piece arena
    if opts.init_debris_cache {
        let c = globals_addr + sim_globals::G_DEBRIS_MEM_CACHE as u32;
        if mem.r32(c + dc::CAP as u32) == 0 {
            const CAP: u32 = 100_000;
            let p = heap.alloc(mem, CAP);
            if p == 0 {
                rep.warnings.push("the heap has no room for the exploded-piece arena".into());
            } else {
                mem.w32(c + dc::CAP as u32, CAP);
                mem.w32(c + dc::BASE as u32, off(p));
                mem.w32(c + dc::CUR as u32, off(p));
                mem.w32(p + dcc::OWNER as u32, 0);
                mem.w32(p + dcc::SIZE_2 as u32, CAP);
                rep.debris_arena = p;
            }
        }
    }
    Ok(rep)
}

fn write_weapon(mem: &mut Mem, heap: &mut SimHeap, base: u32, w: u32, idx: u32, r: &Rec, rep: &mut WeaponsReport) {
    let s = r.sec;
    let f = |o: usize| w + o as u32;
    mem.write_cstr(f(wd::NAME), &r.name, wd::NAME_SIZE as u32);
    mem.write_cstr(f(wd::DESCRIPTION), &s_str(s, "name"), wd::DESCRIPTION_SIZE as u32);
    mem.write_cstr(f(wd::MODEL_NAME), &s_str(s, "model"), wd::MODEL_NAME_SIZE as u32);
    mem.w8(f(wd::INDEX), idx as u8);

    let mut flags = 0u32;
    for &(key, bit) in FLAG_KEYS {
        if s.bool_value(key, false) {
            flags |= 1 << bit;
        }
    }
    mem.w32(f(wd::FLAGS), flags);
    if flags & FIRE_MASK != 0 {
        // The module tests `fire` for presence only; the engine stores a handler index/address.
        mem.w32(f(wd::FIRE), 1);
    }

    // speeds: SPEC (truncate(velocity * 2184.5333...)); acceleration GUESS: same scale / 30
    let spd = |k: &str| (s.float_value(k, 0.0) * SPEED_SCALE) as i64 as i32;
    mem.wi32(f(wd::SPEED), spd("weaponvelocity"));
    mem.wi32(f(wd::START_SPEED), spd("startvelocity"));
    mem.wi32(f(wd::ACCELERATION), (s.float_value("weaponacceleration", 0.0) * SPEED_SCALE / 30.0) as i64 as i32);

    mem.w32(f(wd::ENERGY_PER_SHOT), (s.float_value("energypershot", 0.0) as f32).to_bits());
    mem.w32(f(wd::METAL_PER_SHOT), (s.float_value("metalpershot", 0.0) as f32).to_bits());
    // SPEC (presentation-battle launch test): minbarrelangle default -11.25 degrees, as an f32 in radians
    let pitch = (s.float_value("minbarrelangle", -11.25) * std::f64::consts::PI / 180.0) as f32;
    mem.w32(f(wd::PITCH), pitch.to_bits());
    mem.wi32(f(wd::SHAKE_MAGNITUDE), s.int_value("shakemagnitude", 0)); // GUESS raw
    mem.wi32(f(wd::SHAKE_DURATION), s.int_value("shakeduration", 0)); // GUESS raw

    let dmg = s.section("damage");
    let default = dmg.map_or(0, |d| d.int_value("default", 0));
    if !(0..=65535).contains(&default) {
        rep.warnings.push(format!("weapon {}: default damage {default} does not fit 16 bits", r.name));
    }
    mem.w16(f(wd::DAMAGE), default as u16);
    mem.w16(f(wd::AREA_OF_EFFECT), s.int_value("areaofeffect", 0) as u16);
    mem.w32(f(wd::EDGE_DAMAGE), (s.float_value("edgeeffectiveness", 0.0) as f32).to_bits());
    mem.wi32(f(wd::RANGE), s.int_value("range", 32767));
    mem.wi32(f(wd::COVERAGE), s.int_value("coverage", 0));
    mem.w16(f(wd::RELOAD_TIME), ticks(s, "reloadtime", 0.0)); // SPEC: seconds * 30
    mem.w16(f(wd::LIFETIME), ticks(s, "weapontimer", 0.0)); // SPEC: trunc(weapontimer * 30)
    mem.w16(f(wd::TURN_RATE), (s.int_value("turnrate", 0) / 30) as u16); // GUESS: per second to per tick
    // GUESS: the projectile code fires `burst` more shots after the first, so the TDF's N is stored as N - 1
    mem.w16(f(wd::BURST), (s.int_value("burst", 1) - 1).max(0) as u16);
    mem.w16(f(wd::BURST_RATE), ticks(s, "burstrate", 0.0)); // GUESS: seconds * 30
    mem.w16(f(wd::SPREAD), s.int_value("sprayangle", 0) as u16);
    mem.w16(f(wd::DURATION), ticks(s, "duration", 0.0)); // GUESS: seconds * 30
    mem.w16(f(wd::LIFE_RAND), ticks(s, "randomdecay", 0.0)); // GUESS: seconds * 30
    for o in [wd::SOUND, wd::SOUND_HIT, wd::SOUND_WATER] {
        mem.w16(f(o), 0xffff); // no sound: the sound table is the presentation module's
    }
    mem.w16(f(wd::SMOKE_RATE), ticks(s, "smokedelay", 0.1).max(1)); // GUESS: seconds * 30
    mem.w16(f(wd::FLIGHT_TIME), ticks(s, "flighttime", 0.0)); // GUESS: seconds * 30
    mem.w16(f(wd::HOLD_TIME), ticks(s, "holdtime", 0.0)); // GUESS: seconds * 30
    mem.w16(f(wd::ACCURACY), s.int_value("accuracy", 0) as u16);
    mem.w16(f(wd::TOLERANCE), s.int_value("tolerance", 0) as u16);
    mem.w16(f(wd::PITCH_TOLERANCE), s.int_value("pitchtolerance", 0) as u16);
    mem.w8(f(wd::FIRE_STARTER), s.int_value("firestarter", 0) as u8);
    mem.w8(f(wd::SHOT_KIND), s.int_value("rendertype", 0) as u8); // SPEC: rendertype is the shot kind
    mem.w8(f(wd::COLOUR), s.int_value("color", 0) as u8);
    mem.w8(f(wd::COLOUR2), s.int_value("color2", 0) as u8);

    // damage table
    if let Some(d) = dmg {
        let mut entries: Vec<(String, i32)> = Vec::new();
        for a in d.assignments() {
            if a.key == b"default" {
                continue;
            }
            let name = latin1(&a.original_key);
            if entries.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                continue;
            }
            entries.push((name, files::tdf::parse_tdf_integer(&a.value)));
        }
        if !entries.is_empty() {
            entries.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
            let n = entries.len() as u32;
            let names_len: u32 = entries.iter().map(|e| e.0.len() as u32 + 1).sum();
            let t = heap.alloc(mem, dt::SIZE as u32);
            let arr = heap.alloc(mem, n * 8);
            let names = heap.alloc(mem, names_len);
            if t == 0 || arr == 0 || names == 0 {
                rep.warnings.push(format!("weapon {}: the heap has no room for the damage table", r.name));
            } else {
                let mut at = names;
                for (k, (nm, v)) in entries.iter().enumerate() {
                    let e = arr + k as u32 * 8;
                    mem.write_cstr(at, nm, nm.len() as u32 + 1);
                    mem.w32(e + 0, at); // linear address of the name
                    mem.wi32(e + 4, *v);
                    at += nm.len() as u32 + 1;
                }
                mem.w8(t + dt::LESS as u32, 0);
                mem.w32(t + dt::V as u32 + bv::FIRST_WORD as u32, arr.wrapping_sub(base));
                mem.w32(t + dt::V as u32 + bv::LAST_WORD as u32, (arr + n * 8).wrapping_sub(base));
                mem.w32(t + dt::V as u32 + bv::END_WORD as u32, (arr + n * 8).wrapping_sub(base));
                mem.w32(f(wd::TABLE), t.wrapping_sub(base));
                rep.damage_entries += n;
            }
        }
    }
}

#[cfg(test)]
mod tests;
