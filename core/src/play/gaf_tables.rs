//! The frame tables the simulation reads that no module loads: `Game.src1`, `src2`, the flamestream, `sources[0..5]` (entries of
//! `anims/fx.gaf`) and `Game.losTable` (the sight masks). The engine loads each file whole into the load region and makes its offsets
//! addresses in place, as the game does (docs/files-gate.md "COB, GAF and 3DO"; docs/module-abi.md 7.1, 9.3).
use super::host::*;
use super::layout_gen as L;
use super::machine::{host, load_alloc};
use crate::wasm::AsContextMut;

/// Loads a GAF file into the load region with every offset made an address; returns its base address.
pub fn load_in_place<C: AsContextMut<Data = Host>>(c: &mut C, path: &[u8]) -> Result<Option<u32>, String> {
    let h = host(c);
    let data = match h.files.as_ref().map(|f| f.load(path)) {
        Some(files::vfs::LoadOutcome::Data(d)) => d,
        Some(files::vfs::LoadOutcome::Fatal) => return Err("an archived chunk could not be unpacked".to_string()),
        _ => return Ok(None),
    };
    let base = load_alloc(c, data.len() as u32)?;
    let h = host(c);
    h.mem.write(base, &data);
    relocate(h, base, data.len() as u32);
    Ok(Some(base))
}

/// Makes the offsets of a loaded GAF file addresses by adding the file's base, each word once.
fn relocate(h: &mut Host, base: u32, len: u32) {
    let m = h.mem;
    let inside = |off: u32| off != 0 && off < len;
    let count = (m.r32(base + 4) & 0xffff) as i16;
    if count <= 0 {
        return;
    }
    for e in 0..count as u32 {
        let slot = base + 12 + 4 * e;
        let off = m.r32(slot);
        if !inside(off) {
            continue;
        }
        m.w32(slot, base + off);
        let entry = base + off;
        let frames = m.r16(entry) as u32;
        for k in 0..frames {
            let fslot = entry + 40 + 8 * k;
            let foff = m.r32(fslot);
            if !inside(foff) {
                continue;
            }
            m.w32(fslot, base + foff);
            let frame = base + foff;
            let layers = m.r8(frame + 10) as u32;
            let doff = m.r32(frame + 16);
            if !inside(doff) {
                continue;
            }
            m.w32(frame + 16, base + doff);
            if layers > 0 {
                let arr = base + doff;
                for j in 0..layers {
                    let soff = m.r32(arr + 4 * j);
                    if inside(soff) {
                        m.w32(arr + 4 * j, base + soff);
                        let sub = base + soff;
                        let sd = m.r32(sub + 16);
                        if inside(sd) {
                            m.w32(sub + 16, base + sd);
                        }
                    }
                }
            }
        }
    }
}

/// The address of the entry of that name (any case) of a loaded GAF file, or 0.
pub fn find_entry(h: &Host, base: u32, name: &[u8]) -> u32 {
    let m = h.mem;
    let count = (m.r32(base + 4) & 0xffff) as i16;
    for e in 0..count.max(0) as u32 {
        let entry = m.r32(base + 12 + 4 * e);
        let n = m.field_str(entry + 8, 32);
        if n.eq_ignore_ascii_case(name) {
            return entry;
        }
    }
    0
}

/// The entry at an index of a loaded GAF file.
pub fn entry_at(h: &Host, base: u32, i: u32) -> u32 {
    let count = (h.mem.r32(base + 4) & 0xffff) as i16;
    if (i as i32) < count as i32 {
        h.mem.r32(base + 12 + 4 * i)
    } else {
        0
    }
}

/// The index of the sight masks' entry in a GAF file: the first entry that is what `load_game_tables` says of it.
fn sight_masks(data: &[u8]) -> Option<u32> {
    let rd = |o: usize, n: usize| -> u64 { data.get(o..o + n).map(|b| b.iter().rev().fold(0u64, |a, x| (a << 8) | *x as u64)).unwrap_or(u64::MAX) };
    let n = (rd(4, 4) & 0xffff) as i16;
    for i in 0..n.max(0) as usize {
        let eo = rd(12 + 4 * i, 4) as usize;
        if rd(eo, 2) != 10 {
            continue;
        }
        let fo = rd(eo + 40 + 8 * 4, 4) as usize;
        let (w, hh, xo, yo, tr, comp) = (rd(fo, 2), rd(fo + 2, 2), rd(fo + 4, 2), rd(fo + 6, 2), rd(fo + 8, 1), rd(fo + 9, 1));
        if (w, hh, xo, yo, tr, comp) != (19, 19, 9, 9, 9, 0) {
            continue;
        }
        let po = rd(fo + 16, 4) as usize;
        let row = data.get(po..po + 19).unwrap_or(&[]);
        let want: Vec<u8> = [vec![9u8; 7], vec![0xff; 5], vec![9u8; 7]].concat();
        if row == &want[..] {
            return Some(i as u32);
        }
    }
    None
}

/// Makes the tables of `Game` that the simulation reads, at the start of a match load.
pub fn load_game_tables<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    if let Some(fx) = load_in_place(c, b"anims\\fx.gaf")? {
        let h = host(c);
        let names: [(&[u8], u32); 9] = [
            (b"H2oBoom2", L::Game::src1),
            (b"lavasplash", L::Game::src2),
            (b"flamestream", L::Game::flamestreamGaf),
            (b"Explosion", L::Game::src3),
            (b"Explode2", L::Game::explode2),
            (b"Explode3", L::Game::explode3),
            (b"Explode4", L::Game::explode4),
            (b"Explode5", L::Game::explode5),
            (b"Nuke1", L::Game::nuke1),
        ];
        for (n, off) in names {
            let a = find_entry(h, fx, n);
            // an explosion's sequence ends (the stored lists show no frame of any of these coming round again)
            if a != 0 {
                h.mem.w8(a + 2, 0);
            }
            h.gw32(off, a);
        }
    }
    // the sight masks: the file and entry names are not in the kit, so the entry is found by what the recording of los_radar shows of it:
    // ten frames, the fifth of them 19 by 19 cells with the centre at (9, 9), transparency 9, and a first row of 7 transparent cells, 5 covered, 7 transparent
    let mut found: Option<(Vec<u8>, u32)> = None;
    let h = host(c);
    let list = h.files.as_ref().map(|f| f.find(b"anims\\*.gaf", -1, 1)).unwrap_or_default();
    let mut loaded: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for e in &list {
        if e.is_dir() {
            continue;
        }
        let mut path = b"anims\\".to_vec();
        path.extend_from_slice(&e.name);
        if loaded.iter().any(|(p, _)| p.eq_ignore_ascii_case(&path)) {
            continue;
        }
        let data = match h.files.as_ref().map(|f| f.load(&path)) {
            Some(files::vfs::LoadOutcome::Data(d)) => d,
            _ => continue,
        };
        // no later file is unpacked once the masks are found
        if let Some(i) = sight_masks(&data) {
            found = Some((path, i));
            break;
        }
        loaded.push((path, data));
    }
    if std::env::var_os("CORE_FILELOG").is_some() {
        eprintln!("sight masks: {:?}", found.as_ref().map(|(p, i)| (String::from_utf8_lossy(p).into_owned(), *i)));
    }
    if found.is_none() {
        // the names a fixture may use
        'outer: for pat in [&b"vismask"[..], &b"sight"[..]] {
            for (path, data) in &loaded {
                let rd = |o: usize| -> u32 { data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0) };
                let n = (rd(4) & 0xffff) as i16;
                let fname = path.to_ascii_lowercase();
                for i in 0..n.max(0) as usize {
                    let eo = rd(12 + 4 * i) as usize;
                    let nm = data.get(eo + 8..eo + 40).unwrap_or(&[]);
                    let end = nm.iter().position(|b| *b == 0).unwrap_or(nm.len());
                    let nm = nm[..end].to_ascii_lowercase();
                    let hit = nm.windows(pat.len()).any(|w| w == pat) || (i == 0 && fname.windows(pat.len()).any(|w| w == pat));
                    if hit {
                        found = Some((path.clone(), i as u32));
                        break 'outer;
                    }
                }
            }
        }
    }
    if let Some((path, i)) = found {
        if let Some(b) = load_in_place(c, &path)? {
            let h = host(c);
            let e = entry_at(h, b, i);
            h.gw32(L::Game::losTable, e);
        }
    }
    Ok(())
}

/// Loads the model-texture GAF files (`textures\*.gaf` in listing order, `logos.gaf` last) in place and binds the textures of the faces of
/// every unit model, as the game's load does after it reads a model (docs/replay-format.md, "Faces a later load step bound"): a face with
/// the name of a texture takes the first animation of that name: a one-frame animation is its picture (the picture word is the frame, no
/// sequence), a longer one is a sequence (bit 1 of the flags, bit 2 for the team-colour ones, the sequence cursor in the picture, kind and
/// source words); a face with no texture is filled (bit 0).
pub fn bind_models<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let h = host(c);
    let mut names: Vec<Vec<u8>> = h
        .files
        .as_ref()
        .map(|f| f.find(b"textures\\*.gaf", -1, 1))
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !e.is_dir())
        .map(|e| e.name)
        .collect();
    let mut seen: Vec<Vec<u8>> = Vec::new();
    names.retain(|n| {
        let l = n.to_ascii_lowercase();
        if seen.contains(&l) {
            false
        } else {
            seen.push(l);
            true
        }
    });
    let (logos, rest): (Vec<Vec<u8>>, Vec<Vec<u8>>) = names.into_iter().partition(|n| n.eq_ignore_ascii_case(b"logos.gaf"));
    let mut bases: Vec<u32> = Vec::new();
    let mut team: Vec<bool> = Vec::new();
    for (k, n) in rest.iter().chain(logos.iter()).enumerate() {
        let mut path = b"textures\\".to_vec();
        path.extend_from_slice(n);
        if let Some(b) = load_in_place(c, &path)? {
            bases.push(b);
            team.push(k >= rest.len());
        }
    }
    let h = host(c);
    h.tex_gafs = bases.clone();
    let m = h.mem;
    // the first animation of each name, whatever its case: a set of models names thousands of faces
    let mut textures: std::collections::HashMap<Vec<u8>, (u32, bool)> = Default::default();
    for (&b, &from_logos) in bases.iter().zip(&team) {
        let count = (m.r32(b + 4) & 0xffff) as i16;
        for e in 0..count.max(0) as u32 {
            let entry = m.r32(b + 12 + 4 * e);
            if entry != 0 {
                textures.entry(m.field_str(entry + 8, 32).to_ascii_lowercase()).or_insert((entry, from_logos));
            }
        }
    }
    let find = |name: &[u8]| textures.get(&name.to_ascii_lowercase()).copied();
    let count = h.g32(L::Game::unitDefCount);
    let types = h.blk(h.g32(L::Game::types));
    let mut done: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let mut classes: Vec<(u32, [u32; 6])> = Vec::new();
    for t in 0..count {
        let model = if types == 0 { 0 } else { m.r32(types + 4 * t) };
        let mut stack = vec![model];
        let mut cnt = [0u32; 6];
        while let Some(node) = stack.pop() {
            if !in_load_region(node) || !done.insert(node) {
                continue;
            }
            stack.push(m.r32(node + 44));
            stack.push(m.r32(node + 48));
            let (faces, n) = (m.r32(node + 40), m.r32(node + 8));
            if faces == 0 || n > 4096 {
                continue;
            }
            for k in 0..n {
                let f = faces + 32 * k;
                let flags = m.r32(f + 28) & !7;
                let np = m.r32(f + 16);
                let name = if in_load_region(np) { m.cstr(np, 64).unwrap_or_default() } else { Vec::new() };
                match if name.is_empty() { None } else { find(&name) } {
                    Some((entry, from_logos)) => {
                        let frames = m.r16(entry) as u32;
                        let player_tex = frames == 10 && from_logos;
                        cnt[if frames > 1 { if player_tex { 1 } else { 0 } } else { 2 }] += 1;
                        if frames > 1 {
                            let dur = m.r32(entry + 40 + 4) as u16;
                            m.w16(f + 16, 0);
                            m.w16(f + 18, dur);
                            m.w8(f + 20, m.r8(entry + 2));
                            m.w32(f + 24, entry);
                            m.w32(f + 28, flags | 2 | if player_tex { 4 } else { 0 });
                        } else {
                            m.w32(f + 16, m.r32(entry + 40));
                            m.w32(f + 24, 0);
                            m.w32(f + 28, flags);
                        }
                    }
                    None => {
                        cnt[if name.is_empty() { 3 } else { 4 }] += 1;
                        if name.is_empty() {
                            m.w32(f + 28, m.r32(f + 28) | 1);
                        } else {
                            m.w32(f, 209);
                            m.w32(f + 28, flags | 1);
                            NF_NAMES.with(|d| *d.borrow_mut().entry(String::from_utf8_lossy(&name).into_owned()).or_default() += 1);
                        }
                    }
                }
            }
        }
        classes.push((t, cnt));
    }
    BIND_DIAG.with(|d| *d.borrow_mut() = classes);
    if std::env::var_os("CORE_DEBUG").is_some() {
        eprintln!("bind_models: {} gafs, {} models walked", bases.len(), done.len());
    }
    Ok(())
}

thread_local! {
    /// Diagnostic: for each unit type, the faces of its model by class: [animated, team (10 frames or more), plain, unnamed, named and not found, 0].
    pub static BIND_DIAG: std::cell::RefCell<Vec<(u32, [u32; 6])>> = Default::default();
}

thread_local! {
    /// Diagnostic: the texture names no animation of the loaded GAF files has, with the number of faces that name them.
    pub static NF_NAMES: std::cell::RefCell<std::collections::BTreeMap<String, u32>> = Default::default();
}
