//! The engine's slots of `ai` (`LoadProfiles`, `ResetAIPlayers`, `ParseDownloadableAiWeightScripts`,
//! `ReparseAiWeightScriptsIfLimitNotSticky`), the engine's side of the AI command parser (the lines of the AI profile
//! files and of a unit type's `aiWeight` text, and the console's `plan`, `weight` and `limit`), and `units`'
//! engine slot `UnitTypeSetAddTypeOrCategory`.
//!
//! Public API (besides the registered slots):
//! * `parse_ai_command_line(c, line, harness) -> Result<(), crate::wasm::Error>`: one command line of class `ai`; does nothing
//!   unless `harness` is true (only the harness enables the class); publishes AI_PLAN / AI_WEIGHT / AI_LIMIT from the engine's outbox.
//! * `unit_type_set_for_word(c, text) -> Result<([u32; 16], i32), crate::wasm::Error>`: the set of unit types a word names
//!   (bit n % 32 of word n / 32) and the lookup's `out` (1 for a unit type's name, 0 for a category or no name).
//! * `run_profile_text(c, text)`: a text as profile lines (split at `\n`, `#` comments).
//! * `load_profiles_named(c, name)`: `LoadProfiles` with the name slot 7 already read (None for empty).
//! * `reset_unit_tables(c, slot)`: the unit-table reset of one player's `PlayerAI`.
use super::engine_slots::engine_slots;
use super::host::Host;
use super::layout_gen as L;
use super::machine::*;
use super::routes::{kind, Module};
use crate::wasm::{AsContextMut, Val};

engine_slots! {
    (Ai, "LoadProfiles", load_profiles),
    (Ai, "ResetAIPlayers", reset_ai_players),
    (Ai, "ParseDownloadableAiWeightScripts", parse_downloadable),
    (Ai, "ReparseAiWeightScriptsIfLimitNotSticky", reparse_if_not_sticky),
    (Units, "UnitTypeSetAddTypeOrCategory", unit_type_set_add),
}

/// Words of a profile line kept, and the longest token.
const MAX_TOKENS: usize = 20;
const MAX_TOKEN: usize = 126;

/// The names of the categories of the unit types and the sets of types that name them, built lazily from the unit files.
#[derive(Default)]
pub struct Cats {
    table: Option<Vec<(Vec<u8>, [u32; 16])>>,
}

// ---------------------------------------------------------------------------------------------------------------------
// the text

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// The tokens of one line: `#` ends the line, white space separates, at most 20 tokens, each cut at 126 bytes.
pub fn tokenize(line: &[u8]) -> Vec<Vec<u8>> {
    let line = match line.iter().position(|b| *b == b'#') {
        Some(p) => &line[..p],
        None => line,
    };
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut cur: Vec<u8> = Vec::new();
    let mut in_tok = false;
    for &b in line {
        if b == 0 {
            break;
        }
        if is_space(b) {
            if in_tok {
                out.push(std::mem::take(&mut cur));
                in_tok = false;
                if out.len() >= MAX_TOKENS {
                    return out;
                }
            }
        } else {
            in_tok = true;
            if cur.len() < MAX_TOKEN {
                cur.push(b);
            }
        }
    }
    if in_tok && out.len() < MAX_TOKENS {
        out.push(cur);
    }
    out
}

/// C `atoi`: leading white space, a sign, digits; the value wraps at 32 bits.
pub fn atoi(t: &[u8]) -> i32 {
    let mut i = 0;
    while i < t.len() && is_space(t[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < t.len() && (t[i] == b'-' || t[i] == b'+') {
        neg = t[i] == b'-';
        i += 1;
    }
    let mut v: i32 = 0;
    while i < t.len() && t[i].is_ascii_digit() {
        v = v.wrapping_mul(10).wrapping_add((t[i] - b'0') as i32);
        i += 1;
    }
    if neg {
        v.wrapping_neg()
    } else {
        v
    }
}

/// C `atof` for the decimal forms: leading white space, a sign, digits with an optional fraction and exponent; 0 when there is no number.
pub fn atof(t: &[u8]) -> f64 {
    let mut i = 0;
    while i < t.len() && is_space(t[i]) {
        i += 1;
    }
    let start = i;
    if i < t.len() && (t[i] == b'-' || t[i] == b'+') {
        i += 1;
    }
    let ds = i;
    while i < t.len() && t[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - ds;
    if i < t.len() && t[i] == b'.' {
        let fs = i + 1;
        let mut j = fs;
        while j < t.len() && t[j].is_ascii_digit() {
            j += 1;
        }
        digits += j - fs;
        if digits > 0 {
            i = j;
        }
    }
    if digits == 0 {
        return 0.0;
    }
    if i < t.len() && (t[i] == b'e' || t[i] == b'E') {
        let mut j = i + 1;
        if j < t.len() && (t[j] == b'-' || t[j] == b'+') {
            j += 1;
        }
        let es = j;
        while j < t.len() && t[j].is_ascii_digit() {
            j += 1;
        }
        if j > es {
            i = j;
        }
    }
    let s = String::from_utf8_lossy(&t[start..i]).to_string();
    s.parse::<f64>().unwrap_or(0.0)
}

fn lower(b: u8) -> u8 {
    b.to_ascii_lowercase()
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| lower(*x) == lower(*y))
}

fn cmp_ci(a: &[u8], b: &[u8]) -> std::cmp::Ordering {
    let la: Vec<u8> = a.iter().map(|x| lower(*x)).collect();
    let lb: Vec<u8> = b.iter().map(|x| lower(*x)).collect();
    la.cmp(&lb)
}

// ---------------------------------------------------------------------------------------------------------------------
// the unit types

fn defs_addr(h: &Host) -> u32 {
    h.blk(h.g32(L::Game::defs))
}
fn def_count(h: &Host) -> i32 {
    h.g32(L::Game::unitDefCount) as i32
}
fn def_name(h: &Host, defs: u32, i: i32) -> Vec<u8> {
    h.mem.field_str(defs + L::UnitDef::SIZE * i as u32 + L::UnitDef::unitname, L::UnitDef::unitname_SZ as usize)
}

/// `FindUnitTypeId`'s bisection over the types 1 to `unitDefCount` - 1 by `unitname`, `_strcmpi`.
fn find_type(h: &Host, text: &[u8]) -> Option<u32> {
    let defs = defs_addr(h);
    let count = def_count(h);
    if defs == 0 || count < 2 {
        return None;
    }
    let mut lo: i32 = 1;
    let mut n: i32 = count - 1;
    while n > 0 {
        let half = n / 2;
        if cmp_ci(&def_name(h, defs, lo + half), text) == std::cmp::Ordering::Less {
            lo += half + 1;
            n -= half + 1;
        } else {
            n = half;
        }
    }
    if lo < count && cmp_ci(text, &def_name(h, defs, lo)) == std::cmp::Ordering::Equal {
        Some(lo as u32)
    } else {
        None
    }
}

fn set_bit(set: &mut [u32; 16], id: u32) {
    if id < 512 {
        set[(id >> 5) as usize] |= 1 << (id & 31);
    }
}

/// The words of a `Category` text, with 3.1c's extra words (units.md "The categories").
fn category_words(text: &[u8]) -> Vec<Vec<u8>> {
    let text = &text[..text.len().min(99)];
    let mut starts: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < text.len() {
        while i < text.len() && is_space(text[i]) {
            i += 1;
        }
        if i >= text.len() {
            break;
        }
        let s = i;
        while i < text.len() && !is_space(text[i]) {
            i += 1;
        }
        starts.push((s, i));
    }
    let mut words: Vec<Vec<u8>> = starts.iter().map(|(s, e)| text[*s..*e].to_vec()).collect();
    if starts.len() >= 2 {
        let k = starts[starts.len() - 1].0 - starts[starts.len() - 2].0;
        let mut p = starts[starts.len() - 1].0 + k;
        while k > 0 && p < text.len() {
            words.push(text[p..].to_vec());
            p += k;
        }
    }
    words
}

fn build_cats<C: AsContextMut<Data = Host>>(c: &mut C) -> Vec<(Vec<u8>, [u32; 16])> {
    let h = host(c);
    let defs = defs_addr(h);
    let count = def_count(h);
    let mut table: Vec<(Vec<u8>, [u32; 16])> = Vec::new();
    if defs == 0 || h.files.is_none() {
        return table;
    }
    for i in 1..count.max(0) {
        let name = def_name(h, defs, i);
        if name.is_empty() {
            continue;
        }
        let mut path = b"units\\".to_vec();
        path.extend_from_slice(&name);
        path.extend_from_slice(b".FBI");
        let data = match h.files.as_ref().map(|f| f.load(&path)) {
            Some(files::vfs::LoadOutcome::Data(d)) => d,
            _ => continue,
        };
        let doc = match files::tdf::Document::parse(&data) {
            Ok(d) => d,
            Err(_) => continue,
        };
        let text: Vec<u8> = match doc.root().section(b"UNITINFO") {
            Some(s) => s.string_value(b"category", b"").0.to_vec(),
            None => Vec::new(),
        };
        let mut words = category_words(&text);
        words.push(b"ALL".to_vec());
        for w in words {
            let up: Vec<u8> = w.iter().map(|b| b.to_ascii_uppercase()).collect();
            let idx = match table.iter().position(|(n, _)| *n == up) {
                Some(x) => x,
                None => {
                    table.push((up, [0; 16]));
                    table.len() - 1
                }
            };
            set_bit(&mut table[idx].1, i as u32);
        }
    }
    table
}

/// The set of unit types a word names and the lookup's `out`: a unit type's name (any case) gives that one type and 1;
/// else a category name (any case) gives its types and 0; else the empty set and 0.
pub fn unit_type_set_for_word<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8]) -> Result<([u32; 16], i32), crate::wasm::Error> {
    let mut cats = Cats::default();
    set_for_word(c, text, &mut cats)
}

fn set_for_word<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8], cats: &mut Cats) -> Result<([u32; 16], i32), crate::wasm::Error> {
    let mut set = [0u32; 16];
    if let Some(id) = find_type(host(c), text) {
        set_bit(&mut set, id);
        return Ok((set, 1));
    }
    if cats.table.is_none() {
        cats.table = Some(build_cats(c));
    }
    if let Some(t) = &cats.table {
        if let Some((_, s)) = t.iter().find(|(n, _)| eq_ci(n, text)) {
            return Ok((*s, 0));
        }
    }
    Ok((set, 0))
}

/// `UnitTypeSetAddTypeOrCategory(UnitTypeSet* self, const char* text, int* out)`: the types of the word are added (OR) to the set.
fn unit_type_set_add<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let (selfp, text, out) = (au32(a, 0), au32(a, 1), au32(a, 2));
    let t = host(c).mem.cstr(text, 4096).unwrap_or_default();
    let (set, o) = unit_type_set_for_word(c, &t)?;
    let m = host(c).mem;
    for (i, w) in set.iter().enumerate() {
        let at = selfp + 4 * i as u32;
        m.w32(at, m.r32(at) | *w);
    }
    if out != 0 {
        m.w32(out, o as u32);
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// the commands

fn pub_plan<C: AsContextMut<Data = Host>>(c: &mut C, bits: u32) -> Result<(), crate::wasm::Error> {
    let mut b = Vec::with_capacity(12);
    b.extend_from_slice(&kind::AI_PLAN.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&bits.to_le_bytes());
    publish(c, Module::Engine, &b)
}

fn pub_set<C: AsContextMut<Data = Host>>(c: &mut C, k: u32, word: u32, fix: i32, set: &[u32; 16]) -> Result<(), crate::wasm::Error> {
    let mut b = Vec::with_capacity(80);
    b.extend_from_slice(&k.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&word.to_le_bytes());
    b.extend_from_slice(&(fix as u32).to_le_bytes());
    for w in set {
        b.extend_from_slice(&w.to_le_bytes());
    }
    publish(c, Module::Engine, &b)
}

/// One line as a command: `plan`, `weight` or `limit` (any case); another first word does nothing.
fn run_line<C: AsContextMut<Data = Host>>(c: &mut C, line: &[u8], cats: &mut Cats) -> Result<(), crate::wasm::Error> {
    let tok = tokenize(line);
    let first = match tok.first() {
        Some(t) => t,
        None => return Ok(()),
    };
    let empty: Vec<u8> = Vec::new();
    let arg = |i: usize| -> &Vec<u8> { tok.get(i).unwrap_or(&empty) };
    if eq_ci(first, b"plan") {
        let mut bits = 0u32;
        for (i, t) in tok.iter().enumerate().skip(1) {
            if i == 1 && eq_ci(t, b"any") {
                bits |= 8;
            } else if eq_ci(t, b"easy") {
                bits |= 1;
            } else if eq_ci(t, b"medium") {
                bits |= 2;
            } else if eq_ci(t, b"hard") {
                bits |= 4;
            }
        }
        pub_plan(c, bits)
    } else if eq_ci(first, b"weight") {
        let (set, fix) = set_for_word(c, arg(1), cats)?;
        let scale = atof(arg(2)) as f32;
        pub_set(c, kind::AI_WEIGHT, scale.to_bits(), fix, &set)
    } else if eq_ci(first, b"limit") {
        let (set, fix) = set_for_word(c, arg(1), cats)?;
        let limit = atoi(arg(2));
        pub_set(c, kind::AI_LIMIT, limit as u32, fix, &set)
    } else {
        Ok(())
    }
}

/// Runs one command line of class `ai` as the console does. Only the harness enables the class, so with `harness` false nothing happens.
pub fn parse_ai_command_line<C: AsContextMut<Data = Host>>(c: &mut C, line: &[u8], harness: bool) -> Result<(), crate::wasm::Error> {
    if !harness {
        return Ok(());
    }
    let mut cats = Cats::default();
    run_line(c, line, &mut cats)
}

fn run_text<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8], cats: &mut Cats) -> Result<(), crate::wasm::Error> {
    for line in text.split(|b| *b == b'\n') {
        run_line(c, line, cats)?;
    }
    Ok(())
}

/// Runs a text as profile lines (split at each `\n`; the last segment is a line too).
pub fn run_profile_text<C: AsContextMut<Data = Host>>(c: &mut C, text: &[u8]) -> Result<(), crate::wasm::Error> {
    let mut cats = Cats::default();
    run_text(c, text, &mut cats)
}

// ---------------------------------------------------------------------------------------------------------------------
// the players

fn player_addr(h: &Host, slot: u32) -> u32 {
    h.game + L::Game::players + L::Player::SIZE * slot
}

/// An active player of type 2 (a computer player), slots 0 to 9.
fn is_computer(h: &Host, slot: u32) -> bool {
    let p = player_addr(h, slot);
    h.mem.r32(p + L::Player::active) != 0 && h.mem.r8(p + L::Player::type_) == 2
}

fn player_ai(h: &Host, slot: u32) -> u32 {
    if slot > 9 {
        return 0;
    }
    h.blk(h.mem.r32(h.sim + L::SimGlobals::g_playerAI + 4 * slot))
}

/// Begin address (linear) and element count of a `PlayerAI` vector (a pad byte, then begin, end, capacity as block offsets).
fn vec_of(h: &Host, pai: u32, field: u32, esize: u32) -> (u32, u32) {
    let begin = h.mem.r32(pai + field + 1);
    let end = h.mem.r32(pai + field + 5);
    if begin == 0 || end < begin {
        return (0, 0);
    }
    (h.blk(begin), (end - begin) / esize)
}

/// The unit-table reset of one player slot's `PlayerAI` (nothing when it has none).
pub fn reset_unit_tables<C: AsContextMut<Data = Host>>(c: &mut C, slot: u32) {
    let h = host(c);
    let pai = player_ai(h, slot);
    if pai == 0 {
        return;
    }
    let defs = defs_addr(h);
    let n = def_count(h).max(0) as u32;
    let (w, wn) = vec_of(h, pai, L::PlayerAI::weights, 1);
    let (cn, cnn) = vec_of(h, pai, L::PlayerAI::counts, 2);
    let (ad, adn) = vec_of(h, pai, L::PlayerAI::vec_ad, 1);
    let (bd, bdn) = vec_of(h, pai, L::PlayerAI::vec_bd, 4);
    let (va, van) = vec_of(h, pai, L::PlayerAI::values, 4);
    let (lk, lkn) = vec_of(h, pai, L::PlayerAI::locked, 4);
    let m = h.mem;
    for i in 0..n {
        let d = defs + L::UnitDef::SIZE * i;
        if i < wn {
            let mut v = 0u8;
            if defs != 0 && m.r8(d + L::UnitDef::mobile) == 0 {
                v += 40;
            }
            if defs != 0 && m.r32(d + L::UnitDef::ids) != 0 {
                v += 20;
            }
            m.w8(w + i, v);
        }
        if i < cnn {
            m.w16(cn + 2 * i, 0);
        }
        if i < adn {
            m.w8(ad + i, 100);
        }
        if i < bdn {
            m.w32(bd + 4 * i, 0);
        }
        if i < van {
            m.w32(va + 4 * i, 0xffff_ffff);
        }
        if i < lkn {
            m.w32(lk + 4 * i, 0);
        }
    }
}

fn reset_ai_players<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    for slot in 0..10 {
        if is_computer(host(c), slot) {
            reset_unit_tables(c, slot);
        }
    }
    load_profiles(c, a, r)
}

/// `LoadProfiles` with the mission's name slot 7 given (None when it is empty): the file, then the weight scripts of the computer players.
pub fn load_profiles_named<C: AsContextMut<Data = Host>>(c: &mut C, name: Option<Vec<u8>>) -> Result<(), crate::wasm::Error> {
    let mut cats = Cats::default();
    let mut text: Option<Vec<u8>> = None;
    for n in [name, Some(b"ai\\default.txt".to_vec())].into_iter().flatten() {
        if n.is_empty() {
            continue;
        }
        if let Some(files::vfs::LoadOutcome::Data(d)) = host(c).files.as_ref().map(|f| f.load(&n)) {
            text = Some(d);
            break;
        }
    }
    if let Some(t) = text {
        run_text(c, &t, &mut cats)?;
    }
    for slot in 0..10 {
        if is_computer(host(c), slot) {
            scripts(c, slot, L::PlayerAI::vec_bd, &mut cats)?;
            scripts(c, slot, L::PlayerAI::locked, &mut cats)?;
        }
    }
    Ok(())
}

fn load_profiles<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let mut name = None;
    if h.mods.get(Module::Mission as usize).is_some_and(|m| m.funcs.contains_key("GetNameSlot")) {
        let p = call_i(c, Module::Mission, "GetNameSlot", &[7])? as u32;
        if p != 0 {
            name = host(c).mem.cstr(p, 259);
        }
    }
    load_profiles_named(c, name)
}

/// The `aiWeight` text of each downloadable type whose entry of the player's `vec` is not 1, run as profile lines.
fn scripts<C: AsContextMut<Data = Host>>(c: &mut C, slot: u32, vecf: u32, cats: &mut Cats) -> Result<(), crate::wasm::Error> {
    {
        let h = host(c);
        h.mem.w32(h.sim + L::SimGlobals::g_aiCommandsEnabled, 1);
    }
    let count = def_count(host(c));
    for t in 1..count.max(0) {
        let text = {
            let h = host(c);
            let defs = defs_addr(h);
            if defs == 0 {
                return Ok(());
            }
            let d = defs + L::UnitDef::SIZE * t as u32;
            if h.mem.r32(d + L::UnitDef::flags1) & 0x20 == 0 {
                continue;
            }
            let pai = player_ai(h, slot);
            let (v, n) = if pai != 0 { vec_of(h, pai, vecf, 4) } else { (0, 0) };
            let entry = if (t as u32) < n { h.mem.r32(v + 4 * t as u32) } else { 0 };
            if entry == 1 {
                continue;
            }
            h.mem.field_str(d + L::UnitDef::aiWeight, L::UnitDef::aiWeight_SZ as usize)
        };
        if !text.is_empty() {
            run_text(c, &text, cats)?;
        }
    }
    Ok(())
}

fn parse_downloadable<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let mut cats = Cats::default();
    scripts(c, au32(a, 0), L::PlayerAI::vec_bd, &mut cats)
}

fn reparse_if_not_sticky<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let mut cats = Cats::default();
    scripts(c, au32(a, 0), L::PlayerAI::locked, &mut cats)
}

// ---------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::host::{BLOCK_BASE, ModInfo};
    use crate::play::mem::Mem;
    use std::collections::HashMap;
    use crate::wasm::{Engine, Store};

    fn mod_info(m: Module) -> ModInfo {
        ModInfo {
            name: m.name().to_string(),
            module: m,
            data_base: 0,
            table_base: 0,
            exports: vec![],
            data_words: vec![],
            instance: None,
            funcs: HashMap::new(),
            region: 0,
            publishes: HashMap::new(),
            fuel_set: None,
            on_stack: 0,
            handles: 0,
        }
    }

    struct Fx {
        store: Store<Host>,
        _mem: Vec<u8>,
        dir: std::path::PathBuf,
    }

    const NAMES: [&str; 5] = ["", "ARMCOM", "ARMSOLAR", "CORLLT", "CORKBOT"];

    fn fixture(tag: &str, files_in: &[(&str, &str)]) -> Fx {
        let mut mem = vec![0u8; 0x0100_0000];
        let mut h = Host::new(Mem::new(mem.as_mut_ptr(), mem.len()));
        h.mods = [
            Module::Engine, Module::Economy, Module::Units, Module::Orders, Module::Players, Module::Features, Module::Weapons,
            Module::Map, Module::WindMeteors, Module::Targeting, Module::Ai, Module::LosRadar, Module::Pathfinding, Module::Scripts,
            Module::Movement, Module::Mission, Module::Presentation,
        ]
        .iter()
        .map(|m| mod_info(*m))
        .collect();
        h.game = BLOCK_BASE + 0x1000;
        h.sim = (h.game + L::Game::SIZE + 15) & !15;
        h.alloc_top = (h.sim + L::SimGlobals::SIZE + 15) & !15;
        h.emit_log = Some(Vec::new());
        let dir = std::env::temp_dir().join(format!("eslots_ai_{}_{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&dir);
        for (n, t) in files_in {
            let p = dir.join(n);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, t).unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        let mut gf = files::vfs::GameFiles::new(&dir);
        gf.mount();
        h.files = Some(gf);
        // defs
        let defs = sim_alloc(c, L::UnitDef::SIZE * NAMES.len() as u32).unwrap();
        h.gw32(L::Game::defs, h.off(defs));
        h.gw32(L::Game::unitDefCount, NAMES.len() as u32);
        for (i, n) in NAMES.iter().enumerate() {
            let d = defs + L::UnitDef::SIZE * i as u32;
            h.mem.write(d + L::UnitDef::unitname, n.as_bytes());
        }
        let store = Store::new(&Engine::default(), h);
        Fx { store, _mem: mem, dir }
    }

    fn log(fx: &mut Fx) -> Vec<Vec<u8>> {
        host(&mut fx.store).emit_log.as_ref().unwrap().iter().map(|(_, b)| b.clone()).collect()
    }
    fn w(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
    }

    #[test]
    fn tokens_and_numbers() {
        let t = tokenize(b"  weight\tARMCOM  1.5 # c");
        assert_eq!(t, vec![b"weight".to_vec(), b"ARMCOM".to_vec(), b"1.5".to_vec()]);
        assert!(tokenize(b"// x").len() == 2);
        assert_eq!(tokenize(&[b'a'; 300])[0].len(), 126);
        assert_eq!(tokenize(&b"a ".repeat(30)).len(), 20);
        assert_eq!(atoi(b"-12x"), -12);
        assert_eq!(atof(b"0.5e1z"), 5.0);
        assert_eq!(atof(b"abc"), 0.0);
    }

    #[test]
    fn plan_weight_limit_lines() {
        let mut fx = fixture("lines", &[("units/ARMCOM.FBI", "[UNITINFO]\n{\nCategory=ARM COMMANDER KBOT WEAPON;\n}\n"),
            ("units/CORLLT.FBI", "[UNITINFO]\n{\nCategory=CORE KBOT WEAPON;\n}\n")]);
        let c = &mut fx.store;
        run_profile_text(c, b"plan any hard\nplan hard any\nweight armcom 2.5\nlimit weapon 7 # x\nweight nothing\n// foo\nlimit\n").unwrap();
        let l = log(&mut fx);
        assert_eq!(l.len(), 6);
        assert_eq!(w(&l[0], 0), 227);
        assert_eq!(w(&l[0], 8), 12);
        assert_eq!(w(&l[1], 8), 4);
        assert_eq!(l[2].len(), 80);
        assert_eq!(w(&l[2], 0), 228);
        assert_eq!(f32::from_bits(w(&l[2], 8)), 2.5);
        assert_eq!(w(&l[2], 12), 1);
        assert_eq!(w(&l[2], 16), 1 << 1);
        assert_eq!(w(&l[3], 0), 229);
        assert_eq!(w(&l[3], 8), 7);
        assert_eq!(w(&l[3], 12), 0);
        assert_eq!(w(&l[3], 16), (1 << 1) | (1 << 3));
        assert_eq!(w(&l[4], 12), 0);
        assert_eq!(w(&l[4], 16), 0);
        assert_eq!(f32::from_bits(w(&l[4], 8)), 0.0);
        assert_eq!(w(&l[5], 0), 229);
        let _ = std::fs::remove_dir_all(&fx.dir);
    }

    #[test]
    fn harness_gate() {
        let mut fx = fixture("gate", &[]);
        parse_ai_command_line(&mut fx.store, b"plan easy", false).unwrap();
        assert!(log(&mut fx).is_empty());
        parse_ai_command_line(&mut fx.store, b"plan easy", true).unwrap();
        assert_eq!(log(&mut fx).len(), 1);
    }

    #[test]
    fn load_profiles_reads_file_then_scripts() {
        let mut fx = fixture("load", &[("ai/default.txt", "plan any\nweight armsolar 3\n")]);
        let h = host(&mut fx.store);
        // player 1: active computer player with a PlayerAI of 5 entries
        let p = player_addr(h, 1);
        h.mem.w32(p + L::Player::active, 1);
        h.mem.w8(p + L::Player::type_, 2);
        let pai = sim_alloc(c, L::PlayerAI::SIZE).unwrap();
        h.mem.w32(h.sim + L::SimGlobals::g_playerAI + 4, h.off(pai));
        for (f, es) in [(L::PlayerAI::weights, 1u32), (L::PlayerAI::counts, 2), (L::PlayerAI::vec_ad, 1), (L::PlayerAI::vec_bd, 4), (L::PlayerAI::values, 4), (L::PlayerAI::locked, 4)] {
            let v = sim_alloc(c, es * 5).unwrap();
            h.mem.w32(pai + f + 1, h.off(v));
            h.mem.w32(pai + f + 5, h.off(v) + es * 5);
            h.mem.w32(pai + f + 9, h.off(v) + es * 5);
        }
        // type 3 is downloadable with a script; type 4 too but its vec_bd entry is 1
        let defs = defs_addr(h);
        for (t, txt) in [(3u32, "weight corllt 9\n"), (4, "weight corkbot 8")] {
            let d = defs + L::UnitDef::SIZE * t;
            h.mem.w32(d + L::UnitDef::flags1, 0x20);
            h.mem.write(d + L::UnitDef::aiWeight, txt.as_bytes());
        }
        let (bd, _) = vec_of(h, pai, L::PlayerAI::vec_bd, 4);
        h.mem.w32(bd + 16, 1);
        load_profiles_named(&mut fx.store, None).unwrap();
        let l = log(&mut fx);
        // file: plan, weight; vec_bd pass: type 3 only; locked pass: types 3 and 4
        assert_eq!(l.len(), 5);
        assert_eq!(f32::from_bits(w(&l[1], 8)), 3.0);
        assert_eq!(f32::from_bits(w(&l[2], 8)), 9.0);
        assert_eq!(f32::from_bits(w(&l[3], 8)), 9.0);
        assert_eq!(f32::from_bits(w(&l[4], 8)), 8.0);
        let h = host(&mut fx.store);
        assert_eq!(h.mem.r32(h.sim + L::SimGlobals::g_aiCommandsEnabled), 1);
        // reset
        let (va, _) = vec_of(h, pai, L::PlayerAI::values, 4);
        let (ad, _) = vec_of(h, pai, L::PlayerAI::vec_ad, 1);
        reset_unit_tables(&mut fx.store, 1);
        let h = host(&mut fx.store);
        assert_eq!(h.mem.r32(va), 0xffff_ffff);
        assert_eq!(h.mem.r8(ad + 2), 100);
        let _ = std::fs::remove_dir_all(&fx.dir);
    }

    #[test]
    fn extra_category_words() {
        let w = category_words(b"ARM KBOT WEAPON LEVEL2 NOTAIR NOTSUB KAMIKAZE");
        assert_eq!(w.last().unwrap(), b"E");
        assert_eq!(w.len(), 8);
    }

    #[test]
    fn slot_adds_to_set() {
        let mut fx = fixture("slot", &[]);
        let h = host(&mut fx.store);
        let set = SCRATCH_BASE_T;
        h.mem.write(set + 100, b"corLLT\0");
        let mut r = [];
        unit_type_set_add(&mut fx.store, &[Val::I32(set as i32), Val::I32(set as i32 + 100), Val::I32(set as i32 + 200)], &mut r).unwrap();
        let h = host(&mut fx.store);
        assert_eq!(h.mem.r32(set), 1 << 3);
        assert_eq!(h.mem.r32(set + 200), 1);
        let _ = std::fs::remove_dir_all(&fx.dir);
    }
    const SCRATCH_BASE_T: u32 = crate::play::host::SCRATCH_BASE;
}
