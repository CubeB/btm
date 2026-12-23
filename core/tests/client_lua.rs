//! Client mods in a match with the real presentation (`specs/client-lua.md`). Needs the game data: `TA_DIR` names it, and the tests do
//! nothing without it.
#![cfg(feature = "mods")]
mod common;

use engine_core::mods::{input::LaunchArgs, session};
use engine_core::play::frame_types::FInput;
use engine_core::play::lockstep_hook::{Command, Gate, Lockstep};
use engine_core::play::present::display::{unspell, LiveOp};
use engine_core::play::session::{live, parse_input};
use std::path::Path;

const MATCH: &str = "game_type 2\nmap Painted Desert\ngame_seed 7\ncrt_seed 9\nview_seed 5\nticks 100000\nstart_positions fixed\nplayer0.controller human\nplayer0.side ARM\nplayer1.controller human\nplayer1.side CORE\n";
const FRAMES: u32 = 120;

struct Front {
    script: &'static [(u32, &'static str)],
    texts: Vec<String>,
}

impl live::Front for Front {
    fn input(&mut self, frame: u32, _battle: bool) -> Vec<FInput> {
        self.script.iter().filter(|(f, _)| *f == frame).map(|(_, l)| parse_input(l).expect("an input line")).collect()
    }
    fn present(&mut self, p: live::Packet) -> bool {
        for op in &p.ops {
            if let LiveOp::Line(l) = op {
                if l.starts_with("text ") {
                    let t = unspell(l.rsplit(' ').next().unwrap().as_bytes());
                    self.texts.push(String::from_utf8_lossy(&t).into_owned());
                }
            }
        }
        p.frame < FRAMES
    }
    fn wait_active(&mut self) -> bool {
        true
    }
    fn realtime(&self) -> bool {
        false
    }
}

/// One player's match at a tick a frame.
#[derive(Default)]
struct Hook {
    given: Vec<Command>,
    commands: usize,
    hashes: Vec<(u32, u64)>,
    played: bool,
}

impl Lockstep for Hook {
    fn submit(&mut self, cmd: Command) {
        self.commands += 1;
        self.given.push(cmd);
    }
    fn gate(&mut self, _next_tick: u32) -> Gate {
        self.played = !self.played;
        if self.played { Gate::Ready(std::mem::take(&mut self.given)) } else { Gate::Wait }
    }
    fn hash(&mut self, tick: u32, sync: u64) {
        self.hashes.push((tick, sync));
    }
}

/// Plays `MATCH` with a client mod of each script: the texts drawn, the commands given and the sync hashes.
fn play(game: &str, name: &str, scripts: &[&str], script: &'static [(u32, &'static str)]) -> (Vec<String>, usize, Vec<(u32, u64)>) {
    let store = std::env::temp_dir().join(format!("btm-client-lua-{}-{name}", std::process::id()));
    let mut args = LaunchArgs::default();
    args.store = Some(store.to_string_lossy().into_owned());
    for (i, s) in scripts.iter().enumerate() {
        let part = common::put(&store, s.as_bytes());
        let manifest = format!(r#"{{"format": 1, "name": "T{i}", "version": "1", "requires": {{"client_lua": 1}}, "parts": [{{"kind": "lua", "name": "main.lua", "digest": "{part}", "synced": false}}]}}"#);
        args.client_mods.push(engine_core::mods::sha256(manifest.as_bytes()));
        common::put(&store, manifest.as_bytes());
    }
    session::set_launch(args);
    let game = game.to_string();
    // the core's modules call each other deeply through the interpreter
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(move || {
        let (mut front, mut hook) = (Front { script, texts: Vec::new() }, Hook::default());
        let m = live::NetMatch { scenario: MATCH.into(), hash_every: 1, dump_dir: None };
        live::run_match(&game, &mut front, &m, &mut hook).unwrap();
        (front.texts, hook.commands, hook.hashes)
    });
    let out = run.unwrap().join().unwrap();
    let _ = std::fs::remove_dir_all(&store);
    out
}

/// Selects the commander, then orders it to a place.
const MOVE: &[(u32, &str)] = &[(20, "mouse move 384 230"), (21, "mouse left down 384 230"), (22, "mouse left up 384 230"), (40, "mouse move 300 300"), (41, "mouse left down 300 300"), (42, "mouse left up 300 300")];

const READER: &str = r#"
Client.on("frame", function()
  local u = View.units({"id", "type", "own", "selectable", "building", "x", "y", "z", "health"})
  local d = UnitDefs[u.type[1]]
  text = table.concat({u.n, d.unitname, tostring(d.builder), tostring(u.own[1]), tostring(u.building[1]), u.health[1], View.sight(u.x[1], u.z[1])}, " ")
  if not map then map = Image.map(100, 100, true) end
  Image.refresh(map)
  local cx, cz = u.x[1] // 16, u.z[1] // 16
  local solar
  for k = 1, 1000 do if UnitDefs[k] and UnitDefs[k].unitname == "ARMSOLAR" then solar = k break end end
  local ok = Site.test(solar, {cx - 8, cz + 4, cx, cz, -1, 0})
  sites = table.concat({"sites", tostring(ok[1]), tostring(ok[2]), tostring(ok[3])}, " ")
  UI.cover(true, 128, 32, 100, 100)
end)
Client.on("draw", function() Draw.image(map, 128, 32) Draw.text(200, 200, text, 255) Draw.text(200, 220, sites, 255) end)
"#;

/// One test, since the launch arguments are the process's.
#[test]
fn client_mods_in_a_match() {
    let Some(game) = std::env::var("TA_DIR").ok().filter(|d| Path::new(d).is_dir()) else {
        eprintln!("TA_DIR names no game data: nothing is played");
        return;
    };
    let (_, commands, plain) = play(&game, "none", &[], MOVE);
    assert_eq!(commands, 1);
    assert!(plain.len() > 100);

    // a mod that only looks changes nothing: the match is as with nobody's input
    let (_, _, idle) = play(&game, "idle", &[], &[]);
    let (texts, commands, hashes) = play(&game, "reader", &[READER], &[]);
    assert_eq!((commands, hashes == idle), (0, true));
    assert!(texts.iter().any(|t| t == "1 ARMCOM true true false 3000 2"), "{:?}", texts.last());
    assert!(texts.iter().any(|t| t == "sites true false false"), "{:?}", texts.last());

    // the presentation gets no event a mod consumed, and gives the order otherwise
    let (_, commands, hashes) = play(&game, "watcher", &["Client.on('input', function(e) end)"], MOVE);
    assert_eq!((commands, hashes == plain), (1, true));
    let (_, commands, hashes) = play(&game, "taker", &["Client.on('input', function(e) return e.type == 'down' end)"], MOVE);
    assert_eq!((commands, hashes == idle), (0, true));

    // a script's order goes the same way as the interface's
    let order = "local n = 0 Client.on('frame', function() n = n + 1 if n == 30 then local u = View.units({'id', 'x', 'y', 'z'}) assert(Order.give({u.id[1]}, 2, u.x[1] - 80, u.y[1], u.z[1])) end end)";
    let (_, commands, hashes) = play(&game, "order", &[order], &[]);
    assert_eq!((commands, hashes == idle), (1, false));
}
