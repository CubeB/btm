//! Runs statehash::compute on an image written by tools/statehash_invert.py and prints the rows.
//! usage: statehash-test IMG JSON [repeat]
#[path = "../../../src/statehash.rs"]
#[allow(dead_code)]
mod statehash;

const MEM: usize = 6426 * 65536;

/// Synthetic worst-case state for timing: 512x512 map, 5000 live units with orders and motions.
fn bench() {
    let mut mem = vec![0u8; MEM];
    let base: u32 = 0x100000;
    let mut top: u32 = base + 0x100;
    let mut alloc = |n: u32, mem: &mut Vec<u8>| -> u32 {
        let a = (top + 7) & !7;
        top = a + n;
        let _ = mem;
        a
    };
    let w32 = |mem: &mut Vec<u8>, a: u32, v: u32| mem[a as usize..a as usize + 4].copy_from_slice(&v.to_le_bytes());
    let game = alloc(0x39200, &mut mem);
    let sim = alloc(49248, &mut mem);
    let units = 5000u32;
    let ub = alloc(8000 * 0x118, &mut mem);
    w32(&mut mem, game + 0x14357, ub - base);
    mem[(game + 0x14351) as usize..][..2].copy_from_slice(&8000u16.to_le_bytes());
    let omem = alloc(units * 2 * 0x56, &mut mem);
    let mo = alloc(units * 47, &mut mem);
    let mut x = 12345u32;
    let mut rnd = || { x = x.wrapping_mul(1664525).wrapping_add(1013904223); x };
    for i in 0..units {
        let u = ub + i * 0x118;
        mem[(u + 0xa6) as usize] = 1 + (i % 50) as u8;
        for k in 0..0x118u32 { if k != 0xa6 && k != 0xa7 && k != 0x9a && k < 0x90 { mem[(u + k) as usize] = rnd() as u8; } }
        w32(&mut mem, u, mo + i * 47 - base);
        // two orders chain
        let o1 = omem + i * 2 * 0x56;
        let o2 = o1 + 0x56;
        w32(&mut mem, u + 0x5c, o1 - base);
        w32(&mut mem, u + 0x60, 0);
        w32(&mut mem, o1 + 0x4a, o2 - base);
        for k in 0..0x56u32 { if k != 0x4a && k != 0x52 { mem[(o1 + k) as usize] = rnd() as u8; mem[(o2 + k) as usize] = rnd() as u8; } }
        w32(&mut mem, o1 + 0x4a, o2 - base);
        w32(&mut mem, o2 + 0x4a, 0);
        w32(&mut mem, o1 + 0x52, 0);
        w32(&mut mem, o2 + 0x52, 0);
    }
    // map
    let n = 512u32 * 512;
    w32(&mut mem, game + 0x14233, 512);
    w32(&mut mem, game + 0x14237, 512);
    let cells = alloc(n * 13, &mut mem);
    for k in 0..(n * 13) { mem[(cells + k) as usize] = rnd() as u8; }
    w32(&mut mem, game + 0x14287, cells - base);
    let vis = alloc(n / 4 * 2, &mut mem);
    w32(&mut mem, game + 0x14273, vis - base);
    for p in 0..10u32 {
        let pa = game + 0x1b63 + p * 0x14b;
        let ex = alloc(n / 8, &mut mem);
        w32(&mut mem, pa + 0x7c, ex - base);
        w32(&mut mem, pa + 0x88, n / 8);
    }
    let recs = alloc(n / 4 * 10, &mut mem);
    w32(&mut mem, game + 0x1429f, recs - base);
    w32(&mut mem, game + 0x142ab, n / 4);
    for c in 0..32u32 {
        let e = sim + 48188 + c * 32;
        w32(&mut mem, e + 0x10, 512);
        w32(&mut mem, e + 0x14, 512);
        let pm = alloc(512 * 32 * 4, &mut mem);
        w32(&mut mem, e + 0x18, pm - base);
    }
    let ctx = statehash::Ctx { mem: &mem, game, sim, block_base: base, block_end: 0x10100000, load_base: 0x10100000 };
    let _ = statehash::compute_tick(&ctx, 1, 2).unwrap();
    let reps = 100;
    let mut ts = Vec::new();
    let mut r = None;
    for _ in 0..reps {
        let t = std::time::Instant::now();
        r = Some(statehash::compute_tick(&ctx, 1, 2).unwrap());
        ts.push(t.elapsed());
    }
    ts.sort();
    println!("bench: compute_tick min {:?} median {:?} p90 {:?}, tick {:016x}", ts[0], ts[reps / 2], ts[reps * 9 / 10], r.unwrap().tick);
    let t = std::time::Instant::now();
    let _ = statehash::compute(&ctx, 1, 2).unwrap();
    println!("bench: compute (with world) {:?}", t.elapsed());
}

/// Random bytes in the game record, the sim globals and a block: compute must return (Ok or Err), never panic.
fn fuzz() {
    let mut mem = vec![0u8; MEM];
    let base: u32 = 0x100000;
    let game = base + 0x100;
    let sim = game + 0x39200;
    let mut x = 987654321u64;
    let mut rnd = move || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
    let (mut ok, mut err) = (0, 0);
    for it in 0..1000 {
        // block region of 4 MiB of mostly small values so that refs often point inside
        for k in 0..(4 << 20) / 4 {
            let a = base as usize + 4 * k;
            let r = rnd();
            let v: u32 = match if it % 2 == 0 { r % 5 } else if (r >> 40) % 60 == 0 { r % 4 + 1 } else { 0 } {
                0 => 0,
                1 => (r >> 8) as u32 % (4 << 20),
                2 => (r >> 8) as u32,
                3 => ((r >> 8) as u32 % 4096) * 0x118,
                _ => (r >> 8) as u32 % 64,
            };
            mem[a..a + 4].copy_from_slice(&v.to_le_bytes());
        }
        if it % 3 == 0 { for b in mem[0x10100000..0x10100000 + 4096].iter_mut() { *b = rnd() as u8; } }
        // keep the unit pool count and a few counts modest, as the sim would
        let ctx = statehash::Ctx { mem: &mem, game, sim, block_base: base, block_end: 0x10100000, load_base: 0x10100000 };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| statehash::compute(&ctx, 1, 2)));
        match r {
            Ok(Ok(_)) => ok += 1,
            Ok(Err(_)) => err += 1,
            Err(_) => { println!("PANIC at iteration {it}"); std::process::exit(1); }
        }
    }
    println!("fuzz: {ok} ok, {err} err, no panic");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(|s| s.as_str()) == Some("fuzz") {
        fuzz();
        return;
    }
    if a.get(1).map(|s| s.as_str()) == Some("bench") {
        bench();
        return;
    }
    let img = std::fs::read(&a[1]).unwrap();
    let meta: serde_json::Value = serde_json::from_slice(&std::fs::read(&a[2]).unwrap()).unwrap();
    let repeat: usize = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    let mut mem = vec![0u8; MEM];
    let n = u32::from_le_bytes(img[0..4].try_into().unwrap()) as usize;
    let mut p = 4;
    for _ in 0..n {
        let addr = u32::from_le_bytes(img[p..p + 4].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(img[p + 4..p + 8].try_into().unwrap()) as usize;
        mem[addr..addr + len].copy_from_slice(&img[p + 8..p + 8 + len]);
        p += 8 + len;
    }
    let g = |k: &str| meta[k].as_u64().unwrap() as u32;
    let ctx = statehash::Ctx {
        mem: &mem,
        game: g("game"),
        sim: g("sim"),
        block_base: g("base"),
        block_end: g("end"),
        load_base: g("load"),
    };
    // the stored dumps predate #1613: an order of kind 0x19 has no pos.y there
    statehash::set_legacy_order_posy(std::env::var_os("STATEHASH_STRICT").is_none());
    let t = std::time::Instant::now();
    let r = statehash::compute(&ctx, g("pm"), g("crt"));
    let first = t.elapsed();
    let mut rt = None;
    if repeat > 1 {
        let t = std::time::Instant::now();
        for _ in 0..repeat {
            let _ = statehash::compute_tick(&ctx, g("pm"), g("crt"));
        }
        rt = Some(t.elapsed() / repeat as u32);
    }
    match r {
        Ok(r) => {
            println!(
                "{:016x} {:016x} {:016x} {:016x} {:016x} {:016x} {:016x} {:016x} {:016x}",
                r.units, r.projectiles, r.explosions, r.players, r.features, r.wind, r.meteors, r.world, r.tick
            );
            eprintln!("compute {:?}  compute_tick avg {:?}", first, rt);
        }
        Err(e) => println!("ERR {e}"),
    }
}
