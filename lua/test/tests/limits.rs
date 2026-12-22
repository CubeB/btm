//! The instruction limit, memory, fuel and the arena's in-use mark (specs/lua.md, sections 3.1, 3.2 and 4.4).

mod common;
use common::*;

fn mods() -> Vec<ModSpec> {
    vec![
        ModSpec::new("a", 4 * MIB).store(65536),
        ModSpec::new("b", MIB).store(1024),
    ]
}

fn shown<R: Runtime>(t: &mut T<R>, m: usize) -> String {
    let st = t.l.store_bytes(m);
    let n = u32::from_le_bytes(st[..4].try_into().unwrap()) as usize;
    String::from_utf8_lossy(&st[4..4 + n]).to_string()
}

fn instructions<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let s = t.script(0, "
        Mod.on('CobSetValue', function(u, n, v)
          if v == 1 then while true do end end
          if v == 2 then
            local n = 0
            local ok, e = pcall(function() while true do n = n + 1 end end)
            Store.write(0, string.pack('<s4', e .. ' ' .. n))
            while true do end
          end
          if v == 3 then for i = 1, 2000000 do end end
          if v == 4 then coroutine.wrap(function() while true do end end)() end
          if v == 5 then local co = coroutine.wrap(function() for i = 1, 400000 do end coroutine.yield() end) co() end
        end)");
    // specs/lua.md, section 7, example 6: the handler fails and the mod runs on.
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 1]), 1);
    let burnt = t.l.burnt;
    assert_eq!(t.l.message(0), "instruction limit reached");
    assert!(
        (1_000_000..FUEL_CALL / 4).contains(&burnt),
        "a million instructions burnt {burnt} fuel"
    );
    // Caught, it raises again at the next firing.
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 2]), 1);
    assert_eq!(t.l.message(0), "instruction limit reached");
    let caught = shown(&mut t, 0);
    let n: u64 = caught
        .strip_prefix("instruction limit reached ")
        .unwrap()
        .parse()
        .unwrap();
    // Four instructions an iteration (an upvalue's get, add and set, and the jump): a million in all.
    assert!((249_000..=250_000).contains(&n), "{caught}");
    // Four million instructions: over a handler's limit, under a load's.
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 3]), 1);
    t.script(0, "for i = 1, 2000000 do end");
    // Coroutines count against the call that runs them, and a thread's partial period carries over.
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 4]), 1);
    assert!(
        t.l.message(0).ends_with("instruction limit reached"),
        "{}",
        t.l.message(0)
    );
    for _ in 0..3 {
        assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 5]), 0);
    }
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 0]), 0);
    // A load's limit fails the load and drops the mod.
    assert_eq!(t.load(1, "while true do end").1, 1);
    assert_eq!(t.l.message(1), "instruction limit reached");
    assert_eq!(t.load(1, "x = 1").1, 1);
}
both!(instruction_limit, mods(), instructions);

fn fuel<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let s = t.script(
        0,
        "Mod.on('UnitCreated', function() string.find(string.rep('a', 3000), '.-.-.-.-.-b') end)",
    );
    let b = t.script(1, "N = 0 Mod.on('UnitCreated', function() N = N + 1 Store.write(0, string.pack('<s4', 'b ' .. N)) end)");
    assert_eq!(t.l.event(1, b, UNIT_CREATED, &[1, 2, 3]), 0);
    let before = t.l.arena(1);
    // C code runs uncounted until the fuel is gone: a trap.
    let r = t.l.try_handler(0, 0, s, UNIT_CREATED, &[1, 2, 3], &[]);
    assert!(r.is_err(), "{r:?}");
    // The other mods run on, as if the trapped call had not been made.
    assert!(t.l.arena(1) == before);
    assert_eq!(t.l.event(1, b, UNIT_CREATED, &[1, 2, 3]), 0);
    assert_eq!(shown(&mut t, 1), "b 2");
}
both!(fuel_trap, mods(), fuel);

fn memory<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let s = t.script(1, "
        Mod.on('UnitCreated', function()
          local t = {}
          local ok, e = pcall(function() while true do t[#t + 1] = string.rep('x', 1000) .. #t end end)
          t = nil
          collectgarbage()
          Store.write(0, string.pack('<s4', e .. ' ' .. tostring(collectgarbage('count') < 512)))
        end)");
    let mut marks = vec![t.l.mark(1)];
    for _ in 0..3 {
        assert_eq!(t.l.event(1, s, UNIT_CREATED, &[1, 2, 3]), 0);
        assert_eq!(shown(&mut t, 1), "not enough memory true");
        marks.push(t.l.mark(1));
    }
    assert!(marks.windows(2).all(|w| w[0] <= w[1]), "{marks:?}");
    let mark = *marks.last().unwrap();
    assert!(mark <= MIB);
    assert!(
        t.l.arena(1)[mark as usize..].iter().all(|&b| b == 0),
        "nothing at or past the mark"
    );
    // Still usable.
    assert_eq!(t.probe(1, "return #string.rep('y', 100000)"), "100000");
}
both!(memory_limit, mods(), memory);

fn marks<R: Runtime>(t: T<R>) {
    let mut t = t;
    let mut seen = vec![];
    t.l.start(0);
    seen.push(t.l.mark(0));
    let s = t.script(
        0,
        "
        Keep = {}
        Mod.on('UnitCreated', function(u, ty, p)
          local junk = {}
          for i = 1, 200 * ty do junk[i] = {i, tostring(i)} end
          if p == 1 then Keep[#Keep + 1] = junk end
          if p == 2 then Keep = {} collectgarbage() end
          if p == 3 then collectgarbage('step', 1000) end
        end)",
    );
    seen.push(t.l.mark(0));
    for i in 0..60 {
        assert_eq!(t.l.event(0, s, UNIT_CREATED, &[1, 1 + i % 7, i % 4]), 0);
        seen.push(t.l.mark(0));
        let a = t.l.arena(0);
        let mark = *seen.last().unwrap() as usize;
        assert!(
            a[mark..].iter().all(|&b| b == 0),
            "a byte past the mark at call {i}"
        );
    }
    assert!(
        seen.windows(2).all(|w| w[0] <= w[1]),
        "the mark fell: {seen:?}"
    );
    assert!(seen[0] >= 64);
}
both!(in_use_mark, mods(), marks);

/// The same calls give the same arena bytes on both runtimes and on every run.
#[cfg(feature = "jit")]
#[test]
fn same_bytes_everywhere() {
    fn run<R: Runtime>(t: T<R>) -> Vec<u8> {
        let mut t = t.started();
        let s = t.script(0, "T = {} Mod.on('UnitCreated', function(u) T[tostring(u)] = {u, math.random()} for k in pairs(T) do T[k][3] = k end end)");
        for u in 0..50 {
            assert_eq!(t.l.event(0, s, UNIT_CREATED, &[u, 1, 0]), 0);
        }
        let mark = t.l.mark(0) as usize;
        t.l.arena(0)[..mark].to_vec()
    }
    let a = run(T::new(interp::lua(&mods())));
    let b = run(T::new(jit::lua(&mods())));
    let c = run(T::new(interp::lua(&mods())));
    assert!(a == b && a == c);
}
