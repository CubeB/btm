//! Local unofficial feature loader for the BTM state block ("play-hack"; conformance not required).
//!
//! `load_features` plays the part of the engine slots `features.LoadFeatureFileList`,
//! `NopAfterFeatureEnum`, `ResolveFeatureLinks`, `FreeFeatureFileList` (the feature definitions are
//! read, filled into `Game.features`, and dropped), of the feature half of `los_radar.LoadTntMap`
//! (the placement of the map's features, `FEATURES_PLACE`), and of `StampFeatureMetal`.
//!
//! Type numbering (docs/schedule.md "The load", steps 6, 7 and 10; specs/features.md "The engine's
//! slots"): type i of `Game.features` is
//!   1. the i-th record of the TNT's feature table, for every record, whether a cell uses it or not
//!      (a TNT cell's feature word is that index, so the numbering must start here);
//!   2. then each feature name of the OTA's schema 0 `[features]` section, in file order, that is not
//!      loaded yet (`LoadTntMap`: "each feature of the mission it places that is not loaded yet");
//!   3. then `FeaturesOptions::extra_types` in order (the unit types' corpses, `units.LoadUnitTypes`);
//!   4. then, with `load_all_types`, every other definition of `features/**/*.tdf` in catalog order;
//!   5. then the links: for each type in index order, its `featuredead`, `featurereclamate` and
//!      `featureburnt` types, in that order, each loaded when not loaded yet and resolved in turn
//!      (`ResolveFeatureLinks`).
//! A name is looked up case-insensitively; a name with no definition keeps its slot (so the numbering
//! holds) as a type with a 1x1 footprint, no flags and a warning.
//!
//! Rules marked "GUESS" are not stated anywhere I read.

use files::ota::Ota;
use files::tdf::{Document, Section};
use files::tnt::Tnt;
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{cell, feature, game};
use sim::mem::Mem;
use std::collections::HashMap;

/// Bits of `Feature.flags16` (specs/features.md section 3 and specs/map.md section 3).
pub mod bits {
    pub const NOOBJECT: u16 = 0x1;
    pub const ANIMATING: u16 = 0x2;
    pub const FLAMABLE: u16 = 0x10;
    pub const GEOTHERMAL: u16 = 0x20;
    pub const BLOCKING: u16 = 0x40;
    pub const RECLAIMABLE: u16 = 0x80;
    pub const AUTORECLAIMABLE: u16 = 0x100;
    pub const INDESTRUCTIBLE: u16 = 0x200;
    pub const ANIMTRANS: u16 = 0x4;
    pub const SHADTRANS: u16 = 0x8;
    pub const NODISPLAYINFO: u16 = 0x400;
    pub const NODRAWUNDERGRAY: u16 = 0x800;
}

pub const NO_FEATURE: u16 = 0xffff;
pub const COVERED: u16 = 0xfffe;
pub const VOID_PLACED: u16 = 0xfffc;
pub const VOID_BORDER: u16 = 0xfffd;
/// Owner value for "none" (specs/features.md D9: "owner 10").
pub const NO_OWNER: u8 = 10;
/// `FeaturesPlace` is 48 bytes, kind 32 (interfaces/features.h).
pub const FEATURES_PLACE_KIND: i32 = 32;

#[derive(Debug, Clone)]
pub struct FeaturesOptions {
    /// Corpse (or any other) feature type names loaded after the map's, before the link resolution
    /// (`units.LoadUnitTypes` step 7). The integrator reads `FeaturesReport::type_index` for them.
    pub extra_types: Vec<String>,
    /// Load every definition of the game's `features/**/*.tdf` (a few thousand records are large:
    /// 256 bytes each). Default false: only the map's types, the mission's, the extras and the links.
    pub load_all_types: bool,
    /// Place the map's features into the cells (default true). False: types only.
    pub place: bool,
    /// Stamp `Cell.feature` 0xfffc / 0xfffd for the TNT cells that hold them (void/border cells, which
    /// are "blocked by a feature" for the pass maps, specs/map.md 3). Default true (what the engine's
    /// load leaves). Set false for a map whose border cells should stay walkable.
    pub stamp_void: bool,
    /// `StampFeatureMetal` (engine slot): `Cell.metal` of the footprint of each placed indestructible
    /// feature that carries metal. Default true.
    pub stamp_metal: bool,
}

impl Default for FeaturesOptions {
    fn default() -> Self {
        FeaturesOptions { extra_types: vec![], load_all_types: false, place: true, stamp_void: true, stamp_metal: true }
    }
}

// ---------------------------------------------------------------------------------------------
// definitions
// ---------------------------------------------------------------------------------------------

/// One `[name]` record of a feature TDF, reduced to what the block holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FeatureDef {
    pub name: String,
    pub description: String,
    /// The `object` key (a 3DO name) or empty.
    pub object: String,
    /// The `filename` key (the GAF of a sprite feature), or the object name when there is none. Kept in
    /// `Feature.filename` (16 bytes; with noobject set that is the field the record holds, replay_schema).
    pub filename: String,
    pub footprint_x: i16,
    pub footprint_z: i16,
    pub height: u8,
    /// `Feature.flags16` (see [`bits`]). `NOOBJECT` is always set (no art is loaded).
    pub flags: u16,
    pub damage: u16,
    pub energy: f32,
    pub metal: f32,
    pub burn_time: u16,
    pub spread_chance: u8,
    pub seed_chance: u8,
    pub seed_spread: u8,
    pub dead: Option<String>,
    pub reclamate: Option<String>,
    pub burnt: Option<String>,
    /// File the record came from (diagnostics).
    pub file: String,
}

fn text(v: &[u8]) -> String {
    v.iter().map(|&b| b as char).collect()
}

fn link(sec: &Section, key: &str) -> Option<String> {
    let v = text(sec.first_value(key)?).trim().to_string();
    if v.is_empty() || v.eq_ignore_ascii_case("none") {
        None
    } else {
        Some(v)
    }
}

impl FeatureDef {
    pub fn from_section(sec: &Section, file: &str) -> FeatureDef {
        let flag = |k: &str, bit: u16| if sec.int_value(k, 0) != 0 { bit } else { 0 };
        let burn_max = sec.int_value("burnmax", 0);
        let burn_min = sec.int_value("burnmin", 0);
        FeatureDef {
            name: text(sec.original_name()),
            description: text(sec.string_value("description", b"").0),
            object: text(sec.string_value("object", b"").0),
            filename: {
                let f = text(sec.string_value("filename", b"").0);
                if f.is_empty() { text(sec.string_value("object", b"").0) } else { f }
            },
            footprint_x: sec.int_value("footprintx", 1).clamp(0, 32767) as i16,
            footprint_z: sec.int_value("footprintz", 1).clamp(0, 32767) as i16,
            height: sec.int_value("height", 0).clamp(0, 255) as u8,
            // GUESS: `animating` is not carried (the animation cursors need frame tables, art is 0),
            // and bit 0 (noobject) is set for every type: no model is loaded, so no type may be a
            // model type (a model placement would call scripts.ObjectStateSize on a null model).
            flags: bits::NOOBJECT
                | flag("flamable", bits::FLAMABLE)
                | flag("geothermal", bits::GEOTHERMAL)
                | flag("blocking", bits::BLOCKING)
                | flag("reclaimable", bits::RECLAIMABLE)
                | if sec.int_value("autoreclaimable", 1) != 0 { bits::AUTORECLAIMABLE } else { 0 }
                | flag("animtrans", bits::ANIMTRANS)
                | flag("shadtrans", bits::SHADTRANS)
                | flag("nodisplayinfo", bits::NODISPLAYINFO)
                | flag("nodrawundergray", bits::NODRAWUNDERGRAY)
                | flag("indestructible", bits::INDESTRUCTIBLE),
            damage: sec.int_value("damage", 0).clamp(0, 65535) as u16,
            energy: sec.float_value("energy", 0.0) as f32,
            metal: sec.float_value("metal", 0.0) as f32,
            // GUESS: burnTime (ticks the fire lasts, `RandomInt(burnTime/2)` on top of half) is
            // the TDF's burnmax, or burnmin when only that is given.
            burn_time: (if burn_max != 0 { burn_max } else { burn_min }).clamp(0, 65535) as u16,
            spread_chance: sec.int_value("spreadchance", 0).clamp(0, 255) as u8,
            // GUESS: seedChance = `reproduce` (percent per scan visit), seedSpread = `reproducearea`.
            seed_chance: sec.int_value("reproduce", 0).clamp(0, 255) as u8,
            seed_spread: sec.int_value("reproducearea", 0).clamp(0, 255) as u8,
            dead: link(sec, "featuredead"),
            reclamate: link(sec, "featurereclamate"),
            burnt: link(sec, "featureburnt"),
            file: file.to_string(),
        }
    }

    /// The definition of a name with no record: 1x1, no flags but noobject.
    fn placeholder(name: &str) -> FeatureDef {
        FeatureDef { name: name.to_string(), footprint_x: 1, footprint_z: 1, flags: bits::NOOBJECT, ..Default::default() }
    }
}

/// All the definitions of `features/**/*.tdf`, by lower-cased name; the first record of a name wins
/// (files in sorted path order).
#[derive(Debug, Default)]
pub struct FeatureCatalog {
    pub defs: HashMap<String, FeatureDef>,
    /// Names in the order their records were found.
    pub order: Vec<String>,
    pub warnings: Vec<String>,
}

impl FeatureCatalog {
    /// Reads every `.tdf` under `features/` of the file system.
    pub fn load(fs: &Fs) -> FeatureCatalog {
        let mut files: Vec<String> = Vec::new();
        collect_tdf(fs, "features", &mut files, 0);
        let mut cat = FeatureCatalog::default();
        for f in &files {
            match fs.read_file(f.as_str()) {
                Ok(bytes) => cat.add_file(f, &bytes),
                Err(e) => cat.warnings.push(format!("{f}: {e}")),
            }
        }
        cat
    }

    pub fn add_file(&mut self, path: &str, bytes: &[u8]) {
        match Document::parse(bytes) {
            Ok(doc) => {
                for sec in doc.root().sections() {
                    let def = FeatureDef::from_section(sec, path);
                    let key = def.name.to_ascii_lowercase();
                    if !self.defs.contains_key(&key) {
                        self.order.push(key.clone());
                        self.defs.insert(key, def);
                    }
                }
            }
            Err(e) => self.warnings.push(format!("{path}: {e}")),
        }
    }

    pub fn get(&self, name: &str) -> Option<&FeatureDef> {
        self.defs.get(&name.to_ascii_lowercase())
    }
}

pub fn collect_tdf(fs: &Fs, dir: &str, out: &mut Vec<String>, depth: u32) {
    if depth > 8 {
        return;
    }
    let Ok(entries) = fs.read_dir(dir) else { return };
    for e in entries {
        let name = text(&e.name);
        let path = format!("{dir}/{name}");
        if e.is_dir {
            collect_tdf(fs, &path, out, depth + 1);
        } else if name.to_ascii_lowercase().ends_with(".tdf") {
            out.push(path);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// the type table
// ---------------------------------------------------------------------------------------------

/// The numbered feature types and their resolved links.
#[derive(Debug, Default, Clone)]
pub struct TypeTable {
    pub defs: Vec<FeatureDef>,
    /// `[dead, reclamate, burnt]` as type numbers, 0xffff for none.
    pub links: Vec<[u16; 3]>,
    index: HashMap<String, u16>,
    /// How many types came from the TNT's table (the first `tnt_count` numbers).
    pub tnt_count: usize,
    pub warnings: Vec<String>,
}

impl TypeTable {
    pub fn len(&self) -> usize {
        self.defs.len()
    }
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
    pub fn index_of(&self, name: &str) -> Option<u16> {
        self.index.get(&name.to_ascii_lowercase()).copied()
    }

    /// `FindOrLoadFeatureType`: the number of `name`, loading it (appended) when new.
    pub fn find_or_load(&mut self, cat: &FeatureCatalog, name: &str) -> u16 {
        if let Some(i) = self.index_of(name) {
            return i;
        }
        self.push(cat, name)
    }

    fn push(&mut self, cat: &FeatureCatalog, name: &str) -> u16 {
        let def = match cat.get(name) {
            Some(d) => d.clone(),
            None => {
                self.warnings.push(format!("feature type {name:?} has no definition in features/**/*.tdf"));
                FeatureDef::placeholder(name)
            }
        };
        let i = self.defs.len() as u16;
        self.index.entry(name.to_ascii_lowercase()).or_insert(i);
        self.defs.push(def);
        self.links.push([NO_FEATURE; 3]);
        i
    }
}

/// Builds the numbered table: TNT records, mission names, extras, optionally everything, then links.
pub fn plan_types(
    cat: &FeatureCatalog,
    tnt_names: &[String],
    mission_names: &[String],
    opts: &FeaturesOptions,
) -> TypeTable {
    let mut t = TypeTable::default();
    for n in tnt_names {
        t.push(cat, n); // positional: a duplicate name still takes its own number
    }
    t.tnt_count = t.defs.len();
    for n in mission_names {
        t.find_or_load(cat, n);
    }
    for n in &opts.extra_types {
        t.find_or_load(cat, n);
    }
    if opts.load_all_types {
        for k in &cat.order {
            t.find_or_load(cat, k);
        }
    }
    // ResolveFeatureLinks: index order, appended types are resolved in turn.
    let mut i = 0;
    while i < t.defs.len() {
        let names = [t.defs[i].dead.clone(), t.defs[i].reclamate.clone(), t.defs[i].burnt.clone()];
        for (k, n) in names.iter().enumerate() {
            if let Some(n) = n {
                if cat.get(n).is_none() && t.index_of(n).is_none() {
                    t.warnings.push(format!("{}: linked type {n:?} has no definition (link dropped)", t.defs[i].name));
                    continue;
                }
                let j = t.find_or_load(cat, n);
                t.links[i][k] = j;
            }
        }
        i += 1;
    }
    t
}

/// Writes `Game.features` / `Game.featureCount`. Returns the table's linear address (0 for no types).
pub fn write_types(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    block_base: u32,
    t: &TypeTable,
) -> Result<u32, String> {
    let n = t.defs.len();
    if n > 0xfff0 {
        return Err(format!("{n} feature types do not fit a 16-bit number"));
    }
    let base = if n == 0 {
        0
    } else {
        let a = heap.alloc(mem, (n * feature::SIZE) as u32);
        if a == 0 {
            return Err(format!("heap out of room allocating Game.features ({n} types)"));
        }
        a
    };
    for (i, d) in t.defs.iter().enumerate() {
        let a = base + (i * feature::SIZE) as u32;
        mem.write_cstr(a + feature::NAME as u32, &d.name, feature::NAME_SIZE as u32);
        mem.write_cstr(a + feature::DESCRIPTION as u32, &d.description, feature::DESCRIPTION_SIZE as u32);
        // `Feature.filename` (16 bytes, overlaying `object`, the field a noobject record holds) keeps the
        // GAF name. Every type has noobject set, so no slot reads `object` as an address.
        if !d.filename.is_empty() {
            mem.write_cstr(a + feature::FILENAME as u32, &d.filename, feature::FILENAME_SIZE as u32);
        }
        mem.w16(a + feature::FOOTPRINT_X as u32, d.footprint_x as u16);
        mem.w16(a + feature::FOOTPRINT_Z as u32, d.footprint_z as u16);
        mem.w8(a + feature::HEIGHT as u32, d.height);
        mem.w16(a + feature::FLAGS16 as u32, d.flags);
        mem.w16(a + feature::DAMAGE as u32, d.damage);
        mem.w32(a + feature::ENERGY as u32, d.energy.to_bits());
        mem.w32(a + feature::METAL as u32, d.metal.to_bits());
        mem.w16(a + feature::BURN_TIME as u32, d.burn_time);
        mem.w8(a + feature::SPREAD_CHANCE as u32, d.spread_chance);
        mem.w8(a + feature::SEED_CHANCE as u32, d.seed_chance);
        mem.w8(a + feature::SEED_SPREAD as u32, d.seed_spread);
        mem.w16(a + feature::DEAD as u32, t.links[i][0]);
        mem.w16(a + feature::RECLAMATE as u32, t.links[i][1]);
        mem.w16(a + feature::BURNT as u32, t.links[i][2]);
        // left zero: object/anims/seq*/anim/shadowAnim (art), burnweapon (weapons are not loaded).
    }
    mem.w32(game_addr + game::FEATURES as u32, if base == 0 { 0 } else { base.wrapping_sub(block_base) });
    mem.wi32(game_addr + game::FEATURE_COUNT as u32, n as i32);
    Ok(base)
}

// ---------------------------------------------------------------------------------------------
// placements
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Tnt,
    Ota,
}

/// One `FEATURES_PLACE` of the load (no position, no rotation, owner 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// A type number, or 0xfffc (a void marker: only `Cell.feature` is written).
    pub type_index: u16,
    pub cell_x: i32,
    pub cell_z: i32,
    pub owner: u8,
    pub source: Source,
}

/// What the TNT and the OTA place, in the engine's order: the TNT cells row by row, then the mission's
/// features in file order. TNT words 0xfffd (border) are returned separately: `PLACE` refuses them, and
/// the load leaves them in the cell as they are.
pub fn placements(
    tnt: &Tnt,
    ota: &Ota,
    types: &TypeTable,
    warnings: &mut Vec<String>,
) -> (Vec<Placement>, Vec<(i32, i32)>) {
    let (w, h) = (tnt.width as usize, tnt.height as usize);
    let mut out = Vec::new();
    let mut border = Vec::new();
    for z in 0..h {
        for x in 0..w {
            let f = tnt.attributes.get(z * w + x).map_or(NO_FEATURE, |a| a.feature);
            if f < 0xfffb {
                out.push(Placement { type_index: f, cell_x: x as i32, cell_z: z as i32, owner: NO_OWNER, source: Source::Tnt });
            } else if f == VOID_PLACED {
                out.push(Placement { type_index: VOID_PLACED, cell_x: x as i32, cell_z: z as i32, owner: NO_OWNER, source: Source::Tnt });
            } else if f == VOID_BORDER {
                border.push((x as i32, z as i32));
            }
        }
    }
    for (name, xp, zp) in ota_features(ota) {
        match types.index_of(&name) {
            Some(t) => {
                // GUESS (from the data: DragonsTeeth of Aqua Verdigris stand 2 apart along a diagonal, which
                // fits only cells): XPos / ZPos are map cells, not world units.
                let (cx, cz) = (xp, zp);
                if cx < 0 || cz < 0 || cx >= w as i32 || cz >= h as i32 {
                    warnings.push(format!("mission feature {name} at ({xp},{zp}) is off the map"));
                } else {
                    out.push(Placement { type_index: t, cell_x: cx, cell_z: cz, owner: NO_OWNER, source: Source::Ota });
                }
            }
            None => warnings.push(format!("mission feature {name} has no type")),
        }
    }
    (out, border)
}

/// The features of schema 0: `[Schema 0] / [features] / [featureN] { Featurename; XPos; ZPos }`.
/// GUESS on the nesting; a `[features]` section directly under the global header is read too.
pub fn ota_features(ota: &Ota) -> Vec<(String, i32, i32)> {
    let mut out = Vec::new();
    let mut find = |sec: &Section| {
        if let Some(f) = sec.section("features") {
            for s in f.sections() {
                if let Some(n) = s.first_value("featurename") {
                    out.push((text(n).trim().to_string(), s.int_value("xpos", 0), s.int_value("zpos", 0)));
                }
            }
            true
        } else {
            false
        }
    };
    let s0 = ota.schemas.first().and_then(|s| ota.schema_section(s));
    if !s0.map_or(false, &mut find) {
        if let Some(g) = ota.global() {
            find(g);
        }
    }
    out
}

fn type_names_of_tnt(tnt: &Tnt) -> Vec<String> {
    tnt.feature_table.iter().map(|r| text(&r.name)).collect()
}

/// What a direct placement did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PlaceStats {
    pub placed: u32,
    pub refused: u32,
    pub markers: u32,
}

struct Cells {
    base: u32,
    w: i32,
    h: i32,
    feats: u32,
    nfeats: i32,
}

impl Cells {
    fn read(mem: &Mem, game_addr: u32, block_base: u32) -> Cells {
        let off = mem.r32(game_addr + game::FEATURES as u32);
        Cells {
            base: block_base + mem.r32(game_addr + game::CELLS as u32),
            w: mem.ri32(game_addr + game::WIDTH as u32),
            h: mem.ri32(game_addr + game::HEIGHT as u32),
            feats: if off == 0 { 0 } else { block_base + off },
            nfeats: mem.ri32(game_addr + game::FEATURE_COUNT as u32),
        }
    }
    fn at(&self, x: i32, z: i32) -> u32 {
        self.base + ((z * self.w + x) as u32) * cell::SIZE as u32
    }
    fn flags16(&self, mem: &Mem, t: u16) -> u16 {
        mem.r16(self.feats + t as u32 * feature::SIZE as u32 + feature::FLAGS16 as u32)
    }
    fn footprint(&self, mem: &Mem, t: u16) -> (i32, i32) {
        let a = self.feats + t as u32 * feature::SIZE as u32;
        (mem.ri16(a + feature::FOOTPRINT_X as u32) as i32, mem.ri16(a + feature::FOOTPRINT_Z as u32) as i32)
    }
}

fn clear_cell(mem: &mut Mem, c: u32) {
    mem.w16(c + cell::FEATURE as u32, NO_FEATURE); // D6: spot and owner bits stay (Q10)
    let f = mem.r8(c + cell::FLAGS as u32);
    mem.w8(c + cell::FLAGS as u32, f & !1);
}

/// D8, a plain removal, for a sprite-only table. True when the cell's feature is gone (or none).
fn remove_plain(mem: &mut Mem, cs: &Cells, x: i32, z: i32) -> bool {
    let c = cs.at(x, z);
    let v = mem.r16(c + cell::FEATURE as u32);
    let (mut ox, mut oz, mut o) = (x, z, c);
    let mut t = v;
    if v == COVERED {
        let (dy, dx) = (mem.r8(c + cell::OFFSET_Y as u32) as i32, mem.r8(c + cell::OFFSET_X as u32) as i32);
        ox = x - dx;
        oz = z - dy;
        if ox < 0 || oz < 0 || ox >= cs.w || oz >= cs.h {
            return false;
        }
        o = cs.at(ox, oz);
        t = mem.r16(o + cell::FEATURE as u32);
    }
    if t >= 0xfffb || (t as i32) >= cs.nfeats {
        return false; // marker (or a number the table lacks): refuses
    }
    if cs.flags16(mem, t) & bits::INDESTRUCTIBLE != 0 {
        return false;
    }
    let (fx, fz) = cs.footprint(mem, t);
    clear_cell(mem, o);
    for r in 0..fz {
        for k in 0..fx {
            let (cx, cz) = (ox + k, oz + r);
            if cx < cs.w && cz < cs.h {
                let cc = cs.at(cx, cz);
                if mem.r16(cc + cell::FEATURE as u32) == COVERED {
                    clear_cell(mem, cc);
                }
            }
        }
    }
    true
}

/// specs/features.md D9 for a sprite type (no spot, no model state, no events: the pass maps are
/// built afterwards by `map.BuildAllPassMaps`). Returns true when the feature stands on its cells.
fn place_sprite(mem: &mut Mem, cs: &Cells, t: u16, ax: i32, az: i32, owner: u8) -> bool {
    if t == NO_FEATURE {
        return false;
    }
    let c0 = cs.at(ax, az);
    if t == VOID_PLACED {
        mem.w16(c0 + cell::FEATURE as u32, VOID_PLACED);
        return true;
    }
    if (t as i32) >= cs.nfeats {
        return false;
    }
    let (fx, fz) = cs.footprint(mem, t);
    if ax + fx > cs.w || az + fz > cs.h {
        return false;
    }
    for r in 0..fz {
        for k in 0..fx {
            let cc = cs.at(ax + k, az + r);
            if mem.r16(cc + cell::FEATURE as u32) != NO_FEATURE && !remove_plain(mem, cs, ax + k, az + r) {
                return false; // Q7: what was cleared stays cleared
            }
        }
    }
    mem.w16(c0 + cell::FEATURE as u32, t);
    mem.w16(c0 + cell::SPOT as u32, 0);
    let f = mem.r8(c0 + cell::FLAGS as u32);
    mem.w8(c0 + cell::FLAGS as u32, (f & !0x79) | ((owner & 15) << 3)); // flag0 0, owner bits 3..6
    for r in 0..fz {
        for k in 0..fx {
            if r == 0 && k == 0 {
                continue;
            }
            let cc = cs.at(ax + k, az + r);
            mem.w16(cc + cell::FEATURE as u32, COVERED);
            mem.w8(cc + cell::OFFSET_X as u32, k as u8);
            mem.w8(cc + cell::OFFSET_Y as u32, r as u8);
            let f = mem.r8(cc + cell::FLAGS as u32);
            mem.w8(cc + cell::FLAGS as u32, f & !1);
        }
    }
    true
}

/// Places `list` by writing the cells (D9 for sprite types). Needs `Game.cells`, `width`, `height`,
/// `features` and `featureCount` in the block (that is, after `load_map` and `write_types`).
pub fn place_direct(mem: &mut Mem, game_addr: u32, block_base: u32, list: &[Placement]) -> PlaceStats {
    let cs = Cells::read(mem, game_addr, block_base);
    let mut st = PlaceStats::default();
    for p in list {
        if p.cell_x < 0 || p.cell_z < 0 || p.cell_x >= cs.w || p.cell_z >= cs.h {
            st.refused += 1;
            continue;
        }
        if p.type_index != VOID_PLACED && (p.type_index as i32) < cs.nfeats && cs.flags16(mem, p.type_index) & bits::NOOBJECT == 0 {
            st.refused += 1; // a model type needs the module's own Place (spot, piece state)
            continue;
        }
        if place_sprite(mem, &cs, p.type_index, p.cell_x, p.cell_z, p.owner) {
            if p.type_index == VOID_PLACED {
                st.markers += 1;
            } else {
                st.placed += 1;
            }
        } else {
            st.refused += 1;
        }
    }
    st
}

/// Stamps `Cell.border` (0xfffd) cells as the TNT left them.
pub fn stamp_border(mem: &mut Mem, game_addr: u32, block_base: u32, cells: &[(i32, i32)]) {
    let cs = Cells::read(mem, game_addr, block_base);
    for &(x, z) in cells {
        if x >= 0 && z >= 0 && x < cs.w && z < cs.h {
            let c = cs.at(x, z);
            if mem.r16(c + cell::FEATURE as u32) == NO_FEATURE {
                mem.w16(c + cell::FEATURE as u32, VOID_BORDER);
            }
        }
    }
}

/// `StampFeatureMetal`: `Cell.metal` of the footprint of each indestructible feature with metal.
/// GUESS: the byte is the feature's metal rounded, kept to 255 (no rule in the spec). Returns the
/// number of features stamped.
pub fn stamp_feature_metal(mem: &mut Mem, game_addr: u32, block_base: u32, list: &[Placement]) -> u32 {
    let cs = Cells::read(mem, game_addr, block_base);
    let mut n = 0;
    for p in list {
        if p.type_index >= 0xfffb || (p.type_index as i32) >= cs.nfeats {
            continue;
        }
        let a = cs.feats + p.type_index as u32 * feature::SIZE as u32;
        let metal = f32::from_bits(mem.r32(a + feature::METAL as u32));
        if cs.flags16(mem, p.type_index) & bits::INDESTRUCTIBLE == 0 || !(metal > 0.0) {
            continue;
        }
        let v = metal.round().min(255.0) as u8;
        let (fx, fz) = cs.footprint(mem, p.type_index);
        for r in 0..fz {
            for k in 0..fx {
                let (x, z) = (p.cell_x + k, p.cell_z + r);
                if x < cs.w && z < cs.h {
                    mem.w8(cs.at(x, z) + cell::METAL as u32, v);
                }
            }
        }
        n += 1;
    }
    n
}

/// The `FeaturesPlace` payload (48 bytes, no position, no rotation) of a placement.
pub fn place_payload(p: &Placement) -> [u8; 48] {
    let mut b = [0u8; 48];
    let mut put = |at: usize, v: i32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    put(0, FEATURES_PLACE_KIND);
    put(4, p.cell_x);
    put(8, p.cell_z);
    put(12, p.type_index as i32);
    put(16, 0); // flags
    put(20, p.owner as i32);
    b
}

/// Performs the placements through the module's own slot: for each one `call("features.Apply", payload)`
/// (a PLACE event of 48 bytes; the call copies the payload into scratch memory and invokes the slot
/// with `(ptr, 48)`; `features.Place(ptr)` is the same row). The callback's result is the slot's
/// outcome: 1 when a spot was taken, 0 otherwise (a sprite type gives 0, Q12), so it is not an error.
/// Returns how many calls were made. Types must already be in the block (`write_types`).
pub fn place_via_slot(
    list: &[Placement],
    mut call: impl FnMut(&str, &[u8]) -> Result<i32, String>,
) -> Result<u32, String> {
    let mut n = 0;
    for p in list {
        call("features.Apply", &place_payload(p))?;
        n += 1;
    }
    Ok(n)
}

/// Writes `UnitDef.corpse` (u16 type number) of each `(unit def address, corpse name)`; a name with no
/// type gets 0xffff.
pub fn set_unit_corpses(mem: &mut Mem, defs: &[(u32, String)], types: &TypeTable) {
    for (addr, name) in defs {
        let v = types.index_of(name).unwrap_or(NO_FEATURE);
        mem.w16(addr + sim::layout::unit_def::CORPSE as u32, v);
    }
}

// ---------------------------------------------------------------------------------------------
// the report and the loader
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct FeaturesReport {
    pub type_count: usize,
    /// Features placed (a type number on a cell; markers not counted).
    pub instance_count: u32,
    pub marker_cells: u32,
    pub border_cells: u32,
    pub refused: u32,
    pub metal_stamped: u32,
    /// Type names by number.
    pub names: Vec<String>,
    /// Instances of each type, by number.
    pub instances_by_type: Vec<u32>,
    pub tnt_type_count: usize,
    pub features_addr: u32,
    pub placements: Vec<Placement>,
    pub warnings: Vec<String>,
    index: HashMap<String, u16>,
}

impl FeaturesReport {
    pub fn type_index(&self, name: &str) -> Option<u16> {
        self.index.get(&name.to_ascii_lowercase()).copied()
    }
}

/// Reads the feature definitions, writes `Game.features`/`featureCount`, and places the map's features.
/// Call after `sim_map::load_map` (which makes `Game.cells`) and before `map.BuildAllPassMaps`.
#[allow(clippy::too_many_arguments)]
pub fn load_features(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    _globals_addr: u32,
    block_base: u32,
    vfs: &Fs,
    map_name: &str,
    opts: &FeaturesOptions,
) -> Result<FeaturesReport, String> {
    let tnt_bytes = vfs.read_file(format!("maps/{map_name}.tnt")).map_err(|e| format!("maps/{map_name}.tnt: {e}"))?;
    let ota_bytes = vfs.read_file(format!("maps/{map_name}.ota")).map_err(|e| format!("maps/{map_name}.ota: {e}"))?;
    let tnt = Tnt::parse(&tnt_bytes).map_err(|e| format!("maps/{map_name}.tnt: {e}"))?;
    let ota = Ota::parse(&ota_bytes).map_err(|e| format!("maps/{map_name}.ota: {e}"))?;
    let cat = FeatureCatalog::load(vfs);
    load_parsed(mem, heap, game_addr, block_base, &cat, &tnt, &ota, opts)
}

/// `load_features` on parsed inputs (the tests use this).
#[allow(clippy::too_many_arguments)]
pub fn load_parsed(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    block_base: u32,
    cat: &FeatureCatalog,
    tnt: &Tnt,
    ota: &Ota,
    opts: &FeaturesOptions,
) -> Result<FeaturesReport, String> {
    let mission: Vec<String> = ota_features(ota).into_iter().map(|(n, _, _)| n).collect();
    let types = plan_types(cat, &type_names_of_tnt(tnt), &mission, opts);
    let features_addr = write_types(mem, heap, game_addr, block_base, &types)?;
    let mut rep = FeaturesReport {
        type_count: types.len(),
        tnt_type_count: types.tnt_count,
        features_addr,
        names: types.defs.iter().map(|d| d.name.clone()).collect(),
        instances_by_type: vec![0; types.len()],
        warnings: cat.warnings.iter().chain(types.warnings.iter()).cloned().collect(),
        ..Default::default()
    };
    for (i, d) in types.defs.iter().enumerate() {
        rep.index.entry(d.name.to_ascii_lowercase()).or_insert(i as u16);
    }
    if opts.place {
        let (mut list, border) = placements(tnt, &ota, &types, &mut rep.warnings);
        if !opts.stamp_void {
            list.retain(|p| p.type_index != VOID_PLACED);
        }
        // the mission's features come after the TNT's, as the engine publishes them
        let st = place_direct(mem, game_addr, block_base, &list);
        if opts.stamp_void {
            stamp_border(mem, game_addr, block_base, &border);
            rep.border_cells = border.len() as u32;
        }
        if opts.stamp_metal {
            rep.metal_stamped = stamp_feature_metal(mem, game_addr, block_base, &list);
        }
        rep.instance_count = st.placed;
        rep.marker_cells = st.markers;
        rep.refused = st.refused;
        let cs = Cells::read(mem, game_addr, block_base);
        for y in 0..cs.h {
            for x in 0..cs.w {
                let v = mem.r16(cs.at(x, y) + cell::FEATURE as u32);
                if (v as usize) < rep.instances_by_type.len() && v < 0xfffb {
                    rep.instances_by_type[v as usize] += 1;
                }
            }
        }
        rep.placements = list;
    }
    Ok(rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put32(b: &mut [u8], at: usize, v: u32) {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// Legacy TNT of 6 x 4 cells with feature records `names`; `feats` is (x, z, record).
    fn tnt_with(names: &[&str], feats: &[(usize, usize, u8)]) -> Vec<u8> {
        let (w, h) = (6usize, 4usize);
        let mut attr = vec![0u8; w * h * 8];
        for c in 0..w * h {
            attr[c * 8] = 20;
            attr[c * 8 + 2] = 0xff;
        }
        for &(x, z, r) in feats {
            attr[(z * w + x) * 8 + 2] = r;
        }
        let nrec = names.len();
        let mut b = vec![0u8; 0x40];
        let tile_map = 0x40usize;
        let attr_off = tile_map + (w / 2) * (h / 2) * 2;
        let gfx = attr_off + attr.len();
        let feat_off = gfx + 1024;
        put32(&mut b, 0, 0x1020);
        put32(&mut b, 0x04, w as u32);
        put32(&mut b, 0x08, h as u32);
        put32(&mut b, 0x0c, tile_map as u32);
        put32(&mut b, 0x10, attr_off as u32);
        put32(&mut b, 0x14, gfx as u32);
        put32(&mut b, 0x18, 1);
        put32(&mut b, 0x1c, nrec as u32);
        put32(&mut b, 0x20, feat_off as u32);
        put32(&mut b, 0x24, 3);
        put32(&mut b, 0x34, 112);
        put32(&mut b, 0x38, (feat_off + 132 * nrec) as u32);
        b.extend_from_slice(&vec![0u8; (w / 2) * (h / 2) * 2]);
        b.extend_from_slice(&attr);
        b.extend_from_slice(&[0u8; 1024]);
        for n in names {
            let mut rec = vec![0u8; 132];
            rec[4..4 + n.len()].copy_from_slice(n.as_bytes());
            b.extend_from_slice(&rec);
        }
        b.extend_from_slice(&[0u8; 8]);
        b
    }

    const OTA: &[u8] = b"[GlobalHeader]
{
    missionname=T;
    [Schema 0]
    {
        Type=Network 1;
        [features]
        {
            [feature0]
            {
                Featurename=Pebble;
                XPos=4;
                ZPos=1;
            }
        }
    }
}
";

    const TDF: &[u8] = b"[Tree]
{
    description=Tree;
    object=tree3d;
    footprintx=1;
    footprintz=1;
    height=20;
    blocking=1;
    reclaimable=1;
    autoreclaimable=1;
    energy=50;
    metal=0;
    damage=15;
    flamable=1;
    spreadchance=30;
    reproduce=1;
    reproducearea=4;
    burnmax=60;
    featuredead=TreeDead;
}
[TreeDead]
{
    footprintx=1;
    footprintz=1;
    reclaimable=1;
    metal=5;
    featurereclamate=Pebble;
}
[Rock]
{
    footprintx=2;
    footprintz=2;
    blocking=1;
    indestructible=1;
    metal=100.4;
}
[Pebble]
{
    footprintx=1;
    footprintz=1;
}
[Unused]
{
}
";

    struct Fix {
        buf: Vec<u8>,
        rep: FeaturesReport,
        g: u32,
        bb: u32,
    }

    fn run(opts: FeaturesOptions, feats: &[(usize, usize, u8)]) -> Fix {
        let m = sim::manifest::manifest();
        let mut buf = vec![0u8; m.block_base as usize + 4 * 1024 * 1024];
        let g = m.block_base;
        let tnt = Tnt::parse(&tnt_with(&["Tree", "Rock", "Ghost"], feats)).unwrap();
        let ota = Ota::parse(OTA).unwrap();
        let mut cat = FeatureCatalog::default();
        cat.add_file("features/x.tdf", TDF);
        let rep = {
            let mut mem = Mem::new(&mut buf);
            let mut heap = SimHeap::new(g + 0x50000, 3 * 1024 * 1024);
            sim_map::load_parsed(&mut mem, &mut heap, g, 0, &tnt, &ota, "t", &sim_map::MapOptions { reveal_all: true, los_table_addr: Some(0x1000) }).unwrap();
            load_parsed(&mut mem, &mut heap, g, m.block_base, &cat, &tnt, &ota, &opts).unwrap()
        };
        Fix { buf, rep, g, bb: m.block_base }
    }

    #[test]
    fn numbering_and_links() {
        let f = run(FeaturesOptions { extra_types: vec!["Unused".into()], ..Default::default() }, &[]);
        // TNT records 0..3, mission Pebble 3, extra Unused 4, then links: Tree -> TreeDead 5,
        // TreeDead -> reclamate Pebble (already 3).
        assert_eq!(f.rep.names, ["Tree", "Rock", "Ghost", "Pebble", "Unused", "TreeDead"]);
        assert_eq!(f.rep.type_index("treedead"), Some(5));
        assert_eq!(f.rep.tnt_type_count, 3);
        assert!(f.rep.warnings.iter().any(|w| w.contains("Ghost")));
    }

    #[test]
    fn record_fields() {
        let mut f = run(FeaturesOptions::default(), &[]);
        let mem = Mem::new(&mut f.buf);
        let n = mem.ri32(f.g + game::FEATURE_COUNT as u32);
        assert_eq!(n, 5);
        let t = f.bb + mem.r32(f.g + game::FEATURES as u32);
        assert_eq!(mem.cstr(t), "Tree");
        assert_eq!(mem.cstr(t + feature::FILENAME as u32), "tree3d");
        assert_eq!(mem.ri16(t + feature::FOOTPRINT_X as u32), 1);
        assert_eq!(mem.r8(t + feature::HEIGHT as u32), 20);
        let fl = mem.r16(t + feature::FLAGS16 as u32);
        assert_eq!(fl, bits::NOOBJECT | bits::FLAMABLE | bits::BLOCKING | bits::RECLAIMABLE | bits::AUTORECLAIMABLE);
        assert_eq!(mem.r16(t + feature::DAMAGE as u32), 15);
        assert_eq!(f32::from_bits(mem.r32(t + feature::ENERGY as u32)), 50.0);
        assert_eq!(mem.r16(t + feature::BURN_TIME as u32), 60);
        assert_eq!(mem.r8(t + feature::SPREAD_CHANCE as u32), 30);
        assert_eq!(mem.r8(t + feature::SEED_CHANCE as u32), 1);
        assert_eq!(mem.r8(t + feature::SEED_SPREAD as u32), 4);
        assert_eq!(mem.r16(t + feature::DEAD as u32), 4); // TreeDead after Pebble (3)
        assert_eq!(mem.r16(t + feature::BURNT as u32), 0xffff);
        let rock = t + feature::SIZE as u32;
        assert_ne!(mem.r16(rock + feature::FLAGS16 as u32) & bits::INDESTRUCTIBLE, 0);
        assert_eq!(mem.ri16(rock + feature::FOOTPRINT_Z as u32), 2);
    }

    #[test]
    fn placement_and_footprints() {
        // tree at (1,1); rock (2x2) at (3,1); a tree at (4,2) overlaps the rock's footprint (refused).
        let mut f = run(FeaturesOptions::default(), &[(1, 1, 0), (3, 1, 1), (4, 2, 0)]);
        // plus the mission's Pebble at cell (4,1), which also overlaps the rock: refused.
        assert_eq!(f.rep.instance_count, 2);
        assert_eq!(f.rep.refused, 2);
        assert_eq!(f.rep.instances_by_type[0], 1);
        assert_eq!(f.rep.instances_by_type[1], 1);
        assert_eq!(f.rep.metal_stamped, 1);
        let mem = Mem::new(&mut f.buf);
        let cells = f.bb + mem.r32(f.g + game::CELLS as u32);
        let c = |x: u32, z: u32| cells + (z * 6 + x) * cell::SIZE as u32;
        assert_eq!(mem.r16(c(1, 1) + cell::FEATURE as u32), 0);
        assert_eq!(mem.r8(c(1, 1) + cell::FLAGS as u32) >> 3 & 15, 10);
        assert_eq!(mem.r16(c(3, 1) + cell::FEATURE as u32), 1);
        assert_eq!(mem.r16(c(4, 1) + cell::FEATURE as u32), 0xfffe);
        assert_eq!((mem.r8(c(4, 1) + cell::OFFSET_X as u32), mem.r8(c(4, 1) + cell::OFFSET_Y as u32)), (1, 0));
        assert_eq!((mem.r8(c(4, 2) + cell::OFFSET_X as u32), mem.r8(c(4, 2) + cell::OFFSET_Y as u32)), (1, 1));
        assert_eq!(mem.r16(c(0, 0) + cell::FEATURE as u32), 0xffff);
        assert_eq!(mem.r8(c(3, 2) + cell::METAL as u32), 100);
        assert_eq!(mem.r8(c(1, 1) + cell::METAL as u32), 0);
    }

    #[test]
    fn mission_feature_and_slot_payload() {
        let f = run(FeaturesOptions::default(), &[]);
        let p: Vec<_> = f.rep.placements.iter().filter(|p| p.source == Source::Ota).collect();
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].type_index, p[0].cell_x, p[0].cell_z), (3, 4, 1));
        let b = place_payload(p[0]);
        assert_eq!(i32::from_le_bytes(b[0..4].try_into().unwrap()), 32);
        assert_eq!(i32::from_le_bytes(b[12..16].try_into().unwrap()), 3);
        let mut calls = 0;
        place_via_slot(&f.rep.placements, |s, pl| {
            assert_eq!((s, pl.len()), ("features.Apply", 48));
            calls += 1;
            Ok(0)
        })
        .unwrap();
        assert_eq!(calls, f.rep.placements.len());
    }

    #[test]
    fn void_markers() {
        // record index 0xfc..: the legacy TNT turns the sentinel band into 0xffff, so markers are
        // exercised directly.
        let mut f = run(FeaturesOptions::default(), &[]);
        let mut mem = Mem::new(&mut f.buf);
        let st = place_direct(&mut mem, f.g, f.bb, &[Placement { type_index: VOID_PLACED, cell_x: 2, cell_z: 2, owner: 10, source: Source::Tnt }]);
        assert_eq!(st.markers, 1);
        let cells = f.bb + mem.r32(f.g + game::CELLS as u32);
        assert_eq!(mem.r16(cells + (2 * 6 + 2) * cell::SIZE as u32 + cell::FEATURE as u32), 0xfffc);
        // a marker is never removed by a placement over it
        let st = place_direct(&mut mem, f.g, f.bb, &[Placement { type_index: 0, cell_x: 2, cell_z: 2, owner: 10, source: Source::Tnt }]);
        assert_eq!(st.refused, 1);
    }
}
