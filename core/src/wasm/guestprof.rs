//! The `guest-profile` feature: `BTM_GUEST_PROFILE=<file>` samples the wasm stacks of a session's modules, every
//! `BTM_GUEST_PROFILE_US` microseconds (default 50) of their own code, and writes per function the samples where it was the
//! innermost frame (self) and those where it was on the stack (inclusive). Time in host functions is not sampled: a tick
//! that came while the host ran (a host function, or the host before it called a module) is dropped when the module next checks its deadline. Without the variable the build behaves as the `jit` one.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use wasmtime::{CallHook, Config, Engine, Store, UpdateDeadline, WasmBacktrace};

#[derive(Default)]
struct Counts {
    samples: u64,
    funcs: HashMap<String, (u64, u64)>,
}

static COUNTS: Mutex<Option<Counts>> = Mutex::new(None);
static TICKING: AtomicBool = AtomicBool::new(false);
/// The ticks of the clock so far, and their count when the host last gave control to a module.
static TICKS: AtomicU64 = AtomicU64::new(0);
static RETURNED: AtomicU64 = AtomicU64::new(0);

fn path() -> Option<String> {
    std::env::var("BTM_GUEST_PROFILE").ok().filter(|p| !p.is_empty())
}

pub fn configure(cfg: &mut Config) {
    if path().is_some() {
        cfg.epoch_interruption(true);
    }
}

/// Starts the sampling of the modules run in `store`.
pub fn attach<T: 'static>(engine: &Engine, store: &mut Store<T>) {
    if path().is_none() {
        return;
    }
    *COUNTS.lock().unwrap() = Some(Counts::default());
    let us = std::env::var("BTM_GUEST_PROFILE_US").ok().and_then(|v| v.parse().ok()).unwrap_or(50u64);
    if !TICKING.swap(true, Ordering::SeqCst) {
        let engine = engine.clone();
        // a spinning clock: the sleep of Windows is far coarser than the interval
        std::thread::spawn(move || {
            let step = Duration::from_micros(us);
            let mut next = Instant::now() + step;
            loop {
                while Instant::now() < next {
                    std::hint::spin_loop();
                }
                TICKS.fetch_add(1, Ordering::SeqCst);
                engine.increment_epoch();
                next += step;
            }
        });
    }
    store.set_epoch_deadline(1);
    store.epoch_deadline_callback(|ctx| {
        if TICKS.load(Ordering::SeqCst) == RETURNED.load(Ordering::SeqCst) {
            return Ok(UpdateDeadline::Continue(1));
        }
        let bt = WasmBacktrace::force_capture(&ctx);
        let mut g = COUNTS.lock().unwrap();
        let c = g.get_or_insert_with(Counts::default);
        c.samples += 1;
        let mut seen: Vec<String> = Vec::new();
        for (i, f) in bt.frames().iter().enumerate() {
            let module = f.module().name().unwrap_or("?");
            let name = match f.func_name() {
                Some(n) => format!("{module}:{n}"),
                None => format!("{module}:#{}", f.func_index()),
            };
            let e = c.funcs.entry(name.clone()).or_default();
            if i == 0 {
                e.0 += 1;
            }
            if !seen.contains(&name) {
                e.1 += 1;
                seen.push(name);
            }
        }
        Ok(UpdateDeadline::Continue(1))
    });
    store.call_hook(|_, kind| {
        if matches!(kind, CallHook::ReturningFromHost | CallHook::CallingWasm) {
            RETURNED.store(TICKS.load(Ordering::SeqCst), Ordering::SeqCst);
        }
        Ok(())
    });
}

/// Writes the counts so far: `self inclusive name`, by self samples.
pub fn write() {
    let Some(p) = path() else { return };
    let g = COUNTS.lock().unwrap();
    let Some(c) = g.as_ref() else { return };
    let mut rows: Vec<_> = c.funcs.iter().collect();
    rows.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then(b.1 .1.cmp(&a.1 .1)).then(a.0.cmp(b.0)));
    let mut out = format!("samples {}\n", c.samples);
    for (name, (own, incl)) in rows {
        out.push_str(&format!("{own} {incl} {name}\n"));
    }
    let _ = std::fs::write(p, out);
}
