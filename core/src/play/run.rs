//! `CORE play --game DIR scenarios/NAME.txt --out DIR` (engine-play.md 4.1).
use super::events_digest::Digest;
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::routes::Module;
use super::scenario::{self, Scenario};
use super::{cmds, load, setup, tick};
use std::io::Write;
use wasmi::{AsContextMut, Store};

pub struct Args {
    pub game: String,
    pub scenario: String,
    pub out: String,
}

pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let (mut game, mut scenario, mut out) = (None, None, None);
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
            s => {
                scenario = Some(s.to_string());
                i += 1;
            }
        }
    }
    Ok(Args { game: game.ok_or("usage: core play --game DIR scenarios/NAME.txt --out DIR")?, scenario: scenario.ok_or("no scenario")?, out: out.ok_or("no --out")? })
}

struct Files {
    trace: String,
}

pub fn rows_for<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<crate::statehash::Rows, String> {
    let h = host(c);
    let ctx = crate::statehash::Ctx { mem: h.mem.all(), game: h.game, sim: h.sim, block_base: BLOCK_BASE, block_end: BLOCK_BASE + BLOCK_MAX, load_base: LOAD_BASE };
    crate::statehash::compute_tick(&ctx, h.rng.seed, h.rng.main)
}

pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}

fn run_inner(args: &[String]) -> Result<(), String> {
    let a = parse_args(args)?;
    let text = std::fs::read_to_string(&a.scenario).map_err(|e| format!("testmode: cannot read {}: {e}", a.scenario))?;
    let sc = scenario::parse(&a.scenario, &text)?;
    let use_pres = std::env::var_os("CORE_NOPRES").is_none();
    let mut m = Machine::new_with(use_pres)?;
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
    if sc.frontend {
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
    // the match setup (4.2)
    let mut st = setup::setup_match(store, &sc, sides)?;
    dbg_phase("setup_game_record");
    setup_game_record(store, &sc, &mut st).map_err(|e| { dbg_phase(&format!("setup_game_record failed: {e}")); e })?;
    if use_pres {
        let mut trace = format!(
            "bt-trace 10\ncommit unknown\nscenario {}\ngame_seed {}\ncrt_seed {}\nview_seed {}\nfpu_control_word 0x{:05x}\n",
            sc.path, sc.game_seed, sc.crt_seed, sc.view_seed, sc.fpu_control_word
        );
        let msg = super::session::play(store, &sc, &st, &mut digest, &mut trace)?;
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
    dbg_phase("load_match");
    // the load (4.3)
    load::load_match(store, &sc, &st, &mut digest)?;
    let mut files = Files { trace: String::new() };
    files.trace.push_str(&format!(
        "bt-trace 10\ncommit unknown\nscenario {}\ngame_seed {}\ncrt_seed {}\nview_seed {}\nfpu_control_word 0x{:05x}\n",
        sc.path, sc.game_seed, sc.crt_seed, sc.view_seed, sc.fpu_control_word
    ));
    let mut last_msg = String::new();
    let dump_every: Option<u32> = std::env::var("CORE_DUMP").ok().and_then(|v| v.parse().ok());
    for n in 1..=sc.ticks {
        host(store).set_game_tick(n);
        host(store).in_tick = false;
        tick::before_step(store, &sc, st.game_type, n);
        scripted_lines(store, &sc, n)?;
        if host(store).fatal.is_some() {
            break;
        }
        tick::logic(store, &mut digest).map_err(|e| host(store).fatal.clone().unwrap_or_else(|| e.to_string()))?;
        tick::drain(store, &mut digest, "sharing");
        let rows = rows_for(store)?;
        files.trace.push_str(&format!("{} tick {:016x}\n", n, rows.tick));
        if let Some(k) = dump_every {
            if k > 0 && (n % k == 0 || n == 1) {
                dump_state(store, n);
            }
        }
        if tick::match_over(host(store)) {
            last_msg = format!("testmode: game over at tick {n}");
            break;
        }
        if n == sc.ticks {
            last_msg = format!("testmode: reached tick {}", sc.ticks);
        }
    }
    eprintln!("{last_msg}");
    write_out(&a.out, "trace.txt", files.trace.as_bytes())?;
    write_out(&a.out, "events.txt", digest.text().as_bytes())?;
    Ok(())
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
                "  unit {i} {name} grp {} p{p} at ({},{}) hp {} fl {:x} act {:x} cob {:x} orders{orders}",
                h.mem.r16(u + L::Unit::group) as i16,
                h.mem.r16(u + L::Unit::xWhole) as i16,
                h.mem.r16(u + L::Unit::zWhole) as i16,
                h.mem.r16(u + L::Unit::health) as i16,
                fl,
                h.mem.r8(u + L::Unit::activateFlags),
                h.mem.r8(u + L::Unit::cobStateFlags)
            );
        }
    }
    let _ = defs;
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
    eprintln!("DUMP tick {tick}: {n} units alive: {per:?}");
    for i in 0..2 {
        let a = cmds::player_addr(h, i);
        eprintln!("  player {i}: type {} ai {:x} active {}", h.mem.r8(a + L::Player::type_), h.mem.r32(a + L::Player::ai), h.mem.r32(a + L::Player::active));
        eprintln!("  player {i}: metal {} energy {} units {}", h.mem.rf32(a + L::Player::metal), h.mem.rf32(a + L::Player::energy), h.mem.r16(a + L::Player::unitCount));
    }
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
fn setup_game_record<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, st: &mut setup::Setup) -> Result<(), String> {
    use super::eslots_mission as em;
    {
        let h = host(c);
        h.gw32(L::Game::difficulty, st.difficulty);
        // the mission status of a campaign: 25 bytes of 0x55 and a terminator
        h.mem.fill(h.game + L::Game::campaignMissionStatus, 25, 0x55);
        h.mem.w8(h.game + L::Game::campaignMissionStatus + 25, 0);
        h.gw16(L::Game::netGameFlags, if st.game_type == 3 { 0 } else { 8 });
    }
    em::set_mission_type(host(c), st.game_type as i32).map_err(|e| e.to_string())?;
    let remote: u16 = (0..10).filter(|i| sc.slots[*i].remote).fold(0, |a, i| a | (1 << i));
    super::eslots_players::setup_players_from_options(c, st.player_count, sc.local_player.map(|v| v as u8), remote);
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
    Ok(())
}
