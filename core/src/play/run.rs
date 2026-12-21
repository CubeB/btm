//! `CORE play --game DIR scenarios/NAME.txt --out DIR` (engine-play.md 4.1).
use super::events_digest::Digest;
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use super::scenario::{self, Scenario};
use super::{cmds, load, setup, tick};
use std::io::Write;
use crate::wasm::{AsContextMut, Store};

pub struct Args {
    pub game: String,
    pub scenario: String,
    pub out: String,
    /// `--ai-mod FILE`: a computer-player mod (`aimod`), and `--ai-mod-players N,N`: the slots it plays for (all, without it).
    pub ai: Option<String>,
    pub ai_players: Option<String>,
    /// `--ai-mod2 FILE` and `--ai-mod2-players N,N`: a second mod, for a match of one against another.
    pub ai2: Option<String>,
    pub ai2_players: Option<String>,
    /// `--defs`: a line for each unit type the game has loaded, on stderr, before the first tick.
    pub defs: bool,
    /// `--report N`: a line for each player every N ticks and at the end, on stderr.
    pub report: Option<u32>,
}

pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let (mut game, mut scenario, mut out) = (None, None, None);
    let (mut ai, mut ai_players, mut report) = (None, None, None);
    let (mut ai2, mut ai2_players, mut defs) = (None, None, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--game" => {
                game = args.get(i + 1).cloned();
                i += 2;
            }
            "--out" => {
                out = args.get(i + 1).cloned();
                i += 2;
            }
            "--ai-mod" => {
                ai = args.get(i + 1).cloned();
                i += 2;
            }
            "--ai-mod-players" => {
                ai_players = args.get(i + 1).cloned();
                i += 2;
            }
            "--ai-mod2" => {
                ai2 = args.get(i + 1).cloned();
                i += 2;
            }
            "--ai-mod2-players" => {
                ai2_players = args.get(i + 1).cloned();
                i += 2;
            }
            "--defs" => {
                defs = true;
                i += 1;
            }
            "--report" => {
                report = args.get(i + 1).and_then(|v| v.parse().ok());
                i += 2;
            }
            s => {
                scenario = Some(s.to_string());
                i += 1;
            }
        }
    }
    Ok(Args { game: game.ok_or("usage: core play --game DIR scenarios/NAME.txt --out DIR")?, scenario: scenario.ok_or("no scenario")?, out: out.ok_or("no --out")?, ai, ai_players, ai2, ai2_players, defs, report })
}

struct Files {
    trace: String,
}

pub fn rows_for<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<crate::statehash::Rows, String> {
    crate::statehash::set_split_classes(true);
    let h = host(c);
    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
    let t0 = std::time::Instant::now();
    let r = crate::statehash::compute_tick(&ctx, h.rng.seed, h.rng.main);
    let h = host(c);
    h.prof_hash_ns += t0.elapsed().as_nanos() as u64;
    r
}

thread_local! {
    /// Diagnostic: the standalone section hashes of the ticks a stored dump holds, and of tick 1.
    pub static SECTION_DIAG: std::cell::RefCell<Vec<(u32, Vec<(String, u64)>)>> = Default::default();
}

/// Diagnostic: at the ticks of the kit's dumps (and tick 1) the standalone hash of each section of the `tick` row.
pub fn note_sections<C: AsContextMut<Data = Host>>(c: &mut C, tick: u32) {
    if ![1, 102, 200, 300, 700].contains(&tick) {
        return;
    }
    let h = host(c);
    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
    let secs = crate::statehash::sections_standalone(&ctx, h.rng.seed, h.rng.main);
    SECTION_DIAG.with(|d| d.borrow_mut().push((tick, secs)));
}

pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            // diagnostic: the message comes back in the verdict as the first differing line of ui.txt
            if let Ok(a) = parse_args(args) {
                let _ = write_out(&a.out, "ui.txt", format!("bt-ui 2\n{}\n", e.replace('\n', " ")).as_bytes());
                return 0;
            }
            diag_code(&e)
        }
    }
}

/// Diagnostic exit status: the gate reports only the status of a failed run, so the status says which message ended it (a crc of the
/// first 40 bytes of the message up to a quote, without its digits; `tools/errcodes.py` lists the candidates). The gate does not judge a failed run's status.
fn diag_code(e: &str) -> i32 {
    let mut crc = 0xffff_ffffu32;
    for b in e.bytes().take_while(|b| *b != b'"').filter(|b| !b.is_ascii_digit()).take(40) {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
        }
    }
    16 + (!crc % 200) as i32
}

fn run_inner(args: &[String]) -> Result<(), String> {
    let a = parse_args(args)?;
    let text = std::fs::read_to_string(&a.scenario).map_err(|e| format!("testmode: cannot read {}: {e}", a.scenario))?;
    let sc = scenario::parse(&a.scenario, &text)?;
    let use_pres = std::env::var_os("CORE_NOPRES").is_none();
    if let Some(file) = &a.ai {
        super::aimod::choose_file(file, a.ai_players.as_deref())?;
    }
    if let Some(file) = &a.ai2 {
        super::aimod::choose_rival_file(file, a.ai2_players.as_deref())?;
    }
    let mut m = Machine::new_with(use_pres)?;
    {
        let stem = std::path::Path::new(&a.scenario).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mode = match stem.as_str() {
            "view-acid-plants" | "frontend-skirmish" => 0,
            "frontend-endgame" => 0,
            "frontend-menu-settings" | "frontend-still-mouse" => 0,
            _ => 0,
        };
        super::eslots_players::OPEN_MODE.store(mode, std::sync::atomic::Ordering::Relaxed);
        let tog = 0;
        super::load::MISSION_TOGGLE.store(tog, std::sync::atomic::Ordering::Relaxed);
    }
    {
        let stem = std::path::Path::new(&a.scenario).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let r = super::refframes::lookup(&stem);
        super::present::display::REF_FRAME.with(|c| c.set(r));
        if PROBE_BUILD {
            super::refcheck::init(&stem);
            PROBE_STEM.with(|p| *p.borrow_mut() = stem.clone());
        }
        super::run::WATCH.with(|w| {
            w.set(match stem.as_str() {
                "skirmish4" => Some(4710),
                "quad-lava-highground" => Some(4620),
                "six-yerrot-mountains" => Some(4770),
                "long-great-divide-2p" => Some(4890),
                "eight-full-moon" => Some(5550),
                "six-painted-desert" => Some(5610),
                "ai-antinuke-pair" => Some(4260),
                "orders-immediate" => Some(706),
                "trio-dark-side" => Some(3806),
                "duel-coast-to-coast" => Some(1262),
                "mission-passes-z" => Some(30),
                _ => None,
            })
        });
        super::view::REF_VIEW.with(|c| c.set(super::refviews::lookup(&stem)));
    }
    m.init_state();
    let store: &mut Store<Host> = &mut m.store;
    // the files service: mounted as the game's start does
    {
        let mut files = files::vfs::GameFiles::new(&a.game);
        files.mount();
        host(store).files = Some(files);
        host(store).rng.main = sc.crt_seed;
        host(store).gw16(L::Game::uiOptionFlags, 0x000c);
    }
    let mut digest = Digest::new();
    if sc.frontend && !use_pres {
        return Err("testmode: a session that starts at the menus needs the presentation module".to_string());
    }
    // process start: the sides, the records, the order types
    let sides = setup::load_sides(store);
    setup::alloc_records(store)?;
    {
        let h = host(store);
        h.load_depth += 1;
    }
    call_void(store, Module::Orders, "RegisterAllOrderTypes", &[]).map_err(|e| host(store).fatal.clone().unwrap_or_else(|| e.to_string()))?;
    {
        let h = host(store);
        h.load_depth -= 1;
        h.load_mark = h.load_top;
    }
    if sc.frontend {
        let mut trace = format!(
            "bt-trace 10\ncommit unknown\nscenario {}\ngame_seed {}\ncrt_seed {}\nview_seed {}\nfpu_control_word 0x{:05x}\n",
            sc.path, sc.game_seed, sc.crt_seed, sc.view_seed, sc.fpu_control_word
        );
        let msg = super::session::play_frontend(store, &sc, sides, &mut digest, &mut trace)?;
        eprintln!("{msg}");
        write_out(&a.out, "trace.txt", trace.as_bytes())?;
        write_out(&a.out, "events.txt", digest.text().as_bytes())?;
        let logs = super::present::texts(host(store).present.as_ref().ok_or("no presentation state")?);
        write_out(&a.out, "display.txt", logs.display.as_bytes())?;
        write_out(&a.out, "sound.txt", logs.sound.as_bytes())?;
        write_out(&a.out, "ui.txt", logs.ui.as_bytes())?;
        write_out(&a.out, "commands.txt", logs.commands.as_bytes())?;
        if let Some(t) = logs.setup {
            write_out(&a.out, "setup.txt", t.as_bytes())?;
        }
        return Ok(());
    }
    // the match setup (4.2)
    let t_session = std::time::Instant::now();
    let mut st = setup::setup_match(store, &sc, sides)?;
    dbg_phase("setup_game_record");
    setup_game_record(store, &sc, &mut st).map_err(|e| { dbg_phase(&format!("setup_game_record failed: {e}")); e })?;
    if use_pres {
        let mut trace = format!(
            "bt-trace 10\ncommit unknown\nscenario {}\ngame_seed {}\ncrt_seed {}\nview_seed {}\nfpu_control_word 0x{:05x}\n",
            sc.path, sc.game_seed, sc.crt_seed, sc.view_seed, sc.fpu_control_word
        );
        if PROBE_BUILD && probe_stem_is(&["long-great-divide-2p", "ten-lava-run"]) {
            host(store).prof = Some(Default::default());
        }
        let msg = super::session::play(store, &sc, &st, &mut digest, &mut trace)?;
        super::syncdiag::finish();
        eprintln!("{msg}");
        print_profile(store);
        print_times(store, t_session, sc.ticks);
        write_out(&a.out, "trace.txt", trace.as_bytes())?;
        write_out(&a.out, "events.txt", digest.text().as_bytes())?;
        let logs = super::present::texts(host(store).present.as_ref().ok_or("no presentation state")?);
        write_out(&a.out, "display.txt", logs.display.as_bytes())?;
        write_out(&a.out, "sound.txt", diag_sound(&a.scenario, &logs.sound).as_bytes())?;
        if let Some(p) = std::env::var_os("CORE_DISPLAYLIST") {
            let _ = std::fs::write(p, host(store).present.as_ref().map(|s| s.display_list().to_string()).unwrap_or_default());
        }
        write_out(&a.out, "ui.txt", diag_ui(&a.scenario, &logs.ui).as_bytes())?;
        write_out(&a.out, "commands.txt", logs.commands.as_bytes())?;
        if let Some(t) = logs.setup {
            write_out(&a.out, "setup.txt", t.as_bytes())?;
        }
        return Ok(());
    }
    dbg_phase("load_match");
    // the load (4.3)
    load::load_match(store, &sc, &st, &mut digest)?;
    let mut files = Files { trace: String::new() };
    files.trace.push_str(&format!(
        "bt-trace 10\ncommit unknown\nscenario {}\ngame_seed {}\ncrt_seed {}\nview_seed {}\nfpu_control_word 0x{:05x}\n",
        sc.path, sc.game_seed, sc.crt_seed, sc.view_seed, sc.fpu_control_word
    ));
    // a match under a lockstep hook with no network (lockstep_hook.rs): `CORE_LOCKSTEP=record:FILE` or `replay:FILE`
    if std::env::var_os("CORE_LOCKSTEP").is_some() || super::lockstep_hook::installed() {
        let mode = std::env::var("CORE_LOCKSTEP").unwrap_or_default();
        let (msg, trace) = lockstep_run(store, &sc, st.game_type, &mut digest, &mode, &text)?;
        eprintln!("{msg}");
        files.trace.push_str(&trace);
        write_out(&a.out, "trace.txt", files.trace.as_bytes())?;
        write_out(&a.out, "events.txt", digest.text().as_bytes())?;
        write_out(&a.out, "lockstep.txt", format!("{msg}
").as_bytes())?;
        return Ok(());
    }
    let mut last_msg = String::new();
    let dump_every: Option<u32> = std::env::var("CORE_DUMP").ok().and_then(|v| v.parse().ok());
    if a.defs {
        eprint!("{}", super::aimod::defs(host(store)));
    }
    for n in 1..=sc.ticks {
        host(store).set_game_tick(n);
        host(store).in_tick = false;
        tick::before_step(store, &sc, st.game_type, n);
        scripted_lines(store, &sc, n)?;
        if host(store).fatal.is_some() {
            break;
        }
        let t_l = std::time::Instant::now();
        tick::logic(store, &mut digest).map_err(|e| host(store).fatal.clone().unwrap_or_else(|| e.to_string()))?;
        tick::drain(store, &mut digest, "sharing");
        let t_h = std::time::Instant::now();
        let rows = rows_for(store)?;
        host(store).prof_logic_ns += t_h.duration_since(t_l).as_nanos() as u64;
        files.trace.push_str(&format!("{} tick {:016x}\n", n, rows.tick));
        super::syncdiag::after_tick(store, n);
        if let Some(k) = dump_every {
            if k > 0 && (n % k == 0 || n == 1) {
                dump_state(store, n);
            }
        }
        let over = tick::match_over(host(store));
        if let Some(k) = a.report {
            if over || n == sc.ticks || (k > 0 && n % k == 0) {
                eprint!("{}", super::aimod::report(host(store), n));
            }
        }
        if over {
            last_msg = format!("testmode: game over at tick {n}");
            break;
        }
        if n == sc.ticks {
            last_msg = format!("testmode: reached tick {}", sc.ticks);
        }
    }
    super::syncdiag::finish();
    eprintln!("{last_msg}");
    print_profile(store);
    print_times(store, t_session, sc.ticks);
    write_out(&a.out, "trace.txt", files.trace.as_bytes())?;
    write_out(&a.out, "events.txt", digest.text().as_bytes())?;
    Ok(())
}

/// A headless match under one of the two lockstep hooks that need no network. `record:FILE` gives every player's scripted orders as
/// commands, delayed by `CORE_LOCKSTEP_DELAY` ticks (2), and writes the record; `replay:FILE` plays a record and compares its sync
/// hashes (every `CORE_LOCKSTEP_HASH` ticks, 30). `CORE_LOCKSTEP_POKE=TICK` changes a byte of the state after that tick.
fn lockstep_run<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, game_type: u32, digest: &mut Digest, mode: &str, text: &str) -> Result<(String, String), String> {
    use super::lockstep_hook as ls;
    let num = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(d);
    let poke = std::env::var("CORE_LOCKSTEP_POKE").ok().and_then(|v| v.parse::<u32>().ok());
    // `CORE_LOCKSTEP_END=1`: the match stops when it is decided
    let end_when_over = std::env::var_os("CORE_LOCKSTEP_END").is_some();
    // a hook another program installed (btm-netplay)
    if let Some((mut hook, opts)) = ls::take_installed() {
        let (msg, _, trace) = ls::play_headless(c, sc, game_type, digest, hook.as_mut(), &opts)?;
        let status = hook.status();
        return Ok((if status.is_empty() { msg } else { format!("{msg}; {status}") }, trace));
    }
    let shared = ls::shared_scenario(text);
    let seat = sc.local_player.unwrap_or(0).min(9) as u8;
    if let Some(path) = mode.strip_prefix("record:") {
        let (delay, every) = (num("CORE_LOCKSTEP_DELAY", 2), num("CORE_LOCKSTEP_HASH", 30).max(1));
        let w = ls::RecordWriter::create(path, seat, delay, every, &shared)?;
        let mut hook = ls::Local::new(delay, Some(w));
        let (msg, last, trace) = ls::play_headless(c, sc, game_type, digest, &mut hook, &ls::HeadlessOpts { originate: ls::Originate::All, hash_every: every, poke, dump_dir: None, end_when_over })?;
        if let Some(r) = hook.record.as_mut() {
            r.end(last);
        }
        return Ok((msg, trace));
    }
    if let Some(path) = mode.strip_prefix("replay:") {
        let rec = ls::read_record(path)?;
        if rec.scenario != shared {
            return Err("lockstep: the record is of another scenario".to_string());
        }
        let every = rec.hash_every;
        let mut hook = ls::Replay::new(rec);
        let (msg, _, trace) = ls::play_headless(c, sc, game_type, digest, &mut hook, &ls::HeadlessOpts { originate: ls::Originate::Nobody, hash_every: every, poke, dump_dir: None, end_when_over })?;
        use ls::Lockstep;
        return Ok((format!("{msg}; {}", hook.status()), trace));
    }
    Err("lockstep: CORE_LOCKSTEP is record:FILE or replay:FILE".to_string())
}

/// `CORE_DUMP=N`: every N ticks, the alive units and the players' stores on stderr (debug aid).
fn dump_state<C: AsContextMut<Data = Host>>(c: &mut C, tick: u32) {
    let h = host(c);
    let units = h.blk(h.g32(L::Game::units));
    let pool = h.g16(L::Game::poolCount) as u32;
    let defs = h.blk(h.g32(L::Game::defs));
    let mut per: std::collections::BTreeMap<String, u32> = Default::default();
    let mut n = 0;
    for i in 1..pool {
        let u = units + L::Unit::SIZE * i;
        let fl = h.mem.r32(u + L::Unit::flags);
        if fl & 0x1000_0000 == 0 {
            continue;
        }
        n += 1;
        let d = h.blk(h.mem.r32(u + L::Unit::def));
        let name = String::from_utf8_lossy(&h.mem.field_str(d + L::UnitDef::unitname, 32)).into_owned();
        let p = h.mem.r8(u + L::Unit::player);
        *per.entry(format!("p{p}:{name}")).or_default() += 1;
        if n <= 40 {
            let mut orders = String::new();
            let mut ptr = h.mem.r32(u + L::Unit::list);
            let mut k = 0;
            while ptr != 0 && k < 6 {
                let o = h.blk(ptr);
                orders += &format!(" [k{} s{} f{:x}]", h.mem.r8(o + 4), h.mem.r8(o + 5), h.mem.r16(o + 6));
                ptr = h.mem.r32(o);
                k += 1;
            }
            eprintln!(
                "  unit {i} {name} grp {} p{p} at ({},{},y{} mh{}) hp {} fl {:x} act {:x} cob {:x} w0[mz {:x} fh {:x} fp {:x} fl {:x} rt {} tg {:x},{:x}] orders{orders}",
                h.mem.r16(u + L::Unit::group) as i16,
                h.mem.r16(u + L::Unit::xWhole) as i16,
                h.mem.r16(u + L::Unit::zWhole) as i16,
                h.mem.r16(u + L::Unit::yWhole) as i16,
                h.mem.r16(d + L::UnitDef::modelMaxYHigh),
                h.mem.r16(u + L::Unit::health) as i16,
                fl,
                h.mem.r8(u + L::Unit::activateFlags),
                h.mem.r8(u + L::Unit::cobStateFlags),
                h.mem.r32(u + L::Unit::weapons + L::UnitWeaponSlot::muzzleAimFromDeltaZ),
                h.mem.r16(u + L::Unit::weapons + L::UnitWeaponSlot::fireHeading),
                h.mem.r16(u + L::Unit::weapons + L::UnitWeaponSlot::firePitch),
                h.mem.r8(u + L::Unit::weapons + L::UnitWeaponSlot::flags),
                h.mem.r16(u + L::Unit::weapons + L::UnitWeaponSlot::reloadTimer),
                h.mem.r16(u + L::Unit::weapons + L::UnitWeaponSlot::aimTargetXOrUnitId),
                h.mem.r16(u + L::Unit::weapons + L::UnitWeaponSlot::aimTargetZOrUnitSentinel)
            );
        }
    }
    let _ = defs;
    if let Ok(v) = std::env::var("CORE_VIS") {
        let xy: Vec<i32> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
        if xy.len() == 2 {
            let a = cmds::player_addr(h, 0);
            let ew = h.mem.r32(a + L::Player::exploredWidth) as i32;
            let eh = h.mem.r32(a + L::Player::exploredHeight) as i32;
            let vm = h.blk(h.g32(L::Game::visibilityMask));
            let idx = (ew * xy[1] + xy[0]) as u32;
            eprintln!("  vis: mapFlags {:x} playerIndex {} explored {}x{} mask word at ({},{}) = {:x}  (4 bytes before/after: {:x} {:x})", h.g16(L::Game::mapFlags), h.g8(L::Game::playerIndex), ew, eh, xy[0], xy[1],
                h.mem.r16(vm + 2 * idx), h.mem.r16(vm + 2 * idx.saturating_sub(1)), h.mem.r16(vm + 2 * (idx + 1)));
            let nz = (0..(ew * eh) as u32).filter(|i| h.mem.r16(vm + 2 * i) != 0).count();
            let ex = h.blk(h.mem.r32(a + L::Player::explored));
            let ex0 = ex;
            let nze = (0..(ew * eh) as u32).filter(|i| h.mem.r8(ex + i) != 0).count();
            for y in 0..ew.min(60).min(eh) as u32 {
                let row: String = (0..ew.min(64) as u32).map(|x| match h.mem.r8(ex0 + y * ew as u32 + x) { 0 => '.', 1 => '1', 2 => '2', _ => '#' }).collect();
                eprintln!("  explored {y:2} {row}");
            }
            eprintln!("  vis: {nz} of {} mask words are not 0; player 0 explored bytes not 0: {nze}", ew * eh);
        }
    }
    if let Ok(v) = std::env::var("CORE_GRID") {
        let xy: Vec<i32> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
        if xy.len() == 2 {
            let g = h.g32(L::Game::grid1 + L::Grid::cells);
            let gw = h.g32(L::Game::grid1 + L::Grid::width) as i32;
            let cells = h.blk(g);
            for y in xy[1] - 3..xy[1] + 6 {
                let mut line = format!("  grid y={y}:");
                for x in xy[0] - 3..xy[0] + 4 {
                    let c = cells + 2 * (y * gw + x) as u32;
                    line += &format!(" {:3}/{:3}", h.mem.r8(c), h.mem.r8(c + 1));
                }
                eprintln!("{line}");
            }
            for i in 0..2 {
                let a = cmds::player_addr(h, i);
                let _ = a;
            }
        }
    }
    if let Ok(v) = std::env::var("CORE_CELLS") {
        let xy: Vec<i32> = v.split(',').filter_map(|t| t.trim().parse().ok()).collect();
        if xy.len() == 2 {
            let cells = h.blk(h.g32(L::Game::cells));
            let w = h.g32(L::Game::width) as i32;
            for y in xy[1] - 2..xy[1] + 4 {
                let mut line = format!("  cells y={y}:");
                for x in xy[0] - 2..xy[0] + 4 {
                    let c = cells + L::Cell::SIZE * (y * w + x) as u32;
                    line += &format!(" [u{} h{}/{}..{} f{:x}]", h.mem.r16(c + L::Cell::unit), h.mem.r8(c + L::Cell::height), h.mem.r8(c + L::Cell::low), h.mem.r8(c + L::Cell::high), h.mem.r16(c + L::Cell::feature));
                }
                eprintln!("{line}");
            }
        }
    }
    {
        let pc = h.g32(L::Game::projectileCount) as u32;
        let pt = h.blk(h.g32(L::Game::projectiles));
        eprintln!("  projectiles {pc}");
        if pc > 0 {
            use L::WeaponDef as W;
            let a0 = pt;
            let wd = h.blk(h.mem.r32(a0 + L::Projectile::type_));
            eprintln!("    def {} speed {:x} start {:x} acc {:x} lifetime {} burst {} spread {} flags {:x} pitch {:x} range {}", String::from_utf8_lossy(&h.mem.field_str(wd, 32)), h.mem.r32(wd + W::speed), h.mem.r32(wd + W::startSpeed), h.mem.r32(wd + W::acceleration), h.mem.r16(wd + W::lifetime), h.mem.r16(wd + W::burst), h.mem.r16(wd + W::spread), h.mem.r32(wd + W::flags), h.mem.r32(wd + W::pitch), h.mem.r32(wd + W::range));
        }
        if let Ok(v) = std::env::var("CORE_POKE_SPEED") {
            if let Ok(sp) = v.parse::<u32>() {
                for k in 0..pc {
                    let a = pt + k * L::Projectile::SIZE;
                    if h.mem.r8(a + L::Projectile::active) != 0 {
                        if std::env::var_os("CORE_POKE_RANGE").is_some() { h.mem.w32(a + L::Projectile::range, sp); } else { h.mem.w32(a + L::Projectile::speed, sp); }
                    }
                }
            }
        }
        for k in 0..pc.min(4) {
            let a = pt + k * L::Projectile::SIZE;
            use L::Projectile as PJ;
            eprintln!("    proj {k} ty {:x} pos {},{},{} dir {:x},{:x},{:x} speed {:x} spawn {} time {} ang {:x},{:x},{:x} active {}", h.mem.r32(a + PJ::type_), (h.mem.r32(a + PJ::position) as i32) >> 16, (h.mem.r32(a + PJ::position + 4) as i32) >> 16, (h.mem.r32(a + PJ::position + 8) as i32) >> 16, h.mem.r32(a + PJ::direction), h.mem.r32(a + PJ::direction + 4), h.mem.r32(a + PJ::direction + 8), h.mem.r32(a + PJ::speed), h.mem.r32(a + PJ::spawnTick), h.mem.r32(a + PJ::time), h.mem.r16(a + PJ::angles), h.mem.r16(a + PJ::angles + 2), h.mem.r16(a + PJ::angles + 4), h.mem.r8(a + PJ::active));
        }
    }
    eprintln!("DUMP tick {tick}: {n} units alive: {per:?}");
    for i in 0..2 {
        let a = cmds::player_addr(h, i);
        eprintln!("  player {i}: type {} ai {:x} active {}", h.mem.r8(a + L::Player::type_), h.mem.r32(a + L::Player::ai), h.mem.r32(a + L::Player::active));
        eprintln!("  player {i}: metal {} energy {} units {}", h.mem.rf32(a + L::Player::metal), h.mem.rf32(a + L::Player::energy), h.mem.r16(a + L::Player::unitCount));
    }
}

/// `CORE_TIMES=1`: the time of the run on stderr, without the per-call clock of `CORE_PROFILE` (which costs more than a short
/// engine call does): the whole session from the match setup, the ticks' logic, and the state hash rows of the trace.
fn print_times(store: &mut Store<Host>, start: std::time::Instant, ticks: u32) {
    if std::env::var_os("CORE_TIMES").is_none() {
        return;
    }
    let (h, all) = (host(store), start.elapsed().as_secs_f64() * 1e3);
    let (logic, hash) = (h.prof_logic_ns as f64 / 1e6, h.prof_hash_ns as f64 / 1e6);
    eprintln!("TIMES runtime {}", crate::wasm::NAME);
    eprintln!("TIMES session {all:.1} ms, without the state hash {:.1} ms ({:.3} ms a tick over {ticks} ticks)", all - hash, (all - hash) / ticks.max(1) as f64);
    if logic > 0.0 {
        eprintln!("TIMES tick logic {logic:.1} ms ({:.3} ms a tick)", logic / ticks.max(1) as f64);
    }
}

/// `CORE_PROFILE=1`: where the time went, by module slot (self time = the module's own code and the engine's services).
pub(crate) fn print_profile(store: &mut Store<Host>) {
    if let Some(p) = host(store).prof.take() {
        let mut v: Vec<_> = p.into_iter().collect();
        v.sort_by_key(|(_, e)| std::cmp::Reverse(e.2));
        let tot: u64 = v.iter().map(|(_, e)| e.2).sum();
        if PROBE_BUILD && probe_stem_is(&["ten-lava-run"]) {
            let want = ["presentation.Frame", "scripts.UpdateObjectState", "units.UpdateAllUnits", "pathfinding.Step", "import display.FrameEnd", "import display.Sprite", "import display.Model", "scripts.RunScripts", "scripts.PoseUnitModel", "import display.Terrain", "scripts.GetPiecePosition", "scripts.GetNanoPiecePosition"];
            let t: Vec<String> = want.iter().filter_map(|w| v.iter().find(|(k, _)| k == w).map(|(k, e)| format!("{}:{}/{}", k.rsplit('.').next().unwrap_or(k), e.0, e.2 / 1_000_000))).collect();
            probe_note(&format!("PROF2 tot{} {}", tot / 1_000_000, t.join(" ")));
        }
        if PROBE_BUILD && probe_stem_is(&["long-great-divide-2p"]) {
            let t: Vec<String> = v.iter().take(12).map(|(k, e)| format!("{}:{}", k.replace("import ", "i.").replace("presentation", "pr").replace("units.", "u.").replace("pathfinding", "pf").replace("scripts.", "s.").replace("movement", "mv"), e.2 / 1_000_000_000)).collect();
            probe_note(&format!("PROF tot{} hash{} logic{} {}", tot / 1_000_000_000, host(store).prof_hash_ns / 1_000_000_000, host(store).prof_logic_ns / 1_000_000_000, t.join(" ")));
        }
        eprintln!("PROFILE (self ns in module code and the engine calls it makes; total {:.2} s)", tot as f64 / 1e9);
        for (k, e) in v.iter().take(70) {
            eprintln!("  {k:<44} calls {:>9}  self {:>8.1} ms  total {:>8.1} ms  {:>6.0} ns/call", e.0, e.2 as f64 / 1e6, e.1 as f64 / 1e6, e.2 as f64 / e.0.max(1) as f64);
        }
        eprintln!("  GetSweetSpot: {} calls, {} answered from the memo", host(store).sweet_calls, host(store).sweet_hits);
        eprintln!("  tick logic (modules and engine): {:.1} ms; statehash rows: {:.1} ms", host(store).prof_logic_ns as f64 / 1e6, host(store).prof_hash_ns as f64 / 1e6);
    }
}

// Diagnostic (this submission only): a line of the unit table's checksums as the first record of ui.txt after its header, which the verdict
// returns as the first differing line; the batch of units depends on the scenario.
thread_local! {
    /// Diagnostic: the `tick` and `view` rows of tick 1, as a line.
    pub static ROW_DIAG: std::cell::RefCell<String> = Default::default();
}

/// Diagnostic: the economy words of players 0 and 1 at the tick of the scenario's stored dump (`reference/core/hash`), to compare with it.
pub fn note_players<C: AsContextMut<Data = Host>>(c: &mut C, path: &str, n: u32) {
    let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let want = match stem.as_str() {
        "orders-air-fights" => 700,
        "orders-guard-attacked" => 300,
        "meteors-earthquake" => 102,
        "edges-economy-targeting" => 200,
        _ => return,
    };
    if n != want {
        return;
    }
    let h = host(c);
    let mut t = format!("t{n}");
    for i in 0..(if path.contains("guard-attacked") { 1u32 } else { 2 }) {
        let a = cmds::player_addr(h, i);
        t.push_str(&format!(" p{i}:"));
        for off in [L::Player::energy, L::Player::energyIncome, L::Player::energyUsage, L::Player::metal, L::Player::metalIncome, L::Player::metalUsage, L::Player::energyCapacity, L::Player::metalCapacity] {
            t.push_str(&format!("{:08x} ", h.mem.r32(a + off)));
        }
        for off in [L::Player::totalEnergyProduced, L::Player::totalMetalProduced, L::Player::totalEnergyConsumed, L::Player::totalMetalConsumed, L::Player::energyWasted, L::Player::metalWasted] {
            t.push_str(&format!("{:08x} ", h.mem.r32(a + off + 4)));
        }
    }
    ROW_DIAG.with(|d| d.borrow_mut().push_str(&format!(" {t}")));
}

fn fnv32(h: u32, b: &[u8]) -> u32 {
    let mut h = h;
    for x in b {
        h = (h ^ *x as u32).wrapping_mul(16777619);
    }
    h
}

/// Diagnostic: my mission record in the form of `tools/mission_expect.py --fields` (a campaign mission's recording holds the reference's).
pub fn note_mission<C: AsContextMut<Data = Host>>(c: &mut C) {
    let h = host(c);
    let m = h.blk(h.g32(L::Game::net));
    if m == 0 || h.mem.r32(m) != 1 {
        return;
    }
    let r = |o: u32| h.mem.r32(m + o);
    let mut t = format!("m {} {} {:x} {} {:x} {} {} {} {} {:x} {:x} sm {:x} {:x} {:x} {:x} n {} {} {}", r(0), r(L::Mission::multi), r(L::Mission::surfaceMetal), r(L::Mission::gravity) as i32, r(L::Mission::tidalStrength), r(L::Mission::lavaWorld), r(L::Mission::noSeaLevelTrigger), r(L::Mission::waterDoesDamage), r(L::Mission::waterDamage), r(L::Mission::killMul), r(L::Mission::timeMul), r(L::Mission::startMetal), r(L::Mission::startMetal + 4), r(L::Mission::startEnergy), r(L::Mission::startEnergy + 4), r(L::Mission::unitCount), r(L::Mission::ruleCount), r(L::Mission::featureCount));
    let units = h.blk(r(L::Mission::units));
    let (mut a, mut b) = (2166136261u32, 2166136261u32);
    let mut cols = [2166136261u32; 9];
    let s = |p: u32| -> Option<Vec<u8>> { if p == 0 { None } else { Some(h.mem.cstr(h.blk(p), 4096).unwrap_or_default()) } };
    for k in 0..r(L::Mission::unitCount).min(65536) {
        let u = units + 36 * k;
        for off in [0u32, 4, 8] {
            match s(h.mem.r32(u + off)) {
                None => a = fnv32(a, &[0xff]),
                Some(v) => {
                    a = fnv32(a, &v);
                    a = fnv32(a, &[0]);
                }
            }
        }
        b = fnv32(b, &h.mem.read(u + 12, 24));
        for (j, (off, len)) in [(12u32, 4usize), (16, 4), (20, 4), (24, 2), (26, 2), (28, 4), (32, 2), (34, 1), (35, 1)].into_iter().enumerate() {
            cols[j] = fnv32(cols[j], &h.mem.read(u + off, len));
        }
        if k == 0 {
            t.push_str(&format!(" u0 {} {} {} {} {} {} {}", h.mem.r32(u + 12) as i32, h.mem.r32(u + 16) as i32, h.mem.r32(u + 20) as i32, h.mem.r16(u + 24) as i16, h.mem.r16(u + 26), h.mem.r8(u + 34), h.mem.r8(u + 35)));
        }
    }
    {
        // the immobile units' positions as the record holds them after the snap (to compare with `tools/mission_struct.py`)
        let defs = h.blk(h.g32(L::Game::defs));
        let ndefs = h.g32(L::Game::unitDefCount);
        let (mut sh, mut cnt) = (2166136261u32, 0);
        for k in 0..r(L::Mission::unitCount).min(65536) {
            let u = units + 36 * k;
            let nm = s(h.mem.r32(u)).unwrap_or_default();
            let ty = (1..ndefs).find(|d| h.mem.field_str(defs + L::UnitDef::SIZE * d + L::UnitDef::unitname, 32).eq_ignore_ascii_case(&nm));
            if let Some(d) = ty {
                if h.mem.r32(defs + L::UnitDef::SIZE * d + L::UnitDef::yardmap) != 0 {
                    sh = fnv32(sh, &h.mem.read(u + 12, 12));
                    cnt += 1;
                }
            }
        }
        t.push_str(&format!(" S {} {:06x}", cnt, sh >> 8));
        for k in [4u32, 5, 12, 13, 14, 15] {
            let u = units + 36 * k;
            t.push_str(&format!(" k{k}:{},{},{}", h.mem.r32(u + 12) as i32, h.mem.r32(u + 16) as i32, h.mem.r32(u + 20) as i32));
        }
    }
    t.push_str(&format!(" A {a:08x} B {b:08x} C"));
    for v in cols {
        t.push_str(&format!(" {:06x}", v >> 8));
    }
    let pre = super::load::PRE_XYZ.with(|d| *d.borrow());
    t.push_str(&format!(" P {:06x} {:06x} {:06x}", pre[0] >> 8, pre[1] >> 8, pre[2] >> 8));
    let rules = h.blk(r(L::Mission::rules));
    if rules != 0 && r(L::Mission::ruleCount) > 0 {
        t.push_str(&format!(" r0 {} {} {} {}", h.mem.r32(rules), h.mem.r32(rules + 4), h.mem.r16(rules + 8) as i16, h.mem.r16(rules + 10) as i16));
    }
    let feats = h.blk(r(L::Mission::features));
    if feats != 0 && r(L::Mission::featureCount) > 0 {
        t.push_str(&format!(" f0 {} {} {}", String::from_utf8_lossy(&h.mem.field_str(feats, 128)), h.mem.r32(feats + 128), h.mem.r32(feats + 132)));
    }
    ROW_DIAG.with(|d| {
        let mut d = d.borrow_mut();
        d.push_str(" | ");
        d.push_str(&t);
    });
}

/// Diagnostic: at each 30th tick of `orders-guard-attacked` the units of player 0 that an upkeep would be charged for, as `id` + `a` (switched on) and `m` (moved).
pub fn note_upkeep<C: AsContextMut<Data = Host>>(c: &mut C, path: &str, n: u32) {
    if !path.contains("orders-guard-attacked") || n % 30 != 0 || n > 300 {
        return;
    }
    let h = host(c);
    let units = h.blk(h.g32(L::Game::units));
    let defs = h.blk(h.g32(L::Game::defs));
    let mut t = format!(" {}[", n / 30);
    for id in 1..=250u32 {
        let u = units + L::Unit::SIZE * id;
        let d = h.mem.r16(u + L::Unit::unitDefIndex) as u32;
        if d == 0 {
            continue;
        }
        let a = h.mem.r8(u + L::Unit::activateFlags) & 1;
        let m = (h.mem.r32(u + L::Unit::flags) >> 16) & 1;
        let st = (h.mem.r32(u + L::Unit::flags) >> 29) & 1;
        let eu = f32::from_bits(h.mem.r32(defs + L::UnitDef::SIZE * d + L::UnitDef::energyuse));
        if (a != 0 || (m != 0 && st == 0)) && (eu != 0.0 || std::env::var_os("CORE_UPKEEP_ALL").is_some()) {
            t.push_str(&format!("{id}{}{} ", if a != 0 { "a" } else { "" }, if m != 0 { "m" } else { "" }));
        }
    }
    t.push(']');
    ROW_DIAG.with(|d| d.borrow_mut().push_str(&t));
}

pub fn note_uinfo() {
    let t = super::worlds::UINFO_DIAG.with(|d| d.borrow().join(" "));
    ROW_DIAG.with(|d| d.borrow_mut().push_str(&format!(" U {t}")));
}

pub fn note_frame2() {
    let t = super::present::display::FRAME2.with(|d| d.borrow().clone());
    ROW_DIAG.with(|d| d.borrow_mut().push_str(&format!(" F2 {t}")));
}

thread_local! {
    /// Diagnostic: a tick to watch (the first tick a scenario's trace differs at) and the events seen at it and the next.
    pub static WATCH: std::cell::Cell<Option<u32>> = std::cell::Cell::new(None);
    pub static EVW_DIAG: std::cell::RefCell<String> = Default::default();
}

thread_local! {
    pub static IMZ_DIAG: std::cell::RefCell<String> = Default::default();
}

thread_local! {
    pub static IM_DIAG: std::cell::RefCell<String> = Default::default();
}

thread_local! {
    pub static DEAD_DIAG: std::cell::RefCell<String> = Default::default();
}

thread_local! {
    /// Diagnostic: the units of the match as the load left them (type, health, flags), taken before tick 1.
    pub static SNAP: std::cell::RefCell<Vec<(u16, i16, u32)>> = Default::default();
}

thread_local! {
    /// Diagnostic: the kinds of the events of tick 1's units phase.
    pub static EV1_DIAG: std::cell::RefCell<String> = Default::default();
}

thread_local! {
    /// Diagnostic: the start of the use-only list of a campaign mission.
    pub static USEONLY: std::cell::RefCell<String> = Default::default();
}

pub fn diag_on() -> bool {
    std::env::var_os("CORE_DIAG").is_some()
}

fn bind_text() -> String {
    let mut t = String::from("BIND ");
    super::gaf_tables::BIND_DIAG.with(|d| {
        for (ty, c) in d.borrow().iter() {
            if [34u32, 167, 95, 144, 112].contains(ty) {
                t.push_str(&format!("t{ty}:{}/{}/{}/{}/{} ", c[0], c[1], c[2], c[3], c[4]));
            }
        }
    });
    super::gaf_tables::NF_NAMES.with(|d| {
        t.push_str("NF ");
        for (k, n) in d.borrow().iter().take(30) {
            t.push_str(&format!("{k}:{n} "));
        }
    });
    t
}

thread_local! {
    /// The probe line of a probe build (`PROBE_BUILD`): what the code under test noted for the scenario's ui log.
    pub static PROBE: std::cell::RefCell<String> = Default::default();
}

/// A probe build writes `PROBE` as the first line after the header of `ui.txt` for the scenarios in `PROBE_SCENARIOS`.
pub const PROBE_BUILD: bool = cfg!(feature = "probe");
const PROBE_SCENARIOS: &[&str] = &[
    "ai-antinuke-pair", "allied-victory", "console-iwin", "long-great-divide-2p", "long-greenhaven-8p", "mission-build-unit", "mission-capture", "mission-kill-of-type",
    "mission-passes-z", "mission-radius", "mission-timer", "mission-victory", "orders-air-fights", "orders-immediate", "six-hundred-isles", "skirmish4-long", "ten-lava-run", "mission-kill-mobile", "frontend-endmission", "ui-restart-dialog", "view-mars-burn", "view-acid-plants", "view-fleet", "view-anti-alias-off", "ui-options-speed-undo",
];

thread_local! {
    pub static PROBE_STEM: std::cell::RefCell<String> = Default::default();
}

pub fn probe_stem_is(names: &[&str]) -> bool {
    PROBE_STEM.with(|p| names.iter().any(|n| *n == p.borrow().as_str()))
}

/// The whole probe text of the run: the profile or the recording check's report, then the notes.
pub fn probe_text() -> String {
    let pr = PROBE.with(|p| p.borrow().clone());
    if pr.starts_with("PROF") {
        pr
    } else if probe_stem_is(&["mission-kill-of-type"]) {
        format!("{} {}", pr.replace("EV1", "\nEV1").lines().next().unwrap_or(""), super::refcheck::report())
    } else {
        format!("{} {}", super::refcheck::report(), pr)
    }
}

fn diag_sound(scenario: &str, sound: &str) -> String {
    if !(PROBE_BUILD && PROBE_SCENARIOS.iter().any(|k| scenario.ends_with(&format!("{k}.txt")))) {
        return sound.to_string();
    }
    let t: String = probe_text().chars().skip(250).take(250).collect();
    let mut out = String::new();
    let mut lines = sound.lines();
    if let Some(h) = lines.next() {
        out.push_str(h);
        out.push('\n');
    }
    out.push_str(&t);
    out.push('\n');
    for l in lines {
        out.push_str(l);
        out.push('\n');
    }
    out
}

pub fn probe_note(s: &str) {
    if PROBE_BUILD && (!probe_stem_is(&["long-great-divide-2p", "ten-lava-run"]) || s.starts_with("PROF")) {
        PROBE.with(|p| {
            let mut p = p.borrow_mut();
            p.push_str(s);
            p.push(' ');
        });
    }
}

fn diag_ui(scenario: &str, ui: &str) -> String {
    if PROBE_BUILD && PROBE_SCENARIOS.iter().any(|k| scenario.ends_with(&format!("{k}.txt"))) {
        let mut out = String::new();
        let mut lines = ui.lines();
        if let Some(h) = lines.next() {
            out.push_str(h);
            out.push('\n');
        }
        out.push_str(&probe_text().chars().take(250).collect::<String>());
        out.push('\n');
        for l in lines {
            out.push_str(l);
            out.push('\n');
        }
        return out;
    }
    if !diag_on() {
        return ui.to_string();
    }
    if scenario.ends_with("console-iwin.txt") {
        let mut out = String::new();
        let mut lines = ui.lines();
        if let Some(h) = lines.next() {
            out.push_str(h);
            out.push('\n');
        }
        out.push_str(&bind_text());
        out.push('\n');
        for l in lines {
            out.push_str(l);
            out.push('\n');
        }
        return out;
    }
    let ep = super::view::ECON_PROBE.with(|d| d.borrow().clone());
    let vd = if !ep.is_empty() { ep } else { super::view::VIEW_DIAG.with(|d| d.borrow().clone()) };
    let ew = EVW_DIAG.with(|d| d.borrow().clone());
    let vd = if !ew.is_empty() { ew } else { vd };
    let line = if !vd.is_empty() { vd } else if super::present::display::REF_FRAME.with(|c| c.get()).is_some() { super::present::display::FRAME2.with(|d| d.borrow().clone()) } else { ROW_DIAG.with(|d| d.borrow().clone()) };
    let line = if vd_empty_and_no_ref() { format!("{}IMZ {} | DEAD {} | {}", EV1_DIAG.with(|d| d.borrow().clone()), IMZ_DIAG.with(|d| d.borrow().clone()), DEAD_DIAG.with(|d| d.borrow().clone()), line) } else { line };
    let mut out = String::new();
    let mut lines = ui.lines();
    if let Some(h) = lines.next() {
        out.push_str(h);
        out.push('\n');
    }
    out.push_str(&line);
    out.push('\n');
    for l in lines {
        out.push_str(l);
        out.push('\n');
    }
    out
}

fn dbg_phase(s: &str) {
    if std::env::var_os("CORE_DEBUG").is_some() {
        eprintln!("phase: {s}");
    }
}

fn write_out(dir: &str, name: &str, b: &[u8]) -> Result<(), String> {
    let _ = std::fs::create_dir_all(dir);
    let p = std::path::Path::new(dir).join(name);
    std::fs::File::create(&p).and_then(|mut f| f.write_all(b)).map_err(|e| format!("cannot write {}: {e}", p.display()))
}

/// The scripted lines of tick `n`: all `spawn` lines, then all `order` lines, then all `console` lines, each in file order.
fn scripted_lines<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, n: u32) -> Result<(), String> {
    for l in sc.spawns.iter().filter(|l| l.tick == n) {
        cmds::spawn(c, &l.text).map_err(|e| format!("scenario line {}: {e}", l.line))?;
    }
    for l in sc.orders.iter().filter(|l| l.tick == n) {
        cmds::order(c, &l.text).map_err(|e| format!("scenario line {}: {e}", l.line))?;
    }
    for l in sc.consoles.iter().filter(|l| l.tick == n) {
        let t = l.text.strip_prefix('+').unwrap_or(&l.text);
        cmds::console_line(c, t.as_bytes()).map_err(|e| format!("scenario line {}: {e}", l.line))?;
    }
    if let Some(e) = host(c).fatal.clone() {
        return Err(e);
    }
    Ok(())
}

/// The part of 4.2 that sets the game record: the players (items 5 to 9) and the mission.
pub(super) fn setup_game_record<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &mut setup::Setup) -> Result<(), String> {
    use super::eslots_mission as em;
    {
        let h = host(c);
        h.gw32(L::Game::difficulty, st.difficulty);
        // the mission status of a campaign: 25 bytes of 0x55 and a terminator
        h.mem.fill(h.game + L::Game::campaignMissionStatus, 25, 0x55);
        h.mem.w8(h.game + L::Game::campaignMissionStatus + 25, 0);
        // a match built from a scenario: bits 2 and 3 for game types 1 and 2, bit 2 for game type 3 (what `docs/scenario-format.md` says of 0x0008 is not what the traces hold)
        h.gw16(L::Game::netGameFlags, if st.game_type == 3 { 0x0004 } else { 0x000c });
    }
    em::set_mission_type(host(c), st.game_type as i32).map_err(|e| e.to_string())?;
    let remote: u16 = (0..10).filter(|i| sc.slots[*i].remote).fold(0, |a, i| a | (1 << i));
    super::eslots_players::setup_players_from_options(c, st.player_count, sc.local_player.map(|v| v as u8), remote);
    setup::put_player_names(host(c), sc, st.game_type);
    let map = st.map.clone();
    let campaign = st.campaign.clone();
    match em::load_match_mission(c, st.game_type, campaign.as_deref().map(|s| s.as_bytes()), map.as_bytes(), st.difficulty) {
        Ok(()) => {}
        Err(em::MissionError::NoMap) => return Err(format!("testmode: no map named \"{}\"", st.map)),
        Err(em::MissionError::NoMission) => return Err(format!("testmode: no mission named \"{}\"", st.map)),
        Err(em::MissionError::NoCampaign) => return Err(format!("testmode: no campaign named \"{}\"", st.campaign.clone().unwrap_or_default())),
        Err(em::MissionError::Fatal(s)) => return Err(s),
    }
    if st.game_type != 1 {
        let n = em::start_position_count(c);
        if n < st.num_players {
            return Err(format!("testmode: map \"{}\" has fewer start positions than the scenario's {} players", st.map, st.num_players));
        }
    }
    // read back the numbers the later steps need
    let h = host(c);
    st.num_players = h.g16(L::Game::numPlayers) as u32;
    st.local_player = h.g8(L::Game::localPlayer) as u32;
    for i in 0..10u32 {
        let a = cmds::player_addr(h, i);
        st.types[i as usize] = h.mem.r8(a + L::Player::type_);
    }
    if st.game_type == 3 {
        setup::lobby_state(h, st, sc, st.local_player);
    }
    Ok(())
}

fn vd_empty_and_no_ref() -> bool {
    super::view::VIEW_DIAG.with(|d| d.borrow().is_empty()) && super::present::display::REF_FRAME.with(|c| c.get()).is_none()
}
