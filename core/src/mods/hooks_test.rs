//! The hook dispatch in a machine (`specs/hooks.md`), with handler modules built here: the kinds of hook, the combine rule, the
//! effects and their outcomes, filters, a trapping handler, the streams and the stores.
use super::hex;
use super::hooks::{self, SIGNATURES};
use super::input::Entry;
use super::machine_test::ONE_AT_A_TIME;
use super::region::splitmix64;
use super::resolve::{build_base, resolve, Resolved};
use super::session::{activate, Session};
use super::store::TestStore;
use crate::play::host::HOST_PAGES;
use crate::play::layout_gen as L;
use crate::play::machine::{call_i, Machine};
use crate::play::routes::Module;
use std::sync::Arc;
use wasm_encoder::*;

type Body = fn() -> Vec<Instruction<'static>>;

const MEM: MemArg = MemArg { offset: 0, align: 2, memory_index: 0 };

/// The imported globals, in import order: `__table_base` only when the module imports a table, `GOT.mem.g_modRegion` last.
const MEMORY_BASE: u32 = 0;
const STACK_POINTER: u32 = 1;
/// The fuel counter of a module with neither.
const FUEL: u32 = 2;
/// The local in which a handler's prologue puts its window's address; local 6 is free for the body.
const WIN: u32 = 5;

fn at(offset: u64) -> MemArg {
    MemArg { offset, ..MEM }
}

/// The address `offset` bytes into the handler's window.
fn win(offset: i32) -> [Instruction<'static>; 3] {
    [Instruction::LocalGet(WIN), Instruction::I32Const(offset), Instruction::I32Add]
}

fn imp(names: &[&str], n: &str) -> u32 {
    names.iter().position(|x| *x == n).unwrap() as u32
}

fn plus(global: u32, offset: u32) -> ConstExpr {
    ConstExpr::extended([Instruction::GlobalGet(global), Instruction::I32Const(offset as i32), Instruction::I32Add])
}

/// A relocatable handler module (`specs/hooks.md`, section 2), shaped as `wasm-ld -shared` leaves one: the memory,
/// `__memory_base`, `__stack_pointer` and the `hooks` names it imports, a fuel counter that traps below zero, its data
/// words at the start of its window and one export per handler.
fn handler_module(imports: &[&str], handlers: &[(&str, Body)]) -> Vec<u8> {
    build(imports, handlers, &Extra::default())
}

/// What a module of the table, relocation and refusal tests has beyond a plain handler module.
#[derive(Clone, Default)]
struct Extra {
    noop_fuel_set: bool,
    /// It imports no `__memory_base`.
    absolute: bool,
    /// A table of its own of 4 slots, and an element segment of its last handler at this index.
    own_table: Option<u32>,
    /// It imports a table of this size and `__table_base`, with its last handler at `__table_base` + the second.
    imported_table: Option<(u32, u32)>,
    /// A data segment at `__memory_base` + the offset.
    data: Option<(u32, &'static [u8])>,
    /// `__wasm_apply_data_relocs` writes `__memory_base` + the second at `__memory_base` + the first.
    relocs: Option<(u32, u32)>,
    /// It imports `GOT.mem.g_modRegion`.
    got: bool,
    /// It defines a mutable i32 global of its own, after its data words.
    own_global: bool,
}

fn build(imports: &[&str], handlers: &[(&str, Body)], x: &Extra) -> Vec<u8> {
    let i32_global = |mutable| EntityType::Global(GlobalType { val_type: ValType::I32, mutable, shared: false });
    let mut types = TypeSection::new();
    types.ty().function([ValType::I32; 5], [ValType::I32]);
    types.ty().function([ValType::I64], []);
    types.ty().function([], [ValType::I64]);
    types.ty().function([], []);
    let mut im = ImportSection::new();
    im.import("env", "memory", MemoryType { minimum: 1, maximum: None, memory64: false, shared: false, page_size_log2: None });
    let mut globals_in = 1;
    if !x.absolute {
        im.import("env", "__memory_base", i32_global(false));
        globals_in += 1;
    }
    im.import("env", "__stack_pointer", i32_global(true));
    if let Some((size, _)) = x.imported_table {
        im.import("env", "__indirect_function_table", TableType { element_type: RefType::FUNCREF, minimum: size as u64, maximum: None, table64: false, shared: false });
        im.import("env", "__table_base", i32_global(false));
        globals_in += 1;
    }
    let got = globals_in;
    if x.got {
        im.import("GOT.mem", "g_modRegion", i32_global(true));
        globals_in += 1;
    }
    let fuel = globals_in;
    for (k, n) in imports.iter().enumerate() {
        let (_, args, ret) = SIGNATURES.iter().find(|s| s.0 == *n).unwrap();
        types.ty().function(args.iter().map(|_| ValType::I32), (*ret != "void").then_some(ValType::I32));
        im.import("hooks", n, EntityType::Function(4 + k as u32));
    }
    let first = imports.len() as u32;
    let mut funcs = FunctionSection::new();
    let mut code = CodeSection::new();
    let mut exports = ExportSection::new();
    let mut globals = GlobalSection::new();
    globals.global(GlobalType { val_type: ValType::I64, mutable: true, shared: false }, &ConstExpr::i64_const(0));
    for (i, w) in hooks::DATA_WORDS.iter().enumerate() {
        globals.global(GlobalType { val_type: ValType::I32, mutable: false, shared: false }, &ConstExpr::i32_const(4 * i as i32));
        exports.export(w, ExportKind::Global, fuel + 1 + i as u32);
    }
    if x.own_global {
        globals.global(GlobalType { val_type: ValType::I32, mutable: true, shared: false }, &ConstExpr::i32_const(0));
    }
    let step = [
        Instruction::GlobalGet(fuel),
        Instruction::I64Const(1),
        Instruction::I64Sub,
        Instruction::GlobalSet(fuel),
        Instruction::GlobalGet(fuel),
        Instruction::I64Const(0),
        Instruction::I64LtS,
        Instruction::If(BlockType::Empty),
        Instruction::Unreachable,
        Instruction::End,
    ];
    funcs.function(1);
    let mut f = Function::new([]);
    if !x.noop_fuel_set {
        f.instruction(&Instruction::LocalGet(0)).instruction(&Instruction::GlobalSet(fuel));
    }
    f.instruction(&Instruction::End);
    code.function(&f);
    exports.export("__fuel_set", ExportKind::Func, first);
    funcs.function(2);
    let mut f = Function::new([]);
    f.instruction(&Instruction::GlobalGet(fuel)).instruction(&Instruction::End);
    code.function(&f);
    exports.export("__fuel_get", ExportKind::Func, first + 1);
    for (k, (name, body)) in handlers.iter().enumerate() {
        funcs.function(0);
        let mut f = Function::new([(2, ValType::I32)]);
        for i in &step {
            f.instruction(i);
        }
        f.instruction(&if x.absolute { Instruction::I32Const(0) } else { Instruction::GlobalGet(MEMORY_BASE) }).instruction(&Instruction::LocalSet(WIN));
        for i in body() {
            f.instruction(&i);
        }
        f.instruction(&Instruction::End);
        code.function(&f);
        exports.export(name, ExportKind::Func, first + 2 + k as u32);
    }
    if let Some((to, from)) = x.relocs {
        funcs.function(3);
        let mut f = Function::new([]);
        for i in step.iter().chain(&[
            Instruction::GlobalGet(MEMORY_BASE),
            Instruction::GlobalGet(MEMORY_BASE),
            Instruction::I32Const(from as i32),
            Instruction::I32Add,
            Instruction::I32Store(at(to as u64)),
            Instruction::End,
        ]) {
            f.instruction(i);
        }
        code.function(&f);
        exports.export("__wasm_apply_data_relocs", ExportKind::Func, first + 2 + handlers.len() as u32);
    }
    let last_handler = first + 1 + handlers.len() as u32;
    let mut m = wasm_encoder::Module::new();
    m.section(&types).section(&im).section(&funcs);
    if x.own_table.is_some() {
        let mut tables = TableSection::new();
        tables.table(TableType { element_type: RefType::FUNCREF, minimum: 4, maximum: None, table64: false, shared: false });
        m.section(&tables);
    }
    m.section(&globals).section(&exports);
    let mut el = ElementSection::new();
    if let Some(at) = x.own_table {
        el.active(None, &ConstExpr::i32_const(at as i32), Elements::Functions(std::borrow::Cow::Owned(vec![last_handler])));
    }
    if let Some((_, at)) = x.imported_table {
        el.active(None, &plus(got - 1, at), Elements::Functions(std::borrow::Cow::Owned(vec![last_handler])));
    }
    if !el.is_empty() {
        m.section(&el);
    }
    m.section(&code);
    if let Some((off, bytes)) = x.data {
        let mut data = DataSection::new();
        data.active(0, &plus(MEMORY_BASE, off), bytes.iter().copied());
        m.section(&data);
    }
    m.finish()
}

/// A mod of a test: its name, the `hooks` names its module imports, its handlers (hook, export, filter, body), its
/// `sends` and its store's size.
struct Spec {
    name: &'static str,
    imports: &'static [&'static str],
    handlers: Vec<(&'static str, &'static str, &'static str, Body)>,
    sends: &'static str,
    store: u32,
}

fn manifest(s: &Spec, digest: &str) -> String {
    let imports: Vec<String> = s.imports.iter().map(|n| format!("\"{n}\"")).collect();
    let hooks: Vec<String> = s
        .handlers
        .iter()
        .map(|(h, e, f, _)| format!(r#"{{"hook": "{h}", "part": "h", "export": "{e}"{}}}"#, if f.is_empty() { String::new() } else { format!(", \"filter\": {f}") }))
        .collect();
    format!(
        r#"{{"format": 1, "name": "{}", "version": "0.1", "requires": {{"hooks": 1}}, "parts": [{{"kind": "module", "digest": "{digest}", "name": "h", "fuel_budget": 100000, "imports": [{}]}}], "hooks": [{}], "sends": [{}], "store": {}}}"#,
        s.name,
        imports.join(", "),
        hooks.join(", "),
        s.sends,
        s.store
    )
}

fn entry(ts: &TestStore, s: &Spec, x: &Extra) -> Entry {
    let handlers: Vec<(&str, Body)> = s.handlers.iter().map(|(_, e, _, body)| (*e, *body)).collect();
    let d = ts.put(&build(s.imports, &handlers, x));
    Entry { digest: ts.put(manifest(s, &hex(&d)).as_bytes()), settings: Vec::new() }
}

/// Resolves the mods through a store, mod i's module with `extras[i]` when there is one.
fn resolve_built(ts: &TestStore, specs: &[Spec], extras: &[Extra]) -> Resolved {
    let plain = Extra::default();
    let entries: Vec<Entry> = specs.iter().enumerate().map(|(i, s)| entry(ts, s, extras.get(i).unwrap_or(&plain))).collect();
    resolve(&entries, &ts.store(), &build_base(), None).unwrap()
}

fn resolve_set(ts: &TestStore, specs: &[Spec]) -> Resolved {
    resolve_built(ts, specs, &[])
}

pub(super) fn machine(set: &Resolved) -> Machine {
    activate(Some(Session { set: Some(Arc::new(set.clone())), ..Default::default() }));
    let m = Machine::new();
    activate(None);
    let mut m = m.expect("the machine");
    m.init_state();
    {
        let h = m.store.data();
        h.mod_region.as_ref().unwrap().start_match(&h.mem, 7);
    }
    hooks::load_point(&mut m.store).unwrap();
    m
}

/// Runs a one-script COB through scripts' `QueryScript` and returns its first local. The script has no unit.
pub(super) fn run_cob(m: &mut Machine, ops: &[u32]) -> i32 {
    let h = crate::play::machine::host(&mut m.store);
    let sc = crate::play::machine::sim_alloc(&mut m.store, 1348).unwrap();
    let t = crate::play::machine::sim_alloc(&mut m.store, 48).unwrap();
    let size = (4 * ops.len() as u32).max(64);
    let code = crate::play::machine::sim_alloc(&mut m.store, size).unwrap();
    let names = crate::play::machine::sim_alloc(&mut m.store, 32).unwrap();
    let out = crate::play::machine::sim_alloc(&mut m.store, 16).unwrap();
    let mem = h.mem;
    mem.fill(sc, 1348, 0);
    mem.fill(t, 48, 0);
    mem.fill(code, size as usize, 0);
    mem.fill(names, 32, 0);
    mem.fill(out, 16, 0);
    for (i, w) in ops.iter().enumerate() {
        mem.w32(code + 4 * i as u32, *w);
    }
    mem.write(names + 8, b"Probe\0");
    mem.w32(names, names + 8);
    mem.w32(t + 4, 1);
    mem.w32(t + 24, names + 4);
    mem.w32(t + 28, names);
    mem.w32(t + 36, code);
    mem.w32(sc + 8, t);
    let found = call_i(&mut m.store, Module::Scripts, "QueryScript", &[sc as i32, (names + 8) as i32, out as i32, 0, 0, 0]).unwrap();
    assert_eq!(found, 1);
    m.store.data().mem.r32(out) as i32
}

pub(super) const PUSH: u32 = 0x1002_1001;
pub(super) const POP_LOCAL: u32 = 0x1002_3002;
pub(super) const RETURN: u32 = 0x1006_5000;

pub(super) fn get(m: &mut Machine, n: u32) -> i32 {
    run_cob(m, &[PUSH, n, 0x1004_2000, POP_LOCAL, 0, PUSH, 0, RETURN, 0])
}

pub(super) fn set(m: &mut Machine, n: u32, v: u32) {
    run_cob(m, &[PUSH, n, PUSH, v, 0x1008_2000, PUSH, 0, RETURN, 0]);
}

/// Four units in the pool, of a type without 0x400 in `flags2`, so each reclaims only by a handler's yes; unit 1's weapon
/// slot 0 holds a target. Returns the units' addresses.
pub(super) fn units(m: &mut Machine) -> Vec<u32> {
    let h = crate::play::machine::host(&mut m.store);
    let pool = crate::play::machine::sim_alloc(&mut m.store, 4 * 280).unwrap();
    let def = crate::play::machine::sim_alloc(&mut m.store, 585).unwrap();
    let mem = h.mem;
    mem.fill(pool, 4 * 280, 0);
    mem.fill(def, 585, 0);
    h.gw32(L::Game::units, h.off(pool));
    h.gw16(L::Game::poolCount, 4);
    h.gw32(L::Game::unitsEnd, h.off(pool + 3 * 280));
    let us: Vec<u32> = (0..4).map(|k| pool + 280 * k).collect();
    for u in &us {
        mem.w32(u + L::Unit::def, h.off(def));
        mem.w16(u + L::Unit::unitDefIndex, 7);
    }
    mem.w16(us[1] + 4, 5);
    mem.w16(us[1] + 6, 0x8000);
    us
}

pub(super) fn store_bytes(m: &Machine, i: usize, n: usize) -> Vec<u8> {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    h.mem.read(r.base + r.layout.mods[i].store, n)
}

pub(super) fn record(m: &Machine, i: usize) -> u32 {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    r.base + r.layout.mods[i].record
}

pub(super) fn region_bytes(m: &Machine) -> Vec<u8> {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    h.mem.read(r.base, r.layout.size as usize)
}

fn raised(m: &Machine) -> u64 {
    m.store.data().hooks.as_ref().unwrap().raised
}

pub(super) fn reclaim(m: &mut Machine, u: u32, t: u32) -> i32 {
    call_i(&mut m.store, Module::Units, "CanReclaim", &[u as i32, t as i32]).unwrap()
}

const A_IMPORTS: &[&str] = &["StoreWrite"];

/// CobSetValue: the value into its store. CobGetValue: 1000 more than the value number. AllowReclaim: yes.
fn notes() -> Spec {
    Spec {
        name: "Notes",
        imports: A_IMPORTS,
        handlers: vec![
            ("CobSetValue", "on_set", "", || {
                vec![Instruction::I32Const(0), Instruction::LocalGet(1), Instruction::I32Const(8), Instruction::I32Add, Instruction::I32Const(4), Instruction::Call(imp(A_IMPORTS, "StoreWrite")), Instruction::Drop, Instruction::I32Const(0)]
            }),
            ("CobGetValue", "on_get", "", || {
                vec![Instruction::LocalGet(4), Instruction::LocalGet(1), Instruction::I32Load(at(4)), Instruction::I32Const(1000), Instruction::I32Add, Instruction::I32Store(MEM), Instruction::I32Const(0)]
            }),
            ("AllowReclaim", "yes", "", || vec![Instruction::LocalGet(4), Instruction::I32Const(1), Instruction::I32Store(MEM), Instruction::I32Const(0)]),
        ],
        sends: "",
        store: 16,
    }
}

/// A mod whose AllowReclaim handler answers no (`answer` 2) or has no opinion (0).
fn answers(name: &'static str, answer: i32) -> Spec {
    let body: Body = if answer == 2 {
        || vec![Instruction::LocalGet(4), Instruction::I32Const(2), Instruction::I32Store(MEM), Instruction::I32Const(0)]
    } else {
        || vec![Instruction::I32Const(0)]
    };
    Spec { name, imports: &[], handlers: vec![("AllowReclaim", "answer", "", body)], sends: "", store: 0 }
}

#[test]
fn an_event_an_allow_and_a_value_hook() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-kinds");
    let mut m = machine(&resolve_set(&ts, &[notes()]));
    assert_eq!(get(&mut m, 5000), 6000, "Value: the handler's value");
    set(&mut m, 5000, 7);
    assert_eq!(store_bytes(&m, 0, 4), 7u32.to_le_bytes(), "Event: the handler wrote its store");
    let us = units(&mut m);
    assert_eq!(reclaim(&mut m, us[1], us[2]), 1, "Allow: a yes overrules the engine's overrulable refusal");
    m.store.data().mem.w32(us[2] + L::Unit::flags, 2);
    assert_eq!(reclaim(&mut m, us[1], us[2]), 0, "a refusal the module marks 0 stays");
}

#[test]
fn a_no_wins_over_a_yes() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-no");
    let mut both = machine(&resolve_set(&ts, &[notes(), answers("Naysayer", 2)]));
    let us = units(&mut both);
    assert_eq!(reclaim(&mut both, us[1], us[2]), 0);
    let mut quiet = machine(&resolve_set(&ts, &[notes(), answers("Quiet", 0)]));
    let us = units(&mut quiet);
    assert_eq!(reclaim(&mut quiet, us[1], us[2]), 1, "no opinion keeps the yes");
    let mut alone = machine(&resolve_set(&ts, &[answers("Quiet", 0)]));
    let us = units(&mut alone);
    assert_eq!(reclaim(&mut alone, us[1], us[2]), 0, "no opinion keeps the engine's refusal");
}

const S_IMPORTS: &[&str] = &["Send", "Outcome", "StoreWrite"];

/// Sends TARGETING_RESET (99) of weapon slot 0 of the unit whose block offset is the value set.
fn send_reset() -> Vec<Instruction<'static>> {
    let mut v = vec![
        Instruction::LocalGet(WIN),
        Instruction::I32Const(99),
        Instruction::I32Store(at(64)),
        Instruction::LocalGet(WIN),
        Instruction::LocalGet(1),
        Instruction::I32Load(at(8)),
        Instruction::I32Store(at(68)),
        Instruction::LocalGet(WIN),
        Instruction::I32Const(0),
        Instruction::I32Store(at(72)),
    ];
    v.extend(win(64));
    v.extend([Instruction::I32Const(12), Instruction::Call(imp(S_IMPORTS, "Send")), Instruction::Drop, Instruction::I32Const(0)]);
    v
}

/// The outcomes of tickets 1 and 2 into its store.
fn note_outcomes() -> Vec<Instruction<'static>> {
    let mut v = vec![
        Instruction::LocalGet(WIN),
        Instruction::I32Const(1),
        Instruction::Call(imp(S_IMPORTS, "Outcome")),
        Instruction::I32Store(at(80)),
        Instruction::LocalGet(WIN),
        Instruction::I32Const(2),
        Instruction::Call(imp(S_IMPORTS, "Outcome")),
        Instruction::I32Store(at(84)),
        Instruction::I32Const(0),
    ];
    v.extend(win(80));
    v.extend([
        Instruction::I32Const(8),
        Instruction::Call(imp(S_IMPORTS, "StoreWrite")),
        Instruction::Drop,
        Instruction::I32Const(0),
    ]);
    v
}

#[test]
fn two_handlers_spend_one_target_and_only_the_first_is_applied() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-spend");
    let spec = Spec {
        name: "Spender",
        imports: S_IMPORTS,
        handlers: vec![("CobSetValue", "first", "", send_reset), ("CobSetValue", "second", "", send_reset), ("CobGetValue", "check", "", note_outcomes)],
        sends: "99",
        store: 8,
    };
    let mut m = machine(&resolve_set(&ts, &[spec]));
    let us = units(&mut m);
    let off = m.store.data().off(us[1]);
    set(&mut m, 5000, off);
    let rec = record(&m, 0);
    let mem = m.store.data().mem;
    assert_eq!(mem.r32(rec + 4), 2, "two tickets");
    assert_eq!(mem.read(rec + 24, 2), [1, 0], "the first reset is applied, the second finds no target");
    assert_eq!((mem.r16(us[1] + 4), mem.r16(us[1] + 6)), (0, 0x8000));
    get(&mut m, 5000);
    assert_eq!(store_bytes(&m, 0, 8), [1, 0, 0, 0, 0, 0, 0, 0], "Outcome gives 1 and 0 to a later call");
}

#[test]
fn a_filter_keeps_the_module_from_raising() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-filter");
    let spec = Spec {
        name: "Picky",
        imports: &[],
        handlers: vec![("CobGetValue", "seven", r#"{"subjects": [2000]}"#, || vec![Instruction::LocalGet(4), Instruction::I32Const(7), Instruction::I32Store(MEM), Instruction::I32Const(0)])],
        sends: "",
        store: 0,
    };
    let mut m = machine(&resolve_set(&ts, &[spec]));
    assert_eq!(get(&mut m, 1000), 0);
    assert_eq!(raised(&m), 0, "subject 1000's bit is clear: the module makes no Raise call");
    assert_eq!(get(&mut m, 2000), 7);
    assert_eq!(raised(&m), 1);
}

const T_IMPORTS: &[&str] = &["Send", "Self", "Store", "StoreWrite"];

/// Counts its calls in its store, sends a reset, and traps.
fn count_send_trap() -> Vec<Instruction<'static>> {
    let mut v = vec![
        Instruction::LocalGet(WIN),
        Instruction::Call(imp(T_IMPORTS, "Self")),
        Instruction::Call(imp(T_IMPORTS, "Store")),
        Instruction::I32Load(MEM),
        Instruction::I32Const(1),
        Instruction::I32Add,
        Instruction::I32Store(at(96)),
        Instruction::I32Const(0),
    ];
    v.extend(win(96));
    v.extend([
        Instruction::I32Const(4),
        Instruction::Call(imp(T_IMPORTS, "StoreWrite")),
        Instruction::Drop,
        Instruction::LocalGet(WIN),
        Instruction::I32Const(99),
        Instruction::I32Store(at(64)),
    ]);
    v.extend(win(64));
    v.extend([Instruction::I32Const(12), Instruction::Call(imp(T_IMPORTS, "Send")), Instruction::Drop, Instruction::Unreachable]);
    v
}

#[test]
fn a_trapping_handler_drops_its_mod_the_same_way_on_two_machines() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-trap");
    let set_ = resolve_set(&ts, &[Spec { name: "Boom", imports: T_IMPORTS, handlers: vec![("CobGetValue", "boom", "", count_send_trap)], sends: "99", store: 4 }, notes()]);
    let run = || {
        let mut m = machine(&set_);
        assert_eq!(get(&mut m, 5000), 6000, "the next mod's handler still answers");
        let rec = record(&m, 0);
        let mem = m.store.data().mem;
        assert_eq!(mem.r32(rec), 1, "dropped");
        assert_eq!(mem.r32(rec + 4), 1, "its send had a ticket");
        assert_eq!(mem.r8(rec + 24), 0, "and was discarded");
        assert_eq!(store_bytes(&m, 0, 4), 1u32.to_le_bytes(), "its store write stays");
        assert_eq!(get(&mut m, 5000), 6000);
        assert_eq!(store_bytes(&m, 0, 4), 1u32.to_le_bytes(), "a dropped mod's handler is not called again");
        assert!(m.store.data().fatal.is_none(), "a handler's trap is not the match's");
        region_bytes(&m)
    };
    assert!(run() == run(), "the same region after the same calls");
}

const P_IMPORTS: &[&str] = &["Random", "Self", "FindMod", "StoreSize", "StoreWrite"];

/// A draw, Self, FindMod of its own name and mod 1's store size, into its store.
fn probe() -> Vec<Instruction<'static>> {
    let mut v = vec![
        Instruction::LocalGet(WIN),
        Instruction::I32Const(i32::from_le_bytes(*b"Prob")),
        Instruction::I32Store(at(128)),
        Instruction::LocalGet(WIN),
        Instruction::I32Const(i32::from_le_bytes(*b"e\0\0\0")),
        Instruction::I32Store(at(132)),
        Instruction::LocalGet(WIN),
        Instruction::Call(imp(P_IMPORTS, "Random")),
        Instruction::I32Store(at(80)),
        Instruction::LocalGet(WIN),
        Instruction::Call(imp(P_IMPORTS, "Self")),
        Instruction::I32Store(at(84)),
        Instruction::LocalGet(WIN),
    ];
    v.extend(win(128));
    v.extend([
        Instruction::Call(imp(P_IMPORTS, "FindMod")),
        Instruction::I32Store(at(88)),
        Instruction::LocalGet(WIN),
        Instruction::I32Const(1),
        Instruction::Call(imp(P_IMPORTS, "StoreSize")),
        Instruction::I32Store(at(92)),
        Instruction::I32Const(0),
    ]);
    v.extend(win(80));
    v.extend([Instruction::I32Const(16), Instruction::Call(imp(P_IMPORTS, "StoreWrite")), Instruction::Drop, Instruction::I32Const(0)]);
    v
}

#[test]
fn a_handler_draws_from_its_own_stream_and_finds_mods_and_stores() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-probe");
    let set_ = resolve_set(&ts, &[notes(), Spec { name: "Probe", imports: P_IMPORTS, handlers: vec![("CobSetValue", "probe", "", probe)], sends: "", store: 16 }]);
    let mut m = machine(&set_);
    let mut s = 7u64 ^ u64::from_le_bytes(set_.digest[..8].try_into().unwrap());
    splitmix64(&mut s);
    let mut stream = splitmix64(&mut s);
    assert_eq!(m.store.data().mem.r64(record(&m, 1) + 8), stream, "the second mod's stream is the seed's second output");
    set(&mut m, 5000, 1);
    let draw = (splitmix64(&mut stream) >> 32) as u32;
    let got = store_bytes(&m, 1, 16);
    let w = |i: usize| u32::from_le_bytes(got[4 * i..4 * i + 4].try_into().unwrap());
    assert_eq!([w(0), w(1), w(2), w(3)], [draw, 1, 1, 16]);
    assert_eq!(m.store.data().mem.r64(record(&m, 1) + 8), stream);
}

#[test]
fn a_store_survives_a_region_round_trip_with_an_equal_hash() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-trip");
    let set_ = resolve_set(&ts, &[notes()]);
    let mut a = machine(&set_);
    set(&mut a, 5000, 7);
    crate::play::lockstep::end_of_tick(&mut a.store, 8).unwrap();
    let bytes = region_bytes(&a);
    let mut b = machine(&set_);
    set(&mut b, 5000, 9);
    {
        let h = b.store.data();
        h.mem.write(h.mod_region.as_ref().unwrap().base, &bytes);
    }
    crate::play::lockstep::end_of_tick(&mut a.store, 9).unwrap();
    crate::play::lockstep::end_of_tick(&mut b.store, 9).unwrap();
    let sync = |m: &mut Machine| crate::play::lockstep::sync_hash(&mut m.store).unwrap();
    let ha = sync(&mut a);
    assert_eq!(ha, sync(&mut b), "the saved digests and marks stand, and a write before the restore marks nothing");
    assert_eq!(store_bytes(&b, 0, 4), 7u32.to_le_bytes());
    let mut c = machine(&set_);
    crate::play::lockstep::end_of_tick(&mut c.store, 9).unwrap();
    assert_ne!(sync(&mut c), ha, "the store's digest is in the hash");
    set(&mut a, 5000, 7);
    crate::play::lockstep::end_of_tick(&mut a.store, 10).unwrap();
    crate::play::lockstep::end_of_tick(&mut c.store, 10).unwrap();
    let h = c.store.data();
    let r = h.mod_region.as_ref().unwrap();
    h.mem.write(r.base + r.layout.mods[0].store, &7u32.to_le_bytes());
    crate::play::lockstep::end_of_tick(&mut c.store, 11).unwrap();
    let h = c.store.data();
    let r = h.mod_region.as_ref().unwrap();
    let a0 = r.layout.mods[0];
    assert_eq!(h.mem.read(r.base + a0.store_digest, 32), crate::mods::h_sync(&vec![0; a0.store_size as usize]), "a direct write to a store is not hashed");
}

fn checked(wasm: &[u8], imports: &[&str]) -> Result<(), String> {
    let imports: Vec<String> = imports.iter().map(|s| s.to_string()).collect();
    let entry = super::handler_module::Entry { imports: &imports, exports: &["h".to_string()], window: 32768 };
    super::handler_module::check(wasm, &entry).map(|_| ())
}

#[test]
fn a_handler_module_imports_places_and_meters_only_as_its_entry_and_the_fuel_rule_allow() {
    let zero: Body = || vec![Instruction::I32Const(0)];
    let with = |x: Extra| build(&[], &[("h", zero)], &x);
    let wasm = handler_module(&["Raise"], &[("h", zero)]);
    assert_eq!(checked(&wasm, &["Raise"]).unwrap_err(), "has import hooks.Raise, which its entry doesn't allow");
    let wasm = handler_module(&["Send"], &[("h", zero)]);
    assert_eq!(checked(&wasm, &["Send"]), Ok(()));
    assert_eq!(checked(&wasm, &[]).unwrap_err(), "has import hooks.Send, which its entry doesn't allow");
    let wasm = handler_module(&[], &[("h", zero), ("foo", zero)]);
    assert_eq!(checked(&wasm, &[]).unwrap_err(), "has export foo, which its entry doesn't allow");
    assert_eq!(checked(&with(Extra { absolute: true, ..Default::default() }), &[]).unwrap_err(), "doesn't import env.__memory_base, so it isn't relocatable");
    assert_eq!(checked(&with(Extra { data: Some((32760, &[1; 8])), relocs: Some((0, 4)), got: true, ..Default::default() }), &[]), Ok(()));
    assert_eq!(checked(&with(Extra { data: Some((32761, &[1; 8])), ..Default::default() }), &[]).unwrap_err(), "has data segment 0, which its entry doesn't allow", "past the window's end, wherever the window is");
    assert_eq!(checked(&with(Extra { imported_table: Some((1024, 1023)), ..Default::default() }), &[]), Ok(()), "a private table of the size it imports");
    assert_eq!(checked(&with(Extra { imported_table: Some((1025, 0)), ..Default::default() }), &[]).unwrap_err(), "has import env.__indirect_function_table, which its entry doesn't allow");
    assert_eq!(checked(&with(Extra { imported_table: Some((4, 4)), ..Default::default() }), &[]).unwrap_err(), "has element segment 0, which its entry doesn't allow");
    assert_eq!(checked(&with(Extra { own_table: Some(3), ..Default::default() }), &[]), Ok(()));
    assert_eq!(checked(&with(Extra { own_table: Some(4), ..Default::default() }), &[]).unwrap_err(), "has element segment 0, which its entry doesn't allow");
    assert_eq!(checked(&with(Extra { noop_fuel_set: true, ..Default::default() }), &[]).unwrap_err(), "has fuel metering in function 0, which its entry doesn't allow");
    let spin: Body = || vec![Instruction::Block(BlockType::Empty), Instruction::Loop(BlockType::Empty), Instruction::Br(0), Instruction::End, Instruction::End, Instruction::I32Const(0)];
    assert_eq!(checked(&handler_module(&[], &[("h", spin)]), &[]).unwrap_err(), "has fuel metering in function 2, which its entry doesn't allow");
    let refuel: Body = || vec![Instruction::I64Const(1000), Instruction::GlobalSet(FUEL), Instruction::I32Const(0)];
    assert_eq!(checked(&handler_module(&[], &[("h", refuel)]), &[]).unwrap_err(), "has fuel metering in function 2, which its entry doesn't allow");
    assert_eq!(checked(&with(Extra { own_global: true, ..Default::default() }), &[]).unwrap_err(), "has mutable global 8, which its entry doesn't allow", "a stack pointer of its own could not be reset");
    let grow: Body = || vec![Instruction::I32Const(1), Instruction::MemoryGrow(0)];
    assert_eq!(checked(&handler_module(&[], &[("h", grow)]), &[]).unwrap_err(), "has memory.grow in function 2, which its entry doesn't allow");
}

#[test]
fn a_mod_whose_module_breaks_the_rule_is_refused_with_its_part_named() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-refused");
    let set_ = resolve_set(&ts, &[Spec { name: "Loose", imports: &[], handlers: vec![("CobGetValue", "on_get", "", || vec![Instruction::I32Const(0)]), ("CobSetValue", "on_set", "", || vec![Instruction::I32Const(0)])], sends: "", store: 0 }]);
    let mut bad = set_.clone();
    bad.mods[0].manifest.hooks.truncate(1);
    bad.handlers.retain(|h| h.index == 0);
    activate(Some(Session { set: Some(Arc::new(bad.clone())), ..Default::default() }));
    let e = Machine::new().err();
    activate(None);
    let e = e.expect("refused");
    assert!(e.starts_with(&format!("mods: {}: module h has export on_set, which its entry doesn't allow", bad.mods[0].label())), "{e}");
}

const N_IMPORTS: &[&str] = &["Send", "StoreWrite"];

#[test]
fn a_send_of_a_kind_its_modules_apply_does_not_take_is_refused() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-group");
    let spec = Spec {
        name: "Grouper",
        imports: N_IMPORTS,
        handlers: vec![("CobSetValue", "group", "", || {
            let mut v = vec![Instruction::LocalGet(WIN), Instruction::I32Const(297), Instruction::I32Store(at(64)), Instruction::LocalGet(WIN)];
            v.extend(win(64));
            v.extend([Instruction::I32Const(112), Instruction::Call(imp(N_IMPORTS, "Send")), Instruction::I32Const(1), Instruction::I32Add, Instruction::I32Store(at(256)), Instruction::I32Const(0)]);
            v.extend(win(256));
            v.extend([Instruction::I32Const(4), Instruction::Call(imp(N_IMPORTS, "StoreWrite")), Instruction::Drop, Instruction::I32Const(0)]);
            v
        })],
        sends: "297",
        store: 4,
    };
    let mut m = machine(&resolve_set(&ts, &[spec]));
    set(&mut m, 5000, 1);
    assert_eq!(store_bytes(&m, 0, 4), 1u32.to_le_bytes(), "Send gave 0: ORDERS_GROUP_COMMAND is ExpandGroupCommand's");
    assert_eq!(m.store.data().mem.r32(record(&m, 0) + 4), 0, "no ticket");
}

#[test]
fn a_handler_calls_through_its_own_table() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-table");
    let spec = || Spec {
        name: "Indirect",
        imports: &[],
        handlers: vec![
            ("CobGetValue", "on_get", "", || {
                vec![
                    Instruction::LocalGet(0),
                    Instruction::LocalGet(1),
                    Instruction::LocalGet(2),
                    Instruction::LocalGet(3),
                    Instruction::LocalGet(4),
                    Instruction::I32Const(2),
                    Instruction::CallIndirect { type_index: 0, table_index: 0 },
                ]
            }),
            ("CobSetValue", "answer", "", || vec![Instruction::LocalGet(4), Instruction::I32Const(42), Instruction::I32Store(MEM), Instruction::I32Const(0)]),
        ],
        sends: "",
        store: 0,
    };
    let mut m = machine(&resolve_built(&ts, &[spec()], &[Extra { own_table: Some(2), ..Default::default() }]));
    assert_eq!(get(&mut m, 5000), 42, "slot 2 of the table it defines is its answer function");
    let mut m = machine(&resolve_built(&ts, &[spec()], &[Extra { imported_table: Some((3, 2)), ..Default::default() }]));
    assert_eq!(get(&mut m, 5000), 42, "and of the table it imports, at __table_base + 2");
}

/// Static data at window offset 256 (1000), a pointer to it at 260 that only __wasm_apply_data_relocs sets, the value number
/// pushed on its stack, and g_modRegion read through GOT.mem: out = value + 1000 + 1000 + (g_modRegion is the region's start).
fn relocatable() -> Vec<Instruction<'static>> {
    vec![
        Instruction::GlobalGet(STACK_POINTER),
        Instruction::I32Const(16),
        Instruction::I32Sub,
        Instruction::LocalTee(6),
        Instruction::GlobalSet(STACK_POINTER),
        Instruction::LocalGet(6),
        Instruction::LocalGet(1),
        Instruction::I32Load(at(4)),
        Instruction::I32Store(MEM),
        Instruction::LocalGet(4),
        Instruction::LocalGet(6),
        Instruction::I32Load(MEM),
        Instruction::LocalGet(WIN),
        Instruction::I32Load(at(256)),
        Instruction::I32Add,
        Instruction::LocalGet(WIN),
        Instruction::I32Load(at(260)),
        Instruction::I32Load(MEM),
        Instruction::I32Add,
        Instruction::GlobalGet(STACK_POINTER + 1),
        Instruction::I32Load(MEM),
        Instruction::I32Const((HOST_PAGES * 65536) as i32),
        Instruction::I32Eq,
        Instruction::I32Add,
        Instruction::I32Store(MEM),
        Instruction::LocalGet(6),
        Instruction::I32Const(16),
        Instruction::I32Add,
        Instruction::GlobalSet(STACK_POINTER),
        Instruction::I32Const(0),
    ]
}

fn relocatable_extra() -> Extra {
    Extra { data: Some((256, &[0xe8, 3, 0, 0])), relocs: Some((260, 256)), got: true, ..Default::default() }
}

fn relocatable_spec() -> Spec {
    Spec { name: "Anywhere", imports: &[], handlers: vec![("CobGetValue", "on_get", "", relocatable)], sends: "", store: 0 }
}

/// The mod "Anywhere": one relocatable handler module whose CobGetValue handler answers 7001 for value 5000 from any window.
pub(super) fn relocatable_entry(ts: &TestStore) -> Entry {
    entry(ts, &relocatable_spec(), &relocatable_extra())
}

#[test]
fn one_handler_module_answers_from_any_window() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-pic");
    let extra = relocatable_extra();
    let pic = relocatable_spec;
    let first = resolve_built(&ts, &[pic()], std::slice::from_ref(&extra));
    let quiet = answers("Quiet", 0);
    let second = resolve_built(&ts, &[quiet, pic()], &[Extra::default(), extra]);
    let mut seen = Vec::new();
    for set_ in [&first, &second] {
        let i = set_.mods.iter().position(|x| x.manifest.name == "Anywhere").unwrap();
        let (j, hm) = set_.handler_modules().into_iter().enumerate().find(|(_, hm)| matches!(hm.source, super::resolve::Source::Handler { mod_index, .. } if mod_index == i)).unwrap();
        let mut m = machine(set_);
        let base = m.store.data().mod_region.as_deref().unwrap().handler_base(j);
        seen.push((hm.digest, j, base));
        assert_eq!(get(&mut m, 5000), 7001, "its data, its relocated pointer, its stack and its data word, at {base}");
        let mem = m.store.data().mem;
        assert_eq!(mem.r32(base + 260), base + 256, "__wasm_apply_data_relocs ran once at the load");
        assert_eq!(mem.r32(base + 32768 - 16), 5000, "the stack starts at the window's end");
        assert_eq!(mem.r32(base + 16), HOST_PAGES * 65536, "the engine writes g_modRegion at its offset in the window");
    }
    assert_eq!(seen[0].0, seen[1].0, "one module, one digest");
    assert_eq!((seen[0].1, seen[1].1), (0, 1), "the first handler module of one set and the second of the other");
    assert_ne!(seen[0].2, seen[1].2, "two windows");
}

/// Lowers __stack_pointer by 16 and traps for value 5001; otherwise answers the lowered value and raises it again.
fn lower_then_trap() -> Vec<Instruction<'static>> {
    vec![
        Instruction::GlobalGet(STACK_POINTER),
        Instruction::I32Const(16),
        Instruction::I32Sub,
        Instruction::GlobalSet(STACK_POINTER),
        Instruction::LocalGet(1),
        Instruction::I32Load(at(4)),
        Instruction::I32Const(5001),
        Instruction::I32Eq,
        Instruction::If(BlockType::Empty),
        Instruction::Unreachable,
        Instruction::End,
        Instruction::LocalGet(4),
        Instruction::GlobalGet(STACK_POINTER),
        Instruction::I32Store(MEM),
        Instruction::GlobalGet(STACK_POINTER),
        Instruction::I32Const(16),
        Instruction::I32Add,
        Instruction::GlobalSet(STACK_POINTER),
        Instruction::I32Const(0),
    ]
}

#[test]
fn a_trap_with_the_stack_lowered_leaves_the_next_match_its_whole_stack() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-stack");
    let set_ = resolve_set(&ts, &[Spec { name: "Deep", imports: &[], handlers: vec![("CobGetValue", "on_get", "", lower_then_trap)], sends: "", store: 0 }]);
    let mut m = machine(&set_);
    let top = m.store.data().mod_region.as_deref().unwrap().handler_base(0) + 32768;
    assert_eq!(get(&mut m, 5002), (top - 16) as i32);
    get(&mut m, 5001);
    assert_eq!(m.store.data().mem.r32(record(&m, 0)), 1, "dropped");
    {
        let h = m.store.data();
        h.mod_region.as_ref().unwrap().start_match(&h.mem, 7);
    }
    hooks::load_point(&mut m.store).unwrap();
    assert_eq!(m.store.data().mem.r32(record(&m, 0)), 0, "running again in the next match");
    assert_eq!(get(&mut m, 5002), (top - 16) as i32, "the stack starts at the window's end again");
}

#[test]
fn a_store_write_marks_its_store_for_the_next_digest_step() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-mark");
    let mut m = machine(&resolve_set(&ts, &[notes()]));
    let at = |m: &Machine| {
        let h = m.store.data();
        let r = h.mod_region.as_ref().unwrap();
        r.base + r.layout.mods[0].store_digest
    };
    let digest = |m: &Machine| m.store.data().mem.read(at(m), 32);
    let zero = digest(&m);
    set(&mut m, 5000, 7);
    assert_eq!(store_bytes(&m, 0, 4), 7u32.to_le_bytes());
    assert_eq!(m.store.data().mem.r32(record(&m, 0) + 20), 1, "StoreWrite sets storeMarked");
    crate::play::lockstep::end_of_tick(&mut m.store, 30).unwrap();
    assert_eq!((digest(&m), m.store.data().mem.r32(record(&m, 0) + 20)), (zero.clone(), 1), "no digest on a sync tick");
    crate::play::lockstep::end_of_tick(&mut m.store, 31).unwrap();
    assert_eq!(digest(&m), crate::mods::h_sync(&store_bytes(&m, 0, 16)));
    assert_eq!(m.store.data().mem.r32(record(&m, 0) + 20), 0);
    let with = crate::play::lockstep::sync_hash(&mut m.store).unwrap();
    m.store.data().mem.write(at(&m), &zero);
    assert_ne!(crate::play::lockstep::sync_hash(&mut m.store).unwrap(), with, "the written store's digest changes H_sync");
}
