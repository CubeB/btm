use super::*;
use files::three_do::ThreeDo;
use sim::layout::unit_def as ud;

fn w32(b: &mut Vec<u8>, at: usize, v: i32) {
    if b.len() < at + 4 {
        b.resize(at + 4, 0);
    }
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}
fn r32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

/// root "base" (3 vertices, 1 textured face, child "turret"), the child has no geometry.
pub fn tiny_3do() -> Vec<u8> {
    let mut b = vec![0u8; 190];
    // root at 0
    w32(&mut b, 0, 1);
    w32(&mut b, 4, 3);
    w32(&mut b, 8, 1);
    w32(&mut b, 16, 100); // translation
    w32(&mut b, 20, 200);
    w32(&mut b, 24, 300);
    w32(&mut b, 28, 178); // name "base"
    w32(&mut b, 36, 104); // vertices
    w32(&mut b, 40, 140); // faces
    w32(&mut b, 44, 0);
    w32(&mut b, 48, 52); // child
    // child at 52
    w32(&mut b, 52, 1);
    w32(&mut b, 52 + 28, 183); // "turret"
    // vertices
    for (i, v) in [(1, 2, 3), (4, 5, 6), (7, 8, 9)].iter().enumerate() {
        w32(&mut b, 104 + 12 * i, v.0);
        w32(&mut b, 108 + 12 * i, v.1);
        w32(&mut b, 112 + 12 * i, v.2);
    }
    // face: color 5, 3 vertices, indices at 172, texture "tx" at 190
    w32(&mut b, 140, 5);
    w32(&mut b, 144, 3);
    w32(&mut b, 152, 172);
    w32(&mut b, 156, 190);
    b[172..178].copy_from_slice(&[0, 0, 1, 0, 2, 0]);
    b[178..183].copy_from_slice(b"base\0");
    b[183..190].copy_from_slice(b"turret\0");
    b.extend_from_slice(b"tx\0");
    b
}

/// 2 scripts "Create", "Foo", 2 pieces "base", "turret", 3 code words, 1 static.
pub fn tiny_cob() -> Vec<u8> {
    let mut b = vec![0u8; 44];
    for (i, v) in [4, 2, 2, 3, 1, 0, 44, 52, 60, 68, 0].iter().enumerate() {
        w32(&mut b, 4 * i, *v);
    }
    w32(&mut b, 44, 0);
    w32(&mut b, 48, 2);
    w32(&mut b, 52, 80);
    w32(&mut b, 56, 87);
    w32(&mut b, 60, 91);
    w32(&mut b, 64, 96);
    w32(&mut b, 68, 10);
    w32(&mut b, 72, 20);
    w32(&mut b, 76, 30);
    b.extend_from_slice(b"Create\0Foo\0base\0turret\0");
    b
}

#[test]
fn model_layout() {
    let m = ThreeDo::parse(&tiny_3do()).expect("parse");
    let base = 0x1010_0000u32;
    let b = build_model(&m, base);
    assert_eq!(b.len() as u32, model_size(&m));
    // node 0: the root
    assert_eq!(r32(&b, 0), 0); // state
    assert_eq!(r32(&b, 4), 3); // vertex count
    assert_eq!(r32(&b, 8), 1); // face count
    assert_eq!(r32(&b, 12), 0); // first face
    assert_eq!(r32(&b, 16) as i32, -100); // box x mirrored
    assert_eq!(r32(&b, 20) as i32, 200);
    assert_eq!(r32(&b, 24) as i32, -300); // box z mirrored
    assert_eq!(r32(&b, 44), 0); // sibling
    assert_eq!(r32(&b, 48), base + 52); // child
    assert_eq!(r32(&b, 52 + 12), u32::MAX); // the child has no faces: -1
    assert_eq!(r32(&b, 52 + 48), 0);
    // vertices (x, z negated)
    let v = (r32(&b, 36) - base) as usize;
    assert_eq!(v, 104);
    assert_eq!((r32(&b, v) as i32, r32(&b, v + 4) as i32, r32(&b, v + 8) as i32), (-1, 2, -3));
    assert_eq!(r32(&b, v + 12 + 8) as i32, -6);
    // face
    let f = (r32(&b, 40) - base) as usize;
    assert_eq!(f, 104 + 36);
    assert_eq!(r32(&b, f), 5);
    assert_eq!(r32(&b, f + 4), 3);
    let ix = (r32(&b, f + 12) - base) as usize;
    assert_eq!(&b[ix..ix + 6], &[0, 0, 1, 0, 2, 0]);
    assert_eq!(r32(&b, f + 28) & 1, 1);
    let t = (r32(&b, f + 16) - base) as usize;
    assert_eq!(&b[t..t + 3], b"tx\0");
    // names
    let n = (r32(&b, 28) - base) as usize;
    assert_eq!(&b[n..n + 5], b"base\0");
    let n = (r32(&b, 52 + 28) - base) as usize;
    assert_eq!(&b[n..n + 7], b"turret\0");
}

#[test]
fn script_layout() {
    let p = Program::load(&tiny_cob()).expect("cob");
    let base = 0x1020_0000u32;
    let b = build_script(&p, base);
    assert_eq!(b.len() as u32, script_size(&p));
    assert_eq!(r32(&b, 0), 4);
    assert_eq!(r32(&b, 4), 2); // scripts
    assert_eq!(r32(&b, 8), 2); // pieces
    assert_eq!(r32(&b, 12), 3); // code words
    assert_eq!(r32(&b, 16), 1); // statics
    assert_eq!(r32(&b, 20), 0); // pairs
    assert_eq!(r32(&b, 24), base + 44);
    assert_eq!(r32(&b, 28), base + 52);
    assert_eq!(r32(&b, 32), base + 60);
    assert_eq!(r32(&b, 36), base + 68);
    assert_eq!(r32(&b, 44), 0);
    assert_eq!(r32(&b, 48), 2);
    let s = (r32(&b, 52) - base) as usize;
    assert_eq!(&b[s..s + 7], b"Create\0");
    let s = (r32(&b, 60 + 4) - base) as usize;
    assert_eq!(&b[s..s + 7], b"turret\0");
    assert_eq!((r32(&b, 68), r32(&b, 72), r32(&b, 76)), (10, 20, 30));
}

#[test]
fn def_fields() {
    let mut raw = vec![0u8; 1024];
    let mut m = Mem::new(&mut raw);
    m.w16(ud::FOOTPRINTX as u32, 2);
    m.w16(ud::FOOTPRINTZ as u32, 2);
    write_def_fields(&mut m, 0, &ModelInfo { pieces: 2, top: 1021590 }, Some(7));
    assert_eq!(m.ri32(ud::MODEL_MIN_X as u32), -1048576);
    assert_eq!(m.ri32(ud::MODEL_MAX_Z as u32), 1048576);
    assert_eq!(m.ri32(ud::MODEL_MAX_Y as u32), 1021590);
    assert_eq!(m.r32(ud::SCRIPT_CHECKSUM as u32), 7);
}

#[test]
fn load_from_directory() {
    let dir = std::env::temp_dir().join(format!("sim-loaddata-test-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("objects3d")).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("objects3d/tiny.3do"), tiny_3do()).unwrap();
    std::fs::write(dir.join("objects3d/noscript.3do"), tiny_3do()).unwrap();
    std::fs::write(dir.join("scripts/tiny.cob"), tiny_cob()).unwrap();
    let mut fs = Fs::new();
    fs.mount_game_directory(&dir).expect("mount");
    // memory: [0x1000 defs (3 units x 585) ][0x2000 types][0x10000 load region]
    let mut raw = vec![0u8; 0x20000];
    let mut m = Mem::new(&mut raw);
    let mk = |i: u32, u: &str, o: &str| UnitRef {
        type_index: i,
        unit_name: u.into(),
        object_name: o.into(),
        def_addr: 0x1000 + i * ud::SIZE as u32,
        type_entry_addr: 0x8000 + 4 * i,
    };
    let units = vec![mk(1, "tiny", "tiny"), mk(2, "noscript", "noscript"), mk(3, "ghost", "ghost")];
    for u in &units {
        m.w16(u.def_addr + ud::FOOTPRINTX as u32, 1);
        m.w16(u.def_addr + ud::FOOTPRINTZ as u32, 1);
    }
    let r = load_unit_data(&mut m, 0x10000, 0x10000, 0x10100, 0, &fs, &units).expect("load");
    assert_eq!(r.units[0].status, UnitStatus::Ok);
    assert_eq!(r.units[1].status, UnitStatus::OkNoScript);
    assert_eq!(r.units[2].status, UnitStatus::MissingModel);
    assert_eq!(r.units[0].model_pieces, 2);
    assert_eq!(r.units[0].script_pieces, 2);
    assert_eq!(m.r32(units[0].type_entry_addr), r.units[0].model_addr);
    assert_eq!(m.r32(units[0].def_addr + ud::DATA as u32), r.units[0].script_addr);
    assert_ne!(r.units[0].script_addr, 0);
    assert_eq!(m.r32(units[1].def_addr + ud::DATA as u32), 0);
    assert_ne!(m.r32(units[1].type_entry_addr), 0);
    assert_eq!(m.r32(units[2].type_entry_addr), 0);
    assert_eq!(r.overflow, 0);
    assert_eq!(r.next_free, 0x10100 + r.bytes_used);
    // a subset
    let o = LoadOptions { only: Some(vec!["NOSCRIPT".into()]), ..Default::default() };
    let r2 = load_unit_data_with(&mut m, 0x10000, 0x10000, 0x10100, 0, &fs, &units, &o).unwrap();
    assert_eq!(r2.units[0].status, UnitStatus::Skipped);
    assert_eq!(r2.units[1].status, UnitStatus::OkNoScript);
    // a region too small: the first fits (about 1 KB), the second does not
    let r3 = load_unit_data(&mut m, 0x10000, 0x100 + 450, 0x10100, 0, &fs, &units).unwrap();
    assert_eq!(r3.units[1].status, UnitStatus::NoRoom);
    assert!(r3.overflow > 0);
    let _ = std::fs::remove_dir_all(&dir);
}
