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
    /// The wait before the frame is over: its work is timed from there.
    paced: bool,
}

impl live::Front for Front {
    fn input(&mut self, frame: u32, _battle: bool) -> Vec<FInput> {
        self.script.iter().filter(|(f, _)| *f == frame).map(|(_, l)| parse_input(l).expect("an input line")).collect()
    }
    fn paced(&mut self) {
        self.paced = true;
    }
    fn present(&mut self, p: live::Packet) -> bool {
        assert!(std::mem::take(&mut self.paced) || p.tick == 0, "frame {} was given with no word of its start", p.frame);
        for op in &p.ops {
            if let LiveOp::Line(l) = op {
                if l.starts_with("outline ") && p.frame == FRAMES {
                    self.texts.push(l.clone());
                }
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

/// The units of the match of `OFFERS`, by slot, type and place.
const UNITS: &str = "spawn 5 0 ARMCK 1700 1000\nspawn 5 0 ARMPW 1700 1080\nspawn 5 0 ARMLAB 1920 1120\nspawn 5 0 ARMSOLAR 1920 960\nspawn 5 0 ARMFIG 1760 1100\n";

/// Plays `MATCH`, with `UNITS` for the name "offers" and on a map with a sea for "water", with a client mod of each script: the texts drawn and the last frame's outlines, the commands given and the sync hashes.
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
    let offers = name == "offers";
    let water = name == "water";
    // the core's modules call each other deeply through the interpreter
    let run = std::thread::Builder::new().stack_size(1 << 30).spawn(move || {
        let (mut front, mut hook) = (Front { script, texts: Vec::new(), paced: false }, Hook::default());
        let m = live::NetMatch { scenario: if water { MATCH.replace("Painted Desert", "Coast To Coast") } else if offers { format!("{MATCH}{UNITS}") } else { MATCH.into() }, hash_every: 1, dump_dir: None };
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

/// Orders the interface offers a unit, and ones it doesn't.
const OFFERS: &str = r#"
local n, said = 0, {}
local function check(name, got, want) if got ~= want then said[#said + 1] = name end end
Client.on("frame", function()
  n = n + 1
  if n ~= 40 and n ~= 60 then return end
  local ty = {}
  for k = 1, 2000 do if not UnitDefs[k] then break end ty[UnitDefs[k].unitname] = k end
  local v = View.units({"id", "type", "x", "y", "z", "own"})
  local u, x, z = {}, {}, {}
  for i = 1, v.n do local name = UnitDefs[v.type[i]].unitname if v.own[i] then u[name], x[name], z[name] = v.id[i], v.x[i], v.z[i] end end
  local com, ck, pw, lab, solar, fig = u.ARMCOM, u.ARMCK, u.ARMPW, u.ARMLAB, u.ARMSOLAR, u.ARMFIG
  if n == 60 then
    local kinds = {}
    for _, id in ipairs({com, ck}) do local o = View.orders(id, {"type"}) local has = 0 for i = 1, o.n do if o.type[i] == ty.ARMALAB then has = 1 end end kinds[#kinds + 1] = has end
    check("who builds " .. table.concat(kinds), table.concat(kinds), "01")
    said[#said + 1] = "checked"
    return
  end
  local cx, cz
  local sites = {}
  for dz = -8, 8, 4 do for dx = -14, 14, 4 do sites[#sites + 1], sites[#sites + 2] = x.ARMCOM // 16 + dx, z.ARMCOM // 16 + dz end end
  local ok = Site.test(ty.ARMALAB, sites)
  for i = 1, #ok do if ok[i] then cx, cz = sites[2 * i - 1], sites[2 * i] break end end
  check("a site", cx ~= nil, true)
  local X, Z = x.ARMCOM, z.ARMCOM
  check("lab by commander", Order.build({com}, ty.ARMALAB, cx, cz), false)
  check("solar by commander", Order.build({com}, ty.ARMSOLAR, cx, cz), true)
  check("solar on the commander", Order.build({com}, ty.ARMSOLAR, X // 16, Z // 16), false)
  check("kbot placed by the factory", Order.build({lab}, ty.ARMPW, cx, cz), false)
  check("solar by the factory", Order.build({lab}, ty.ARMSOLAR, cx, cz), false)
  check("solar by a kbot", Order.build({pw}, ty.ARMSOLAR, cx, cz), false)
  check("kbot made", Order.produce(lab, ty.ARMPW, 1), true)
  check("other side's kbot made", Order.produce(lab, ty.CORAK, 1), false)
  check("solar made", Order.produce(lab, ty.ARMSOLAR, 1), false)
  check("solar made by commander", Order.produce(com, ty.ARMSOLAR, 1), false)
  check("reclaim a kbot", Order.give({ck}, 12, X, 0, Z, pw), true)
  check("reclaim the commander", Order.give({ck}, 12, X, 0, Z, com), false)
  check("reclaim by a kbot", Order.give({pw}, 12, X, 0, Z, ck), false)
  check("capture by a kbot", Order.give({pw}, 13, X, 0, Z, ck), false)
  check("attack by a builder", Order.give({ck}, 3, X, 0, Z), false)
  check("guard", Order.give({pw}, 7, X, 0, Z, com), true)
  check("guard an aircraft", Order.give({pw}, 7, X, 0, Z, fig), false)
  check("move", Order.give({pw}, 2, X, 32000, Z), true)
  check("move a building", Order.give({solar}, 2, X, 0, Z), false)
  check("stop", Order.stop({pw}), true)
  check("stop a building", Order.stop({solar}), false)
  check("lab by both", Order.build({com, ck}, ty.ARMALAB, cx, cz), true)
end)
Client.on("draw", function() Draw.text(200, 200, "[" .. table.concat(said, "; ") .. "]", 255) end)
"#;

/// Draws the site the game's own box is at, in colour 77, over a sloping seabed.
const WATER: &str = r#"
local n, ty = 0
for k = 1, 2000 do if UnitDefs[k] and UnitDefs[k].unitname == "ARMRAD" then ty = k break end end
Client.on("frame", function()
  n = n + 1
  if n == 20 then local u = View.units({"id", "own"}) for i = 1, u.n do if u.own[i] then UI.select({u.id[i]}) end end end
  if n == 22 then UI.camera(151 * 16, 46 * 16) UI.mode(14, ty) end
end)
Client.on("draw", function()
  local s = UI.state()
  if s.mode ~= 14 then return end
  Draw.site(ty, s.siteX, s.siteZ, 77)
  local _, h = Site.test(ty, {s.siteX, s.siteZ})
  local _, _, sea = Map.size()
  local middle = Map.height(16 * s.siteX + 16, 16 * s.siteZ + 16)
  Draw.text(150, 60, h[1] + 8 < middle and middle < sea and "a slope under water" or "flat", 255)
end)
"#;

/// Asks for the test of all the sites it can in its first frames.
const BURNER: &str = r#"
local ty, n, frames = nil, 0, 0
for k = 1, 2000 do if UnitDefs[k] and UnitDefs[k].unitname == "ARMSOLAR" then ty = k break end end
local sites = {}
for i = 0, 255 do sites[2 * i + 1], sites[2 * i + 2] = 20 + i % 16, 20 + i // 16 end
Client.on("frame", function()
  frames = frames + 1
  if frames > 3 then return end
  n = 0
  for i = 1, 20000 do if pcall(Site.test, ty, sites) then n = n + 1 end end
end)
Client.on("draw", function() Draw.text(200, 200, "burned " .. n, 255) end)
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

    // the scales are the player's own: the match is as with nobody's input, and a click in a scaled view finds what it shows
    let scaled = "UI.scale(0.5) UI.zoom(2, 384, 230) Client.on('draw', function() local s = UI.state() Draw.text(200, 200, table.concat({s.screenW, s.viewW, s.scale, s.zoom}, ' '), 255) end)";
    let (texts, commands, hashes) = play(&game, "scaled", &[scaled], &[]);
    assert_eq!((commands, hashes == idle), (0, true));
    assert!(texts.iter().any(|t| t == "1280 288 0.5 2.0"), "{:?}", texts.last());

    // a drawn site is where the game's box is, also over water
    let (texts, _, _) = play(&game, "water", &[WATER], &[(30, "mouse move 300 200")]);
    assert!(texts.iter().any(|t| t == "a slope under water"));
    let boxes: Vec<&str> = texts.iter().filter(|t| t.starts_with("outline ")).filter_map(|t| t.rsplit_once(' ')).map(|(at, _)| at).collect();
    let (drawn, others) = boxes.split_last().unwrap();
    assert!(texts.iter().any(|t| *t == format!("{drawn} 77")) && others.contains(drawn), "{boxes:?}");

    // a mod that asks for as much as it can doesn't end the match
    let (texts, _, hashes) = play(&game, "burner", &[BURNER, BURNER], &[]);
    assert_eq!((texts.iter().filter(|t| *t == "burned 64").count() > 200, hashes == idle), (true, true));

    // only what the interface offers each unit is sent
    let (texts, commands, _) = play(&game, "offers", &[OFFERS], &[]);
    assert_eq!((texts.iter().rfind(|t| t.starts_with('[')).map(String::as_str), commands), (Some("[checked]"), 7));
}
