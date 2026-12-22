//! Start, Load, Event, Allow, Value, Message and Filter (specs/lua.md, sections 4.1 to 4.3, 4.7 and 4.8).

mod common;
use common::*;

fn one() -> Vec<ModSpec> {
    vec![ModSpec::new("a", 4 * MIB).store(65536)]
}

fn two() -> Vec<ModSpec> {
    vec![
        ModSpec::new("a", 4 * MIB).store(65536),
        ModSpec::new("b", MIB).store(100),
    ]
}

const NOTTOAIR: &str = r#"
Mod.on("CanTarget", function(shooter, slot, weapon, items, current)
  local def = WeaponDefs[weapon]
  if not def or def.custom.nottoair ~= "1" then return nil end
  local out = {}
  for i = 1, #items do
    if Unit.flying(items[i]) then out[i] = false end
  end
  return out
end)
"#;

fn start<R: Runtime>(t: T<R>) {
    let mut t = t;
    assert_eq!(t.l.mark(0), 0, "the arena is zero before Start");
    assert_eq!(t.l.start(0), 0);
    let log = t.l.rt.host().log.clone();
    assert_eq!(log.len(), 3);
    assert_eq!(log[0], "Self");
    assert!(
        log[1].starts_with("Random ") && log[2].starts_with("Random "),
        "{log:?}"
    );
    let mark = t.l.mark(0);
    assert!(mark > 64 && mark <= 4 * MIB, "{mark}");
    let arena = t.l.arena(0);
    assert!(
        arena[20..64].iter().all(|&b| b == 0),
        "header words 5 to 15 are 0"
    );
    assert!(arena[mark as usize..].iter().all(|&b| b == 0));
    // math.random is seeded as math.randomseed(d1, d2) seeds it, the draws read signed.
    let d: Vec<i64> = log[1..].iter().map(|s| s[7..].parse().unwrap()).collect();
    let first = t.probe(
        0,
        "return math.random(1 << 30), math.random(1 << 30), math.random(1 << 30)",
    );
    let again = t.probe(0, &format!("math.randomseed({}, {}) return math.random(1 << 30), math.random(1 << 30), math.random(1 << 30)", d[0], d[1]));
    assert_eq!(first, again);
    // With no argument, two fresh draws.
    t.l.rt.host().log.clear();
    let fresh = t.probe(
        0,
        "math.randomseed() return math.random(1 << 30), math.random(1 << 30)",
    );
    let log = t.l.rt.host().log.clone();
    let d: Vec<i64> = log
        .iter()
        .filter(|s| s.starts_with("Random "))
        .map(|s| s[7..].parse().unwrap())
        .collect();
    assert_eq!(d.len(), 2, "{log:?}");
    let same = t.probe(
        0,
        &format!(
            "math.randomseed({}, {}) return math.random(1 << 30), math.random(1 << 30)",
            d[0], d[1]
        ),
    );
    assert_eq!(fresh, same);
    assert_eq!(t.probe(0, "return Mod.index"), "0");
}
both!(start_seeds_and_marks, one(), start);

/// The fields of kit:layout.json the readers use, over a map of 4 by 4 cells with the sea at 50.
fn readers<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let (def, cells) = (0x30_0000u32, 0x30_1000u32);
    for (at, v) in [(82483, 4), (82487, 4), (82567, cells)] {
        t.l.rt.write(GAME + at, &u32::to_le_bytes(v));
    }
    t.l.rt.write(GAME + 82559, &[50]);
    // the ground rises along x: 40 at the cells of column 0, 56 at column 1, 72 at the others
    for z in 0..4 {
        for x in 0..4u32 {
            let h = [40u8, 56, 72, 72][x as usize];
            t.l.rt.write(BLOCK_BASE + cells + 13 * (4 * z + x) + 4, &[h]);
        }
    }
    t.l.rt.write(BLOCK_BASE + def + 368, &10i16.to_le_bytes());
    t.l.set_unit(2, 7, 1);
    t.l.write_unit(2, 146, &def.to_le_bytes());
    t.l.write_unit(2, 184, &40000u16.to_le_bytes());
    let place = |t: &mut T<R>, x: i32, y: i32| {
        t.l.write_unit(2, 106, &[(x << 16).to_le_bytes(), (y << 16).to_le_bytes(), (8i32 << 16).to_le_bytes()].concat());
    };
    let look = "local s = '' for _, f in ipairs{'kills', 'height', 'submerged', 'ground', 'overwater'} do s = s .. tostring(Unit[f](2)) .. ' ' end return s";
    place(&mut t, 8, 40);
    assert_eq!(t.probe(0, look), "40000 40 true 48 true ");
    place(&mut t, 16, 41);
    assert_eq!(t.probe(0, look), "40000 41 false 56 false ", "one above the sea by its model's top");
    place(&mut t, -8, -3);
    assert_eq!(t.probe(0, look), "40000 -3 true nil nil ", "off the map");
    // slot 1 has a weapon with 65535 ticks left, slot 2 none
    t.l.write_unit(2, 4 + 28 + 20, &65535u16.to_le_bytes());
    t.l.write_unit(2, 4 + 28 + 27, &[2]);
    assert_eq!(t.probe(0, "return tostring(Unit.reload(2, 1)) .. ' ' .. tostring(Unit.reload(2, 2)) .. ' ' .. tostring(Unit.reload(3, 1))"), "65535 nil nil");
    assert_eq!(t.probe(0, "return tostring(select(2, pcall(Unit.reload, 2, 3)))"), "bad weapon slot");
    assert_eq!(t.probe(0, "return tostring(Unit.kills(3)) .. tostring(Unit.submerged(3)) .. tostring(Unit.overwater(3))"), "nilnilnil");
    assert_eq!(t.probe(0, "return tostring(select(2, pcall(Unit.kills, -1)))"), "bad unit number");
    for (id, name) in [(3u32, "Big_Gun"), (9, "big_gun"), (255, "A_NAME_OF_THIRTY_TWO_CHARACTERS_")] {
        t.l.rt.write(GAME + 11507 + 277 * id, name.as_bytes());
    }
    let find = |n: &str| format!("return tostring(Weapon.find('{n}'))");
    assert_eq!(t.probe(0, &find("BIG_GUN")), "3", "the first of a name, in any case");
    assert_eq!(t.probe(0, &find("a_name_of_thirty_two_characters_")), "255");
    assert_eq!(t.probe(0, &find("big")), "nil");
    assert_eq!(t.probe(0, &find("")), "nil");
    assert_eq!(t.probe(0, "return Weapon.name(3), Weapon.name(255), Weapon.name(4), Weapon.name(256)"), "Big_Gun A_NAME_OF_THIRTY_TWO_CHARACTERS_ nil nil");

    t.l.write_unit(2, 102, &0xc000u16.to_le_bytes());
    t.l.write_unit(2, 255, &[1]);
    t.l.write_unit(2, 264, &(-5i16).to_le_bytes());
    t.l.rt.write(BLOCK_BASE + def + 506, &300u32.to_le_bytes());
    place(&mut t, -8, 41);
    assert_eq!(t.probe(0, "return Unit.position(2)"), "-8 41 8");
    assert_eq!(t.probe(0, "return Unit.heading(2), Unit.player(2), Unit.finished(2), Unit.health(2)"), "49152 1 true -5 300");
    t.l.write_unit(2, 260, &0.5f32.to_le_bytes());
    assert_eq!(t.probe(0, "return Unit.finished(2)"), "false");
    assert_eq!(t.probe(0, "return Unit.position(3), Unit.health(3), Unit.finished(3)"), "nil nil nil");
    t.l.set_unit(9, 7, 1);
    assert_eq!(t.probe(0, "return table.concat(Unit.all(), ','), table.concat(Unit.all(1), ','), #Unit.all(5)"), "2,9 2 0");

    // the type names are at their place of a table of three types
    let defs = 0x30_2000u32;
    t.l.rt.write(GAME + 82831, &3u32.to_le_bytes());
    t.l.rt.write(GAME + 82843, &defs.to_le_bytes());
    t.l.rt.write(BLOCK_BASE + defs + 585 + 32, b"ARMCOM\0");
    t.l.rt.write(BLOCK_BASE + defs + 2 * 585 + 32, b"CORCOM\0");
    assert_eq!(t.probe(0, "return Unit.typeName(1), Unit.typeName(2), Unit.typeName(0), Unit.typeName(3)"), "ARMCOM CORCOM nil nil");
    assert_eq!(t.probe(0, "return Unit.findType('corcom'), Unit.findType('CORCO'), Unit.findType('')"), "2 nil nil");

    t.l.rt.write(GAME + 232007, &77u32.to_le_bytes());
    assert_eq!(t.probe(0, "return Game.tick(), Game.sea(), Game.size()"), "77 50 64 64");
    let p = GAME + 7011 + 331;
    t.l.rt.write(p, &1u32.to_le_bytes());
    for (at, v) in [(140, 12.5f32), (152, 3.0), (164, 1000.0), (168, 500.0)] {
        t.l.rt.write(p + at, &v.to_le_bytes());
    }
    assert_eq!(t.probe(0, "return Player.energy(1)"), "12.5 1000.0");
    assert_eq!(t.probe(0, "return Player.metal(1)"), "3.0 500.0");
    assert_eq!(t.probe(0, "return Player.metal(2), Player.metal(-1), Player.metal(10)"), "nil nil nil");
}
both!(the_unit_and_weapon_readers, one(), readers);

fn ten_hooks<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    t.l.set_custom_keys(&[(16, &[("k", "1")])], &[(7, &[("k", "1")])], 8);
    assert_eq!(t.l.load(0, 0, "a.lua", "for _, h in ipairs{'CanFire', 'VeterancyLevel', 'DeathWeapon'} do Mod.on(h, function() end, {key = 'k'}) end"), 0);
    assert_eq!(t.l.load(0, 1, "b.lua", "Mod.on('CanTarget', function() end, {subjects = {3}})"), 0);
    for (hook, subject) in [(CAN_FIRE, 16), (VETERANCY_LEVEL, 7), (DEATH_WEAPON, 7)] {
        let (st, rec) = t.l.filter(0, 0, hook);
        let set: Vec<usize> = (0..8 * (rec.len() - 72)).filter(|s| rec[72 + s / 8] >> (s % 8) & 1 != 0).collect();
        assert_eq!((st, rec[0], set), (0, 2, vec![subject]), "hook {hook}");
    }
    let (st, rec) = t.l.filter(0, 1, CAN_TARGET);
    assert_eq!((st, rec[0], rec[72]), (0, 1, 8), "script 1's hook 1 is not script 0's hook 9");
    assert_eq!(t.l.filter(0, 1, CAN_FIRE).0, 1);
}
both!(filters_of_every_hook, one(), ten_hooks);

fn start_too_small<R: Runtime>(t: T<R>) {
    let mut t = t;
    // An arena that can't hold the state: Start gives 1, and the mod's loads and handlers give 1.
    let a = t.l.mods[0].arena as i32;
    assert_eq!(
        t.l.raw("Start", Some(0), true, FUEL_LOAD, &[a, 4096])
            .unwrap(),
        1
    );
    assert_eq!(t.l.load(0, 0, "x.lua", "return"), 1);
    assert!(t.l.mark(0) <= 4096);
}
both!(start_out_of_memory, one(), start_too_small);

fn load<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    assert_eq!(t.l.load(0, 0, "good.lua", "x = 1"), 0);
    assert_eq!(t.l.message_in(0, 100), (String::new(), 0));
    // Errors: the chunk name is @ and the script's name.
    assert_eq!(t.l.load(0, 1, "bad.lua", "x = = 1"), 1);
    assert_eq!(t.l.message(0), "bad.lua:1: unexpected symbol near '='");
    // A dropped mod runs nothing.
    assert_eq!(t.l.load(0, 2, "later.lua", "Store.write(0, 'ran')"), 1);
    assert_ne!(&t.l.store_bytes(0)[..3], b"ran");
    assert_eq!(t.l.message(0), "bad.lua:1: unexpected symbol near '='");
}
both!(load_errors, one(), load);

fn binary<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    assert_eq!(t.l.load(0, 0, "bin.lua", "\x1bLua"), 1);
    assert_eq!(
        t.l.message(0),
        "attempt to load a binary chunk (mode is 't')"
    );
}
both!(load_binary_chunk, one(), binary);

fn load_keeps<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    // What a chunk did before its error stays: store writes and handlers it registered.
    assert_eq!(
        t.l.load(
            0,
            0,
            "half.lua",
            "Store.write(0, 'kept') Mod.on('UnitCreated', function() end) error('stop', 0)"
        ),
        1
    );
    assert_eq!(&t.l.store_bytes(0)[..4], b"kept");
    assert_eq!(t.l.message(0), "stop");
    // The mod is dropped: its handlers fail and its filters are the empty set.
    assert_eq!(t.l.event(0, 0, UNIT_CREATED, &[1, 2, 0]), 1);
    assert_eq!(t.l.filter(0, 0, UNIT_CREATED).0, 1);
}
both!(load_error_keeps_effects, one(), load_keeps);

fn nottoair<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    t.l.set_custom_keys(
        &[(16, &[("nottoair", "1")]), (17, &[("other", "x")])],
        &[],
        4,
    );
    t.l.set_unit(2, 1, 1);
    t.l.set_unit(3, 1, 2);
    t.l.set_unit(4, 1, 1);
    let s = t.script(0, NOTTOAIR);
    // specs/lua.md, section 7, example 1.
    assert_eq!(
        t.l.allow(0, s, CAN_TARGET, &[251, 0, 16, 2, 3, 4], 3, &[1, 1, 1]),
        (0, vec![0, 2, 0])
    );
    assert_eq!(
        t.l.allow(0, s, CAN_TARGET, &[251, 0, 17, 2, 3, 4], 3, &[1, 1, 1]),
        (0, vec![0, 0, 0])
    );
    assert_eq!(
        t.l.allow(0, s, CAN_TARGET, &[251, 0, 18, 2, 3, 4], 3, &[1, 1, 1]),
        (0, vec![0, 0, 0])
    );
    // Example 2: a bad answer fails the handler, out unchanged, and the mod runs on.
    let bad = t.script(0, r#"Mod.on("CanTarget", function() return {"no"} end)"#);
    assert_eq!(
        t.l.allow(0, bad, CAN_TARGET, &[251, 0, 16, 2, 3, 4], 3, &[1, 1, 1]),
        (1, vec![0, 0, 0])
    );
    assert_eq!(t.l.message(0), "");
    assert_eq!(
        t.l.allow(0, s, CAN_TARGET, &[251, 0, 16, 2, 3, 4], 3, &[1, 1, 1]),
        (0, vec![0, 2, 0])
    );
}
both!(nottoair_example, one(), nottoair);

fn arguments<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let s = t.script(
        0,
        r#"
local function show(...)
  local out = {}
  for i = 1, select('#', ...) do
    local v = select(i, ...)
    if type(v) == 'table' then
      local parts = {}
      for j = 1, #v do parts[j] = math.type(v[j]) == 'integer' and tostring(v[j]) or '?' end
      out[i] = '{' .. table.concat(parts, ',') .. '}'
    else
      out[i] = math.type(v) == 'integer' and tostring(v) or '?'
    end
  end
  Store.write(0, string.pack('<s4', table.concat(out, ' ')))
end
Mod.on('CanTarget', function(...) show(...) end)
Mod.on('CobGetValue', function(...) show(...) end)
Mod.on('CobSetValue', function(...) show(...) end)
Mod.on('UnitCreated', function(...) show(...) end)
Mod.on('AllowReclaim', function(...) show(...) end)
"#,
    );
    let shown = |t: &mut T<R>| {
        let st = t.l.store_bytes(0);
        let n = u32::from_le_bytes(st[..4].try_into().unwrap()) as usize;
        String::from_utf8_lossy(&st[4..4 + n]).to_string()
    };
    assert_eq!(
        t.l.allow(0, s, CAN_TARGET, &[7, 2, -1, 5, 6], 2, &[1, 2]).0,
        0
    );
    assert_eq!(shown(&mut t), "7 2 -1 {5,6} {1,2}");
    assert_eq!(
        t.l.value(0, s, COB_GET_VALUE, &[1, 300, -5, 6, 7, i32::MIN], 1, &[42]),
        (0, vec![42])
    );
    assert_eq!(shown(&mut t), "1 300 -5 6 7 -2147483648 42");
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[1, 300, 9]), 0);
    assert_eq!(shown(&mut t), "1 300 9");
    assert_eq!(t.l.event(0, s, UNIT_CREATED, &[3, 4, 5]), 0);
    assert_eq!(shown(&mut t), "3 4 5");
    assert_eq!(t.l.allow(0, s, ALLOW_RECLAIM, &[1, 2, 3], 1, &[2]).0, 0);
    assert_eq!(shown(&mut t), "1 2 3 2");
    // A batch of 8192, the most a raise carries.
    let mut args = vec![1, 0, 3];
    args.extend(0..8192);
    assert_eq!(
        t.l.allow(0, s, CAN_TARGET, &args, 8192, &vec![1; 8192]).0,
        0
    );
    assert!(shown(&mut t).starts_with("1 0 3 {0,1,2,"));
}
both!(handler_arguments, one(), arguments);

fn answers<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let s = t.script(
        0,
        r#"
Mod.on('CobGetValue', function(u, n) return A end)
Mod.on('AllowReclaim', function() return A end)
Mod.on('CanTarget', function() return A end)
Mod.on('UnitCreated', function() return A end)
"#,
    );
    let set = |t: &mut T<R>, v: &str| {
        let s = t.script(0, &format!("A = {v}"));
        let _ = s;
    };
    let v = |t: &mut T<R>| {
        t.l.value(0, s, COB_GET_VALUE, &[1, 300, 0, 0, 0, 0], 1, &[42])
    };
    for (a, want) in [
        ("nil", (0, vec![42])),
        ("7", (0, vec![7])),
        ("-7.0", (0, vec![-7])),
        ("2147483647", (0, vec![i32::MAX])),
        ("-2147483648.0", (0, vec![i32::MIN])),
        ("2147483648", (1, vec![42])),
        ("7.5", (1, vec![42])),
        ("0/0", (1, vec![42])),
        ("'7'", (1, vec![42])),
        ("true", (1, vec![42])),
        ("{}", (1, vec![42])),
    ] {
        set(&mut t, a);
        assert_eq!(v(&mut t), want, "Value answer {a}");
    }
    let r = |t: &mut T<R>| t.l.allow(0, s, ALLOW_RECLAIM, &[1, 2, 3], 1, &[2]);
    for (a, want) in [
        ("nil", (0, vec![0])),
        ("true", (0, vec![1])),
        ("false", (0, vec![2])),
        ("1", (1, vec![0])),
        ("{}", (1, vec![0])),
    ] {
        set(&mut t, a);
        assert_eq!(r(&mut t), want, "Allow answer {a}");
    }
    let c = |t: &mut T<R>| {
        t.l.allow(0, s, CAN_TARGET, &[1, 0, 3, 10, 11, 12], 3, &[1, 0, 2])
    };
    for (a, want) in [
        ("nil", (0, vec![0, 0, 0])),
        ("{true, false}", (0, vec![1, 2, 0])),
        ("{[3] = true, [4] = false, x = 1}", (0, vec![0, 0, 1])),
        ("{true, 1}", (1, vec![0, 0, 0])),
        ("true", (1, vec![0, 0, 0])),
        ("'x'", (1, vec![0, 0, 0])),
    ] {
        set(&mut t, a);
        assert_eq!(c(&mut t), want, "batched Allow answer {a}");
    }
    // A table's entries are read raw: no __index runs.
    set(
        &mut t,
        "setmetatable({}, {__index = function() error('ran') end})",
    );
    assert_eq!(c(&mut t), (0, vec![0, 0, 0]));
    set(&mut t, "'anything'");
    assert_eq!(t.l.event(0, s, UNIT_CREATED, &[1, 2, 3]), 0);
    // No handler for the hook, the wrong export for its kind, and a count the hook can't have.
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[1, 2, 3]), 1);
    assert_eq!(t.l.event(0, s + 1000, UNIT_CREATED, &[1, 2, 3]), 1);
    assert_eq!(
        t.l.try_handler(1, 0, s, UNIT_CREATED, &[1, 2, 3], &[1])
            .unwrap()
            .0,
        1
    );
    assert_eq!(
        t.l.try_handler(2, 0, s, COB_GET_VALUE, &[1, 2, 3, 4, 5, 6, 7], &[1, 2])
            .unwrap(),
        (1, vec![1, 2])
    );
    // An error fails the handler and becomes the last error; the mod runs on.
    set(&mut t, "nil");
    let e = t.script(0, "Mod.on('CobSetValue', function() error('oops') end)");
    assert_eq!(t.l.event(0, e, COB_SET_VALUE, &[1, 2, 3]), 1);
    assert_eq!(t.l.message(0), format!("s{e}.lua:1: oops"));
    assert_eq!(v(&mut t), (0, vec![42]));
}
both!(handler_answers, one(), answers);

fn filters<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    t.l.set_custom_keys(
        &[
            (16, &[("nottoair", "1")]),
            (20, &[("a", ""), ("nottoair", "0")]),
        ],
        &[(1, &[("canfly", "1")]), (3, &[("canfly", "")])],
        5,
    );
    let f = "local function f() end";
    let s = t.script(
        0,
        &format!(
            "{f}
        Mod.on('CanTarget', f, {{key = 'NotToAir'}})
        Mod.on('CobGetValue', f, {{subjects = {{}}}})
        Mod.on('CobSetValue', f)
        Mod.on('UnitCreated', f, {{subjects = {{0, 65535, 7, 7}}}})
        Mod.on('AllowReclaim', f, {{key = 'canfly'}})"
        ),
    );
    let (st, rec) = t.l.filter(0, s, CAN_TARGET);
    assert_eq!(st, 0);
    assert_eq!(&rec[..8], &[2, 0, 0, 0, 8, 0, 0, 0]);
    assert_eq!(&rec[8..16], b"nottoair");
    assert!(rec[16..72].iter().all(|&b| b == 0));
    let mut bits = [0u8; 32];
    bits[2] = 1;
    bits[2] |= 1 << 4;
    assert_eq!(&rec[72..], &bits[..]);
    for hook in [COB_GET_VALUE, COB_SET_VALUE] {
        let (st, rec) = t.l.filter(0, s, hook);
        assert_eq!(st, 0);
        assert!(rec.iter().all(|&b| b == 0), "no guard on {hook}");
    }
    let (_, rec) = t.l.filter(0, s, UNIT_CREATED);
    assert_eq!(&rec[..8], &[1, 0, 0, 0, 0, 0, 0, 0]);
    let mut bits = vec![0u8; 8192];
    bits[0] = 0x81;
    bits[8191] = 0x80;
    assert_eq!(&rec[72..], &bits[..]);
    let (_, rec) = t.l.filter(0, s, ALLOW_RECLAIM);
    assert_eq!(
        &rec[..14],
        &[2, 0, 0, 0, 6, 0, 0, 0, b'c', b'a', b'n', b'f', b'l', b'y']
    );
    assert_eq!(&rec[72..74], &[0x0a, 0]);
    // A key no list holds is the empty set, not "no guard".
    let k = t.script(
        0,
        &format!("{f} Mod.on('CanTarget', f, {{key = 'missing'}})"),
    );
    let (_, rec) = t.l.filter(0, k, CAN_TARGET);
    assert_eq!(rec[0], 2);
    assert!(rec[72..].iter().all(|&b| b == 0));
    // Not registered.
    assert_eq!(t.l.filter(0, k, UNIT_CREATED).0, 1);
    assert_eq!(t.l.filter(0, 999, CAN_TARGET).0, 1);
    // Bad registrations raise errors a chunk can catch.
    let bad = [
        "'Nope', f",
        "'CanTarget', 1",
        "'CanTarget', f, 'x'",
        "'CanTarget', f, {}",
        "'CanTarget', f, {subjects = {}, key = 'a'}",
        "'CanTarget', f, {subjects = {}, other = 1}",
        "'CanTarget', f, {subjects = 1}",
        "'CanTarget', f, {subjects = {256}}",
        "'CanTarget', f, {subjects = {-1}}",
        "'CanTarget', f, {subjects = {1.5}}",
        "'CanTarget', f, {subjects = {'1'}}",
        "'CanTarget', f, {subjects = {[2] = 1}}",
        "'CanTarget', f, {subjects = {1, x = 2}}",
        "'UnitCreated', f, {subjects = {65536}}",
        "'CanTarget', f, {key = ''}",
        "'CanTarget', f, {key = 'a-b'}",
        "'CanTarget', f, {key = string.rep('a', 65)}",
        "'CanTarget', f, {key = 1}",
        "'CobGetValue', f, {key = 'a'}",
        "'CobSetValue', f, {key = 'a'}",
    ];
    let mut text = format!("{f} local bad = {{}}\n");
    for b in bad {
        text += &format!("if pcall(Mod.on, {b}) then bad[#bad + 1] = [[{b}]] end\n");
    }
    text += "local big = {} for i = 1, 4097 do big[i] = i % 256 end if pcall(Mod.on, 'UnitCreated', f, {subjects = big}) then bad[#bad + 1] = 'big' end\n";
    text += "big[4097] = nil Mod.on('UnitCreated', f, {subjects = big})\n";
    text += "if pcall(Mod.on, 'UnitCreated', f) then bad[#bad + 1] = 'twice' end\n";
    text += "assert(#bad == 0, table.concat(bad, '; '))";
    t.script(0, &text);
    // Mod.on outside a Load raises an error, which fails the handler.
    let late = t.script(
        0,
        "Mod.on('CobSetValue', function() Mod.on('UnitCreated', function() end) end)",
    );
    assert_eq!(t.l.event(0, late, COB_SET_VALUE, &[1, 2, 3]), 1);
    assert_eq!(
        t.l.message(0),
        format!("s{late}.lua:1: Mod.on: only while a script loads")
    );
    // An uncaught one fails the Load and drops the mod.
    assert_eq!(
        t.load(
            0,
            &format!("{f} Mod.on('CanTarget', f, {{subjects = {{300}}}})")
        )
        .1,
        1
    );
    assert!(
        t.l.message(0)
            .ends_with("Mod.on: bad filter (subject out of range for CanTarget)"),
        "{}",
        t.l.message(0)
    );
    assert_eq!(t.l.filter(0, s, CAN_TARGET).0, 1);
}
both!(filters_registered, one(), filters);

fn messages<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    let s = t.script(0, "Mod.on('CobSetValue', function(u, n, v) error(E[v], 0) end)
        E = {'text', 42, 1.5, 3.0, 2^53, {}, true, setmetatable({}, {__tostring = function() Store.write(0, 'ran!') return 'mt' end}),
             string.rep('x', 2000), -0.0, 1/0, -7}");
    let cases = [
        "text",
        "42",
        "1.5",
        "3.0",
        "9.007199254741e+15",
        "(error object is a table value)",
        "(error object is a boolean value)",
        "(error object is a table value)",
        "",
        "-0.0",
        "inf",
        "-7",
    ];
    for (i, want) in cases.iter().enumerate() {
        assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, i as i32 + 1]), 1);
        let (text, n) = t.l.message_in(0, 2048);
        if i == 8 {
            assert_eq!(
                (text.len(), n),
                (1024, 1024),
                "the record keeps the first 1024 bytes"
            );
        } else {
            assert_eq!((text.as_str(), n), (*want, want.len() as i32));
        }
    }
    assert_ne!(&t.l.store_bytes(0)[..4], b"ran!", "no metamethod runs");
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 13]), 1);
    assert_eq!(t.l.message(0), "(error object is a nil value)");
    // A small buffer gets the start; Message writes nothing in the arena.
    assert_eq!(t.l.event(0, s, COB_SET_VALUE, &[0, 0, 1]), 1);
    let before = t.l.arena(0);
    assert_eq!(t.l.message_in(0, 2), ("te".into(), 4));
    assert_eq!(t.l.message_in(0, 0), (String::new(), 4));
    assert!(t.l.arena(0) == before);
}
both!(message_rule, one(), messages);

fn api<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    t.l.set_custom_keys(
        &[
            (16, &[("nottoair", "1"), ("Name", "Big Gun")]),
            (255, &[("z", "9")]),
        ],
        &[(2, &[("canfly", "yes")])],
        3,
    );
    t.l.set_unit(1, 2, 2);
    t.l.set_unit(2, 7, 1 | 4);
    assert_eq!(t.probe(0, "return WeaponDefs[16].custom.nottoair, WeaponDefs[16].custom.Name, WeaponDefs[255].custom.z, next(WeaponDefs[17].custom), WeaponDefs[256], WeaponDefs[-1], WeaponDefs.x, WeaponDefs[16.0].custom.nottoair"),
               "1 Big Gun 9 nil nil nil nil 1");
    assert_eq!(t.probe(0, "return UnitDefs[2].custom.canfly, next(UnitDefs[0].custom), UnitDefs[3], next(UnitDefs), #UnitDefs, WeaponDefs[16] == WeaponDefs[16]"),
               "yes nil nil nil 0 false");
    assert_eq!(t.probe(0, "local c = WeaponDefs[16].custom c.nottoair = 'x' return WeaponDefs[16].custom.nottoair"), "1");
    assert_eq!(
        t.probe(0, "WeaponDefs[16] = 'mine' return WeaponDefs[16]"),
        "mine"
    );
    assert_eq!(t.probe(0, "return Unit.type(1), Unit.flying(1), Unit.type(2), Unit.flying(2), Unit.type(0), Unit.flying(0), Unit.type(299)"),
               "2 true 7 false nil nil nil");
    for bad in [
        "300",
        "-1",
        "1.5",
        "'1'",
        "nil",
        "65880439947374828",
        "1 << 62",
        "math.maxinteger",
        "math.mininteger",
        "(1 << 32) + 1",
        "15339168047368 * 280",
    ] {
        assert!(
            t.probe(0, &format!("return Unit.type({bad})"))
                .ends_with("bad unit number"),
            "{bad}"
        );
        assert!(
            t.probe(0, &format!("return Unit.flying({bad})"))
                .ends_with("bad unit number"),
            "{bad}"
        );
    }
    assert_eq!(
        t.probe(
            0,
            "return Mod.index, Mod.find('b'), Mod.find('a'), Mod.find('zz')"
        ),
        "0 1 0 nil"
    );
    assert_eq!(
        t.probe(
            0,
            "return Mod.setting(1), Mod.setting(2), Mod.setting(3), Mod.setting(0), Mod.setting(4)"
        ),
        "5 -1 1 nil nil"
    );
    assert!(t.probe(0, "return Mod.setting(1.5)").starts_with("error: "));
    assert!(t
        .probe(0, "return Mod.send('x')")
        .ends_with("Mod.send: only in a handler call"));
    assert_eq!(t.probe(0, "return Mod.outcome(1)"), "-1");
    let s = t.script(0, "Mod.on('UnitCreated', function() T = Mod.send('fx') Store.write(0, string.pack('<s4', tostring(Mod.outcome(T)) .. ' ' .. T)) end)");
    t.l.rt.host().log.clear();
    assert_eq!(t.l.event(0, s, UNIT_CREATED, &[1, 2, 3]), 0);
    assert_eq!(
        t.l.rt.host().log,
        vec![
            "Send fx".to_string(),
            "Outcome 1".into(),
            "StoreWrite 0 7".into()
        ]
    );
    assert_eq!(&t.l.store_bytes(0)[..7], b"\x03\x00\x00\x002 1");
    assert_eq!(t.l.rt.host().sent, vec![(0, b"fx".to_vec())]);
    assert_eq!(t.probe(0, "return Mod.outcome(T), Mod.outcome(2)"), "2 -1");
    // Stores: own and others'.
    assert_eq!(
        t.probe(
            0,
            "return Store.size(), Store.size(1), Store.size(2), Store.size(-1)"
        ),
        "65536 100 0 0"
    );
    assert_eq!(t.probe(0, "return Store.write(65530, '123456'), Store.write(65531, '123456'), Store.write(-1, ''), Store.write(1 << 40, 'x')"),
               "true false false false");
    assert_eq!(t.probe(0, "return Store.read(0, 65530, 6), Store.read(0, 65531, 6), Store.read(0, -1, 1), Store.read(0, 0, -1), Store.read(1, 0, 0), Store.read(1, 100, 0), Store.read(1, 101, 0), Store.read(5, 0, 0)"),
               "123456 nil nil nil   nil ");
    for bad in [
        "Store.read('0', 0, 0)",
        "Store.read(0, 0.5, 0)",
        "Store.write(0, 1)",
        "Store.size('x')",
        "Store.load(1.5)",
    ] {
        assert!(
            t.probe(0, &format!("return {bad}")).starts_with("error: "),
            "{bad}"
        );
    }
    assert!(t
        .probe(0, "return Store.write(0.5, 'x')")
        .starts_with("error: "));
}
fn api_mods() -> Vec<ModSpec> {
    vec![
        ModSpec::new("a", 4 * MIB)
            .store(65536)
            .settings(&[5, -1, 1]),
        ModSpec::new("b", MIB).store(100),
    ]
}
both!(script_api, api_mods(), api);

fn other_mod<R: Runtime>(t: T<R>) {
    let mut t = t.started();
    // Each mod has its own state, index and store.
    t.script(1, "Store.write(0, 'from b') X = 'b'");
    t.script(0, "X = 'a'");
    assert_eq!(
        t.probe(0, "return X, Store.read(1, 0, 6), Mod.index"),
        "a from b 0"
    );
    let s = t.script(
        1,
        "Mod.on('UnitCreated', function() Store.write(0, string.pack('<s4', X .. Mod.index)) end)",
    );
    assert_eq!(t.l.event(1, s, UNIT_CREATED, &[1, 2, 3]), 0);
    assert_eq!(&t.l.store_bytes(1)[..6], b"\x02\0\0\0b1");
}
both!(two_mods, two(), other_mod);
