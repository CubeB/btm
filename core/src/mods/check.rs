//! What a program that manages mods asks of btm without a match (`specs/mods.md`, section 4.19): which mods this build plays, and
//! what a set resolves to.
use super::input::LaunchArgs;
use super::manifest::{Manifest, FORMAT, IMPORTS, OPTIONS, SUPPORTED, TOP};
use super::resolve::{self, build_base, Resolved, Value};
use super::session::{self, Session};
use super::{fold, hex, HOOKS};
use serde_json::{json, Map, Value as Json};
use std::collections::BTreeMap;

const SCHEMA: u32 = 1;

/// What a mod may ask of this build, as JSON. `version` names the build.
pub fn interfaces(version: &str) -> Json {
    let base = build_base();
    let hooks: Vec<&str> = HOOKS.iter().map(|h| h.0).filter(|n| base.iter().any(|b| b.raises.iter().any(|r| r == n))).collect();
    let options: Map<String, Json> = OPTIONS.iter().map(|(n, min, max)| (n.to_string(), json!({ "min": min, "max": max }))).collect();
    json!({
        "schema": SCHEMA,
        "version": version,
        "format": FORMAT,
        "keys": TOP,
        "requires": SUPPORTED.iter().map(|(k, n)| (k.to_string(), json!(n))).collect::<Map<_, _>>(),
        "options": options,
        "hooks": hooks,
        "imports": IMPORTS,
        "replaces": session::REPLACEABLE,
    })
}

/// An option of the set: the largest value a mod asks for, the first mod that asks for it, and the smaller requests. Mods count from 1.
#[derive(Debug, PartialEq)]
pub struct Largest {
    pub name: &'static str,
    pub value: u32,
    pub from: usize,
    pub overrides: Vec<(usize, u32)>,
}

/// A data path that several mods of the set supply; the last of `mods` wins.
#[derive(Debug, PartialEq)]
pub struct Overlap {
    pub path: String,
    pub mods: Vec<usize>,
}

pub struct Report {
    session: Session,
    pub options: Vec<Largest>,
    /// The COB value sets that are on, each with the mods that turn it on.
    pub cob_value_sets: BTreeMap<u32, Vec<usize>>,
    pub overlaps: Vec<Overlap>,
    /// The bytes the set's lines take of a match text, and the most a match between people has, when they are too many.
    pub too_long: Option<(usize, usize)>,
}

/// Resolves what the arguments give and loads it as a match does, up to the mods' load point: no script runs. `max_text` is the
/// longest match text of a match between people.
pub fn check(args: &LaunchArgs, max_text: usize) -> Result<Report, String> {
    let session = session::start(args, None, None)?;
    let mut report = report(args, session.clone())?;
    let lines = session.set.as_deref().map_or(0, |s| session::match_text_lines(s).len());
    report.too_long = (lines > max_text).then_some((lines, max_text));
    session::activate(Some(session));
    let loaded = crate::play::machine::Machine::new_live().map(|_| ());
    session::activate(None);
    loaded.map(|_| report)
}

fn report(args: &LaunchArgs, session: Session) -> Result<Report, String> {
    let mut r = Report { options: Vec::new(), cob_value_sets: BTreeMap::new(), overlaps: Vec::new(), too_long: None, session };
    let Some(set) = r.session.set.clone() else { return Ok(r) };
    r.options.extend(largest(&set, "max_units", |m| m.max_units));
    r.options.extend(largest(&set, "search_steps", |m| m.search_steps));
    let mut paths: BTreeMap<Vec<u8>, Vec<usize>> = BTreeMap::new();
    for (i, m) in set.mods.iter().enumerate() {
        for s in &m.manifest.cob_value_sets {
            let by = r.cob_value_sets.entry(*s).or_default();
            if by.last() != Some(&(i + 1)) {
                by.push(i + 1);
            }
        }
        let mut data = m.synced_data();
        if !args.unsynced_off.contains(&(i + 1)) {
            data.extend(resolve::unsynced_data(&m.manifest, &m.files, &args.client_values(&m.digest, &m.manifest)?));
        }
        for (path, _) in data {
            let by = paths.entry(fold(&path)).or_default();
            if by.last() != Some(&(i + 1)) {
                by.push(i + 1);
            }
        }
    }
    r.overlaps = paths.into_iter().filter(|(_, by)| by.len() > 1).map(|(p, mods)| Overlap { path: String::from_utf8_lossy(&p).into_owned(), mods }).collect();
    Ok(r)
}

fn largest(set: &Resolved, name: &'static str, of: impl Fn(&Manifest) -> u32) -> Option<Largest> {
    let asked: Vec<(usize, u32)> = set.mods.iter().enumerate().map(|(i, m)| (i + 1, of(&m.manifest))).filter(|(_, v)| *v != 0).collect();
    let value = asked.iter().map(|(_, v)| *v).max()?;
    let from = asked.iter().find(|(_, v)| *v == value)?.0;
    Some(Largest { name, value, from, overrides: asked.into_iter().filter(|(_, v)| *v < value).collect() })
}

impl Report {
    pub fn json(&self) -> Json {
        let set = self.session.set.as_deref();
        let mods: Vec<Json> = set
            .map_or(&[][..], |s| &s.mods)
            .iter()
            .map(|m| {
                let settings: Map<String, Json> = m.manifest.settings.iter().zip(&m.values).map(|(s, v)| (s.name.clone(), value(v))).collect();
                json!({ "digest": hex(&m.digest), "name": m.manifest.name, "version": m.manifest.version, "settings": settings })
            })
            .collect();
        let client: Vec<Json> = self.session.client_mods.iter().map(|(d, m)| json!({ "digest": hex(d), "name": m.name, "version": m.version })).collect();
        let mut options = Map::new();
        for o in &self.options {
            let overrides: Vec<Json> = o.overrides.iter().map(|(m, v)| json!({ "mod": m, "value": v })).collect();
            options.insert(o.name.to_string(), json!({ "value": o.value, "from": o.from, "overrides": overrides }));
        }
        if !self.cob_value_sets.is_empty() {
            let sets: Vec<Json> = self.cob_value_sets.iter().map(|(s, mods)| json!({ "set": s, "mods": mods })).collect();
            options.insert("cob_value_sets".to_string(), sets.into());
        }
        let mut warnings: Vec<Json> = self.overlaps.iter().map(|o| json!({ "kind": "data_overlap", "path": o.path, "mods": o.mods })).collect();
        if let Some((bytes, max)) = self.too_long {
            warnings.push(json!({ "kind": "match_text", "bytes": bytes, "max": max }));
        }
        json!({ "schema": SCHEMA, "ok": true, "mod_set": set.map(|s| hex(&s.digest)), "mods": mods, "client_mods": client, "options": options, "warnings": warnings })
    }

    pub fn text(&self) -> String {
        let mut t = String::new();
        match self.session.set.as_deref() {
            None => t.push_str("mod set: none, the base game\n"),
            Some(s) => {
                t.push_str(&format!("mod set {}\n", hex(&s.digest)));
                for (i, m) in s.mods.iter().enumerate() {
                    t.push_str(&format!("{}. {}\n", i + 1, m.label()));
                    for (s, v) in m.manifest.settings.iter().zip(&m.values) {
                        t.push_str(&format!("   {} = {}\n", s.name, v.text()));
                    }
                }
            }
        }
        for (d, m) in &self.session.client_mods {
            t.push_str(&format!("client mod {}\n", super::label(d, Some((&m.name, &m.version)))));
        }
        for o in &self.options {
            t.push_str(&format!("{} {}, from mod {}", o.name, o.value, o.from));
            for (m, v) in &o.overrides {
                t.push_str(&format!("; mod {m} asked for {v}"));
            }
            t.push('\n');
        }
        for (s, mods) in &self.cob_value_sets {
            t.push_str(&format!("COB value set {s}, from {}\n", places(mods)));
        }
        for o in &self.overlaps {
            t.push_str(&format!("warning: {} is in {}: the last one's is used\n", o.path, places(&o.mods)));
        }
        if let Some((bytes, max)) = self.too_long {
            t.push_str(&format!("warning: the set takes {bytes} bytes of the match text, and a match between people has {max}: it can only be played alone\n"));
        }
        t
    }
}

fn places(mods: &[usize]) -> String {
    mods.iter().map(|m| format!("mod {m}")).collect::<Vec<_>>().join(", ")
}

fn value(v: &Value) -> Json {
    match v {
        Value::Bool(b) => json!(b),
        Value::Int(n) => json!(n),
        Value::Choice(_, t) => json!(t),
    }
}

/// A refusal in the JSON of `Report::json`.
pub fn refusal(why: &str) -> Json {
    json!({ "schema": SCHEMA, "ok": false, "error": why })
}
