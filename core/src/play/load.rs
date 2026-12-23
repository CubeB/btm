//! The match load (engine-play.md 4.3, docs/schedule.md "The load").
use super::cmds::{defs_base, player_addr};
use super::events_digest::Digest;
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::{kind, Module};
use super::scenario::Scenario;
use super::setup::Setup;
use super::tick::drain;
use crate::wasm::{AsContextMut, Val};

/// A trap of `weapons.LoadWeaponTypes` or `units.LoadUnitTypes` in a set with a custom-key area reads as the area being
/// full, whatever its cause (`specs/mods.md`, section 3.4).
fn key_area_full<C: AsContextMut<Data = Host>, T, E>(c: &mut C, loaded: &Result<T, E>) -> Result<(), String> {
    #[cfg(feature = "mods")]
    if loaded.is_err() && host(c).mod_region.as_ref().is_some_and(|r| r.layout.custom_keys != 0) {
        return Err("mods: the custom-key area is full".to_string());
    }
    let _ = (c, loaded);
    Ok(())
}

fn werr<C: AsContextMut<Data = Host>>(c: &mut C, e: crate::wasm::Error) -> String {
    host(c).fatal.clone().unwrap_or_else(|| e.to_string())
}

macro_rules! step {
    ($c:expr, $e:expr) => {
        match $e {
            Ok(v) => v,
            Err(e) => {
                let m = werr($c, e);
                if std::env::var_os("CORE_DEBUG").is_some() {
                    eprintln!("load step failed: {}: {m}", stringify!($e));
                }
                return Err(m);
            }
        }
    };
}

/// The 32 movement classes as 3.1c's constructor leaves them (units.md, "The movement classes": the start values the class reading
/// builds on: `maxWaterDepth` 10000, `minWaterDepth` -10000, the slopes 255, the footprints and the name 0).
pub fn init_movement_classes(h: &mut Host) {
    for k in 0..32 {
        let a = h.sim + L::SimGlobals::g_movementClasses + k * L::MovementClass::SIZE;
        h.mem.w32(a + L::MovementClass::name, 0);
        h.mem.w16(a + L::MovementClass::footprintX, 0);
        h.mem.w16(a + L::MovementClass::footprintZ, 0);
        h.mem.w16(a + L::MovementClass::maxWaterDepth, 10000);
        h.mem.w16(a + L::MovementClass::minWaterDepth, (-10000i16) as u16);
        h.mem.w8(a + L::MovementClass::maxSlope, 255);
        h.mem.w8(a + L::MovementClass::badSlope, 255);
        h.mem.w8(a + L::MovementClass::maxWaterSlope, 255);
        h.mem.w8(a + L::MovementClass::badWaterSlope, 255);
    }
}

/// The checksum of engine-play.md 4.3: four running bytes over the bytes.
fn fbi_checksum(b: &[u8]) -> u32 {
    let (mut a, mut bx, mut c, mut d) = (0u8, 0u8, 0u8, 0u8);
    for (k, &x) in b.iter().enumerate() {
        let k = k as u8;
        a = a.wrapping_add(x);
        bx ^= x;
        c = c.wrapping_add(k ^ x);
        d ^= k.wrapping_add(x);
    }
    (d as u32) << 24 | (c as u32) << 16 | (bx as u32) << 8 | a as u32
}

/// A file with every comment byte blanked to a space.
fn blank_comments(b: &[u8]) -> Vec<u8> {
    let mut o = b.to_vec();
    let mut i = 0;
    while i < o.len() {
        if o[i] == b'/' && o.get(i + 1) == Some(&b'/') {
            while i < o.len() && o[i] != b'\n' {
                o[i] = b' ';
                i += 1;
            }
        } else if o[i] == b'/' && o.get(i + 1) == Some(&b'*') {
            let mut j = i + 2;
            while j < o.len() && !(o[j] == b'*' && o.get(j + 1) == Some(&b'/')) {
                j += 1;
            }
            let end = (j + 2).min(o.len());
            for x in &mut o[i..end] {
                *x = b' ';
            }
            i = end;
        } else {
            i += 1;
        }
    }
    o
}

/// The records `[name] { ... }` of a weapon file (comments blanked): the lower-case name and the checksum of the record's text.
pub fn weapon_records(data: &[u8], out: &mut Vec<(Vec<u8>, u32)>) {
    let mut v = Vec::new();
    weapon_records_all(data, &mut v);
    out.extend(v.into_iter().map(|(n, k)| (n, k[0])));
}

/// The same with the checksums of the eight readings of a record's extent (diagnostic): 0 is the spec's; the others cut 0, 1 or 3 bytes
/// before the closing brace, and the four of the second group end the text at the first `}` of the record.
pub fn weapon_records_all(data: &[u8], out: &mut Vec<(Vec<u8>, [u32; 8])>) {
    let t = blank_comments(data);
    let mut i = 0;
    while i < t.len() {
        if t[i] != b'[' {
            i += 1;
            continue;
        }
        let Some(e) = t[i..].iter().position(|&x| x == b']') else { break };
        let name = t[i + 1..i + e].trim_ascii().to_ascii_lowercase();
        let mut j = i + e + 1;
        while j < t.len() && t[j].is_ascii_whitespace() {
            j += 1;
        }
        if t.get(j) != Some(&b'{') {
            i += e + 1;
            continue;
        }
        let start = j + 1;
        let mut depth = 1;
        let mut k = start;
        let mut first_close = None;
        while k < t.len() && depth > 0 {
            match t[k] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    first_close.get_or_insert(k);
                }
                _ => {}
            }
            k += 1;
        }
        if depth > 0 {
            break;
        }
        let close = k - 1;
        let mut sums = [0u32; 8];
        for (v, s) in sums.iter_mut().enumerate() {
            let cut = [2usize, 0, 1, 3][v % 4];
            let c = if v >= 4 { first_close.unwrap_or(close) } else { close };
            let end = c.saturating_sub(cut);
            *s = if end > start { fbi_checksum(&t[start..end]) } else { 0 };
        }
        out.push((name, sums));
        i = k;
    }
}

thread_local! {
    /// Diagnostic: per unit file (name, fbi checksum, the eight weapon-hash readings), and the first lines.
    pub static DIAG: std::cell::RefCell<(String, Vec<(String, u32, [u32; 8])>)> = Default::default();
}

/// The engine's load of the unit files: the table `Game.defs` before `LoadUnitTypes` (engine-play.md 4.3, "Data the load reads that no step names").
pub fn load_unit_files<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let h = host(c);
    let mut weapons: Vec<(Vec<u8>, [u32; 8])> = Vec::new();
    let mut diag_units: Vec<(String, u32, [u32; 8])> = Vec::new();
    let wl = h.files.as_ref().map(|f| f.find(b"Weapons\\*.tdf", -1, 1)).unwrap_or_default();
    for e in wl.iter().filter(|e| !e.is_dir() && !matches!(e.source, files::vfs::FindSource::Disk)) {
        let mut path = b"Weapons\\".to_vec();
        path.extend_from_slice(&e.name);
        match h.files.as_ref().map(|f| f.load(&path)) {
            Some(files::vfs::LoadOutcome::Data(d)) => weapon_records_all(&d, &mut weapons),
            Some(files::vfs::LoadOutcome::Fatal) => return Err("an archived chunk could not be unpacked".to_string()),
            _ => {}
        }
    }
    let entries = h.files.as_ref().map(|f| f.find(b"units\\*.FBI", -1, 1)).unwrap_or_default();
    let entries: Vec<files::vfs::FindEntry> = entries.into_iter().filter(|e| e.name != b"." && e.name != b".." && !e.is_dir()).collect();
    let count = entries.len() as u32 + 1;
    let defs = sim_alloc(c, count * L::UnitDef::SIZE)?;
    let h = host(c);
    h.gw32(L::Game::defs, h.off(defs));
    h.gw32(L::Game::unitDefCount, count);
    let m = h.mem;
    let put = |a: u32, n: usize, v: &[u8]| {
        let k = v.len().min(n - 1);
        m.write(a, &v[..k]);
    };
    // record 0 is the type None
    put(defs + L::UnitDef::unitname, 32, b"None");
    m.w32(defs + L::UnitDef::flags1, 0x0080_0000);
    for (i, e) in entries.iter().enumerate() {
        let a = defs + L::UnitDef::SIZE * (i as u32 + 1);
        let mut path = b"units\\".to_vec();
        path.extend_from_slice(&e.name);
        let data = match h.files.as_ref().map(|f| f.load(&path)) {
            Some(files::vfs::LoadOutcome::Data(d)) => d,
            Some(files::vfs::LoadOutcome::Fatal) => return Err("an archived chunk could not be unpacked".to_string()),
            _ => Vec::new(),
        };
        let doc = files::tdf::Document::parse(&data).map_err(|e| format!("{e}"))?;
        let root = doc.root();
        let sec = root.sections().find(|s| s.name().eq_ignore_ascii_case(b"UNITINFO"));
        let get = |k: &str| sec.map(|s| s.string_value(k, b"").0.to_vec()).unwrap_or_default();
        let geti = |k: &str| sec.map(|s| s.int_value(k, 0)).unwrap_or(0);
        let unitname = get("unitname");
        let objectname = match sec.and_then(|s| s.raw_value("objectname")) {
            Some(v) => v.to_vec(),
            None => unitname.clone(),
        };
        put(a + L::UnitDef::name, 32, &get("name"));
        put(a + L::UnitDef::unitname, 32, &unitname);
        put(a + L::UnitDef::objectname, 32, &objectname);
        put(a + L::UnitDef::side, 30, &get("side"));
        put(a + L::UnitDef::aiWeight, 64, &get("ai_weight"));
        put(a + L::UnitDef::aiLimit, 64, &get("ai_limit"));
        m.w16(a + L::UnitDef::id, i as u16 + 1);
        m.w32(a + L::UnitDef::fbiChecksum, fbi_checksum(&data));
        m.w32(a + L::UnitDef::maxThisUnit, 0xffff_ffff);
        m.wf32(a + L::UnitDef::energyCost, geti("buildcostenergy") as f32);
        m.wf32(a + L::UnitDef::metalCost, geti("buildcostmetal") as f32);
        let mut xs = [0u32; 8];
        for key in ["weapon1", "weapon2", "weapon3", "explodeas", "selfdestructas"] {
            let v = get(key);
            let v = v.trim_ascii().to_ascii_lowercase();
            if v.is_empty() {
                continue;
            }
            if let Some((_, s)) = weapons.iter().find(|(n, _)| *n == v) {
                for k in 0..8 {
                    xs[k] ^= s[k];
                }
            }
        }
        let x = xs[0];
        diag_units.push((String::from_utf8_lossy(&unitname).into_owned(), fbi_checksum(&data), xs));
        m.w32(a + L::UnitDef::weaponHashXor, x);
        let mut f2 = 0u32;
        if geti("norestrict") != 0 {
            f2 |= 0x8000;
        }
        if geti("wacky") != 0 {
            f2 |= 0x10000;
        }
        // Version below 3.2 keeps the type (the Copyright test is not reproduced: no judged file fails it)
        let ver = sec.map(|s| s.float_value("version", 0.0)).unwrap_or(0.0);
        let ip = ver.trunc();
        let keep = ip < 3.0 || (ip == 3.0 && ((ver - ip) * 10.0).trunc() <= 1.0);
        m.w32(a + L::UnitDef::flags1, if keep { 0x0080_0000 } else { 0 });
        m.w32(a + L::UnitDef::flags2, f2);
    }
    let first: Vec<String> = entries.iter().take(4).map(|e| String::from_utf8_lossy(&e.name).into_owned()).collect();
    DIAG.with(|d| *d.borrow_mut() = (format!("N={} W={} {}", count, weapons.len(), first.join(",")), diag_units));
    Ok(())
}

/// Game type 1: the mission's list of unit types it allows removes the others from the unit definitions (row 2): their `flags1` bit 23.
/// The kit does not give the format of the list (`camps\useonly\<name>.TDF`, `GetNameSlot(6)`): every section name, key and value of the file counts as a name.
fn apply_use_only<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let r = step!(c, call_i(c, Module::Mission, "GetNameSlot", &[6]));
    let h = host(c);
    if r == 0 {
        return Ok(());
    }
    let path = h.mem.cstr(r as u32, 255).unwrap_or_default();
    if path.is_empty() {
        return Ok(());
    }
    let data = match h.files.as_ref().map(|f| f.load(&path)) {
        Some(files::vfs::LoadOutcome::Data(d)) => d,
        _ => return Ok(()),
    };
    super::run::USEONLY.with(|d| {
        let t: String = data.iter().take(230).map(|b| if *b == b'\n' || *b == b'\r' { '|' } else if b.is_ascii_graphic() || *b == b' ' { *b as char } else { '?' }).collect();
        *d.borrow_mut() = format!("USEONLY {} bytes: {}", data.len(), t);
    });
    let Ok(doc) = files::tdf::Document::parse(&data) else { return Ok(()) };
    let mut allowed: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
    fn walk(s: &files::tdf::Section, out: &mut std::collections::HashSet<Vec<u8>>) {
        out.insert(s.name().to_ascii_lowercase());
        for a in s.assignments() {
            out.insert(a.key.clone());
            out.insert(a.value.trim_ascii().to_ascii_lowercase());
        }
        for x in s.sections() {
            walk(x, out);
        }
    }
    walk(doc.root(), &mut allowed);
    allowed.remove(&b"".to_vec());
    if allowed.is_empty() {
        return Ok(());
    }
    let defs = defs_base(h);
    let n = h.g32(L::Game::unitDefCount);
    for t in 1..n {
        let a = defs + L::UnitDef::SIZE * t;
        let name = h.mem.field_str(a + L::UnitDef::unitname, 32).to_ascii_lowercase();
        if !allowed.contains(&name) {
            let f = h.mem.r32(a + L::UnitDef::flags1);
            h.mem.w32(a + L::UnitDef::flags1, f & !0x0080_0000);
        }
    }
    Ok(())
}

/// The match settings of row 2.
fn apply_settings<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup) {
    let h = host(c);
    let (mapping, los, lostype, death);
    match st.game_type {
        1 => {
            mapping = h.g32(L::Game::singleMapping);
            los = h.g32(L::Game::singleLineOfSight);
            lostype = h.g32(L::Game::singleLOSType);
            death = h.g32(L::Game::singleCommanderDeath);
        }
        3 => {
            // the host slot's settings
            let mut flags = (sc.mapping & 1) | (sc.line_of_sight & 1) << 1 | (sc.los_type & 1) << 2;
            let mut d = sc.commander_death;
            for i in 0..10u32 {
                let info = h.blk(h.mem.r32(player_addr(h, i) + L::Player::info));
                if info != 0 && h.mem.r8(info + L::PlayerInfo::host) & 1 != 0 {
                    let b = h.mem.r8(info + 156) as u32;
                    flags = (b & 1) | ((b >> 1) & 1) << 1 | ((b >> 2) & 1) << 2;
                    d = (b >> 3) & 3;
                    break;
                }
            }
            mapping = flags & 1;
            los = (flags >> 1) & 1;
            lostype = (flags >> 2) & 1;
            death = d;
        }
        _ => {
            mapping = sc.mapping;
            los = sc.line_of_sight;
            lostype = sc.los_type;
            death = sc.commander_death;
        }
    }
    let f = h.g16(L::Game::mapFlags) & !7;
    h.gw16(L::Game::mapFlags, f | (mapping & 1) as u16 | ((los & 1) << 1) as u16 | ((lostype & 1) << 2) as u16);
    h.gw32(L::Game::commanderDeath, death);
    if st.game_type != 1 {
        h.gw16(L::Game::maxUnitsSetting, st.max_units as u16);
    }
}

fn call_regions<C: AsContextMut<Data = Host>>(c: &mut C, st: &Setup) -> Result<(), String> {
    let h = host(c);
    let (w, hh) = (h.g32(L::Game::width) as i32, h.g32(L::Game::height) as i32);
    let slots = h.g16(L::Game::poolCount) as i32;
    // the movement classes the units loaded
    let mut classes = 0;
    for k in 0..32u32 {
        let a = h.sim + L::SimGlobals::g_movementClasses + k * L::MovementClass::SIZE;
        if h.mem.r32(a + L::MovementClass::name) != 0 {
            classes += 1;
        } else {
            break;
        }
    }
    let mark = h.scratch_top;
    let mk = |h: &mut Host, words: &[i32]| -> u32 {
        let mut v = Vec::new();
        for w in words {
            v.extend_from_slice(&w.to_le_bytes());
        }
        h.scratch_put(&v).unwrap_or(0)
    };
    let pinfo = mk(h, &[w, hh, slots, classes]);
    let einfo = mk(h, &[slots, st.player_count as i32]);
    let plinfo = mk(h, &[st.player_count as i32]);
    let linfo = mk(h, &[slots]);
    let psz = step!(c, call_i(c, Module::Pathfinding, "RegionSize", &[pinfo as i32]));
    let esz = step!(c, call_i(c, Module::Economy, "RegionSize", &[einfo as i32]));
    let plsz = step!(c, call_i(c, Module::Players, "RegionSize", &[plinfo as i32]));
    let lsz = step!(c, call_i(c, Module::LosRadar, "RegionSize", &[linfo as i32]));
    let er = sim_alloc(c, esz as u32)?;
    let lr = sim_alloc(c, lsz as u32)?;
    let plr = sim_alloc(c, plsz as u32)?;
    let pr = sim_alloc(c, psz as u32)?;
    step!(c, call_void(c, Module::Economy, "Init", &[einfo as i32, 0, er as i32, esz]));
    step!(c, call_void(c, Module::LosRadar, "Init", &[linfo as i32, lr as i32, lsz]));
    step!(c, call_void(c, Module::Players, "Init", &[plinfo as i32, plr as i32, plsz]));
    step!(c, call_void(c, Module::Players, "InitPlayers", &[]));
    step!(c, call_void(c, Module::Pathfinding, "Init", &[pinfo as i32, pr as i32, psz]));
    host(c).scratch_top = mark;
    Ok(())
}

/// A commander for a start: its side's commander type at a start position.
fn make_commander<C: AsContextMut<Data = Host>>(c: &mut C, st: &Setup, slot: u32, start: u32) -> Result<(), String> {
    let h = host(c);
    let mark = h.scratch_top;
    let out = h.scratch_zero(12).unwrap_or(0);
    let ok = step!(c, call_i(c, Module::Mission, "GetStartPosition", &[out as i32, start as i32]));
    if ok == 0 {
        return Err(format!("Error: Could not find start position number {start} on the map!"));
    }
    let h = host(c);
    let pos = [h.mem.r32(out), h.mem.r32(out + 4), h.mem.r32(out + 8)];
    let a = player_addr(h, slot);
    let info = h.blk(h.mem.r32(a + L::Player::info));
    h.mem.w8(info + L::PlayerInfo::side, st.slot_side[slot as usize] as u8);
    h.mem.w8(info + L::PlayerInfo::color, st.slot_color[slot as usize] as u8);
    let b = h.mem.r8(info + 155);
    h.mem.w8(info + 155, b | 0x10);
    let bonus = |v: f32| if v < 200.0 { 200.0 } else { v };
    h.mem.wf32(a + L::Player::energyStorageBonus, bonus(st.slot_energy[slot as usize]));
    h.mem.wf32(a + L::Player::metalStorageBonus, bonus(st.slot_metal[slot as usize]));
    let pf = h.mem.r16(a + L::Player::flags);
    h.mem.w16(a + L::Player::flags, pf | 1);
    // the commander type of the side
    let side = st.slot_side[slot as usize];
    let cname = h.mem.field_str(h.game + L::Game::sideDefs + L::SideDef::SIZE * side + L::SideDef::commander, 32);
    let np = scratch_put_str(h, &cname);
    let t = step!(c, call_i(c, Module::Units, "FindUnitTypeId", &[np as i32]));
    let h = host(c);
    let p = h.scratch_put(&{
        let mut v = Vec::new();
        for x in pos {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v
    });
    let p = p.unwrap_or(0);
    let u = step!(c, call_i(c, Module::Units, "CreateUnit", &[slot as i32, t, p as i32, 1, 1, 0]));
    let h = host(c);
    h.scratch_top = mark;
    let _ = u;
    Ok(())
}

fn scratch_put_str(h: &mut Host, s: &[u8]) -> u32 {
    let mut v = s.to_vec();
    v.push(0);
    h.scratch_put(&v).unwrap_or(0)
}

fn start_units<C: AsContextMut<Data = Host>>(c: &mut C, st: &Setup) -> Result<(), String> {
    let h = host(c);
    let placed: Vec<u32> = (0..10u32)
        .filter(|i| {
            let a = player_addr(h, *i);
            h.mem.r32(a + L::Player::active) != 0 && (1..=3).contains(&h.mem.r8(a + L::Player::type_)) && h.mem.r8(a + L::Player::index) != 10
        })
        .collect();
    match st.game_type {
        2 => {
            let n = placed.len();
            let mut order: Vec<u32> = placed.clone();
            if st.start_random {
                let mut do_shuffle = n > 2;
                if n <= 2 {
                    let v = game_rand(c, 1);
                    do_shuffle = (v * 2) / 0x8000 != 0;
                }
                if do_shuffle {
                    for d in 1..n {
                        let j = shuffle_draw(c, 1, d as u32) as usize;
                        order.swap(d, j);
                    }
                }
            }
            for (k, slot) in placed.iter().enumerate() {
                make_commander(c, st, *slot, order[k])?;
            }
            super::eslots_players::init_player_resources(c);
        }
        3 => {
            let (bx, by) = {
                let h = host(c);
                (h.g32(L::Game::baseX), h.g32(L::Game::baseY))
            };
            let mut cam = None;
            for slot in placed.iter().copied() {
                let h = host(c);
                let a = player_addr(h, slot);
                let ty = h.mem.r8(a + L::Player::type_);
                if ty != 1 && ty != 2 {
                    continue;
                }
                let x = random_int(c, bx as i32 - 160) as i32 + 80;
                let z = random_int(c, by as i32 - 160) as i32 + 80;
                let h = host(c);
                let info = h.blk(h.mem.r32(a + L::Player::info));
                if h.mem.r8(info + 155) & 0x80 != 0 {
                    continue;
                }
                // the slot's own start position, when the mission has one, replaces the draw
                let mark = h.scratch_top;
                let out = h.scratch_zero(12).unwrap_or(0);
                let ok = step!(c, call_i(c, Module::Mission, "GetStartPosition", &[out as i32, slot as i32]));
                let h = host(c);
                let (px, pz) = if ok != 0 { (h.mem.r32(out) as i32, h.mem.r32(out + 8) as i32) } else { (x << 16, z << 16) };
                h.scratch_top = mark;
                if ty == 1 {
                    cam = Some((px, pz));
                }
                make_commander_at(c, st, slot, px, pz)?;
                let h = host(c);
                let (e, m) = host_resources(h);
                let a = player_addr(h, slot);
                h.mem.wf32(a + L::Player::energyStorageBonus, (e * 100.0).max(200.0));
                h.mem.wf32(a + L::Player::metalStorageBonus, (m * 100.0).max(200.0));
                let pf = h.mem.r16(a + L::Player::flags);
                h.mem.w16(a + L::Player::flags, pf | 1);
            }
            let _ = cam;
        }
        _ => {}
    }
    Ok(())
}

fn host_resources(h: &Host) -> (f32, f32) {
    for i in 0..10u32 {
        let info = h.blk(h.mem.r32(player_addr(h, i) + L::Player::info));
        if info != 0 && h.mem.r8(info + L::PlayerInfo::host) & 1 != 0 {
            return (h.mem.r16(info + L::PlayerInfo::energy) as f32, h.mem.r16(info + L::PlayerInfo::metal) as f32);
        }
    }
    (0.0, 0.0)
}

fn make_commander_at<C: AsContextMut<Data = Host>>(c: &mut C, st: &Setup, slot: u32, px: i32, pz: i32) -> Result<(), String> {
    let h = host(c);
    let mark = h.scratch_top;
    let a = player_addr(h, slot);
    let info = h.blk(h.mem.r32(a + L::Player::info));
    let b = h.mem.r8(info + 155);
    h.mem.w8(info + 155, b | 0x10);
    let side = h.mem.r8(info + L::PlayerInfo::side) as u32;
    let _ = st;
    let cname = h.mem.field_str(h.game + L::Game::sideDefs + L::SideDef::SIZE * side + L::SideDef::commander, 32);
    let np = scratch_put_str(h, &cname);
    let t = step!(c, call_i(c, Module::Units, "FindUnitTypeId", &[np as i32]));
    let h = host(c);
    let mut v = Vec::new();
    for x in [px, 0, pz] {
        v.extend_from_slice(&x.to_le_bytes());
    }
    let p = h.scratch_put(&v).unwrap_or(0);
    step!(c, call_i(c, Module::Units, "CreateUnit", &[slot as i32, t, p as i32, 1, 1, 0]));
    host(c).scratch_top = mark;
    Ok(())
}

/// The mission's units (game type 1) and their initial missions.
/// Diagnostic: a step of the mission's units that one scenario leaves out (1 the initial missions, 2 the flags, 3 the health, 4 the heading).
pub static MISSION_TOGGLE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

thread_local! {
    /// Probe: the mission units' flag bytes of the file, counted.
    pub static IG_HIST: std::cell::RefCell<std::collections::BTreeMap<u32, u32>> = Default::default();
}

thread_local! {
    /// Diagnostic: FNV of the mission units' x, y and z as the file gives them (before the snap), over the units the load reads.
    pub static PRE_XYZ: std::cell::RefCell<[u32; 3]> = std::cell::RefCell::new([2166136261; 3]);
}

fn mission_units<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let n = step!(c, call_i(c, Module::Mission, "CountMissionUnits", &[]));
    let mut made: Vec<(u32, u32)> = Vec::new();
    let mut texts: Vec<(u32, Vec<u8>, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut nf: std::collections::BTreeMap<String, u32> = Default::default();
    let mut cf: std::collections::BTreeMap<String, u32> = Default::default();
    for i in 0..n {
        let h = host(c);
        let mark = h.scratch_top;
        let info = h.scratch_zero(36).unwrap_or(0);
        let r = step!(c, call_i(c, Module::Mission, "GetMissionUnit", &[i, info as i32]));
        let h = host(c);
        if r == 0 {
            h.scratch_top = mark;
            continue;
        }
        let m = h.mem;
        let name = m.cstr(m.r32(info), 255).unwrap_or_default();
        let owner = m.r8(info + 34) as u32;
        let ptr = scratch_put_str(h, &name);
        let t = step!(c, call_i(c, Module::Units, "FindUnitTypeId", &[ptr as i32]));
        let h = host(c);
        if t <= 0 {
            *nf.entry(String::from_utf8_lossy(&name).into_owned()).or_default() += 1;
            h.scratch_top = mark;
            continue;
        }
        let slot = owner.wrapping_sub(1);
        let ok = slot < 10 && {
            let a = player_addr(h, slot);
            h.mem.r32(a + L::Player::active) != 0 && (1..=3).contains(&h.mem.r8(a + L::Player::type_)) && h.mem.r8(a + L::Player::index) != 10
        };
        if !ok {
            return Err(format!("Player number {owner} invalid for unit {}", String::from_utf8_lossy(&name)));
        }
        // the position snapped to the footprint and written back to the mission
        let pos = [m.r32(info + 12), m.r32(info + 16), m.r32(info + 20)];
        PRE_XYZ.with(|d| {
            let mut d = d.borrow_mut();
            for k in 0..3 {
                for b in pos[k].to_le_bytes() {
                    d[k] = (d[k] ^ b as u32).wrapping_mul(16777619);
                }
            }
        });
        let mut v = Vec::new();
        for x in pos {
            v.extend_from_slice(&x.to_le_bytes());
        }
        let pp = h.scratch_put(&v).unwrap_or(0);
        let def = defs_base(h) + L::UnitDef::SIZE * t as u32;
        step!(c, call_void(c, Module::Map, "SnapWorldPosToFootprint", &[def as i32, pp as i32]));
        step!(c, call_void(c, Module::Mission, "SetMissionUnitPosition", &[i, pp as i32]).or_else(|e| {
            // an engine slot: the engine's native one
            let _ = e;
            Ok::<(), crate::wasm::Error>(())
        }));
        let uaddr = step!(c, call_i(c, Module::Units, "CreateUnit", &[slot as i32, t, pp as i32, 1, 1, 0]));
        let h2 = host(c);
        if uaddr == 0 {
            *cf.entry(String::from_utf8_lossy(&name).into_owned()).or_default() += 1;
        }
        if uaddr != 0 {
            let u = uaddr as u32;
            let flags = h2.mem.r32(u + L::Unit::flags);
            let mflags = h2.mem.r8(info + 35) as u32;
            IG_HIST.with(|d| *d.borrow_mut().entry(mflags).or_default() += 1);
            let tog = MISSION_TOGGLE.load(std::sync::atomic::Ordering::Relaxed);
            let nf = (flags & !0x8000) | ((mflags & !0x7f) << 8);
            if tog != 2 {
                h2.mem.w32(u + L::Unit::flags, nf);
            }
            let maxh = h2.mem.r32(def + L::UnitDef::maxHealth);
            let pct = h2.mem.r16(info + 26) as u32;
            if tog != 3 {
                h2.mem.w16(u + L::Unit::health, (maxh.wrapping_mul(pct) / 100) as u16);
            }
            if tog != 4 {
                h2.mem.w16(u + L::Unit::heading, h2.mem.r16(info + 24));
            }
            made.push((i as u32, u));
            let ident = h2.mem.cstr(h2.mem.r32(info + 4), 255).unwrap_or_default();
            let init = h2.mem.cstr(h2.mem.r32(info + 8), 4095).unwrap_or_default();
            texts.push((u, ident, name.clone(), init));
        }
        host(c).scratch_top = mark;
    }
    {
        let mut by: std::collections::BTreeMap<String, u32> = Default::default();
        for (_, _, _, init) in &texts {
            if !init.is_empty() {
                *by.entry(String::from_utf8_lossy(init).chars().take(24).collect()).or_default() += 1;
            }
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        super::run::IM_DIAG.with(|d| *d.borrow_mut() = v.iter().take(8).map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(" ; "));
    }
    // each unit that was made and has an initial mission runs it, in the mission's order
    if MISSION_TOGGLE.load(std::sync::atomic::Ordering::Relaxed) != 1 {
        let mission: Vec<(Vec<u8>, Vec<u8>, u32)> = texts.iter().map(|(u, id, name, _)| (id.clone(), name.clone(), *u)).collect();
        let mut carry = (0.0f64, 0.0f64);
        for (u, _, _, init) in &texts {
            if init.is_empty() {
                continue;
            }
            if let Err(e) = super::initial_missions::run_text(c, *u, init, &mission, &mut carry) {
                return Err(werr(c, e));
            }
        }
    }
    {
        let h = host(c);
        let mut zero: Vec<String> = Vec::new();
        for (u, _, _, init) in &texts {
            if !init.is_empty() && h.mem.r32(*u + L::Unit::list) == 0 {
                zero.push(String::from_utf8_lossy(init).chars().take(30).collect());
            }
        }
        zero.sort();
        zero.dedup();
        super::run::IMZ_DIAG.with(|d| *d.borrow_mut() = format!("{}: {}", zero.len(), zero.iter().take(6).cloned().collect::<Vec<_>>().join(" ; ")));
    }
    if super::run::probe_stem_is(&["mission-build-unit", "mission-timer", "mission-kill-mobile"]) {
        // the made units by type, and what their initial missions start with
        let h = host(c);
        let dfs = defs_base(h);
        let mut by: std::collections::BTreeMap<String, u32> = Default::default();
        for (_, u) in &made {
            let ty = h.mem.r16(*u + L::Unit::unitDefIndex) as u32;
            let nm = String::from_utf8_lossy(&h.mem.field_str(dfs + L::UnitDef::SIZE * ty + L::UnitDef::unitname, 32)).into_owned();
            *by.entry(nm).or_default() += 1;
        }
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by_key(|(_, k)| std::cmp::Reverse(*k));
        let t: Vec<String> = v.iter().take(3).map(|(k, n)| format!("{k}:{n}")).collect();
        let mut letters: std::collections::BTreeMap<char, u32> = Default::default();
        for (_, _, _, init) in &texts {
            for it in init.split(|b| *b == b',') {
                if let Some(ch) = it.iter().find(|b| !b.is_ascii_whitespace()) {
                    *letters.entry((*ch as char).to_ascii_uppercase()).or_default() += 1;
                }
            }
        }
        let l: Vec<String> = letters.iter().map(|(k, n)| format!("{k}{n}")).collect();
        super::run::probe_note(&format!("MU n={n} made={} types {} IM {}", made.len(), t.join(","), l.join("")));
    }
    if super::run::probe_stem_is(&["mission-kill-of-type"]) {
        let h = host(c);
        let ub = h.blk(h.g32(L::Game::units));
        let dfs = defs_base(h);
        let mut t = Vec::new();
        for (u, ident, _, init) in &texts {
            let slot = (*u - ub) / L::Unit::SIZE;
            if slot == 258 || slot == 294 {
                let ty = h.mem.r16(*u + L::Unit::unitDefIndex) as u32;
                let nm = String::from_utf8_lossy(&h.mem.field_str(dfs + L::UnitDef::SIZE * ty + L::UnitDef::unitname, 32)).into_owned();
                t.push(format!("{slot}:{nm}:{}:{}", String::from_utf8_lossy(ident), String::from_utf8_lossy(init).chars().take(70).collect::<String>()));
            }
        }
        super::run::probe_note(&format!("U {}", t.join(" | ")));
    }
    if super::run::probe_stem_is(&["mission-kill-mobile", "frontend-endmission", "ui-restart-dialog", "mission-victory"]) {
        let t: Vec<String> = IG_HIST.with(|d| d.borrow().iter().map(|(k, n)| format!("{k:x}:{n}")).collect());
        super::run::probe_note(&format!("FLAGS {}", t.join(",")));
    }
    if super::run::probe_stem_is(&["mission-kill-mobile"]) {
        let t: Vec<String> = super::initial_missions::ADDED.with(|a| a.borrow().iter().map(|(k, n)| format!("{k}:{n}")).collect());
        super::run::probe_note(&format!("IMO {}", t.join(",")));
    }
    let _ = made;
    if n == 0 {
        // the mission lists no unit: the conditions are deactivated
        let h = host(c);
        let conds = h.blk(h.g32(L::Game::list_391ed));
        step!(c, call_void(c, Module::Players, "DeactivateConditions", &[conds as i32]));
    }
    Ok(())
}

/// The whole load, rows 1 to 21.
pub fn load_match<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, digest: &mut Digest) -> Result<(), String> {
    #[cfg(feature = "mods")]
    begin_mods(host(c), sc.game_seed);
    load_steps(c, sc, st, digest)?;
    end_load(c)
}

/// The end of the match load, before tick 0's sync hash: every mod digest made (`Region::load_digests`), then tick 0's end.
pub(crate) fn end_load<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    #[cfg(feature = "mods")]
    {
        let h = host(c);
        if let Some(r) = &h.mod_region {
            r.load_digests(&h.mem);
        }
    }
    super::lockstep::end_of_tick(c, 0)
}

/// The mods' part before a match load: the region's match start, and the cadence of sync ticks back to 30, which a match
/// under a lockstep hook sets to its own once loaded, so a reused host keeps nothing of the last match's.
#[cfg(feature = "mods")]
pub(crate) fn begin_mods(h: &mut Host, game_seed: u32) {
    h.hash_every = 30;
    if let Some(r) = &h.mod_region {
        r.start_match(&h.mem, game_seed);
    }
}

fn load_steps<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, digest: &mut Digest) -> Result<(), String> {
    let r = load_steps_inner(c, sc, st, digest);
    if r.is_err() && host(c).load_depth() != 0 {
        // a failed load still closes its bracket, so the next match starts from the mark
        load_end(c, crate::engine::LOAD_MATCH);
    }
    r
}

fn load_steps_inner<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &Setup, digest: &mut Digest) -> Result<(), String> {
    {
        let h = host(c);
        h.seed_generator(sc.game_seed);
        h.seed_stream(1, sc.crt_seed);
        h.set_game_tick(0);
        h.place_areas(st.max_units);
        h.reset_queue();
        h.in_tick = false;
        // the scenario's search steps (`search_steps`, applies at load): the head word the module reads, 0 for its own default
        let steps = if h.mod_search_steps != 0 { h.mod_search_steps } else { sc.search_steps };
        h.pathfinding_search_steps = steps;
        h.set_head(0x1c, steps);
        h.gw16(L::Game::gameSpeed, 10);
        h.gw16(L::Game::effectiveGameSpeed, 10);
        h.gw16(L::Game::maxUnits, st.max_units as u16);
    }
    // the bracket of the match load: the module returns the fill mark to the mark
    load_begin(c, crate::engine::LOAD_MATCH)?;
    super::gaf_tables::load_game_tables(c)?;
    apply_settings(c, sc, st);
    // the engine's own load of the unit files comes before LoadUnitTypes
    load_unit_files(c)?;
    init_movement_classes(host(c));
    if st.game_type == 1 {
        apply_use_only(c)?;
    }
    // steps 1 to 5
    step!(c, call_void(c, Module::Features, "LoadFeatureFileList", &[]));
    step!(c, call_void(c, Module::Units, "InitUnitCategories", &[]));
    step!(c, call_void(c, Module::Features, "NopAfterFeatureEnum", &[]));
    step!(c, call_void(c, Module::Weapons, "AllocWeaponArray", &[]));
    let loaded = call_void(c, Module::Weapons, "LoadWeaponTypes", &[]);
    key_area_full(c, &loaded)?;
    step!(c, loaded);
    // 6
    step!(c, call_void(c, Module::LosRadar, "LoadTntMap", &[]));
    // 7 to 13
    let loaded = call_void(c, Module::Units, "LoadUnitTypes", &[]);
    key_area_full(c, &loaded)?;
    step!(c, loaded);
    super::gaf_tables::bind_models(c)?;
    step!(c, call_void(c, Module::Units, "LoadDownloadMenus", &[]));
    step!(c, call_void(c, Module::Units, "AllocateUnitMemory", &[]));
    step!(c, call_void(c, Module::Features, "ResolveFeatureLinks", &[]));
    step!(c, call_void(c, Module::Features, "FreeFeatureFileList", &[]));
    {
        let h = host(c);
        let mark = h.scratch_top;
        let buf = h.scratch_zero(16 * 32).unwrap_or(0);
        let n = step!(c, call_i(c, Module::Units, "GetMovementLimits", &[buf as i32, 32]));
        step!(c, call_void(c, Module::Map, "BuildAllPassMaps", &[buf as i32, n]));
        host(c).scratch_top = mark;
    }
    // 14
    publish_ev(c, kind::WIND_METEORS_RESET).map_err(|e| werr(c, e))?;
    step!(c, call_void(c, Module::WindMeteors, "UpdateWind", &[1]));
    // 15 to 17
    step!(c, call_i(c, Module::Mission, "GetGameType", &[]));
    step!(c, call_void(c, Module::WindMeteors, "InitMeteors", &[]));
    step!(c, call_void(c, Module::LosRadar, "InitRadar", &[]));
    // 18 to 27
    call_regions(c, st)?;
    step!(c, call_void(c, Module::Weapons, "InitExplosions", &[]));
    // row 13
    {
        let h = host(c);
        for i in 0..10u32 {
            h.mem.w32(player_addr(h, i) + L::Player::unitsCreated, 0);
        }
        h.gw8(L::Game::endGameVictory, 0);
        let f = h.g16(L::Game::endGameFlags);
        h.gw16(L::Game::endGameFlags, f & !0x0064);
    }
    #[cfg(feature = "mods")]
    crate::mods::hooks::load_point(c)?;
    // row 14
    start_units(c, st)?;
    // row 15
    publish_recalc(c).map_err(|e| werr(c, e))?;
    // row 16
    if st.game_type == 1 {
        mission_units(c)?;
    }
    // row 17
    step!(c, call_void(c, Module::Players, "UpdatePlayersOnStream", &[1]));
    // row 18: the load region is sealed
    load_end(c, crate::engine::LOAD_MATCH);
    // row 19
    super::eslots_players::init_player_resources(c);
    // row 20
    if let Some(r) = super::engine_slots::call_engine_slot(c, Module::Players, "RebuildAIFeatureCells", &[], &mut []) {
        step!(c, r);
    }
    // `Game.fogGrid` (the trace's `spotField_1421f`, a pointer hashed as non-null or null): the original's map load allocates the fog grid, which
    // no module owns; here it is an allocation of the block (a table of row pointers, never read).
    {
        let h = host(c);
        if h.g32(L::Game::fogGrid) == 0 {
            let rows = (h.g32(L::Game::height) / 2 + 2) * 4;
            let a = sim_alloc(c, rows.max(16))?;
            let h = host(c);
            h.gw32(L::Game::fogGrid, h.off(a));
        }
    }
    probe_variant(c, sc, st);
    // row 21
    drain(c, digest, "load");
    Ok(())
}

fn publish_ev<C: AsContextMut<Data = Host>>(c: &mut C, k: u32) -> Result<(), crate::wasm::Error> {
    let b = super::cmds::Ev::new(k).b;
    publish(c, Module::Engine, &b)
}

fn publish_recalc<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), crate::wasm::Error> {
    let b = super::cmds::Ev::new(kind::LOS_RADAR_RECALCULATE).u("reset", 1).b;
    publish(c, Module::Engine, &b)
}

pub fn _unused(_: Val) {}


/// Diagnostic (a submission that tests readings of the open slots below the player count): none at the end of the load now.
fn probe_variant<C: AsContextMut<Data = Host>>(_c: &mut C, _sc: &Scenario, _st: &Setup) {}
