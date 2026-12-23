use super::engine_slots::engine_slots;
use super::host::Host;
use super::routes::Module;
use super::machine::*;
use crate::wasm::{AsContextMut, Val};
use super::layout_gen as L;

engine_slots! {
    (Map, "AllocateBuckets", allocate_buckets),
    (Units, "FindMissionUnit", find_mission_unit),
    (Pathfinding, "SetSearchScale", set_search_scale),
    (Pathfinding, "DebugCell", debug_cell),
    (LosRadar, "SightCache", sight_cache),
}

/// `map.AllocateBuckets()` (specs/map.md, section 4): the off-map bucket, the previous grid's release and the new grid, with the
/// allocation service's order of calls (new off-map bucket, free of the previous grid, grid).
fn allocate_buckets<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let base_x = h.g32(L::Game::baseX);
    let base_y = h.g32(L::Game::baseY);
    let gw = (base_x.wrapping_mul(65536).wrapping_add(0x7f_ffff) as i32) >> 23;
    let gh = (base_y.wrapping_mul(65536).wrapping_add(0x7f_ffff) as i32) >> 23;
    let n = ((gw.wrapping_mul(gh) as u32).wrapping_add(7)) & !7;
    // 1. the new off-map bucket
    let over = match sim_alloc(c, 10) {
        Ok(a) => a,
        Err(e) => return fatal(c, e),
    };
    // 2. the previous grid
    let prev = h.g32(L::Game::cells_1429f);
    if prev != 0 {
        let a = h.blk(prev);
        sim_free(c, a);
    }
    // 3. the grid
    let grid = if n != 0 {
        match sim_alloc(c, n.wrapping_mul(10)) {
            Ok(a) => a,
            Err(e) => return fatal(c, e),
        }
    } else {
        0
    };
    let h = host(c);
    h.mem.w8(over + 2, 0x1f);
    h.gw32(L::Game::overflowBucket, h.off(over));
    h.gw32(L::Game::field_142af, base_x.wrapping_mul(65536));
    h.gw32(L::Game::field_142b3, base_y.wrapping_mul(65536));
    h.gw32(L::Game::width_142a3, gw as u32);
    h.gw32(L::Game::height_142a7, gh as u32);
    h.gw32(L::Game::pad_142ab, n);
    h.gw32(L::Game::cells_1429f, h.off(grid));
    if n == 0 {
        return Ok(());
    }
    let (gw, gh) = (gw.max(0) as usize, gh.max(0) as usize);
    let sea = h.g8(L::Game::seaLevel);
    let cells = h.blk(h.g32(L::Game::cells));
    let (w, ht) = (h.g32(L::Game::width) as i32, h.g32(L::Game::height) as i32);
    let mut a = vec![sea; n as usize];
    for cy in 0..ht.max(0) as usize {
        for cx in 0..w.max(0) as usize {
            let e = (cy / 8) * gw + cx / 8;
            if e < a.len() {
                let hi = h.mem.r8(cells + L::Cell::SIZE * (cy as u32 * w as u32 + cx as u32) + L::Cell::high);
                if hi > a[e] {
                    a[e] = hi;
                }
            }
        }
    }
    for e in 0..n as usize {
        let b = grid + 10 * e as u32;
        h.mem.fill(b, 10, 0);
        if e >= gw * gh {
            // a padding bucket
            h.mem.w8(b, sea);
            continue;
        }
        let (x, z) = (e % gw, e / gw);
        let mut flags = 0u8;
        if z == 0 { flags |= 1 }
        if z == gh - 1 { flags |= 2 }
        if x == 0 { flags |= 4 }
        if x == gw - 1 { flags |= 8 }
        let mut bb = 0u8;
        if gw >= 2 && gh >= 2 {
            for zz in z.saturating_sub(1)..=(z + 1).min(gh - 1) {
                for xx in x.saturating_sub(1)..=(x + 1).min(gw - 1) {
                    bb = bb.max(a[zz * gw + xx]);
                }
            }
        }
        h.mem.w8(b, a[e]);
        h.mem.w8(b + 1, bb);
        h.mem.w8(b + 2, flags);
    }
    Ok(())
}

/// `units.FindMissionUnit(name, units, count, after)`: the unit of the table (`count` entries of block offsets, indexed by mission
/// unit, clamped to the mission's unit count) whose mission unit's `ident`, or else its `name`, equals `name` (ignoring case), starting after the entry
/// that holds `after` when it is not null. Returns the unit's address, or 0.
fn find_mission_unit<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let (name, table, count, after) = (au32(a, 0), au32(a, 1), ai32(a, 2), au32(a, 3));
    let net = h.g32(L::Game::net);
    let mut out = 0u32;
    if net != 0 {
        let m = h.blk(net);
        let n = (h.mem.r32(m + L::Mission::unitCount) as i32).min(count).max(0);
        let mus = h.blk(h.mem.r32(m + L::Mission::units));
        let want = h.mem.field_str(name, 256);
        let mut start = 0;
        let mut found_after = after == 0;
        if after != 0 {
            let ao = h.off(after);
            for i in 0..n {
                if h.mem.r32(table + 4 * i as u32) == ao {
                    start = i + 1;
                    found_after = true;
                    break;
                }
            }
        }
        if found_after {
            for i in start..n {
                let u = h.mem.r32(table + 4 * i as u32);
                if u == 0 {
                    continue;
                }
                let mu = mus + L::MissionUnit::SIZE * i as u32;
                let hit = [L::MissionUnit::ident, L::MissionUnit::name].iter().any(|f| {
                    let p = h.mem.r32(mu + f);
                    p != 0 && h.mem.field_str(h.blk(p), 256).eq_ignore_ascii_case(&want)
                });
                if hit {
                    out = h.blk(u);
                    break;
                }
            }
        }
    }
    ret_i32(r, out as i32);
    Ok(())
}

/// `pathfinding.SetSearchScale(scale)`: `baseScale` (region byte 84) becomes `scale`; nothing while `Game.pathfinder` is 0.
fn set_search_scale<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let p = h.g32(L::Game::pathfinder);
    if p != 0 {
        h.mem.w32(h.blk(p) + 84, au32(a, 0));
    }
    Ok(())
}

/// `pathfinding.DebugCell(x, y, flags, dir)`: `*flags` and `*dir` become the flags and dir bytes of cell (x, y) of the region
/// (cell `width * y + x`, 4 bytes each: flags, dir, node), zero-extended to 32 bits.
fn debug_cell<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let p = h.g32(L::Game::pathfinder);
    if p == 0 {
        return Ok(());
    }
    let reg = h.blk(p);
    let w = h.mem.r32(reg + 32);
    let cells = h.blk(h.mem.r32(reg + 28));
    let i = w.wrapping_mul(au32(a, 1)).wrapping_add(au32(a, 0));
    let cell = cells.wrapping_add(i.wrapping_mul(4));
    let (f, d) = (h.mem.r8(cell) as u32, h.mem.r8(cell + 1) as u32);
    if au32(a, 2) != 0 {
        h.mem.w32(au32(a, 2), f);
    }
    if au32(a, 3) != 0 {
        h.mem.w32(au32(a, 3), d);
    }
    Ok(())
}

/// `los_radar.SightCache(unit, out)`: the 5 bytes of the unit's slot of los_radar's region (slot = the unit's index in `Game.units`).
fn sight_cache<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    let h = host(c);
    let units = h.blk(h.g32(L::Game::units));
    let k = au32(a, 0).wrapping_sub(units) / L::Unit::SIZE;
    let src = h.module(Module::LosRadar).region + 5 * k;
    let b = h.mem.read(src, 5);
    h.mem.write(au32(a, 1), &b);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::host::{BLOCK_BASE, ModInfo};
    use crate::play::mem::Mem;
    use std::collections::HashMap;
    use crate::wasm::{Engine, Store};

    fn mod_info(m: Module) -> ModInfo {
        ModInfo {
            name: m.name().to_string(), module: m, data_base: 0, table_base: 0, exports: vec![], data_words: vec![],
            instance: None, funcs: HashMap::new(), region: 0, publishes: HashMap::new(), fuel_set: None, on_stack: 0, handles: 0,
        }
    }

    fn fixture(mem: &mut Vec<u8>) -> Store<Host> {
        let mut h = Host::new(Mem::new(mem.as_mut_ptr(), mem.len()));
        h.mods = [
            Module::Engine, Module::Economy, Module::Units, Module::Orders, Module::Players, Module::Features, Module::Weapons,
            Module::Map, Module::WindMeteors, Module::Targeting, Module::Ai, Module::LosRadar, Module::Pathfinding, Module::Scripts,
            Module::Movement, Module::Mission, Module::Presentation,
        ].iter().map(|m| mod_info(*m)).collect();
        h.game = BLOCK_BASE + 0x1000;
        h.sim = (h.game + L::Game::SIZE + 15) & !15;
        h.alloc_top = (h.sim + L::SimGlobals::SIZE + 15) & !15;
        Store::new(&Engine::default(), h)
    }

    /// A map of `w` x `ht` cells, every cell's `high` from `f(cx, cy)`.
    fn map_with(st: &mut Store<Host>, base_x: u32, base_y: u32, w: u32, ht: u32, sea: u8, f: impl Fn(u32, u32) -> u8) {
        let h = st.data_mut();
        h.gw32(L::Game::baseX, base_x);
        h.gw32(L::Game::baseY, base_y);
        h.gw32(L::Game::width, w);
        h.gw32(L::Game::height, ht);
        h.gw8(L::Game::seaLevel, sea);
        let cells = sim_alloc(c, L::Cell::SIZE * w * ht).unwrap();
        h.gw32(L::Game::cells, h.off(cells));
        for y in 0..ht {
            for x in 0..w {
                h.mem.w8(cells + L::Cell::SIZE * (y * w + x) + L::Cell::high, f(x, y));
            }
        }
    }

    fn buckets(st: &mut Store<Host>) -> Vec<(u8, u8, u8)> {
        let h = st.data_mut();
        let n = h.g32(L::Game::pad_142ab);
        let g = h.blk(h.g32(L::Game::cells_1429f));
        (0..n).map(|i| (h.mem.r8(g + 10 * i), h.mem.r8(g + 10 * i + 1), h.mem.r8(g + 10 * i + 2))).collect()
    }

    #[test]
    fn buckets_3x2() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem);
        // bucket maxima 49 49 200 / 48 49 49 (one cell each carries the maximum), sea level 3
        let maxima = [49u8, 49, 200, 48, 49, 49];
        map_with(&mut st, 320, 200, 24, 16, 3, |x, y| {
            let e = (y / 8) * 3 + x / 8;
            if x % 8 == 1 && y % 8 == 2 { maxima[e as usize] } else { 1 }
        });
        let mut r = [];
        allocate_buckets(&mut st, &[], &mut r).unwrap();
        let b = buckets(&mut st);
        assert_eq!(b.len(), 8);
        assert_eq!(b.iter().map(|x| x.0).collect::<Vec<_>>(), vec![49, 49, 200, 48, 49, 49, 3, 3]);
        assert_eq!(b.iter().map(|x| x.1).collect::<Vec<_>>(), vec![49, 200, 200, 49, 200, 200, 0, 0]);
        assert_eq!(b.iter().map(|x| x.2).collect::<Vec<_>>(), vec![5, 1, 9, 6, 2, 10, 0, 0]);
        let h = st.data_mut();
        assert_eq!(h.g32(L::Game::field_142af), 320 * 65536);
        assert_eq!(h.g32(L::Game::field_142b3), 200 * 65536);
        assert_eq!(h.g32(L::Game::width_142a3), 3);
        assert_eq!(h.g32(L::Game::height_142a7), 2);
        let ob = h.blk(h.g32(L::Game::overflowBucket));
        assert_eq!(h.mem.read(ob, 10), vec![0, 0, 0x1f, 0, 0, 0, 0, 0, 0, 0]);
        // a second call allocates a new off-map bucket and frees the previous grid
        let first = h.g32(L::Game::cells_1429f);
        allocate_buckets(&mut st, &[], &mut r).unwrap();
        let h = st.data_mut();
        assert_ne!(h.g32(L::Game::overflowBucket), h.off(ob));
        assert!(!h.alloc_live.contains_key(&h.blk(first)) || h.g32(L::Game::cells_1429f) == first);
    }

    #[test]
    fn buckets_one_wide() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem);
        map_with(&mut st, 128, 320, 16, 24, 0, |_, _| 100);
        allocate_buckets(&mut st, &[], &mut []).unwrap();
        let b = buckets(&mut st);
        assert_eq!(b.len(), 8);
        assert_eq!(&b[..3], &[(100, 0, 13), (100, 0, 12), (100, 0, 14)]);
        assert_eq!(b[3], (0, 0, 0));
    }

    #[test]
    fn find_mission_unit_by_ident() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem);
        let h = st.data_mut();
        let m = sim_alloc(c, L::Mission::SIZE).unwrap();
        h.gw32(L::Game::net, h.off(m));
        let mus = sim_alloc(c, 36 * 3).unwrap();
        h.mem.w32(m + L::Mission::units, h.off(mus));
        h.mem.w32(m + L::Mission::unitCount, 3);
        let table = sim_alloc(c, 12).unwrap();
        for (i, id) in ["Alpha", "beta", "BETA"].iter().enumerate() {
            let s = sim_alloc(c, 16).unwrap();
            h.mem.write(s, id.as_bytes());
            h.mem.w32(mus + 36 * i as u32 + L::MissionUnit::ident, h.off(s));
            let u = sim_alloc(c, 280).unwrap();
            h.mem.w32(table + 4 * i as u32, h.off(u));
        }
        let name = h.scratch_put(b"Beta\0").unwrap();
        let mut r = [Val::I32(0)];
        let args = |after: u32| [Val::I32(name as i32), Val::I32(table as i32), Val::I32(3), Val::I32(after as i32)];
        find_mission_unit(&mut st, &args(0), &mut r).unwrap();
        let h = st.data_mut();
        let u1 = h.blk(h.mem.r32(table + 4));
        assert_eq!(au32(&r, 0), u1);
        find_mission_unit(&mut st, &args(u1), &mut r).unwrap();
        let h = st.data_mut();
        assert_eq!(au32(&r, 0), h.blk(h.mem.r32(table + 8)));
        let u2 = au32(&r, 0);
        find_mission_unit(&mut st, &args(u2), &mut r).unwrap();
        assert_eq!(au32(&r, 0), 0);
        // a mission unit's name matches as its identifier does
        let h = st.data_mut();
        let s = sim_alloc(c, 16).unwrap();
        h.mem.write(s, b"CORPLAT");
        h.mem.w32(mus + L::MissionUnit::name, h.off(s));
        let name = h.scratch_put(b"corplat\0").unwrap();
        let a = [Val::I32(name as i32), Val::I32(table as i32), Val::I32(3), Val::I32(0)];
        find_mission_unit(&mut st, &a, &mut r).unwrap();
        let h = st.data_mut();
        assert_eq!(au32(&r, 0), h.blk(h.mem.r32(table)));
    }

    #[test]
    fn pathfinding_slots_and_sight_cache() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem);
        // no region: nothing happens
        set_search_scale(&mut st, &[Val::I32(77)], &mut []).unwrap();
        let h2 = st.data_mut();
        let reg = h2.sim_alloc(1000).unwrap();
        h2.gw32(L::Game::pathfinder, h2.off(reg));
        let cells = h2.sim_alloc(4 * 16).unwrap();
        h2.mem.w32(reg + 28, h2.off(cells));
        h2.mem.w32(reg + 32, 4);
        h2.mem.write(cells + 4 * (4 * 2 + 3), &[0x85, 6, 0, 0]);
        set_search_scale(&mut st, &[Val::I32(0x18000)], &mut []).unwrap();
        let h2 = st.data_mut();
        assert_eq!(h2.mem.r32(reg + 84), 0x18000);
        let (pf, pd) = (h2.scratch_zero(8).unwrap(), h2.scratch_zero(8).unwrap());
        debug_cell(&mut st, &[Val::I32(3), Val::I32(2), Val::I32(pf as i32), Val::I32(pd as i32)], &mut []).unwrap();
        let h2 = st.data_mut();
        assert_eq!((h2.mem.r32(pf), h2.mem.r32(pd)), (0x85, 6));
        // sight cache
        let h = st.data_mut();
        let units = sim_alloc(c, 280 * 4).unwrap();
        h.gw32(L::Game::units, h.off(units));
        let region = sim_alloc(c, 20).unwrap();
        h.module_mut(Module::LosRadar).region = region;
        h.mem.write(region + 10, &[1, 2, 3, 4, 5]);
        let out = h.scratch_zero(8).unwrap();
        sight_cache(&mut st, &[Val::I32((units + 560) as i32), Val::I32(out as i32)], &mut []).unwrap();
        assert_eq!(st.data_mut().mem.read(out, 5), vec![1, 2, 3, 4, 5]);
    }
}
