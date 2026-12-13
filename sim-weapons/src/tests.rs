use super::*;
use sim::layout::{damage_table as dt, debris_cache as dc, game, sim_globals, unit_def as ud, weapon_def as wd};

const BASE: u32 = 0x1000;

fn tdf() -> Vec<u8> {
    b"[NOWEAPON]\n{\nID=0;\nname=No Weapon;\nrange=16;\n}\n\
[EMG]\n{\nID=5;\nname=EMG;\nlineofsight=1; turret=1; range=180; reloadtime=0.4; weaponvelocity=600; areaofeffect=8; edgeeffectiveness=0.25;\n\
sprayangle=700; accuracy=100; tolerance=3000; rendertype=1; color=96; weapontimer=1.5; burst=3; burstrate=0.1; paralyzer=0;\n\
[DAMAGE]\n{\ndefault=9;\narmpw=10;\nARMCOM=20;\narmflea=7;\n}\n}\n\
[COMBLAST]\n{\nID=9;\nrange=0;\n[DAMAGE]\n{\ndefault=1200;\n}\nareaofeffect=240; ballistic=1; startvelocity=100; weaponacceleration=90; minbarrelangle=-45;\n}\n\
[DUP]\n{\nID=5;\n}\n[NOID]\n{\nrange=5;\n}\n"
        .to_vec()
}

fn fbi(body: &str) -> Vec<u8> {
    format!("[UNITINFO]\n{{\n{body}\n}}\n").into_bytes()
}

fn sources() -> Sources {
    let mut s = Sources::default();
    s.weapons.push(("weapons/weapons.tdf".into(), tdf()));
    s.units.push((
        "units/ARMCOM.fbi".into(),
        fbi("UnitName=ARMCOM; Category=ARM commander WEAPON NOTAIR; Weapon1=emg; Weapon3=comblast; ExplodeAs=COMBLAST; SelfDestructAs=nothere;\n\
             wpri_badTargetCategory=VTOL; BadTargetCategory=NOTAIR; NoChaseCategory=VTOL;"),
    ));
    s.units.push(("units/armfly.fbi".into(), fbi("UnitName=ARMFLY; Category=ARM VTOL NOTSUB;")));
    s.units.push(("units/armsolar.fbi".into(), fbi("UnitName=ARMSOLAR; Category=ARM NOWEAPON;")));
    s
}

fn units() -> UnitsIn {
    let defs = BASE + 234064 + 49248 + 0x100; // any distinct addresses: the loader only writes inside each record
    let mk = |i: u32, n: &str| UnitIn { index: i, name: n.into(), def_addr: defs + i * ud::SIZE as u32 };
    UnitsIn { units: vec![mk(1, "ARMCOM"), mk(2, "armfly"), mk(3, "ARMSOLAR"), mk(4, "NOFBI")] }
}

struct Fx {
    buf: Vec<u8>,
    game: u32,
    globals: u32,
}

fn run(opts: &WeaponsOptions) -> (Fx, WeaponsReport) {
    let game = BASE;
    let globals = game + 234064;
    let heap_base = globals + 49248;
    let defs_end = heap_base + 0x100 + 5 * ud::SIZE as u32;
    let heap_base = (defs_end + 15) & !15;
    let mut fx = Fx { buf: vec![0u8; (heap_base + 0x40000) as usize], game, globals };
    let mut heap = SimHeap::new(heap_base, 0x40000);
    let rep = {
        let mut mem = Mem::new(&mut fx.buf);
        load_weapons_from(&mut mem, &mut heap, game, globals, BASE, &sources(), &units(), opts).expect("load")
    };
    (fx, rep)
}

#[test]
fn index_is_the_id_key_and_names_are_found() {
    let (mut fx, rep) = run(&WeaponsOptions::default());
    assert_eq!(rep.weapon_index("emg"), Some(5));
    assert_eq!(rep.weapon_index("COMBLAST"), Some(9));
    assert_eq!(rep.weapon_index("NOWEAPON"), Some(0));
    assert_eq!(rep.weapon_index("DUP"), None); // repeated ID 5
    assert_eq!(rep.weapon_index("NOID"), Some(1)); // lowest free index from 1
    assert_eq!(rep.count, 4);
    assert!(rep.warnings.iter().any(|w| w.contains("DUP")));
    let mem = Mem::new(&mut fx.buf);
    let a = rep.weapon_addr(5);
    assert_eq!(a, fx.game + game::WEAPONS as u32 + 5 * 277);
    assert_eq!(mem.cstr(a + wd::NAME as u32), "EMG");
    assert_eq!(mem.r8(a + wd::INDEX as u32), 5);
}

#[test]
fn weapon_fields_use_the_spec_conversions() {
    let (mut fx, rep) = run(&WeaponsOptions::default());
    let mem = Mem::new(&mut fx.buf);
    let a = rep.weapon_addr(5);
    assert_eq!(mem.ri32(a + wd::RANGE as u32), 180);
    assert_eq!(mem.r16(a + wd::RELOAD_TIME as u32), 12); // 0.4 * 30 = 12.000000000000002 -> 12
    assert_eq!(mem.ri32(a + wd::SPEED as u32), (600.0 * 2184.5333333333333) as i32);
    assert_eq!(mem.r16(a + wd::LIFETIME as u32), 45);
    assert_eq!(mem.r16(a + wd::DAMAGE as u32), 9);
    assert_eq!(mem.r16(a + wd::AREA_OF_EFFECT as u32), 8);
    assert_eq!(f32::from_bits(mem.r32(a + wd::EDGE_DAMAGE as u32)), 0.25);
    assert_eq!(f32::from_bits(mem.r32(a + wd::PITCH as u32)), (-11.25f64 * std::f64::consts::PI / 180.0) as f32);
    assert_eq!(mem.r16(a + wd::BURST as u32), 2);
    assert_eq!(mem.r16(a + wd::BURST_RATE as u32), 3);
    assert_eq!(mem.r8(a + wd::SHOT_KIND as u32), 1);
    assert_eq!(mem.r8(a + wd::COLOUR as u32), 96);
    let fl = mem.r32(a + wd::FLAGS as u32);
    assert_eq!(fl, (1 << 0) | (1 << 19));
    assert_ne!(mem.r32(a + wd::FIRE as u32), 0);
    let b = rep.weapon_addr(9);
    assert_eq!(mem.r32(b + wd::FLAGS as u32), 1 << 1);
    assert_eq!(mem.r32(b + wd::FIRE as u32), 0);
    assert_eq!(f32::from_bits(mem.r32(b + wd::PITCH as u32)), (-45.0f64 * std::f64::consts::PI / 180.0) as f32);
    assert_eq!(mem.r16(b + wd::DAMAGE as u32), 1200);
    // a record 0 is a plain zero weapon with range 16
    assert_eq!(mem.ri32(rep.weapon_addr(0) + wd::RANGE as u32), 16);
}

#[test]
fn damage_table_is_sorted_with_linear_names() {
    let (mut fx, rep) = run(&WeaponsOptions::default());
    let mem = Mem::new(&mut fx.buf);
    let a = rep.weapon_addr(5);
    let t = mem.r32(a + wd::TABLE as u32);
    assert_ne!(t, 0);
    let first = mem.r32(t + BASE + dt::V as u32 + 4);
    let last = mem.r32(t + BASE + dt::V as u32 + 8);
    assert_eq!((last - first) / 8, 3);
    let names: Vec<String> = (0..3).map(|k| mem.cstr(mem.r32(first + BASE + k * 8))).collect();
    assert_eq!(names, vec!["ARMCOM", "armflea", "armpw"]);
    assert_eq!(mem.ri32(first + BASE + 4), 20);
    assert_eq!(mem.ri32(first + BASE + 8 + 4), 7);
    // only `default`: no table
    assert_eq!(mem.r32(rep.weapon_addr(9) + wd::TABLE as u32), 0);
    assert_eq!(rep.damage_entries, 3);
}

#[test]
fn unit_references_and_type_sets() {
    let (mut fx, rep) = run(&WeaponsOptions::default());
    let u = units();
    let mem = Mem::new(&mut fx.buf);
    let w0 = fx.game + game::WEAPONS as u32 - BASE;
    let d = u.units[0].def_addr;
    assert_eq!(mem.r32(d + ud::WEAPONS as u32), w0 + 5 * 277);
    assert_eq!(mem.r32(d + ud::WEAPONS as u32 + 4), w0); // no weapon2
    assert_eq!(mem.r32(d + ud::WEAPONS as u32 + 8), w0 + 9 * 277);
    assert_eq!(mem.r32(d + ud::EXPLODEAS as u32), w0 + 9 * 277);
    assert_eq!(mem.r32(d + ud::SELFDESTRUCTAS as u32), w0); // names no record
    assert_ne!(mem.r32(d + ud::FLAGS1 as u32) & 0x10000, 0);
    let uw = rep.unit_weapons("armcom").unwrap();
    assert_eq!(uw.weapons[0].as_deref(), Some("EMG"));
    assert!(uw.weapons[1].is_none() && uw.armed);
    // the unarmed solar collector
    let s = u.units[2].def_addr;
    assert_eq!(mem.r32(s + ud::FLAGS1 as u32) & 0x10000, 0);
    assert_eq!(mem.r32(s + ud::WEAPONS as u32), w0);
    // NoChaseCategory=VTOL holds ARMFLY (type 2) only; weapon 1 bad targets VTOL; weapons 2/3 NOTAIR
    let has = |set: u32, t: u32| mem.r32(set + BASE + 4 * (t >> 5)) & (1 << (t & 31)) != 0;
    let nochase = mem.r32(d + ud::CATEGORIES as u32);
    assert!(has(nochase, 2) && !has(nochase, 1) && !has(nochase, 3));
    let c0 = mem.r32(d + ud::WEAPON_CATEGORIES as u32);
    assert_eq!(c0, nochase); // same words, one shared set
    let c1 = mem.r32(d + ud::WEAPON_CATEGORIES as u32 + 4);
    assert!(has(c1, 1) && !has(c1, 2) && !has(c1, 3));
    // a type with no FBI still gets non-null empty sets
    let n = u.units[3].def_addr;
    assert_ne!(mem.r32(n + ud::CATEGORIES as u32), 0);
    assert!(rep.warnings.iter().any(|w| w.contains("NOFBI")));
}

#[test]
fn debris_arena_is_one_free_block() {
    let (mut fx, rep) = run(&WeaponsOptions::standard());
    let mem = Mem::new(&mut fx.buf);
    let c = fx.globals + sim_globals::G_DEBRIS_MEM_CACHE as u32;
    assert_eq!(mem.r32(c + dc::CAP as u32), 100_000);
    assert_eq!(mem.r32(c + dc::BASE as u32) + BASE, rep.debris_arena);
    assert_eq!(mem.r32(c + dc::CUR as u32), mem.r32(c + dc::BASE as u32));
    assert_eq!(mem.r32(rep.debris_arena + 4), 100_000);
    let (mut fx2, rep2) = run(&WeaponsOptions::default());
    assert_eq!(rep2.debris_arena, 0);
    assert_eq!(Mem::new(&mut fx2.buf).r32(fx2.globals + sim_globals::G_DEBRIS_MEM_CACHE as u32), 0);
}
