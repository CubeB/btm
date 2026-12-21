//! The checks that a set of modules fits together: what each manifest declares, against the other manifests and the module's own binary.
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use wasmi::{Func, Store, Val, ValType};

/// The custom section of a module that holds its manifest (`tools/manifest.py embed`).
const SECTION: &str = "btm.manifest";

pub type WSig = (Vec<wasmparser::ValType>, Vec<wasmparser::ValType>);

/// What a module's binary says of itself.
#[derive(Default)]
pub struct Binary {
    pub funcs: HashMap<String, WSig>,
    pub imports: BTreeMap<(String, String), WSig>,
    /// the imports that are not functions
    pub others: Vec<(String, String)>,
    /// the exported globals, and whether each is an i32
    pub globals: HashMap<String, bool>,
    pub manifest: Option<Vec<u8>>,
}

impl Binary {
    pub fn read(wasm: &[u8]) -> Binary {
        use wasmparser::{ExternalKind, Parser, Payload, TypeRef, ValType as V};
        let mut b = Binary::default();
        let mut types: Vec<Option<WSig>> = Vec::new();
        let mut funcs: Vec<u32> = Vec::new();
        let mut globals: Vec<bool> = Vec::new();
        for p in Parser::new(0).parse_all(wasm) {
            let Ok(p) = p else { break };
            match p {
                Payload::TypeSection(r) => {
                    for g in r.into_iter().flatten() {
                        for st in g.types() {
                            types.push(match &st.composite_type.inner {
                                wasmparser::CompositeInnerType::Func(f) => Some((f.params().to_vec(), f.results().to_vec())),
                                _ => None,
                            });
                        }
                    }
                }
                Payload::ImportSection(r) => {
                    for i in r.into_iter().flatten() {
                        let at = (i.module.to_string(), i.name.to_string());
                        match i.ty {
                            TypeRef::Func(t) => {
                                funcs.push(t);
                                if let Some(Some(sig)) = types.get(t as usize) {
                                    b.imports.insert(at, sig.clone());
                                }
                            }
                            TypeRef::Global(g) => {
                                globals.push(g.content_type == V::I32);
                                b.others.push(at);
                            }
                            _ => b.others.push(at),
                        }
                    }
                }
                Payload::FunctionSection(r) => funcs.extend(r.into_iter().flatten()),
                Payload::GlobalSection(r) => globals.extend(r.into_iter().flatten().map(|g| g.ty.content_type == V::I32)),
                Payload::ExportSection(r) => {
                    for e in r.into_iter().flatten() {
                        match e.kind {
                            ExternalKind::Func => {
                                if let Some(Some(sig)) = funcs.get(e.index as usize).and_then(|t| types.get(*t as usize)) {
                                    b.funcs.insert(e.name.to_string(), sig.clone());
                                }
                            }
                            ExternalKind::Global => {
                                b.globals.insert(e.name.to_string(), globals.get(e.index as usize).copied().unwrap_or(false));
                            }
                            _ => {}
                        }
                    }
                }
                Payload::CustomSection(c) if c.name() == SECTION => b.manifest = Some(c.data().to_vec()),
                _ => {}
            }
        }
        b
    }
}

fn kind_type(k: &str) -> Option<Option<wasmparser::ValType>> {
    use wasmparser::ValType as V;
    match k {
        "int" | "linear" | "block" | "scratch" | "handle" => Some(Some(V::I32)),
        "f32" => Some(Some(V::F32)),
        "f64" => Some(Some(V::F64)),
        "void" => Some(None),
        _ => None,
    }
}

/// The WASM type of a signature, or None when it names an unknown kind.
pub fn kinds_types(sig: &Sig) -> Option<WSig> {
    let params = sig.0.iter().map(|k| kind_type(k).flatten()).collect::<Option<Vec<_>>>()?;
    Some((params, kind_type(&sig.1)?.into_iter().collect()))
}

/// How an adapter builds a callee argument or the caller's result.
#[derive(Clone, Debug)]
pub enum Src {
    Arg(usize),
    Const(i32),
}

#[derive(Clone, Debug)]
pub enum ResForm {
    Pass,
    Void,
    Const(i32),
}

#[derive(Clone, Debug)]
pub struct Adapter {
    pub args: Vec<Src>,
    pub result: ResForm,
}

pub type Sig = (Vec<String>, String);

pub fn parse_sig(v: &Value) -> Option<Sig> {
    let a = v.as_array()?;
    if a.len() != 2 {
        return None;
    }
    let kinds = a[0].as_array()?.iter().map(|k| k.as_str().map(|s| s.to_string())).collect::<Option<Vec<_>>>()?;
    Some((kinds, a[1].as_str()?.to_string()))
}

/// Builds an adapter between the caller's and the callee's signature (section 10.2), or says why it cannot.
pub fn build_adapter(spec: &Value, caller: &Sig, callee: &Sig) -> Option<Adapter> {
    let args = spec.get("args")?.as_array()?;
    if args.len() != callee.0.len() || args.len() > 16 || caller.0.len() > 16 {
        return None;
    }
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        match a {
            Value::Number(n) => {
                let idx = n.as_u64()? as usize;
                if idx >= caller.0.len() || caller.0[idx] != callee.0[i] {
                    return None;
                }
                out.push(Src::Arg(idx));
            }
            Value::Object(o) => {
                if callee.0[i] != "int" {
                    return None;
                }
                out.push(Src::Const(o.get("const")?.as_i64()? as i32));
            }
            _ => return None,
        }
    }
    let result = match spec.get("result")? {
        Value::String(s) if s == "pass" => {
            if caller.1 == "void" || caller.1 != callee.1 {
                return None;
            }
            ResForm::Pass
        }
        Value::String(s) if s == "void" => {
            if caller.1 != "void" {
                return None;
            }
            ResForm::Void
        }
        Value::Object(o) => {
            if caller.1 != "int" {
                return None;
            }
            ResForm::Const(o.get("const")?.as_i64()? as i32)
        }
        _ => return None,
    };
    Some(Adapter { args: out, result })
}

/// The adapter of a combined manifest, or of the core's, for a name of an older major.
pub fn find_adapter<'a>(manifest: &'a Value, iface: &str, from_major: u64, name: &str) -> Option<&'a Value> {
    manifest.get("adapters")?.as_array()?.iter().find(|x| {
        x.get("interface").and_then(|v| v.as_str()) == Some(iface)
            && x.get("from_major").and_then(|v| v.as_u64()) == Some(from_major)
            && x.get("name").and_then(|v| v.as_str()) == Some(name)
    })
}

pub fn val_type(k: &str) -> ValType {
    match k {
        "f32" => ValType::F32,
        "f64" => ValType::F64,
        _ => ValType::I32,
    }
}

/// An import of the host as a module built against an older major calls it: the old signature, whose arguments and result
/// pass the adapter to `target`, the host's function with the current signature (docs/module-abi.md, 10.2).
pub fn adapted_import<T>(store: &mut Store<T>, ad: Adapter, old: &Sig, cur: &Sig, target: Func) -> Func {
    let params: Vec<ValType> = old.0.iter().map(|k| val_type(k)).collect();
    let results: Vec<ValType> = if old.1 == "void" { vec![] } else { vec![val_type(&old.1)] };
    let ty = wasmi::FuncType::new(params, results);
    let callee_void = cur.1 == "void";
    Func::new(store, ty, move |mut ctx, args, out| {
        let conv: Vec<Val> = ad.args.iter().map(|a| match a { Src::Arg(i) => args[*i].clone(), Src::Const(c) => Val::I32(*c) }).collect();
        let mut res = if callee_void { vec![] } else { vec![Val::I32(0)] };
        if let Some(r) = res.first_mut() {
            *r = match &target.ty(&ctx).results()[0] {
                ValType::F32 => Val::F32(0.0f32.into()),
                ValType::F64 => Val::F64(0.0f64.into()),
                ValType::I64 => Val::I64(0),
                _ => Val::I32(0),
            };
        }
        target.call(&mut ctx, &conv, &mut res)?;
        if let Some(o) = out.first_mut() {
            *o = match &ad.result {
                ResForm::Const(c) => Val::I32(*c),
                _ => res[0].clone(),
            };
        }
        Ok(())
    })
}

/// An import whose provider has another signature: the adapter, the importer's signature and the provider's.
pub type Adapted = (Adapter, Sig, Sig);

/// A module of the set: its manifest and the imports that pass an adapter, by group and name.
pub struct Checked {
    pub manifest: Value,
    pub adapted: HashMap<(String, String), Adapted>,
}

/// Checks the modules `(name, binary)` against each other and the core's manifest. The error names the modules and the slot.
/// `payload_size` is the size the core gives the payload of an event kind.
pub fn check_set(core: &Value, set: &[(&str, &[u8])], payload_size: fn(u32) -> Option<usize>) -> Result<Vec<Checked>, String> {
    let mut mods: Vec<(Value, Binary)> = Vec::new();
    for (name, wasm) in set {
        let b = Binary::read(wasm);
        let text = b.manifest.as_ref().ok_or_else(|| format!("{name}: the module carries no manifest"))?;
        let m: Value = serde_json::from_slice(text).map_err(|e| format!("{name}: the manifest is not valid: {e}"))?;
        if m["name"].as_str() != Some(name) {
            return Err(format!("{name}: the manifest names the module {}", m["name"]));
        }
        let (built, ours) = (&m["layout"], &core["layout"]);
        if !built.is_u64() || built != ours {
            return Err(format!("{name}: built against record layout {built}, and the core provides {ours}"));
        }
        check_binary(name, &m, &b)?;
        for (kind, size) in object(&m["publishes"]) {
            let core_size = kind.parse().ok().and_then(payload_size);
            if core_size.is_none() || size.as_u64() != core_size.map(|n| n as u64) {
                let known = core_size.map_or("does not know the kind".to_string(), |n| format!("has {n}"));
                return Err(format!("{name}: publishes kind {kind} in {size} bytes, and the core {known}"));
            }
        }
        mods.push((m, b));
    }
    let mut providers: HashMap<&str, &Value> = HashMap::new();
    for (m, _) in &mods {
        let (name, iface) = (text(&m["name"]), text(&m["interface"]));
        if let Some(other) = providers.insert(iface, m) {
            return Err(format!("{name} and {}: both provide the interface {iface}", text(&other["name"])));
        }
        if core["majors"].get(iface).is_some() {
            return Err(format!("{name} and the core: both provide the interface {iface}"));
        }
        let placed = core["modules"].as_array().into_iter().flatten().find(|p| p["name"] == m["name"]);
        let native = |n: &str| core["signatures"][iface].get(n).is_some() || placed.is_some_and(|p| p["engine"].get(n).is_some());
        if let Some(slot) = object(&m["slots"]).find(|(n, _)| native(n)) {
            return Err(format!("{name} and the core: both provide {iface}.{}", slot.0));
        }
    }
    for (iface, calls) in object(&core["calls"]) {
        let Some(p) = providers.get(iface.as_str()) else { continue };
        let (name, major) = (text(&p["name"]), &p["majors"][iface]);
        if *major != calls["major"] {
            return Err(format!("the core and {name}: {iface} major {} against {major}", calls["major"]));
        }
        for (slot, want) in object(&calls["slots"]) {
            match p["slots"].get(slot) {
                None => return Err(format!("the core: nothing provides {iface}.{slot}")),
                Some(have) if have != want => return Err(format!("the core and {name}: {iface}.{slot} is {want} for the core and {have} in the module")),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for (m, _) in &mods {
        out.push(Checked { manifest: m.clone(), adapted: check_imports(core, &providers, m)? });
    }
    Ok(out)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn object(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}

fn check_imports(core: &Value, providers: &HashMap<&str, &Value>, m: &Value) -> Result<HashMap<(String, String), Adapted>, String> {
    let name = text(&m["name"]);
    let mut adapted = HashMap::new();
    for (group, slots) in object(&m["imports"]) {
        if let Some((slot, _)) = object(slots).next().filter(|_| m["majors"].get(group).is_none()) {
            return Err(format!("{name}: imports {group}.{slot} and states no major of {group}"));
        }
    }
    for (group, mine) in object(&m["majors"]) {
        let provider = providers.get(group.as_str()).copied();
        let (by, theirs) = match provider {
            Some(p) => (text(&p["name"]), &p["majors"][group]),
            None => ("the core", &core["majors"][group]),
        };
        let mut slots = object(&m["imports"][group]).peekable();
        let (Some(mine), Some(theirs)) = (mine.as_u64(), theirs.as_u64()) else {
            let slot = slots.peek().map(|(n, _)| format!(".{n}")).unwrap_or_default();
            return Err(format!("{name}: nothing provides {group}{slot}"));
        };
        if mine > theirs || (mine != theirs && slots.peek().is_none()) {
            return Err(format!("{name} and {by}: {group} major {mine} against {theirs}"));
        }
        for (slot, want) in slots {
            let have = provider
                .and_then(|p| p["slots"].get(slot))
                .or_else(|| core["signatures"][group].get(slot))
                .ok_or_else(|| format!("{name}: nothing provides {group}.{slot}"))?;
            if want == have {
                continue;
            }
            let differ = || format!("{name} and {by}: {group}.{slot} is {want} in major {mine} and {have} in major {theirs}");
            if mine == theirs {
                return Err(differ());
            }
            let spec = find_adapter(core, group, mine, slot).ok_or_else(differ)?;
            let (caller, callee) = (parse_sig(want).ok_or_else(differ)?, parse_sig(have).ok_or_else(differ)?);
            let ad = build_adapter(spec, &caller, &callee).ok_or_else(differ)?;
            adapted.insert((group.clone(), slot.clone()), (ad, caller, callee));
        }
    }
    Ok(adapted)
}

fn check_binary(name: &str, m: &Value, b: &Binary) -> Result<(), String> {
    let same = |at: String, declared: &Value, have: Option<&WSig>| match (parse_sig(declared).as_ref().and_then(kinds_types), have) {
        (None, _) => Err(format!("{name}: the manifest declares {at} as {declared}, which is no signature")),
        (_, None) => Err(format!("{name}: the manifest declares {at}, and the binary does not have it")),
        (Some(want), Some(have)) if want != *have => Err(format!("{name}: the manifest declares {at} as {declared}, and the binary has {have:?}")),
        _ => Ok(()),
    };
    for (slot, sig) in object(&m["slots"]) {
        same(format!("the slot {slot}"), sig, b.funcs.get(slot))?;
    }
    if let Some(extra) = b.funcs.keys().filter(|f| !matches!(f.as_str(), "__fuel_set" | "__fuel_get")).filter(|f| m["slots"].get(f.as_str()).is_none()).min() {
        return Err(format!("{name}: the binary exports {extra}, which the manifest does not declare"));
    }
    let exports: Vec<&str> = m["exports"].as_array().into_iter().flatten().map(text).collect();
    if exports.len() != object(&m["slots"]).count() || exports.iter().any(|e| m["slots"].get(e).is_none()) {
        return Err(format!("{name}: the exports and the slots of the manifest differ"));
    }
    for word in m["data"].as_array().into_iter().flatten().map(text) {
        if b.globals.get(word) != Some(&true) {
            return Err(format!("{name}: the manifest declares the data word {word}, and the binary does not have it"));
        }
    }
    let data = |g: &str| m["data"].as_array().into_iter().flatten().any(|d| d == g);
    if let Some(extra) = b.globals.keys().filter(|g| !data(g)).min() {
        return Err(format!("{name}: the binary exports the data word {extra}, which the manifest does not declare"));
    }
    for (group, slots) in object(&m["imports"]) {
        for (slot, sig) in object(slots) {
            same(format!("the import {group}.{slot}"), sig, b.imports.get(&(group.clone(), slot.clone())))?;
        }
    }
    if let Some((group, slot)) = b.imports.keys().find(|(g, n)| m["imports"][g].get(n).is_none()) {
        return Err(format!("{name}: the binary imports {group}.{slot}, which the manifest does not declare"));
    }
    if let Some((group, n)) = b.others.iter().find(|(g, n)| g != "env" || !matches!(n.as_str(), "memory" | "__indirect_function_table")) {
        return Err(format!("{name}: the binary imports {group}.{n}, which is no function"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use wasm_encoder as we;

    /// A binary with the imports, slots and data words of `declared`, which carries `carried`.
    fn wasm(declared: &Value, carried: Option<&Value>) -> Vec<u8> {
        let (mut types, mut imports, mut funcs) = (we::TypeSection::new(), we::ImportSection::new(), we::FunctionSection::new());
        let (mut globals, mut exports, mut code) = (we::GlobalSection::new(), we::ExportSection::new(), we::CodeSection::new());
        let enc = |t: &wasmparser::ValType| match t {
            wasmparser::ValType::F32 => we::ValType::F32,
            wasmparser::ValType::F64 => we::ValType::F64,
            _ => we::ValType::I32,
        };
        let mut n = 0;
        let mut ty = |sig: &Value| {
            let (p, r) = kinds_types(&parse_sig(sig).unwrap()).unwrap();
            types.ty().function(p.iter().map(enc), r.iter().map(enc));
            n += 1;
            n - 1
        };
        let mut at = 0;
        for (g, slots) in object(&declared["imports"]) {
            for (s, sig) in object(slots) {
                imports.import(g, s, we::EntityType::Function(ty(sig)));
                at += 1;
            }
        }
        for (s, sig) in object(&declared["slots"]) {
            funcs.function(ty(sig));
            exports.export(s, we::ExportKind::Func, at);
            at += 1;
            let mut f = we::Function::new([]);
            f.instruction(&we::Instruction::Unreachable).instruction(&we::Instruction::End);
            code.function(&f);
        }
        for (i, d) in declared["data"].as_array().into_iter().flatten().enumerate() {
            globals.global(we::GlobalType { val_type: we::ValType::I32, mutable: false, shared: false }, &we::ConstExpr::i32_const(0));
            exports.export(text(d), we::ExportKind::Global, i as u32);
        }
        let mut m = we::Module::new();
        m.section(&types).section(&imports).section(&funcs).section(&globals).section(&exports).section(&code);
        if let Some(c) = carried {
            let data = c.to_string().into_bytes();
            m.section(&we::CustomSection { name: SECTION.into(), data: (&data[..]).into() });
        }
        m.finish()
    }

    fn core() -> Value {
        json!({"layout": 1, "majors": {"services": 4}, "adapters": [],
               "signatures": {"services": {"Rand": [["int"], "int"]}, "b": {"Native": [[], "void"]}}})
    }
    fn a() -> Value {
        json!({"name": "a", "interface": "a", "layout": 1, "majors": {"a": 1, "b": 2, "services": 4}, "exports": ["Run"], "data": ["g_game"],
               "slots": {"Run": [[], "void"]},
               "imports": {"b": {"Get": [["int"], "block"], "Native": [[], "void"]}, "services": {"Rand": [["int"], "int"]}}})
    }
    fn b() -> Value {
        json!({"name": "b", "interface": "b", "layout": 1, "majors": {"b": 2}, "exports": ["Get"], "data": [], "slots": {"Get": [["int"], "block"]}, "imports": {}})
    }

    fn check(core: &Value, set: &[Value]) -> Result<Vec<Checked>, String> {
        let built: Vec<(String, Vec<u8>)> = set.iter().map(|m| (text(&m["name"]).to_string(), wasm(m, Some(m)))).collect();
        check_set(core, &built.iter().map(|(n, w)| (n.as_str(), &w[..])).collect::<Vec<_>>(), size)
    }
    fn size(kind: u32) -> Option<usize> {
        (kind == 80).then_some(36)
    }
    fn refused(core: &Value, set: &[Value], want: &str) {
        assert_eq!(check(core, set).err().as_deref(), Some(want));
    }

    #[test]
    fn a_set_that_fits() {
        assert!(check(&core(), &[a(), b()]).unwrap().iter().all(|c| c.adapted.is_empty()));
    }

    #[test]
    fn no_provider() {
        refused(&core(), &[a()], "a: nothing provides b.Get");
        let mut m = b();
        m["slots"] = json!({});
        m["exports"] = json!([]);
        refused(&core(), &[a(), m], "a: nothing provides b.Get");
        let mut c = core();
        c["signatures"]["services"] = json!({});
        refused(&c, &[a(), b()], "a: nothing provides services.Rand");
    }

    #[test]
    fn kinds_differ_where_the_wasm_types_agree() {
        let mut m = b();
        m["slots"]["Get"] = json!([["int"], "linear"]);
        refused(&core(), &[a(), m], r#"a and b: b.Get is [["int"],"block"] in major 2 and [["int"],"linear"] in major 2"#);
    }

    #[test]
    fn majors() {
        let mut m = a();
        m["majors"].as_object_mut().unwrap().remove("services");
        refused(&core(), &[m, b()], "a: imports services.Rand and states no major of services");
        let mut m = a();
        m["majors"]["view"] = json!(3);
        let mut c = core();
        c["majors"]["view"] = json!(4);
        refused(&c, &[m, b()], "a and the core: view major 3 against 4");
        let mut older = a();
        older["majors"]["services"] = json!(3);
        assert!(check(&core(), &[older, b()]).is_ok());
        let mut newer = a();
        newer["majors"]["services"] = json!(5);
        refused(&core(), &[newer, b()], "a and the core: services major 5 against 4");
    }

    #[test]
    fn what_the_core_calls() {
        let calls = |major: u64, slots: Value| {
            let mut c = core();
            c["calls"] = json!({"b": {"major": major, "slots": slots}, "absent": {"major": 1, "slots": {"Run": [[], "void"]}}});
            c
        };
        assert!(check(&calls(2, json!({"Get": [["int"], "block"]})), &[a(), b()]).is_ok());
        refused(&calls(1, json!({})), &[a(), b()], "the core and b: b major 1 against 2");
        refused(&calls(2, json!({"Tick": [[], "void"]})), &[a(), b()], "the core: nothing provides b.Tick");
        let want = r#"the core and b: b.Get is [[],"block"] for the core and [["int"],"block"] in the module"#;
        refused(&calls(2, json!({"Get": [[], "block"]})), &[a(), b()], want);
    }

    #[test]
    fn publishes() {
        let with = |p: Value| {
            let mut m = b();
            m["publishes"] = p;
            [a(), m]
        };
        assert!(check(&core(), &with(json!({"80": 36}))).is_ok());
        refused(&core(), &with(json!({"80": 32})), "b: publishes kind 80 in 32 bytes, and the core has 36");
        refused(&core(), &with(json!({"9": 8})), "b: publishes kind 9 in 8 bytes, and the core does not know the kind");
    }

    #[test]
    fn an_adapter_covers_a_major() {
        let mut m = b();
        m["majors"]["b"] = json!(3);
        m["slots"]["Get"] = json!([["int", "int"], "block"]);
        let set = [a(), m];
        refused(&core(), &set, r#"a and b: b.Get is [["int"],"block"] in major 2 and [["int","int"],"block"] in major 3"#);
        let mut c = core();
        c["adapters"] = json!([{"interface": "b", "from_major": 2, "name": "Get", "args": [0, {"const": 7}], "result": "pass"}]);
        let got = check(&c, &set).unwrap();
        let (ad, old, cur) = got[0].adapted[&("b".to_string(), "Get".to_string())].clone();

        let mut store = Store::new(&wasmi::Engine::default(), ());
        let target = Func::wrap(&mut store, |x: i32, y: i32| x * 10 + y);
        let f = adapted_import(&mut store, ad, &old, &cur, target);
        let mut out = [Val::I32(0)];
        f.call(&mut store, &[Val::I32(4)], &mut out).unwrap();
        assert!(matches!(out[0], Val::I32(47)));
    }

    #[test]
    fn two_providers() {
        let mut m = b();
        m["name"] = json!("c");
        refused(&core(), &[a(), b(), m], "c and b: both provide the interface b");
        let mut m = b();
        m["slots"]["Native"] = json!([[], "void"]);
        m["exports"] = json!(["Get", "Native"]);
        refused(&core(), &[a(), m], "b and the core: both provide b.Native");
        let mut c = core();
        c["modules"] = json!([{"name": "b", "engine": {"Get": "engine load"}}]);
        refused(&c, &[a(), b()], "b and the core: both provide b.Get");
        let mut m = b();
        m["interface"] = json!("services");
        refused(&core(), &[m], "b and the core: both provide the interface services");
    }

    #[test]
    fn another_layout() {
        let mut m = b();
        m["layout"] = json!(2);
        refused(&core(), &[a(), m], "b: built against record layout 2, and the core provides 1");
        let mut m = b();
        m.as_object_mut().unwrap().remove("layout");
        refused(&core(), &[a(), m], "b: built against record layout null, and the core provides 1");
    }

    #[test]
    fn a_binary_unlike_its_manifest() {
        let one = |declared: &Value, carried: Option<&Value>| check_set(&core(), &[("a", &wasm(declared, carried)[..]), ("b", &wasm(&b(), Some(&b()))[..])], size).err().unwrap();
        assert_eq!(one(&a(), None), "a: the module carries no manifest");
        assert_eq!(one(&a(), Some(&b())), "a: the manifest names the module \"b\"");
        let mut m = a();
        m["imports"]["services"] = json!({});
        assert_eq!(one(&a(), Some(&m)), "a: the binary imports services.Rand, which the manifest does not declare");
        assert_eq!(one(&m, Some(&a())), "a: the manifest declares the import services.Rand, and the binary does not have it");
        let mut m = a();
        m["slots"] = json!({});
        m["exports"] = json!([]);
        assert_eq!(one(&a(), Some(&m)), "a: the binary exports Run, which the manifest does not declare");
        assert_eq!(one(&m, Some(&a())), "a: the manifest declares the slot Run, and the binary does not have it");
        let mut m = a();
        m["slots"]["Run"] = json!([["f32"], "void"]);
        assert_eq!(one(&m, Some(&a())), "a: the manifest declares the slot Run as [[],\"void\"], and the binary has ([F32], [])");
        let mut m = a();
        m["data"] = json!([]);
        assert_eq!(one(&m, Some(&a())), "a: the manifest declares the data word g_game, and the binary does not have it");
        assert_eq!(one(&a(), Some(&m)), "a: the binary exports the data word g_game, which the manifest does not declare");
    }
}

/// `adapted_import` for the modules of a play session, whose runtime is `crate::wasm`'s: the interpreter's function above, or
/// with the `jit` feature the same adapter over the compiled runtime's types.
#[cfg(not(feature = "jit"))]
pub use adapted_import as adapted_play_import;

#[cfg(feature = "jit")]
pub fn adapted_play_import<T: 'static>(store: &mut crate::wasm::Store<T>, ad: Adapter, old: &Sig, cur: &Sig, target: crate::wasm::Func) -> crate::wasm::Func {
    use crate::wasm::{val_f32, val_f64, Func, Val, ValType};
    let kind = |k: &String| match k.as_str() {
        "f32" => ValType::F32,
        "f64" => ValType::F64,
        _ => ValType::I32,
    };
    let params: Vec<ValType> = old.0.iter().map(kind).collect();
    let results: Vec<ValType> = if old.1 == "void" { vec![] } else { vec![kind(&old.1)] };
    let ty = crate::wasm::func_type(store.engine(), params, results);
    let callee_void = cur.1 == "void";
    Func::new(store, ty, move |mut ctx, args, out| {
        let conv: Vec<Val> = ad.args.iter().map(|a| match a { Src::Arg(i) => args[*i].clone(), Src::Const(c) => Val::I32(*c) }).collect();
        let mut res = if callee_void { vec![] } else { vec![Val::I32(0)] };
        if let Some(r) = res.first_mut() {
            *r = match crate::wasm::result_type(&target, &ctx) {
                Some(ValType::F32) => val_f32(0.0),
                Some(ValType::F64) => val_f64(0.0),
                Some(ValType::I64) => Val::I64(0),
                _ => Val::I32(0),
            };
        }
        target.call(&mut ctx, &conv, &mut res)?;
        if let Some(o) = out.first_mut() {
            *o = match &ad.result {
                ResForm::Const(c) => Val::I32(*c),
                _ => res[0].clone(),
            };
        }
        Ok(())
    })
}
