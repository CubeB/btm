use super::*;
use sim::layout::{game, movement_class as mc, side_def as sd, sim_globals, unit_def as ud};

const BASE: u32 = 0x1000;

fn fbi(body: &str) -> Vec<u8> {
    format!("[UNITINFO]\n{{\n{body}\n}}\n").into_bytes()
}

fn sources() -> Sources {
    let mut s = Sources::default();
    s.units.push((
        "units/armsolar.fbi".into(),
        fbi("UnitName=ARMSOLAR; Name=Solar Collector; Side=ARM; ObjectName=ARMSOLAR; FootprintX=5; FootprintZ=5;\n\
             BuildCostMetal=155; BuildCostEnergy=0; BuildTime=2606; MaxDamage=1000; EnergyMake=20; EnergyStorage=50;\n\
             SightDistance=240; YardMap=oooooooooooooooooooooooooo; ActivateWhenBuilt=1; onoffable=1;"),
        false,
    ));
    s.units.push((
        "units/ARMCOM.fbi".into(),
        fbi("UnitName=ARMCOM; Name=Arm Commander; Side=ARM; ObjectName=ARMCOM; FootprintX=3; FootprintZ=3; MovementClass=KBOTDS2;\n\
             MaxVelocity=1.2; Acceleration=0.15; BrakeRate=6; TurnRate=1044; MaxDamage=3000; WorkerTime=300;\n\
             BuildCostMetal=2500; BuildCostEnergy=25000; BuildTime=75000; EnergyMake=25; MetalMake=1; MaxSlope=20;\n\
             SightDistance=300; RadarDistance=300; Builder=1; Commander=1; CanMove=1; CanAttack=1; CanGuard=1;"),
        false,
    ));
    s.units.push(("units/bcorcom.fbi".into(), fbi("UnitName=bcorcom; Side=CORE;"), false));
    s.moveinfo = Some(
        b"[CLASS0]\n{\nName=KBOTDS2; FootprintX=2; FootprintZ=2; MaxWaterDepth=12; MinWaterDepth=-10000; MaxSlope=32; BadSlope=16;\n}\n\
          [CLASS1]\n{\nName=TANKDH3; FootprintX=3; FootprintZ=3; MaxWaterDepth=12; MaxSlope=25; BadSlope=12;\n}\n"
            .to_vec(),
    );
    s.sidedata = Some(b"[SIDE0]\n{\nname=Arm;\nnameprefix=ARM;\ncommander=ARMCOM;\n}\n[SIDE1]\n{\nname=Core;\nnameprefix=COR;\ncommander=CORCOM;\n}\n".to_vec());
    s.downloads.push(b"[MENUENTRY1]\n{\nUNITMENU=ARMCOM;\nMENU=2;\nBUTTON=0;\nUNITNAME=ARMSOLAR;\n}\n".to_vec());
    s
}

struct Fixture {
    buf: Vec<u8>,
    game: u32,
    globals: u32,
    heap_base: u32,
}

fn fixture() -> Fixture {
    let game = BASE;
    let globals = game + 234064;
    let heap_base = globals + 49248;
    Fixture { buf: vec![0u8; (heap_base + 0x20000) as usize], game, globals, heap_base }
}

fn run(src: &Sources) -> (Fixture, DefsReport) {
    let mut fx = fixture();
    let mut heap = SimHeap::new(fx.heap_base, 0x20000);
    let opts = DefsOptions { block_base: BASE, strict_definitions: false };
    let rep = {
        let mut mem = Mem::new(&mut fx.buf);
        load_defs_from(&mut mem, &mut heap, fx.game, fx.globals, src, &opts).expect("load")
    };
    (fx, rep)
}

#[test]
fn numbering_sorts_by_name_ignoring_case() {
    let (_fx, rep) = run(&sources());
    assert_eq!(rep.unit_count, 3);
    assert_eq!(rep.unit_index("armcom"), Some(1));
    assert_eq!(rep.unit_index("ARMSOLAR"), Some(2));
    assert_eq!(rep.unit_index("BCORCOM"), Some(3)); // 'a' < 'b' whatever the case of the file
    assert_eq!(rep.unit_index("nothere"), None);
}

#[test]
fn unit_fields_at_layout_offsets() {
    let (mut fx, rep) = run(&sources());
    let mem = Mem::new(&mut fx.buf);
    assert_eq!(mem.r32(fx.game + game::UNIT_DEF_COUNT as u32), 4);
    let defs = mem.r32(fx.game + game::DEFS as u32) + BASE;
    assert_eq!(defs, rep.defs_addr);
    let c = rep.unit_def_addr(rep.unit_index("armcom").unwrap());
    assert_eq!(mem.cstr(c + ud::UNITNAME as u32), "ARMCOM");
    assert_eq!(mem.cstr(c + ud::NAME as u32), "Arm Commander");
    assert_eq!(mem.cstr(c + ud::SIDE as u32), "ARM");
    assert_eq!(mem.ri32(c + ud::MAXVELOCITY as u32), 78643);
    assert_eq!(mem.ri32(c + ud::ACCELERATION as u32), 9830);
    assert_eq!(mem.ri32(c + ud::BRAKERATE as u32), 6 * 65536);
    assert_eq!(mem.r16(c + ud::TURNRATE as u32), 1044);
    assert_eq!(mem.r32(c + ud::MAX_HEALTH as u32), 3000);
    assert_eq!(mem.r16(c + ud::BUILD_RATE as u32), 300);
    assert_eq!(f32::from_bits(mem.r32(c + ud::METAL_COST as u32)), 2500.0);
    assert_eq!(mem.ri32(c + ud::BUILDTIME as u32), 75000);
    // class footprint (2x2) wins over the FBI's 3x3
    assert_eq!(mem.ri16(c + ud::FOOTPRINTX as u32), 2);
    assert_eq!(mem.ri16(c + ud::FOOTPRINTZ as u32), 2);
    assert_eq!(mem.ri16(c + ud::RANGE as u32), 300);
    assert_eq!(mem.ri16(c + ud::MINWATERDEPTH as u32), -10000);
    assert_eq!(mem.r8(c + ud::MOBILE as u32), 1);
    let f1 = mem.r32(c + ud::FLAGS1 as u32);
    assert!(f1 & 0x40 != 0 && f1 & 0x20 != 0 && f1 & 0x800 == 0 && f1 & 0x80_0000 != 0);
    assert!(mem.r32(c + ud::FLAGS2 as u32) & 0x80 != 0);
    // movement class is the block offset of table entry 0
    assert_eq!(mem.r32(c + ud::MOVEMENTCLASS as u32) + BASE, fx.globals + sim_globals::G_MOVEMENT_CLASSES as u32);
    // the commander builds the solar collector
    let ids = mem.r32(c + ud::IDS as u32) + BASE;
    assert_eq!(mem.r32(c + ud::COUNT as u32), 1);
    assert_eq!(mem.r16(ids) as u32, rep.unit_index("armsolar").unwrap());
    // structure: yard map filled to 25 cells, no motion
    let s = rep.unit_def_addr(2);
    assert_eq!(mem.r8(s + ud::MOBILE as u32), 0);
    assert_eq!(mem.ri16(s + ud::FOOTPRINTX as u32), 5);
    let y = mem.r32(s + ud::YARDMAP as u32) + BASE;
    assert!(mem.slice(y, 25).iter().all(|&b| b == 0x2f));
    assert_eq!(f32::from_bits(mem.r32(s + ud::ENERGYMAKE as u32)), 20.0);
    assert!(mem.r32(s + ud::FLAGS1 as u32) & 0x4_0000 != 0);
    assert!(mem.r32(s + ud::FLAGS2 as u32) & 0x4 != 0);
    assert_eq!(mem.ri32(s + ud::MAX_THIS_UNIT as u32), -1);
    // slot 0 stays empty
    assert_eq!(mem.r8(rep.unit_def_addr(0) + ud::UNITNAME as u32), 0);
}

#[test]
fn movement_classes_and_sides() {
    let (mut fx, rep) = run(&sources());
    let mem = Mem::new(&mut fx.buf);
    assert_eq!(rep.movement_classes, 2);
    let t = fx.globals + sim_globals::G_MOVEMENT_CLASSES as u32;
    assert_eq!(mem.ri16(t + mc::FOOTPRINT_X as u32), 2);
    assert_eq!(mem.ri16(t + mc::MAX_WATER_DEPTH as u32), 12);
    assert_eq!(mem.ri16(t + mc::MIN_WATER_DEPTH as u32), -10000);
    assert_eq!(mem.r8(t + mc::MAX_SLOPE as u32), 32);
    assert_eq!(mem.r8(t + mc::BAD_SLOPE as u32), 16);
    assert_eq!(mem.cstr(mem.r32(t + mc::NAME as u32) + BASE), "KBOTDS2");
    let t1 = t + mc::SIZE as u32;
    assert_eq!(mem.ri16(t1 + mc::FOOTPRINT_Z as u32), 3);
    assert_eq!(mem.ri16(t1 + mc::MIN_WATER_DEPTH as u32), -10000); // default
    let s1 = fx.game + game::SIDE_DEFS as u32 + sd::SIZE as u32;
    assert_eq!(mem.cstr(s1 + sd::NAME as u32), "Core");
    assert_eq!(mem.cstr(s1 + sd::NAMEPREFIX as u32), "COR");
    assert_eq!(mem.cstr(s1 + sd::COMMANDER as u32), "CORCOM");
    assert_eq!(rep.sides.len(), 2);
}

#[test]
fn strict_mode_drops_non_retail_files() {
    let mut fx = fixture();
    let mut heap = SimHeap::new(fx.heap_base, 0x20000);
    let mut src = Sources::default();
    let ok = "UnitName=B; Version=3.1; Copyright=Copyright 1997 Humongous Entertainment. All rights reserved.;";
    src.units.push(("units/b.fbi".into(), fbi(ok), false));
    src.units.push(("units/a.fbi".into(), fbi("UnitName=A;"), false)); // default copyright: dropped
    src.units.push(("units/c.fbi".into(), fbi(ok).iter().copied().collect(), true)); // from disk: dropped
    let opts = DefsOptions { block_base: BASE, strict_definitions: true };
    let mut mem = Mem::new(&mut fx.buf);
    let rep = load_defs_from(&mut mem, &mut heap, fx.game, fx.globals, &src, &opts).unwrap();
    assert_eq!(rep.unit_count, 1);
    assert_eq!(rep.unit_index("B"), Some(1));
}
