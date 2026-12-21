//! The Lua runtime module in a match (`specs/lua.md`): its calls at the mods' load point and for Lua handlers, the text of
//! a mod's errors, and its globals and statics put back after a trap. Everything here is behind the `mods` feature.
use super::hooks::{as_loading_mod, data_word, Kind, DATA_WORDS};
use super::manifest::PartKind;
use super::resolve::Mod;
use crate::play::host::{Host, SCRATCH_BASE, SCRATCH_SIZE};
use crate::play::machine::host;
use crate::wasm::{AsContextMut, Error, Extern, Func, Linker, Module, Val};

/// The bytes of a script's name and text together that the engine can place for `Load`, in the scratch area.
pub const MAX_SCRIPT: usize = SCRATCH_SIZE as usize - 16;
const FUEL_LOAD: i64 = 1_100_000_000;
const FUEL_CALL: i64 = 110_000_000;
pub const EXPORTS: [&str; 7] = ["Start", "Load", "Event", "Allow", "Value", "Message", "Filter"];
const START: usize = 0;
const LOAD: usize = 1;
const MESSAGE: usize = 5;
const FILTER: usize = 6;
const MESSAGE_SIZE: u32 = 1024;

/// The fuel of a `Message` call; a test sets it lower to make the call trap.
#[cfg(test)]
pub static MESSAGE_FUEL: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(FUEL_CALL);

fn message_fuel() -> i64 {
    #[cfg(test)]
    return MESSAGE_FUEL.load(std::sync::atomic::Ordering::SeqCst);
    #[cfg(not(test))]
    FUEL_CALL
}

/// A mod's synced Lua scripts, in the order of its parts: each name and text.
pub fn scripts(m: &Mod) -> impl Iterator<Item = (&str, &[u8])> {
    m.manifest.parts.iter().zip(&m.files).filter_map(|(p, f)| match &p.kind {
        PartKind::Lua { name, synced: true } => Some((name.as_str(), f.as_slice())),
        _ => None,
    })
}

/// The number of the script that part `part` of a mod is (`specs/lua.md`, section 1).
pub fn script_number(m: &Mod, part: &str) -> Option<u32> {
    scripts(m).position(|(n, _)| n == part).map(|i| i as u32)
}

/// Checks that the module's data segments lie in its window and its element segments in its slots of the shared table:
/// the place its build fixed (lua/build.sh's GLOBAL_BASE and TABLE_BASE) must be the one the set gives it.
pub fn check_place(wasm: &[u8], window: (u32, u32), slots: (u32, u32)) -> Result<(), String> {
    use wasmparser::{DataKind, ElementItems, ElementKind, Operator, Parser, Payload};
    let at = |e: &wasmparser::ConstExpr| match e.get_operators_reader().read() {
        Ok(Operator::I32Const { value }) => Some(value as u32 as u64),
        _ => None,
    };
    let inside = |a: Option<u64>, n: u64, (lo, len): (u32, u32)| a.is_some_and(|a| a >= lo as u64 && a + n <= lo as u64 + len as u64);
    for p in Parser::new(0).parse_all(wasm) {
        match p.map_err(|e| e.to_string())? {
            Payload::DataSection(r) => {
                for d in r {
                    let d = d.map_err(|e| e.to_string())?;
                    if let DataKind::Active { offset_expr, .. } = &d.kind {
                        if !inside(at(offset_expr), d.data.len() as u64, window) {
                            return Err(format!("has a data segment outside its window at {}, built for another place", window.0));
                        }
                    }
                }
            }
            Payload::ElementSection(r) => {
                for e in r {
                    let e = e.map_err(|e| e.to_string())?;
                    if let ElementKind::Active { offset_expr, .. } = e.kind {
                        let n = match e.items {
                            ElementItems::Functions(f) => f.count(),
                            ElementItems::Expressions(_, x) => x.count(),
                        } as u64;
                        if !inside(at(&offset_expr), n, slots) {
                            return Err(format!("has an element segment outside its table slots from {}", slots.0));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Funcs {
    exports: [Func; 7],
    fuel_set: Func,
    /// The addresses of the data words, in the order of `DATA_WORDS`.
    data: [u32; 5],
}

pub struct Lua {
    module: Module,
    linker: Linker<Host>,
    /// Its window: `data_base` and size.
    window: (u32, u32),
    funcs: Funcs,
    /// Per mod in load order: its arena's address and size, 0 and 0 without one.
    arenas: Vec<(u32, u32)>,
    scripts: Vec<Vec<(String, Vec<u8>)>>,
    /// The mods whose calls failed since the last report, with the trap's text for a trap.
    failed: Vec<(u32, Option<String>)>,
    /// Per mod: the last error text reported.
    reported: Vec<Vec<u8>>,
    /// Per mod: dropped by a trap, which may leave its arena's bookkeeping half written, so `Message` isn't called for it.
    trapped: Vec<bool>,
}

fn instantiate<C: AsContextMut<Data = Host>>(c: &mut C, module: &Module, linker: &Linker<Host>, window: (u32, u32)) -> Result<Funcs, String> {
    host(c).mem.fill(window.0, window.1 as usize, 0);
    let who = "mods: the Lua runtime module";
    let instance = crate::wasm::instantiate(linker, &mut *c, module).map_err(|e| format!("{who}: instantiate: {e}"))?;
    let mut func = |n: &str| match instance.get_export(&mut *c, n) {
        Some(Extern::Func(f)) => Ok(f),
        _ => Err(format!("{who}: missing export {n}")),
    };
    let exports = [func(EXPORTS[0])?, func(EXPORTS[1])?, func(EXPORTS[2])?, func(EXPORTS[3])?, func(EXPORTS[4])?, func(EXPORTS[5])?, func(EXPORTS[6])?];
    let fuel_set = func("__fuel_set")?;
    let mut data = [0; 5];
    for (i, w) in DATA_WORDS.iter().enumerate() {
        data[i] = match instance.get_export(&mut *c, w).map(|g| match g {
            Extern::Global(g) => g.get(&mut *c),
            _ => Val::I64(0),
        }) {
            Some(Val::I32(a)) => a as u32,
            _ => return Err(format!("{who}: missing data word {w}")),
        };
    }
    Ok(Funcs { exports, fuel_set, data })
}

impl Lua {
    /// Instantiates the module into its window, zeroed first, with the imports `linker` defines.
    pub fn new<C: AsContextMut<Data = Host>>(c: &mut C, module: Module, linker: Linker<Host>, window: (u32, u32), mods: &[Mod], arenas: Vec<(u32, u32)>) -> Result<Lua, String> {
        let funcs = instantiate(c, &module, &linker, window)?;
        let scripts = mods.iter().map(|m| scripts(m).map(|(n, t)| (n.to_string(), t.to_vec())).collect()).collect();
        Ok(Lua { module, linker, window, funcs, arenas, scripts, failed: Vec::new(), reported: vec![Vec::new(); mods.len()], trapped: vec![false; mods.len()] })
    }
}

fn lua(h: &mut Host) -> Option<&mut Lua> {
    h.hooks.as_deref_mut()?.lua.as_deref_mut()
}

/// One call of export `f` with its fuel set: its result, or the trap.
fn call<C: AsContextMut<Data = Host>>(c: &mut C, f: usize, fuel: i64, args: &[i32]) -> Result<i32, Error> {
    let h = host(c);
    let Some(funcs) = lua(h).map(|l| l.funcs) else { return Ok(1) };
    for (i, a) in funcs.data.iter().enumerate() {
        h.mem.w32(*a, data_word(h, DATA_WORDS[i]));
    }
    funcs.fuel_set.call(&mut *c, &[Val::I64(fuel)], &mut [])?;
    let args: Vec<Val> = args.iter().map(|v| Val::I32(*v)).collect();
    let mut r = [Val::I32(0)];
    funcs.exports[f].call(&mut *c, &args, &mut r)?;
    Ok(match r[0] {
        Val::I32(v) => v,
        _ => 1,
    })
}

fn arena(h: &mut Host, m: u32) -> (u32, u32) {
    let base = h.mod_region.as_ref().map_or(0, |r| r.base);
    lua(h).and_then(|l| l.arenas.get(m as usize).copied()).map_or((0, 0), |(a, n)| (base + a, n))
}

fn record(h: &Host, m: u32) -> Option<u32> {
    let r = h.mod_region.as_deref()?;
    Some(r.base + r.layout.mods.get(m as usize)?.record)
}

fn dropped(h: &Host, m: u32) -> bool {
    record(h, m).is_some_and(|a| h.mem.r32(a) != 0)
}

/// Drops mod `m` (`specs/hooks.md`, section 4.6).
fn drop_mod(h: &mut Host, m: u32) {
    if let Some(a) = record(h, m) {
        h.mem.w32(a, 1);
    }
}

/// After a trap while the module ran a call for mod `m`: the mod dropped, and the module's globals and statics put back as
/// they were when it was instantiated (`specs/lua.md`, sections 3.2 and 4.6). Fails only when the module can't be
/// instantiated again, which the first instantiation rules out.
pub fn trapped<C: AsContextMut<Data = Host>>(c: &mut C, m: u32, e: &Error) -> Result<(), Error> {
    let h = host(c);
    drop_mod(h, m);
    let Some(mut l) = h.hooks.as_deref_mut().and_then(|k| k.lua.take()) else { return Ok(()) };
    l.failed.push((m, Some(e.to_string())));
    if let Some(t) = l.trapped.get_mut(m as usize) {
        *t = true;
    }
    let again = instantiate(c, &l.module, &l.linker, l.window);
    if let Ok(f) = &again {
        l.funcs = *f;
    }
    if let Some(k) = host(c).hooks.as_deref_mut() {
        k.lua = Some(l);
    }
    again.map(|_| ()).map_err(crate::wasm::error)
}

/// Notes that a call for mod `m` failed, for `report`.
pub fn failed(h: &mut Host, m: u32) {
    if let Some(l) = lua(h) {
        l.failed.push((m, None));
    }
}

/// A Lua handler's call (`specs/lua.md`, section 4.3): the export of the hook's kind, for script `script` of mod `m`, with
/// the hook buffer's addresses. The trap, when it traps.
pub fn handler<C: AsContextMut<Data = Host>>(c: &mut C, m: u32, script: u32, hook: u32, kind: Kind, args: u32, count: u32, current: u32, out: u32) -> Result<i32, Error> {
    let f = match kind {
        Kind::Event => 2,
        Kind::Allow => 3,
        Kind::Value => 4,
    };
    let (a, _) = arena(host(c), m);
    call(c, f, FUEL_CALL, &[a as i32, script as i32, hook as i32, args as i32, count as i32, current as i32, out as i32])
}

/// `Start`, then `Load` for each of its scripts, for each mod with an arena in load order, at the mods' load point
/// (`specs/lua.md`, sections 4.1 and 4.2). A mod whose call fails or traps is dropped and loads no more scripts.
pub fn load<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let Some(n) = lua(host(c)).map(|l| l.arenas.len()) else { return Ok(()) };
    for m in 0..n as u32 {
        let (a, size) = arena(host(c), m);
        if size == 0 {
            continue;
        }
        let started = as_loading_mod(c, m, |c| call(c, START, FUEL_LOAD, &[a as i32, size as i32]));
        if !settle(c, m, started)? {
            continue;
        }
        let scripts = lua(host(c)).map(|l| l.scripts[m as usize].clone()).unwrap_or_default();
        for (i, (name, text)) in scripts.iter().enumerate() {
            let h = host(c);
            let mark = h.scratch_top;
            let room = (SCRATCH_BASE + SCRATCH_SIZE).saturating_sub((mark + 7) & !7) as usize;
            let bytes = [name.as_bytes(), text].concat();
            // scratch_top stays past the text while Load runs, so whatever the chunk's imports take from the scratch area follows it
            let Some(at_name) = h.scratch_put(&bytes) else {
                return Err(format!("mods: script {name} is {} bytes with its name, more than the {room} the scratch area has left at the mods' load point", bytes.len()));
            };
            let at_text = at_name + name.len() as u32;
            let args = [a as i32, i as i32, at_name as i32, name.len() as i32, at_text as i32, text.len() as i32];
            let loaded = as_loading_mod(c, m, |c| call(c, LOAD, FUEL_LOAD, &args));
            let h = host(c);
            h.mem.fill(at_name, bytes.len(), 0);
            h.scratch_top = mark;
            if !settle(c, m, loaded)? {
                break;
            }
        }
    }
    report(c).map_err(|e| e.to_string())
}

/// Whether a load call succeeded; one that fails or traps drops the mod.
fn settle<C: AsContextMut<Data = Host>>(c: &mut C, m: u32, r: Result<i32, Error>) -> Result<bool, String> {
    match r {
        Ok(0) => Ok(true),
        Ok(_) => {
            let h = host(c);
            drop_mod(h, m);
            failed(h, m);
            Ok(false)
        }
        Err(e) => trapped(c, m, &e).map(|_| false).map_err(|e| e.to_string()),
    }
}

/// `Filter` for each Lua handler, in the hook handler order, into bytes 8 on of its filter record (`specs/lua.md`, section
/// 4.9). `handlers` gives each one's index in the order, its mod, its script, its hook and its record's address. A
/// handler of a dropped mod, and one `Filter` writes nothing for, has the empty set.
pub fn filters<C: AsContextMut<Data = Host>>(c: &mut C, handlers: &[(usize, u32, u32, u32, u32)]) -> Result<(), String> {
    for &(k, m, script, hook, record) in handlers {
        let written = if dropped(host(c), m) {
            false
        } else {
            let (a, _) = arena(host(c), m);
            match call(c, FILTER, FUEL_CALL, &[a as i32, script as i32, hook as i32, (record + 8) as i32]) {
                Ok(r) => r == 0,
                Err(e) => {
                    trapped(c, m, &e).map_err(|e| e.to_string())?;
                    false
                }
            }
        };
        if !written {
            let h = host(c);
            if let Some(r) = h.mod_region.as_deref() {
                r.write_empty(&h.mem, k);
            }
        }
    }
    report(c).map_err(|e| e.to_string())
}

/// Tells of the failed calls since the last report: a trap's text, and a mod's last error text (`Message`) when it is not
/// the one told last. Never during a module run (`specs/lua.md`, section 2). A trap in `Message` drops its mod as any trap
/// does, and is told in turn. Fails only as `trapped` does.
pub fn report<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), Error> {
    loop {
        let Some(failed) = lua(host(c)).map(|l| std::mem::take(&mut l.failed)).filter(|f| !f.is_empty()) else { return Ok(()) };
        for (m, trap) in failed {
            report_one(c, m, trap)?;
        }
    }
}

fn report_one<C: AsContextMut<Data = Host>>(c: &mut C, m: u32, trap: Option<String>) -> Result<(), Error> {
    {
        let name = host(c).hooks.as_ref().and_then(|k| k.names.get(m as usize).cloned()).unwrap_or_default();
        if let Some(t) = trap {
            eprintln!("mods: {name}: dropped: the Lua runtime trapped: {t}");
            return Ok(());
        }
        if lua(host(c)).is_some_and(|l| l.trapped[m as usize]) {
            return Ok(());
        }
        let h = host(c);
        let mark = h.scratch_top;
        let Some(buf) = h.scratch_zero(MESSAGE_SIZE) else { return Ok(()) };
        let (a, _) = arena(h, m);
        let got = call(c, MESSAGE, message_fuel(), &[a as i32, buf as i32, MESSAGE_SIZE as i32]);
        let h = host(c);
        let text = match &got {
            Ok(n) => h.mem.read(buf, (n.max(&0).unsigned_abs()).min(MESSAGE_SIZE) as usize),
            Err(_) => Vec::new(),
        };
        h.mem.fill(buf, MESSAGE_SIZE as usize, 0);
        h.scratch_top = mark;
        if let Err(e) = got {
            return trapped(c, m, &e);
        }
        let is_dropped = dropped(h, m);
        let Some(l) = lua(h) else { return Ok(()) };
        if is_dropped && text.is_empty() {
            eprintln!("mods: {name}: dropped: its Lua state doesn't fit its arena");
            return Ok(());
        }
        if text.is_empty() || (!is_dropped && l.reported[m as usize] == text) {
            return Ok(());
        }
        eprintln!("mods: {name}: {}{}", if is_dropped { "dropped: " } else { "" }, String::from_utf8_lossy(&text));
        l.reported[m as usize] = text;
    }
    Ok(())
}
