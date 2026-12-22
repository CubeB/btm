//! The game's definitions the battle view reads: the unit type table (4.C.3), the models and scripts of the unit types, the
//! movement classes, the weapons, the mission file (`.ota`) with its chosen schema (4.B.2), and the map's height grid (4.B.9).
//! All of it is built from the files service when a match loads, in the permanent arena.

use crate::formats::*;
use crate::fs;
use crate::mem::*;
use crate::tdf::*;

pub const MAX_DEFS: usize = 1024;
pub const NAME_LEN: usize = 40;

/// One unit definition (an FBI file that passed the checks of 4.C.3), at index `i + 1` of the table once sorted.
#[repr(C)]
pub struct UnitDef {
    pub tdf: Tdf,
    /// The node of the `UNITINFO` section.
    pub ui: u32,
    pub name_len: u8,
    pub obj_len: u8,
    pub zbuffer: u8,
    pub nodraw_shadow: u8, // NoShadow
    pub digger: u8,
    pub hover: u8, // CanHover or Floater
    pub script_state: u8, // 0 unknown, 1 present, 2 missing
    pub model_state: u8, // 0 not read, 1 read, 2 missing
    pub fx: i16,
    pub fz: i16,
    /// The unit's name (`UnitName`), lower case.
    pub name: [u8; NAME_LEN],
    /// The model's name (`ObjectName`, else `UnitName`), lower case.
    pub obj: [u8; NAME_LEN],
    pub model: u32,
}

/// The model of a unit type: pieces in the pose list order, the root piece and the height.
#[repr(C)]
pub struct Model {
    pub tdo: Tdo,
    pub n: u32,
    /// The pieces' offsets in the 3DO file, in pose list order (`n` u32).
    pub pose: u32,
    /// The pose list's position of the root piece (the first piece of the file).
    pub root_pos: u32,
    /// The model height `H`, 16.16.
    pub height: i32,
    /// The script's piece count.
    pub cob_pieces: u32,
}

#[repr(C)]
pub struct Defs {
    pub built: u32,
    pub n: u32,
    pub defs: [u32; MAX_DEFS],
    /// the movement classes' tdf, if read
    pub moveinfo: Tdf,
    pub moveinfo_ok: u32,
    pub weapons_built: u32,
    pub n_weapons: u32,
    /// weapon table: (id, tdf nodes, tdf n, node) 16 bytes each
    pub weapons: u32,
    pub ota_ok: u32,
    pub ota: Tdf,
    /// the chosen schema node of the .ota (0 none)
    pub schema: u32,
    pub schema_done: u32,
    // the map's heights (one byte a cell, row by row) and the feature numbers the file places (u16 a cell)
    pub map_w: u32,
    pub map_h: u32,
    pub heights: u32,
    pub fids: u32,
    pub tnt_names: u32,
    pub tnt_name_count: u32,
    pub map_ok: u32,
    pub uo_total: u32,
}

#[inline(always)]
pub fn d() -> &'static mut Defs {
    unsafe { &mut *(R_DEFS as *mut Defs) }
}

pub unsafe fn unit_count() -> usize {
    d().n as usize
}

/// The unit definition `idx` (1-based, as `ViewUnit.unitDefIndex`).
pub unsafe fn unit(idx: u32) -> Option<&'static mut UnitDef> {
    let dd = d();
    if idx == 0 || idx > dd.n {
        return None;
    }
    Some(&mut *(dd.defs[idx as usize - 1] as *mut UnitDef))
}

impl UnitDef {
    pub unsafe fn name(&self) -> &'static [u8] {
        bytes(self.name.as_ptr() as usize, self.name_len as usize)
    }
    pub unsafe fn obj(&self) -> &'static [u8] {
        bytes(self.obj.as_ptr() as usize, self.obj_len as usize)
    }
    /// A key of the UNITINFO section (the last value given), without regard to case.
    pub unsafe fn key(&self, k: &[u8]) -> Option<&'static [u8]> {
        self.tdf.get(self.ui, k)
    }
    pub unsafe fn int(&self, k: &[u8]) -> i32 {
        self.tdf.int(self.ui, k)
    }
}

fn lower_into(dst: &mut [u8; NAME_LEN], s: &[u8]) -> u8 {
    let n = s.len().min(NAME_LEN - 1);
    for i in 0..n {
        dst[i] = lc(s[i]);
    }
    n as u8
}

const COPYRIGHT: &[u8] = b"Copyright 0000 Humongous Entertainment. All rights reserved.";
const DEFAULT_COPYRIGHT: &[u8] = b"Run to the Village!  Warn your brother!";

#[inline(never)]
unsafe fn is_definition(t: &Tdf, ui: u32, path: &[u8]) -> bool {
    // Version
    let v = match t.get(ui, b"version") {
        Some(s) => crate::mem::atof(s),
        None => 0.0,
    };
    let major = v as i32 as f64;
    let minor = ((v - major) * 10.0) as i32;
    let major = major as i32;
    if !(major < 3 || (major == 3 && minor <= 1)) {
        return false;
    }
    // Copyright, with the four bytes at offset 10 replaced by 0000
    let c = t.get(ui, b"copyright").unwrap_or(DEFAULT_COPYRIGHT);
    let mut buf = [0u8; 80];
    if c.len() > 79 {
        return false;
    }
    buf[..c.len()].copy_from_slice(c);
    if c.len() >= 14 {
        buf[10..14].copy_from_slice(b"0000");
    }
    if &buf[..c.len()] != COPYRIGHT {
        return false;
    }
    // read from an archive, not from the disk
    if fs::on_disk(path) {
        return false;
    }
    true
}

/// Builds the unit type table. In game type 1 (`restrict` is the mission's use-only list, a TDF whose section names are unit
/// names) only the listed types are definitions.
#[inline(never)]
pub unsafe fn build_units(use_only: Option<Tdf>) {
    let dd = d();
    dd.n = 0;
    dd.uo_total = 0;
    let tm = tmp_mark();
    let (arr, n) = fs::list(b"units\\*.fbi");
    let mut count = 0usize;
    for i in 0..n {
        if count >= MAX_DEFS {
            break;
        }
        let fname = fs::list_name(arr, i);
        let mut b = Sb::new();
        b.s(b"units\\").s(fname);
        let path = b.bytes();
        let (p, len) = match fs::read_perm(path) {
            Some(x) => x,
            None => continue,
        };
        let t = parse(p, len, true);
        let ui = t.sec(0, b"unitinfo");
        if ui == 0 {
            continue;
        }
        if !is_definition(&t, ui, path) {
            continue;
        }
        let uname = match t.get(ui, b"unitname") {
            Some(s) => s,
            None => b"",
        };
        dd.uo_total += 1;
        if let Some(u) = use_only {
            // the name of a record of the file
            let mut found = false;
            let mut c = u.first(0);
            while c != 0 {
                if u.is_sec(c) && eq_ci(u.name(c), uname) {
                    found = true;
                    break;
                }
                c = u.next(c);
            }
            if !found {
                continue;
            }
        }
        let ud = alloc(core::mem::size_of::<UnitDef>()) as *mut UnitDef;
        (*ud).tdf = t;
        (*ud).ui = ui;
        (*ud).name_len = lower_into(&mut (*ud).name, uname);
        let obj = t.get(ui, b"objectname").unwrap_or(uname);
        (*ud).obj_len = lower_into(&mut (*ud).obj, obj);
        (*ud).zbuffer = (t.int(ui, b"zbuffer") & 1) as u8;
        (*ud).nodraw_shadow = (t.int(ui, b"noshadow") & 1) as u8;
        (*ud).digger = (t.int(ui, b"digger") & 1) as u8;
        (*ud).hover = ((t.int(ui, b"canhover") & 1) | (t.int(ui, b"floater") & 1)) as u8;
        (*ud).fx = t.int(ui, b"footprintx") as i16;
        (*ud).fz = t.int(ui, b"footprintz") as i16;
        dd.defs[count] = ud as u32;
        count += 1;
    }
    tmp_release(tm);
    // sort by UnitName, case folded (insertion sort, stable)
    for i in 1..count {
        let x = dd.defs[i];
        let mut j = i;
        while j > 0 {
            let a = &*(dd.defs[j - 1] as *const UnitDef);
            let b = &*(x as *const UnitDef);
            if cmp_ci(a.name(), b.name()) == core::cmp::Ordering::Greater {
                dd.defs[j] = dd.defs[j - 1];
                j -= 1;
            } else {
                break;
            }
        }
        dd.defs[j] = x;
    }
    dd.n = count as u32;
    // the movement classes' footprints
    dd.moveinfo_ok = 0;
    if let Some(mi) = load_perm(b"gamedata\\moveinfo.tdf") {
        dd.moveinfo = mi;
        dd.moveinfo_ok = 1;
        for i in 0..count {
            let u = &mut *(dd.defs[i] as *mut UnitDef);
            let mc = match u.key(b"movementclass") {
                Some(s) => s,
                None => continue,
            };
            for k in 0..32 {
                let mut nb = Sb::new();
                nb.s(b"class").i(k);
                let sec = mi.sec(0, nb.bytes());
                if sec == 0 {
                    continue;
                }
                if let Some(nm) = mi.get(sec, b"name") {
                    if eq_ci(nm, mc) {
                        u.fx = mi.int(sec, b"footprintx") as i16;
                        u.fz = mi.int(sec, b"footprintz") as i16;
                        break;
                    }
                }
            }
        }
    }
    dd.built = 1;
}

/// True when `scripts\<unitname>.cob` exists.
#[inline(never)]
pub unsafe fn has_script(idx: u32) -> bool {
    let u = match unit(idx) {
        Some(u) => u,
        None => return false,
    };
    if u.script_state == 0 {
        let mut b = Sb::new();
        b.s(b"scripts\\").s(u.name()).s(b".cob");
        u.script_state = if fs::exists(b.bytes()) { 1 } else { 2 };
    }
    u.script_state == 1
}

/// The model of the unit type (its pose list, its root piece and its height), read when first asked.
#[inline(never)]
pub unsafe fn model(idx: u32) -> Option<&'static Model> {
    let u = unit(idx)?;
    if u.model_state == 2 {
        return None;
    }
    if u.model_state == 1 {
        return Some(&*(u.model as *const Model));
    }
    u.model_state = 2;
    let mut b = Sb::new();
    b.s(b"objects3d\\").s(u.obj()).s(b".3do");
    let tdo = Tdo::open(b.bytes())?;
    // the walk order
    let mut cnt = 0usize;
    walk(&tdo, &mut |_, _| {
        cnt += 1;
        true
    });
    if cnt == 0 {
        return None;
    }
    let pose = alloc(cnt * 4);
    let mut k = 0usize;
    let mut height = 0i32;
    walk(&tdo, &mut |p, acc| {
        w32(pose + k * 4, p.off as u32);
        k += 1;
        let vc = p.vertex_count();
        let mut i = 0;
        while i < vc {
            let v = p.vertex(i as usize);
            let y = v.1.wrapping_add(acc.1);
            if y > height {
                height = y;
            }
            i += 1;
        }
        true
    });
    // the script's piece names reorder the list
    let mut cob_pieces = 0usize;
    let mut cb = Sb::new();
    cb.s(b"scripts\\").s(u.name()).s(b".cob");
    if let Some(cob) = Cob::open(cb.bytes()) {
        cob_pieces = cob.piece_count();
        for i in 0..cob_pieces.min(cnt) {
            let nm = cob.piece_name(i);
            let mut j = i;
            while j < cnt {
                let p = Piece { off: r32(pose + j * 4) as usize, tdo };
                if eq_ci(p.name(), nm) {
                    break;
                }
                j += 1;
            }
            if j < cnt && j != i {
                let a = r32(pose + i * 4);
                let bb = r32(pose + j * 4);
                w32(pose + i * 4, bb);
                w32(pose + j * 4, a);
            }
        }
    }
    let mut root_pos = 0usize;
    for i in 0..cnt {
        if r32(pose + i * 4) == 0 {
            root_pos = i;
        }
    }
    let m = alloc(core::mem::size_of::<Model>()) as *mut Model;
    *m = Model { tdo, n: cnt as u32, pose: pose as u32, root_pos: root_pos as u32, height, cob_pieces: cob_pieces as u32 };
    u.model = m as u32;
    u.model_state = 1;
    Some(&*m)
}

impl Model {
    /// The piece at position `i` of the pose list.
    pub unsafe fn piece(&self, i: usize) -> Piece {
        Piece { off: r32(self.pose as usize + i * 4) as usize, tdo: self.tdo }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// The mission file and its schema (4.B.2 step 2, 4.E.3).

/// The mission file of the match's map, read once.
#[inline(never)]
pub unsafe fn ota() -> Option<Tdf> {
    let dd = d();
    if dd.ota_ok == 0 {
        dd.ota_ok = 2;
        let mut b = Sb::new();
        b.s(b"maps\\").s(cstr_at(g().map_file.as_ptr() as usize)).s(b".ota");
        if let Some(t) = load_perm(b.bytes()) {
            dd.ota = t;
            dd.ota_ok = 1;
        }
    }
    if dd.ota_ok == 1 {
        Some(dd.ota)
    } else {
        None
    }
}

/// The mission file's `GlobalHeader` key `lavaworld`.
#[inline(never)]
pub unsafe fn lavaworld() -> i32 {
    match ota() {
        Some(o) => {
            let gh = o.sec(0, b"globalheader");
            let v = if gh != 0 { o.get(gh, b"lavaworld") } else { None };
            v.or_else(|| o.get(0, b"lavaworld")).map(atoi).unwrap_or(0)
        }
        None => 0,
    }
}

/// The number of `StartPos` records of a schema's `specials`.
#[inline(never)]
pub unsafe fn start_pos_count(t: &Tdf, schema: u32) -> usize {
    let sp = t.sec(schema, b"specials");
    if sp == 0 {
        return 0;
    }
    let mut n = 0;
    let mut c = t.first(sp);
    while c != 0 {
        if t.is_sec(c) {
            if let Some(w) = t.get(c, b"specialwhat") {
                if starts_ci(w, b"startpos") {
                    n += 1;
                }
            }
        }
        c = t.next(c);
    }
    n
}

/// Chooses the schema of the match: 4.B.2 step 2. `game_type`, `difficulty`, and `players` (`p`: one more than the last slot
/// that is active with a type other than 0). Returns the schema's node (0 for none).
#[inline(never)]
pub unsafe fn choose_schema(game_type: u32, difficulty: i32, players: usize) -> u32 {
    let dd = d();
    dd.schema_done = 1;
    dd.schema = 0;
    let t = match ota() {
        Some(t) => t,
        None => return 0,
    };
    let gh = t.sec(0, b"globalheader");
    if gh == 0 {
        return 0;
    }
    // the schemas, numbered from 0
    let mut list = [0u32; 32];
    let mut ns = 0usize;
    for k in 0..32 {
        let mut nb = Sb::new();
        nb.s(b"schema ").i(k as i32);
        let s = t.sec(gh, nb.bytes());
        if s == 0 {
            break;
        }
        list[ns] = s;
        ns += 1;
    }
    let ty = |s: u32| t.get(s, b"type").unwrap_or(b"");
    if game_type == 1 {
        let order: [&[u8]; 3] = match difficulty {
            1 => [b"medium", b"easy", b"hard"],
            2 => [b"hard", b"medium", b"easy"],
            _ => [b"easy", b"medium", b"hard"],
        };
        for o in order.iter() {
            for i in 0..ns {
                if eq_ci(ty(list[i]), o) {
                    dd.schema = list[i];
                    return list[i];
                }
            }
        }
        return 0;
    }
    // game types 2 and 3: Network 1 .. Network 4, file order within a type
    let mut last_eq = 0u32;
    let mut best = 0u32;
    let mut best_n = 0usize;
    for k in 1..=4 {
        let mut nb = Sb::new();
        nb.s(b"network ").i(k);
        for i in 0..ns {
            if eq_ci(ty(list[i]), nb.bytes()) {
                let n = start_pos_count(&t, list[i]);
                if n == 0 {
                    continue;
                }
                if n == players {
                    last_eq = list[i];
                }
                if n > best_n {
                    best_n = n;
                    best = list[i];
                }
            }
        }
    }
    let r = if last_eq != 0 { last_eq } else { best };
    dd.schema = r;
    r
}

// ---------------------------------------------------------------------------------------------------------------------
// The weapons: `weapons\*.tdf`, a record for each, found by its `ID`.

#[inline(never)]
pub unsafe fn build_weapons() {
    let dd = d();
    if dd.weapons_built != 0 {
        return;
    }
    dd.weapons_built = 1;
    let tm = tmp_mark();
    let (arr, n) = fs::list(b"weapons\\*.tdf");
    // count first: parse each file into the permanent arena
    let mut total = 0usize;
    let tab_cap = 4096usize;
    let tab = alloc(tab_cap * 16);
    for i in 0..n {
        let fname = fs::list_name(arr, i);
        let mut b = Sb::new();
        b.s(b"weapons\\").s(fname);
        if let Some(t) = load_perm(b.bytes()) {
            let mut c = t.first(0);
            while c != 0 {
                if t.is_sec(c) {
                    if let Some(idv) = t.get(c, b"id") {
                        if total < tab_cap {
                            let e = tab + total * 16;
                            w32(e, atoi(idv) as u32);
                            w32(e + 4, t.nodes as u32);
                            w32(e + 8, t.n as u32);
                            w32(e + 12, c);
                            total += 1;
                        }
                    }
                }
                c = t.next(c);
            }
        }
    }
    tmp_release(tm);
    dd.weapons = tab as u32;
    dd.n_weapons = total as u32;
}

/// The weapon record whose section name is `name` (without regard to case).
#[inline(never)]
pub unsafe fn weapon_by_name(name: &[u8]) -> Option<(Tdf, u32)> {
    build_weapons();
    let dd = d();
    for i in 0..dd.n_weapons as usize {
        let e = dd.weapons as usize + i * 16;
        let t = Tdf { nodes: r32(e + 4) as usize, n: r32(e + 8) as usize };
        if eq_ci(t.name(r32(e + 12)), name) {
            return Some((t, r32(e + 12)));
        }
    }
    None
}

/// The weapon record with this `ID`: (its file's tree, the record's node).
#[inline(never)]
pub unsafe fn weapon(id: i32) -> Option<(Tdf, u32)> {
    build_weapons();
    let dd = d();
    for i in 0..dd.n_weapons as usize {
        let e = dd.weapons as usize + i * 16;
        if r32(e) as i32 == id {
            return Some((Tdf { nodes: r32(e + 4) as usize, n: r32(e + 8) as usize }, r32(e + 12)));
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------------------------------
// The map (4.B.9): the heights of the cells and the features the file places.

/// Reads the height grid and the placed features of `maps\<map>.tnt` for a map of `mw` by `mh` cells.
/// The most cells of a map the module takes (the arena holds several bytes for each).
pub const MAP_CELLS_MAX: usize = 1 << 22;

#[inline(never)]
pub unsafe fn load_map(mw: usize, mh: usize) {
    let dd = d();
    dd.map_ok = 0;
    dd.map_w = mw as u32;
    dd.map_h = mh as u32;
    let cells = match mw.checked_mul(mh) {
        Some(c) if c <= MAP_CELLS_MAX => c,
        _ => {
            dd.map_w = 0;
            dd.map_h = 0;
            return;
        }
    };
    dd.heights = alloc(cells + 8) as u32;
    dd.fids = alloc(cells * 2 + 8) as u32;
    for i in 0..cells {
        w16(dd.fids as usize + i * 2, 0xffff);
    }
    let mut b = Sb::new();
    b.s(b"maps\\").s(cstr_at(g().map_file.as_ptr() as usize)).s(b".tnt");
    let path = b.bytes();
    let tm = tmp_mark();
    let hdr = tmp_alloc(64);
    zero(hdr, 64);
    if fs::read_range(path, 0, hdr, 64) < 36 {
        tmp_release(tm);
        return;
    }
    let version = r32(hdr);
    let attr = r32(hdr + 16) as usize;
    let nfeat = r32(hdr + 28) as usize;
    let featoff = r32(hdr + 32) as usize;
    let entry = if version == 0x1020 { 8 } else { 4 };
    // the attribute table, in blocks
    let rows_per = 64usize.max(1);
    let blk = tmp_alloc(rows_per * mw * entry + 16);
    let mut y = 0usize;
    while y < mh {
        let rows = rows_per.min(mh - y);
        let want = rows * mw * entry;
        let got = fs::read_range(path, attr + y * mw * entry, blk, want);
        let ncell = got / entry;
        for k in 0..ncell {
            let idx = y * mw + k;
            if idx >= cells {
                break;
            }
            w8(dd.heights as usize + idx, r8(blk + k * entry));
            if entry == 4 {
                w16(dd.fids as usize + idx * 2, r16(blk + k * entry + 1));
            }
        }
        y += rows;
    }
    // the feature names
    if nfeat > 0 && nfeat < 100000 {
        let names = alloc(nfeat * 128);
        let nb = tmp_alloc(nfeat * 132 + 16);
        let got = fs::read_range(path, featoff, nb, nfeat * 132);
        for i in 0..(got / 132).min(nfeat) {
            copy(names + i * 128, nb + i * 132 + 4, 127);
        }
        dd.tnt_names = names as u32;
        dd.tnt_name_count = nfeat as u32;
    }
    tmp_release(tm);
    dd.map_ok = 1;
}

/// The name of feature `i` of the map file.
pub unsafe fn tnt_name(i: usize) -> &'static [u8] {
    let dd = d();
    if i >= dd.tnt_name_count as usize {
        return b"";
    }
    cstr_at(dd.tnt_names as usize + i * 128)
}

/// The height byte of the cell (x, y); 0 outside the map.
pub unsafe fn cell_h(x: i32, y: i32) -> i32 {
    let dd = d();
    if x < 0 || y < 0 || x >= dd.map_w as i32 || y >= dd.map_h as i32 {
        return 0;
    }
    r8(dd.heights as usize + (y as usize) * dd.map_w as usize + x as usize) as i32
}

/// The height byte at the linear number `c` (a cell number, as `cz * W + cx`).
pub unsafe fn cell_lin(c: usize) -> i32 {
    let dd = d();
    if c >= (dd.map_w * dd.map_h) as usize {
        return 0;
    }
    r8(dd.heights as usize + c) as i32
}

/// `G(x, z)`: the ground height at the whole parts `xw`, `zw` (4.A, Exactness): -1 outside the cell table.
#[inline(never)]
pub unsafe fn ground(xw: i32, zw: i32) -> i32 {
    let dd = d();
    let xc = xw >> 4;
    let zc = zw >> 4;
    let xf = xw & 15;
    let zf = zw & 15;
    if xc < 0 || xc + 1 >= dd.map_w as i32 || zc < 0 || zc + 1 >= dd.map_h as i32 {
        return -1;
    }
    let a = cell_h(xc, zc);
    let b = cell_h(xc + 1, zc);
    let e = cell_h(xc, zc + 1);
    let f = cell_h(xc + 1, zc + 1);
    let r1 = a + xf * (b - a) / 16;
    r1 + zf * ((e + xf * (f - e) / 16) - r1) / 16
}

/// Builds what a match needs of the files, at its first view: the mission file, the unit type table (restricted by the mission's
/// use-only list in game type 1), the map's heights and the schema.
#[inline(never)]
pub unsafe fn build_all() {
    let view = g().view;
    let game_type = r8(view + crate::view::V_GAME_TYPE);
    g().game_type = game_type as i32;
    let mut use_only = None;
    if game_type == 1 {
        if let Some(t) = ota() {
            let gh = t.sec(0, b"globalheader");
            if gh != 0 {
                if let Some(name) = t.get(gh, b"useonlyunits") {
                    // 4.B.2 step 3: `camps/useonly/`, the value without everything from its last `.`, then `.tdf`
                    let mut base = trim(name);
                    if let Some(i) = base.iter().rposition(|&c| c == b'.') {
                        base = &base[..i];
                    }
                    if !trim(name).is_empty() {
                        let mut b = Sb::new();
                        b.s(b"camps\\useonly\\").s(base).s(b".tdf");
                        use_only = load_perm(b.bytes());
                    }
                }
            }
        }
    }
    build_units(use_only);
    load_map(r32(view + crate::view::V_MAP_WIDTH) as usize, r32(view + crate::view::V_MAP_HEIGHT) as usize);
    let mut players = 0usize;
    for i in 0..10usize {
        let p = view + crate::view::V_PLAYERS + i * crate::view::P_SIZE;
        if r8(p + crate::view::P_ACTIVE) != 0 && r8(p + crate::view::P_TYPE) != 0 {
            players = i + 1;
        }
    }
    choose_schema(game_type, g().difficulty, players);
}
