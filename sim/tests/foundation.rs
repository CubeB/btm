use sim::alloc::SimHeap;
use sim::layout::*;
use sim::mem::Mem;

#[test]
fn layout_matches_units_module() {
    // constants from units/src/lib.rs
    assert_eq!(game::DEFS, 82843);
    assert_eq!(game::UNITS, 82775);
    assert_eq!(game::UNITS_END, 82779);
    assert_eq!(game::TICKS, 232007);
    assert_eq!(game::PLAYERS, 7011);
    assert_eq!(game::SIZE, 234062);
    assert!(class_word("DefeatAllUnitsKilled", Some("UnitScanVisitor")).is_some());
}

#[test]
fn manifest_ok() {
    let m = sim::manifest::manifest();
    assert_eq!(m.modules.len(), 16);
    assert_eq!(m.memory_pages, 6426);
    assert_eq!(m.block_base, 1048576);
    assert_eq!(m.module("wind_meteors").unwrap().publishes.get("80"), Some(&36));
    assert!(m.module("features").unwrap().is_engine_slot("LoadFeatures"));
}

#[test]
fn routes_ok() {
    let r = sim::routes::routes();
    assert_eq!(r.len(), 184); // 185 lines incl. header
    assert_eq!(r[0].publisher, "units");
    assert_eq!(r[0].kind, "ECONOMY_RESET");
    assert_eq!(r[0].subscriber, "economy");
}

#[test]
fn alloc_works() {
    let mut buf = vec![0xAAu8; 4096];
    let mut mem = Mem::new(&mut buf);
    let mut h = SimHeap::new(1024, 1024);
    let a = h.alloc(&mut mem, 10);
    assert_eq!(a, 1024);
    assert!(mem.slice(a, 16).iter().all(|&b| b == 0), "zero fill");
    mem.w32(a, 0x1234_5678);
    let b = h.alloc(&mut mem, 1);
    assert_eq!(b, 1024 + 16);
    h.free(&mut mem, a);
    let c = h.alloc(&mut mem, 16); // reuses a
    assert_eq!(c, a);
    assert_eq!(mem.r32(c), 0, "reused chunk zeroed");
    mem.w8(c, 7);
    let d = h.realloc(&mut mem, c, 40);
    assert_ne!(d, 0);
    assert_eq!(mem.r8(d), 7);
    assert_eq!(h.alloc(&mut mem, 100_000), 0);
    mem.write_cstr(2000, "hi\u{e9}", 8);
    assert_eq!(mem.cstr(2000), "hi\u{e9}");
}

#[test]
#[should_panic(expected = "0xfffff0")]
fn oob_panics() {
    let mut buf = vec![0u8; 16];
    let mem = Mem::new(&mut buf);
    mem.r32(0xfffff0);
}
