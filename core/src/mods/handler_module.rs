//! The loader's checks of a handler module (`specs/hooks.md`, section 2): what it may export, import and place in the
//! shared memory and table, and that it meters itself as fuel rule v1 states, since the engine trusts the counter it sets.
use super::hooks::{DATA_WORDS, SIGNATURES};
use wasmparser::{BlockType, DataKind, ElementItems, ElementKind, ExternalKind, Operator as O, Parser, Payload, TypeRef, ValType};

/// What the part's entry and the set allow the module.
pub struct Entry<'a> {
    /// The `hooks` names the part lists.
    pub imports: &'a [String],
    /// The exports its handlers name.
    pub exports: &'a [String],
    pub data_base: u32,
    pub window: u32,
    pub table_base: u32,
    pub table_slots: u32,
}

type Sig = (Vec<ValType>, Vec<ValType>);

#[derive(Default)]
struct Parsed<'a> {
    types: Vec<Option<Sig>>,
    imports: Vec<(String, String, TypeRef)>,
    funcs: Vec<u32>,
    globals: Vec<(ValType, bool)>,
    imported_globals: u32,
    exports: Vec<(String, ExternalKind, u32)>,
    start: bool,
    data: Vec<Option<(u64, u64)>>,
    elements: Vec<Option<(u64, u64)>>,
    bodies: Vec<wasmparser::FunctionBody<'a>>,
}

fn constant(e: &wasmparser::ConstExpr) -> Option<u64> {
    match e.get_operators_reader().read().ok()? {
        O::I32Const { value } => Some(value as u32 as u64),
        _ => None,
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
                }
            }
            Payload::ExportSection(r) => {
                for e in r {
                    let e = e.map_err(|e| e.to_string())?;
                    p.exports.push((e.name.to_string(), e.kind, e.index));
                }
            }
            Payload::StartSection { .. } => p.start = true,
            Payload::DataSection(r) => {
                for d in r {
                    let d = d.map_err(|e| e.to_string())?;
                    if let DataKind::Active { offset_expr, .. } = &d.kind {
                        p.data.push(constant(offset_expr).map(|a| (a, d.data.len() as u64)));
                    }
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
                        let at = constant(&offset_expr).filter(|_| table_index.unwrap_or(0) == 0);
                        p.elements.push(at.map(|a| (a, n)));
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
pub fn check(wasm: &[u8], e: &Entry) -> Result<(), String> {
    use ValType::{I32, I64};
    let p = parse(wasm)?;
    let sig_of = |f: u32| p.funcs.get(f as usize).and_then(|t| p.types.get(*t as usize)).cloned().flatten();
    for (name, kind, _) in &p.exports {
        let allowed = match kind {
            ExternalKind::Func => e.exports.contains(name) || name == "__fuel_set" || name == "__fuel_get",
            ExternalKind::Global => true,
            _ => false,
        };
        if !allowed {
            return Err(not_allowed("export", name));
        }
    }
    for (name, kind, _) in &p.exports {
        if *kind == ExternalKind::Global && !DATA_WORDS.contains(&name.as_str()) {
            return Err(not_allowed("data word", name));
        }
    }
    for (group, name, ty) in &p.imports {
        let allowed = match (group.as_str(), name.as_str(), ty) {
            ("env", "memory", TypeRef::Memory(_)) | ("env", "__indirect_function_table", TypeRef::Table(_)) => true,
            ("hooks", n, TypeRef::Func(_)) => n != "Raise" && e.imports.iter().any(|x| x == n),
            _ => false,
        };
        if !allowed {
            return Err(not_allowed("import", format!("{group}.{name}")));
        }
    }
    let end = e.data_base as u64 + e.window as u64;
    for d in &p.data {
        match d {
            Some((at, n)) if *at >= e.data_base as u64 && at + n <= end => {}
            Some((at, _)) => return Err(not_allowed("data segment", at)),
            None => return Err(not_allowed("data segment", "at a computed offset")),
        }
    }
    let slots_end = e.table_base as u64 + e.table_slots as u64;
    for el in &p.elements {
        match el {
            Some((at, n)) if *at >= e.table_base as u64 && at + n <= slots_end => {}
            Some((at, _)) => return Err(not_allowed("element segment", at)),
            None => return Err(not_allowed("element segment", "at a computed offset")),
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
    let (Some(fs), Some(fg)) = (export("__fuel_set"), export("__fuel_get")) else {
        return Err("doesn't export __fuel_set and __fuel_get".to_string());
    };
    if sig_of(fs) != Some((vec![I64], vec![])) || sig_of(fg) != Some((vec![], vec![I64])) {
        return Err("doesn't export __fuel_set(i64) and __fuel_get() -> i64".to_string());
    }
    for w in DATA_WORDS {
        let i32_global = p.exports.iter().find(|(x, k, _)| x == w && *k == ExternalKind::Global).and_then(|(_, _, g)| p.globals.get(*g as usize)).is_some_and(|g| g.0 == I32);
        if !i32_global {
            return Err(format!("doesn't export the data word {w}"));
        }
    }
    fuel(&p, fs, fg).map_err(|why| format!("breaks fuel rule v1: {why}"))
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
/// top. A module that grows the memory or writes the table is refused with it: the shared memory and table are not its.
fn fuel(p: &Parsed, fs: u32, fg: u32) -> Result<(), String> {
    let imported = (p.funcs.len() - p.bodies.len()) as u32;
    let body = |f: u32| f.checked_sub(imported).and_then(|i| p.bodies.get(i as usize)).ok_or("__fuel_set or __fuel_get is imported".to_string());
    let (n, get) = operators(body(fg)?)?;
    let g = match (n, get.as_slice()) {
        (0, [O::GlobalGet { global_index }, O::End]) => *global_index,
        _ => return Err("__fuel_get is not global.get of its counter".to_string()),
    };
    if g < p.imported_globals || p.globals.get(g as usize) != Some(&(ValType::I64, true)) {
        return Err("the counter is not a mutable i64 global of the module's own".to_string());
    }
    if !matches!(operators(body(fs)?)?, (0, ref ops) if matches!(ops.as_slice(), [O::LocalGet { local_index: 0 }, O::GlobalSet { global_index }, O::End] if *global_index == g)) {
        return Err("__fuel_set is not global.set of the counter".to_string());
    }
    for (i, b) in p.bodies.iter().enumerate() {
        let f = imported + i as u32;
        if f == fs || f == fg {
            continue;
        }
        let (_, ops) = operators(b)?;
        if !step(&ops, g) {
            return Err(format!("function {f} doesn't take a step at its entry"));
        }
        let mut sets = vec![3];
        for (k, op) in ops.iter().enumerate() {
            match op {
                O::Loop { .. } => {
                    if !step(&ops[k + 1..], g) {
                        return Err(format!("function {f} doesn't take a step at the top of the loop at operator {k}"));
                    }
                    sets.push(k + 4);
                }
                O::GlobalSet { global_index } if *global_index == g && !sets.contains(&k) => {
                    return Err(format!("function {f} writes the counter at operator {k}"));
                }
                O::MemoryGrow { .. } | O::TableSet { .. } | O::TableGrow { .. } | O::TableFill { .. } | O::TableCopy { .. } | O::TableInit { .. } => {
                    return Err(format!("function {f} grows the memory or writes the table at operator {k}"));
                }
                _ => {}
            }
        }
    }
    Ok(())
}
