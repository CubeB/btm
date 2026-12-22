//! Store.save and Store.load: the store encoding of specs/lua.md, section 4.7.

mod common;
use common::*;

fn mods() -> Vec<ModSpec> {
    vec![
        ModSpec::new("a", 4 * MIB).store(65536),
        ModSpec::new("b", MIB).store(100),
    ]
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

const DEQ: &str = r#"
local function deq(a, b, seen)
  if type(a) ~= type(b) then return false end
  if type(a) == 'number' then
    return math.type(a) == math.type(b) and string.pack('<n', a) == string.pack('<n', b)
  end
  if type(a) ~= 'table' then return a == b end
  for k, v in next, a do if not deq(v, rawget(b, k)) then return false end end
  for k in next, b do if rawget(a, k) == nil then return false end end
  return true
end
"#;

fn encoding<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let pinned = [
        ("nil", "0100000000"),
        ("true", "0100000002"),
        ("false", "0100000001"),
        ("1", "09000000030100000000000000"),
        ("-2", "0900000003feffffffffffffff"),
        ("-0.0", "09000000040000000000000080"),
        ("1.5", "0900000004000000000000f83f"),
        ("'hi'", "0700000005020000006869"),
        ("{}", "050000000600000000"),
        ("{[true] = 1, [false] = 2, b = 3, a = 4, [2] = 5, [1.5] = 6, [-1] = 7}",
         "6d0000000607000000010302000000000000000203010000000000000003ffffffffffffffff03070000000000000004000000000000f83f030600000000000000030200000000000000030500000000000000050100000061030400000000000000050100000062030300000000000000"),
        ("{x = {'y'}}", "1f00000006010000000501000000780601000000030100000000000000050100000079"),
    ];
    for (v, want) in pinned {
        t.l.rt.host().log.clear();
        t.script(0, &format!("assert(Store.save({v}) == true)"));
        let n = want.len() / 2;
        assert_eq!(hex(&t.l.store_bytes(0)[..n]), want, "Store.save({v})");
        assert_eq!(
            t.l.rt
                .host()
                .log
                .iter()
                .filter(|s| s.starts_with("StoreWrite"))
                .count(),
            1,
            "one StoreWrite"
        );
    }
    // Round trips, keys of every kind, -0.0 and a NaN's sign kept, a table reached twice loaded as two.
    let r = t.probe(0, &format!("{DEQ}
        local shared = {{1, 2}}
        local v = {{1, -0.0, 0/0, -(0/0), math.mininteger, math.maxinteger, 2^63, 'a\\0b', [true] = {{shared, shared}},
                   [-0.5] = 'neg', [1e300] = {{{{{{}}}}}}, deep = {{x = {{y = {{z = 'w'}}}}}}}}
        Store.save(v)
        local w = Store.load()
        return deq(v, w), w[1 + 0] == 1, rawequal(w[true][1], w[true][2]), math.type(w[2]), 1 / w[2], string.pack('<d', w[4]):byte(8)"));
    assert_eq!(r, "true true false float -inf 255");
    assert_eq!(t.probe(0, "Store.save(nil) return Store.load()"), "nil");
    assert_eq!(
        t.probe(
            0,
            "Store.save('s') return Store.load(0), Store.load(-1), Store.load(9)"
        ),
        "s nil nil"
    );
    // Another mod's store; one never saved to.
    assert_eq!(t.probe(1, "return Store.load()"), "nil");
    t.script(1, "Store.save({k = 'v'})");
    assert_eq!(t.probe(0, "return Store.load(1).k"), "v");
}
both!(store_encoding, mods(), encoding);

fn errors<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    t.script(0, "Store.save('before')");
    let cases = [
        ("function() end", "Store.save: a function can't be saved"),
        ("{f = coroutine.create(function() end)}", "Store.save: a thread can't be saved"),
        ("{[{}] = 1}", "Store.save: a table used as a key"),
        ("(function() local c = {} c.c = c return c end)()", "Store.save: a table inside itself"),
        ("(function() local r = {} local t = r for i = 1, 100 do t[1] = {} t = t[1] end return r end)()",
         "Store.save: tables nested more than 100 deep"),
        ("string.rep('x', 65536)", "store full"),
    ];
    for (v, want) in cases {
        let r = t.probe(
            0,
            &format!(
                "Store.save('before') local ok, e = pcall(Store.save, {v}) return e, Store.load()"
            ),
        );
        assert!(
            r.starts_with("s") && r.contains(&format!(": {want} before"))
                || r == format!("{want} before"),
            "{v}: {r}"
        );
    }
    // 100 deep fits; and exactly a full store.
    assert_eq!(
        t.probe(
            0,
            "local r = {} local t = r for i = 1, 99 do t[1] = {} t = t[1] end return Store.save(r)"
        ),
        "true"
    );
    assert_eq!(
        t.probe(1, "return pcall(Store.save, string.rep('x', 92))"),
        "false store full"
    );
    assert_eq!(
        t.probe(1, "return Store.save(string.rep('x', 91)), #Store.load()"),
        "true 91"
    );
    // Only a canonical encoding loads.
    let bad = [
        "ffff0000",
        "01000000 07",
        "02000000 02 02",
        "05000000 05 05000000",
        "13000000 06 02000000 0501000000 62 02 0501000000 61 02",
        "13000000 06 02000000 0501000000 61 02 0501000000 61 02",
        "07000000 06 01000000 00 02",
        "0b000000 06 01000000 06 00000000 02",
        "0f000000 06 01000000 04 000000000000f03f 02",
        "0f000000 06 01000000 04 0000000000000080 02",
        "07000000 06 01000000 02 00",
    ];
    for b in bad {
        let b = b.replace(' ', "");
        let lua: String = (0..b.len() / 2)
            .map(|i| format!("\\x{}", &b[2 * i..2 * i + 2]))
            .collect();
        let r = t.probe(
            0,
            &format!("Store.write(0, '{lua}') return pcall(Store.load)"),
        );
        assert!(
            r.starts_with("false ") && r.ends_with("bad store encoding"),
            "{b}: {r}"
        );
    }
    assert_eq!(
        t.probe(0, "Store.write(0, '\\0\\0\\0\\0') return Store.load()"),
        "nil"
    );
}
both!(store_errors, mods(), errors);

fn finalizers<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    t.script(1, "X = {} for i = 1, 100 do X[i] = i end");
    let other = t.l.arena(1);
    // Finalizers that grow the saved table are pending when the save starts: the collector stays stopped for the
    // whole save, so the stored value is the table as it was, and none of them runs before the save returns.
    let r = t.probe(0, "
        T = {}
        for i = 1, 400 do T[i] = string.rep('v', 50) .. i end
        for j = 1, 300 do
          setmetatable({}, {__gc = function() for k = 1, 40 do T[#T + 1] = string.rep('g', 60) end end})
        end
        local before = #T
        local ok = Store.save(T)
        local after_save = #T
        local w = Store.load()
        local running = collectgarbage('isrunning')
        collectgarbage() collectgarbage()
        return ok, before, #w, after_save, running, #T > before");
    assert_eq!(r, "true 400 400 400 true true");
    assert!(t.l.arena(1) == other, "another mod's arena changed");
    // Whether the collector runs is restored on every exit, an error's included.
    assert_eq!(
        t.probe(0, "collectgarbage('stop') Store.save(1) local a = collectgarbage('isrunning') collectgarbage('restart')
                    pcall(Store.save, function() end) local b = collectgarbage('isrunning')
                    collectgarbage('stop') pcall(Store.save, function() end) local c = collectgarbage('isrunning')
                    collectgarbage('restart') return a, b, c"),
        "false true false"
    );
}
both!(store_save_with_finalizers, mods(), finalizers);
