//! The hook dispatch in a machine (`specs/hooks.md`), with handler modules built here: the kinds of hook, the combine rule, the
//! effects and their outcomes, filters, a trapping handler, the streams and the stores.
use super::hex;
use super::hooks::{self, SIGNATURES};
use super::input::Entry;
use super::machine_test::ONE_AT_A_TIME;
use super::region::{splitmix64, Region};
use super::resolve::{build_base, resolve, Resolved};
use super::session::{activate, Session};
use super::store::TestStore;
use crate::play::host::HOST_PAGES;
use crate::play::layout_gen as L;
use crate::play::machine::{call_i, Machine};
use crate::play::routes::Module;
use std::sync::Arc;
use wasm_encoder::*;

type Body = fn(u32) -> Vec<Instruction<'static>>;

const MEM: MemArg = MemArg { offset: 0, align: 2, memory_index: 0 };

fn at(offset: u64) -> MemArg {
    MemArg { offset, ..MEM }
}

fn imp(names: &[&str], n: &str) -> u32 {
    names.iter().position(|x| *x == n).unwrap() as u32
}

/// A handler module (`specs/hooks.md`, section 2): the memory, the `hooks` names it imports, a fuel counter that traps below
/// zero, its data words in its window at `base` and one export per handler.
fn handler_module(base: u32, imports: &[&str], handlers: &[(&str, Body)]) -> Vec<u8> {
    build(base, imports, handlers, Fault::None)
}

/// What a module of the table and refusal tests has beyond a plain handler module.
#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    NoopFuelSet,
    /// It imports the shared table.
    SharedTable,
    /// A table of its own of 4 slots, and an element segment of its last handler at this index.
    OwnTable(u32),
}

fn build(base: u32, imports: &[&str], handlers: &[(&str, Body)], fault: Fault) -> Vec<u8> {
    let mut types = TypeSection::new();
    types.ty().function([ValType::I32; 5], [ValType::I32]);
    types.ty().function([ValType::I64], []);
    types.ty().function([], [ValType::I64]);
    let mut im = ImportSection::new();
    im.import("env", "memory", MemoryType { minimum: 1, maximum: None, memory64: false, shared: false, page_size_log2: None });
    for (k, n) in imports.iter().enumerate() {
        let (_, args, ret) = SIGNATURES.iter().find(|s| s.0 == *n).unwrap();
        types.ty().function(args.iter().map(|_| ValType::I32), (*ret != "void").then_some(ValType::I32));
        im.import("hooks", n, EntityType::Function(3 + k as u32));
    }
    if fault == Fault::SharedTable {
        im.import("env", "__indirect_function_table", TableType { element_type: RefType::FUNCREF, minimum: 1, maximum: None, table64: false, shared: false });
    }
    let first = imports.len() as u32;
    let mut funcs = FunctionSection::new();
    let mut code = CodeSection::new();
    let mut exports = ExportSection::new();
    let mut globals = GlobalSection::new();
    globals.global(GlobalType { val_type: ValType::I64, mutable: true, shared: false }, &ConstExpr::i64_const(0));
    for (i, w) in hooks::DATA_WORDS.iter().enumerate() {
        globals.global(GlobalType { val_type: ValType::I32, mutable: false, shared: false }, &ConstExpr::i32_const((base + 4 * i as u32) as i32));
        exports.export(w, ExportKind::Global, 1 + i as u32);
    }
    funcs.function(1);
    let mut f = Function::new([]);
    if fault != Fault::NoopFuelSet {
        f.instruction(&Instruction::LocalGet(0)).instruction(&Instruction::GlobalSet(0));
    }
    f.instruction(&Instruction::End);
    code.function(&f);
    exports.export("__fuel_set", ExportKind::Func, first);
    funcs.function(2);
    let mut f = Function::new([]);
    f.instruction(&Instruction::GlobalGet(0)).instruction(&Instruction::End);
    code.function(&f);
    exports.export("__fuel_get", ExportKind::Func, first + 1);
    for (k, (name, body)) in handlers.iter().enumerate() {
        funcs.function(0);
        let mut f = Function::new([]);
        for i in [
            Instruction::GlobalGet(0),
            Instruction::I64Const(1),
            Instruction::I64Sub,
            Instruction::GlobalSet(0),
            Instruction::GlobalGet(0),
            Instruction::I64Const(0),
            Instruction::I64LtS,
            Instruction::If(BlockType::Empty),
            Instruction::Unreachable,
            Instruction::End,
        ] {
            f.instruction(&i);
        }
        for i in body(base) {
            f.instruction(&i);
        }
        f.instruction(&Instruction::End);
        code.function(&f);
        exports.export(name, ExportKind::Func, first + 2 + k as u32);
    }
    let mut m = wasm_encoder::Module::new();
    m.section(&types).section(&im).section(&funcs);
    if let Fault::OwnTable(_) = fault {
        let mut tables = TableSection::new();
        tables.table(TableType { element_type: RefType::FUNCREF, minimum: 4, maximum: None, table64: false, shared: false });
        m.section(&tables);
    }
    m.section(&globals).section(&exports);
    if let Fault::OwnTable(at) = fault {
        let mut el = ElementSection::new();
        el.active(None, &ConstExpr::i32_const(at as i32), Elements::Functions(std::borrow::Cow::Owned(vec![first + 1 + handlers.len() as u32])));
        m.section(&el);
    }
    m.section(&code);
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

/// Resolves the mods through a store, each handler module built for the window the resolved set gives it.
fn resolve_set(ts: &TestStore, specs: &[Spec]) -> Resolved {
    resolve_built(ts, specs, Fault::None)
}

/// As `resolve_set`, the first mod's module built with `fault`.
fn resolve_built(ts: &TestStore, specs: &[Spec], fault: Fault) -> Resolved {
    let put = |bases: &[u32]| -> Resolved {
        let entries: Vec<Entry> = specs
            .iter()
            .zip(bases)
            .enumerate()
            .map(|(i, (s, b))| {
                let handlers: Vec<(&str, Body)> = s.handlers.iter().map(|(_, e, _, body)| (*e, *body)).collect();
                let d = ts.put(&build(*b, s.imports, &handlers, if i == 0 { fault } else { Fault::None }));
                Entry { digest: ts.put(manifest(s, &hex(&d)).as_bytes()), settings: Vec::new() }
            })
            .collect();
        resolve(&entries, &ts.store(), &build_base(), None).unwrap()
    };
    let first = put(&vec![0; specs.len()]);
    let region = Region::new(&first, HOST_PAGES * 65536, 32768, 560).unwrap();
    let bases: Vec<u32> = (0..specs.len()).map(|j| region.handler_base(j)).collect();
    put(&bases)
}

fn machine(set: &Resolved) -> Machine {
    activate(Some(Session { set: Some(Arc::new(set.clone())), ..Default::default() }));
    let m = Machine::new();
    activate(None);
    let mut m = m.expect("the machine");
    m.init_state();
    {
        let h = m.store.data();
        h.mod_region.as_ref().unwrap().start_match(&h.mem, 7);
    }
    hooks::load_point(&mut m.store);
    m
}

/// Runs a one-script COB through scripts' `QueryScript` and returns its first local. The script has no unit.
fn run_cob(m: &mut Machine, ops: &[u32]) -> i32 {
    let h = m.store.data_mut();
    let sc = h.sim_alloc(1348).unwrap();
    let t = h.sim_alloc(48).unwrap();
    let code = h.sim_alloc(64).unwrap();
    let names = h.sim_alloc(32).unwrap();
    let out = h.sim_alloc(16).unwrap();
    let mem = h.mem;
    mem.fill(sc, 1348, 0);
    mem.fill(t, 48, 0);
    mem.fill(code, 64, 0);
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

const PUSH: u32 = 0x1002_1001;
const POP_LOCAL: u32 = 0x1002_3002;
const RETURN: u32 = 0x1006_5000;

fn get(m: &mut Machine, n: u32) -> i32 {
    run_cob(m, &[PUSH, n, 0x1004_2000, POP_LOCAL, 0, PUSH, 0, RETURN, 0])
}

fn set(m: &mut Machine, n: u32, v: u32) {
    run_cob(m, &[PUSH, n, PUSH, v, 0x1008_2000, PUSH, 0, RETURN, 0]);
}

/// Four units in the pool, of a type without 0x400 in `flags2`, so each reclaims only by a handler's yes; unit 1's weapon
/// slot 0 holds a target. Returns the units' addresses.
fn units(m: &mut Machine) -> Vec<u32> {
    let h = m.store.data_mut();
    let pool = h.sim_alloc(4 * 280).unwrap();
    let def = h.sim_alloc(585).unwrap();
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

fn store_bytes(m: &Machine, i: usize, n: usize) -> Vec<u8> {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    h.mem.read(r.base + r.layout.mods[i].store, n)
}

fn record(m: &Machine, i: usize) -> u32 {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    r.base + r.layout.mods[i].record
}

fn region_bytes(m: &Machine) -> Vec<u8> {
    let h = m.store.data();
    let r = h.mod_region.as_ref().unwrap();
    h.mem.read(r.base, r.layout.size as usize)
}

fn raised(m: &Machine) -> u64 {
    m.store.data().hooks.as_ref().unwrap().raised
}

fn reclaim(m: &mut Machine, u: u32, t: u32) -> i32 {
    call_i(&mut m.store, Module::Units, "CanReclaim", &[u as i32, t as i32]).unwrap()
}

const A_IMPORTS: &[&str] = &["StoreWrite"];

/// CobSetValue: the value into its store. CobGetValue: 1000 more than the value number. AllowReclaim: yes.
fn notes() -> Spec {
    Spec {
        name: "Notes",
        imports: A_IMPORTS,
        handlers: vec![
            ("CobSetValue", "on_set", "", |_| {
                vec![Instruction::I32Const(0), Instruction::LocalGet(1), Instruction::I32Const(8), Instruction::I32Add, Instruction::I32Const(4), Instruction::Call(imp(A_IMPORTS, "StoreWrite")), Instruction::Drop, Instruction::I32Const(0)]
            }),
            ("CobGetValue", "on_get", "", |_| {
                vec![Instruction::LocalGet(4), Instruction::LocalGet(1), Instruction::I32Load(at(4)), Instruction::I32Const(1000), Instruction::I32Add, Instruction::I32Store(MEM), Instruction::I32Const(0)]
            }),
            ("AllowReclaim", "yes", "", |_| vec![Instruction::LocalGet(4), Instruction::I32Const(1), Instruction::I32Store(MEM), Instruction::I32Const(0)]),
        ],
        sends: "",
        store: 16,
    }
}

/// A mod whose AllowReclaim handler answers no (`answer` 2) or has no opinion (0).
fn answers(name: &'static str, answer: i32) -> Spec {
    let body: Body = if answer == 2 {
        |_| vec![Instruction::LocalGet(4), Instruction::I32Const(2), Instruction::I32Store(MEM), Instruction::I32Const(0)]
    } else {
        |_| vec![Instruction::I32Const(0)]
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
fn send_reset(base: u32) -> Vec<Instruction<'static>> {
    let e = (base + 64) as i32;
    vec![
        Instruction::I32Const(e),
        Instruction::I32Const(99),
        Instruction::I32Store(MEM),
        Instruction::I32Const(e),
        Instruction::LocalGet(1),
        Instruction::I32Load(at(8)),
        Instruction::I32Store(at(4)),
        Instruction::I32Const(e),
        Instruction::I32Const(0),
        Instruction::I32Store(at(8)),
        Instruction::I32Const(e),
        Instruction::I32Const(12),
        Instruction::Call(imp(S_IMPORTS, "Send")),
        Instruction::Drop,
        Instruction::I32Const(0),
    ]
}

/// The outcomes of tickets 1 and 2 into its store.
fn note_outcomes(base: u32) -> Vec<Instruction<'static>> {
    let o = (base + 80) as i32;
    vec![
        Instruction::I32Const(o),
        Instruction::I32Const(1),
        Instruction::Call(imp(S_IMPORTS, "Outcome")),
        Instruction::I32Store(MEM),
        Instruction::I32Const(o),
        Instruction::I32Const(2),
        Instruction::Call(imp(S_IMPORTS, "Outcome")),
        Instruction::I32Store(at(4)),
        Instruction::I32Const(0),
        Instruction::I32Const(o),
        Instruction::I32Const(8),
        Instruction::Call(imp(S_IMPORTS, "StoreWrite")),
        Instruction::Drop,
        Instruction::I32Const(0),
    ]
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
        handlers: vec![("CobGetValue", "seven", r#"{"subjects": [2000]}"#, |_| vec![Instruction::LocalGet(4), Instruction::I32Const(7), Instruction::I32Store(MEM), Instruction::I32Const(0)])],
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
fn count_send_trap(base: u32) -> Vec<Instruction<'static>> {
    let (w, e) = ((base + 96) as i32, (base + 64) as i32);
    vec![
        Instruction::I32Const(w),
        Instruction::Call(imp(T_IMPORTS, "Self")),
        Instruction::Call(imp(T_IMPORTS, "Store")),
        Instruction::I32Load(MEM),
        Instruction::I32Const(1),
        Instruction::I32Add,
        Instruction::I32Store(MEM),
        Instruction::I32Const(0),
        Instruction::I32Const(w),
        Instruction::I32Const(4),
        Instruction::Call(imp(T_IMPORTS, "StoreWrite")),
        Instruction::Drop,
        Instruction::I32Const(e),
        Instruction::I32Const(99),
        Instruction::I32Store(MEM),
        Instruction::I32Const(e),
        Instruction::I32Const(12),
        Instruction::Call(imp(T_IMPORTS, "Send")),
        Instruction::Drop,
        Instruction::Unreachable,
    ]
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
fn probe(base: u32) -> Vec<Instruction<'static>> {
    let (o, name) = ((base + 80) as i32, (base + 128) as i32);
    vec![
        Instruction::I32Const(name),
        Instruction::I32Const(i32::from_le_bytes(*b"Prob")),
        Instruction::I32Store(MEM),
        Instruction::I32Const(name),
        Instruction::I32Const(i32::from_le_bytes(*b"e\0\0\0")),
        Instruction::I32Store(at(4)),
        Instruction::I32Const(o),
        Instruction::Call(imp(P_IMPORTS, "Random")),
        Instruction::I32Store(MEM),
        Instruction::I32Const(o),
        Instruction::Call(imp(P_IMPORTS, "Self")),
        Instruction::I32Store(at(4)),
        Instruction::I32Const(o),
        Instruction::I32Const(name),
        Instruction::Call(imp(P_IMPORTS, "FindMod")),
        Instruction::I32Store(at(8)),
        Instruction::I32Const(o),
        Instruction::I32Const(1),
        Instruction::Call(imp(P_IMPORTS, "StoreSize")),
        Instruction::I32Store(at(12)),
        Instruction::I32Const(0),
        Instruction::I32Const(o),
        Instruction::I32Const(16),
        Instruction::Call(imp(P_IMPORTS, "StoreWrite")),
        Instruction::Drop,
        Instruction::I32Const(0),
    ]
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
    let entry = super::handler_module::Entry { imports: &imports, exports: &["h".to_string()], data_base: 0, window: 32768 };
    super::handler_module::check(wasm, &entry)
}

#[test]
fn a_handler_module_imports_places_and_meters_only_as_its_entry_and_the_fuel_rule_allow() {
    let zero: Body = |_| vec![Instruction::I32Const(0)];
    let wasm = handler_module(0, &["Raise"], &[("h", zero)]);
    assert_eq!(checked(&wasm, &["Raise"]).unwrap_err(), "has import hooks.Raise, which its entry doesn't allow");
    let wasm = handler_module(0, &["Send"], &[("h", zero)]);
    assert_eq!(checked(&wasm, &["Send"]), Ok(()));
    assert_eq!(checked(&wasm, &[]).unwrap_err(), "has import hooks.Send, which its entry doesn't allow");
    let wasm = handler_module(0, &[], &[("h", zero), ("foo", zero)]);
    assert_eq!(checked(&wasm, &[]).unwrap_err(), "has export foo, which its entry doesn't allow");
    let wasm = handler_module(40000, &[], &[("h", zero)]);
    assert_eq!(checked(&wasm, &[]), Ok(()), "no data segment: the data words are globals");
    assert_eq!(checked(&build(0, &[], &[("h", zero)], Fault::SharedTable), &[]).unwrap_err(), "has import env.__indirect_function_table, which its entry doesn't allow");
    assert_eq!(checked(&build(0, &[], &[("h", zero)], Fault::OwnTable(3)), &[]), Ok(()));
    assert_eq!(checked(&build(0, &[], &[("h", zero)], Fault::OwnTable(4)), &[]).unwrap_err(), "has element segment 4, which its entry doesn't allow");
    let e = checked(&build(0, &[], &[("h", zero)], Fault::NoopFuelSet), &[]).unwrap_err();
    assert!(e.starts_with("breaks fuel rule v1: __fuel_set"), "{e}");
    let spin: Body = |_| vec![Instruction::Block(BlockType::Empty), Instruction::Loop(BlockType::Empty), Instruction::Br(0), Instruction::End, Instruction::End, Instruction::I32Const(0)];
    let e = checked(&handler_module(0, &[], &[("h", spin)]), &[]).unwrap_err();
    assert!(e.starts_with("breaks fuel rule v1:") && e.contains("loop"), "{e}");
    let refuel: Body = |_| vec![Instruction::I64Const(1000), Instruction::GlobalSet(0), Instruction::I32Const(0)];
    let e = checked(&handler_module(0, &[], &[("h", refuel)]), &[]).unwrap_err();
    assert!(e.contains("writes the counter"), "{e}");
}

#[test]
fn a_mod_whose_module_breaks_the_rule_is_refused_with_its_part_named() {
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let ts = TestStore::new("hooks-refused");
    let set_ = resolve_set(&ts, &[Spec { name: "Loose", imports: &[], handlers: vec![("CobGetValue", "on_get", "", |_| vec![Instruction::I32Const(0)]), ("CobSetValue", "on_set", "", |_| vec![Instruction::I32Const(0)])], sends: "", store: 0 }]);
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
        handlers: vec![("CobSetValue", "group", "", |base| {
            let (e, o) = ((base + 64) as i32, (base + 256) as i32);
            vec![
                Instruction::I32Const(e),
                Instruction::I32Const(297),
                Instruction::I32Store(MEM),
                Instruction::I32Const(o),
                Instruction::I32Const(e),
                Instruction::I32Const(112),
                Instruction::Call(imp(N_IMPORTS, "Send")),
                Instruction::I32Const(1),
                Instruction::I32Add,
                Instruction::I32Store(MEM),
                Instruction::I32Const(0),
                Instruction::I32Const(o),
                Instruction::I32Const(4),
                Instruction::Call(imp(N_IMPORTS, "StoreWrite")),
                Instruction::Drop,
                Instruction::I32Const(0),
            ]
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
    let spec = Spec {
        name: "Indirect",
        imports: &[],
        handlers: vec![
            ("CobGetValue", "on_get", "", |_| {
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
            ("CobSetValue", "answer", "", |_| vec![Instruction::LocalGet(4), Instruction::I32Const(42), Instruction::I32Store(MEM), Instruction::I32Const(0)]),
        ],
        sends: "",
        store: 0,
    };
    let mut m = machine(&resolve_built(&ts, &[spec], Fault::OwnTable(2)));
    assert_eq!(get(&mut m, 5000), 42, "slot 2 of its own table is its answer function");
}
