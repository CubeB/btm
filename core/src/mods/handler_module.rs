//! The loader's checks of a handler module (`specs/hooks.md`, section 2): what it may export, import and place in its
//! window and its own function table, and that it meters itself as fuel rule v1 states, since the engine trusts the counter it sets.
use super::hooks::{DATA_WORDS, SIGNATURES};
use wasmparser::{BlockType, DataKind, ElementItems, ElementKind, ExternalKind, Operator as O, Parser, Payload, TypeRef, ValType};

/// The most slots a handler module's imported table may ask for.
pub const TABLE_CAP: u64 = 1024;

/// The functions a relocatable module may export for the engine to call once after instantiation, in the order it calls them.
pub const LOAD_CALLS: [&str; 2] = ["__wasm_apply_data_relocs", "__wasm_call_ctors"];

/// What the part's entry and the set allow the module.
pub struct Entry<'a> {
    /// The `hooks` names the part lists.
    pub imports: &'a [String],
    /// The exports its handlers name.
    pub exports: &'a [String],
    pub window: u32,
}

/// What the engine supplies a module that passed the checks.
#[derive(Debug, Default, PartialEq)]
pub struct Shape {
    /// Each data word's offset in the window.
    pub words: Vec<(String, u32)>,
    /// The size of its imported table, when it imports one.
    pub table: Option<u32>,
}

type Sig = (Vec<ValType>, Vec<ValType>);

/// A segment's offset: a constant, a global plus a constant, or another expression.
#[derive(Clone, Copy)]
enum At {
    Const(u64),
    Global(u32, u64),
    Other,
}

#[derive(Default)]
struct Parsed<'a> {
    types: Vec<Option<Sig>>,
    imports: Vec<(String, String, TypeRef)>,
    funcs: Vec<u32>,
    globals: Vec<(ValType, bool)>,
    imported_globals: u32,
    /// The defined globals' constant values.
    inits: Vec<At>,
    /// The minimum sizes of its tables, imported first.
    tables: Vec<u64>,
    exports: Vec<(String, ExternalKind, u32)>,
    start: bool,
    /// The data segments: their offsets and lengths, None for a passive one.
    data: Vec<Option<(u32, At, u64)>>,
    /// The active element segments: table, offset and length.
    elements: Vec<(u32, At, u64)>,
    bodies: Vec<wasmparser::FunctionBody<'a>>,
}

fn at(e: &wasmparser::ConstExpr) -> At {
    let ops: Vec<_> = e.get_operators_reader().into_iter().map_while(Result::ok).collect();
    let c = |v: &i32| *v as u32 as u64;
    match ops.as_slice() {
        [O::I32Const { value }, O::End] => At::Const(c(value)),
        [O::GlobalGet { global_index }, O::End] => At::Global(*global_index, 0),
        [O::GlobalGet { global_index }, O::I32Const { value }, O::I32Add, O::End] => At::Global(*global_index, c(value)),
        _ => At::Other,
    }
}

fn parse(wasm: &[u8]) -> Result<Parsed<'_>, String> {
    let mut p = Parsed::default();
    for payload in Parser::new(0).parse_all(wasm) {
        match payload.map_err(|e| e.to_string())? {
            Payload::TypeSection(r) => {
                for g in r.into_iter() {
                    for st in g.map_err(|e| e.to_string())?.types() {
                        p.types.push(match &st.composite_type.inner {
                            wasmparser::CompositeInnerType::Func(f) => Some((f.params().to_vec(), f.results().to_vec())),
                            _ => None,
                        });
                    }
                }
            }
            Payload::ImportSection(r) => {
                for i in r {
                    let i = i.map_err(|e| e.to_string())?;
                    match i.ty {
                        TypeRef::Func(t) => p.funcs.push(t),
                        TypeRef::Global(g) => {
                            p.globals.push((g.content_type, g.mutable));
                            p.imported_globals += 1;
                        }
                        TypeRef::Table(t) => p.tables.push(t.initial),
                        _ => {}
                    }
                    p.imports.push((i.module.to_string(), i.name.to_string(), i.ty));
                }
            }
            Payload::FunctionSection(r) => {
                for t in r {
                    p.funcs.push(t.map_err(|e| e.to_string())?);
                }
            }
            Payload::GlobalSection(r) => {
                for g in r {
                    let g = g.map_err(|e| e.to_string())?;
                    p.globals.push((g.ty.content_type, g.ty.mutable));
                    p.inits.push(at(&g.init_expr));
                }
            }
            Payload::ExportSection(r) => {
                for e in r {
                    let e = e.map_err(|e| e.to_string())?;
                    p.exports.push((e.name.to_string(), e.kind, e.index));
                }
            }
            Payload::TableSection(r) => {
                for t in r {
                    p.tables.push(t.map_err(|e| e.to_string())?.ty.initial);
                }
            }
            Payload::StartSection { .. } => p.start = true,
            Payload::DataSection(r) => {
                for d in r {
                    let d = d.map_err(|e| e.to_string())?;
                    p.data.push(match &d.kind {
                        DataKind::Active { memory_index, offset_expr } => Some((*memory_index, at(offset_expr), d.data.len() as u64)),
                        DataKind::Passive => None,
                    });
                }
            }
            Payload::ElementSection(r) => {
                for e in r {
                    let e = e.map_err(|e| e.to_string())?;
                    if let ElementKind::Active { table_index, offset_expr } = e.kind {
                        let n = match e.items {
                            ElementItems::Functions(f) => f.count(),
                            ElementItems::Expressions(_, x) => x.count(),
                        } as u64;
                        p.elements.push((table_index.unwrap_or(0), at(&offset_expr), n));
                    }
                }
            }
            Payload::CodeSectionEntry(body) => p.bodies.push(body),
            _ => {}
        }
    }
    Ok(p)
}

fn not_allowed(what: &str, name: impl std::fmt::Display) -> String {
    format!("has {what} {name}, which its entry doesn't allow")
}

/// Checks a validated handler module. The error is the refusal's text after `module <part> `.
pub fn check(wasm: &[u8], e: &Entry) -> Result<Shape, String> {
    use ValType::{I32, I64};
    let p = parse(wasm)?;
    let sig_of = |f: u32| p.funcs.get(f as usize).and_then(|t| p.types.get(*t as usize)).cloned().flatten();
    let global_index = |n: &str| p.imports.iter().filter(|i| matches!(i.2, TypeRef::Global(_))).position(|i| i.0 == "env" && i.1 == n).map(|i| i as u32);
    let Some(memory_base) = global_index("__memory_base") else {
        return Err("doesn't import env.__memory_base, so it isn't relocatable".to_string());
    };
    for (name, kind, _) in &p.exports {
        let allowed = match kind {
            ExternalKind::Func => e.exports.contains(name) || ["__fuel_set", "__fuel_get"].contains(&name.as_str()) || LOAD_CALLS.contains(&name.as_str()),
            ExternalKind::Global => true,
            _ => false,
        };
        if !allowed {
            return Err(not_allowed("export", name));
        }
    }
    let mut words = Vec::new();
    for (name, kind, g) in &p.exports {
        if *kind != ExternalKind::Global {
            continue;
        }
        let offset = match g.checked_sub(p.imported_globals).and_then(|i| p.inits.get(i as usize)) {
            Some(At::Const(off)) if p.globals[*g as usize].0 == I32 && off + 4 <= e.window as u64 => Some(*off as u32),
            _ => None,
        };
        match offset {
            Some(off) if DATA_WORDS.contains(&name.as_str()) => words.push((name.clone(), off)),
            _ => return Err(not_allowed("data word", name)),
        }
    }
    let global = |ty: &TypeRef, mutable: bool| matches!(ty, TypeRef::Global(g) if g.content_type == I32 && g.mutable == mutable);
    let mut table = None;
    for (group, name, ty) in &p.imports {
        let allowed = match (group.as_str(), name.as_str(), ty) {
            ("env", "memory", TypeRef::Memory(_)) => true,
            ("env", "__memory_base" | "__table_base", _) => global(ty, false),
            ("env", "__stack_pointer", _) => global(ty, true),
            ("env", "__indirect_function_table", TypeRef::Table(t)) if t.element_type == wasmparser::RefType::FUNCREF && t.initial <= TABLE_CAP => {
                table = Some(t.initial as u32);
                true
            }
            ("GOT.mem", w, _) => (global(ty, true) || global(ty, false)) && words.iter().any(|(x, _)| x == w),
            ("hooks", n, TypeRef::Func(_)) => n != "Raise" && e.imports.iter().any(|x| x == n),
            _ => false,
        };
        if !allowed {
            return Err(not_allowed("import", format!("{group}.{name}")));
        }
    }
    let table_base = global_index("__table_base");
    for (i, d) in p.data.iter().enumerate() {
        match d {
            Some((0, At::Global(g, off), n)) if *g == memory_base && off + n <= e.window as u64 => {}
            _ => return Err(not_allowed("data segment", i)),
        }
    }
    for (i, (t, at, n)) in p.elements.iter().enumerate() {
        let off = match at {
            At::Const(off) => Some(*off),
            At::Global(g, off) if Some(*g) == table_base => Some(*off),
            _ => None,
        };
        if !off.zip(p.tables.get(*t as usize)).is_some_and(|(off, size)| off + n <= *size) {
            return Err(not_allowed("element segment", i));
        }
    }
    let imported = (p.funcs.len() - p.bodies.len()) as u32;
    for (i, b) in p.bodies.iter().enumerate() {
        let f = imported + i as u32;
        for op in operators(b)?.1 {
            match op {
                O::MemoryGrow { .. } => return Err(not_allowed("memory.grow in function", f)),
                O::TableSet { .. } | O::TableGrow { .. } | O::TableFill { .. } | O::TableCopy { .. } | O::TableInit { .. } => return Err(not_allowed("table write in function", f)),
                _ => {}
            }
        }
    }
    if p.start {
        return Err("has a start function, which its entry doesn't allow".to_string());
    }
    for (group, name, ty) in &p.imports {
        if let (TypeRef::Func(t), Some((_, args, ret))) = (ty, SIGNATURES.iter().find(|s| group == "hooks" && s.0 == name)) {
            let kinds = (args.iter().map(|s| s.to_string()).collect(), ret.to_string());
            if crate::linkcheck::kinds_types(&kinds).as_ref() != p.types.get(*t as usize).and_then(|s| s.as_ref()) {
                return Err(format!("imports hooks.{name} with other kinds than the group's"));
            }
        }
    }
    if let Some(n) = e.imports.iter().find(|n| !p.imports.iter().any(|(g, x, _)| g == "hooks" && x == *n)) {
        return Err(format!("doesn't import hooks.{n}, which its entry lists"));
    }
    let export = |n: &str| p.exports.iter().find(|(x, k, _)| x == n && *k == ExternalKind::Func).map(|(_, _, i)| *i);
    let handler = (vec![I32; 5], vec![I32]);
    for x in e.exports {
        if export(x).and_then(sig_of) != Some(handler.clone()) {
            return Err(format!("doesn't export {x} as a handler(hook, args, count, current, out)"));
        }
    }
    for x in LOAD_CALLS {
        if export(x).is_some_and(|f| sig_of(f) != Some((vec![], vec![]))) {
            return Err(format!("exports {x} with arguments or a result"));
        }
    }
    let (Some(fs), Some(fg)) = (export("__fuel_set"), export("__fuel_get")) else {
        return Err("doesn't export __fuel_set and __fuel_get".to_string());
    };
    if sig_of(fs) != Some((vec![I64], vec![])) || sig_of(fg) != Some((vec![], vec![I64])) {
        return Err("doesn't export __fuel_set(i64) and __fuel_get() -> i64".to_string());
    }
    if let Some(w) = DATA_WORDS.iter().find(|w| !words.iter().any(|(x, _)| x == *w)) {
        return Err(format!("doesn't export the data word {w}"));
    }
    let counter = fuel(&p, imported, fs, fg).map_err(|f| not_allowed("fuel metering in function", f))?;
    if let Some(g) = (p.imported_globals..p.globals.len() as u32).find(|g| *g != counter && p.globals[*g as usize].1) {
        return Err(not_allowed("mutable global", g));
    }
    Ok(Shape { words, table })
}

/// The ten operators of the rule's step on counter `g`: drop by 1, trap below zero.
fn step(ops: &[O], g: u32) -> bool {
    matches!(
        ops,
        [
            O::GlobalGet { global_index: a },
            O::I64Const { value: 1 },
            O::I64Sub,
            O::GlobalSet { global_index: b },
            O::GlobalGet { global_index: c },
            O::I64Const { value: 0 },
            O::I64LtS,
            O::If { blockty: BlockType::Empty },
            O::Unreachable,
            O::End,
            ..
        ] if *a == g && *b == g && *c == g
    )
}

fn operators<'a>(body: &wasmparser::FunctionBody<'a>) -> Result<(u32, Vec<O<'a>>), String> {
    let locals = body.get_locals_reader().map_err(|e| e.to_string())?.into_iter().map(|l| l.map(|(n, _)| n)).sum::<Result<u32, _>>().map_err(|e| e.to_string())?;
    let ops = body.get_operators_reader().map_err(|e| e.to_string())?.into_iter().collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    Ok((locals, ops))
}

/// Fuel rule v1 (`kit:docs/module-abi.md`, section 11.1), as `tools/meter.py` applies it: a mutable i64 global of the module's
/// own that only `__fuel_set` and the steps write, `__fuel_get` reads, and a step at every function entry and every loop
/// top. It gives the counter's index; the error is the index of the first function that breaks it.
fn fuel(p: &Parsed, imported: u32, fs: u32, fg: u32) -> Result<u32, u32> {
    let ops = |f: u32| f.checked_sub(imported).and_then(|i| p.bodies.get(i as usize)).and_then(|b| operators(b).ok()).ok_or(f);
    let g = match ops(fg)? {
        (0, get) => match get.as_slice() {
            [O::GlobalGet { global_index }, O::End] => *global_index,
            _ => return Err(fg),
        },
        _ => return Err(fg),
    };
    if g < p.imported_globals || p.globals.get(g as usize) != Some(&(ValType::I64, true)) {
        return Err(fg);
    }
    if !matches!(ops(fs)?, (0, ref set) if matches!(set.as_slice(), [O::LocalGet { local_index: 0 }, O::GlobalSet { global_index }, O::End] if *global_index == g)) {
        return Err(fs);
    }
    for f in imported..imported + p.bodies.len() as u32 {
        if f == fs || f == fg {
            continue;
        }
        let (_, ops) = ops(f)?;
        if !step(&ops, g) {
            return Err(f);
        }
        let mut sets = vec![3];
        for (k, op) in ops.iter().enumerate() {
            match op {
                O::Loop { .. } => {
                    if !step(&ops[k + 1..], g) {
                        return Err(f);
                    }
                    sets.push(k + 4);
                }
                O::GlobalSet { global_index } if *global_index == g && !sets.contains(&k) => return Err(f),
                _ => {}
            }
        }
    }
    Ok(g)
}
