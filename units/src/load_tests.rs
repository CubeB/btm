//! Tests of the custom keys (specs/units.md, "The custom keys"): \`cargo test --features mods\`, on x86-64 Linux.
//! The module's 32-bit addresses must reach what it reads, so the tests map its memory at fixed low addresses and
//! the crate's host builds are not position-independent (.cargo/config.toml).
extern crate std;
use super::*;
use std::string::String;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, Once};
use std::vec::Vec;

const BLOCK: u32 = 0x0800_0000;
const LOAD: u32 = 0x1010_0000;
const REGION: u32 = 689_569_792;
const SPAN: u32 = 0x0400_0000;
const AREA_AT: u32 = 256;
const AREA_LEN: u32 = 4 * 1024 * 1024;
const GAME: u32 = BLOCK + 0x1000;
const SIMG: u32 = BLOCK + 0x0004_0000;
const DEFS: u32 = BLOCK + 0x0005_0000;
const HEAP: u32 = BLOCK + 0x0010_0000;

extern "C" {
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
}

static LOCK: Mutex<()> = Mutex::new(());
static MAP: Once = Once::new();

fn setup() -> MutexGuard<'static, ()> {
    let g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    MAP.call_once(|| {
        for at in [BLOCK, LOAD, REGION] {
            // MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED_NOREPLACE
            let p = unsafe { mmap(at as *mut u8, SPAN as usize, 3, 0x02 | 0x20 | 0x4000 | 0x10_0000, -1, 0) };
            assert_eq!(p as usize, at as usize, "the test memory at {at:#x} is taken");
        }
    });
    unsafe {
        for at in [BLOCK, LOAD, REGION] {
            core::ptr::write_bytes(at as *mut u8, 0, 0x0080_0000);
        }
        g_modRegion = 0;
    }
    g
}

/// A mod region whose directory has the custom-key area of \`len\` bytes, or only a mod table when \`len\` is 0.
unsafe fn region(len: u32) {
    w32(REGION, 0x524d_5442);
    w32(REGION + 4, 1);
    w32(REGION + 56, 1);
    w32(REGION + 60, 192);
    w32(REGION + 192, if len == 0 { 1 } else { 5 });
    w32(REGION + 196, AREA_AT);
    w32(REGION + 200, if len == 0 { 64 } else { len });
    if len != 0 {
        w32(REGION + AREA_AT, 64);
    }
    g_modRegion = REGION;
}

fn free() -> u32 {
    unsafe { r32(REGION + AREA_AT) }
}

/// The \`UNITINFO\` section of an FBI text, read as the load reads it.
unsafe fn unitinfo(text: &str) -> R {
    let at = LOAD + 0x0070_0000;
    cpy(at as *mut u8, text.as_ptr(), text.len());
    blank_comments(at, text.len() as u32);
    sec(mk(at, at + text.len() as u32), b"UNITINFO")
}

unsafe fn bytes(a: u32, n: u32) -> Vec<u8> {
    sl(a, n).to_vec()
}

/// A list as its pairs, checking its encoding: the NULs, the order and that it lies in the area.
unsafe fn pairs(l: u32) -> Vec<(String, String)> {
    let (lo, hi) = (REGION + AREA_AT, REGION + AREA_AT + AREA_LEN);
    assert!(l >= lo && l < hi && l % 8 == 0);
    let n = r32(l);
    let mut out = Vec::new();
    let mut last: Option<Vec<u8>> = None;
    for i in 0..n {
        let e = l + 4 + 16 * i;
        let (np, nl, vp, vl) = (r32(e), r32(e + 4), r32(e + 8), r32(e + 12));
        for (p, len) in [(np, nl), (vp, vl)] {
            assert!(p >= lo && p + len < hi);
            assert_eq!(r8(p + len), 0, "the NUL after a text");
        }
        let name = bytes(np, nl);
        if let Some(prev) = &last {
            assert!(prev < &name, "names in ascending order");
        }
        last = Some(name.clone());
        out.push((String::from_utf8_lossy(&name).into_owned(), String::from_utf8_lossy(&bytes(vp, vl)).into_owned()));
    }
    out
}

unsafe fn keys_of(text: &str) -> Vec<(String, String)> {
    let a = crate::ckeys::area().unwrap();
    let l = custom_keys(a, unitinfo(text));
    if l == 0 {
        Vec::new()
    } else {
        pairs(l)
    }
}

fn kv(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(k, v)| (String::from(*k), String::from(*v))).collect()
}

#[test]
fn names_are_mapped_to_lower_case_and_language_keys_are_custom() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let got = keys_of("[UNITINFO]{ MyKey=Ab C; FRENCHNAME=Le Char; germandescription=x; Über=1; }");
        assert_eq!(got, kv(&[("frenchname", "Le Char"), ("germandescription", "x"), ("mykey", "Ab C"), ("Über", "1")]));
    }
}

#[test]
fn values_are_raw_text_trimmed_and_comments_are_blanks() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let text = "[UNITINFO]\r\n{\r\n\t  spaced   =  \t a  b = [c] {d}  \t;\r\n num=007.50;\r\n note = a /* c */ b; // gone\r\n my/*x*/key = 1;\r\n}";
        let got = keys_of(text);
        assert_eq!(
            got,
            kv(&[("my     key", "1"), ("note", "a         b"), ("num", "007.50"), ("spaced", "a  b = [c] {d}")])
        );
    }
}

#[test]
fn an_empty_value_is_kept() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        assert_eq!(keys_of("[UNITINFO]{ empty=; blank =   ; }"), kv(&[("blank", ""), ("empty", "")]));
    }
}

#[test]
fn a_repeated_name_keeps_the_last_value() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let got = keys_of("[UNITINFO]{ dup=1; other=x; DUP=2; Dup=3; other=y; }");
        assert_eq!(got, kv(&[("dup", "3"), ("other", "y")]));
    }
}

#[test]
fn known_keys_and_nested_sections_are_not_custom() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let text = "[UNITINFO]{ UnitName=ARMA; BUILDCOSTENERGY=5; footprintx=2; WEAPON1=gun; Category=A B; canreclamate=1; \
                    standingmoveorder=1; frenchname=x; [SUB]{ inner=1; } yardmap=oo; }";
        assert_eq!(keys_of(text), kv(&[("frenchname", "x")]));
    }
}

#[test]
fn a_section_with_no_custom_key_has_no_list_and_allocates_nothing() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let a = crate::ckeys::area().unwrap();
        assert_eq!(custom_keys(a, unitinfo("[UNITINFO]{ name=Tank; [X]{ y=1; } }")), 0);
        assert_eq!(free(), 64);
    }
}

#[test]
fn names_sort_as_unsigned_bytes_with_a_prefix_first() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let got = keys_of("[UNITINFO]{ b=1; ab=2; a=3; a_=4; Z9=5; ~=6; é=7; a0=8; }");
        let names: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(names, ["a", "a0", "a_", "ab", "b", "z9", "~", "é"]);
    }
}

#[test]
fn the_list_is_one_allocation_then_a_copy_of_each_text() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let a = crate::ckeys::area().unwrap();
        let l = custom_keys(a, unitinfo("[UNITINFO]{ zz=12345; AA=x; }"));
        let base = REGION + AREA_AT;
        assert_eq!(l, base + 64);
        assert_eq!(r32(l), 2);
        // the list (4 + 32), then "zz", "12345", "aa", "x", each with its NUL and at a multiple of 8
        let (zz, v1, aa, v2) = (l + 40, l + 48, l + 56, l + 64);
        assert_eq!([r32(l + 4), r32(l + 8), r32(l + 12), r32(l + 16)], [aa, 2, v2, 1]);
        assert_eq!([r32(l + 20), r32(l + 24), r32(l + 28), r32(l + 32)], [zz, 2, v1, 5]);
        assert_eq!(bytes(aa, 3), b"aa\0");
        assert_eq!(bytes(v1, 6), b"12345\0");
        assert_eq!(free(), v2 + 2 - base);
    }
}

#[test]
fn the_table_has_a_count_and_a_word_per_type_and_its_address_is_in_the_header() {
    let _g = setup();
    unsafe {
        region(AREA_LEN);
        let a = crate::ckeys::area().unwrap();
        let t = a.table(UNIT_CUSTOM_KEYS, 279);
        assert_eq!(r32(REGION + 48), t);
        assert_eq!(r32(REGION + 52), 0);
        assert_eq!(r32(t), 279);
        assert!((1..=279).all(|k| r32(t + 4 * k) == 0));
        assert_eq!(free(), 64 + 4 + 4 * 279);
        a.set(t, 7, 0x1234);
        assert_eq!(r32(t + 4 * 8), 0x1234);
    }
}

#[test]
fn no_area_without_a_region_or_without_its_directory_entry() {
    let _g = setup();
    unsafe {
        assert!(crate::ckeys::area().is_none());
        region(0);
        assert!(crate::ckeys::area().is_none());
    }
}

#[test]
#[should_panic(expected = "the custom-key area is full")]
fn an_allocation_that_does_not_fit_is_fatal() {
    let _g = setup();
    unsafe {
        region(128);
        let a = crate::ckeys::area().unwrap();
        a.alloc(64);
        a.alloc(1);
    }
}

/// The keys the spec says are not custom: the FBI rules' table, the flags table and the list of the custom-key
/// paragraph.
fn spec_keys() -> Vec<String> {
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../specs/units.md")).unwrap();
    let between = |from: &str, to: &str| -> String {
        let s = &spec[spec.find(from).unwrap()..];
        String::from(&s[..s.find(to).unwrap()])
    };
    let ticked = |s: &str| -> Vec<String> { s.split('\x60').skip(1).step_by(2).map(String::from).collect() };
    let mut keys = Vec::new();
    for row in between("**The FBI rules.**", "The module makes no read").lines().filter(|l| l.starts_with("| \x60")) {
        keys.extend(ticked(row.split('|').nth(2).unwrap()));
    }
    for row in between("**The flags.**", "Bits 22 and 23").lines().filter(|l| l.starts_with('|')) {
        if let Some(cell) = row.split('|').nth(3) {
            keys.extend(ticked(cell).into_iter().take(1));
        }
    }
    keys.extend(ticked(&between("of the flags table, \x60", "whether or not the type reads them")));
    keys.iter().map(|k| k.to_ascii_lowercase()).collect()
}

#[test]
fn the_known_keys_are_the_spec_s() {
    let mut spec = spec_keys();
    spec.sort();
    spec.dedup();
    let mut ours: Vec<String> = KNOWN.iter().map(|k| String::from_utf8_lossy(k).to_ascii_lowercase()).collect();
    let mut p = 0;
    while FBI_T[p] != 0 {
        let end = p + 3 + FBI_T[p + 3..].iter().position(|&c| c == 0).unwrap();
        ours.push(String::from_utf8_lossy(&FBI_T[p + 3..end]).to_ascii_lowercase());
        p = end + 1;
    }
    ours.sort();
    ours.dedup();
    assert!(spec.len() > 100);
    assert_eq!(ours, spec);
}

// ---------------------------------------------------------------- a whole load, with and without the area

static FILES: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());
static LOADS: Mutex<Vec<(i32, u32)>> = Mutex::new(Vec::new());
static LOAD_NEXT: AtomicU32 = AtomicU32::new(0);
static HEAP_NEXT: AtomicU32 = AtomicU32::new(0);

fn bump(next: &AtomicU32, n: i32) -> u32 {
    next.fetch_add((n as u32 + 7) & !7, Relaxed)
}

unsafe fn path(p: u32) -> String {
    String::from_utf8_lossy(cs(p, 300)).to_ascii_lowercase()
}
unsafe fn file(p: u32) -> Option<Vec<u8>> {
    let p = path(p);
    FILES.lock().unwrap().iter().find(|(n, _)| *n == p).map(|(_, b)| b.clone())
}

#[no_mangle]
extern "C" fn LengthByName(p: u32) -> i32 {
    unsafe { file(p).map_or(0, |b| b.len() as i32) }
}
#[no_mangle]
extern "C" fn ReadAt(p: u32, buf: u32, from: i32, size: i32) -> u32 {
    unsafe {
        let b = file(p).unwrap();
        cpy(buf as *mut u8, b.as_ptr().add(from as usize), size as usize);
        size as u32
    }
}
#[no_mangle]
extern "C" fn LoadAlloc(n: i32) -> u32 {
    let a = bump(&LOAD_NEXT, n);
    LOADS.lock().unwrap().push((n, a));
    a
}
#[no_mangle]
extern "C" fn SimAllocTagged(_tag: u32, n: i32) -> u32 {
    bump(&HEAP_NEXT, n)
}
#[no_mangle]
extern "C" fn MissionTypeFromName(_t: u32) -> i32 {
    0
}
#[no_mangle]
extern "C" fn FindOrLoadFeatureType(_t: u32) -> i32 {
    0
}
#[no_mangle]
extern "C" fn FindWeaponByName(_t: u32) -> u32 {
    0
}
#[no_mangle]
extern "C" fn LoadScript(_ty: u32, _p: u32) -> i32 {
    0
}

const NAMES: [&str; 4] = ["ARMB", "NOFBI", "ARMA", "CORC"];

unsafe fn game_state() {
    *FILES.lock().unwrap() = [
        ("gamedata\\moveinfo.tdf", "[CLASS0]{ name=TANKSH2; footprintx=2; footprintz=2; maxslope=15; }"),
        ("gamedata\\sound.tdf", "[ARM_TANK]{ select1=x; }"),
        ("units\\arma.fbi", "[UNITINFO]{ unitname=ARMA; name=Tank; frenchname=Char; maxdamage=300; my_power=9000 ; bmcode=1; }"),
        ("units\\armb.fbi", "[UNITINFO]{ unitname=ARMB; category=ARM LEVEL1; bmcode=0; footprintx=2; footprintz=1; YardMap=oo; }"),
        ("units\\corc.fbi", "[UNITINFO]{ unitname=CORC; Tag=a; tag=b; [x]{ nested=1; } empty=; }"),
    ]
    .iter()
    .map(|(n, t)| (String::from(*n), t.as_bytes().to_vec()))
    .collect();
    LOADS.lock().unwrap().clear();
    LOAD_NEXT.store(LOAD + 0x100, Relaxed);
    HEAP_NEXT.store(HEAP, Relaxed);
    g_blockBase = BLOCK;
    g_game = GAME;
    g_simGlobals = SIMG;
    w32(GAME + G_DEFS, DEFS - BLOCK);
    w32(GAME + G_DEFCOUNT, 1 + NAMES.len() as u32);
    for (i, n) in NAMES.iter().enumerate() {
        let d = DEFS + D_SIZE * (i as u32 + 1);
        cpy((d + D_NAME) as *mut u8, n.as_ptr(), n.len());
        w32(d + D_FLAGS1, 0x0080_0000);
    }
}

/// The load's imports of LoadAlloc, and the block and the load region after it.
unsafe fn load(mods: u32) -> (Vec<(i32, u32)>, Vec<u8>, Vec<u8>) {
    for at in [BLOCK, LOAD, REGION] {
        core::ptr::write_bytes(at as *mut u8, 0, 0x0080_0000);
    }
    g_modRegion = 0;
    if mods != !0 {
        region(mods);
    }
    game_state();
    InitUnitCategories();
    LoadUnitTypes();
    let loads = LOADS.lock().unwrap().clone();
    (loads, bytes(BLOCK, 0x0020_0000), bytes(LOAD, LOAD_NEXT.load(Relaxed) - LOAD))
}

#[test]
fn a_load_keeps_every_load_region_address_with_or_without_the_area() {
    let _g = setup();
    unsafe {
        let base = load(!0);
        let none = load(0);
        assert!(bytes(REGION, 0x1000).iter().skip(256).all(|&b| b == 0));
        assert_eq!(r32(REGION + 48), 0);
        let kept = load(AREA_LEN);
        assert!(!base.0.is_empty());
        assert!(base == none, "a region with no area changes the load");
        assert!(base == kept, "the custom keys change the load");

        let t = r32(REGION + 48);
        // sorted: ARMA, ARMB, CORC, NOFBI (no file)
        assert_eq!(r32(t), 5);
        assert_eq!(r32(t + 4), 0);
        assert_eq!(pairs(r32(t + 8)), kv(&[("frenchname", "Char"), ("my_power", "9000")]));
        assert_eq!(r32(t + 12), 0);
        assert_eq!(pairs(r32(t + 16)), kv(&[("empty", ""), ("tag", "b")]));
        assert_eq!(r32(t + 20), 0);
        assert_eq!(r32(REGION + 52), 0);
    }
}

/// The value of a field as `find` reads it from the text and as `fld` does with the section's list, for every key.
unsafe fn same_fields(text: &str, keys: &[&str]) -> usize {
    let s = unitinfo(text);
    index(s);
    let listed = IDX_OF.0 == s.0 && s.a() != 0;
    let mut found = 0;
    for key in keys {
        let want = find(s, 1, key.as_bytes());
        assert!(fld(s, key.as_bytes()).0 == want.0, "{key} in {text}");
        found += (want.0 != 0) as usize;
    }
    // another section of the same text is read as it is
    let other = mk(s.a(), s.a().max(s.b().wrapping_sub(1)));
    assert!(fld(other, b"a").0 == find(other, 1, b"a").0);
    IDX_OF = NOR;
    if listed { found } else { usize::MAX }
}

#[test]
fn a_listed_section_answers_as_its_text_does() {
    let _g = setup();
    unsafe {
        let keys = ["a", "A", "b", "", "a b", "name", "NAME", "x", "sub", "]", "none"];
        assert_eq!(same_fields("[UNITINFO]{a=1;b=2;A = 3 ;name=;}", &keys), 5);
        assert_eq!(same_fields("[UNITINFO]{a=1;[sub]{a=2;x=9;}b=4;}", &keys), 3);
        // a body that ends early: no value's end, a section with no body, a stray brace
        assert_eq!(same_fields("[UNITINFO]{a=1;b=2", &keys), 2);
        assert_eq!(same_fields("[UNITINFO]{a=1;[sub] b=2;x=3;}", &keys), 2);
        assert_eq!(same_fields("[UNITINFO]{a=1;}x=3;}", &keys), 2);
        assert_eq!(same_fields("[UNITINFO]{=5; a b =6;}", &keys), 2);
        // any texts of these pieces
        let parts = ["a", "b", "x", "name", "=", "=", ";", ";", "{", "}", "[", "]", "[sub]{", " ", "\n", "1", "// a=7;\n", "/* b=8; */"];
        let mut seed = 1u64;
        for _ in 0..20_000 {
            let mut text = String::from("[UNITINFO]{");
            for _ in 0..seed % 40 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                text.push_str(parts[(seed >> 33) as usize % parts.len()]);
            }
            seed = seed.wrapping_add(12_345);
            same_fields(&text, &keys);
        }
        // more fields than the list holds: read from the text
        let mut long = String::from("[UNITINFO]{");
        for i in 0..256 {
            long.push_str(&std::format!("k{i}={i};"));
        }
        assert_eq!(same_fields(&std::format!("{long}}}"), &["k0", "k255"]), 2);
        assert_eq!(same_fields(&std::format!("{long}a=1;}}"), &["k0", "k255", "a"]), usize::MAX);
    }
}
