//! The frame tables the simulation reads that no module loads: `Game.src1`, `src2`, the flamestream, `sources[0..5]` (entries of
//! `anims/fx.gaf`) and `Game.losTable` (the sight masks). The engine loads each file whole into the load region and makes its offsets
//! addresses in place, as the game does (docs/files-gate.md "COB, GAF and 3DO"; docs/module-abi.md 7.1, 9.3).
use super::host::*;
use super::layout_gen as L;
use super::machine::host;
use wasmi::AsContextMut;

/// Loads a GAF file into the load region with every offset made an address; returns its base address.
pub fn load_in_place(h: &mut Host, path: &[u8]) -> Result<Option<u32>, String> {
    let data = match h.files.as_ref().map(|f| f.load(path)) {
        Some(files::vfs::LoadOutcome::Data(d)) => d,
        Some(files::vfs::LoadOutcome::Fatal) => return Err("an archived chunk could not be unpacked".to_string()),
        _ => return Ok(None),
    };
    let base = h.load_alloc(data.len() as u32)?;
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

/// Makes the tables of `Game` that the simulation reads, at the start of a match load.
pub fn load_game_tables<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let h = host(c);
    if let Some(fx) = load_in_place(h, b"anims\\fx.gaf")? {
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
            h.gw32(off, a);
        }
    }
    // the sight masks: the first entry of the visibility masks file
    for p in [&b"anims\\vismasks.gaf"[..], &b"anims\\vismask.gaf"[..]] {
        if let Some(b) = load_in_place(h, p)? {
            let e = entry_at(h, b, 0);
            h.gw32(L::Game::losTable, e);
            break;
        }
    }
    Ok(())
}
