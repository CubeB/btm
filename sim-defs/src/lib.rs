//! Fills the state block with the definitions the modules read: `Game.defs` (the unit types),
//! `Game.unitDefCount`, `Game.types` (zeroed model table), the movement class table, the weapon
//! table shell (zeroed) and `Game.sideDefs`. Local play-hack, conformance is not the goal.
//!
//! Pointer rule (docs/module-abi.md 7.1): a pointer stored in the block is a block offset
//! (address - `block_base`); the heap hands out linear addresses, so each is converted on store.

use files::tdf::{Document, Section};
use files::vfs::Fs;
use sim::alloc::SimHeap;
use sim::layout::{game, movement_class as mc, side_def as sd, sim_globals, unit_def as ud};
use sim::mem::Mem;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct DefsOptions {
    /// Linear address of the block's first byte (pointers stored in the block are offsets from it).
    pub block_base: u32,
    /// Apply the presentation module's test for what counts as a unit definition (version at most
    /// 3.1, the retail copyright line, read from an archive and not from the disk), so that both
    /// modules number the types alike. Turn off for fixtures and for modded loose units.
    pub strict_definitions: bool,
}

impl Default for DefsOptions {
    fn default() -> Self {
        DefsOptions { block_base: sim::manifest::manifest().block_base, strict_definitions: true }
    }
}

/// The raw files `load_defs_from` works on.
#[derive(Default)]
pub struct Sources {
    /// `(logical path, bytes, read from the disk rather than an archive)` of each `units/*.fbi`.
    pub units: Vec<(String, Vec<u8>, bool)>,
    pub moveinfo: Option<Vec<u8>>,
    pub sidedata: Option<Vec<u8>>,
    /// Each `download/*.tdf`.
    pub downloads: Vec<Vec<u8>>,
    /// `(builder unit name, bytes)` of each `guis/<name><k>.GUI` build page, pages in order.
    pub gui_pages: Vec<(String, Vec<u8>)>,
}

#[derive(Debug, Clone, Default)]
pub struct DefsReport {
    /// Unit types loaded (`unitDefCount` is this plus 1: slot 0 stays empty).
    pub unit_count: u32,
    pub names: Vec<String>, // index 0 is ""
    pub defs_addr: u32,
    pub types_addr: u32,
    pub movement_classes: u32,
    pub weapons: u32,
    pub sides: Vec<(String, String)>, // (name, commander unitname)
    pub builders_with_ids: u32,
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
}

impl DefsReport {
    /// The type index (1-based, as the presentation module numbers them) of a unit name, ignoring case.
    pub fn unit_index(&self, name: &str) -> Option<u32> {
        self.names.iter().position(|n| !n.is_empty() && n.eq_ignore_ascii_case(name)).map(|i| i as u32)
    }
    /// Linear address of `defs[index]`.
    pub fn unit_def_addr(&self, index: u32) -> u32 {
        self.defs_addr + index * ud::SIZE as u32
    }
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

fn s_str(s: &Section, key: &str) -> String {
    latin1(s.string_value(key, b"").0)
}

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// Reads `units/*.fbi`, `gamedata/moveinfo.tdf`, `gamedata/sidedata.tdf` and `download/*.tdf` from the
/// namespace and calls `load_defs_from`.
pub fn unit_fbi_text(vfs: &Fs, name: &str) -> Option<String> {
    vfs.read_file(name).ok().map(|b| b.iter().map(|&c| if c.is_ascii() { c as char } else { (63u8) as char }).collect())
}

pub fn load_defs(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    globals_addr: u32,
    vfs: &Fs,
    opts: &DefsOptions,
) -> Result<DefsReport, String> {
    let mut src = Sources::default();
    let list = |dir: &str, ext: &str| -> Vec<files::vfs::EntryInfo> {
        vfs.read_dir(dir)
            .map(|v| {
                v.into_iter()
                    .filter(|e| !e.is_dir && e.name.len() > ext.len() && e.name[e.name.len() - ext.len()..].eq_ignore_ascii_case(ext.as_bytes()))
                    .collect()
            })
            .unwrap_or_default()
    };
    for e in list("units", ".fbi") {
        let Ok(bytes) = vfs.read_file(&e.path) else { continue };
        src.units.push((latin1(&e.path), bytes, e.source.provider_type == "directory"));
    }
    if src.units.is_empty() {
        return Err("no units/*.fbi found in the file namespace".into());
    }
    src.moveinfo = vfs.read_file("gamedata/moveinfo.tdf").ok();
    src.sidedata = vfs.read_file("gamedata/sidedata.tdf").ok();
    let stems: Vec<String> = src.units.iter().filter_map(|(p, _, _)| p.rsplit(['/', '\\']).next()).map(|f| f.split('.').next().unwrap_or("").to_string()).collect();
    for stem in stems {
        for k in 1..=20 {
            match vfs.read_file(format!("guis/{stem}{k}.gui")) {
                Ok(b) => src.gui_pages.push((stem.clone(), b)),
                Err(_) => break,
            }
        }
    }
    for e in list("download", ".tdf") {
        if let Ok(b) = vfs.read_file(&e.path) {
            src.downloads.push(b);
        }
    }
    load_defs_from(mem, heap, game_addr, globals_addr, &src, opts)
}

const COPYRIGHT: &[u8] = b"Copyright 0000 Humongous Entertainment. All rights reserved.";
const DEFAULT_COPYRIGHT: &[u8] = b"Run to the Village!  Warn your brother!";

/// The presentation module's `is_definition` (units/<x>.fbi accepted as a type).
fn is_definition(ui: &Section, from_disk: bool) -> bool {
    let v = files::tdf::parse_tdf_float(ui.string_value("version", b"").0);
    let major = v as i32;
    let minor = ((v - major as f64) * 10.0) as i32;
    if !(major < 3 || (major == 3 && minor <= 1)) {
        return false;
    }
    let c = ui.string_value("copyright", DEFAULT_COPYRIGHT).0;
    if c.len() > 79 {
        return false;
    }
    let mut buf = c.to_vec();
    if buf.len() >= 14 {
        buf[10..14].copy_from_slice(b"0000");
    }
    buf == COPYRIGHT && !from_disk
}

struct Class {
    name: String,
    fx: i32,
    fz: i32,
    max_water: i32,
    min_water: i32,
    max_slope: i32,
    bad_slope: i32,
    max_wslope: i32,
    bad_wslope: i32,
}

struct Ctx<'a> {
    classes: &'a [Option<Class>],
    class_addr_off: u32, // block offset of g_movementClasses[0]
    /// per unit index: ids (type numbers) it can build
    ids: &'a HashMap<u32, Vec<u16>>,
}

pub fn load_defs_from(
    mem: &mut Mem,
    heap: &mut SimHeap,
    game_addr: u32,
    globals_addr: u32,
    src: &Sources,
    opts: &DefsOptions,
) -> Result<DefsReport, String> {
    let base = opts.block_base;
    let off = |a: u32| a.wrapping_sub(base);
    let mut rep = DefsReport::default();

    // --- the unit files, filtered and sorted exactly as presentation/src/defs.rs does
    struct U {
        doc: Document,
        name: String,
        path: String,
    }
    let mut units: Vec<U> = Vec::new();
    for (path, bytes, from_disk) in &src.units {
        let doc = match Document::parse(bytes) {
            Ok(d) => d,
            Err(e) => {
                rep.skipped.push(format!("{path}: {e}"));
                continue;
            }
        };
        let Some(ui) = doc.root().section("unitinfo") else { continue };
        if opts.strict_definitions && !is_definition(ui, *from_disk) {
            rep.skipped.push(format!("{path}: not a definition"));
            continue;
        }
        let name = s_str(ui, "unitname");
        units.push(U { doc, name, path: path.clone() });
    }
    units.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase())); // stable
    let n = units.len() as u32;
    let count = n + 1;
    rep.unit_count = n;
    rep.names = std::iter::once(String::new()).chain(units.iter().map(|u| u.name.clone())).collect();

    // --- movement classes
    let mut classes: Vec<Option<Class>> = (0..32).map(|_| None).collect();
    if let Some(b) = &src.moveinfo {
        if let Ok(doc) = Document::parse(b) {
            for (k, slot) in classes.iter_mut().enumerate() {
                if let Some(s) = doc.root().section(format!("class{k}")) {
                    *slot = Some(Class {
                        name: s_str(s, "name"),
                        fx: s.int_value("footprintx", 1),
                        fz: s.int_value("footprintz", 1),
                        max_water: s.int_value("maxwaterdepth", 0),
                        min_water: s.int_value("minwaterdepth", -10000),
                        max_slope: s.int_value("maxslope", 0),
                        bad_slope: s.int_value("badslope", 0),
                        max_wslope: s.int_value("maxwaterslope", 0),
                        bad_wslope: s.int_value("badwaterslope", 0),
                    });
                }
            }
        }
    } else {
        rep.warnings.push("gamedata/moveinfo.tdf not found: no movement classes".into());
    }
    let table = globals_addr + sim_globals::G_MOVEMENT_CLASSES as u32;
    mem.fill(table, sim_globals::G_MOVEMENT_CLASSES_SIZE as u32, 0);
    for (k, c) in classes.iter().enumerate() {
        let Some(c) = c else { continue };
        let e = table + (k * mc::SIZE) as u32;
        let p = heap.alloc(mem, c.name.len() as u32 + 1);
        if p != 0 {
            mem.write_cstr(p, &c.name, c.name.len() as u32 + 1);
            mem.w32(e + mc::NAME as u32, off(p));
        }
        mem.w16(e + mc::FOOTPRINT_X as u32, c.fx as u16);
        mem.w16(e + mc::FOOTPRINT_Z as u32, c.fz as u16);
        mem.w16(e + mc::MAX_WATER_DEPTH as u32, c.max_water as u16);
        mem.w16(e + mc::MIN_WATER_DEPTH as u32, c.min_water as u16);
        mem.w8(e + mc::MAX_SLOPE as u32, c.max_slope as u8);
        mem.w8(e + mc::BAD_SLOPE as u32, c.bad_slope as u8);
        mem.w8(e + mc::MAX_WATER_SLOPE as u32, c.max_wslope as u8);
        mem.w8(e + mc::BAD_WATER_SLOPE as u32, c.bad_wslope as u8);
    }
    rep.movement_classes = classes.iter().flatten().count() as u32;

    // --- build lists from the download entries
    let mut by_lower: HashMap<String, u32> = HashMap::new();
    for (i, u) in units.iter().enumerate() {
        by_lower.entry(lower(&u.name)).or_insert(i as u32 + 1);
    }
    let mut ids: HashMap<u32, Vec<u16>> = HashMap::new();
    for (builder, bytes) in &src.gui_pages {
        let (Some(&bu), Ok(doc)) = (by_lower.get(&lower(builder)), Document::parse(bytes)) else { continue };
        for g in doc.root().sections() {
            let Some(nm) = g.section("common").map(|c| lower(&s_str(c, "name"))) else { continue };
            if let Some(&bt) = by_lower.get(&nm) {
                let v = ids.entry(bu).or_default();
                if bt != bu && !v.contains(&(bt as u16)) {
                    v.push(bt as u16);
                }
            }
        }
    }
    let mut entries: Vec<(u32, i32, i32, u32)> = Vec::new(); // (builder, menu, button, built)
    for b in &src.downloads {
        let Ok(doc) = Document::parse(b) else { continue };
        for s in doc.root().sections() {
            let (Some(&bu), Some(&bt)) =
                (by_lower.get(&lower(&s_str(s, "unitmenu"))), by_lower.get(&lower(&s_str(s, "unitname"))))
            else {
                continue;
            };
            entries.push((bu, s.int_value("menu", 0), s.int_value("button", 0), bt));
        }
    }
    entries.sort_by_key(|e| (e.0, e.1, e.2)); // stable
    for (bu, _, _, bt) in entries {
        let v = ids.entry(bu).or_default();
        if !v.contains(&(bt as u16)) {
            v.push(bt as u16);
        }
    }

    // --- Game.defs / types
    let defs = heap.alloc(mem, count * ud::SIZE as u32);
    let types = heap.alloc(mem, count * 4);
    if defs == 0 || types == 0 {
        return Err("the heap has no room for the unit definitions".into());
    }
    rep.defs_addr = defs;
    rep.types_addr = types;
    mem.w32(game_addr + game::DEFS as u32, off(defs));
    mem.w32(game_addr + game::TYPES as u32, off(types));
    mem.w32(game_addr + game::UNIT_DEF_COUNT as u32, count);

    let ctx = Ctx { classes: &classes, class_addr_off: off(table), ids: &ids };
    for (i, u) in units.iter().enumerate() {
        let idx = i as u32 + 1;
        let Some(ui) = u.doc.root().section("unitinfo") else { continue };
        write_unit(mem, heap, base, defs + idx * ud::SIZE as u32, idx, ui, &ctx, &mut rep)?;
        let _ = &u.path;
    }

    // --- weapon table shell: zeroed, no entries
    mem.fill(game_addr + game::WEAPONS as u32, game::WEAPONS_SIZE as u32, 0);
    rep.weapons = 0;

    // --- side data
    let sides = game_addr + game::SIDE_DEFS as u32;
    mem.fill(sides, game::SIDE_DEFS_SIZE as u32, 0);
    if let Some(b) = &src.sidedata {
        if let Ok(doc) = Document::parse(b) {
            let mut k = 0usize;
            for s in doc.root().sections() {
                if !s.name().starts_with(b"side") || k >= game::SIDE_DEFS_COUNT {
                    continue;
                }
                let e = sides + (k * sd::SIZE) as u32;
                let name = s_str(s, "name");
                let cmd = s_str(s, "commander");
                mem.write_cstr(e + sd::NAME as u32, &name, sd::NAME_SIZE as u32);
                mem.write_cstr(e + sd::NAMEPREFIX as u32, &s_str(s, "nameprefix"), sd::NAMEPREFIX_SIZE as u32);
                mem.write_cstr(e + sd::COMMANDER as u32, &cmd, sd::COMMANDER_SIZE as u32);
                rep.sides.push((name, cmd));
                k += 1;
            }
        }
    } else {
        rep.warnings.push("gamedata/sidedata.tdf not found".into());
    }
    rep.builders_with_ids = ids.len() as u32;
    Ok(rep)
}

fn yard_byte(c: u8) -> Option<u8> {
    Some(match c {
        b'.' => 0x00,
        b'f' => 0x6f,
        b'o' => 0x2f,
        b'c' => 0x2d,
        b'O' => 0x2b,
        b'w' => 0x37,
        b'C' => 0x35,
        b'y' => 0x29,
        b'Y' => 0x31,
        b'G' => 0x8f,
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
fn write_unit(
    mem: &mut Mem,
    heap: &mut SimHeap,
    base: u32,
    d: u32,
    idx: u32,
    s: &Section,
    ctx: &Ctx,
    rep: &mut DefsReport,
) -> Result<(), String> {
    let f = |o: usize| d + o as u32;
    let unitname = s_str(s, "unitname");
    let name = match s_str(s, "name") {
        n if n.is_empty() => unitname.clone(),
        n => n,
    };
    mem.write_cstr(f(ud::NAME), &name, ud::NAME_SIZE as u32);
    mem.write_cstr(f(ud::UNITNAME), &unitname, ud::UNITNAME_SIZE as u32);
    mem.write_cstr(f(ud::DESCRIPTION), &s_str(s, "description"), ud::DESCRIPTION_SIZE as u32);
    let obj = match s_str(s, "objectname") {
        n if n.is_empty() => unitname.clone(),
        n => n,
    };
    mem.write_cstr(f(ud::OBJECTNAME), &obj, ud::OBJECTNAME_SIZE as u32);
    mem.write_cstr(f(ud::SIDE), &s_str(s, "side"), ud::SIDE_SIZE as u32);

    let i = |k: &str| s.int_value(k, 0);
    let fl = |k: &str| s.float_value(k, 0.0);
    let fx16 = |k: &str| s.fixed_value(k, 0);
    let b = |k: &str| i(k) != 0;

    // movement class: a block offset of the table entry, 0 for none
    let mcname = s_str(s, "movementclass");
    let class = ctx.classes.iter().enumerate().find_map(|(k, c)| match c {
        Some(c) if !mcname.is_empty() && c.name.eq_ignore_ascii_case(&mcname) => Some((k, c)),
        _ => None,
    });
    if let Some((k, _)) = class {
        mem.w32(f(ud::MOVEMENTCLASS), ctx.class_addr_off + (k * mc::SIZE) as u32);
    } else if !mcname.is_empty() {
        rep.warnings.push(format!("{unitname}: movement class {mcname} not in moveinfo.tdf"));
    }

    // footprint: the class one for a unit with a class (as presentation does), else the FBI's
    let (fx, fz) = match class {
        Some((_, c)) => (c.fx, c.fz),
        None => (s.int_value("footprintx", 1), s.int_value("footprintz", 1)),
    };
    mem.w16(f(ud::FOOTPRINTX), fx as u16);
    mem.w16(f(ud::FOOTPRINTZ), fz as u16);
    mem.w32(f(ud::MAX_THIS_UNIT), s.int_value("maxthisunit", -1) as u32);
    mem.w16(f(ud::ID), idx as u16);

    // yard map
    let y = s.string_value("yardmap", b"").0;
    if !y.is_empty() {
        let cells = (fx.max(0) * fz.max(0)) as usize;
        let mut bytes: Vec<u8> = Vec::new();
        for &c in y {
            if bytes.len() >= cells {
                break;
            }
            if let Some(v) = yard_byte(c) {
                bytes.push(v);
            }
        }
        if !bytes.is_empty() && cells > 0 {
            let last = *bytes.last().unwrap_or(&0);
            bytes.resize(cells, last);
            let p = heap.alloc(mem, cells as u32);
            if p != 0 {
                mem.slice_mut(p, cells as u32).copy_from_slice(&bytes);
                mem.w32(f(ud::YARDMAP), p.wrapping_sub(base));
            }
        }
    }

    // costs and economy (floats as authored)
    let wf = |mem: &mut Mem, o: usize, v: f64| mem.w32(f(o), (v as f32).to_bits());
    wf(mem, ud::ENERGY_COST, fl("buildcostenergy"));
    wf(mem, ud::METAL_COST, fl("buildcostmetal"));
    wf(mem, ud::ENERGYMAKE, fl("energymake"));
    wf(mem, ud::ENERGYUSE, fl("energyuse"));
    wf(mem, ud::METALMAKE, fl("metalmake"));
    wf(mem, ud::EXTRACTS_METAL, fl("extractsmetal"));
    wf(mem, ud::WINDGENERATOR, fl("windgenerator"));
    wf(mem, ud::TIDALGENERATOR, fl("tidalgenerator"));
    wf(mem, ud::CLOAKCOST, fl("cloakcost"));
    wf(mem, ud::CLOAKCOSTMOVING, fl("cloakcostmoving"));
    wf(mem, ud::ENERGYSTORAGE, fl("energystorage"));
    wf(mem, ud::METALSTORAGE, fl("metalstorage"));
    mem.w32(f(ud::BUILDTIME), i("buildtime") as u32);
    mem.w16(f(ud::BUILD_RATE), i("workertime") as u16);
    mem.w32(f(ud::MAX_HEALTH), i("maxdamage") as u32);
    mem.w8(f(ud::MAKES_METAL), fl("makesmetal") as i32 as u8);

    // motion: 16.16 fixed
    mem.wi32(f(ud::MAXVELOCITY), fx16("maxvelocity"));
    mem.wi32(f(ud::MAXSLOPEVELOCITY), fx16("maxslopevelocity"));
    mem.wi32(f(ud::BRAKERATE), fx16("brakerate"));
    mem.wi32(f(ud::ACCELERATION), fx16("acceleration"));
    mem.wi32(f(ud::BANKSCALE), fx16("bankscale"));
    mem.wi32(f(ud::PITCHSCALE), fx16("pitchscale"));
    mem.wi32(f(ud::DAMAGEMODIFIER), fx16("damagemodifier"));
    mem.wi32(f(ud::MOVERATE1), i("moverate1"));
    mem.wi32(f(ud::MOVERATE2), i("moverate2"));
    mem.w16(f(ud::TURNRATE), i("turnrate") as u16);
    mem.w16(f(ud::MAXWATERDEPTH), s.int_value("maxwaterdepth", class.map_or(0, |(_, c)| c.max_water)) as u16);
    mem.w16(f(ud::MINWATERDEPTH), s.int_value("minwaterdepth", class.map_or(-10000, |(_, c)| c.min_water)) as u16);
    mem.w8(f(ud::MAXSLOPE), s.int_value("maxslope", class.map_or(0, |(_, c)| c.max_slope)) as u8);
    mem.w8(f(ud::MAXWATERSLOPE), s.int_value("maxwaterslope", class.map_or(0, |(_, c)| c.max_wslope)) as u8);
    mem.w16(f(ud::ALTITUDE), i("cruisealt") as u16);
    mem.w16(f(ud::ATTACKRUNLENGTH), i("attackrunlength") as u16);
    mem.w16(f(ud::KAMIKAZEDISTANCE), i("kamikazedistance") as u16);
    mem.w16(f(ud::MANEUVERLEASHLENGTH), i("maneuverleashlength") as u16);
    mem.w16(f(ud::SORTBIAS), i("sortbias") as u16);
    mem.w16(f(ud::BUILDANGLE), i("buildangle") as u16);
    mem.w8(f(ud::DRAFT), i("waterline") as u8);
    mem.w8(f(ud::CAPACITY), i("transportsize") as u8);
    mem.w8(f(ud::TRANSPORTCAPACITY), i("transportcapacity") as u8);

    // senses (shorts)
    mem.w16(f(ud::RANGE), i("sightdistance") as u16);
    mem.w16(f(ud::RADARDISTANCE), i("radardistance") as u16);
    mem.w16(f(ud::SONARDISTANCE), i("sonardistance") as u16);
    mem.w16(f(ud::RADARDISTANCEJAM), i("radardistancejam") as u16);
    mem.w16(f(ud::SONARDISTANCEJAM), i("sonardistancejam") as u16);
    mem.w16(f(ud::MINCLOAKDISTANCE), i("mincloakdistance") as u16);

    // capability flags
    let canmove = b("canmove");
    let maxvel = fx16("maxvelocity");
    let mobile = canmove && (maxvel > 0 || class.is_some());
    let builder = b("builder");
    let flying = b("canfly");
    let hover = b("canhover");
    let floater = b("floater");
    let ids = ctx.ids.get(&idx);
    let nids = ids.map_or(0, |v| v.len());
    mem.w8(f(ud::MOBILE), mobile as u8);
    mem.w16(f(ud::BUILD_RANGE), s.int_value("builddistance", if builder { 80 } else { 0 }) as u16);

    let mut f1: u32 = (s.int_value("standingmoveorder", 1) as u32 & 3) | ((s.int_value("standingfireorder", 2) as u32 & 3) << 2) | 0x80_0000; // stances; can be created
    if s.int_value("zbuffer", 1) & 1 != 0 {
        f1 |= 0x80;
    }
    if mobile {
        f1 |= 0x20;
    }
    if builder {
        f1 |= 0x40;
    }
    if b("stealth") {
        f1 |= 0x100;
    }
    if b("init_cloaked") || b("initcloaked") {
        f1 |= 0x10;
    }
    if flying {
        f1 |= 0x800;
    }
    if floater || hover {
        f1 |= 0x1000;
    }
    if mobile && !flying && (hover || !floater) {
        f1 |= 0x10_0000; // stands on the ground height (no model needed)
    }
    if b("activatewhenbuilt") {
        f1 |= 0x4_0000;
    }
    if b("hoverattack") {
        f1 |= 0x800_0000;
    }
    if b("kamikaze") {
        f1 |= 0x1000_0000;
    }
    mem.w32(f(ud::FLAGS1), f1);

    let canattack = b("canattack");
    let mut f2: u32 = 0x10_0000 | 0x40_0000;
    if canmove {
        f2 |= 0x80;
    }
    if mobile {
        f2 |= 0x8;
    }
    if b("mobilestandorders") {
        f2 |= 0x1;
    }
    if b("firestandorders") {
        f2 |= 0x2;
    }
    if canattack {
        f2 |= 0x10;
    }
    if b("canguard") {
        f2 |= 0x20;
    }
    if b("canpatrol") {
        f2 |= 0x40;
    }
    if builder || b("canrepair") {
        f2 |= 0x200;
    }
    if b("canreclamate") || b("canreclaim") {
        f2 |= 0x400;
    }
    if b("canresurrect") {
        f2 |= 0x800;
    }
    if b("cancapture") {
        f2 |= 0x1000;
    }
    if fl("cloakcost") > 0.0 {
        f2 |= 0x2000;
    }
    if b("onoffable") {
        f2 |= 0x4;
    }
    if i("transportcapacity") > 0 {
        f2 |= 0x100;
    }
    if b("candgun") || b("commander") {
        f2 |= 0x4000;
    }
    mem.w32(f(ud::FLAGS2), f2);

    // build list
    if let Some(v) = ids.filter(|v| !v.is_empty()) {
        let p = heap.alloc(mem, nids as u32 * 2);
        if p != 0 {
            for (k, t) in v.iter().enumerate() {
                mem.w16(p + k as u32 * 2, *t);
            }
            mem.w32(f(ud::IDS), p.wrapping_sub(base));
            mem.w32(f(ud::COUNT), nids as u32);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
