//! The engine's slots of `mission` (specs/mission.md, sections 4 and 5) and the conditions slots of `players` that the mission load calls
//! (`NewConditions`, `RegisterConditions`, `DeleteConditions`, `FreeConditions`), natively; and the helpers the match setup calls
//! (`load_match_mission`, `start_position_count`, `map_exists`, `mission_exists`).
//!
//! The record is `Game.net` (a `Ref<Mission>`, block offset); every slot works on it. Texts, tables and the record are allocations of the block.
//! What the kit leaves out is listed in `/work/core/SPEC-QUESTIONS.md` (Q-conditions and Q-mission).
use super::engine_slots::engine_slots;
use super::host::{Host, LOAD_BASE};
use super::layout_gen as L;
use super::machine::*;
use super::mem::Mem;
use super::routes::Module;
use files::tdf::{Document, Section};
use std::cell::RefCell;
use crate::wasm::{AsContextMut, Val};

engine_slots! {
    (Mission, "SetMissionType", s_set_mission_type),
    (Mission, "FreeOtaEnumCacheAndMission", s_free_mission),
    (Mission, "AdvanceMission", s_advance_mission),
    (Mission, "GetCampaignName", s_get_campaign_name),
    (Mission, "LoadCampaign", s_load_campaign),
    (Mission, "LoadMissionByName", s_load_mission_by_name),
    (Mission, "MissionExists", s_mission_exists),
    (Mission, "RefreshMapList", s_refresh_map_list),
    (Mission, "SelectMission", s_select_mission),
    (Mission, "ComputeMapChecksum", s_compute_map_checksum),
    (Mission, "GetTerrainLength", s_get_terrain_length),
    (Mission, "CountMissions", s_count_missions),
    (Mission, "GetCampaignMissionName", s_get_campaign_mission_name),
    (Mission, "GetBriefing", s_get_briefing),
    (Mission, "GetDescription", s_get_description),
    (Mission, "GetPlanet", s_get_planet),
    (Mission, "GetTerrainSizeTier", s_get_terrain_size_tier),
    (Mission, "GetTranslatedName", s_get_translated_name),
    (Mission, "SelectSchema", s_select_schema),
    (Mission, "SetMissionUnitPosition", s_set_mission_unit_position),
    (Mission, "GetMemory", s_get_memory),
    (Mission, "GetNumPlayers", s_get_num_players),
    (Players, "NewConditions", s_new_conditions),
    (Players, "RegisterConditions", s_register_conditions),
    (Players, "FreeConditions", s_free_conditions),
    (Players, "DeleteConditions", s_delete_conditions),
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The engine's environment: the player's language, the translation table and the message boxes.

/// What the engine knows that no import gives a module: the preferred language (empty for none), the translation table's language prefix
/// and the translations (key, text), in the table's order, and the message boxes shown so far (`Error` captions).
#[derive(Default)]
pub struct Env {
    pub language: Vec<u8>,
    pub prefix: Vec<u8>,
    pub translations: Vec<(Vec<u8>, Vec<u8>)>,
    pub messages: Vec<String>,
}

thread_local! {
    static ENV: RefCell<Env> = RefCell::new(Env::default());
}

/// Sets the player's preferred language (empty for none).
pub fn set_language(language: &[u8]) {
    ENV.with(|e| e.borrow_mut().language = language.to_vec());
}

/// Sets the translation table: the language prefix of the localised keys and the (key, text) pairs in the table's order.
pub fn set_translations(prefix: &[u8], table: Vec<(Vec<u8>, Vec<u8>)>) {
    ENV.with(|e| {
        let mut e = e.borrow_mut();
        e.prefix = prefix.to_vec();
        e.translations = table;
    });
}

/// The message boxes the mission code showed (the texts, without the `Error` caption), oldest first; empties the list.
pub fn take_messages() -> Vec<String> {
    ENV.with(|e| std::mem::take(&mut e.borrow_mut().messages))
}

fn message(text: String) {
    ENV.with(|e| e.borrow_mut().messages.push(text));
}

fn language() -> Vec<u8> {
    ENV.with(|e| e.borrow().language.clone())
}

fn prefix() -> Vec<u8> {
    ENV.with(|e| e.borrow().prefix.clone())
}

/// The translation of a key; a key with no translation is its own translation.
fn translate(key: &[u8]) -> Vec<u8> {
    ENV.with(|e| {
        let e = e.borrow();
        e.translations.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, t)| t.clone()).unwrap_or_else(|| key.to_vec())
    })
}

/// The key of the first translation (in the table's order) whose text equals `text`, ignoring case.
fn key_of_text(text: &[u8]) -> Option<Vec<u8>> {
    ENV.with(|e| e.borrow().translations.iter().find(|(_, t)| t.eq_ignore_ascii_case(text)).map(|(k, _)| k.clone()))
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Small helpers.

type LResult<T> = Result<T, String>;

const FALLBACK_NAME: &[u8] = b"Error -- Unnamed Mission";

/// The record's linear address, or 0 when `Game.net` is null.
fn mrec(h: &Host) -> u32 {
    h.blk(h.g32(L::Game::net))
}

/// A text written into an `n`-byte field: at most `n - 1` bytes, a 0, the rest zero.
fn put_text(m: &Mem, a: u32, n: usize, t: &[u8]) {
    m.fill(a, n, 0);
    let k = t.len().min(n.saturating_sub(1));
    m.write(a, &t[..k]);
}

fn cut(v: &[u8], n: usize) -> Vec<u8> {
    v[..v.len().min(n.saturating_sub(1))].to_vec()
}

/// A key read into `n` bytes, with the default; and whether the key exists.
fn rd_str(s: &Section, key: &str, n: usize, def: &[u8]) -> (Vec<u8>, bool) {
    let (v, f) = s.string_value(key, def);
    (cut(v, n), f)
}

/// A localised key (the translation table's language prefix first, then the key itself) read into `n` bytes.
fn lstr(s: &Section, key: &str, n: usize, def: &[u8]) -> (Vec<u8>, bool) {
    let p = prefix();
    let (v, f) = s.language_string(&p, key, def);
    (cut(v, n), f)
}

fn f32_of(d: f64) -> f32 {
    d as f32
}

fn is_startpos(v: &[u8]) -> bool {
    v.len() >= 8 && v[..8].eq_ignore_ascii_case(b"StartPos")
}

fn alloc<C: AsContextMut<Data = Host>>(c: &mut C, n: u32) -> LResult<u32> {
    let h = host(c);
    sim_alloc(c, n)
}

fn alloc_text<C: AsContextMut<Data = Host>>(c: &mut C, t: &[u8]) -> LResult<u32> {
    let h = host(c);
    let a = alloc(c, t.len() as u32 + 1)?;
    h.mem.write(a, t);
    Ok(a)
}

fn file_opens(h: &mut Host, path: &[u8]) -> bool {
    let Some(f) = h.files.as_mut() else { return false };
    match f.open(path) {
        Some(hd) => {
            f.close(hd);
            true
        }
        None => false,
    }
}

fn file_length(h: &Host, path: &[u8]) -> i32 {
    h.files.as_ref().map(|f| f.length_by_name(path)).unwrap_or(0) as i32
}

/// The whole file, or None for a missing or empty file.
fn load_file(h: &Host, path: &[u8]) -> LResult<Option<Vec<u8>>> {
    use files::vfs::LoadOutcome;
    match h.files.as_ref().map(|f| f.load(path)) {
        Some(LoadOutcome::Data(d)) => Ok(Some(d)),
        Some(LoadOutcome::Fatal) => Err("an archived chunk could not be unpacked".to_string()),
        _ => Ok(None),
    }
}

/// The parsed file at `path` (a TdfFile load), None when it does not load.
/// The checksum the parser keeps for the top-level record `name` of the file's text (engine-play.md 4.3: the bytes after the record's `{` up to
/// the last two before its `}`, comments blanked); 0 when the file has no such record.
fn record_checksum(h: &Host, path: &[u8], name: &[u8]) -> u32 {
    let Ok(Some(d)) = load_file(h, path) else { return 0 };
    let mut recs = Vec::new();
    super::load::weapon_records(&d, &mut recs);
    let want = name.to_ascii_lowercase();
    recs.into_iter().find(|(n, _)| *n == want).map(|(_, k)| k).unwrap_or(0)
}

fn load_doc(h: &Host, path: &[u8]) -> LResult<Option<Document>> {
    match load_file(h, path)? {
        Some(d) => Document::parse(&d).map(Some).map_err(|e| format!("{e}")),
        None => Ok(None),
    }
}

/// `services.BuildDataPath(dir, name, ext)`: `dir\name.ext`.
fn data_path(dir: &[u8], name: &[u8], ext: &[u8]) -> Vec<u8> {
    let mut p = dir.to_vec();
    p.push(b'\\');
    // a campaign's `missionfile` may already carry the extension (`Zipper Attack.ota`): the path is not built with it twice
    let name = match name.len().checked_sub(ext.len() + 1) {
        Some(i) if name[i] == b'.' && name[i + 1..].eq_ignore_ascii_case(ext) => &name[..i],
        _ => name,
    };
    p.extend_from_slice(name);
    p.push(b'.');
    p.extend_from_slice(ext);
    p
}

/// The path "named from (dir, name, ext)" (mission.md 4, "File names"), without the writes. `name` is not empty.
fn named_path(h: &mut Host, dir: &[u8], name: &[u8], ext: &[u8]) -> Vec<u8> {
    let make = |d: &[u8]| -> Vec<u8> {
        let mut base = d.to_vec();
        base.push(b'\\');
        base.extend_from_slice(name);
        if let Some(i) = base.iter().rposition(|b| *b == b'.') {
            base.truncate(i);
        }
        base.push(b'.');
        base.extend_from_slice(ext);
        base.truncate(255);
        base
    };
    let lang = language();
    if !lang.is_empty() {
        let mut d = dir.to_vec();
        d.push(b'-');
        d.extend_from_slice(&lang);
        let p = make(&d);
        if file_opens(h, &p) {
            return p;
        }
    }
    make(dir)
}

/// Slot `i` is named from (dir, name, ext); `exists` follows names[1].
fn name_slot(h: &mut Host, rec: u32, i: usize, dir: &[u8], name: &[u8], ext: &[u8]) {
    let m = h.mem;
    let a = rec + L::Mission::names + 256 * i as u32;
    if name.is_empty() {
        m.fill(a, 256, 0);
    } else {
        let p = named_path(h, dir, name, ext);
        put_text(&m, a, 256, &p);
    }
    if i == 1 {
        refresh_exists(h, rec);
    }
}

fn refresh_exists(h: &mut Host, rec: u32) {
    let n = h.mem.field_str(rec + L::Mission::names + 256, 256);
    let len = if n.is_empty() { 0 } else { file_length(h, &n) };
    h.mem.w32(rec + L::Mission::exists, len as u32);
}

fn name_of(h: &Host, rec: u32, i: usize) -> Vec<u8> {
    h.mem.field_str(rec + L::Mission::names + 256 * i as u32, 256)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The conditions object (players' engine slots).

fn class_word(h: &Host, entry: u32) -> u32 {
    h.mem.r32(LOAD_BASE + 4 * entry)
}

/// `players.NewConditions`: an empty conditions object, active, with no victory or defeat conditions (a linear address).
pub fn new_conditions<C: AsContextMut<Data = Host>>(c: &mut C) -> LResult<u32> {
    let h = host(c);
    let a = alloc(c, L::MissionConditions::SIZE)?;
    h.mem.w32(a + L::MissionConditions::active, 1);
    Ok(a)
}

/// C's `%i` after any blanks: decimal, `0x` hex or octal by a leading 0, with a sign. Returns the value and the rest.
fn scan_i(t: &[u8]) -> Option<(i32, &[u8])> {
    let mut i = 0;
    while i < t.len() && matches!(t[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let mut neg = false;
    if i < t.len() && (t[i] == b'-' || t[i] == b'+') {
        neg = t[i] == b'-';
        i += 1;
    }
    let mut radix = 10u32;
    if i + 1 < t.len() && t[i] == b'0' && (t[i + 1] | 0x20) == b'x' && t.get(i + 2).is_some_and(|c| c.is_ascii_hexdigit()) {
        radix = 16;
        i += 2;
    } else if i < t.len() && t[i] == b'0' {
        radix = 8;
    }
    let st = i;
    let mut v: i64 = 0;
    while i < t.len() && (t[i] as char).to_digit(radix).is_some() {
        v = v.wrapping_mul(radix as i64).wrapping_add((t[i] as char).to_digit(radix).unwrap() as i64);
        i += 1;
    }
    if i == st {
        return None;
    }
    let v = if neg { -v } else { v };
    Some((v as i32, &t[i..]))
}

/// `NAME,i,i,...`: the leading letters, a comma, then `n` integers. Missing parts read as 0.
fn scan_name_ints(t: &[u8], n: usize) -> (Vec<u8>, Vec<i32>) {
    let k = t.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    let name = t[..k].to_vec();
    let mut vals = vec![];
    let mut rest = &t[k..];
    for _ in 0..n {
        if rest.first() != Some(&b',') {
            break;
        }
        match scan_i(&rest[1..]) {
            Some((v, r)) => {
                vals.push(v);
                rest = r;
            }
            None => break,
        }
    }
    vals.resize(n, 0);
    (name, vals)
}

/// One condition: a zeroed allocation of `size` with its class word (entry) and, for a class with a base, the base's word at 12;
/// appended to the victory or the defeat list.
fn make_condition<C: AsContextMut<Data = Host>>(c: &mut C, list: u32, victory: bool, entry: u32, size: u32, base: bool) -> LResult<u32> {
    let h = host(c);
    let m = h.mem;
    let c = alloc(c, size)?;
    m.w32(c, class_word(h, entry));
    if base {
        m.w32(c + 12, class_word(h, entry + 1));
    }
    let (arr, cnt) = if victory { (L::MissionConditions::victory, L::MissionConditions::victoryCount) } else { (L::MissionConditions::defeat, L::MissionConditions::defeatCount) };
    let n = m.r32(list + cnt);
    if n < 16 {
        m.w32(list + arr + 4 * n, h.off(c));
        m.w32(list + cnt, n + 1);
    }
    Ok(c)
}

fn put_name(m: &Mem, at: u32, name: &[u8]) {
    m.write(at, &name[..name.len().min(31)]);
}

/// `players.RegisterConditions(conditions, file)` (engine-play.md 4.3, "The conditions a mission file lists"): the header's 18 keys make
/// the victory and the defeat conditions; an empty list then gets a `VictoryDestroyAllUnits` / `DefeatAllUnitsKilled`.
pub fn register_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32, gh: Option<&Section>) -> LResult<()> {
    let h = host(c);
    if list == 0 {
        return Ok(());
    }
    let m = h.mem;
    if let Some(gh) = gh {
        let int = |k: &str, d: i32| gh.int_value(k, d);
        let txt = |k: &str| -> Option<Vec<u8>> {
            let (v, f) = gh.string_value(k, b"");
            f.then(|| cut(v, 255))
        };
        let anytype = |mut n: Vec<u8>| {
            if n.eq_ignore_ascii_case(b"ANYTYPE") {
                n.clear();
            }
            n
        };
        if int("KillEnemyCommander", 0) != 0 {
            make_condition(c, list, true, 39, 12, false)?;
        }
        if int("DestroyAllUnits", 0) != 0 {
            make_condition(c, list, true, 34, 12, false)?;
        }
        if int("KillAllMobileUnits", 0) != 0 {
            make_condition(c, list, true, 35, 20, true)?;
        }
        if let Some(t) = txt("BuildUnitType") {
            let c = make_condition(c, list, true, 31, 50, true)?;
            put_name(&m, c + 16, &t);
        }
        if let Some(t) = txt("CaptureUnitType") {
            let c = make_condition(c, list, true, 33, 44, false)?;
            put_name(&m, c + 12, &t);
        }
        if let Some(t) = txt("KillAllOfType") {
            let c = make_condition(c, list, true, 37, 54, true)?;
            put_name(&m, c + 16, &t);
        }
        if let Some(t) = txt("KillUnitType") {
            let (n, v) = scan_name_ints(&t, 1);
            let c = make_condition(c, list, true, 40, 48, false)?;
            put_name(&m, c + 12, &n);
            m.w32(c + 44, v[0] as u32);
        }
        if let Some(t) = txt("MoveUnitToRadius") {
            let (n, v) = scan_name_ints(&t, 3);
            let c = make_condition(c, list, true, 41, 64, true)?;
            put_name(&m, c + 16, &anytype(n));
            m.w32(c + 48, v[0] as u32);
            m.w32(c + 52, 0x12345678);
            m.w32(c + 56, v[1] as u32);
            m.w32(c + 60, (v[2] as u32) << 16);
        }
        for (key, entry) in [("UnitTypePassesX", 44u32), ("UnitTypePassesZ", 46)] {
            if let Some(t) = txt(key) {
                let (n, v) = scan_name_ints(&t, 1);
                let c = make_condition(c, list, true, entry, 52, true)?;
                put_name(&m, c + 16, &anytype(n));
                m.w32(c + 48, (v[0] >> 4) as u32);
            }
        }
        let t = int("VictoryTimerRunsOut", 0);
        if t > 0 {
            let c = make_condition(c, list, true, 43, 16, false)?;
            m.w32(c + 12, (t as u32).wrapping_mul(30));
        }
        if int("CommanderKilled", 0) != 0 {
            make_condition(c, list, false, 14, 12, false)?;
        }
        if int("AllUnitsKilled", 0) != 0 {
            make_condition(c, list, false, 6, 16, true)?;
        }
        if let Some(t) = txt("AllUnitsKilledOfType") {
            let c = make_condition(c, list, false, 8, 54, true)?;
            put_name(&m, c + 16, &t);
        }
        if let Some(t) = txt("UnitTypeKilled") {
            let (n, v) = scan_name_ints(&t, 1);
            let c = make_condition(c, list, false, 16, 48, false)?;
            put_name(&m, c + 12, &n);
            m.w32(c + 44, v[0] as u32);
        }
        let t = int("DeathTimerRunsOut", 0);
        if t > 0 {
            let c = make_condition(c, list, false, 15, 16, false)?;
            m.w32(c + 12, (t as u32).wrapping_mul(30));
        }
        let x = int("AnyUnitPassesX", -1);
        if x >= 0 {
            let c = make_condition(c, list, false, 10, 20, true)?;
            m.w32(c + 16, (x >> 4) as u32);
        }
        let z = int("AnyUnitPassesZ", -1);
        if z >= 0 {
            let c = make_condition(c, list, false, 12, 20, true)?;
            m.w32(c + 16, (z >> 4) as u32);
        }
    }
    if m.r32(list + L::MissionConditions::victoryCount) == 0 {
        make_condition(c, list, true, 34, 12, false)?;
    }
    if m.r32(list + L::MissionConditions::defeatCount) == 0 {
        make_condition(c, list, false, 6, 16, true)?;
    }
    Ok(())
}

/// `players.FreeConditions`: releases the condition objects of both lists (the lists stay empty).
pub fn free_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32) {
    let h = host(c);
    if list == 0 {
        return;
    }
    let m = h.mem;
    for (arr, cnt) in [(L::MissionConditions::victory, L::MissionConditions::victoryCount), (L::MissionConditions::defeat, L::MissionConditions::defeatCount)] {
        let n = m.r32(list + cnt).min(16);
        for i in 0..n {
            let r = m.r32(list + arr + 4 * i);
            if r != 0 {
                sim_free(c, h.blk(r));
            }
            m.w32(list + arr + 4 * i, 0);
        }
        m.w32(list + cnt, 0);
    }
}

/// `players.DeleteConditions`: frees the condition objects and then the object itself.
pub fn delete_conditions<C: AsContextMut<Data = Host>>(c: &mut C, list: u32) {
    let h = host(c);
    if list == 0 {
        return;
    }
    free_conditions(c, list);
    sim_free(c, list);
}

fn s_new_conditions<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match new_conditions(c) {
        Ok(a) => {
            ret_i32(r, a as i32);
            Ok(())
        }
        Err(e) => fatal(c, e),
    }
}

fn s_register_conditions<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match register_conditions(c, au32(a, 0), None) {
        Ok(()) => Ok(()),
        Err(e) => fatal(c, e),
    }
}

fn s_free_conditions<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    free_conditions(c, au32(a, 0));
    Ok(())
}

fn s_delete_conditions<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    delete_conditions(c, au32(a, 0));
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The record: making, freeing, the campaign file.

/// Releases the record's units (and their strings), rules, features and briefing; counts 0, refs null.
fn free_tables<C: AsContextMut<Data = Host>>(c: &mut C, rec: u32) {
    let h = host(c);
    let m = h.mem;
    let units = h.blk(m.r32(rec + L::Mission::units));
    let n = m.r32(rec + L::Mission::unitCount);
    if units != 0 {
        for i in 0..n.min(1 << 20) {
            let u = units + L::MissionUnit::SIZE * i;
            for f in [L::MissionUnit::name, L::MissionUnit::ident, L::MissionUnit::initialMission] {
                let s = m.r32(u + f);
                if s != 0 {
                    sim_free(c, h.blk(s));
                }
            }
        }
        sim_free(c, units);
    }
    for (r, cnt) in [(L::Mission::rules, L::Mission::ruleCount), (L::Mission::features, L::Mission::featureCount)] {
        let t = h.blk(m.r32(rec + r));
        if t != 0 {
            sim_free(c, t);
        }
        m.w32(rec + r, 0);
        m.w32(rec + cnt, 0);
    }
    m.w32(rec + L::Mission::units, 0);
    m.w32(rec + L::Mission::unitCount, 0);
    let b = h.blk(m.r32(rec + L::Mission::briefing));
    if b != 0 {
        sim_free(c, b);
    }
    m.w32(rec + L::Mission::briefing, 0);
}

/// Unloads the campaign file of the record.
fn list_unload(h: &mut Host, rec: u32) {
    let root = h.mem.r32(rec + L::Mission::list);
    let fi = (root >> 16) as usize;
    if root != 0 && fi < h.tdf.len() {
        h.tdf[fi] = super::host::TdfEntry { doc: Document::default(), records: vec![Vec::new()] };
    }
    h.mem.fill(rec + L::Mission::list, 12, 0);
}

/// Loads `doc` as the record's campaign file (a TdfFile handle: root = file index in the high half, record 1).
fn list_set(h: &mut Host, rec: u32, doc: Document) {
    h.tdf.push(super::host::TdfEntry { doc, records: vec![Vec::new()] });
    let idx = h.tdf.len() as u32 - 1;
    h.mem.w32(rec + L::Mission::list, (idx << 16) | 1);
    h.mem.w32(rec + L::Mission::list + 4, 0);
    h.mem.w32(rec + L::Mission::list + 8, 0);
}

/// A copy of the campaign file the record holds.
fn list_doc(h: &Host, rec: u32) -> Option<Document> {
    let root = h.mem.r32(rec + L::Mission::list);
    if root == 0 {
        return None;
    }
    h.tdf.get((root >> 16) as usize).map(|e| e.doc.clone())
}

/// Frees the record: the conditions, the tables, the briefing, the map list, the campaign file, the record.
fn free_record<C: AsContextMut<Data = Host>>(c: &mut C) {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return;
    }
    let list = h.blk(h.g32(L::Game::list_391ed));
    if list != 0 {
        free_conditions(c, list);
        sim_free(c, list);
        h.gw32(L::Game::list_391ed, 0);
    }
    free_tables(c, rec);
    let ml = h.mem.r32(rec + L::Mission::mapList);
    if ml != 0 {
        sim_free(c, ml);
    }
    list_unload(h, rec);
    sim_free(c, rec);
}

/// `SetMissionType`.
pub fn set_mission_type<C: AsContextMut<Data = Host>>(c: &mut C, ty: i32) -> LResult<()> {
    let h = host(c);
    let rec = mrec(h);
    if rec != 0 && h.mem.r32(rec + L::Mission::type_) as i32 == ty {
        return Ok(());
    }
    free_record(c);
    let a = alloc(c, L::Mission::SIZE)?;
    h.mem.w32(a + L::Mission::type_, ty as u32);
    h.gw32(L::Game::net, h.off(a));
    Ok(())
}

fn s_set_mission_type<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match set_mission_type(c, ai32(a, 0)) {
        Ok(()) => Ok(()),
        Err(e) => fatal(c, e),
    }
}

fn s_free_mission<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    free_record(c);
    h.gw32(L::Game::net, 0);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The campaign.

/// The campaign's count: the mission records `MISSION0`, `MISSION1`, ... that exist before the first missing one.
fn campaign_count(h: &Host, rec: u32) -> i32 {
    if h.mem.r8(rec + L::Mission::campaign) == 0 {
        return 0;
    }
    let Some(doc) = list_doc(h, rec) else { return 0 };
    let mut n = 0;
    while doc.root().section(format!("MISSION{n}")).is_some() {
        n += 1;
    }
    n
}

/// The localised `missionname` of mission record `index`, read into `size` bytes with the fallback text; None when the record is missing.
fn mission_record_name(doc: &Document, index: i32, size: usize) -> Option<Vec<u8>> {
    if index < 0 {
        return None;
    }
    let sec = doc.root().section(format!("MISSION{index}"))?;
    Some(lstr(sec, "missionname", size, FALLBACK_NAME).0)
}

fn s_get_campaign_name<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    let v = if rec != 0 && h.mem.r8(rec + L::Mission::campaign) != 0 { rec + L::Mission::campaign } else { 0 };
    ret_i32(r, v as i32);
    Ok(())
}

fn s_count_missions<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    ret_i32(r, if rec == 0 { 0 } else { campaign_count(h, rec) });
    Ok(())
}

fn s_mission_exists<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    ret_i32(r, (rec != 0 && campaign_count(h, rec) > ai32(a, 0)) as i32);
    Ok(())
}

fn s_get_campaign_mission_name<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (index, out, size) = (ai32(a, 0), au32(a, 1), ai32(a, 2));
    let h = host(c);
    let rec = mrec(h);
    let mut res = 0;
    if rec != 0 && size >= 1 && h.mem.r8(rec + L::Mission::campaign) != 0 {
        if let Some(doc) = list_doc(h, rec) {
            if let Some(name) = mission_record_name(&doc, index, size as usize) {
                put_text(&h.mem, out, size as usize, &name);
                res = 1;
            }
        }
    }
    ret_i32(r, res);
    Ok(())
}

/// `LoadCampaign(file)`.
pub fn load_campaign<C: AsContextMut<Data = Host>>(c: &mut C, file: &[u8]) -> LResult<()> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return Ok(());
    }
    let m = h.mem;
    list_unload(h, rec);
    let file = &file[..file.len().min(255)];
    put_text(&m, rec + L::Mission::campaign, 256, file);
    m.fill(rec + L::Mission::names, 2304, 0);
    m.w32(rec + L::Mission::exists, 0);
    if file.is_empty() {
        return Ok(());
    }
    // the game registers the rest of its data archives before it loads a campaign (the files service mounts ten `.hpi` files at a time)
    if let Some(f) = h.files.as_mut() {
        f.mount();
    }
    name_slot(h, rec, 0, b"camps", file, b"TDF");
    let path = name_of(h, rec, 0);
    match load_doc(h, &path)? {
        None => {
            message(format!("The requested campaign file, {}, does not exist.", String::from_utf8_lossy(&path)));
            // the record ends as LoadCampaign with an empty name leaves it
            put_text(&m, rec + L::Mission::campaign, 256, b"");
            m.fill(rec + L::Mission::names, 2304, 0);
            m.w32(rec + L::Mission::exists, 0);
            Ok(())
        }
        Some(doc) => {
            list_set(h, rec, doc);
            m.w32(rec + L::Mission::tntChecksum, 0);
            m.w32(rec + L::Mission::missionIndex, 0);
            load_mission(c, None)?;
            Ok(())
        }
    }
}

/// `LoadMissionByName(name)`; the result is the load's.
pub fn load_mission_by_name<C: AsContextMut<Data = Host>>(c: &mut C, name: &[u8]) -> LResult<bool> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return Ok(false);
    }
    let m = h.mem;
    m.w32(rec + L::Mission::tntChecksum, 0);
    let name = &name[..name.len().min(255)];
    match m.r32(rec + L::Mission::type_) {
        1 => {
            let n = campaign_count(h, rec);
            let Some(doc) = list_doc(h, rec) else { return Ok(false) };
            for i in 0..n {
                if let Some(mn) = mission_record_name(&doc, i, 256) {
                    if mn.eq_ignore_ascii_case(name) {
                        m.w32(rec + L::Mission::missionIndex, i as u32);
                        return load_mission(c, None);
                    }
                }
            }
            Ok(false)
        }
        t @ (2 | 3) => {
            let _ = t;
            let ok = load_mission(c, Some(name))?;
            let h = host(c);
            let ta = rec + L::Mission::text_b14;
            let lang = language();
            if ok && !lang.is_empty() && !lang.eq_ignore_ascii_case(b"english") {
                let tr = translate(&name.to_ascii_lowercase());
                m.fill(ta, 255, 0);
                m.write(ta, &tr[..tr.len().min(255)]);
                let cur = m.field_str(ta, 256);
                if cur.eq_ignore_ascii_case(name) {
                    put_text(&m, ta, 256, name);
                }
            } else {
                put_text(&h.mem, ta, 256, name);
            }
            Ok(ok)
        }
        _ => Ok(false),
    }
}

/// `SelectMission(index)`; the result is the load's.
pub fn select_mission<C: AsContextMut<Data = Host>>(c: &mut C, index: i32) -> LResult<bool> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return Ok(false);
    }
    h.mem.w32(rec + L::Mission::tntChecksum, 0);
    h.mem.w32(rec + L::Mission::missionIndex, index as u32);
    load_mission(c, None)
}

fn s_load_campaign<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let s = host(c).mem.cstr(au32(a, 0), 4096).unwrap_or_default();
    match load_campaign(c, &s) {
        Ok(()) => Ok(()),
        Err(e) => fatal(c, e),
    }
}

fn s_load_mission_by_name<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let s = host(c).mem.cstr(au32(a, 0), 4096).unwrap_or_default();
    match load_mission_by_name(c, &s) {
        Ok(v) => {
            ret_i32(r, v as i32);
            Ok(())
        }
        Err(e) => fatal(c, e),
    }
}

fn s_select_mission<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    match select_mission(c, ai32(a, 0)) {
        Ok(v) => {
            ret_i32(r, v as i32);
            Ok(())
        }
        Err(e) => fatal(c, e),
    }
}

fn s_advance_mission<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        ret_i32(r, 0);
        return Ok(());
    }
    let cur = h.mem.r32(rec + L::Mission::missionIndex) as i32;
    if campaign_count(h, rec) > cur.wrapping_add(1) {
        h.mem.w32(rec + L::Mission::tntChecksum, 0);
        h.mem.w32(rec + L::Mission::missionIndex, cur.wrapping_add(1) as u32);
        if let Err(e) = load_mission(c, None) {
            return fatal(c, e);
        }
        ret_i32(r, 1);
    } else {
        ret_i32(r, 0);
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Simple queries.

fn field_addr<C: AsContextMut<Data = Host>>(c: &mut C, r: &mut [Val], off: u32) -> Result<(), crate::wasm::Error> {
    let rec = mrec(host(c));
    ret_i32(r, if rec == 0 { 0 } else { (rec + off) as i32 });
    Ok(())
}

fn s_get_description<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::description)
}
fn s_get_planet<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::planet)
}
fn s_get_memory<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::memory)
}
fn s_get_num_players<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::numPlayers)
}
fn s_get_translated_name<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    field_addr(c, r, L::Mission::text_b14)
}

fn s_get_briefing<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    let v = if rec == 0 { 0 } else { h.blk(h.mem.r32(rec + L::Mission::briefing)) };
    ret_i32(r, v as i32);
    Ok(())
}

fn s_get_terrain_length<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    ret_i32(r, if rec == 0 { 0 } else { h.mem.r32(rec + L::Mission::exists) as i32 });
    Ok(())
}

fn s_get_terrain_size_tier<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    let e = if rec == 0 { 0 } else { h.mem.r32(rec + L::Mission::exists) as i32 };
    let v = if e < 0x3e6666 {
        16
    } else if e < 0x600000 {
        24
    } else if e < 0x800000 {
        32
    } else if e < 0xa00000 {
        48
    } else if e < 0xc00000 {
        64
    } else {
        128
    };
    ret_i32(r, v);
    Ok(())
}

fn s_set_mission_unit_position<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (index, pos) = (ai32(a, 0), au32(a, 1));
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 || index < 0 || index as u32 >= h.mem.r32(rec + L::Mission::unitCount) {
        return Ok(());
    }
    let u = h.blk(h.mem.r32(rec + L::Mission::units)) + L::MissionUnit::SIZE * index as u32;
    let (x, y, z) = (h.mem.r32(pos), h.mem.r32(pos + 4), h.mem.r32(pos + 8));
    h.mem.w32(u + L::MissionUnit::x, x);
    h.mem.w32(u + L::MissionUnit::y, y);
    h.mem.w32(u + L::MissionUnit::z, z);
    Ok(())
}

/// The number of start positions of the loaded mission or map: the rules of type 1.
pub fn start_position_count<C: AsContextMut<Data = Host>>(c: &mut C) -> u32 {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return 0;
    }
    let rules = h.blk(h.mem.r32(rec + L::Mission::rules));
    let n = h.mem.r32(rec + L::Mission::ruleCount);
    if rules == 0 {
        return 0;
    }
    (0..n).filter(|i| h.mem.r32(rules + L::MissionRule::SIZE * i + L::MissionRule::type_) == 1).count() as u32
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The checksum.

/// Section 5's checksum K of `b`.
pub fn checksum_k(b: &[u8]) -> u32 {
    let (mut a, mut x, mut cc, mut d) = (0u8, 0u8, 0u8, 0u8);
    for (i, v) in b.iter().enumerate() {
        let i8_ = i as u8;
        a = a.wrapping_add(*v);
        x ^= *v;
        cc = cc.wrapping_add(i8_ ^ *v);
        d ^= i8_.wrapping_add(*v);
    }
    ((d as u32) << 24) | ((cc as u32) << 16) | ((x as u32) << 8) | a as u32
}

fn read_range(h: &Host, name: &[u8], pos: i64, size: i64, total: i64) -> Vec<u8> {
    use files::vfs::ReadAtOutcome;
    // never read past the file, whatever the header says
    let size = size.min((total - pos).max(0));
    if size <= 0 {
        return Vec::new();
    }
    match h.files.as_ref().map(|f| f.read_at(name, pos, size)) {
        Some(ReadAtOutcome::Buffer(b)) => b,
        _ => Vec::new(),
    }
}

fn s_compute_map_checksum<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        ret_i32(r, 0);
        return Ok(());
    }
    let m = h.mem;
    let hc = m.r32(rec + L::Mission::headerChecksum);
    let tnt = m.r32(rec + L::Mission::tntChecksum);
    if tnt != 0 {
        ret_i32(r, (hc ^ tnt) as i32);
        return Ok(());
    }
    let name = name_of(h, rec, 1);
    if name.is_empty() || !file_opens(h, &name) {
        ret_i32(r, 0);
        return Ok(());
    }
    let total = file_length(h, &name) as i64;
    let head = read_range(h, &name, 0, 64, total);
    let w32 = |o: usize| -> u32 { head.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0) };
    if head.len() < 64 || w32(0) != 0x2000 {
        ret_i32(r, 0);
        return Ok(());
    }
    let (w, hh, p, n, o) = (w32(4) as i32 as i64, w32(8) as i32 as i64, w32(16) as i64, w32(28) as i32 as i64, w32(32) as i64);
    let plot_size = w * hh * 4;
    let plot = if (0..=i32::MAX as i64).contains(&plot_size) { read_range(h, &name, p, plot_size, total) } else { Vec::new() };
    let feat_size = n * 132;
    let feats = if feat_size > 0 && feat_size <= i32::MAX as i64 { read_range(h, &name, o, feat_size, total) } else { Vec::new() };
    let k = checksum_k(&head) ^ checksum_k(&plot) ^ checksum_k(&feats);
    m.w32(rec + L::Mission::tntChecksum, k);
    ret_i32(r, (hc ^ k) as i32);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The schema.

/// The schema a `SelectSchema` call chooses: the index of `Schema <n>` among the sections of the `GlobalHeader`, and its record name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub global_index: usize,
    pub schema_index: usize,
    pub name: Vec<u8>,
}

/// `SelectSchema`'s choice over a parsed file: `ty` the game type, `difficulty` `Game.difficulty`, `players` *P*, `weigh` when the caller gave a
/// name buffer (the weighing of types 2 and 3). `Err` is the fatal error of a file with no `GlobalHeader`.
pub fn pick_schema(doc: &Document, ty: i32, difficulty: i32, players: i32, weigh: bool) -> Result<Option<Pick>, String> {
    let names: &[&str] = match (ty, difficulty) {
        (1, 0) => &["Easy", "Medium", "Hard"],
        (1, 1) => &["Medium", "Easy", "Hard"],
        (1, 2) => &["Hard", "Medium", "Easy"],
        (2 | 3, _) => &["Network 1", "Network 2", "Network 3", "Network 4"],
        _ => return Ok(None),
    };
    let Some(gi) = doc.root().sections().position(|s| s.name() == b"globalheader") else {
        return Err("Very bad news!  No MSG!".to_string());
    };
    let global = doc.root().sections().nth(gi).ok_or_else(|| "Very bad news!  No MSG!".to_string())?;
    // Schema 0, 1, 2, ... up to the first missing one: (index among the global's sections, section)
    let mut first: std::collections::HashMap<&[u8], usize> = std::collections::HashMap::new();
    for (i, s) in global.sections().enumerate() {
        first.entry(s.name()).or_insert(i);
    }
    let mut schemas: Vec<(usize, &Section)> = Vec::new();
    for n in 0usize.. {
        let Some(i) = first.get(format!("schema {n}").as_bytes()) else { break };
        let Some(s) = global.sections().nth(*i) else { break };
        schemas.push((*i, s));
    }
    let mut best: Option<(usize, usize)> = None; // (n, index)
    let mut top = 0i32;
    let weighing = (ty == 2 || ty == 3) && weigh;
    for name in names {
        for (n, (idx, s)) in schemas.iter().enumerate() {
            let (kind, found) = rd_str(s, "type", 32, b"");
            if !found || !kind.eq_ignore_ascii_case(name.as_bytes()) {
                continue;
            }
            if !weighing {
                return Ok(Some(Pick { global_index: gi, schema_index: *idx, name: format!("Schema {n}").into_bytes() }));
            }
            let cnt = s
                .section("specials")
                .map(|sp| sp.sections().filter(|x| is_startpos(&rd_str(x, "specialwhat", 16, b"").0)).count() as i32)
                .unwrap_or(0);
            if cnt != 0 && (cnt == players || players == 0 || (cnt > top && top != players)) {
                best = Some((n, *idx));
                top = cnt;
            }
        }
    }
    Ok(best.map(|(n, idx)| Pick { global_index: gi, schema_index: idx, name: format!("Schema {n}").into_bytes() }))
}

/// *P*, the players of the match, for a game type.
fn match_players(h: &Host, ty: i32) -> i32 {
    let mut p = h.g16(L::Game::numPlayers) as i32;
    match ty {
        3 => {
            for i in (0..10u32).rev() {
                let v = h.g32(L::Game::table_2c28 + 4 * i) as i32;
                if v != -1 && v != 0 {
                    p = i as i32 + 1;
                    break;
                }
            }
        }
        2 => {
            let opts = h.blk(h.g32(L::Game::options));
            if opts != 0 {
                for i in (0..10u32).rev() {
                    if h.mem.r32(opts + 32 * i) != 0 {
                        p = i as i32 + 1;
                        break;
                    }
                }
            }
        }
        _ => {}
    }
    p
}

fn s_select_schema<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (ty, parser, schema) = (ai32(a, 0), au32(a, 1), au32(a, 2));
    let h = host(c);
    let root = h.mem.r32(parser);
    let fi = (root >> 16) as usize;
    if root == 0 || fi >= h.tdf.len() {
        ret_i32(r, 0);
        return Ok(());
    }
    let players = match_players(h, ty);
    let diff = h.g32(L::Game::difficulty) as i32;
    let pick = match pick_schema(&h.tdf[fi].doc, ty, diff, players, schema != 0) {
        Ok(p) => p,
        Err(e) => return fatal(c, e),
    };
    let Some(p) = pick else {
        ret_i32(r, 0);
        return Ok(());
    };
    let h = host(c);
    h.tdf[fi].records.push(vec![p.global_index, p.schema_index]);
    let n = h.tdf[fi].records.len() as u32;
    h.mem.w32(parser + 4, ((fi as u32) << 16) | n);
    if schema != 0 {
        h.mem.write(schema, &p.name);
        h.mem.w8(schema + p.name.len() as u32, 0);
    }
    ret_i32(r, 1);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Loading the mission.

fn wind_meteors_loaded(h: &Host) -> bool {
    h.mods.get(Module::WindMeteors as usize).is_some_and(|m| !m.funcs.is_empty())
}

/// Publishes one wind_meteors event from the engine's outbox (when no module is loaded, only the log of published effects sees it).
fn publish_meteors<C: AsContextMut<Data = Host>>(c: &mut C, bytes: &[u8]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    if wind_meteors_loaded(h) {
        publish(c, Module::Engine, bytes)
    } else {
        if let Some(log) = h.emit_log.as_mut() {
            log.push((Module::Engine, bytes.to_vec()));
        }
        Ok(())
    }
}

/// `wind_meteors.LoadMeteorDefaults(params)` over a 48-byte `MeteorShowerParams`; without the module the params stay.
fn meteor_defaults<C: AsContextMut<Data = Host>>(c: &mut C, params: &mut [u8; 48]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    if !wind_meteors_loaded(h) {
        return Ok(());
    }
    let mark = h.scratch_top;
    let Some(a) = h.scratch_put(&params[..]) else { return fatal(c, "the scratch area is full".to_string()) };
    let res = call_void(c, Module::WindMeteors, "LoadMeteorDefaults", &[a as i32]);
    let h = host(c);
    let out = h.mem.read(a, 48);
    h.scratch_top = mark;
    params.copy_from_slice(&out);
    res
}

/// The table of units, rules and features of the schema record *S*.
fn load_tables<C: AsContextMut<Data = Host>>(c: &mut C, rec: u32, s: &Section) -> LResult<()> {
    let h = host(c);
    let m = h.mem;
    // units
    if let Some(units) = s.section("units") {
        let subs: Vec<&Section> = units.sections().collect();
        let n = subs.len() as u32;
        let table = alloc(c, (L::MissionUnit::SIZE * n).max(1))?;
        m.w32(rec + L::Mission::units, h.off(table));
        m.w32(rec + L::Mission::unitCount, n);
        for (i, u) in subs.iter().enumerate() {
            let at = table + L::MissionUnit::SIZE * i as u32;
            for (key, f) in [("Unitname", L::MissionUnit::name), ("Ident", L::MissionUnit::ident), ("InitialMission", L::MissionUnit::initialMission)] {
                let (t, found) = rd_str(u, key, 1024, b"");
                if found {
                    let a = alloc_text(c, &t)?;
                    m.w32(at + f, h.off(a));
                }
            }
            let mul = |k: &str| u.int_value(k, 0).wrapping_mul(65536) as u32;
            m.w32(at + L::MissionUnit::x, mul("XPos"));
            m.w32(at + L::MissionUnit::y, mul("YPos"));
            m.w32(at + L::MissionUnit::z, mul("ZPos"));
            let angle = u.int_value("Angle", 0).wrapping_mul(65536) / 360;
            m.w16(at + L::MissionUnit::angle, angle as u16);
            let mut player = (u.int_value("Player", 0) & 0xff) as u8;
            if player == 0 {
                player = 1;
            }
            m.w8(at + L::MissionUnit::player, player);
            m.w16(at + L::MissionUnit::health, u.int_value("HealthPercentage", 100) as u16);
            m.w16(at + L::MissionUnit::buildPriority, u.int_value("BuildPriority", 0) as u16);
            m.w32(at + L::MissionUnit::creationCountdown, u.int_value("CreationCountdown", 0) as u32);
            let bit = |k: &str, sh: u32| (((u.int_value(k, 0) & 1) as u8) << sh) as u8;
            let flags = bit("MissionCriticalUnit", 4) | bit("AiIgnore", 5) | bit("AiPriorityTarget", 6) | bit("Immunity", 7) | (u.int_value("InitialGroup", 0) & 0xf) as u8;
            m.w8(at + L::MissionUnit::flags, flags);
        }
    }
    // rules
    if let Some(sp) = s.section("specials") {
        let subs: Vec<&Section> = sp.sections().collect();
        let n = subs.len() as u32;
        let table = alloc(c, (L::MissionRule::SIZE * n).max(1))?;
        m.w32(rec + L::Mission::rules, h.off(table));
        m.w32(rec + L::Mission::ruleCount, n);
        let mut unnumbered = 0i32;
        for (i, x) in subs.iter().enumerate() {
            let what = rd_str(x, "specialwhat", 256, b"").0;
            if !is_startpos(&what) {
                continue;
            }
            let at = table + L::MissionRule::SIZE * i as u32;
            let rest = &what[8..];
            let value = if rest.first().is_some_and(|b| b.is_ascii_digit()) {
                let mut v = 0i32;
                for b in rest.iter().take_while(|b| b.is_ascii_digit()) {
                    v = v.wrapping_mul(10).wrapping_add((*b - b'0') as i32);
                }
                v
            } else {
                unnumbered += 1;
                unnumbered
            };
            let id = if value > 0 { value - 1 } else { value };
            m.w32(at + L::MissionRule::type_, 1);
            m.w32(at + L::MissionRule::id, id as u32);
            m.w16(at + L::MissionRule::x, x.int_value("XPos", 0) as u16);
            m.w16(at + L::MissionRule::z, x.int_value("ZPos", 0) as u16);
        }
    }
    // features
    if let Some(fs) = s.section("features") {
        let subs: Vec<&Section> = fs.sections().collect();
        let n = subs.len() as u32;
        let table = alloc(c, (L::MissionFeature::SIZE * n).max(1))?;
        m.w32(rec + L::Mission::features, h.off(table));
        m.w32(rec + L::Mission::featureCount, n);
        for (i, f) in subs.iter().enumerate() {
            let at = table + L::MissionFeature::SIZE * i as u32;
            let name = rd_str(f, "Featurename", 128, b"").0;
            let (x, y) = (f.int_value("XPos", -1), f.int_value("ZPos", -1));
            put_text(&m, at + L::MissionFeature::name, 128, &name);
            m.w32(at + L::MissionFeature::x, x as u32);
            m.w32(at + L::MissionFeature::y, y as u32);
            if x < 0 || y < 0 {
                m.w8(at + L::MissionFeature::name, 0);
            }
        }
    }
    Ok(())
}

/// Loads the mission (mission.md 4, "Loading the mission"): `name` is the map's name for types 2 and 3, None for type 1.
/// `Ok(true)` when it loads, `Ok(false)` when it does not (the record keeps what was written so far), `Err` for a fatal error.
pub fn load_mission<C: AsContextMut<Data = Host>>(c: &mut C, name: Option<&[u8]>) -> LResult<bool> {
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return Ok(false);
    }
    let m = h.mem;
    // the conditions object
    let old = h.blk(h.g32(L::Game::list_391ed));
    delete_conditions(c, old);
    let nc = new_conditions(c)?;
    h.gw32(L::Game::list_391ed, h.off(nc));
    // the figures and tables
    for f in [L::Mission::surfaceMetal, L::Mission::minWindSpeed, L::Mission::maxWindSpeed, L::Mission::gravity] {
        m.w32(rec + f, u32::MAX);
    }
    m.wf32(rec + L::Mission::tidalStrength, -1.0);
    m.w32(rec + L::Mission::lavaWorld, 0);
    m.w32(rec + L::Mission::noSeaLevelTrigger, 0);
    m.fill(rec + L::Mission::planet, 128, 0);
    m.fill(rec + L::Mission::description, 128, 0);
    free_tables(c, rec);

    let ty = m.r32(rec + L::Mission::type_) as i32;
    let doc: Document;
    let ota_path: Vec<u8>;
    match ty {
        1 => {
            let idx = m.r32(rec + L::Mission::missionIndex) as i32;
            let cdoc = list_doc(h, rec);
            let msec = cdoc.as_ref().and_then(|d| if idx >= 0 { d.root().section(format!("MISSION{idx}")) } else { None });
            let Some(msec) = msec else {
                message(format!("The requested mission file, MISSION{idx}, does not exist."));
                return Ok(false);
            };
            let mn = lstr(msec, "missionname", 256, b"").0;
            let (mf, has) = rd_str(msec, "missionfile", 256, b"");
            if !has {
                put_text(&m, rec + L::Mission::missionName, 256, &mn);
                message("Old TED format no longer supported!".to_string());
                return Ok(false);
            }
            let mf_s = String::from_utf8_lossy(&mf).into_owned();
            let path = data_path(b"Maps", &mf, b"OTA");
            let Some(d) = load_doc(h, &path)? else {
                put_text(&m, rec + L::Mission::missionName, 256, &mn);
                message(format!("Hey, joker!  There is no mission defintion for this mission: {mf_s}"));
                return Ok(false);
            };
            let Some(gh) = d.root().section("GlobalHeader") else {
                put_text(&m, rec + L::Mission::missionName, 256, &mn);
                message(format!("Hey, joker!  Mission file {mf_s} is corrupt (no header found)."));
                return Ok(false);
            };
            put_text(&m, rec + L::Mission::missionName, 256, &mn);
            h.gw16(L::Game::maxUnitsSetting, gh.int_value("maxunits", 200) as u16);
            name_slot(h, rec, 1, b"Maps", &mf, b"TNT");
            doc = d;
            ota_path = path;
        }
        2 | 3 => {
            let name = cut(name.unwrap_or(b""), 256);
            let path = data_path(b"Maps", &name, b"OTA");
            if let Some(d) = load_doc(h, &path)? {
                m.w32(rec + L::Mission::exists, 0);
                put_text(&m, rec + L::Mission::missionName, 256, &name);
                name_slot(h, rec, 1, b"Maps", &name, b"TNT");
                doc = d;
                ota_path = path;
            } else {
                m.w32(rec + L::Mission::exists, 0);
                let Some(key) = key_of_text(&name) else {
                    put_text(&m, rec + L::Mission::missionName, 256, &name);
                    return Ok(false);
                };
                put_text(&m, rec + L::Mission::missionName, 256, &key);
                let path = data_path(b"Maps", &key, b"OTA");
                let Some(d) = load_doc(h, &path)? else { return Ok(false) };
                name_slot(h, rec, 1, b"Maps", &cut(&key, 256), b"TNT");
                doc = d;
                ota_path = path;
            }
        }
        _ => return Ok(false),
    }

    // the header
    let Some(gh) = doc.root().section("GlobalHeader") else {
        message("No GlobalHeader block in mission file!".to_string());
        return Ok(false);
    };
    m.w32(rec + L::Mission::headerChecksum, record_checksum(h, &ota_path, b"GlobalHeader"));
    let brief = lstr(gh, "brief", 256, b"").0;
    name_slot(h, rec, 2, b"camps\\briefs", &brief, b"TXT");
    let bname = name_of(h, rec, 2);
    let blen = if bname.is_empty() { 0 } else { file_length(h, &bname) };
    if blen > 0 {
        let bytes = read_range(h, &bname, 0, blen as i64, blen as i64);
        let a = alloc(c, bytes.len() as u32 + 1)?;
        m.write(a, &bytes);
        m.w32(rec + L::Mission::briefing, h.off(a));
    } else {
        m.w32(rec + L::Mission::briefing, 0);
    }
    let narration = lstr(gh, "narration", 256, b"").0;
    name_slot(h, rec, 3, b"camps\\briefs", &narration, b"WAV");
    let hint = lstr(gh, "missionhint", 256, b"").0;
    name_slot(h, rec, 4, b"camps\\hints", &hint, b"TXT");
    let glamour = rd_str(gh, "glamour", 256, b"").0;
    name_slot(h, rec, 5, b"", &glamour, b"PCX");
    let gsound = rd_str(gh, "glamoursound", 256, b"").0;
    name_slot(h, rec, 8, b"camps\\briefs", &gsound, b"WAV");
    let useonly = rd_str(gh, "UseOnlyUnits", 256, b"").0;
    name_slot(h, rec, 6, b"camps\\useonly", &useonly, b"TDF");
    h.gw32(L::Game::singleMapping, gh.int_value("mapping", 0) as u32);
    h.gw32(L::Game::singleLineOfSight, gh.int_value("lineofsight", 0) as u32);
    h.gw32(L::Game::singleLOSType, 1);
    h.gw32(L::Game::singleCommanderDeath, 0);
    put_text(&m, rec + L::Mission::memory, 128, &rd_str(gh, "memory", 128, b"").0);
    put_text(&m, rec + L::Mission::numPlayers, 128, &rd_str(gh, "numplayers", 128, b"").0);
    put_text(&m, rec + L::Mission::planet, 128, &rd_str(gh, "Planet", 128, b"").0);
    h.gw32(L::Game::skip, gh.int_value("nomovie", 0) as u32);
    let d = rd_str(gh, "missiondescription", 128, b"No description available").0;
    let k = d.to_ascii_lowercase();
    let t = translate(&k);
    put_text(&m, rec + L::Mission::description, 128, if t.eq_ignore_ascii_case(&k) { &d } else { &t });
    for (key, f) in [
        ("minwindspeed", L::Mission::minWindSpeed),
        ("maxwindspeed", L::Mission::maxWindSpeed),
        ("gravity", L::Mission::gravity),
        ("lavaworld", L::Mission::lavaWorld),
        ("nosealeveltrigger", L::Mission::noSeaLevelTrigger),
        ("waterdoesdamage", L::Mission::waterDoesDamage),
        ("waterdamage", L::Mission::waterDamage),
    ] {
        m.w32(rec + f, gh.int_value(key, 0) as u32);
    }
    for (key, f) in [("tidalstrength", L::Mission::tidalStrength), ("killmul", L::Mission::killMul), ("timemul", L::Mission::timeMul)] {
        m.wf32(rec + f, f32_of(gh.float_value(key, 0.0)));
    }
    // the conditions
    let list = h.blk(h.g32(L::Game::list_391ed));
    register_conditions(c, list, Some(gh))?;

    // the schema
    let diff = h.g32(L::Game::difficulty) as i32;
    let players = match_players(h, ty);
    let Some(pick) = pick_schema(&doc, ty, diff, players, true)? else {
        message("No suitable schema type in mission file!".to_string());
        return Ok(false);
    };
    let schema = doc.root().sections().nth(pick.global_index).and_then(|g| g.sections().nth(pick.schema_index)).ok_or("schema vanished")?;
    let fl = |v: i32| v as f32;
    m.wf32(rec + L::Mission::startMetal, fl(schema.int_value("HumanMetal", 0)));
    m.wf32(rec + L::Mission::startEnergy, fl(schema.int_value("HumanEnergy", 0)));
    m.wf32(rec + L::Mission::startMetal + 4, fl(schema.int_value("ComputerMetal", 0)));
    m.wf32(rec + L::Mission::startEnergy + 4, fl(schema.int_value("ComputerEnergy", 0)));
    m.w32(rec + L::Mission::surfaceMetal, schema.int_value("SurfaceMetal", 0) as u32);
    let ai = rd_str(schema, "aiprofile", 256, b"").0;
    name_slot(h, rec, 7, b"ai", &ai, b"txt");
    if name_of(h, rec, 7).is_empty() {
        name_slot(h, rec, 7, b"ai", b"default", b"txt");
    }

    // the meteor shower
    let mut params = [0u8; 48];
    let weapon = rd_str(schema, "MeteorWeapon", 32, b"").0;
    params[..weapon.len()].copy_from_slice(&weapon);
    let put_i = |p: &mut [u8; 48], o: usize, v: i32| p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    let put_f = |p: &mut [u8; 48], o: usize, v: f32| p[o..o + 4].copy_from_slice(&v.to_bits().to_le_bytes());
    if !weapon.is_empty() {
        let radius = schema.int_value("MeteorRadius", 0);
        let dens = f32_of(schema.float_value("MeteorDensity", 0.0));
        let dur = f32_of(schema.float_value("MeteorDuration", 0.0));
        let int = f32_of(schema.float_value("MeteorInterval", 0.0));
        put_i(&mut params, 32, radius);
        put_f(&mut params, 36, dens);
        put_f(&mut params, 40, dur);
        put_f(&mut params, 44, int);
        if radius == 0 || dens == 0.0 || dur == 0.0 || int == 0.0 {
            meteor_defaults(c, &mut params).map_err(|e| e.to_string())?;
        }
        publish_meteors(c, &64u32.to_le_bytes()).map_err(|e| e.to_string())?;
    } else {
        publish_meteors(c, &65u32.to_le_bytes()).map_err(|e| e.to_string())?;
        meteor_defaults(c, &mut params).map_err(|e| e.to_string())?;
    }
    let mut ev = 66u32.to_le_bytes().to_vec();
    ev.extend_from_slice(&params);
    publish_meteors(c, &ev).map_err(|e| e.to_string())?;

    // the tables
    let h = host(c);
    if let Some(s) = doc.root().section("globalheader").and_then(|g| g.section(&pick.name)) {
        load_tables(c, rec, s)?;
    }
    Ok(true)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The map list.

/// The maps of the front end's list: the base names of the `Maps\*.OTA` files that have a network schema, sorted ignoring case.
fn build_map_list(h: &Host) -> Vec<Vec<u8>> {
    let Some(f) = h.files.as_ref() else { return Vec::new() };
    let mut names: Vec<Vec<u8>> = Vec::new();
    for n in f.list(b"Maps\\*.ota", false) {
        if n.len() > 4 && n[n.len() - 4..].eq_ignore_ascii_case(b".ota") {
            let base = n[..n.len() - 4].to_vec();
            if names.iter().any(|x| x.eq_ignore_ascii_case(&base)) {
                continue;
            }
            let path = data_path(b"Maps", &base, b"OTA");
            let net = matches!(h.files.as_ref().map(|f| f.load(&path)), Some(files::vfs::LoadOutcome::Data(d)) if files::ota::Ota::parse(&d).is_ok_and(|o| o.has_network_schema()));
            if net {
                names.push(base);
            }
        }
    }
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names
}

fn s_refresh_map_list<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let mp = ai32(a, 0);
    let h = host(c);
    let rec = mrec(h);
    if rec == 0 {
        return Ok(());
    }
    let m = h.mem;
    if m.r32(rec + L::Mission::multi) != 0 && mp == 0 && m.r32(rec + L::Mission::mapList) != 0 {
        sim_free(c, m.r32(rec + L::Mission::mapList));
        m.w32(rec + L::Mission::mapList, 0);
    }
    if m.r32(rec + L::Mission::mapList) == 0 {
        let names = build_map_list(h);
        let total: usize = names.iter().map(|n| n.len() + 1).sum();
        let buf = match alloc(c, total as u32) {
            Ok(b) => b,
            Err(e) => return fatal(c, e),
        };
        let mut p = buf;
        for n in &names {
            m.write(p, n);
            p += n.len() as u32 + 1;
        }
        m.w32(rec + L::Mission::mapList, buf);
        m.w32(rec + L::Mission::mapCount, names.len() as u32);
    }
    // the record ends as LoadMissionByName with the list's first name leaves it; the result is ignored
    let ml = m.r32(rec + L::Mission::mapList);
    if m.r32(rec + L::Mission::mapCount) > 0 && ml != 0 {
        let first = m.cstr(ml, 255).unwrap_or_default();
        if let Err(e) = load_mission_by_name(c, &first) {
            return fatal(c, e);
        }
    }
    m.w32(rec + L::Mission::multi, mp as u32);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// What the match setup calls.

/// What the mission lacks, for the scenario errors of engine-play.md 4.13.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionError {
    /// `no map named "<name>"`
    NoMap,
    /// `no mission named "<name>"`
    NoMission,
    /// `no campaign named "<name>"`
    NoCampaign,
    /// a fatal error of the load (a corrupt file, a full block)
    Fatal(String),
}

impl From<String> for MissionError {
    fn from(s: String) -> MissionError {
        MissionError::Fatal(s)
    }
}

/// The mission part of engine-play.md 4.2 items 3 and 4: the mission type is the game type; for type 1 the campaign `camps/<campaign>.tdf` is loaded
/// and then the mission named `map` of it is selected, `difficulty` choosing the schema; for types 2 and 3 the map named `map` is loaded.
pub fn load_match_mission<C: AsContextMut<Data = Host>>(c: &mut C, game_type: u32, campaign: Option<&[u8]>, map: &[u8], difficulty: u32) -> Result<(), MissionError> {
    if !(1..=3).contains(&game_type) {
        return Err(MissionError::Fatal(format!("game type {game_type} has no mission")));
    }
    let h = host(c);
    h.gw32(L::Game::difficulty, difficulty);
    set_mission_type(c, game_type as i32)?;
    if game_type == 1 {
        let camp = campaign.ok_or(MissionError::NoCampaign)?;
        load_campaign(c, camp)?;
        let h = host(c);
        let rec = mrec(h);
        if h.mem.r32(rec + L::Mission::list) == 0 {
            return Err(MissionError::NoCampaign);
        }
        if !load_mission_by_name(c, map)? {
            let h = host(c);
            let rec = mrec(h);
            let names: Vec<String> = match list_doc(h, rec) {
                Some(doc) => (0..campaign_count(h, rec)).filter_map(|i| mission_record_name(&doc, i, 256)).map(|n| String::from_utf8_lossy(&n).into_owned()).collect(),
                None => Vec::new(),
            };
            return Err(MissionError::Fatal(format!("no mission {:?}; messages {:?}; campaign missions {:?}", String::from_utf8_lossy(map), take_messages(), names)));
        }
    } else if !load_mission_by_name(c, map)? {
        return Err(MissionError::NoMap);
    }
    Ok(())
}

/// Whether the data holds a map of that name (`Maps\<name>.OTA`, or the key of a translation whose text is the name).
pub fn map_exists<C: AsContextMut<Data = Host>>(c: &mut C, name: &[u8]) -> bool {
    let h = host(c);
    let has = |h: &Host, n: &[u8]| matches!(load_file(h, &data_path(b"Maps", n, b"OTA")), Ok(Some(_)));
    has(h, name) || key_of_text(name).is_some_and(|k| has(h, &k))
}

/// The name of the first mission of a campaign (its localised `missionname`): the mission a menu session's `StartMatch` plays under game
/// type 1, whose record names the stored settings' map and not the mission (presentation-frontend.md, 4.B.9).
pub fn first_mission_name<C: AsContextMut<Data = Host>>(c: &mut C, campaign: &[u8]) -> Option<Vec<u8>> {
    let h = host(c);
    if let Some(f) = h.files.as_mut() {
        f.mount();
    }
    let path = named_path(h, b"camps", campaign, b"TDF");
    let Ok(Some(doc)) = load_doc(h, &path) else { return None };
    mission_record_name(&doc, 0, 256)
}

/// The `campaignside` of the `HEADER` of the campaign file `camps\<campaign>.TDF`, as written. Its callers have mounted the files.
pub fn campaign_side<C: AsContextMut<Data = Host>>(c: &mut C, campaign: &[u8]) -> Option<Vec<u8>> {
    let h = host(c);
    let path = named_path(h, b"camps", campaign, b"TDF");
    let Ok(Some(doc)) = load_doc(h, &path) else { return None };
    doc.root().section("HEADER")?.raw_value("campaignside").map(|v| v.to_vec())
}

/// Whether the campaign file `camps\<campaign>.TDF` holds a mission of that name (its localised `missionname`, ignoring case).
pub fn mission_exists<C: AsContextMut<Data = Host>>(c: &mut C, campaign: &[u8], name: &[u8]) -> bool {
    let h = host(c);
    let path = named_path(h, b"camps", campaign, b"TDF");
    let Ok(Some(doc)) = load_doc(h, &path) else { return false };
    (0..).map_while(|i| mission_record_name(&doc, i, 256)).any(|n| n.eq_ignore_ascii_case(name))
}

// ---------------------------------------------------------------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::engine_slots::call_engine_slot;
    use crate::play::host::{BLOCK_BASE, GAME_OFF};
    use std::path::PathBuf;
    use crate::wasm::{Engine, Store};

    struct Rig {
        store: Store<Host>,
        dir: PathBuf,
        _mem: Vec<u8>,
    }

    fn write(dir: &PathBuf, rel: &str, text: &[u8]) {
        let p = dir.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn rig(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("mission-test-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut mem = vec![0u8; 0x1800_0000];
        let mut host = Host::new(Mem::new(mem.as_mut_ptr(), mem.len()));
        host.game = BLOCK_BASE + GAME_OFF;
        host.sim = (host.game + L::Game::SIZE + 15) & !15;
        host.alloc_top = (host.sim + L::SimGlobals::SIZE + 15) & !15;
        host.files = Some(files::vfs::GameFiles::new(&dir));
        host.emit_log = Some(Vec::new());
        // the class word table
        for i in 0..48u32 {
            host.mem.w32(LOAD_BASE + 4 * i, 0x0050_0000 + 0x40 * (i + 1));
        }
        let store = Store::new(&Engine::default(), host);
        set_language(b"");
        set_translations(b"", Vec::new());
        let _ = take_messages();
        Rig { store, dir, _mem: mem }
    }

    const MAP: &[u8] = b"[GlobalHeader]
{
    missionname=Test Valley;
    missiondescription=A small valley.;
    memory=64;
    numplayers=2;
    Planet=Green;
    brief=ARM01;
    narration=ARM01;
    glamour=glam;
    UseOnlyUnits=ARM01;
    mapping=1;
    lineofsight=1;
    nomovie=1;
    minwindspeed=100;
    maxwindspeed=3000;
    gravity=112;
    tidalstrength=2.5;
    killmul=50;
    timemul=0.5;
    waterdamage=7;
    maxunits=300;
    [Schema 0]
    {
        Type=Network 1;
        HumanMetal=1000;
        HumanEnergy=1500;
        ComputerMetal=500;
        ComputerEnergy=700;
        SurfaceMetal=3;
        [specials]
        {
            [special0]
            {
                specialwhat=StartPos1;
                XPos=560;
                ZPos=240;
            }
            [special1]
            {
                specialwhat=StartPos2;
                XPos=3376;
                ZPos=1408;
            }
            [special2]
            {
                specialwhat=Lava;
            }
        }
        [features]
        {
            [feature0]
            {
                Featurename=Tree;
                XPos=10;
                ZPos=20;
            }
            [feature1]
            {
                Featurename=Rock;
                XPos=-1;
                ZPos=5;
            }
        }
    }
    [Schema 1]
    {
        Type=Network 2;
        [specials]
        {
            [s0] { specialwhat=StartPos; XPos=1; ZPos=2; }
            [s1] { specialwhat=startpos; XPos=3; ZPos=4; }
            [s2] { specialwhat=StartPos3; XPos=5; ZPos=6; }
        }
    }
}
";

    fn setup(r: &mut Rig, players: u16) {
        let h = host(&mut r.store);
        h.gw16(L::Game::numPlayers, players);
    }

    #[test]
    fn skirmish_map_load_leaves_the_record() {
        let mut r = rig("skirm");
        write(&r.dir, "maps/The Pass.ota", MAP);
        write(&r.dir, "maps/The Pass.tnt", &[0u8; 100]);
        write(&r.dir, "camps/briefs/ARM01.txt", b"Hello commander");
        write(&r.dir, "ai/default.txt", b"x");
        setup(&mut r, 2);
        assert!(map_exists(&mut r.store, b"the pass"));
        assert!(!map_exists(&mut r.store, b"nothere"));
        load_match_mission(&mut r.store, 2, None, b"The Pass", 1).unwrap();
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_ne!(rec, 0);
        let m = h.mem;
        assert_eq!(m.r32(rec + L::Mission::type_), 2);
        assert_eq!(m.field_str(rec + L::Mission::missionName, 256), b"The Pass");
        assert_eq!(m.field_str(rec + L::Mission::text_b14, 256), b"The Pass");
        assert_eq!(m.field_str(rec + L::Mission::names + 256, 256), b"Maps\\The Pass.TNT");
        assert_eq!(m.r32(rec + L::Mission::exists), 100);
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 2, 256), b"camps\\briefs\\ARM01.TXT");
        let b = h.blk(m.r32(rec + L::Mission::briefing));
        assert_eq!(m.cstr(b, 100).unwrap(), b"Hello commander");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 3, 256), b"camps\\briefs\\ARM01.WAV");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 4, 256), b"");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 5, 256), b"\\glam.PCX");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 6, 256), b"camps\\useonly\\ARM01.TDF");
        assert_eq!(m.field_str(rec + L::Mission::names + 256 * 7, 256), b"ai\\default.txt");
        assert_eq!(m.field_str(rec + L::Mission::description, 128), b"A small valley.");
        assert_eq!(m.field_str(rec + L::Mission::planet, 128), b"Green");
        assert_eq!(m.field_str(rec + L::Mission::memory, 128), b"64");
        assert_eq!(m.r32(rec + L::Mission::minWindSpeed), 100);
        assert_eq!(m.r32(rec + L::Mission::maxWindSpeed), 3000);
        assert_eq!(m.r32(rec + L::Mission::gravity), 112);
        assert_eq!(m.rf32(rec + L::Mission::tidalStrength), 2.5);
        assert_eq!(m.rf32(rec + L::Mission::killMul), 50.0);
        assert_eq!(m.rf32(rec + L::Mission::timeMul), 0.5);
        assert_eq!(m.r32(rec + L::Mission::waterDamage), 7);
        assert_eq!(m.r32(rec + L::Mission::surfaceMetal), 3);
        assert_eq!(m.rf32(rec + L::Mission::startMetal), 1000.0);
        assert_eq!(m.rf32(rec + L::Mission::startEnergy), 1500.0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal + 4), 500.0);
        assert_eq!(m.rf32(rec + L::Mission::startEnergy + 4), 700.0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal + 8), 0.0);
        assert_eq!(h.g32(L::Game::singleMapping), 1);
        assert_eq!(h.g32(L::Game::singleLOSType), 1);
        assert_eq!(h.g32(L::Game::skip), 1);
        assert_eq!(h.g16(L::Game::maxUnitsSetting), 0, "type 2 does not write maxunits");
        // rules: StartPos1 -> id 0, StartPos2 -> id 1, Lava zeroed
        assert_eq!(m.r32(rec + L::Mission::ruleCount), 3);
        let rules = h.blk(m.r32(rec + L::Mission::rules));
        assert_eq!((m.r32(rules + 4), m.r16(rules + 8), m.r16(rules + 10)), (0, 560, 240));
        assert_eq!((m.r32(rules + 12), m.r32(rules + 16), m.r16(rules + 20)), (1, 1, 3376));
        assert_eq!((m.r32(rules + 24), m.r32(rules + 28)), (0, 0));
        // features
        assert_eq!(m.r32(rec + L::Mission::featureCount), 2);
        let f = h.blk(m.r32(rec + L::Mission::features));
        assert_eq!(m.field_str(f, 128), b"Tree");
        assert_eq!((m.r32(f + 128), m.r32(f + 132)), (10, 20));
        assert_eq!(m.field_str(f + 136, 128), b"");
        assert_eq!(m.r32(f + 136 + 128), u32::MAX);
        // the meteors: no weapon -> DISABLE then PARAMS
        let log = h.emit_log.as_ref().unwrap();
        assert_eq!(log.len(), 2);
        assert_eq!(log[0].1, 65u32.to_le_bytes());
        assert_eq!(log[1].1.len(), 52);
        // conditions: the default pair
        let list = h.blk(h.g32(L::Game::list_391ed));
        assert_ne!(list, 0);
        assert_eq!(m.r32(list + L::MissionConditions::active), 1);
        assert_eq!(m.r32(list + L::MissionConditions::victoryCount), 1);
        assert_eq!(m.r32(list + L::MissionConditions::defeatCount), 1);
        let v = h.blk(m.r32(list));
        assert_eq!(m.r32(v), m.r32(LOAD_BASE + 4 * 34));
        let d = h.blk(m.r32(list + L::MissionConditions::defeat));
        assert_eq!((m.r32(d), m.r32(d + 12)), (m.r32(LOAD_BASE + 24), m.r32(LOAD_BASE + 28)));
        assert_eq!(start_position_count(&mut r.store), 2);
        assert!(take_messages().is_empty());
    }

    #[test]
    fn schema_weighing_picks_the_best_fit_for_the_players() {
        let doc = Document::parse(MAP).unwrap();
        // Schema 0 has 2 start positions, Schema 1 has 3
        let p = pick_schema(&doc, 2, 1, 3, true).unwrap().unwrap();
        assert_eq!(p.name, b"Schema 1");
        let p = pick_schema(&doc, 2, 1, 2, true).unwrap().unwrap();
        assert_eq!(p.name, b"Schema 0");
        // P = 0: the last one that has positions wins
        let p = pick_schema(&doc, 2, 1, 0, true).unwrap().unwrap();
        assert_eq!(p.name, b"Schema 1");
        // no name buffer: the first matching schema
        let p = pick_schema(&doc, 2, 1, 3, false).unwrap().unwrap();
        assert_eq!(p.name, b"Schema 0");
        assert!(pick_schema(&doc, 1, 1, 2, true).unwrap().is_none());
        assert!(pick_schema(&doc, 1, 7, 2, true).unwrap().is_none());
        assert!(pick_schema(&Document::parse(b"[X]\n{\n}\n").unwrap(), 2, 1, 2, true).is_err());
    }

    #[test]
    fn unnumbered_start_positions_count_and_numbered_ones_read_digits() {
        let mut r = rig("sp");
        write(&r.dir, "maps/M.ota", MAP);
        setup(&mut r, 3);
        // 3 players -> Schema 1: StartPos, startpos, StartPos3
        load_match_mission(&mut r.store, 2, None, b"M", 1).unwrap();
        let h = host(&mut r.store);
        let rec = mrec(h);
        let rules = h.blk(h.mem.r32(rec + L::Mission::rules));
        let ids: Vec<u32> = (0..3).map(|i| h.mem.r32(rules + 12 * i + 4)).collect();
        assert_eq!(ids, vec![0, 1, 2]);
        assert_eq!(h.mem.r32(rec + L::Mission::ruleCount), 3);
    }

    const CAMP: &[u8] = b"[MISSION0]
{
    missionname=First Blood;
    missionfile=arm01;
}
[MISSION1]
{
    missionname=Second;
    missionfile=arm02;
}
[MISSION2]
{
    missionname=Third;
}
";

    const MISSION: &[u8] = b"[GlobalHeader]
{
    maxunits=100;
    brief=NOPE;
    [Schema 0]
    {
        Type=Easy;
        HumanMetal=10;
        ComputerMetal=20;
        [units]
        {
            [unit0]
            {
                Unitname=ARMCK;
                Ident=;
                XPos=3808;
                YPos=245;
                ZPos=704;
                Angle=188;
                Player=1;
            }
            [unit1]
            {
                Unitname=CORCK;
                Ident=hero;
                InitialMission=M 10 20;
                Player=2;
                HealthPercentage=50;
                MissionCriticalUnit=1;
                AiIgnore=1;
                InitialGroup=17;
                Angle=-90;
            }
        }
    }
    [Schema 1]
    {
        Type=Medium;
        HumanMetal=11;
    }
    [Schema 2]
    {
        Type=Hard;
        HumanMetal=12;
        MeteorWeapon=METEOR;
        MeteorRadius=100;
        MeteorDensity=1.5;
        MeteorDuration=2;
        MeteorInterval=3;
    }
}
";

    #[test]
    fn campaign_mission_load_and_queries() {
        let mut r = rig("camp");
        write(&r.dir, "camps/Test Camp.tdf", CAMP);
        write(&r.dir, "maps/arm01.ota", MISSION);
        write(&r.dir, "maps/arm02.ota", MISSION);
        setup(&mut r, 2);
        assert!(mission_exists(&mut r.store, b"Test Camp", b"second"));
        assert!(!mission_exists(&mut r.store, b"Test Camp", b"nope"));
        assert_eq!(load_match_mission(&mut r.store, 1, Some(b"Nope"), b"x", 1), Err(MissionError::NoCampaign));
        assert_eq!(take_messages(), vec!["The requested campaign file, camps\\Nope.TDF, does not exist.".to_string()]);
        assert_eq!(load_match_mission(&mut r.store, 1, Some(b"Test Camp"), b"zzz", 1), Err(MissionError::NoMission));
        // Third has no missionfile
        assert_eq!(load_match_mission(&mut r.store, 1, Some(b"Test Camp"), b"Third", 1), Err(MissionError::NoMission));
        assert!(take_messages().contains(&"Old TED format no longer supported!".to_string()));
        // difficulty 2 picks Hard (first), which has the meteor shower
        load_match_mission(&mut r.store, 1, Some(b"Test Camp"), b"SECOND", 2).unwrap();
        let h = host(&mut r.store);
        let rec = mrec(h);
        let m = h.mem;
        assert_eq!(m.r32(rec + L::Mission::missionIndex), 1);
        assert_eq!(m.field_str(rec + L::Mission::missionName, 256), b"Second");
        assert_eq!(m.field_str(rec + L::Mission::campaign, 256), b"Test Camp");
        assert_eq!(m.field_str(rec + L::Mission::names, 256), b"camps\\Test Camp.TDF");
        assert_eq!(m.field_str(rec + L::Mission::names + 256, 256), b"Maps\\arm02.TNT");
        assert_eq!(m.r32(rec + L::Mission::exists), 0);
        assert_eq!(h.g16(L::Game::maxUnitsSetting), 100);
        assert_eq!(m.rf32(rec + L::Mission::startMetal), 12.0);
        let log = h.emit_log.as_ref().unwrap();
        let last = &log[log.len() - 2..];
        assert_eq!(last[0].1, 64u32.to_le_bytes());
        assert_eq!(last[1].1[0..4], 66u32.to_le_bytes());
        assert_eq!(&last[1].1[4..10], b"METEOR");
        assert_eq!(i32::from_le_bytes(last[1].1[36..40].try_into().unwrap()), 100);
        assert_eq!(f32::from_le_bytes(last[1].1[40..44].try_into().unwrap()), 1.5);
        // units of the Hard schema: none
        assert_eq!(m.r32(rec + L::Mission::unitCount), 0);
        // difficulty 0: Easy, with two units
        let h = host(&mut r.store);
        h.gw32(L::Game::difficulty, 0);
        assert!(select_mission(&mut r.store, 0).unwrap());
        let h = host(&mut r.store);
        let rec = mrec(h);
        let m = h.mem;
        assert_eq!(m.r32(rec + L::Mission::missionIndex), 0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal), 10.0);
        assert_eq!(m.rf32(rec + L::Mission::startMetal + 4), 20.0);
        assert_eq!(m.r32(rec + L::Mission::unitCount), 2);
        let u = h.blk(m.r32(rec + L::Mission::units));
        assert_eq!(m.cstr(h.blk(m.r32(u)), 99).unwrap(), b"ARMCK");
        assert_eq!(m.cstr(h.blk(m.r32(u + 4)), 99).unwrap(), b"");
        assert_eq!(m.r32(u + 8), 0, "no InitialMission key: null");
        assert_eq!(m.r32(u + 12), 3808 << 16);
        assert_eq!(m.r32(u + 16), 245 << 16);
        assert_eq!(m.r32(u + 20), 704 << 16);
        assert_eq!(m.r16(u + 24) as i16, 34224u16 as i16);
        assert_eq!(m.r16(u + 26), 100);
        assert_eq!(m.r8(u + 34), 1);
        assert_eq!(m.r8(u + 35), 0);
        let u1 = u + 36;
        assert_eq!(m.cstr(h.blk(m.r32(u1 + 8)), 99).unwrap(), b"M 10 20");
        assert_eq!(m.r8(u1 + 34), 2);
        assert_eq!(m.r16(u1 + 26), 50);
        assert_eq!(m.r8(u1 + 35), 0x10 | 0x20 | 1);
        assert_eq!(m.r16(u1 + 24) as i16, (-90i32 * 65536 / 360) as i16);
        // SetMissionUnitPosition through the slot
        let pos = h.scratch_put(&[1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0]).unwrap();
        let mut res = [];
        call_engine_slot(&mut r.store, Module::Mission, "SetMissionUnitPosition", &[Val::I32(1), Val::I32(pos as i32)], &mut res);
        call_engine_slot(&mut r.store, Module::Mission, "SetMissionUnitPosition", &[Val::I32(5), Val::I32(pos as i32)], &mut res);
        let h = host(&mut r.store);
        assert_eq!((h.mem.r32(u1 + 12), h.mem.r32(u1 + 16), h.mem.r32(u1 + 20)), (1, 2, 3));
        assert_eq!(h.mem.r32(u + 12), 3808 << 16);
    }

    fn call(r: &mut Rig, name: &str, a: &[Val]) -> i32 {
        let mut res = [Val::I32(0)];
        call_engine_slot(&mut r.store, Module::Mission, name, a, &mut res).unwrap().unwrap();
        match res[0] {
            Val::I32(v) => v,
            _ => 0,
        }
    }

    #[test]
    fn campaign_queries() {
        let mut r = rig("cq");
        write(&r.dir, "camps/C.tdf", CAMP);
        write(&r.dir, "maps/arm01.ota", MISSION);
        write(&r.dir, "maps/arm02.ota", MISSION);
        call(&mut r, "SetMissionType", &[Val::I32(1)]);
        assert_eq!(call(&mut r, "GetCampaignName", &[]), 0);
        assert_eq!(call(&mut r, "CountMissions", &[]), 0);
        let s = host(&mut r.store).scratch_put(b"C\0").unwrap();
        call(&mut r, "LoadCampaign", &[Val::I32(s as i32)]);
        let h = host(&mut r.store);
        let rec = mrec(h);
        let p = call(&mut r, "GetCampaignName", &[]) as u32;
        assert_eq!(p, rec + L::Mission::campaign);
        assert_eq!(call(&mut r, "CountMissions", &[]), 3);
        assert_eq!(call(&mut r, "MissionExists", &[Val::I32(2)]), 1);
        assert_eq!(call(&mut r, "MissionExists", &[Val::I32(3)]), 0);
        assert_eq!(call(&mut r, "MissionExists", &[Val::I32(-1)]), 1);
        // GetCampaignMissionName
        let h = host(&mut r.store);
        let out = h.scratch_zero(64).unwrap();
        h.mem.fill(out, 64, 0x7f);
        assert_eq!(call(&mut r, "GetCampaignMissionName", &[Val::I32(1), Val::I32(out as i32), Val::I32(7)]), 1);
        let h = host(&mut r.store);
        assert_eq!(h.mem.read(out, 8), b"Second\0\x7f");
        assert_eq!(call(&mut r, "GetCampaignMissionName", &[Val::I32(9), Val::I32(out as i32), Val::I32(7)]), 0);
        assert_eq!(call(&mut r, "GetCampaignMissionName", &[Val::I32(1), Val::I32(out as i32), Val::I32(0)]), 0);
        // the campaign loaded mission 0 on its own
        let h = host(&mut r.store);
        assert_eq!(h.mem.field_str(rec + L::Mission::missionName, 256), b"First Blood");
        // AdvanceMission: 0 -> 1 -> 2 (the load of the third fails, the result is still 1) -> no more
        assert_eq!(call(&mut r, "AdvanceMission", &[]), 1);
        assert_eq!(host(&mut r.store).mem.r32(rec + L::Mission::missionIndex), 1);
        assert_eq!(call(&mut r, "AdvanceMission", &[]), 1);
        assert_eq!(call(&mut r, "AdvanceMission", &[]), 0);
        assert_eq!(call(&mut r, "SelectMission", &[Val::I32(0)]), 1);
        assert_eq!(call(&mut r, "SelectMission", &[Val::I32(2)]), 0);
        // an empty name empties the campaign
        let s = host(&mut r.store).scratch_put(b"\0").unwrap();
        call(&mut r, "LoadCampaign", &[Val::I32(s as i32)]);
        assert_eq!(call(&mut r, "GetCampaignName", &[]), 0);
        assert_eq!(call(&mut r, "CountMissions", &[]), 0);
        // the type switch frees the record and makes a new one
        call(&mut r, "SetMissionType", &[Val::I32(1)]);
        assert_eq!(mrec(host(&mut r.store)), rec);
        call(&mut r, "SetMissionType", &[Val::I32(2)]);
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(mrec(h) + L::Mission::type_), 2);
        assert_eq!(h.g32(L::Game::list_391ed), 0);
        call(&mut r, "FreeOtaEnumCacheAndMission", &[]);
        assert_eq!(host(&mut r.store).g32(L::Game::net), 0);
    }

    #[test]
    fn size_tier_checksum_and_translation() {
        let mut r = rig("ck");
        // a TNT header: 0x2000, w=2, h=1, plot at 64, 1 feature at 72
        let mut tnt = vec![0u8; 64];
        tnt[0..4].copy_from_slice(&0x2000u32.to_le_bytes());
        tnt[4..8].copy_from_slice(&2u32.to_le_bytes());
        tnt[8..12].copy_from_slice(&1u32.to_le_bytes());
        tnt[16..20].copy_from_slice(&64u32.to_le_bytes());
        tnt[28..32].copy_from_slice(&1u32.to_le_bytes());
        tnt[32..36].copy_from_slice(&72u32.to_le_bytes());
        tnt.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        tnt.extend((0..132).map(|i| i as u8));
        write(&r.dir, "maps/m.tnt", &tnt);
        write(&r.dir, "maps/m.ota", MAP);
        write(&r.dir, "maps/Hauptstadt.ota", MAP);
        setup(&mut r, 2);
        set_language(b"german");
        set_translations(b"german_", vec![(b"Capital".to_vec(), b"Hauptstadt".to_vec()), (b"m".to_vec(), b"Emm".to_vec())]);
        let a = host(&mut r.store).scratch_put(b"m\0").unwrap();
        call(&mut r, "SetMissionType", &[Val::I32(3)]);
        assert_eq!(call(&mut r, "LoadMissionByName", &[Val::I32(a as i32)]), 1);
        let h = host(&mut r.store);
        let rec = mrec(h);
        // a language directory of the files: none exists, so the plain path
        assert_eq!(h.mem.field_str(rec + L::Mission::names + 256, 256), b"Maps\\m.TNT");
        assert_eq!(h.mem.r32(rec + L::Mission::exists), tnt.len() as u32);
        // text_b14: the translation of "m" (lower case)
        assert_eq!(h.mem.field_str(rec + L::Mission::text_b14, 256), b"Emm");
        let k = checksum_k(&tnt[..64]) ^ checksum_k(&tnt[64..72]) ^ checksum_k(&tnt[72..204]);
        assert_eq!(call(&mut r, "ComputeMapChecksum", &[]) as u32, k);
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(rec + L::Mission::tntChecksum), k);
        // a map found through its translation: key "Capital" has the text "Hauptstadt"
        let a = h.scratch_put(b"HAUPTSTADT\0").unwrap();
        assert_eq!(call(&mut r, "LoadMissionByName", &[Val::I32(a as i32)]), 1);
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(rec + L::Mission::tntChecksum), 0);
        // size tiers
        for (len, tier) in [(0u32, 16), (0x3e6665, 16), (0x3e6666, 24), (0x600000, 32), (0x800000, 48), (0xa00000, 64), (0xc00000, 128)] {
            host(&mut r.store).mem.w32(rec + L::Mission::exists, len);
            assert_eq!(call(&mut r, "GetTerrainSizeTier", &[]), tier);
        }
        // unloadable map: the translation key's file does not exist
        let a = host(&mut r.store).scratch_put(b"Emm\0").unwrap();
        assert_eq!(call(&mut r, "LoadMissionByName", &[Val::I32(a as i32)]), 1, "Maps\\m.OTA is the translation key of 'Emm'");
        let a = host(&mut r.store).scratch_put(b"Nope\0").unwrap();
        assert_eq!(call(&mut r, "LoadMissionByName", &[Val::I32(a as i32)]), 0);
        let h = host(&mut r.store);
        assert_eq!(h.mem.field_str(rec + L::Mission::missionName, 256), b"Nope");
        assert_eq!(h.mem.field_str(rec + L::Mission::text_b14, 256), b"Nope");
        set_language(b"");
        set_translations(b"", Vec::new());
    }

    #[test]
    fn conditions_slots() {
        let mut r = rig("cond");
        let mut res = [Val::I32(0)];
        call_engine_slot(&mut r.store, Module::Players, "NewConditions", &[], &mut res).unwrap().unwrap();
        let Val::I32(list) = res[0] else { panic!() };
        let list = list as u32;
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(list + L::MissionConditions::active), 1);
        assert_eq!(h.mem.r32(list + L::MissionConditions::victoryCount), 0);
        call_engine_slot(&mut r.store, Module::Players, "RegisterConditions", &[Val::I32(list as i32), Val::I32(0)], &mut []).unwrap().unwrap();
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(list + L::MissionConditions::victoryCount), 1);
        let live = h.alloc_live.len();
        // registering twice adds nothing
        call_engine_slot(&mut r.store, Module::Players, "RegisterConditions", &[Val::I32(list as i32), Val::I32(0)], &mut []).unwrap().unwrap();
        assert_eq!(host(&mut r.store).alloc_live.len(), live);
        call_engine_slot(&mut r.store, Module::Players, "FreeConditions", &[Val::I32(list as i32)], &mut []).unwrap().unwrap();
        let h = host(&mut r.store);
        assert_eq!(h.mem.r32(list + L::MissionConditions::victoryCount), 0);
        assert_eq!(h.alloc_live.len(), live - 2);
        call_engine_slot(&mut r.store, Module::Players, "DeleteConditions", &[Val::I32(list as i32)], &mut []).unwrap().unwrap();
        assert_eq!(host(&mut r.store).alloc_live.len(), live - 3);
        call_engine_slot(&mut r.store, Module::Players, "DeleteConditions", &[Val::I32(0)], &mut []).unwrap().unwrap();
    }

    #[test]
    fn missing_map_is_reported() {
        let mut r = rig("nomap");
        write(&r.dir, "maps/bad.ota", b"[Other]\n{\n}\n");
        setup(&mut r, 2);
        assert_eq!(load_match_mission(&mut r.store, 3, None, b"nope", 1), Err(MissionError::NoMap));
        assert_eq!(load_match_mission(&mut r.store, 2, None, b"bad", 1), Err(MissionError::NoMap));
        assert!(take_messages().contains(&"No GlobalHeader block in mission file!".to_string()));
        // Q8: the record keeps the figures at -1
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_eq!(h.mem.r32(rec + L::Mission::gravity), u32::MAX);
        assert_eq!(h.mem.rf32(rec + L::Mission::tidalStrength), -1.0);
    }

    #[test]
    fn map_list_and_select_schema_slot() {
        let mut r = rig("list");
        write(&r.dir, "maps/b map.ota", MAP);
        write(&r.dir, "maps/A Map.ota", MAP);
        write(&r.dir, "maps/plain.ota", b"[GlobalHeader]\n{\n[Schema 0]\n{\ntype=Easy;\n}\n}\n");
        setup(&mut r, 2);
        call(&mut r, "SetMissionType", &[Val::I32(2)]);
        call(&mut r, "RefreshMapList", &[Val::I32(0)]);
        let h = host(&mut r.store);
        let rec = mrec(h);
        assert_eq!(h.mem.r32(rec + L::Mission::mapCount), 2);
        let ml = h.mem.r32(rec + L::Mission::mapList);
        assert_eq!(h.mem.cstr(ml, 99).unwrap(), b"A Map");
        assert_eq!(h.mem.field_str(rec + L::Mission::missionName, 256), b"A Map");
        // SelectSchema through a TdfFile handle
        let doc = Document::parse(MAP).unwrap();
        h.tdf.push(super::super::host::TdfEntry { doc, records: vec![Vec::new()] });
        let fi = (h.tdf.len() - 1) as u32;
        let file = h.scratch_zero(12).unwrap();
        h.mem.w32(file, (fi << 16) | 1);
        h.gw16(L::Game::numPlayers, 3);
        let buf = h.scratch_zero(32).unwrap();
        assert_eq!(call(&mut r, "SelectSchema", &[Val::I32(2), Val::I32(file as i32), Val::I32(buf as i32)]), 1);
        let h = host(&mut r.store);
        assert_eq!(h.mem.cstr(buf, 31).unwrap(), b"Schema 1");
        assert_ne!(h.mem.r32(file + 4), 0);
        // type 2 with the skirmish options: slot 2 is the highest non-open one -> P = 3
        h.gw16(L::Game::numPlayers, 2);
        let opts = sim_alloc(c, 320).unwrap();
        h.mem.w32(opts + 64, 2);
        h.gw32(L::Game::options, h.off(opts));
        assert_eq!(match_players(h, 2), 3);
    }
}
