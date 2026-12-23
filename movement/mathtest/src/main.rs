#[path = "../../src/tables.rs"]
mod tables;
#[path = "../../src/math.rs"]
mod math;
#[cfg(test)]
mod fast;
use std::fs;

fn r32(b: &[u8], o: &mut usize) -> i32 { let v = i32::from_le_bytes(b[*o..*o+4].try_into().unwrap()); *o += 4; v }
fn rf64(b: &[u8], o: &mut usize) -> f64 { let v = f64::from_le_bytes(b[*o..*o+8].try_into().unwrap()); *o += 8; v }

fn main() {
    let d = "/data/runtime/vectors/";
    // fixed-size int records
    let mut fails = 0; let mut n = 0;
    let b = fs::read(d.to_owned() + "scaled_sine.bin").unwrap();
    let mut o = 0; while o < b.len() { let a = r32(&b,&mut o); let s = r32(&b,&mut o); let r = r32(&b,&mut o); n+=1; if math::scaled_sine(a,s)!=r {fails+=1;} }
    println!("scaled_sine {} fails {}", n, fails);
    let (mut n, mut fails) = (0,0);
    let b = fs::read(d.to_owned() + "scaled_cosine.bin").unwrap();
    let mut o = 0; while o < b.len() { let a = r32(&b,&mut o); let s = r32(&b,&mut o); let r = r32(&b,&mut o); n+=1; if math::scaled_cosine(a,s)!=r {fails+=1;} }
    println!("scaled_cosine {} fails {}", n, fails);
    let (mut n, mut fails) = (0,0);
    let b = fs::read(d.to_owned() + "angle_of_vector.bin").unwrap();
    let mut o = 0; while o < b.len() { let x = r32(&b,&mut o); let z = r32(&b,&mut o); let r = r32(&b,&mut o); n+=1; if math::angle_of_vector(x,z)!=r {fails+=1; if fails<5 {println!("A {} {} -> {} want {}",x,z,math::angle_of_vector(x,z),r);} } }
    println!("angle {} fails {}", n, fails);
    let (mut n, mut fails) = (0,0);
    let b = fs::read(d.to_owned() + "rotate_point.bin").unwrap();
    let mut o = 0; while o < b.len() { let a = r32(&b,&mut o); let x = r32(&b,&mut o); let z = r32(&b,&mut o); let rx = r32(&b,&mut o); let rz = r32(&b,&mut o); n+=1; let (px,pz)=math::rotate_point(a,x,z); if px!=rx||pz!=rz {fails+=1; if fails<5 {println!("R {} {} {} -> {} {} want {} {}",a,x,z,px,pz,rx,rz);} } }
    println!("rotate {} fails {}", n, fails);
    let (mut n, mut fails) = (0,0);
    let b = fs::read(d.to_owned() + "hypot.bin").unwrap();
    let mut o = 0; while o < b.len() { let x = rf64(&b,&mut o); let y = rf64(&b,&mut o); let r = rf64(&b,&mut o); n+=1; let h = math::hypot(x,y); if h.to_bits()!=r.to_bits() {fails+=1; if fails<5 {println!("H {} {} -> {} want {}",x,y,h,r);} } }
    println!("hypot {} fails {}", n, fails);
    let (mut n, mut fails) = (0,0);
    let b = fs::read(d.to_owned() + "sqrt.bin").unwrap();
    let mut o = 0; while o < b.len() { let x = rf64(&b,&mut o); let r = rf64(&b,&mut o); n+=1; if math::sqrt(x).to_bits()!=r.to_bits() {fails+=1;} }
    println!("sqrt {} fails {}", n, fails);
    let (mut n, mut fails) = (0,0);
    let b = fs::read(d.to_owned() + "ftol.bin").unwrap();
    let mut o = 0; while o < b.len() { let x = rf64(&b,&mut o); let r = r32(&b,&mut o); n+=1; if math::ftol(x)!=r {fails+=1;} }
    println!("ftol {} fails {}", n, fails);
}
