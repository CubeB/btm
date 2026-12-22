//! Tests of the custom keys (specs/weapons.md, "The custom keys"): \`cargo test --features mods\`, on x86-64 Linux.
//! The module's 32-bit addresses must reach what it reads, so the tests map its memory at fixed low addresses (the load
//! data where the module expects it), run the load on a stack mapped there too, and the crate's host builds are not
//! position-independent (.cargo/config.toml).
extern crate std;
use super::*;
use std::string::String;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, Once};
use std::vec::Vec;

const BLOCK: u32 = 0x0800_0000;
const REGION: u32 = 689_569_792;
const SPAN: u32 = 0x0400_0000;
const AREA_AT: u32 = 256;
const AREA_LEN: u32 = 4 * 1024 * 1024;
const GAME: u32 = BLOCK + 0x1000;
const HEAP: u32 = BLOCK + 0x0010_0000;
const STACK: u32 = BLOCK + 0x0300_0000;
const STACK_LEN: u32 = 0x0010_0000;

extern "C" {
    fn mmap(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
    fn pthread_attr_init(a: *mut [u64; 8]) -> i32;
    fn pthread_attr_setstack(a: *mut [u64; 8], stack: *mut u8, size: usize) -> i32;
    fn pthread_create(t: *mut u64, a: *const [u64; 8], f: extern "C" fn(*mut u8) -> *mut u8, arg: *mut u8) -> i32;
    fn pthread_join(t: u64, ret: *mut *mut u8) -> i32;
}

static LOCK: Mutex<()> = Mutex::new(());
static MAP: Once = Once::new();

fn setup() -> MutexGuard<'static, ()> {
    let g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    MAP.call_once(|| {
        for at in [BLOCK, CLASS_WORDS, REGION] {
            // MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED_NOREPLACE
            let p = unsafe { mmap(at as *mut u8, SPAN as usize, 3, 0x02 | 0x20 | 0x4000 | 0x10_0000, -1, 0) };
            assert_eq!(p as usize, at as usize, "the test memory at {at:#x} is taken");
        }
    });
    g
}

extern "C" fn trampoline(f: *mut u8) -> *mut u8 {
    let f: fn() = unsafe { core::mem::transmute(f) };
    let ok = std::panic::catch_unwind(f).is_ok();
    ok as usize as *mut u8
}

/// Runs \`f\` on a stack below 4 GiB, where the load's locals must be for the addresses it passes to its imports.
fn on_low_stack(f: fn()) {
    unsafe {
        let mut attr = [0u64; 8];
        let mut t = 0u64;
        let mut ret = core::ptr::null_mut();
        assert_eq!(pthread_attr_init(&mut attr), 0);
        assert_eq!(pthread_attr_setstack(&mut attr, STACK as *mut u8, STACK_LEN as usize), 0);
        assert_eq!(pthread_create(&mut t, &attr, trampoline, f as *mut u8), 0);
        assert_eq!(pthread_join(t, &mut ret), 0);
        assert!(!ret.is_null(), "the load panicked");
    }
}

unsafe fn rd(a: u32) -> u32 {
    core::ptr::read_unaligned(a as *const u32)
}
unsafe fn wr(a: u32, v: u32) {
    core::ptr::write_unaligned(a as *mut u32, v)
}
unsafe fn bytes(a: u32, n: u32) -> Vec<u8> {
    core::slice::from_raw_parts(a as *const u8, n as usize).to_vec()
}

/// A mod region whose directory has the custom-key area of \`len\` bytes, or only a mod table when \`len\` is 0.
unsafe fn region(len: u32) {
    wr(REGION, 0x524d_5442);
    wr(REGION + 4, 1);
    wr(REGION + 56, 1);
    wr(REGION + 60, 192);
    wr(REGION + 192, if len == 0 { 1 } else { 5 });
    wr(REGION + 196, AREA_AT);
    wr(REGION + 200, if len == 0 { 64 } else { len });
    if len != 0 {
        wr(REGION + AREA_AT, 64);
    }
    crate::g_modRegion = REGION;
}

/// A list as its pairs, checking its encoding: the NULs, the order and that it lies in the area.
unsafe fn pairs(l: u32) -> Vec<(String, String)> {
    let (lo, hi) = (REGION + AREA_AT, REGION + AREA_AT + AREA_LEN);
    assert!(l >= lo && l < hi && l % 8 == 0);
    let mut out = Vec::new();
    let mut last: Option<Vec<u8>> = None;
    for i in 0..rd(l) {
        let e = l + 4 + 16 * i;
        let (np, nl, vp, vl) = (rd(e), rd(e + 4), rd(e + 8), rd(e + 12));
        for (p, len) in [(np, nl), (vp, vl)] {
            assert!(p >= lo && p + len < hi);
            assert_eq!(bytes(p + len, 1), [0], "the NUL after a text");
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

fn kv(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(k, v)| (String::from(*k), String::from(*v))).collect()
}

// ---------------------------------------------------------------- the services the load imports

static FILES: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());
static LOADS: Mutex<Vec<(i32, u32)>> = Mutex::new(Vec::new());
static LOAD_NEXT: AtomicU32 = AtomicU32::new(0);
static HEAP_NEXT: AtomicU32 = AtomicU32::new(0);
static FOUND: AtomicUsize = AtomicUsize::new(0);

fn bump(next: &AtomicU32, n: i32) -> u32 {
    next.fetch_add((n as u32 + 7) & !7, Relaxed)
}

unsafe fn path(p: u32) -> String {
    String::from_utf8_lossy(cstr(p)).to_ascii_lowercase()
}
unsafe fn file(p: u32) -> Option<Vec<u8>> {
    let p = path(p);
    FILES.lock().unwrap().iter().find(|(n, _)| *n == p).map(|(_, b)| b.clone())
}
unsafe fn weapon_file(fd: u32) -> i32 {
    let files = FILES.lock().unwrap();
    let Some((name, _)) = files.iter().filter(|(n, _)| n.starts_with("weapons\\")).nth(FOUND.fetch_add(1, Relaxed)) else {
        return -1;
    };
    let name = &name.as_bytes()[8..];
    core::ptr::write_bytes(fd as *mut u8, 0, 280);
    core::ptr::copy(name.as_ptr(), (fd + 20) as *mut u8, name.len());
    0
}

#[no_mangle]
extern "C" fn FindFirst(_pattern: u32, fd: u32, _state: i32, _recursive: i32) -> i32 {
    unsafe {
        FOUND.store(0, Relaxed);
        if weapon_file(fd) < 0 {
            -1
        } else {
            7
        }
    }
}
#[no_mangle]
extern "C" fn FindNext(_h: i32, fd: u32) -> i32 {
    unsafe { weapon_file(fd) }
}
#[no_mangle]
extern "C" fn FindClose(_h: i32) -> i32 {
    0
}
#[no_mangle]
extern "C" fn LengthByName(p: u32) -> i32 {
    unsafe { file(p).map_or(0, |b| b.len() as i32) }
}
#[no_mangle]
extern "C" fn ReadAt(p: u32, buf: u32, from: i32, size: i32) -> u32 {
    unsafe {
        let b = file(p).unwrap();
        core::ptr::copy(b.as_ptr().add(from as usize), buf as *mut u8, size as usize);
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
extern "C" fn SimAlloc(n: i32) -> u32 {
    bump(&HEAP_NEXT, n)
}
#[no_mangle]
extern "C" fn SimAllocTagged(_tag: u32, n: i32) -> u32 {
    SimAlloc(n)
}
#[no_mangle]
extern "C" fn SimFree(_p: u32) {}
#[no_mangle]
extern "C" fn GetMissionParams(_out: u32) {}
#[no_mangle]
extern "C" fn BuildDataPath(_a: u32, _b: u32, _c: u32, _d: u32) -> u32 {
    0
}
#[no_mangle]
extern "C" fn GetGafFrame(_g: u32, _i: i32) -> u32 {
    0
}
#[no_mangle]
extern "C" fn InitGafSequence(_a: u32, _b: u32, _c: i32) {}

// ---------------------------------------------------------------- loads

/// Loads the weapon files \`files\` (name, text) with the area of \`mods\` bytes (0: a region without one, !0: no
/// region): the imports of LoadAlloc, and the block and the load data after it.
unsafe fn load(mods: u32, files: &[(&str, &str)]) -> (Vec<(i32, u32)>, Vec<u8>, Vec<u8>) {
    for at in [BLOCK, CLASS_WORDS, REGION] {
        core::ptr::write_bytes(at as *mut u8, 0, 0x0080_0000);
    }
    crate::g_modRegion = 0;
    if mods != !0 {
        region(mods);
    }
    *FILES.lock().unwrap() = files.iter().map(|(n, t)| (std::format!("weapons\\{}", n.to_ascii_lowercase()), t.as_bytes().to_vec())).collect();
    LOADS.lock().unwrap().clear();
    LOAD_NEXT.store(LD_BASE + 0x38, Relaxed);
    HEAP_NEXT.store(HEAP, Relaxed);
    crate::g_blockBase = BLOCK;
    crate::g_game = GAME;
    on_low_stack(|| LoadWeaponTypes());
    let loads = LOADS.lock().unwrap().clone();
    (loads, bytes(BLOCK, 0x0020_0000), bytes(CLASS_WORDS, LOAD_NEXT.load(Relaxed) - CLASS_WORDS))
}

unsafe fn list_of(id: u32) -> Vec<(String, String)> {
    let t = rd(REGION + 52);
    assert_eq!(rd(t), 256);
    let l = rd(t + 4 + 4 * id);
    if l == 0 {
        Vec::new()
    } else {
        pairs(l)
    }
}

const GUNS: &str = "[GUN]\r\n{\r\n\tID=3;\r\n\tname=Light Gun;\r\n\trange=300;\r\n\tTurret=1;\r\n\tExplosionGaf=fx;\r\n\t\
explosionart=boom;\r\n\tsoundstart=pew;\r\n\tMyKey = Ab C ;\r\n\tnote = a /* c */ b; // gone\r\n\tempty=;\r\n\t\
Dup=1;\r\n\tdup=2;\r\n\tDUP=3;\r\n\tfrenchname=Canon;\r\n\tdamage=5;\r\n\t[DAMAGE]\r\n\t{\r\n\t\tdefault=10;\r\n\t\t\
inner=1;\r\n\t}\r\n\t[OTHER]{ deep=1; }\r\n}\r\n[PLAIN]{ ID=4; name=Plain; range=10; }\r\n[FAR]{ ID=300; odd=1; }\r\n";

#[test]
fn a_record_keeps_its_custom_keys_by_the_units_rules() {
    let _g = setup();
    unsafe {
        load(AREA_LEN, &[("GUNS.TDF", GUNS)]);
        assert_eq!(
            list_of(3),
            kv(&[("damage", "5"), ("dup", "3"), ("empty", ""), ("frenchname", "Canon"), ("mykey", "Ab C"), ("note", "a         b")])
        );
        assert!(list_of(4).is_empty());
        assert!((0..256).filter(|&i| i != 3).all(|i| list_of(i).is_empty()));
        assert_eq!(rd(REGION + 48), 0);
    }
}

#[test]
fn a_second_record_with_the_same_id_replaces_the_custom_keys_whole() {
    let _g = setup();
    unsafe {
        let later = "[GUN2]{ ID=3; other=x; }[PLAIN2]{ ID=4; }";
        load(AREA_LEN, &[("A.TDF", GUNS), ("B.TDF", later)]);
        assert_eq!(list_of(3), kv(&[("other", "x")]));
        assert!(list_of(4).is_empty());
        load(AREA_LEN, &[("A.TDF", GUNS), ("B.TDF", "[GUN3]{ ID=3; range=1; }")]);
        assert!(list_of(3).is_empty());
    }
}

#[test]
fn names_sort_as_unsigned_bytes_with_a_prefix_first() {
    let _g = setup();
    unsafe {
        load(AREA_LEN, &[("A.TDF", "[W]{ ID=0; b=1; ab=2; a=3; a_=4; Z9=5; ~=6; é=7; a0=8; }")]);
        let names: Vec<String> = list_of(0).into_iter().map(|(k, _)| k).collect();
        assert_eq!(names, ["a", "a0", "a_", "ab", "b", "z9", "~", "é"]);
    }
}

#[test]
fn the_table_comes_first_and_has_a_word_per_weapon() {
    let _g = setup();
    unsafe {
        load(AREA_LEN, &[]);
        let t = rd(REGION + 52);
        assert_eq!(t, REGION + AREA_AT + 64);
        assert_eq!(rd(t), 256);
        assert_eq!(rd(REGION + AREA_AT), 64 + 4 + 4 * 256);
    }
}

#[test]
fn a_load_keeps_every_load_region_address_with_or_without_the_area() {
    let _g = setup();
    unsafe {
        let files = [("GUNS.TDF", GUNS), ("MORE.TDF", "[X]{ ID=9; custom=1; [DAMAGE]{ default=3; arm=4; } }")];
        let base = load(!0, &files);
        let none = load(0, &files);
        assert_eq!([rd(REGION + 48), rd(REGION + 52)], [0, 0]);
        assert!(bytes(REGION + AREA_AT, 0x1000).iter().all(|&b| b == 0));
        let kept = load(AREA_LEN, &files);
        assert!(!base.0.is_empty());
        assert!(base == none, "a region with no area changes the load");
        assert!(base == kept, "the custom keys change the load");
        assert_eq!(list_of(9), kv(&[("custom", "1")]));
    }
}

/// The keys the spec says are not custom: \`ID\`, the record's table, the flags and the list of the custom-key
/// paragraph.
fn spec_keys() -> Vec<String> {
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../specs/weapons.md")).unwrap();
    let between = |from: &str, to: &str| -> String {
        let s = &spec[spec.find(from).unwrap()..];
        String::from(&s[..s.find(to).unwrap()])
    };
    let ticked = |s: &str| -> Vec<String> { s.split('\x60').skip(1).step_by(2).map(String::from).collect() };
    let mut keys = Vec::new();
    for row in between("| Field written | Key | Reading, default |", "The *integer reading*").lines().skip(2) {
        if let Some(cell) = row.split('|').nth(2) {
            keys.extend(ticked(cell));
        }
    }
    keys.extend(ticked(&between("The \x60flags\x60 word takes one bit", "Bit 31 is not written")).into_iter().skip(1));
    let list = between("is none of the keys this", "The record's custom keys are kept");
    keys.extend(ticked(&list).into_iter().filter(|k| k != "flags"));
    keys.iter().map(|k| k.to_ascii_lowercase()).collect()
}

#[test]
fn the_known_keys_are_the_spec_s() {
    let mut spec = spec_keys();
    spec.sort();
    spec.dedup();
    let mut ours: Vec<String> =
        KNOWN.iter().chain(FLAG_KEYS.iter()).map(|k| String::from_utf8_lossy(k).to_ascii_lowercase()).collect();
    ours.sort();
    ours.dedup();
    assert_eq!(ours.len(), KNOWN.len() + FLAG_KEYS.len());
    assert_eq!(ours, spec);
}
