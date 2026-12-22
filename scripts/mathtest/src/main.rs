#[path = "../../src/math.rs"]
#[allow(dead_code)]
mod math;
use std::fs;

fn recs(name: &str, insz: usize, outsz: usize) -> Vec<Vec<u8>> {
    let b = fs::read(format!("/data/runtime/vectors/{}.bin", name)).unwrap();
    b.chunks(insz + outsz).map(|c| c.to_vec()).collect()
}
fn i(b: &[u8], o: usize) -> i32 { i32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn d(b: &[u8], o: usize) -> f64 { f64::from_bits(u64::from_le_bytes(b[o..o + 8].try_into().unwrap())) }

fn main() {
    let mut bad = 0;
    for r in recs("rotate_point", 12, 8) {
        let mut c = math::TrigCache::new();
        let (rx, rz) = math::rotate_point(&mut c, i(&r, 0) as u32 as u16, i(&r, 4), i(&r, 8));
        if (rx, rz) != (i(&r, 12), i(&r, 16)) { bad += 1; }
    }
    println!("rotate_point bad {}", bad);
    bad = 0;
    for r in recs("angle_of_vector", 8, 4) {
        if math::angle_of_vector(i(&r, 0), i(&r, 4)) != i(&r, 8) { bad += 1; }
    }
    println!("angle bad {}", bad);
    bad = 0;
    for r in recs("hypot", 16, 8) {
        if math::hypot(d(&r, 0), d(&r, 8)).to_bits() != d(&r, 16).to_bits() { bad += 1; }
    }
    println!("hypot bad {}", bad);
    bad = 0;
    for r in recs("ftol", 8, 4) {
        if math::ftol(d(&r, 0)) != i(&r, 8) { bad += 1; }
    }
    println!("ftol bad {}", bad);
    // sincos table from the kit's generator
    if let Ok(t) = fs::read_to_string("/tmp/w/sincos.txt") {
        bad = 0;
        for (n, l) in t.lines().enumerate() {
            let v: Vec<u64> = l.split_whitespace().map(|s| u64::from_str_radix(s, 16).unwrap()).collect();
            let tr = math::trig(n as u16);
            if n == 0 { continue; } if n==24807 { println!("24807 ok? {:x?} {:x} {:x}", v, tr.cm, tr.ce);}
            if (tr.sm, tr.se as u64, tr.cm, tr.ce as u64) != (v[0], v[1], v[2], v[3]) { bad += 1; if bad < 5 { println!("angle {} got {:x} {:x} {:x} {:x} want {:x?}", n, tr.sm, tr.se, tr.cm, tr.ce, v); } }
        }
        println!("sincos bad {}", bad);
    }
}
