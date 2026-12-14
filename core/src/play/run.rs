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

fn rows_for<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<crate::statehash::Rows, String> {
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
    let mut m = Machine::new()?;
    m.init_state();
    let store: &mut Store<Host> = &mut m.store;
    // the files service: mounted as the game's start does
    {
        let mut files = files::vfs::GameFiles::new(&a.game);
        files.mount();
        host(store).files = Some(files);
        host(store).rng.main = sc.crt_seed;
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
    setup_game_record(store, &sc, &mut st)?;
    // the load (4.3)
    load::load_match(store, &sc, &st, &mut digest)?;
    let mut files = Files { trace: String::new() };
    files.trace.push_str(&format!(
        "bt-trace 10\ncommit unknown\nscenario {}\ngame_seed {}\ncrt_seed {}\nview_seed {}\nfpu_control_word 0x{:05x}\n",
        sc.path, sc.game_seed, sc.crt_seed, sc.view_seed, sc.fpu_control_word
    ));
    let mut last_msg = String::new();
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

fn write_out(dir: &str, name: &str, b: &[u8]) -> Result<(), String> {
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
