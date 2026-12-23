//! The mod set of a session: resolved once from the launch arguments, the match text or a record, before the shared memory is
//! made (`specs/mods.md`, sections 4.1, 4.3 and 4.16).
use super::input::{match_keys, LaunchArgs, MatchKeys, Policy};
use super::manifest::{Manifest, PartKind, SettingKind};
use super::resolve::{self, build_base, decode, first_difference, read_mod, resolve, Resolved, Source};
use super::store::Store;
use super::{hex, label, short, Digest};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// What a session plays with beside the base game: the resolved set (None for the base set) and the player's client mods.
#[derive(Clone, Debug, Default)]
pub struct Session {
    pub set: Option<Arc<Resolved>>,
    pub client_mods: Vec<(Digest, Manifest)>,
    /// Every player's declared client mods, as the match text carries them.
    pub declared: Vec<(u8, Digest)>,
    /// The mods' files as this player's presentation and window read them, the first to win first: None when they are the
    /// simulation's, as without an unsynced data part.
    pub view: Option<Files>,
    /// The script mods, in the running order (`specs/client-lua.md`, section 1).
    pub script_mods: Vec<ScriptMod>,
}

/// A mod with unsynced scripts, whether or not any is used.
#[derive(Clone, Debug, Default)]
pub struct ScriptMod {
    pub digest: Digest,
    pub name: String,
    /// The player has the mod's unsynced parts switched on.
    pub on: bool,
    /// In the manifest's order.
    pub scripts: Vec<Script>,
    /// In declaration order.
    pub settings: Vec<Setting>,
}

#[derive(Clone, Debug)]
pub struct Script {
    pub name: String,
    pub text: Arc<Vec<u8>>,
    /// The place in the mod's settings of the one that the script is used with.
    pub when: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub name: String,
    pub kind: SettingKind,
    pub word: u32,
    pub change: Change,
}

/// Whether the mod menu can change a setting (`specs/client-lua.md`, section 4.10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// The match's own, the same for every player.
    Never,
    /// A client setting that a data file is used with: the files are fixed once the match is loaded.
    BeforeMatch,
    Any,
}

impl ScriptMod {
    /// The scripts that the switch and the settings turn on.
    pub fn used(&self) -> impl Iterator<Item = &Script> {
        self.scripts.iter().filter(|s| self.on && s.when.is_none_or(|k| self.settings[k].word != 0))
    }
}

/// What the player set in the mod menu, by mod: whether it is on, and the words of its settings.
static CHOSEN: Mutex<BTreeMap<Digest, (bool, Vec<u32>)>> = Mutex::new(BTreeMap::new());

/// Keeps a mod's switch and settings for the program's later matches.
pub fn choose(m: &ScriptMod) {
    lock(&CHOSEN).insert(m.digest, (m.on, m.settings.iter().map(|s| s.word).collect()));
}

/// Gives a mod what the player last chose for it.
pub fn recall(m: &mut ScriptMod) {
    let chosen = lock(&CHOSEN);
    let Some((on, words)) = chosen.get(&m.digest) else { return };
    m.on = *on;
    for (s, w) in m.settings.iter_mut().zip(words).filter(|(s, _)| s.change == Change::Any) {
        s.word = *w;
    }
}

/// Data files with their paths in the game's namespace.
pub type Files = Vec<(Vec<u8>, Arc<Vec<u8>>)>;

static ACTIVE: Mutex<Option<Session>> = Mutex::new(None);
static LAUNCH: Mutex<Option<LaunchArgs>> = Mutex::new(None);
/// The game data digest of the session's namespace, made when a set or a client mod needs it.
static GAME_DATA: Mutex<Option<Digest>> = Mutex::new(None);
/// A replayed record's `game_data`, compared with the namespace's when it is mounted.
static EXPECTED_GAME_DATA: Mutex<Option<Digest>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn expect_game_data(d: Option<Digest>) {
    *lock(&EXPECTED_GAME_DATA) = d;
}

/// Notes the game data digest of a mounted namespace, when the session needs one for its record (section 4.8); a replay
/// whose record names other game data is warned of.
pub fn note_game_data(files: &files::vfs::GameFiles) -> Result<(), String> {
    if !needs_v2() && lock(&EXPECTED_GAME_DATA).is_none() {
        return Ok(());
    }
    let d = super::gamedata::of_files(files)?;
    *lock(&GAME_DATA) = Some(d);
    if let Some(want) = *lock(&EXPECTED_GAME_DATA) {
        if want != d {
            eprintln!("mods: warning: the record's game data ({}) is not this machine's ({})", short(&want), short(&d));
        }
    }
    Ok(())
}

/// The game data digest of the namespace mounted at `game`, for a program that writes a record without mounting it.
pub fn note_game_data_of(game: &std::path::Path) -> Result<(), String> {
    if !needs_v2() {
        return Ok(());
    }
    let mut files = files::vfs::GameFiles::new(game);
    files.mount();
    note_game_data(&files)
}

fn needs_v2() -> bool {
    lock(&ACTIVE).as_ref().is_some_and(|s| s.set.is_some() || !s.client_mods.is_empty() || !s.declared.is_empty())
}

/// The lines a record has after its `scenario` line (section 4.8): None when it is a version 1 record. `slot` declares the
/// session's own client mods when the match text declares none.
pub fn record_lines(slot: u8) -> Result<Option<String>, String> {
    let Some(s) = active_session() else { return Ok(None) };
    if !needs_v2() {
        return Ok(None);
    }
    let encoding = match &s.set {
        Some(r) => r.encoding.clone(),
        None => resolve(&[], &Store::locate(launch().store.as_deref()), &build_base(), None)?.encoding,
    };
    let game_data = lock(&GAME_DATA).ok_or("mods: the record needs the game data digest, and no game data was mounted")?;
    let mut out = format!("mod_set {}\ngame_data {}\n", hex(&encoding), hex(&game_data));
    let declared: Vec<(u8, Digest)> = if s.declared.is_empty() { s.client_mods.iter().map(|(d, _)| (slot, *d)).collect() } else { s.declared.clone() };
    for (p, d) in declared {
        out.push_str(&format!("client_mod {p} {}\n", hex(&d)));
    }
    Ok(Some(out))
}

/// Keeps the program's mod arguments, for the matches it starts later from a match text.
pub fn set_launch(a: LaunchArgs) {
    *LAUNCH.lock().unwrap_or_else(|e| e.into_inner()) = Some(a);
}

pub fn launch() -> LaunchArgs {
    LAUNCH.lock().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// Layers the active set's data files over a namespace (section 4.4); nothing with the base set.
pub fn layer(files: &mut files::vfs::GameFiles) -> Result<(), String> {
    note_game_data(files)?;
    if let Some(set) = active() {
        files.set_mod_files(set.data_files());
        files.set_hidden(set.hidden());
    }
    if let Some(v) = active_session().and_then(|s| s.view) {
        files.set_view_files(v);
    }
    Ok(())
}

/// The mods' files as the presentation and the window read them (section 4.4): empty with the base set and no client data.
pub fn view_files() -> Files {
    let Some(s) = active_session() else { return Files::new() };
    s.view.or_else(|| s.set.map(|r| r.data_files())).unwrap_or_default()
}

/// The paths of the game's own data that the active set hides, from the presentation and the window too.
pub fn hidden() -> Vec<Vec<u8>> {
    active().map(|r| r.hidden()).unwrap_or_default()
}

/// The files of the player's view, and its script mods. The files are its client mods' data, the last one first, then the set's
/// mods', the latest first, each one's unsynced data before its synced data: None when no unsynced data is on.
fn view_of(args: &LaunchArgs, set: Option<&Resolved>, client: &[(Digest, Manifest, Vec<Arc<Vec<u8>>>)]) -> Result<(Option<Files>, Vec<ScriptMod>), String> {
    let loaded = |d: &Digest| set.is_some_and(|s| s.mods.iter().any(|m| m.digest == *d)) || client.iter().any(|(c, ..)| c == d);
    if let Some((d, name, _)) = args.client_settings.iter().find(|(d, ..)| !loaded(d)) {
        return Err(format!("mods: client setting {name} is given for {}, which is not a mod of this session", short(d)));
    }
    let values_of = |digest: &Digest, m: &Manifest| args.client_values(digest, m);
    let mut script_mods = Vec::new();
    let mut add = |digest: &Digest, m: &Manifest, files: &[Arc<Vec<u8>>], on: bool, synced: &[resolve::Value], own: &[resolve::Value]| {
        let scripts = resolve::unsynced_scripts(m, files);
        if scripts.is_empty() {
            return;
        }
        let setting = |(client, i): &(bool, usize)| {
            let (s, v) = if *client { (&m.client_settings[*i], &own[*i]) } else { (&m.settings[*i], &synced[*i]) };
            let of_data = m.parts.iter().any(|p| p.when.as_ref() == Some(&s.name) && matches!(p.kind, PartKind::Data { .. }));
            let change = match (client, of_data) {
                (false, _) => Change::Never,
                (true, true) => Change::BeforeMatch,
                (true, false) => Change::Any,
            };
            Setting { name: s.name.clone(), kind: s.kind.clone(), word: v.word(), change }
        };
        script_mods.push(ScriptMod { digest: *digest, name: m.name.clone(), on, scripts, settings: m.setting_order.iter().map(setting).collect() });
    };
    for (i, m) in set.map_or(&[][..], |s| &s.mods).iter().enumerate() {
        add(&m.digest, &m.manifest, &m.files, !args.unsynced_off.contains(&(i + 1)), &m.values, &values_of(&m.digest, &m.manifest)?);
    }
    for (d, m, files) in client {
        add(d, m, files, true, &[], &values_of(d, m)?);
    }
    let mut out = Files::new();
    for (d, m, files) in client.iter().rev() {
        out.extend(resolve::unsynced_data(m, files, &values_of(d, m)?));
    }
    let mut unsynced = out.len();
    for (i, m) in set.map_or(&[][..], |s| &s.mods).iter().enumerate().rev() {
        let data = resolve::unsynced_data(&m.manifest, &m.files, &values_of(&m.digest, &m.manifest)?);
        if !args.unsynced_off.contains(&(i + 1)) {
            unsynced += data.len();
            out.extend(data);
        }
        out.extend(m.synced_data());
    }
    Ok(((unsynced > 0).then_some(out), script_mods))
}

/// Makes the set of a match text the active one, with the program's mod arguments, until the guard is dropped.
pub fn enter_match(text: &str) -> Result<Restore, String> {
    let s = start(&launch(), Some(text), None)?;
    let before = active_session();
    activate(Some(s));
    Ok(Restore(before))
}

pub struct Restore(Option<Session>);

impl Drop for Restore {
    fn drop(&mut self) {
        activate(self.0.take());
    }
}

/// The session's set, for the machines made after it.
pub fn active() -> Option<Arc<Resolved>> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|s| s.set.clone())
}

pub fn active_session() -> Option<Session> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Whether the active session has script mods.
pub fn has_script_mods() -> bool {
    lock(&ACTIVE).as_ref().is_some_and(|s| !s.script_mods.is_empty())
}

/// Whether a client script of the active session, used or not, names the visual effects (`Fx`): only then is it worth making them ready.
pub fn names_effects() -> bool {
    let named = |t: &[u8]| t.windows(3).any(|w| w == b"Fx.");
    lock(&ACTIVE).as_ref().is_some_and(|s| s.script_mods.iter().flat_map(|m| &m.scripts).any(|x| named(&x.text)))
}

pub fn activate(s: Option<Session>) {
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = s;
}

fn keys_name_mods(k: &MatchKeys) -> bool {
    !k.list.is_empty() || k.mod_set.is_some()
}

/// How a refusal names the mod at place `n` (from 1) of a set: its label, or "no mod" past the end.
fn at(r: &Resolved, n: usize) -> String {
    if n <= r.mods.len() {
        r.label_of(n - 1)
    } else {
        "no mod".to_string()
    }
}

/// Resolves the session's set from the launch arguments, the match text and a record's `mod_set` encoding, whichever of them
/// name one; they must agree. With none of them, and no client mod, it is the base set and nothing is read.
pub fn start(args: &LaunchArgs, text: Option<&str>, record: Option<&[u8]>) -> Result<Session, String> {
    let list = args.list()?;
    let keys = match text {
        Some(t) => match_keys(t)?,
        None => MatchKeys::default(),
    };
    let named = args.mod_set.is_some() || keys_name_mods(&keys) || record.is_some();
    if !named && args.client_mods.is_empty() && args.client_settings.is_empty() {
        return Ok(Session { declared: keys.client_mods, ..Default::default() });
    }
    let store = Store::locate(args.store.as_deref());
    let base = build_base();
    let mut sets: Vec<(&str, Resolved)> = Vec::new();
    if let Some(enc) = record {
        sets.push(("the record", from_encoding(enc, &store, &base)?));
    }
    if keys_name_mods(&keys) {
        sets.push(("the match text", resolve(&keys.list, &store, &base, keys.mod_set.as_ref())?));
    }
    if args.mod_set.is_some() {
        sets.push(("the launch arguments", resolve(&list, &store, &base, None)?));
    }
    for w in sets.windows(2) {
        let ((an, a), (bn, b)) = (&w[0], &w[1]);
        if let Some(n) = first_difference(a, b) {
            return Err(format!("mods: {an}'s mod set differs from {bn}'s at mod {n}: {an} has {}, {bn} has {}", at(a, n), at(b, n)));
        }
        if a.digest != b.digest {
            return Err(format!("mods: {an}'s mod set and {bn}'s differ in their base modules"));
        }
    }
    let set = sets.into_iter().next().map(|(_, r)| r).filter(|r| !r.is_base());
    let client = check_client_mods(args, set.as_ref(), &keys.policy, &store)?;
    if let Some(s) = &set {
        runnable(s)?;
    }
    let (view, mut script_mods) = view_of(args, set.as_ref(), &client)?;
    if record.is_some() {
        script_mods.clear();
    }
    let client_mods = client.into_iter().map(|(d, m, _)| (d, m)).collect();
    Ok(Session { set: set.map(Arc::new), client_mods, declared: keys.client_mods, view, script_mods })
}

/// The lines a host adds to its match text for the set its launch arguments give (section 4.8): none when they give none, or
/// when the text names the set itself. The set is resolved, and checked against the text's, here.
pub fn host_lines(args: &LaunchArgs, text: Option<&str>) -> Result<String, String> {
    let s = start(args, text, None)?;
    let named = match text {
        Some(t) => keys_name_mods(&match_keys(t)?),
        None => false,
    };
    Ok(match (&s.set, named) {
        (Some(r), false) => match_text_lines(r),
        _ => String::new(),
    })
}

/// The `client_mod` lines that declare a player's own client mods at its slot (section 4.16).
pub fn client_mod_lines(args: &LaunchArgs, slot: u8) -> String {
    args.client_mods.iter().map(|d| format!("client_mod {slot} {}\n", hex(d))).collect()
}

/// A guest's check of the host's match text against its own launch arguments (section 4.11), before it loads.
pub fn guest_check(args: &LaunchArgs, host_text: &str) -> Result<(), String> {
    let keys = match_keys(host_text)?;
    let store = Store::locate(args.store.as_deref());
    if !keys_name_mods(&keys) && args.mod_set.is_none() {
        return check_client_mods(args, None, &keys.policy, &store).map(|_| ());
    }
    let base = build_base();
    let host = resolve(&keys.list, &store, &base, None)?;
    let own = resolve(&args.list()?, &store, &base, None)?;
    if let Some(n) = first_difference(&host, &own) {
        return Err(difference(&host, &own, n));
    }
    if keys.mod_set.is_some_and(|d| d != host.digest) {
        return Err("mods: the host's base modules differ from this player's".to_string());
    }
    check_client_mods(args, Some(&host).filter(|h| !h.is_base()), &keys.policy, &store)?;
    Ok(())
}

/// The player's client mods, read and checked in the order of its list (section 4.16): each in the store, a client mod,
/// not in the set's list, and allowed by the host's policy.
fn check_client_mods(args: &LaunchArgs, set: Option<&Resolved>, policy: &Policy, store: &Store) -> Result<Vec<(Digest, Manifest, Vec<Arc<Vec<u8>>>)>, String> {
    let mut out = Vec::new();
    for d in &args.client_mods {
        let (m, files) = read_mod(store, d)?;
        let who = label(d, Some((&m.name, &m.version)));
        if !m.is_client_mod() {
            return Err(format!("mods: {who} is not a client mod"));
        }
        if set.is_some_and(|s| s.mods.iter().any(|x| x.digest == *d)) {
            return Err(format!("mods: client mod {who} is in the mod set"));
        }
        if !policy.allows(d) {
            return Err(format!("mods: client mod {who} is not allowed by the host"));
        }
        out.push((*d, m, files));
    }
    Ok(out)
}

/// How a guest names the first difference of the host's set and its own (section 4.11): the mod, and when the digests
/// are equal the first setting that differs.
fn difference(host: &Resolved, own: &Resolved, n: usize) -> String {
    if let (Some(h), Some(o)) = (host.mods.get(n - 1), own.mods.get(n - 1)) {
        if h.digest == o.digest {
            if let Some(((s, hv), ov)) = h.manifest.settings.iter().zip(&h.values).zip(&o.values).find(|((_, hv), ov)| hv != ov) {
                return format!("mods: the host's mod set differs at mod {n}, {}: setting {}: host {}, this player {}", h.label(), s.name, hv.text(), ov.text());
            }
        }
    }
    format!("mods: the host's mod set differs at mod {n}: the host has {}, this player has {}", at(host, n), at(own, n))
}

/// The base modules that a mod's module may replace in this build.
pub const REPLACEABLE: [&str; 0] = [];

/// Refuses a set this build can't run: one with a replacement module, whose loading isn't in this build, or a synced Lua
/// script larger than the engine's buffer for `Load` (`super::lua::MAX_SCRIPT`).
pub fn runnable(r: &Resolved) -> Result<(), String> {
    for m in &r.modules {
        let i = match m.source {
            Source::Replacement { .. } if REPLACEABLE.contains(&m.name.as_str()) => continue,
            Source::Replacement { mod_index, .. } => mod_index,
            Source::Base | Source::Handler { .. } | Source::Lua => continue,
        };
        return Err(format!("mods: {}: module {} can't be run by this build of btm yet", r.label_of(i), m.name));
    }
    for m in &r.mods {
        for (name, text) in super::lua::scripts(m) {
            if name.len() + text.len() > super::lua::MAX_SCRIPT {
                return Err(format!("mods: {}: script {name} is {} bytes, more than this build of btm loads ({})", m.label(), text.len(), super::lua::MAX_SCRIPT - name.len()));
            }
        }
    }
    Ok(())
}

/// Resolves a set from its canonical encoding, as a replay does (section 4.8): each base module must be this build's, and the
/// resolved set's encoding must equal the one given.
pub fn from_encoding(enc: &[u8], store: &Store, base: &[resolve::Base]) -> Result<Resolved, String> {
    let d = decode(enc)?;
    let r = resolve(&d.list, store, base, None)?;
    for (name, digest) in &d.modules {
        let ours = r.modules.iter().any(|m| m.name == *name && m.digest == *digest);
        if !ours && base.iter().any(|b| b.name == *name) {
            return match store.read(digest) {
                Err(e) => Err(format!("mods: module {name}: {}", e.text(digest))),
                Ok(_) => Err(format!("mods: module {name} ({}) is another build's, which this btm can't load", short(digest))),
            };
        }
    }
    if r.encoding != enc {
        return Err(format!("mods: the record's mod set resolves to another encoding ({} here)", short(&r.digest)));
    }
    Ok(r)
}

/// The match text's lines of a set (section 4.8): its `mod` lines, a `mod_setting` line for each setting not at its default,
/// and its `mod_set` line. None for the base set.
pub fn match_text_lines(r: &Resolved) -> String {
    let mut out = String::new();
    for m in &r.mods {
        out.push_str(&format!("mod {}\n", hex(&m.digest)));
    }
    for (i, m) in r.mods.iter().enumerate() {
        for (s, v) in m.manifest.settings.iter().zip(&m.values) {
            let default = resolve::resolve_default(&s.kind);
            if *v != default {
                out.push_str(&format!("mod_setting {} {} {}\n", i + 1, s.name, v.text()));
            }
        }
    }
    if !r.is_base() {
        out.push_str(&format!("mod_set {}\n", hex(&r.digest)));
    }
    out
}
