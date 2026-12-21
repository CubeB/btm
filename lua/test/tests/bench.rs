//! The cost of a nottoair CanTarget handler (specs/lua.md, section 7, example 1) per call and per candidate.
//! Run with: cargo test --release --features jit --test bench -- --ignored --nocapture

mod common;
use common::*;
use std::time::Instant;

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

fn bench<R: Runtime>(name: &str, t: T<R>) {
    let mut t = t.started();
    t.l.check_statics = false;
    t.l.set_custom_keys(
        &[
            (16, &[("nottoair", "1"), ("range", "500")]),
            (17, &[("range", "300")]),
        ],
        &[],
        4,
    );
    for k in 0..POOL {
        t.l.set_unit(k, 1, if k % 3 == 0 { 2 } else { 1 });
    }
    let s = t.script(0, NOTTOAIR);
    println!("{name}: weapon   candidates   ns/call   fuel/call");
    let mut rows = vec![];
    for weapon in [16, 17] {
        for n in [1usize, 8, 64, 256] {
            let mut args = vec![251, 0, weapon];
            args.extend((1..=n as i32).map(|k| k % POOL as i32));
            let cur = vec![1; n];
            let iters = 3000;
            for _ in 0..100 {
                t.l.allow(0, s, CAN_TARGET, &args, n as i32, &cur);
            }
            let start = Instant::now();
            for _ in 0..iters {
                let (st, _) = t.l.allow(0, s, CAN_TARGET, &args, n as i32, &cur);
                assert_eq!(st, 0);
            }
            let ns = start.elapsed().as_nanos() as f64 / iters as f64;
            println!("{name}: {weapon:>6} {n:>12} {ns:>9.0} {:>11}", t.l.burnt);
            rows.push((weapon, n, ns, t.l.burnt));
        }
    }
    let start = Instant::now();
    for _ in 0..3000 {
        t.l.message(0);
    }
    println!(
        "{name}: a Message call through the same harness, for its overhead: {:.0} ns",
        start.elapsed().as_nanos() as f64 / 3000.0
    );
    let at = |w: i32, n: usize| rows.iter().find(|r| r.0 == w && r.1 == n).unwrap();
    let (a, b) = (at(16, 8), at(16, 256));
    println!(
        "{name}: nottoair per candidate {:.0} ns, {} fuel; fixed part {:.0} ns",
        (b.2 - a.2) / 248.0,
        (b.3 - a.3) / 248,
        a.2 - 8.0 * (b.2 - a.2) / 248.0
    );
}

#[test]
#[ignore]
fn cost_wasmi() {
    bench(
        "wasmi",
        T::new(interp::lua(&[ModSpec::new("a", 4 * MIB).store(1024)])),
    );
}

#[cfg(feature = "jit")]
#[test]
#[ignore]
fn cost_wasmtime() {
    bench(
        "wasmtime",
        T::new(jit::lua(&[ModSpec::new("a", 4 * MIB).store(1024)])),
    );
}
