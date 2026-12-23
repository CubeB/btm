//! Resolving an input list into the resolved mod set (`specs/mods.md`, section 4.3), its canonical encoding and the mod-set
//! digest (section 5.1).
use super::input::Entry;
use super::manifest::{self, Manifest, Part, PartKind, SettingKind};
use super::session::Script;
use super::store::Store;
use super::{label, sha256, short, Digest, HOOKS};
use std::sync::Arc;

/// A setting's value for the match.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i32),
    /// The index in `choices` and the choice's text.
    Choice(u32, String),
}

impl Value {
    /// The setting's word in the mod settings (section 4.7).
    pub fn word(&self) -> u32 {
        match self {
            Value::Bool(b) => *b as u32,
            Value::Int(n) => *n as u32,
            Value::Choice(i, _) => *i,
        }
    }

    /// The value as the input list writes it.
    pub fn text(&self) -> String {
        match self {
            Value::Bool(b) => (*b as u8).to_string(),
            Value::Int(n) => n.to_string(),
            Value::Choice(_, t) => t.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Mod {
    pub digest: Digest,
    pub manifest: Manifest,
    /// Every declared setting's value, in declaration order.
    pub values: Vec<Value>,
    /// The file of each part, in the order of `parts`.
    pub files: Vec<Arc<Vec<u8>>>,
}

impl Mod {
    pub fn label(&self) -> String {
        label(&self.digest, Some((&self.manifest.name, &self.manifest.version)))
    }

    /// The mod's synced data files, in the order of its parts.
    pub fn synced_data(&self) -> Vec<(Vec<u8>, Arc<Vec<u8>>)> {
        let mut v = Vec::new();
        for (p, f) in self.manifest.parts.iter().zip(&self.files) {
            if let PartKind::Data { path, synced: true } = &p.kind {
                v.push((path.as_bytes().to_vec(), f.clone()));
            }
        }
        v
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Base,
    /// A mod's `module` part with `replaces`.
    Replacement { mod_index: usize, part: usize },
    Lua,
    /// A handler module: its mod, its part, and *j*, its place among the set's handler modules.
    Handler { mod_index: usize, part: usize, j: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub name: String,
    pub digest: Digest,
    pub source: Source,
}

/// One handler of the hook handler order (section 4.3, step 4).
#[derive(Clone, Debug, PartialEq)]
pub struct HandlerRef {
    pub mod_index: usize,
    /// Its place in its mod's `hooks` array.
    pub index: usize,
    pub hook: u32,
}

/// A base module of the build: its name, the digest of its file, the digest of its mods build when it has one (the file
/// a set other than the base set loads) and the hooks its manifest entry raises.
#[derive(Clone, Debug)]
pub struct Base {
    pub name: String,
    pub digest: Digest,
    pub mods_digest: Option<Digest>,
    pub raises: Vec<String>,
    pub imports_raise: bool,
}

#[derive(Clone, Debug)]
pub struct Resolved {
    pub mods: Vec<Mod>,
    /// The module set, in the order of the names compared byte by byte.
    pub modules: Vec<Module>,
    pub handlers: Vec<HandlerRef>,
    /// The options record, 16 words (section 3.3).
    pub options: [u32; 16],
    pub has_lua: bool,
    pub encoding: Vec<u8>,
    pub digest: Digest,
}

/// The Lua runtime module this build carries (`specs/lua.md`), built by core/build_modules.sh for its window in the mod region.
pub const LUA_MODULE: Option<&[u8]> = Some(include_bytes!("../../modules/lua.wasm"));

impl Resolved {
    pub fn is_base(&self) -> bool {
        self.mods.is_empty()
    }

    /// The handler modules, in the order of section 3.4: load order, then the order of a mod's parts.
    pub fn handler_modules(&self) -> Vec<&Module> {
        let mut v: Vec<&Module> = self.modules.iter().filter(|m| matches!(m.source, Source::Handler { .. })).collect();
        v.sort_by_key(|m| match m.source {
            Source::Handler { j, .. } => j,
            _ => 0,
        });
        v
    }

    /// The synced data files of the set as the files service layers them: the latest mod first, each mod's in the order of its parts.
    pub fn data_files(&self) -> Vec<(Vec<u8>, Arc<Vec<u8>>)> {
        self.mods.iter().rev().flat_map(Mod::synced_data).collect()
    }

    /// The paths of the game's own data that the set's mods hide.
    pub fn hidden(&self) -> Vec<Vec<u8>> {
        self.mods.iter().flat_map(|m| &m.manifest.hides).map(|p| p.as_bytes().to_vec()).collect()
    }

    /// How a mod of the set is named in a refusal; by its short digest past the end.
    pub fn label_of(&self, i: usize) -> String {
        self.mods.get(i).map(Mod::label).unwrap_or_default()
    }
}

/// The unsynced data files of one mod that a player's client settings turn on, in the order of its parts.
pub fn unsynced_data(m: &Manifest, files: &[Arc<Vec<u8>>], values: &[Value]) -> Vec<(Vec<u8>, Arc<Vec<u8>>)> {
    used_parts(m, files, values)
        .filter_map(|(k, f)| match k {
            PartKind::Data { path, synced: false } => Some((path.as_bytes().to_vec(), f.clone())),
            _ => None,
        })
        .collect()
}

/// The unsynced scripts of one mod (`specs/client-lua.md`, section 1), used or not, in the order of its parts.
pub fn unsynced_scripts(m: &Manifest, files: &[Arc<Vec<u8>>]) -> Vec<Script> {
    let place = |when: &String| m.setting_order.iter().position(|(client, i)| *client && m.client_settings[*i].name == *when);
    let script = |(p, f): (&Part, &Arc<Vec<u8>>)| match &p.kind {
        PartKind::Lua { name, synced: false } => Some(Script { name: name.clone(), text: f.clone(), when: p.when.as_ref().and_then(place) }),
        _ => None,
    };
    m.parts.iter().zip(files).filter_map(script).collect()
}

fn used_parts<'a>(m: &'a Manifest, files: &'a [Arc<Vec<u8>>], values: &'a [Value]) -> impl Iterator<Item = (&'a PartKind, &'a Arc<Vec<u8>>)> {
    let on = move |w: &str| m.client_settings.iter().zip(values).any(|(s, v)| s.name == w && *v == Value::Bool(true));
    m.parts.iter().zip(files).filter(move |(p, _)| p.when.as_deref().is_none_or(on)).map(|(p, f)| (&p.kind, f))
}

/// The values of a mod's client settings for a player. `given` are the values the player gives, by name; a name it gives twice has
/// the last value.
pub fn client_values(who: &str, m: &Manifest, given: &[(&str, &str)]) -> Result<Vec<Value>, String> {
    let mut values: Vec<Value> = m.client_settings.iter().map(|s| default_value(&s.kind)).collect();
    for (name, text) in given {
        let Some(i) = m.client_settings.iter().position(|s| s.name == *name) else {
            return refuse(format!("{who}: client setting {name} is not one of the mod's"));
        };
        values[i] = setting_value(&m.client_settings[i].kind, text).ok_or_else(|| format!("mods: {who}: client setting {name} can't be {text:?}"))?;
    }
    Ok(values)
}

fn refuse<T>(what: String) -> Result<T, String> {
    Err(format!("mods: {what}"))
}

/// The value a setting's text gives it (section 4.7).
fn setting_value(kind: &SettingKind, text: &str) -> Option<Value> {
    match kind {
        SettingKind::Bool { .. } => match text {
            "0" => Some(Value::Bool(false)),
            "1" => Some(Value::Bool(true)),
            _ => None,
        },
        SettingKind::Int { min, max, .. } => {
            let digits = text.strip_prefix('-').unwrap_or(text);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let n: i32 = text.parse().ok()?;
            (*min..=*max).contains(&n).then_some(Value::Int(n))
        }
        SettingKind::Choice { choices, .. } => choices.iter().position(|c| c == text).map(|i| Value::Choice(i as u32, text.to_string())),
    }
}

pub fn resolve_default(kind: &SettingKind) -> Value {
    default_value(kind)
}

fn default_value(kind: &SettingKind) -> Value {
    match kind {
        SettingKind::Bool { default } => Value::Bool(*default),
        SettingKind::Int { default, .. } => Value::Int(*default),
        SettingKind::Choice { default, choices } => Value::Choice(*default, choices[*default as usize].clone()),
    }
}

/// Reads one mod from the store and checks it, as section 4.3, step 1, does: its manifest, `requires`, its parts' files and
/// the rest of its keys. The settings are not given here.
pub fn read_mod(store: &Store, digest: &Digest) -> Result<(Manifest, Vec<Arc<Vec<u8>>>), String> {
    let bytes = match store.read(digest) {
        Ok(b) => b,
        Err(e) => return refuse(format!("{}: the manifest {}", short(digest), e.text(digest))),
    };
    let m = match manifest::read(&bytes) {
        Ok(m) => m,
        Err(b) => return refuse(format!("{}: {}", label(digest, b.who.as_ref().map(|(n, v)| (n.as_str(), v.as_str()))), b.what)),
    };
    let who = label(digest, Some((&m.name, &m.version)));
    if let Err(e) = m.check_requires() {
        return refuse(format!("{who} {e}"));
    }
    let mut files = Vec::with_capacity(m.parts.len());
    for p in &m.parts {
        match store.read(&p.digest) {
            Ok(b) => files.push(Arc::new(b)),
            Err(e) => return refuse(format!("{who}: the part {}", e.text(&p.digest))),
        }
    }
    if let Err(e) = m.check_rest() {
        return refuse(format!("{who}: {e}"));
    }
    Ok((m, files))
}

/// The names of a WebAssembly module's function exports.
fn wasm_exports(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for p in wasmparser::Parser::new(0).parse_all(bytes) {
        if let Ok(wasmparser::Payload::ExportSection(r)) = p {
            for e in r.into_iter().flatten() {
                if e.kind == wasmparser::ExternalKind::Func {
                    out.push(e.name.to_string());
                }
            }
        }
    }
    out
}

/// The words of the options record (section 3.3) that hold the unit limit and the pathfinding steps, 0 for the stock ones.
pub const OPTION_MAX_UNITS: usize = 3;
pub const OPTION_SEARCH_STEPS: usize = 11;

/// Resolves an input list (section 4.3): the mods with their settings, the data files, the module set, the hook handler
/// order, the options record and the mod-set digest. `mod_set` is the match text's key, which the digest must equal.
pub fn resolve(list: &[Entry], store: &Store, base: &[Base], mod_set: Option<&Digest>) -> Result<Resolved, String> {
    if list.len() > 64 {
        return refuse("the mod set has more than 64 mods".to_string());
    }
    let mut mods: Vec<Mod> = Vec::new();
    for e in list {
        if let Some(first) = mods.iter().find(|m| m.digest == e.digest) {
            return refuse(format!("{} is in the list twice", first.label()));
        }
        let (manifest, files) = read_mod(store, &e.digest)?;
        let who = label(&e.digest, Some((&manifest.name, &manifest.version)));
        let mut values: Vec<Value> = manifest.settings.iter().map(|s| default_value(&s.kind)).collect();
        for (name, text) in &e.settings {
            if manifest.client_settings.iter().any(|s| s.name == *name) {
                return refuse(format!("{who}: setting {name} is each player's own, given with --client-setting"));
            }
            let Some(i) = manifest.settings.iter().position(|s| s.name == *name) else {
                return refuse(format!("{who}: setting {name} is not one of the mod's"));
            };
            values[i] = setting_value(&manifest.settings[i].kind, text).ok_or_else(|| format!("mods: {who}: setting {name} can't be {text:?}"))?;
        }
        mods.push(Mod { digest: e.digest, manifest, values, files });
    }
    let modules = module_set(&mods, base)?;
    if let Some(b) = base.iter().find(|b| !mods.is_empty() && !b.raises.is_empty() && !b.imports_raise) {
        return refuse(format!("module {} lists hooks in raises and does not import hooks.Raise", b.name));
    }
    let mut handlers = Vec::new();
    for (i, m) in mods.iter().enumerate() {
        for (k, h) in m.manifest.hooks.iter().enumerate() {
            let &(_, id, ..) = HOOKS.iter().find(|(n, ..)| *n == h.hook).expect("checked with the manifest");
            if !base.iter().any(|b| b.raises.contains(&h.hook)) {
                return refuse(format!("{}: hook {} is raised by no module of the set", m.label(), h.hook));
            }
            if let Some(export) = &h.export {
                let p = m.manifest.parts.iter().position(|p| p.name() == Some(h.part.as_str())).expect("checked with the manifest");
                if !wasm_exports(&m.files[p]).contains(export) {
                    return refuse(format!("{}: hook {}: module {} has no export {export}", m.label(), h.hook, h.part));
                }
            }
            handlers.push(HandlerRef { mod_index: i, index: k, hook: id });
        }
    }
    let mut options = [0u32; 16];
    options[0] = 1;
    for m in &mods {
        for s in &m.manifest.cob_value_sets {
            options[*s as usize] = 1;
        }
        options[OPTION_MAX_UNITS] = options[OPTION_MAX_UNITS].max(m.manifest.max_units);
        options[OPTION_SEARCH_STEPS] = options[OPTION_SEARCH_STEPS].max(m.manifest.search_steps);
    }
    let has_lua = mods.iter().any(|m| m.manifest.has_synced_lua());
    let mut r = Resolved { mods, modules, handlers, options, has_lua, encoding: Vec::new(), digest: [0; 32] };
    r.encoding = encode(&r);
    r.digest = sha256(&r.encoding);
    if let Some(want) = mod_set {
        if *want != r.digest {
            return refuse(format!("the match text's mod_set {} is not this set's digest {}: the base modules differ", short(want), short(&r.digest)));
        }
    }
    Ok(r)
}

fn module_set(mods: &[Mod], base: &[Base]) -> Result<Vec<Module>, String> {
    let digest = |b: &Base| if mods.is_empty() { b.digest } else { b.mods_digest.unwrap_or(b.digest) };
    let mut out: Vec<Module> = base.iter().map(|b| Module { name: b.name.clone(), digest: digest(b), source: Source::Base }).collect();
    let mut replaced: Vec<(String, usize)> = Vec::new();
    let mut j = 0;
    for (i, m) in mods.iter().enumerate() {
        for (k, p) in m.manifest.parts.iter().enumerate() {
            let PartKind::Module { name, replaces, .. } = &p.kind else { continue };
            match replaces {
                Some(r) => {
                    let Some(slot) = out.iter_mut().find(|x| x.name == *r && matches!(x.source, Source::Base | Source::Replacement { .. })) else {
                        return refuse(format!("module {r}: {} replaces it, and the build has no base module of that name", m.label()));
                    };
                    if let Some((_, earlier)) = replaced.iter().find(|(n, _)| n == r) {
                        return refuse(format!("module {r} is replaced by {} and by {}", mods[*earlier].label(), m.label()));
                    }
                    *slot = Module { name: r.clone(), digest: p.digest, source: Source::Replacement { mod_index: i, part: k } };
                    replaced.push((r.clone(), i));
                }
                None => {
                    out.push(Module { name: format!("mod{i}.{name}"), digest: p.digest, source: Source::Handler { mod_index: i, part: k, j } });
                    j += 1;
                }
            }
        }
    }
    if let Some(m) = mods.iter().find(|m| m.manifest.has_synced_lua()) {
        let Some(lua) = LUA_MODULE else {
            return refuse(format!("{} has a synced lua part, and this build of btm carries no Lua runtime module yet", m.label()));
        };
        out.push(Module { name: "lua".to_string(), digest: sha256(lua), source: Source::Lua });
    }
    out.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    Ok(out)
}

fn string(out: &mut Vec<u8>, s: &[u8]) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s);
}

/// The canonical encoding of a resolved set (section 5.1).
pub fn encode(r: &Resolved) -> Vec<u8> {
    let mut o = b"btm mod set".to_vec();
    o.extend_from_slice(&1u32.to_le_bytes());
    o.extend_from_slice(&(r.modules.len() as u32).to_le_bytes());
    for m in &r.modules {
        string(&mut o, m.name.as_bytes());
        o.extend_from_slice(&m.digest);
    }
    o.extend_from_slice(&(r.mods.len() as u32).to_le_bytes());
    for m in &r.mods {
        o.extend_from_slice(&m.digest);
        o.extend_from_slice(&(m.values.len() as u32).to_le_bytes());
        for (s, v) in m.manifest.settings.iter().zip(&m.values) {
            string(&mut o, s.name.as_bytes());
            match v {
                Value::Bool(b) => o.extend_from_slice(&[1, *b as u8]),
                Value::Int(n) => {
                    o.push(2);
                    o.extend_from_slice(&n.to_le_bytes());
                }
                Value::Choice(_, t) => {
                    o.push(3);
                    string(&mut o, t.as_bytes());
                }
            }
        }
    }
    for w in r.options {
        o.extend_from_slice(&w.to_le_bytes());
    }
    o
}

/// What a canonical encoding holds, read back.
#[derive(Debug, PartialEq)]
pub struct Decoded {
    pub modules: Vec<(String, Digest)>,
    pub list: Vec<Entry>,
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self.b.get(self.at..self.at + n).ok_or_else(|| "mods: the mod_set encoding is not one".to_string())?;
        self.at += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap_or([0; 4])))
    }
    fn text(&mut self) -> Result<String, String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "mods: the mod_set encoding is not one".to_string())
    }
    fn digest(&mut self) -> Result<Digest, String> {
        Ok(self.take(32)?.try_into().unwrap_or([0; 32]))
    }
}

/// Reads a canonical encoding (a record's `mod_set` line) back into its module set and its input list.
pub fn decode(b: &[u8]) -> Result<Decoded, String> {
    let bad = || "mods: the mod_set encoding is not one".to_string();
    let mut c = Cursor { b, at: 0 };
    if c.take(11)? != b"btm mod set" || c.u32()? != 1 {
        return Err(bad());
    }
    let mut modules = Vec::new();
    for _ in 0..c.u32()? {
        let name = c.text()?;
        modules.push((name, c.digest()?));
    }
    let mut list = Vec::new();
    for _ in 0..c.u32()? {
        let digest = c.digest()?;
        let mut settings = Vec::new();
        for _ in 0..c.u32()? {
            let name = c.text()?;
            let v = match c.take(1)?[0] {
                1 => c.take(1)?[0].to_string(),
                2 => (c.u32()? as i32).to_string(),
                3 => c.text()?,
                _ => return Err(bad()),
            };
            settings.push((name, v));
        }
        list.push(Entry { digest, settings });
    }
    c.take(64)?;
    if c.at != b.len() {
        return Err(bad());
    }
    Ok(Decoded { modules, list })
}

/// Compares two resolved sets mod by mod (sections 4.1 and 4.11): the place, from 1, of the first mod that differs, or None when
/// the mods and their settings are the same.
pub fn first_difference(a: &Resolved, b: &Resolved) -> Option<usize> {
    for i in 0..a.mods.len().max(b.mods.len()) {
        match (a.mods.get(i), b.mods.get(i)) {
            (Some(x), Some(y)) if x.digest == y.digest && x.values == y.values => {}
            _ => return Some(i + 1),
        }
    }
    None
}

/// The base modules of this build: every module but the presentation, each with the digest of its file and the hooks the
/// manifest entry of its mods build raises (`specs/hooks.md`, section 2), which a set other than the base set loads.
pub fn build_base() -> Vec<Base> {
    let entry = |name: &str| -> serde_json::Value {
        crate::play::machine::mods_build(name)
            .and_then(|b| crate::linkcheck::Binary::read(b).manifest)
            .and_then(|t| serde_json::from_slice(&t).ok())
            .unwrap_or(serde_json::Value::Null)
    };
    crate::play::machine::builtin_modules()
        .into_iter()
        .filter(|(n, _)| !n.starts_with("presentation") && !n.ends_with("_mods"))
        .map(|(n, b)| {
            let e = entry(n);
            let raises = e["raises"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let imports_raise = e["imports"]["hooks"].get("Raise").is_some();
            Base { name: n.to_string(), digest: sha256(b), mods_digest: crate::play::machine::mods_build(n).map(sha256), raises, imports_raise }
        })
        .collect()
}
