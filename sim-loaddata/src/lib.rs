//! sim-loaddata: loads each unit type's 3DO model and COB script into the `load_data` region, in the in-memory
//! layouts of docs/module-abi.md section 7.1, and points `UnitDef.data` and `Game.types[ty]` at them.
//! Local, unofficial play-hack.
//!
//! Call it right after `sim_defs::load_defs` (it needs the filled `UnitDef`s: footprint and the unit name):
//!
//! ```ignore
//! let units: Vec<UnitRef> = (1..=rep.unit_count).map(|i| UnitRef::from_defs(&mem, &rep, i)).collect();
//! let r = load_unit_data(&mut mem, ld_base, ld_size, ld_base + 0x40000, block_base, &fs, &units)?;
//! ```
//!
//! Encoding (all of it load data, so every pointer is a LINEAR ADDRESS, never a block offset):
//! - `UnitDef.data` (offset 398) = address of the script's 44-byte table; 0 when the unit has no script or no model.
//! - `Game.types[ty]` (a 4-byte entry at `UnitRef::type_entry_addr`, a block field that holds a linear address,
//!   ABI 7.1 table) = address of the model's first node (the root); 0 when the model is missing.
//! - inside a model/script every pointer is a linear address of the copy.
//! Nothing is shared between units; nothing writes the class word table or any address below `first_free`.

use files::cob::{self, Program};
use files::three_do::ThreeDo;
use files::vfs::Fs;
use sim::layout::unit_def as ud;
use sim::mem::Mem;

/// One unit type to load. `def_addr` is the linear address of `Game.defs[type_index]`; `type_entry_addr` the linear
/// address of `Game.types[type_index]` (`DefsReport::types_addr + 4 * type_index`).
#[derive(Clone, Debug)]
pub struct UnitRef {
    pub type_index: u32,
    /// `scripts/<unit_name>.cob`
    pub unit_name: String,
    /// `objects3d/<object_name>.3do`
    pub object_name: String,
    pub def_addr: u32,
    pub type_entry_addr: u32,
}

impl UnitRef {
    /// Builds the reference of type `index` of a `DefsReport`, reading the names back from the `UnitDef`.
    pub fn from_defs(mem: &Mem, rep: &DefsLike, index: u32) -> UnitRef {
        let def_addr = rep.defs_addr + index * ud::SIZE as u32;
        UnitRef {
            type_index: index,
            unit_name: mem.cstr(def_addr + ud::UNITNAME as u32),
            object_name: mem.cstr(def_addr + ud::OBJECTNAME as u32),
            def_addr,
            type_entry_addr: rep.types_addr + 4 * index,
        }
    }
}

/// The two numbers of a `sim_defs::DefsReport` that `UnitRef::from_defs` needs (so this crate does not depend on sim-defs).
#[derive(Clone, Copy, Debug)]
pub struct DefsLike {
    pub defs_addr: u32,
    pub types_addr: u32,
}

#[derive(Clone, Debug, Default)]
pub struct LoadOptions {
    /// Load only these unit names (ASCII case-insensitive); every other unit is reported `Skipped`. `None`: all.
    pub only: Option<Vec<String>>,
    /// Do not write model-derived `UnitDef` fields (extents, checksum).
    pub keep_def_fields: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnitStatus {
    /// Model and script loaded.
    Ok,
    /// Model loaded, no script file: `data` stays 0 (the unit gets `CreateObjectState`).
    OkNoScript,
    /// Not in the requested subset.
    Skipped,
    /// A file is missing (`objects3d/..3do` or, with the model also missing, the script): `data` and the types entry stay 0.
    MissingModel,
    ParseError(String),
    /// The region was full before this unit.
    NoRoom,
}

#[derive(Clone, Debug)]
pub struct UnitReport {
    pub type_index: u32,
    pub unit_name: String,
    pub status: UnitStatus,
    pub model_addr: u32,
    pub script_addr: u32,
    pub model_bytes: u32,
    pub script_bytes: u32,
    /// nodes of the 3DO, and piece names of the COB (0 without a script)
    pub model_pieces: u32,
    pub script_pieces: u32,
    /// `files::cob::content_checksum` of the .cob bytes (what `services.GetCobChecksum(script_addr)` should answer)
    pub checksum: u32,
}

#[derive(Clone, Debug, Default)]
pub struct LoadDataReport {
    pub units: Vec<UnitReport>,
    /// Bytes written (from `first_free` to `next_free`).
    pub bytes_used: u32,
    /// Bytes every unit asked for, including those that did not fit.
    pub bytes_wanted: u32,
    /// Bytes beyond the region the wanted total came to (0 when it all fit).
    pub overflow: u32,
    pub next_free: u32,
}

impl LoadDataReport {
    pub fn count(&self, f: impl Fn(&UnitStatus) -> bool) -> usize {
        self.units.iter().filter(|u| f(&u.status)).count()
    }
}

fn align(v: u32, a: u32) -> u32 {
    (v + a - 1) & !(a - 1)
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// Model-derived numbers for the `UnitDef`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelInfo {
    pub pieces: u32,
    /// `ThreeDo::model_top` (16.16): `UnitDef.modelMaxY`.
    pub top: i32,
}

/// Builds the in-memory model for a copy at linear address `base` (a multiple of 4): nodes in file-walk order (the
/// root first, so `base` is the root node), then per node its vertices (x and z negated), its faces and their 16-bit
/// indices, then the strings. Node: state 0, vertex count, face count, first face (0 or -1), box = the node's
/// translation (x, z negated), name ptr, vertices ptr, faces ptr, sibling ptr, child ptr.
pub fn build_model(m: &ThreeDo, base: u32) -> Vec<u8> {
    let n = m.objects.len();
    let mut size = 52 * n as u32;
    let mut vtx = vec![0u32; n];
    let mut fcs = vec![0u32; n];
    for (i, o) in m.objects.iter().enumerate() {
        vtx[i] = base + size;
        size += 12 * o.vertices.len() as u32;
        fcs[i] = base + size;
        size += 32 * o.primitives.len() as u32;
    }
    // indices and strings
    let mut idx_at: Vec<Vec<u32>> = Vec::new();
    for o in &m.objects {
        let mut v = Vec::new();
        for p in &o.primitives {
            v.push(base + size);
            size += align(2 * p.vertex_indices.len() as u32, 4);
        }
        idx_at.push(v);
    }
    let mut name_at = Vec::new();
    let mut tex_at: Vec<Vec<u32>> = Vec::new();
    for o in &m.objects {
        name_at.push(base + size);
        size += align(o.name.len() as u32 + 1, 4);
        let mut v = Vec::new();
        for p in &o.primitives {
            if p.texture_name.is_empty() {
                v.push(0);
            } else {
                v.push(base + size);
                size += align(p.texture_name.len() as u32 + 1, 4);
            }
        }
        tex_at.push(v);
    }
    let mut b = vec![0u8; size as usize];
    let ptr = |i: i32| if i < 0 { 0 } else { base + 52 * i as u32 };
    for (i, o) in m.objects.iter().enumerate() {
        let a = 52 * i;
        put32(&mut b, a + 4, o.vertices.len() as u32);
        put32(&mut b, a + 8, o.primitives.len() as u32);
        put32(&mut b, a + 12, if o.primitives.is_empty() { u32::MAX } else { 0 });
        put32(&mut b, a + 16, o.translation[0].wrapping_neg() as u32);
        put32(&mut b, a + 20, o.translation[1] as u32);
        put32(&mut b, a + 24, o.translation[2].wrapping_neg() as u32);
        put32(&mut b, a + 28, name_at[i]);
        put32(&mut b, a + 36, vtx[i]);
        put32(&mut b, a + 40, fcs[i]);
        put32(&mut b, a + 44, ptr(o.next_sibling));
        put32(&mut b, a + 48, ptr(o.first_child));
        let v0 = (vtx[i] - base) as usize;
        for (k, v) in o.vertices.iter().enumerate() {
            put32(&mut b, v0 + 12 * k, v.x.wrapping_neg() as u32);
            put32(&mut b, v0 + 12 * k + 4, v.y as u32);
            put32(&mut b, v0 + 12 * k + 8, v.z.wrapping_neg() as u32);
        }
        let f0 = (fcs[i] - base) as usize;
        for (k, p) in o.primitives.iter().enumerate() {
            let f = f0 + 32 * k;
            put32(&mut b, f, p.color_index);
            put32(&mut b, f + 4, p.vertex_indices.len() as u32);
            put32(&mut b, f + 12, idx_at[i][k]);
            // GUESS: a textured face holds a pointer to its texture name in the picture word, flag bit 0 set.
            put32(&mut b, f + 16, tex_at[i][k]);
            put32(&mut b, f + 28, (!p.texture_name.is_empty()) as u32);
            let ia = (idx_at[i][k] - base) as usize;
            for (j, ix) in p.vertex_indices.iter().enumerate() {
                b[ia + 2 * j..ia + 2 * j + 2].copy_from_slice(&ix.to_le_bytes());
            }
            if tex_at[i][k] != 0 {
                let ta = (tex_at[i][k] - base) as usize;
                b[ta..ta + p.texture_name.len()].copy_from_slice(&p.texture_name);
            }
        }
        let na = (name_at[i] - base) as usize;
        b[na..na + o.name.len()].copy_from_slice(&o.name);
    }
    b
}

/// Builds the in-memory script for a copy at linear address `base`: the 44-byte table, then the entries, the name
/// pointers, the piece-name pointers, the code, then the strings. The pairs table is empty (count 0, pointer at the
/// end of the code); word 12 holds the code length in words.
pub fn build_script(p: &Program, base: u32) -> Vec<u8> {
    let ns = p.script_names().len() as u32;
    let np = p.pieces().len() as u32;
    let nc = p.code().len() as u32;
    let entries = base + 44;
    let names = entries + 4 * ns;
    let pieces = names + 4 * ns;
    let code = pieces + 4 * np;
    let pairs = code + 4 * nc;
    let mut size = pairs + 0 - base;
    let mut str_at = Vec::new();
    for s in p.script_names().iter().chain(p.pieces().iter()) {
        str_at.push(base + size);
        size += align(s.len() as u32 + 1, 4);
    }
    let mut b = vec![0u8; size as usize];
    for (i, v) in [4, ns, np, nc, p.statics() as u32, 0, entries, names, pieces, code, pairs].iter().enumerate() {
        put32(&mut b, 4 * i, *v);
    }
    for (k, e) in p.scripts_by_id().iter().enumerate() {
        put32(&mut b, 44 + 4 * k, *e as u32);
    }
    for (k, s) in p.script_names().iter().chain(p.pieces().iter()).enumerate() {
        let at = if (k as u32) < ns { (names - base) as usize + 4 * k } else { (pieces - base) as usize + 4 * (k - ns as usize) };
        put32(&mut b, at, str_at[k]);
        let sa = (str_at[k] - base) as usize;
        b[sa..sa + s.len()].copy_from_slice(s);
    }
    for (k, w) in p.code().iter().enumerate() {
        put32(&mut b, (code - base) as usize + 4 * k, *w);
    }
    b
}

/// Writes the model-derived `UnitDef` fields. X and Z extents are the footprint's (+-footprint * 8 pixels in 16.16:
/// the recorded commander, footprint 2x2, has +-1048576), Y from `model_top`; sizes are max - min.
/// Overlaps of the layout (`modelSizeZ` high half is `height180`, `radius` is at 386) follow from the plain writes.
pub fn write_def_fields(mem: &mut Mem, def: u32, info: &ModelInfo, checksum: Option<u32>) {
    let fx = mem.r16(def + ud::FOOTPRINTX as u32) as i32;
    let fz = mem.r16(def + ud::FOOTPRINTZ as u32) as i32;
    let hx = fx.wrapping_mul(8 * 65536);
    let hz = fz.wrapping_mul(8 * 65536);
    let w = |m: &mut Mem, o: usize, v: i32| m.wi32(def + o as u32, v);
    w(mem, ud::MODEL_MIN_X, -hx);
    w(mem, ud::MODEL_MIN_Y, 0);
    w(mem, ud::MODEL_MIN_Z, -hz);
    w(mem, ud::MODEL_MAX_X, hx);
    w(mem, ud::MODEL_MAX_Y, info.top);
    w(mem, ud::MODEL_MAX_Z, hz);
    w(mem, ud::MODEL_SIZE_X, hx.wrapping_mul(2));
    w(mem, ud::MODEL_SIZE_Y, info.top);
    w(mem, ud::MODEL_SIZE_Z, hz.wrapping_mul(2));
    w(mem, ud::RADIUS, hx.max(hz));
    if let Some(c) = checksum {
        mem.w32(def + ud::SCRIPT_CHECKSUM as u32, c);
    }
}

struct Built {
    model: Vec<u8>,
    script: Option<Vec<u8>>,
    info: ModelInfo,
    script_pieces: u32,
    checksum: u32,
}

fn read(vfs: &Fs, path: &str) -> Result<Option<Vec<u8>>, String> {
    match vfs.read_file(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.is_not_found() => Ok(None),
        Err(e) => Err(format!("{path}: {e}")),
    }
}

/// Parses both files; the blobs are built later, once the address is known (they hold absolute addresses), so this
/// returns the parsed forms and the sizes.
fn parse_unit(vfs: &Fs, u: &UnitRef) -> Result<Option<(ThreeDo, Option<(Program, u32)>)>, String> {
    let Some(mb) = read(vfs, &format!("objects3d/{}.3do", u.object_name))? else { return Ok(None) };
    let model = ThreeDo::parse(&mb).map_err(|e| format!("{}.3do: {e}", u.object_name))?;
    let script = match read(vfs, &format!("scripts/{}.cob", u.unit_name))? {
        None => None,
        Some(sb) => {
            let p = Program::load(&sb).map_err(|e| format!("{}.cob: {e}", u.unit_name))?;
            Some((p, cob::content_checksum(&sb)))
        }
    };
    Ok(Some((model, script)))
}

fn model_size(m: &ThreeDo) -> u32 {
    build_model_size(m)
}

fn build_model_size(m: &ThreeDo) -> u32 {
    // exact size without building: mirrors build_model's arithmetic
    let mut s = 0u32;
    for o in &m.objects {
        s += 52 + 12 * o.vertices.len() as u32 + 32 * o.primitives.len() as u32;
        for p in &o.primitives {
            s += align(2 * p.vertex_indices.len() as u32, 4);
        }
        s += align(o.name.len() as u32 + 1, 4);
        for p in &o.primitives {
            if !p.texture_name.is_empty() {
                s += align(p.texture_name.len() as u32 + 1, 4);
            }
        }
    }
    s
}

fn script_size(p: &Program) -> u32 {
    let mut s = 44 + 4 * (2 * p.script_names().len() + p.pieces().len() + p.code().len()) as u32;
    for n in p.script_names().iter().chain(p.pieces().iter()) {
        s += align(n.len() as u32 + 1, 4);
    }
    s
}

/// Loads the unit data of every unit of `units` (see the module docs). `load_base`/`load_size` are the
/// `load_data` region (`manifest().load_data`); `first_free` is the first byte this call may use (above the class
/// word table, the sight table and the texts: sim-match uses up to `load_base + 0x24000`; give `load_base + 0x40000`);
/// `block_base` is unused (all references are linear addresses). Units that do not fit are
/// reported `NoRoom` and loading stops at the first one (the order given).
pub fn load_unit_data(
    mem: &mut Mem,
    load_base: u32,
    load_size: u32,
    first_free: u32,
    block_base: u32,
    vfs: &Fs,
    units: &[UnitRef],
) -> Result<LoadDataReport, String> {
    load_unit_data_with(mem, load_base, load_size, first_free, block_base, vfs, units, &LoadOptions::default())
}

#[allow(clippy::too_many_arguments)]
pub fn load_unit_data_with(
    mem: &mut Mem,
    load_base: u32,
    load_size: u32,
    first_free: u32,
    _block_base: u32,
    vfs: &Fs,
    units: &[UnitRef],
    opts: &LoadOptions,
) -> Result<LoadDataReport, String> {
    let end = load_base as u64 + load_size as u64;
    if first_free < load_base || first_free as u64 > end {
        return Err(format!("first_free {first_free:#x} is outside the load_data region {load_base:#x}+{load_size:#x}"));
    }
    let mut rep = LoadDataReport { next_free: align(first_free, 8), ..Default::default() };
    let mut full = false;
    let mut wanted: u64 = 0;
    for u in units {
        let mut ur = UnitReport {
            type_index: u.type_index,
            unit_name: u.unit_name.clone(),
            status: UnitStatus::Ok,
            model_addr: 0,
            script_addr: 0,
            model_bytes: 0,
            script_bytes: 0,
            model_pieces: 0,
            script_pieces: 0,
            checksum: 0,
        };
        if let Some(only) = &opts.only {
            if !only.iter().any(|n| n.eq_ignore_ascii_case(&u.unit_name)) {
                ur.status = UnitStatus::Skipped;
                rep.units.push(ur);
                continue;
            }
        }
        let parsed = match parse_unit(vfs, u) {
            Ok(Some(p)) => p,
            Ok(None) => {
                ur.status = UnitStatus::MissingModel;
                rep.units.push(ur);
                continue;
            }
            Err(e) => {
                ur.status = UnitStatus::ParseError(e);
                rep.units.push(ur);
                continue;
            }
        };
        let (model, script) = parsed;
        let msz = model_size(&model);
        let ssz = script.as_ref().map_or(0, |(p, _)| script_size(p));
        let at_m = align(rep.next_free, 8);
        let at_s = align(at_m + msz, 8);
        let stop = at_s + ssz;
        wanted += (stop - at_m) as u64 + 8;
        if full || stop as u64 > end {
            full = true;
            ur.status = UnitStatus::NoRoom;
            rep.units.push(ur);
            continue;
        }
        let info = ModelInfo { pieces: model.objects.len() as u32, top: model.model_top() };
        let b = Built {
            model: build_model(&model, at_m),
            script_pieces: script.as_ref().map_or(0, |(p, _)| p.pieces().len() as u32),
            checksum: script.as_ref().map_or(0, |s| s.1),
            script: script.as_ref().map(|(p, _)| build_script(p, at_s)),
            info,
        };
        debug_assert_eq!(b.model.len() as u32, msz);
        mem.slice_mut(at_m, msz).copy_from_slice(&b.model);
        mem.w32(u.type_entry_addr, at_m);
        ur.model_addr = at_m;
        ur.model_bytes = msz;
        ur.model_pieces = b.info.pieces;
        rep.next_free = at_m + msz;
        match &b.script {
            Some(s) => {
                debug_assert_eq!(s.len() as u32, ssz);
                mem.slice_mut(at_s, ssz).copy_from_slice(s);
                mem.w32(u.def_addr + ud::DATA as u32, at_s);
                ur.script_addr = at_s;
                ur.script_bytes = ssz;
                ur.script_pieces = b.script_pieces;
                ur.checksum = b.checksum;
                rep.next_free = at_s + ssz;
            }
            None => {
                mem.w32(u.def_addr + ud::DATA as u32, 0);
                ur.status = UnitStatus::OkNoScript;
            }
        }
        if !opts.keep_def_fields {
            write_def_fields(mem, u.def_addr, &b.info, b.script.as_ref().map(|_| b.checksum));
        }
        rep.units.push(ur);
    }
    rep.bytes_used = rep.next_free - first_free;
    rep.bytes_wanted = wanted.min(u32::MAX as u64) as u32;
    let have = end - first_free as u64;
    rep.overflow = wanted.saturating_sub(have).min(u32::MAX as u64) as u32;
    Ok(rep)
}

#[cfg(test)]
mod tests;
