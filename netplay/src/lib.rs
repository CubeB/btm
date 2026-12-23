//! The network side of a peer of a multiplayer match (docs/multiplayer-implementation.md, sections 3 to 5), and the options of the program
//! `btm-netplay`, a headless peer.
//!
//! It plays a match with no presentation module under a lockstep hook that speaks `btm-net` over one UDP socket. The host is given
//! the scenario; a guest gets it from the host. Each peer gives only the scripted orders of its own slot; the others' arrive in the
//! host's bundles.
//!
//! ```text
//! btm-netplay --game DIR --out DIR --host scenario.txt [--players N] (--lan | --advertise IP | --stun HOST:PORT ...) [--port P] [--lobby]
//! btm-netplay --game DIR --out DIR --host --map NAME [--players N] [--sides ARM,CORE,...] [--teams 1,2,...] [--colors 0,1,...]
//!     [--ai SLOTS] [--commander-death 0|1] [--ticks N] ...
//! btm-netplay --game DIR --out DIR --join [CODE] [--port P]
//! btm-netplay --game DIR --out DIR --replay FILE [--slot N]
//!     [--slot N] [--name S] [--tick-ms N] [--delay N] [--hash-every N] [--drop-ms N] [--to-end] [--no-stun]
//!     [--secret HEX | --secret -] test knobs: [--poke TICK] [--join 127.0.0.1:PORT --secret HEX [scenario.txt]]
//! ```
//!
//! The host prints an invite code, which holds its address and the session's secret. `--lan` makes it of this machine's address on
//! its network and `--advertise IP` of the address given; with neither, public STUN servers are asked what address the socket has
//! from outside, after a notice that says which servers and what they will see. `--join` with no code asks for it on the terminal,
//! so that the secret is in no shell history.
//!
//! A guest that joins waits in the lobby. The host starts the match by itself when `--players` people are in, or, with `--lobby`,
//! when `start` is typed on its terminal, where `map NAME`, `kick SLOT` (or a name) and `players` also work (section 5.7). The
//! start fixes the match's text: a match made of the flags (`--map`) is made again for the people present, and every text gets the
//! players' names.
use btm_net::invite::{self, Invite};
pub use btm_net::join::MAX_MATCH_TEXT;
use btm_net::join::{self, Hello, Lobby, LobbyState, Refusal, Seat, Welcome};
use btm_net::mac;
use btm_net::msg::Verdict;
use btm_net::packet::{self, Type};
use btm_net::session::{Event, Guest, Host};
use btm_net::stun;
use engine_core::play::lockstep_hook::{self as ls, Cmd, Command, Gate, Lockstep, RecordWriter};
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub mod discover;
pub mod menu;
pub mod portmap;

/// The public servers asked when none is named (section 5.3).
const DEFAULT_STUN: [&str; 2] = ["stun.l.google.com:19302", "stun.cloudflare.com:3478"];

pub struct Args {
    pub game: String,
    pub out: String,
    pub scenario: Option<String>,
    /// the match's text itself, in the place of a file
    pub scenario_text: Option<String>,
    pub slot: u8,
    pub secret: Option<Vec<u8>>,
    /// `--secret -`: the host reads the secret from the first line of stdin, which stays its terminal after
    pub secret_stdin: bool,
    pub host: bool,
    pub players: usize,
    pub port: u16,
    pub lan: bool,
    pub advertise: Option<Ipv4Addr>,
    pub stun: Vec<String>,
    pub no_stun: bool,
    /// `Some("")` asks for the code on the terminal
    pub join: Option<String>,
    pub replay: Option<String>,
    pub tick_ms: u64,
    pub delay: u32,
    pub hash_every: u32,
    pub drop_ms: Option<u64>,
    pub name: String,
    pub poke: Option<u32>,
    /// the match stops when it is decided, not at the scenario's last tick
    pub to_end: bool,
    /// a guest that has no welcome after this long shows a reply code (section 5.4, step 4)
    pub reply_after_ms: u64,
    /// test knob: the host hears no hello until a reply code is given it, as behind a router that lets nothing in
    pub deaf: bool,
    /// the computer-player mod this machine has, when the match names one (section 7)
    pub ai_mod: Option<String>,
    /// a match made of the host's flags (`--map`) in the place of a scenario: the lobby makes its text again for the people present
    pub generate: Option<Generated>,
    /// the host starts the match by itself when `--players` people are in; false waits for `start` on its terminal
    pub auto_start: bool,
    /// the game's menus (menu.rs): what the session shows them, the lines that stand for the host's terminal, and a flag that ends
    /// the session before the match. None for the command line's way
    pub panel: Option<Arc<Mutex<menu::Panel>>>,
    pub typed: Option<Arc<Mutex<Option<std::sync::mpsc::Receiver<String>>>>>,
    pub cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// a host over the internet does not ask its router to forward its port (`portmap.rs`)
    pub no_portmap: bool,
    /// the mod arguments (`specs/mods.md`, section 4.1), handed on to the core
    #[cfg(feature = "mods")]
    pub mods: engine_core::mods::input::LaunchArgs,
}

pub const USAGE: &str = "usage: btm-netplay --game DIR --out DIR --host scenario.txt [--players N] (--lan | --advertise IP | --stun HOST:PORT) [--port P] [--lobby]\n       btm-netplay --game DIR --out DIR --host --map NAME [--players N] [--sides ARM,CORE,...] [--teams 1,2,...] [--colors 0,1,...] [--ai SLOTS] [--commander-death 0|1] [--ticks N] (--lan | ...)\n       btm-netplay --game DIR --out DIR --join [CODE] [--port P]     (with no code, it is asked for: prefer that, it keeps the code out of the shell's history)\n       btm-netplay --game DIR --out DIR --replay FILE\n       btm-netplay --version\n  --lobby: the host waits for `start` on its terminal (there also `map NAME`, `kick SLOT`, `players`) instead of starting when --players have joined\n  --secret -: the host reads its secret, 10 hex digits, from the first line of stdin";

/// A match made of the host's flags (`--map`), not of a file: people in the first slots, a side each. The lobby makes its text again
/// for the people present when the match starts, so that no slot of somebody absent is left in it.
#[derive(Clone, Debug)]
pub struct Generated {
    pub map: String,
    /// the side of each slot of a person, by its slot in the lobby: as many as `--players`
    pub sides: Vec<String>,
    pub commander_death: u32,
    /// the seeds of the game, of the computer's draws and of the view, drawn when the host starts
    pub seeds: [u32; 3],
    /// the match's length in ticks; it is meant to end before (a test makes it short)
    pub ticks: u32,
    /// the options the game's battle room sets (menu.rs): the start positions fixed or random, the scenario's `mapping` (1: the
    /// terrain is black until explored), and the line of sight as the room's button has it (0 true, 1 circular, 2 permanent)
    pub fixed: bool,
    pub mapping: u32,
    pub los: u8,
    /// by lobby slot, as `sides`: the colour (0 to 9, distinct among the seats taken), the team (0 none, 1 to 4: the same team is
    /// allies) and whether the seat is a computer player's (the game's battle room sets these; a match of the command line has the
    /// defaults: colour of the slot, no team, nobody a computer)
    pub colors: Vec<u8>,
    pub teams: Vec<u8>,
    pub ai: Vec<bool>,
}

impl Generated {
    pub fn new(map: &str, players: usize, sides: &[String], commander_death: u32, ticks: Option<u32>) -> Result<Generated, String> {
        if commander_death > 1 {
            return Err("--commander-death is 0 (the match goes on) or 1 (a commander's death ends its player); the respawn is not played between people yet".into());
        }
        if !(2..=10).contains(&players) {
            return Err("--players is 2 to 10".to_string());
        }
        let mut v = Vec::new();
        for p in 0..players {
            let side = sides.get(p).map(|s| s.trim().to_uppercase()).unwrap_or(if p % 2 == 0 { "ARM".into() } else { "CORE".into() });
            if side != "ARM" && side != "CORE" {
                return Err(format!("--sides takes ARM and CORE, not {side}"));
            }
            v.push(side);
        }
        let map = map.trim().trim_matches('"').trim().to_string();
        if map.is_empty() || map.len() > join::MAX_MAP || map.chars().any(|c| c.is_control()) {
            return Err("--map needs the name of a map".to_string());
        }
        Ok(Generated {
            map,
            colors: (0..v.len() as u8).collect(),
            teams: vec![0; v.len()],
            ai: vec![false; v.len()],
            sides: v,
            commander_death,
            seeds: random_seeds(),
            ticks: ticks.unwrap_or(4_000_000).max(1),
            fixed: true,
            mapping: 1,
            los: 0,
        })
    }

    /// The seats of the command line: `teams` and `colors` a value per seat in slot order, `ai` the slots of computer players. An
    /// empty one leaves the defaults.
    pub fn set_seats(&mut self, teams: &[u8], colors: &[u8], ai: &[u8]) -> Result<(), String> {
        let n = self.sides.len();
        if !teams.is_empty() {
            if teams.len() != n {
                return Err(format!("--teams needs a value for each of the {n} seats, in slot order"));
            }
            if let Some(t) = teams.iter().find(|t| **t > 4) {
                return Err(format!("--teams takes 0 (no team) to 4, not {t}"));
            }
            self.teams = teams.to_vec();
        }
        if !colors.is_empty() {
            if colors.len() != n {
                return Err(format!("--colors needs a value for each of the {n} seats, in slot order"));
            }
            if let Some(c) = colors.iter().find(|c| **c > 9) {
                return Err(format!("--colors takes 0 to 9, not {c}"));
            }
            if (1..n).any(|i| colors[..i].contains(&colors[i])) {
                return Err("--colors gives each seat a colour of its own".to_string());
            }
            self.colors = colors.to_vec();
        }
        for s in ai {
            let i = *s as usize;
            if i >= n {
                return Err(format!("--ai {s}: the match has {n} seats, 0 to {}", n - 1));
            }
            if i == 0 {
                return Err("--ai: slot 0 is the host's".to_string());
            }
            if self.ai[i] {
                return Err(format!("--ai names slot {s} twice"));
            }
            self.ai[i] = true;
        }
        if self.teams[0] != 0 && self.teams.iter().all(|t| *t == self.teams[0]) {
            return Err("--teams puts every seat on one team: the match would be over at once".to_string());
        }
        Ok(())
    }

    /// Refuses a host's `--slot` other than slot 0, the host's seat in a match of the flags.
    pub fn check_host_slot(&self, slot: u8) -> Result<(), String> {
        if slot == 0 || slot == join::ANY_SLOT {
            Ok(())
        } else if self.ai.get(slot as usize).copied().unwrap_or(false) {
            Err(format!("--slot {slot}: --ai gives that seat to the computer, and with --map the host is slot 0"))
        } else {
            Err(format!("--slot {slot}: with --map the host is slot 0"))
        }
    }

    /// The match's text for the players of the given lobby slots, in this order: the i-th of them is slot i of the match, with the
    /// side, the colour, the team and the controller (a person or the computer) of its lobby slot. A colour is written only where it
    /// is not the slot's default (the slot's number), and a team only where there is one, so that a match of the command line is as
    /// it was.
    pub fn text(&self, lobby_slots: &[u8]) -> String {
        let [g, c, v] = self.seeds;
        let pos = if self.fixed { "fixed" } else { "random" };
        let mut t = format!("ticks {}\ngame_type 2\nmap {}\ngame_seed {g}\ncrt_seed {c}\nview_seed {v}\nstart_positions {pos}\ncommander_death {}\n", self.ticks, self.map, self.commander_death);
        // the options the scenario has by default are not written, so that a match of the command line is as it was
        if self.mapping != 1 {
            t.push_str(&format!("mapping {}\n", self.mapping));
        }
        match self.los {
            1 => t.push_str("los_type 0\n"),
            2 => t.push_str("line_of_sight 0\n"),
            _ => {}
        }
        for (p, s) in lobby_slots.iter().enumerate() {
            let side = self.sides.get(*s as usize).map(|x| x.as_str()).unwrap_or(if p % 2 == 0 { "ARM" } else { "CORE" });
            let who = if self.ai.get(*s as usize).copied().unwrap_or(false) { "ai" } else { "human" };
            t.push_str(&format!("player{p}.controller {who}\nplayer{p}.side {side}\n"));
            if let Some(c) = self.colors.get(*s as usize).filter(|c| **c as usize != p && **c < 10) {
                t.push_str(&format!("player{p}.color {c}\n"));
            }
            if let Some(k) = self.teams.get(*s as usize).filter(|k| (1..=4).contains(*k)) {
                t.push_str(&format!("player{p}.team {k}\n"));
            }
        }
        t
    }

    /// The text with every slot of the lobby taken.
    pub fn full_text(&self) -> String {
        self.text(&(0..self.sides.len() as u8).collect::<Vec<u8>>())
    }
}

/// Three seeds from the system's random source, each below 2^31.
pub fn random_seeds() -> [u32; 3] {
    let b = random::<12>();
    [0, 1, 2].map(|i| u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap()) >> 1)
}

/// A match's text with a line `playerN.name NAME` for each player that has a name (a name is made safe first: at most 20 bytes, no
/// control character, no spaces at its ends; an empty one is left out, and the player keeps the default name).
pub fn with_names(text: &str, names: &[(u8, String)]) -> String {
    let mut t = text.to_string();
    if !t.is_empty() && !t.ends_with('\n') {
        t.push('\n');
    }
    for (slot, name) in names {
        let n = join::clean_name(name);
        let n = n.trim();
        if *slot < 10 && !n.is_empty() {
            t.push_str(&format!("player{slot}.name {n}\n"));
        }
    }
    t
}

/// The names of the maps in the game data as the mod set of `a` leaves it (the `.ota` files of `maps`), as the files spell them. With
/// `network`, only those with a multiplayer schema, as the engine's own list has them. A name too long for a match is left out. Empty when none can be read.
pub fn game_maps(a: &Args, network: bool) -> Result<Vec<String>, String> {
    let mut f = files::vfs::GameFiles::new(&a.game);
    engine_core::play::session::live::mount_all(&mut f);
    #[cfg(feature = "mods")]
    let hides = match engine_core::mods::session::start(&a.mods, None, None)?.set {
        Some(set) => {
            let hidden = set.hidden();
            let any = !hidden.is_empty();
            f.set_mod_files(set.data_files());
            f.set_hidden(hidden);
            any
        }
        None => false,
    };
    let plays = |n: &[u8]| matches!(f.load(&[&b"maps\\"[..], n].concat()), files::vfs::LoadOutcome::Data(d) if files::ota::Ota::parse(&d).is_ok_and(|o| o.has_network_schema()));
    let mut v: Vec<String> = f
        .list(b"maps\\*.ota", false)
        .into_iter()
        .filter(|n| !network || plays(n))
        .filter_map(|n| {
            let n = String::from_utf8_lossy(&n).into_owned();
            let cut = n.len().checked_sub(4).filter(|i| n.is_char_boundary(*i) && n[*i..].eq_ignore_ascii_case(".ota"))?;
            Some(n[..cut].to_string())
        })
        .filter(|n| n.len() <= join::MAX_MAP)
        .collect();
    #[cfg(feature = "mods")]
    if hides && v.is_empty() {
        return Err("netplay: the mod set leaves no maps".to_string());
    }
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    Ok(v)
}

/// The commit this program was built from, as `build.rs` found it: 40 hex digits, with `-dirty` when the tree had changes then, or
/// `unknown` when there was no git.
pub const BUILD_COMMIT: &str = env!("BTM_BUILD_COMMIT");

/// The commit in a short form, for a person to compare by eye: 12 hex digits and `-dirty`, or `unknown`.
pub fn build_commit_short() -> String {
    match BUILD_COMMIT.split_once('-') {
        Some((c, rest)) => format!("{}-{rest}", &c[..c.len().min(12)]),
        None if BUILD_COMMIT == "unknown" => BUILD_COMMIT.to_string(),
        None => BUILD_COMMIT[..BUILD_COMMIT.len().min(12)].to_string(),
    }
}

/// The version, from the release tag, as `build.rs` found it: `1.2.3` built at that tag, `1.2.3-dev` built after it.
pub const VERSION: &str = env!("BTM_VERSION");

/// What `--version` prints (section 5.1): one line, the program, its version and the commit in 7 hex digits (`+dirty` when the
/// tree had changes, `unknown` when there was no git).
pub fn version_text(program: &str) -> String {
    version_line(program, VERSION, BUILD_COMMIT)
}

fn version_line(program: &str, version: &str, commit: &str) -> String {
    let short = match commit.split_once('-') {
        Some((c, _)) => format!("{}+dirty", &c[..c.len().min(7)]),
        None if commit == "unknown" => commit.to_string(),
        None => commit[..commit.len().min(7)].to_string(),
    };
    format!("{program} {version} ({short})\n")
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect()
}

/// A session's secret as `--secret` gives it: 10 hex digits.
pub fn secret_of(s: &str) -> Result<Vec<u8>, String> {
    unhex(s.trim()).filter(|v| v.len() == invite::SECRET).ok_or_else(|| "--secret is 10 hex digits".to_string())
}

/// The secret of `--secret -`: the first line of `r`, and nothing after it.
pub fn read_secret(r: &mut dyn std::io::BufRead) -> Result<Vec<u8>, String> {
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| format!("--secret -: cannot read stdin: {e}"))?;
    // the line itself is never shown: it is the secret
    secret_of(&line).map_err(|_| "--secret -: the first line of stdin is not 10 hex digits".to_string())
}

/// The numbers of `--teams`, `--colors` or `--ai`, separated by commas.
pub fn seat_numbers(flag: &str, s: &str) -> Result<Vec<u8>, String> {
    s.split(',').map(|v| v.trim().parse::<u8>().map_err(|_| format!("{flag} takes numbers separated by commas, not {s:?}"))).collect()
}

impl Args {
    pub fn new() -> Args {
        Args {
            game: String::new(),
            out: String::new(),
            scenario: None,
            scenario_text: None,
            slot: join::ANY_SLOT,
            secret: None,
            secret_stdin: false,
            host: false,
            players: 2,
            port: 0,
            lan: false,
            advertise: None,
            stun: Vec::new(),
            no_stun: false,
            join: None,
            replay: None,
            tick_ms: 33,
            delay: 2,
            hash_every: 30,
            drop_ms: None,
            name: String::new(),
            poke: None,
            to_end: false,
            reply_after_ms: 5000,
            deaf: false,
            ai_mod: None,
            generate: None,
            auto_start: true,
            panel: None,
            typed: None,
            cancel: None,
            no_portmap: false,
            #[cfg(feature = "mods")]
            mods: Default::default(),
        }
    }
}

impl Default for Args {
    fn default() -> Self {
        Args::new()
    }
}

pub fn parse_args(v: &[String]) -> Result<Args, String> {
    let mut a = Args::new();
    let (mut map, mut sides, mut commander_death, mut ticks): (Option<String>, Vec<String>, u32, Option<u32>) = (None, Vec::new(), 1, None);
    let (mut teams, mut colors, mut ai): (Vec<u8>, Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new(), Vec::new());
    let mut it = v.iter().peekable();
    while let Some(opt) = it.next() {
        // `--join` may stand with no value
        if opt == "--join" {
            a.join = Some(match it.peek() {
                Some(n) if !n.starts_with("--") && !n.ends_with(".txt") => it.next().cloned().unwrap_or_default(),
                _ => String::new(),
            });
            continue;
        }
        #[cfg(feature = "mods")]
        if engine_core::mods::input::LaunchArgs::FLAGS.contains(&opt.as_str()) {
            a.mods.take(opt, it.next().map(String::as_str))?;
            continue;
        }
        let mut val = || -> Result<String, String> { it.next().cloned().ok_or_else(|| format!("{opt} needs a value")) };
        let num = |s: String| s.parse::<u64>().map_err(|_| format!("{s} is not a number"));
        match opt.as_str() {
            "--game" => a.game = val()?,
            "--out" => a.out = val()?,
            "--slot" => a.slot = num(val()?)?.min(200) as u8,
            "--secret" => match val()?.as_str() {
                "-" => a.secret_stdin = true,
                s => a.secret = Some(secret_of(s)?),
            },
            "--host" => a.host = true,
            "--players" => a.players = num(val()?)? as usize,
            "--port" => a.port = num(val()?)?.min(65535) as u16,
            "--lan" => a.lan = true,
            "--advertise" => a.advertise = Some(val()?.parse::<Ipv4Addr>().map_err(|_| "--advertise takes an IPv4 address".to_string())?),
            "--stun" => a.stun.push(val()?),
            "--no-stun" => a.no_stun = true,
            "--no-portmap" => a.no_portmap = true,
            "--replay" => a.replay = Some(val()?),
            "--tick-ms" => a.tick_ms = num(val()?)?.max(1),
            "--delay" => a.delay = num(val()?)?.min(60) as u32,
            "--hash-every" => a.hash_every = num(val()?)?.clamp(1, 100_000) as u32,
            "--drop-ms" => a.drop_ms = Some(num(val()?)?),
            "--name" => a.name = val()?,
            "--poke" => a.poke = Some(num(val()?)? as u32),
            "--to-end" => a.to_end = true,
            "--reply-after-ms" => a.reply_after_ms = num(val()?)?,
            "--deaf" => a.deaf = true,
            "--ai-mod" => a.ai_mod = Some(val()?),
            "--map" => map = Some(val()?),
            "--sides" => sides = val()?.split(',').map(|s| s.trim().to_uppercase()).collect(),
            "--teams" => teams = seat_numbers(opt, &val()?)?,
            "--colors" => colors = seat_numbers(opt, &val()?)?,
            "--ai" => ai = seat_numbers(opt, &val()?)?,
            "--commander-death" => commander_death = num(val()?)?.min(100) as u32,
            "--ticks" => ticks = Some(num(val()?)?.clamp(1, u32::MAX as u64) as u32),
            "--lobby" => a.auto_start = false,
            "--auto-start" => a.auto_start = true,
            s if s.starts_with("--") => return Err(format!("unknown option {s}\n{USAGE}")),
            s => a.scenario = Some(s.to_string()),
        }
    }
    if a.game.is_empty() || a.out.is_empty() {
        return Err(USAGE.to_string());
    }
    if a.replay.is_some() {
        return Ok(a);
    }
    if let Some(m) = &map {
        if !a.host || a.scenario.is_some() {
            return Err("--map is for a host, in the place of a scenario file".to_string());
        }
        let mut g = Generated::new(m, a.players, &sides, commander_death, ticks)?;
        g.set_seats(&teams, &colors, &ai)?;
        g.check_host_slot(a.slot)?;
        a.generate = Some(g);
    } else if !(teams.is_empty() && colors.is_empty() && ai.is_empty()) {
        return Err("--teams, --colors and --ai are for a host with --map".to_string());
    }
    if a.host == a.join.is_some() || (a.host && a.scenario.is_none() && a.generate.is_none()) {
        return Err(USAGE.to_string());
    }
    if a.slot != join::ANY_SLOT && a.slot >= 10 {
        return Err("--slot is 0 to 9".to_string());
    }
    if a.secret_stdin && !a.host {
        return Err("--secret - is for a host: a guest reads its invite code from stdin".to_string());
    }
    if a.host && !(2..=10).contains(&a.players) {
        return Err("--players is 2 to 10".to_string());
    }
    if a.host && a.lan && a.advertise.is_some() {
        return Err("--lan and --advertise are two answers to one question".to_string());
    }
    Ok(a)
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("the system's random source");
    b
}

/// What the scenario says of the slots: which are a person's.
fn human_slots(text: &str) -> Vec<u8> {
    (0..10u8).filter(|p| text.lines().any(|l| l.split_whitespace().collect::<Vec<_>>() == [format!("player{p}.controller").as_str(), "human"])).collect()
}

/// Waits up to `wait` for a datagram. The socket is asked again and again without blocking: a read timeout (`set_read_timeout`)
/// must not be used on Windows, where a datagram that comes just as the time is up is written about after `recv_from` has
/// returned, into the stack of whatever runs by then. The socket blocks again afterwards, so that a send waits for room.
pub(crate) fn recv_within(sock: &UdpSocket, buf: &mut [u8], wait: Duration) -> std::io::Result<(usize, SocketAddr)> {
    let start = Instant::now();
    let step = (wait / 20).clamp(Duration::from_millis(1), Duration::from_millis(5));
    sock.set_nonblocking(true)?;
    let got = loop {
        match sock.recv_from(buf) {
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                let left = wait.saturating_sub(start.elapsed());
                if left.is_zero() {
                    break Err(e);
                }
                std::thread::sleep(left.min(step));
            }
            r => break r,
        }
    };
    sock.set_nonblocking(false)?;
    got
}

/// This machine's address on its network: the address a socket would send from. Connecting a UDP socket sends nothing.
fn lan_address() -> Result<Ipv4Addr, String> {
    let s = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    // an address of the documentation range: it only chooses the route
    s.connect("192.0.2.1:9").map_err(|e| format!("this machine has no network route: {e}"))?;
    match s.local_addr().map_err(|e| e.to_string())? {
        SocketAddr::V4(a) if !a.ip().is_unspecified() => Ok(*a.ip()),
        _ => Err("this machine's address on its network is not an IPv4 address".to_string()),
    }
}

/// Asks each server what address the socket has from outside (section 5.3): the answers in the servers' order. The requests go out
/// at once and again after 0.5, 1.5 and 3.5 s; the wait ends 1 s after the first answer or after 7.5 s.
fn stun_probe(sock: &UdpSocket, servers: &[String]) -> Result<Vec<Option<SocketAddrV4>>, String> {
    stun_probe_at(sock, servers).map(|v| v.into_iter().map(|(_, a)| a).collect())
}

/// As `stun_probe`, with the address each server was asked at.
fn stun_probe_at(sock: &UdpSocket, servers: &[String]) -> Result<Vec<(SocketAddr, Option<SocketAddrV4>)>, String> {
    let mut targets: Vec<(SocketAddr, stun::Txid)> = Vec::new();
    for s in servers {
        let a = s.to_socket_addrs().ok().and_then(|mut it| it.find(|a| a.is_ipv4())).ok_or_else(|| format!("no address for the STUN server {s}"))?;
        targets.push((a, random::<12>()));
    }
    let mut got: Vec<Option<SocketAddrV4>> = vec![None; targets.len()];
    let start = Instant::now();
    let mut sends = [0u64, 500, 1500, 3500].into_iter().peekable();
    let mut first: Option<Instant> = None;
    let mut buf = [0u8; 2048];
    loop {
        let t = start.elapsed().as_millis() as u64;
        if sends.peek().is_some_and(|at| *at <= t) {
            sends.next();
            for (i, (addr, txid)) in targets.iter().enumerate() {
                if got[i].is_none() {
                    let _ = sock.send_to(&stun::request(txid), addr);
                }
            }
        }
        if t > 7500 || got.iter().all(|g| g.is_some()) || first.is_some_and(|f| f.elapsed() > Duration::from_secs(1)) {
            break;
        }
        if let Ok((n, from)) = recv_within(sock, &mut buf, Duration::from_millis(50)) {
            // only an answer of a server that was asked, to the request it was sent
            if let Some(i) = targets.iter().position(|(a, _)| *a == from) {
                if let Some(addr) = stun::response(&targets[i].1, &buf[..n]) {
                    got[i].get_or_insert(addr);
                    first.get_or_insert_with(Instant::now);
                }
            }
        }
    }
    Ok(targets.iter().map(|(a, _)| *a).zip(got).collect())
}

/// The digest of this program's build (section 7): the join's protocol, the commit it was built from with whether its tree had changes
/// (`BUILD_COMMIT`; the changes themselves are not in it), and the hash of each built-in module binary, in the modules' fixed order.
/// Two programs with the same digest run the same modules and come from the same commit.
pub fn build_digest() -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(&[join::PROTOCOL]);
    h.update(BUILD_COMMIT.as_bytes());
    h.update(&[0]);
    for (name, bytes) in engine_core::play::machine::builtin_modules() {
        h.update(name.as_bytes());
        h.update(&[0]);
        h.update(blake3::hash(bytes).as_bytes());
    }
    salted(h, "BTM_NET_TEST_BUILD_SALT")
}

/// The digest of the game data in `game`: the name, in lower case, and the size of each archive there, sorted. It is a courtesy that
/// gives a reason early; what proves two machines loaded the same match is the sync hash of tick 0. The archives' contents are not
/// hashed: that is gigabytes, and tick 0 tells.
pub fn data_digest(game: &str) -> [u8; 32] {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(game)
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_lowercase();
                    let ext = name.rsplit('.').next().unwrap_or("").to_string();
                    let size = e.metadata().ok().filter(|m| m.is_file())?.len();
                    ["hpi", "ufo", "ccx", "gp3", "gpf"].contains(&ext.as_str()).then_some((name, size))
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut h = blake3::Hasher::new();
    for (name, size) in &files {
        h.update(name.as_bytes());
        h.update(&[0]);
        h.update(&size.to_le_bytes());
    }
    salted(h, "BTM_NET_TEST_DATA_SALT")
}

/// The computer-player mod a match names (section 7): its text may hold `ai_mod <hex digest>` and `ai_mod_players <slots>`. The mod
/// runs inside the match, so every machine must load the same file for the same slots: a machine with no file of that digest must not
/// begin. This is the check. Loading the mod is the work of another branch; where it is called, the file checked here is the one to load.
pub fn check_ai_mod(text: &str, file: Option<&str>) -> Result<(), String> {
    let Some(want) = text.lines().find_map(|l| l.strip_prefix("ai_mod ").map(|v| v.trim().to_lowercase())) else { return Ok(()) };
    let short: String = want.chars().take(12).collect();
    let Some(path) = file else {
        return Err(format!("the match plays its computer players with a mod (digest {short}...) and this machine was given none: name the file with --ai-mod FILE"));
    };
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read the mod {path}: {e}"))?;
    let have = blake3::hash(&bytes).to_hex().to_string();
    if have != want {
        return Err(format!("the match plays its computer players with a mod of digest {short}..., and {path} is another ({}...)", &have[..12]));
    }
    Ok(())
}

/// Whether a join ended because the guest's mod set is not the host's (`specs/mods.md`, section 4.11): it exits with status 2.
pub fn is_mods_refusal(msg: &str) -> bool {
    cfg!(feature = "mods") && msg.starts_with("mods: ")
}

/// The digest a match names a file by, as hex.
pub fn file_digest(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Test knob: a digest made different by an environment variable, to see a mismatch refused.
fn salted(mut h: blake3::Hasher, var: &str) -> [u8; 32] {
    if let Ok(s) = std::env::var(var) {
        h.update(s.as_bytes());
    }
    *h.finalize().as_bytes()
}

/// `BTM_NET_ALLOW_MISMATCH=1`, for development: a host with it takes a guest whose game data differs.
fn allow_mismatch() -> bool {
    std::env::var_os("BTM_NET_ALLOW_MISMATCH").is_some()
}

/// The host's address from outside while its lobby is open (section 5.3): the servers are asked again every 5 seconds, which keeps
/// the router's mapping alive, and an answer that names another address makes a new code.
struct Keep {
    servers: Vec<SocketAddr>,
    pending: Vec<stun::Txid>,
    last: Instant,
    addr: SocketAddrV4,
    symmetric: bool,
    asked: u32,
    /// the address is the one the router forwards (`portmap.rs`): only a change of the IP address makes a new code
    mapped: bool,
}

/// A source (an address and a port) that sends this many hellos with a wrong secret within `GUESS_WINDOW` is not heard for
/// `GUESS_SHUT`: a stranger guessing the secret online is slow (a player who has the code never sends one). By the port too, so that
/// a guest with a stale code does not shut out the others behind the same router.
const GUESSES: u32 = 20;
const GUESS_WINDOW: Duration = Duration::from_secs(10);
const GUESS_SHUT: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Guesses {
    /// the address, the wrong hellos counted since, and when it may be heard again
    by: Vec<(SocketAddr, u32, Instant, Option<Instant>)>,
}

impl Guesses {
    /// Whether hellos from `ip` are not heard now.
    fn shut(&mut self, ip: SocketAddr) -> bool {
        self.by.iter().any(|(a, _, _, until)| *a == ip && until.is_some_and(|u| Instant::now() < u))
    }
    /// A wrong hello from `ip`; true when it is shut out by it.
    fn wrong(&mut self, ip: SocketAddr) -> bool {
        let now = Instant::now();
        self.by.retain(|(_, _, since, until)| now.duration_since(*since) < GUESS_WINDOW || until.is_some_and(|u| now < u));
        match self.by.iter_mut().find(|(a, ..)| *a == ip) {
            Some(e) => {
                e.1 += 1;
                if e.1 >= GUESSES && e.3.is_none() {
                    e.3 = Some(now + GUESS_SHUT);
                    return true;
                }
            }
            None => {
                if self.by.len() >= 1024 {
                    self.by.remove(0);
                }
                self.by.push((ip, 1, now, None));
            }
        }
        false
    }
}

fn hello_packet(secret: &[u8], ty: Type, body: &[u8]) -> Vec<u8> {
    packet::seal(&mac::hello_key(secret), ty, 0, 0, body).expect("it fits a datagram")
}

/// A guest that has joined: its nonce, the host's, its link, its slot (in the lobby, then in the fixed match) and its name.
struct Member {
    nonce: [u8; 16],
    host_nonce: [u8; 16],
    /// the host's X25519 public key for this link, so that the same hello again gets the same welcome
    host_key: [u8; 32],
    /// where its hello came from: a lobby packet is answered only there, since one without a packet number can be sent again by
    /// anybody, from any address they claim
    addr: SocketAddr,
    link: u64,
    slot: u8,
    name: String,
    /// the number of the last `Seat` taken from it: one that is not newer is old, or was sent again by somebody else
    req: u64,
}

/// What the match is made of until the host starts it.
enum Base {
    /// a scenario file's text, without a `local_player` line
    File(String),
    /// the host's flags (`--map`)
    Generated(Generated),
}

/// The lobby (section 5.7): open until the host starts the match, which fixes its text.
struct Room {
    /// changes whenever anything a guest is shown of the lobby changes
    rev: u32,
    base: Base,
    /// the hash of the text a guest given a scenario of its own must have been given: the file's text, before the names
    base_config: [u8; 32],
    auto_start: bool,
    host_name: String,
    /// the maps of the game data, for `map` (a match made of the flags only)
    maps: Vec<String>,
    /// the guests the host removed: each is told so whenever it asks
    kicked: Vec<([u8; 16], SocketAddr)>,
    /// once the match is fixed: the hash and the length of its text
    fixed: Option<([u8; 32], u16)>,
    /// once the match is fixed: the slots of the people in it, the host's among them
    people: Vec<u8>,
    /// the lines the host's mod arguments add to the match text, and those arguments, for its client mods' lines
    #[cfg(feature = "mods")]
    mods: (String, engine_core::mods::input::LaunchArgs),
}

impl Room {
    fn map(&self) -> String {
        match &self.base {
            Base::Generated(g) => g.map.clone(),
            Base::File(t) => t.lines().find_map(|l| l.trim().strip_prefix("map ").map(|m| m.trim().to_string())).unwrap_or_default(),
        }
    }

    /// Whether the seat of a lobby slot is a computer player's (only in a match of the flags, which the battle room makes).
    fn is_ai(&self, slot: u8) -> bool {
        matches!(&self.base, Base::Generated(g) if g.ai.get(slot as usize).copied().unwrap_or(false))
    }

    /// The lobby slots of the computer players.
    fn ai_slots(&self) -> Vec<u8> {
        match &self.base {
            Base::Generated(g) => (0..g.ai.len() as u8).filter(|s| g.ai[*s as usize]).collect(),
            Base::File(_) => Vec::new(),
        }
    }

    /// The seats that are taken, by a person or by the computer: the host's, the guests', the computer players'.
    fn filled(&self, host_slot: u8, joined: &[Member]) -> Vec<u8> {
        let mut v: Vec<u8> = std::iter::once(host_slot).chain(joined.iter().map(|j| j.slot)).chain(self.ai_slots()).collect();
        v.sort();
        v.dedup();
        v
    }

    /// A seat that is taken now keeps its colour when no other taken seat has it; otherwise it gets the lowest colour nobody has.
    fn own_colour(&mut self, filled: &[u8], slot: u8) {
        let Base::Generated(g) = &mut self.base else { return };
        let used: Vec<u8> = filled.iter().filter(|s| **s != slot).filter_map(|s| g.colors.get(*s as usize).copied()).collect();
        if let Some(c) = g.colors.get_mut(slot as usize) {
            if used.contains(c) {
                if let Some(free) = (0..10u8).find(|k| !used.contains(k)) {
                    *c = free;
                }
            }
        }
    }
}

/// A change to the seat of lobby slot `slot` of a match of the flags (the game's battle room sends these; a guest asks for its own
/// seat with a `Seat`): its side, its colour or its team (`join::SEAT_*`). The host is the authority: a value out of range is refused,
/// and so is a colour that another taken seat has. Ok: the words for the host's terminal; Err: why it is refused.
fn set_seat(room: &mut Room, filled: &[u8], slot: u8, what: u8, v: u8) -> Result<String, String> {
    if room.fixed.is_some() {
        return Err("the match has started: it is fixed".to_string());
    }
    let Base::Generated(g) = &mut room.base else { return Err("this match is a scenario file's: its seats are the file's".to_string()) };
    let s = slot as usize;
    if s >= g.sides.len() || !filled.contains(&slot) {
        return Err(format!("slot {slot} is not a seat that is taken"));
    }
    let now = match what {
        join::SEAT_SIDE => (g.sides[s] == "CORE") as u8,
        join::SEAT_COLOR => g.colors[s],
        _ => g.teams[s],
    };
    if now == v {
        // the same again (a guest sends each change a few times): nothing to say
        return Ok(String::new());
    }
    let said = match what {
        join::SEAT_SIDE if v <= 1 => {
            g.sides[s] = if v == 1 { "CORE" } else { "ARM" }.to_string();
            format!("slot {slot} plays {}", g.sides[s])
        }
        join::SEAT_COLOR if v < 10 => {
            if let Some(o) = filled.iter().find(|o| **o != slot && g.colors.get(**o as usize) == Some(&v)) {
                return Err(format!("colour {v} is slot {o}'s"));
            }
            g.colors[s] = v;
            format!("slot {slot} has colour {v}")
        }
        join::SEAT_TEAM if v <= 4 => {
            g.teams[s] = v;
            if v == 0 {
                format!("slot {slot} is on no team")
            } else {
                format!("slot {slot} is on team {v}")
            }
        }
        _ => return Err(format!("no such value for slot {slot}")),
    };
    room.rev += 1;
    Ok(said)
}

/// Why the host may not start a match of the flags with these seats, in the words of the room's messages; None when it may.
fn start_refused(room: &Room, filled: &[u8]) -> Option<String> {
    if filled.len() < 2 {
        return Some("Nobody to play against yet: wait for a player to join, or click an open seat for a computer player.".to_string());
    }
    if let Base::Generated(g) = &room.base {
        let teams: Vec<u8> = filled.iter().map(|s| g.teams.get(*s as usize).copied().unwrap_or(0)).collect();
        if teams[0] != 0 && teams.iter().all(|t| *t == teams[0]) {
            return Some("Everybody is on one team, so the match would be over at once. Put a player on another team, or on none.".to_string());
        }
    }
    None
}

/// What a guest of the lobby is shown: the slots of people (before the start those of the lobby, after it those of the match), the
/// map and the state. `slot` None: the guest was removed. A computer player's seat is not taken by a person: the extra bytes say
/// whose it is.
fn lobby_message(room: &Room, joined: &[Member], humans: &[u8], host_slot: u8, slot: Option<u8>) -> Lobby {
    let pool: &[u8] = if room.fixed.is_some() && !matches!(room.base, Base::Generated(_)) { &room.people } else { humans };
    let seats = pool
        .iter()
        .map(|s| {
            if *s == host_slot {
                Seat { slot: *s, taken: true, name: if room.host_name.is_empty() { "(the host)".to_string() } else { room.host_name.clone() } }
            } else {
                match joined.iter().find(|j| j.slot == *s) {
                    Some(j) => Seat { slot: *s, taken: true, name: j.name.clone() },
                    None => Seat { slot: *s, taken: false, name: String::new() },
                }
            }
        })
        .collect();
    let state = match (slot, room.fixed) {
        (None, _) => LobbyState::Kicked,
        (Some(s), Some((config, text_len))) => LobbyState::Started { config, text_len, slot: s },
        (Some(_), None) => LobbyState::Waiting,
    };
    Lobby { rev: room.rev, seats, map: room.map(), state, extra: room_extra(room) }
}

/// What a guest's menus show of a match of the flags beside the seats and the map (menu.rs): commander death, fixed start positions,
/// the mapping, the line of sight as the room's button has it, the number of seats, then for each lobby slot its side (0 ARM, 1
/// CORE), its colour (0 to 9), its team (0 none, 1 to 4) and whether it is a computer player's (0, 1). Empty for a scenario file's
/// match.
fn room_extra(room: &Room) -> Vec<u8> {
    match &room.base {
        Base::Generated(g) => {
            let n = g.sides.len().min(10);
            let mut v = vec![g.commander_death.min(255) as u8, g.fixed as u8, g.mapping.min(255) as u8, g.los, n as u8];
            for s in 0..n {
                v.extend([(g.sides[s] == "CORE") as u8, g.colors.get(s).copied().unwrap_or(s as u8), g.teams.get(s).copied().unwrap_or(0), g.ai.get(s).copied().unwrap_or(false) as u8]);
            }
            v
        }
        Base::File(_) => Vec::new(),
    }
}

/// The side, the colour, the team and whether it is a computer player's, of the seat of lobby slot `slot`, as the lobby's extra bytes
/// say (`room_extra`); the defaults when they say nothing of it.
pub(crate) fn seat_extra(extra: &[u8], slot: u8) -> (u8, u8, u8, bool) {
    let n = extra.get(4).copied().unwrap_or(0);
    let b = 5 + 4 * slot as usize;
    match extra.get(b..b + 4) {
        Some(v) if slot < n => (v[0].min(1), v[1].min(9), v[2].min(4), v[3] == 1),
        _ => (slot % 2, slot, 0, false),
    }
}

/// The lines that show a lobby on a terminal. `me` is this machine's slot.
fn roster_lines(l: &Lobby, me: u8, host: bool) -> Vec<String> {
    let taken = l.seats.iter().filter(|s| s.taken).count();
    let mut v = vec![format!("netplay: the lobby: map {}, {} of {} slots taken", if l.map.is_empty() { "(none)" } else { &l.map }, taken, l.seats.len())];
    for s in &l.seats {
        let who = if !s.taken {
            "free".to_string()
        } else if s.name.is_empty() {
            "(no name)".to_string()
        } else {
            s.name.clone()
        };
        let mark = if s.slot == me { if host { " (the host, this machine)" } else { " (this machine)" } } else { "" };
        // a match of the battle room: the seat's side, colour and team, and whether a computer player has it
        let (side, color, team, ai) = seat_extra(&l.extra, s.slot);
        let who = if ai && !s.taken { "a computer player".to_string() } else { who };
        let more = if l.extra.len() > 5 && (s.taken || ai) {
            format!(", {}, colour {color}, {}", if side == 1 { "CORE" } else { "ARM" }, if team == 0 { "no team".to_string() } else { format!("team {team}") })
        } else {
            String::new()
        };
        v.push(format!("netplay:     slot {}: {who}{mark}{more}", s.slot));
    }
    v
}

enum Role {
    Host {
        host: Host<SocketAddr>,
        /// the guests awaited: before the start, how many make the lobby full; after it, how many the match was fixed with
        expected: usize,
        joined: Vec<Member>,
        /// the slots of people in the lobby
        humans: Vec<u8>,
        room: Room,
        /// the match's text, once it is fixed
        text: Vec<u8>,
        loaded: bool,
        started: Option<Instant>,
        /// when the next tick is due, and whether a player has paused the match
        due: Instant,
        paused: bool,
        closed: u32,
        max_ticks: u32,
        /// the bundles closed and not yet played by this machine
        ready: VecDeque<(u32, Vec<Command>)>,
        keep: Option<Keep>,
        /// lines typed on the host's terminal: the lobby's commands, or a guest's reply code
        typed: std::sync::mpsc::Receiver<String>,
        /// the addresses being punched: each with when it began and when the last packet went
        punching: Vec<(SocketAddr, Instant, Instant)>,
        deaf: bool,
    },
    Guest {
        guest: Guest<SocketAddr>,
    },
}

struct Inner {
    role: Role,
    /// the session's key material: what `mac::stretch` made of the code's secret
    secret: Vec<u8>,
    /// the code's secret itself (a reply code must hold it)
    raw_secret: Vec<u8>,
    /// the sources of hellos with a wrong secret
    guesses: Guesses,
    build: [u8; 32],
    data: [u8; 32],
    slot: u8,
    /// a guest's nonce of its hello: the host's word that it was removed names it
    nonce: [u8; 16],
    tick_ms: u64,
    /// the game's speed, 10 the normal one
    speed: u32,
    delay: u32,
    hash_every: u32,
    epoch: Instant,
    desync: Option<u32>,
    failed: Option<String>,
    /// a guest's link to the host failed (`failed` says how), as opposed to the host ending the match or removing it
    lost: bool,
    notes: Vec<String>,
    done: bool,
    /// the match's thread is done: the other end is told before the socket closes
    leaving: bool,
    /// the last tick this machine's match played, fixed when it starts to leave
    end_tick: u32,
    byes: u32,
    /// the host left its lobby (the game's menus): since when its guests are told so
    closing: Option<Instant>,
    /// what the guest last said of the host: paused, and silent
    said_paused: bool,
    said_waiting: bool,
    /// the host's match once it is fixed: its text and the host's slot in it, for `connect` to take
    fixed: Option<(String, u8)>,
    /// the game's menus, when they are the way in (menu.rs): what the lobby shows them
    panel: Option<Arc<Mutex<menu::Panel>>>,
    /// the port the router forwards to the host, given back when the session ends
    _portmap: Option<portmap::Mapping>,
}

/// Why a guest the host removed is dropped, as the session says it.
const KICKED: &str = "the host removed it";

fn decode(bundle: &btm_net::msg::Bundle) -> Vec<Command> {
    // what is not a command is skipped, by every peer alike
    bundle.0.iter().filter_map(|(slot, b)| Cmd::decode(b).filter(|(_, n)| *n == b.len()).map(|(cmd, _)| Command { slot: *slot, cmd })).collect()
}

impl Inner {
    fn now(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    fn receive(&mut self, from: SocketAddr, d: &[u8], sock: &UdpSocket) {
        let now = self.now();
        match &mut self.role {
            Role::Host { host, expected, joined, humans, room, text, started, deaf, keep, .. } => {
                // an answer of a STUN server that was asked, to the request it was sent
                if let Some(k) = keep.as_mut() {
                    if let Some(i) = k.servers.iter().position(|a| *a == from) {
                        if let Some(seen) = k.pending.get(i).and_then(|t| stun::response(t, d)) {
                            let changed = if k.mapped { seen.ip() != k.addr.ip() } else { seen != k.addr };
                            if i == 0 && changed && started.is_none() {
                                k.addr = if k.mapped { SocketAddrV4::new(*seen.ip(), k.addr.port()) } else { seen };
                                if let Ok(sec) = <[u8; invite::SECRET]>::try_from(&self.raw_secret[..]) {
                                    let code = Invite { addr: *k.addr.ip(), port: k.addr.port(), secret: sec, symmetric: k.symmetric, mapped: k.mapped }.encode();
                                    self.notes.push(format!("netplay: this machine's address from outside changed to {seen}. The new invite code:"));
                                    self.notes.push(format!("    {code}"));
                                }
                            }
                        }
                        return;
                    }
                }
                match packet::peek(d) {
                    Ok((Type::Hello, _)) if *deaf => {}
                    Ok((Type::Hello, _)) if self.guesses.shut(from) => {}
                    Ok((Type::Hello, _)) => {
                        let answer = match Hello::open(&self.secret, d) {
                            // no answer to what is not tagged with the secret; a source that keeps guessing is not heard for a while
                            Err(None) => {
                                if self.guesses.wrong(from) {
                                    self.notes.push(format!("netplay: {from} sent {GUESSES} hellos with a wrong secret within {} s: not heard for {} s", GUESS_WINDOW.as_secs(), GUESS_SHUT.as_secs()));
                                }
                                return;
                            }
                            Err(Some((nonce, why))) => (nonce, Welcome::Refused(why)),
                            Ok(h) => {
                                // the welcome names no text: the text is fixed when the match starts, and the lobby names it then
                                let welcome = |hn: [u8; 16], hk: [u8; 32], link: u64, slot: u8| Welcome::Joined { nonce: hn, key: hk, link, slot, config: [0u8; 32], text_len: 0, first_tick: 1, delay: self.delay, hash_every: self.hash_every };
                                // before the start, a slot of the lobby; after it, a slot of somebody who was in the match and is gone
                                let pool: Vec<u8> = if room.fixed.is_some() { room.people.clone() } else { humans.clone() };
                                // a seat the host gave a computer player is not a guest's to take
                                let ai = if room.fixed.is_some() { Vec::new() } else { room.ai_slots() };
                                let free = |s: u8, joined: &Vec<Member>| s != self.slot && pool.contains(&s) && !ai.contains(&s) && !joined.iter().any(|j| j.slot == s);
                                let known = joined.iter().find(|j| j.nonce == h.nonce).map(|j| (j.host_nonce, j.host_key, j.link, j.slot));
                                let w = if let Some((hn, hk, link, slot)) = known {
                                    // the same hello again: the same welcome
                                    welcome(hn, hk, link, slot)
                                } else if room.kicked.iter().any(|(n, _)| *n == h.nonce) {
                                    Welcome::Refused(Refusal::Closed)
                                } else if h.config != room.base_config && h.config != [0u8; 32] {
                                    Welcome::Refused(Refusal::Config)
                                } else if h.data != self.data && !allow_mismatch() {
                                    Welcome::Refused(Refusal::Data)
                                } else if started.is_some() || (room.fixed.is_none() && joined.len() >= *expected) {
                                    Welcome::Refused(Refusal::Closed)
                                } else {
                                    // the slot asked for, or the lowest free one
                                    let slot = if h.slot == join::ANY_SLOT { pool.iter().copied().find(|s| free(*s, joined)) } else { Some(h.slot).filter(|s| free(*s, joined)) };
                                    match slot {
                                        None => Welcome::Refused(if room.fixed.is_some() || h.slot == join::ANY_SLOT { Refusal::Closed } else { Refusal::Slot }),
                                        Some(slot) => {
                                            let (hn, link, hs) = (random::<16>(), u64::from_le_bytes(random::<8>()), random::<{ mac::DH }>());
                                            let hk = mac::dh_public(&hs);
                                            // a guest key of small order would give a link key that anyone who saw the join could make
                                            let Some(shared) = mac::dh_shared(&hs, &h.key) else { return };
                                            let (to_host, to_guest) = join::link_keys(&self.secret, &h.nonce, &hn, &shared);
                                            host.add_link(slot, link, from, to_host, to_guest, now);
                                            joined.push(Member { nonce: h.nonce, host_nonce: hn, host_key: hk, addr: from, link, slot, name: h.name.clone(), req: 0 });
                                            if room.fixed.is_none() {
                                                let filled = room.filled(self.slot, joined);
                                                room.own_colour(&filled, slot);
                                            }
                                            room.rev += 1;
                                            self.notes.push(format!("netplay: slot {slot} joined as {:?}", h.name));
                                            // a warning, not a refusal: players test their own builds together, and the sync hash of tick 0
                                            // and the desync check still stop a match that does not compute the same
                                            if h.build != self.build {
                                                self.notes.push(format!("netplay: warning: slot {slot} ({:?}) runs another build of the program; the match may go out of step", h.name));
                                                menu::say(&self.panel, &format!("Warning: {} runs another build of the program. The match may go out of step.", join::clean_name(&h.name)));
                                            }
                                            if room.fixed.is_some() {
                                                self.notes.push(format!("netplay: slot {slot} takes the place of a player who left; the match keeps the name it was fixed with"));
                                            }
                                            welcome(hn, hk, link, slot)
                                        }
                                    }
                                };
                                (h.nonce, w)
                            }
                        };
                        let _ = sock.send_to(&answer.1.seal(&self.secret, &answer.0), from);
                    }
                    // a guest that joined says it is still in the lobby (its nonce alone), or asks for a part of the match's text (its
                    // nonce, then the part)
                    Ok((Type::Ready, _)) => {
                        let Ok(p) = packet::open(&mac::hello_key(&self.secret), d) else { return };
                        if p.body.len() != 16 && p.body.len() != 17 {
                            return;
                        }
                        let nonce: [u8; 16] = p.body[..16].try_into().unwrap();
                        if room.kicked.iter().any(|(n, at)| *n == nonce && *at == from) {
                            let l = lobby_message(room, joined, humans, self.slot, None);
                            let _ = sock.send_to(&l.seal(&self.secret, &nonce), from);
                            return;
                        }
                        let Some(m) = joined.iter().find(|j| j.nonce == nonce) else { return };
                        // answered only where the guest is: its hello's address, or where its link's packets come from now
                        if from != m.addr && host.addr_of_link(m.link) != Some(from) {
                            return;
                        }
                        host.heard(m.link, now);
                        if p.body.len() == 16 {
                            let l = lobby_message(room, joined, humans, self.slot, Some(m.slot));
                            let _ = sock.send_to(&l.seal(&self.secret, &nonce), from);
                        } else if room.fixed.is_some() {
                            if let Some(part) = join::chunk(text, p.body[16]) {
                                let mut body = p.body[..16].to_vec();
                                body.extend_from_slice(&part);
                                let _ = sock.send_to(&hello_packet(&self.secret, Type::Start, &body), from);
                            }
                        }
                    }
                    // a guest changes its own seat (its side, colour or team): tagged with the key of its link, and newer than the last
                    // it sent, so that a captured one sent again does nothing. The host is the authority: what it refuses stays as it was
                    Ok((Type::Seat, id)) => {
                        let Some((key_in, _, _)) = host.link_of(id) else { return };
                        let Ok(p) = packet::open(&key_in, d) else { return };
                        let Some(m) = joined.iter_mut().find(|j| j.link == id) else { return };
                        if p.number < m.req {
                            return;
                        }
                        m.req = p.number + 1;
                        let slot = m.slot;
                        host.heard(id, now);
                        let Some((what, v)) = join::read_seat_request(p.body) else { return };
                        let filled = room.filled(self.slot, joined);
                        match set_seat(room, &filled, slot, what, v) {
                            Ok(said) if said.is_empty() => {}
                            Ok(said) => self.notes.push(format!("netplay: {said}, as its player asked")),
                            Err(why) => self.notes.push(format!("netplay: slot {slot} asked for a change of its seat, refused: {why}")),
                        }
                    }
                    _ => host.receive(&from, d, now),
                }
            }
            Role::Guest { guest } => {
                // the host's word that it removed this guest, which may come at any time
                if let Ok((Type::Lobby, _)) = packet::peek(d) {
                    if Lobby::open(&self.secret, &self.nonce, d).is_some_and(|l| l.state == LobbyState::Kicked) {
                        self.failed.get_or_insert("the host removed this player from the match".to_string());
                    }
                    return;
                }
                guest.receive(&from, d, now)
            }
        }
    }

    /// Takes the guests who have just left off the list of who joined. The event of a drop does so too, but only after the host's
    /// commands: a match must not be fixed for someone who is gone.
    fn forget_gone(&mut self) {
        if let Role::Host { host, joined, .. } = &mut self.role {
            joined.retain(|j| host.is_here(j.slot));
        }
    }

    /// The host fixes the match (the `start` of its lobby): its text, with the people present and their names, which every guest then
    /// fetches. A match made of the flags is made again for the people present, in the order of their slots, so that no slot of
    /// somebody absent is left in it; a guest's slot may change then.
    fn fix_match(&mut self) {
        let host_slot = self.slot;
        let Role::Host { host, expected, joined, humans, room, text, max_ticks, .. } = &mut self.role else { return };
        if room.fixed.is_some() {
            return;
        }
        joined.sort_by_key(|j| j.slot);
        // the players present: the people, and the computer players the host put in the room (a match of the flags only), in the
        // order of their lobby slots; the match's text names each, so that every machine numbers them alike
        let present: Vec<u8> = room.filled(host_slot, joined);
        // each slot of the lobby and its slot in the match
        let (base, moves): (String, Vec<(u8, u8)>) = match &room.base {
            Base::Generated(g) => (g.text(&present), present.iter().enumerate().map(|(i, s)| (*s, i as u8)).collect()),
            Base::File(t) => (t.clone(), present.iter().map(|s| (*s, *s)).collect()),
        };
        let to = |s: u8| moves.iter().find(|(from, _)| *from == s).map(|(_, n)| *n).unwrap_or(s);
        for m in joined.iter_mut() {
            let n = to(m.slot);
            if n != m.slot {
                host.set_slot(m.link, n);
                m.slot = n;
            }
        }
        let me = to(host_slot);
        let mut names: Vec<(u8, String)> = std::iter::once((me, room.host_name.clone())).chain(joined.iter().map(|m| (m.slot, m.name.clone()))).collect();
        names.sort();
        let mut fin = with_names(&base, &names);
        if fin.len() > join::MAX_MATCH_TEXT {
            self.notes.push("netplay: the scenario leaves no room for the players' names: they keep the default name".to_string());
            fin = base.clone();
        }
        #[cfg(feature = "mods")]
        {
            fin.push_str(&room.mods.0);
            fin.push_str(&engine_core::mods::session::client_mod_lines(&room.mods.1, me));
        }
        room.people = names.iter().map(|(s, _)| *s).collect();
        match &mut room.base {
            Base::Generated(g) => {
                // the room shows the match as it was fixed: its seats are the match's slots now, each with what its lobby slot had
                *humans = (0..present.len() as u8).collect();
                let n = g.sides.len();
                let pick = |i: usize| present.get(i).map(|s| *s as usize).filter(|s| *s < n);
                g.sides = (0..n).map(|i| pick(i).map(|s| g.sides[s].clone()).unwrap_or_else(|| if i % 2 == 0 { "ARM" } else { "CORE" }.to_string())).collect();
                g.colors = (0..n).map(|i| pick(i).map(|s| g.colors[s]).unwrap_or(i as u8)).collect();
                g.teams = (0..n).map(|i| pick(i).map(|s| g.teams[s]).unwrap_or(0)).collect();
                g.ai = (0..n).map(|i| pick(i).map(|s| g.ai[s]).unwrap_or(false)).collect();
            }
            Base::File(_) => {
                for s in humans.iter().filter(|s| !room.people.contains(s)) {
                    self.notes.push(format!("netplay: slot {s} of the scenario has nobody: it stays in the match as a player who does nothing"));
                }
            }
        }
        *expected = joined.len();
        *max_ticks = fin.lines().find_map(|l| l.strip_prefix("ticks ").and_then(|v| v.trim().parse::<u32>().ok())).unwrap_or(0);
        let config = *blake3::hash(fin.as_bytes()).as_bytes();
        room.fixed = Some((config, fin.len() as u16));
        room.rev += 1;
        *text = fin.clone().into_bytes();
        let who: Vec<String> = names.iter().map(|(s, n)| format!("slot {s} {:?}", n)).collect();
        self.notes.push(format!("netplay: the match is fixed: map {}, {}. It loads now.", room.map(), who.join(", ")));
        self.slot = me;
        self.fixed = Some((fin, me));
    }

    /// A line typed on the host's terminal (section 5.7): `start`, `map NAME`, `kick SLOT` or `kick NAME`, `players` (or nothing), or
    /// a guest's reply code (section 5.4, step 5).
    fn command(&mut self, line: &str, sock: &UdpSocket) {
        let host_slot = self.slot;
        let line = line.trim();
        let (word, rest) = match line.split_once(char::is_whitespace) {
            Some((w, r)) => (w.to_lowercase(), r.trim()),
            None => (line.to_lowercase(), ""),
        };
        if word == "start" {
            self.forget_gone();
        }
        let Role::Host { host, expected, joined, humans, room, started, punching, deaf, .. } = &mut self.role else { return };
        match word.as_str() {
            "" | "players" => {
                let l = lobby_message(room, joined, humans, host_slot, Some(host_slot));
                self.notes.extend(roster_lines(&l, host_slot, true));
                if room.fixed.is_none() {
                    self.notes.push("netplay: type start to begin, map NAME to change the map, kick SLOT to remove a player".to_string());
                }
            }
            "start" => {
                if room.fixed.is_some() {
                    self.notes.push("netplay: the match has started already".to_string());
                } else if let Some(why) = start_refused(room, &room.filled(host_slot, joined)) {
                    // the room's messages say why; the terminal too
                    self.notes.push(format!("netplay: not started: {why}"));
                    menu::say(&self.panel, &why);
                } else {
                    let ai = room.ai_slots().len();
                    self.notes.push(format!("netplay: starting with the {} who joined{}, when they have loaded", joined.len(), if ai > 0 { format!(" and {ai} computer players") } else { String::new() }));
                    self.fix_match();
                }
            }
            "map" => {
                let want = rest.trim_matches('"').trim();
                if room.fixed.is_some() {
                    self.notes.push("netplay: the match has started: its map is fixed".to_string());
                } else if let Base::File(_) = room.base {
                    self.notes.push("netplay: this match is a scenario file's, and its map cannot be changed here".to_string());
                } else if want.is_empty() {
                    self.notes.push(format!("netplay: the map is {}; map NAME changes it", room.map()));
                } else if let Some(m) = room.maps.iter().find(|m| m.eq_ignore_ascii_case(want)).cloned() {
                    if let Base::Generated(g) = &mut room.base {
                        g.map = m.clone();
                    }
                    room.rev += 1;
                    self.notes.push(format!("netplay: the map is now {m}"));
                } else if room.maps.is_empty() {
                    self.notes.push("netplay: the maps of the game data could not be read, so the map is not changed".to_string());
                } else {
                    self.notes.push(format!("netplay: the game data has no map named {want:?}; the map stays {}", room.map()));
                }
            }
            // the side of a lobby slot and the options of a match of the flags (the game's battle room sends these; the terminal may too)
            "side" | "color" | "team" | "computer" | "open" | "option" if room.fixed.is_some() => self.notes.push("netplay: the match has started: it is fixed".to_string()),
            "side" | "color" | "team" | "computer" | "open" | "option" if !matches!(room.base, Base::Generated(_)) => {
                self.notes.push("netplay: this match is a scenario file's: its seats and options are the file's".to_string())
            }
            // a seat's side, colour or team: `side SLOT ARM|CORE`, `color SLOT 0-9`, `team SLOT 0-4` (0: no team)
            "side" | "color" | "team" => {
                let mut w = rest.split_whitespace();
                let slot = w.next().and_then(|v| v.parse::<u8>().ok());
                let val = w.next().map(|v| v.to_uppercase()).unwrap_or_default();
                let (what, v) = match word.as_str() {
                    "side" => (join::SEAT_SIDE, match val.as_str() {
                        "ARM" => Some(0),
                        "CORE" => Some(1),
                        _ => None,
                    }),
                    "color" => (join::SEAT_COLOR, val.parse::<u8>().ok()),
                    _ => (join::SEAT_TEAM, val.parse::<u8>().ok()),
                };
                match (slot, v) {
                    (Some(s), Some(v)) => {
                        let mut filled = room.filled(host_slot, joined);
                        // the terminal may set the side of a seat nobody has yet, as it always could
                        if what == join::SEAT_SIDE && !filled.contains(&s) {
                            filled.push(s);
                        }
                        match set_seat(room, &filled, s, what, v) {
                            Ok(said) if said.is_empty() => {}
                            Ok(said) => self.notes.push(format!("netplay: {said}")),
                            Err(why) => self.notes.push(format!("netplay: refused: {why}")),
                        }
                    }
                    _ => self.notes.push("netplay: side SLOT ARM|CORE, color SLOT 0-9, team SLOT 0-4 (0 is no team)".to_string()),
                }
            }
            // a computer player in a seat nobody has (`computer SLOT`), and out of it again (`open SLOT`)
            "computer" | "open" => {
                let slot = rest.parse::<u8>().ok();
                let filled = room.filled(host_slot, joined);
                let is_ai = slot.is_some_and(|s| room.is_ai(s));
                let Base::Generated(g) = &mut room.base else { return };
                match slot {
                    Some(s) if word == "computer" && (s as usize) < g.ai.len() && !filled.contains(&s) => {
                        g.ai[s as usize] = true;
                        *expected = expected.saturating_sub(1);
                        let filled = room.filled(host_slot, joined);
                        room.own_colour(&filled, s);
                        room.rev += 1;
                        self.notes.push(format!("netplay: slot {s} is a computer player"));
                    }
                    Some(s) if word == "open" && is_ai => {
                        g.ai[s as usize] = false;
                        *expected += 1;
                        room.rev += 1;
                        self.notes.push(format!("netplay: slot {s} is open again"));
                    }
                    _ => self.notes.push("netplay: computer SLOT puts a computer player in an open seat; open SLOT takes it out".to_string()),
                }
            }
            "option" => {
                let mut w = rest.split_whitespace();
                let (key, val) = (w.next().unwrap_or("").to_lowercase(), w.next().unwrap_or("").to_lowercase());
                let Base::Generated(g) = &mut room.base else { return };
                let ok = match (key.as_str(), val.as_str()) {
                    ("commander_death", "0" | "1") => {
                        g.commander_death = (val == "1") as u32;
                        true
                    }
                    ("start_positions", "fixed" | "random") => {
                        g.fixed = val == "fixed";
                        true
                    }
                    ("mapping", "0" | "1") => {
                        g.mapping = (val == "1") as u32;
                        true
                    }
                    ("los", "0" | "1" | "2") => {
                        g.los = val.parse().unwrap_or(0);
                        true
                    }
                    _ => false,
                };
                if ok {
                    self.notes.push(format!("netplay: the option {key} is now {val}"));
                    room.rev += 1;
                } else {
                    self.notes.push("netplay: option commander_death 0|1, option start_positions fixed|random, option mapping 0|1, option los 0|1|2".to_string());
                }
            }
            "kick" => {
                let target = match rest.parse::<u8>() {
                    Ok(n) => joined.iter().find(|j| j.slot == n),
                    Err(_) => joined.iter().find(|j| !rest.is_empty() && j.name.eq_ignore_ascii_case(rest)),
                };
                match target {
                    None if rest.parse::<u8>() == Ok(host_slot) => self.notes.push("netplay: that is the host's own slot".to_string()),
                    None => self.notes.push(format!("netplay: no player who joined has the slot or the name {rest:?}")),
                    Some(m) => {
                        let (slot, nonce) = (m.slot, m.nonce);
                        room.kicked.push((nonce, m.addr));
                        if room.kicked.len() > 64 {
                            room.kicked.remove(0);
                        }
                        // told at once, and again whenever it asks
                        if let Some(to) = host.addr_of(slot) {
                            let l = lobby_message(room, joined, humans, host_slot, None);
                            for _ in 0..3 {
                                let _ = sock.send_to(&l.seal(&self.secret, &nonce), to);
                            }
                        }
                        host.kick(slot);
                    }
                }
            }
            _ if started.is_some() => {}
            _ => match Invite::decode(line) {
                Ok(inv) if inv.secret[..] == self.raw_secret[..] => {
                    let to = SocketAddr::V4(SocketAddrV4::new(inv.addr, inv.port));
                    self.notes.push(format!("netplay: punching towards {to} for 20 seconds"));
                    punching.push((to, Instant::now(), Instant::now() - Duration::from_secs(1)));
                    *deaf = false;
                    menu::say(&self.panel, "Reply code taken: reaching that player for 20 seconds.");
                }
                Ok(_) => {
                    self.notes.push("netplay: that reply code is of another session".to_string());
                    menu::say(&self.panel, "That reply code is of another game.");
                }
                Err(e) => {
                    self.notes.push(format!("netplay: not a reply code, nor start, map, kick or players: {}", e.text()));
                    menu::say(&self.panel, &format!("That is not a reply code: {}.", e.text()));
                }
            },
        }
    }

    /// The clock, the timeouts and what to send.
    fn pump(&mut self, sock: &UdpSocket) {
        let now = self.now();
        if self.done {
            return;
        }
        // the host left its lobby: a `Bye` of each guest's link every 30 ms for 150 ms, then the socket closes. A guest in the lobby
        // shows that the host closed the game; one that misses every `Bye` learns it when the host is silent too long
        if let (Some(since), Role::Host { host, .. }) = (self.closing, &mut self.role) {
            let ms = since.elapsed().as_millis() as u32;
            if ms >= 150 {
                self.done = true;
                return;
            }
            if self.byes <= ms / 30 {
                self.byes += 1;
                for (to, d) in host.bye(true) {
                    let _ = sock.send_to(&d, to);
                }
            }
            return;
        }
        // the host's terminal, and a lobby that is full when the host starts by itself
        let mut lines = Vec::new();
        if let Role::Host { typed, .. } = &mut self.role {
            while let Ok(line) = typed.try_recv() {
                lines.push(line);
            }
        }
        for line in lines {
            self.command(&line, sock);
        }
        let full = match &self.role {
            Role::Host { host, room, joined, expected, .. } => room.fixed.is_none() && room.auto_start && joined.iter().filter(|j| host.is_here(j.slot)).count() >= *expected,
            _ => false,
        };
        if full {
            self.forget_gone();
            self.fix_match();
        }
        match &mut self.role {
            Role::Host { host, expected, joined, room, loaded, started, due, paused, closed, max_ticks, ready, punching, keep, .. } => {
                if let Some(k) = keep.as_mut() {
                    if started.is_none() && k.last.elapsed() >= Duration::from_secs(5) {
                        k.last = Instant::now();
                        k.asked += 1;
                        k.pending = k.servers.iter().map(|_| random::<12>()).collect();
                        for (a, t) in k.servers.iter().zip(&k.pending) {
                            let _ = sock.send_to(&stun::request(t), a);
                        }
                    }
                }
                // a reply code typed on the terminal: packets sent to the guest's address from outside open this side's router for
                // the guest's hellos
                punching.retain(|(_, since, _)| since.elapsed() < Duration::from_secs(20));
                for (to, _, last) in punching.iter_mut() {
                    if last.elapsed() >= Duration::from_millis(250) {
                        *last = Instant::now();
                        let _ = sock.send_to(&hello_packet(&self.secret, Type::Punch, &[]), *to);
                    }
                }
                // the clock starts when the match is fixed, every player of it has joined and every machine has loaded it: a guest
                // says so with its sync hash of tick 0, which is compared with the host's before anyone plays. A
                // guest who has just left is among `joined` until its drop is taken, below
                let here = joined.iter().filter(|j| host.is_here(j.slot)).count();
                if started.is_none() && room.fixed.is_some() && *loaded && here >= *expected && host.all_loaded() {
                    *started = Some(Instant::now());
                    *due = Instant::now();
                    self.notes.push(format!("netplay: every player has joined and loaded; the match starts, a tick every {} ms, delay {}", self.tick_ms, self.delay));
                }
                if self.leaving {
                    // a guest that has every bundle is told at once; after a moment, every guest
                    self.byes += 1;
                    for (to, d) in host.leave(self.byes > 60, now, self.end_tick) {
                        let _ = sock.send_to(&d, to);
                    }
                }
                // any player may pause the match and any player may let it go on (section 4.9): each request turns the pause over
                if host.take_pause_requests() % 2 == 1 {
                    *paused = !*paused;
                    host.paused = *paused;
                    *due = Instant::now();
                    self.notes.push(format!("netplay: the match {}", if *paused { "is paused" } else { "goes on" }));
                }
                if started.is_some() && !*paused {
                    // the game's speed is in tenths of the normal pace: the clock follows it
                    let period = Duration::from_micros(self.tick_ms * 10_000 / self.speed.clamp(1, 20) as u64);
                    let mut n = 0;
                    // never more than five in one go, and not far ahead of what this machine has played
                    // a host that leaves closes no more ticks: its match ended at `end_tick`, which its guests play to
                    while !self.leaving && Instant::now() >= *due && *closed < *max_ticks && n < 5 && ready.len() < 300 && host.stalled().is_none() {
                        let (t, b) = host.close_tick();
                        let cmds = decode(&b);
                        for c in &cmds {
                            if let Cmd::Speed(v) = c.cmd {
                                self.speed = v as u32;
                            }
                        }
                        ready.push_back((t, cmds));
                        *closed = t;
                        *due += period;
                        n += 1;
                    }
                    // a clock that fell far behind (the host stalled for a guest) does not run to catch up
                    if Instant::now() > *due + period * 30 {
                        *due = Instant::now();
                    }
                }
                for e in host.take_events() {
                    match e {
                        Event::Desync { tick, hashes } => {
                            self.desync.get_or_insert(tick);
                            let h: Vec<String> = hashes.iter().map(|(s, v)| format!("slot {s} {v:016x}")).collect();
                            self.notes.push(format!("netplay: desync at tick {tick}: {}", h.join(", ")));
                        }
                        Event::Dropped { slot, tick: 0, why } => {
                            // the match had not begun: the slot is free for another to join
                            // (a guest still here may have been given that slot by now)
                            let name = joined.iter().find(|j| j.slot == slot && !host.is_here(slot)).map(|j| j.name.clone()).unwrap_or_default();
                            joined.retain(|j| j.slot != slot || host.is_here(slot));
                            room.rev += 1;
                            let more = if room.fixed.is_some() || room.auto_start { format!("; waiting for {} more", expected.saturating_sub(joined.len())) } else { String::new() };
                            if why == KICKED {
                                self.notes.push(format!("netplay: slot {slot} ({name:?}) is removed from the match by the host; the slot is free{more}"));
                            } else {
                                self.notes.push(format!("netplay: slot {slot} ({name:?}) is gone before the match began ({why}){more}"));
                            }
                        }
                        Event::Dropped { slot, tick, why } => {
                            self.notes.push(format!("netplay: slot {slot} is dropped ({why}); it leaves in the bundle of tick {tick} or the next with room"));
                            // the exit menu pauses the match, and nobody is left to let it go on
                            if host.pause_left(slot) && *paused {
                                *paused = false;
                                host.paused = false;
                                *due = Instant::now();
                                self.notes.push("netplay: the match goes on: the player who paused it is gone".to_string());
                            }
                        }
                    }
                }
                for (to, d) in host.poll(now) {
                    let _ = sock.send_to(&d, to);
                }
            }
            Role::Guest { guest } => {
                if self.leaving && self.byes < 3 {
                    self.byes += 1;
                    let out = if self.byes == 1 { guest.leave(now) } else { guest.bye() };
                    for (to, d) in out {
                        let _ = sock.send_to(&d, to);
                    }
                }
                // what the player would otherwise have to guess: why the match stands still
                if guest.host_paused != self.said_paused {
                    self.said_paused = guest.host_paused;
                    self.notes.push(format!("netplay: the match {}", if guest.host_paused { "is paused by a player" } else { "goes on" }));
                }
                let waiting = guest.tick > 0 && !guest.host_paused && guest.waiting() == 0 && now.saturating_sub(guest.last_bundle) > 300;
                if waiting != self.said_waiting && !self.leaving {
                    self.said_waiting = waiting;
                    self.notes.push(format!("netplay: {}", if waiting { "waiting for the host" } else { "the host is back" }));
                }
                if guest.lost(now) {
                    self.failed = Some(HOST_LOST.to_string());
                    self.lost = true;
                }
                if let Some(why) = guest.ended {
                    self.failed.get_or_insert(why.to_string());
                    self.lost |= why != btm_net::session::HOST_ENDED;
                }
                if let Some(Verdict::Desync { tick, hashes }) = &guest.verdict {
                    if self.desync.is_none() {
                        let h: Vec<String> = hashes.iter().map(|(s, v)| format!("slot {s} {v:016x}")).collect();
                        self.notes.push(format!("netplay: the host reports a desync at tick {tick}: {}", h.join(", ")));
                    }
                    self.desync.get_or_insert(*tick);
                }
                for (to, d) in guest.poll(now, false) {
                    let _ = sock.send_to(&d, to);
                }
            }
        }
        // the game's menus show the lobby as the host has it
        if let (Some(p), Role::Host { room, joined, humans, .. }) = (&self.panel, &self.role) {
            let mut pl = p.lock().unwrap();
            if pl.room_rev != room.rev {
                pl.room_rev = room.rev;
                let l = lobby_message(room, joined, humans, self.slot, Some(self.slot));
                pl.set_lobby(&l, self.slot, room.fixed.is_some());
            }
        }
        for n in self.notes.drain(..) {
            eprintln!("{n}");
        }
    }

    /// What the player is told of the session's state, in a few words (`Lockstep::notice`).
    fn notice(&self) -> Option<String> {
        match &self.role {
            Role::Host { host, expected, joined, room, started, paused, .. } => {
                if started.is_none() {
                    if room.fixed.is_none() || joined.len() < *expected {
                        let want = if room.fixed.is_none() { *expected } else { room.people.len().saturating_sub(1) };
                        Some(format!("waiting for players: {} of {} have joined", joined.len() + 1, want + 1))
                    } else {
                        Some("waiting for the others to load".to_string())
                    }
                } else if *paused {
                    Some("paused by a player".to_string())
                } else {
                    host.stalled().map(|s| format!("waiting for slot {s}"))
                }
            }
            Role::Guest { guest } => {
                if guest.host_paused {
                    Some("paused by a player".to_string())
                } else if guest.tick == 0 && guest.waiting() == 0 {
                    Some("waiting for the others to load".to_string())
                } else if self.said_waiting {
                    Some("waiting for the host".to_string())
                } else {
                    None
                }
            }
        }
    }
}

/// Why a guest's match ended when the host was silent too long.
const HOST_LOST: &str = "connection to host lost";

/// The hook the core's match runs under.
pub struct NetHook {
    inner: Arc<Mutex<Inner>>,
    record: Option<RecordWriter>,
    last: u32,
    /// a guest's commands that wait for room: the host is sent at most `MAX_PENDING_COMMANDS` it has not acknowledged, and a control
    /// group of a large army is a command for each unit
    backlog: VecDeque<Vec<u8>>,
    /// the most the backlog keeps: 0 without a mod that raises the unit limit, and a command with no room is then dropped
    max_backlog: usize,
}

/// `NetHook::max_backlog` with such a mod: some keys' worth for an army of 3,200.
const MAX_BACKLOG: usize = btm_net::session::MAX_WAITING_COMMANDS / 2;

/// Whether the match's mod set raises the unit limit above the game's.
fn large_armies() -> bool {
    #[cfg(feature = "mods")]
    return engine_core::mods::session::active().is_some_and(|s| s.options[engine_core::mods::resolve::OPTION_MAX_UNITS] > engine_core::play::view::tables::DEFAULT_LIMIT);
    #[cfg(not(feature = "mods"))]
    false
}

/// Gives the guest the commands that wait, oldest first, while it has room.
fn send_waiting<A: Clone + PartialEq>(guest: &mut Guest<A>, backlog: &mut VecDeque<Vec<u8>>) {
    while guest.has_room() {
        let Some(w) = backlog.pop_front() else { return };
        guest.submit(w);
    }
}

impl Lockstep for NetHook {
    fn submit(&mut self, cmd: Command) {
        let mut w = Vec::new();
        cmd.cmd.encode(&mut w);
        let mut g = self.inner.lock().unwrap();
        match &mut g.role {
            Role::Host { host, .. } => host.submit(w),
            Role::Guest { guest } if self.max_backlog == 0 => {
                if !guest.submit(w) {
                    eprintln!("netplay: an order is dropped: too many wait for the host");
                }
            }
            Role::Guest { guest } => {
                if cmd.cmd == Cmd::Leave {
                    // nothing a player asked matters once it leaves
                    self.backlog.clear();
                }
                if self.backlog.len() < self.max_backlog {
                    self.backlog.push_back(w);
                } else {
                    eprintln!("netplay: an order is dropped: too many wait for the host");
                }
                send_waiting(guest, &mut self.backlog);
            }
        }
    }

    fn room(&self) -> usize {
        match &self.inner.lock().unwrap().role {
            Role::Host { .. } => usize::MAX,
            Role::Guest { guest } => guest.room(),
        }
    }

    fn gate(&mut self, next_tick: u32) -> Gate {
        let mut g = self.inner.lock().unwrap();
        // what has arrived is played before an end is acted on: the host's goodbye comes after its last bundle
        let got = match &mut g.role {
            Role::Host { ready, .. } => match ready.front() {
                Some((t, _)) if *t == next_tick => ready.pop_front().map(|(_, c)| c),
                _ => None,
            },
            Role::Guest { guest } => {
                send_waiting(guest, &mut self.backlog);
                guest.take_bundle().filter(|(t, _)| *t == next_tick).map(|(_, b)| decode(&b))
            }
        };
        match got {
            Some(cmds) => {
                if let Some(r) = self.record.as_mut() {
                    r.commands(next_tick, &cmds);
                }
                self.last = next_tick;
                Gate::Ready(cmds)
            }
            None => match &g.failed {
                Some(why) => Gate::Ended(why.clone()),
                None => Gate::Wait,
            },
        }
    }

    fn hash(&mut self, tick: u32, sync: u64) {
        if let Some(r) = self.record.as_mut() {
            r.hash(tick, sync);
        }
        let mut g = self.inner.lock().unwrap();
        match &mut g.role {
            Role::Host { host, loaded, .. } => {
                host.hash(tick, sync);
                *loaded = true;
            }
            Role::Guest { guest } => guest.hash(tick, sync),
        }
    }

    fn desync(&mut self) -> Option<u32> {
        self.inner.lock().unwrap().desync
    }

    fn host_gone(&self, why: &str) -> bool {
        why == btm_net::session::HOST_ENDED || why == HOST_LOST
    }

    fn status(&self) -> String {
        let g = self.inner.lock().unwrap();
        let refused = match &g.role {
            Role::Host { host, .. } => host.rejected,
            Role::Guest { guest } => guest.rejected,
        };
        format!("{refused} datagrams refused")
    }

    fn notice(&mut self) -> Option<String> {
        self.inner.lock().unwrap().notice()
    }
}

/// The file of the output directory that says, in one line, why a networked run ended (docs/multiplayer-implementation.md, 5.1).
pub const REASON_FILE: &str = "lockstep.txt";

fn reason_path(out: &str) -> String {
    format!("{out}/{REASON_FILE}")
}

/// Makes the output directory and removes the reason an earlier run left there, so that it is never read as this run's.
pub fn clear_reason(out: &str) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("netplay: cannot make {out}: {e}"))?;
    match std::fs::remove_file(reason_path(out)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("netplay: cannot remove {}: {e}", reason_path(out))),
        _ => Ok(()),
    }
}

pub fn write_reason(out: &str, line: &str) {
    let _ = std::fs::write(reason_path(out), format!("{line}
"));
}

/// Leaves the reason a networked run ended with: an error's first line in the place of anything written before, and for a
/// non-zero status with no reason written, a line naming it.
pub fn leave_reason(out: &str, result: &Result<i32, String>) {
    match result {
        Err(e) => write_reason(out, &format!("lockstep: error: {}", e.lines().next().unwrap_or_default())),
        Ok(code) if *code != 0 && !std::path::Path::new(&reason_path(out)).exists() => write_reason(out, &format!("lockstep: ended with status {code} and no reason given")),
        Ok(_) => {}
    }
}

impl NetHook {
    /// How the match ended for this machine, once the core's loop has returned.
    pub fn outcome(&self) -> Outcome {
        let g = self.inner.lock().unwrap();
        Outcome::of(g.desync.is_some(), self.last, g.lost)
    }
}

/// How a match between people ended for this machine: the exit status of `btm-playtest` (section 5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// decided, or a player or the host left
    Ended = 0,
    /// an error before or outside a match
    Error = 1,
    /// the join was refused or got no answer, or the players never all arrived
    NotStarted = 2,
    /// the connection was lost during the match
    Lost = 3,
    Desync = 4,
}

impl Outcome {
    /// `ticks`: the last tick this machine played. A host never loses its connection: a guest that goes is a player who left.
    pub fn of(desync: bool, ticks: u32, lost: bool) -> Outcome {
        if desync {
            Outcome::Desync
        } else if ticks == 0 {
            Outcome::NotStarted
        } else if lost {
            Outcome::Lost
        } else {
            Outcome::Ended
        }
    }

    pub fn code(self) -> i32 {
        self as i32
    }
}

impl Drop for NetHook {
    fn drop(&mut self) {
        if let Some(r) = self.record.as_mut() {
            r.end(self.last);
        }
        // the last acknowledgements and hashes go out, then the `Bye`, before the socket closes
        {
            let mut g = self.inner.lock().unwrap();
            g.leaving = true;
            g.end_tick = self.last;
        }
        std::thread::sleep(Duration::from_millis(400));
        self.inner.lock().unwrap().done = true;
    }
}

/// The date and time of now, UTC, as digits: the record's name is made of the local clock and the slot alone.
fn stamp() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = (s / 86400, s % 86400);
    // days since 1970-01-01 to a civil date (the usual algorithm on eras of 400 years)
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// What a guest has when the host has welcomed it and sent the match.
struct Joined {
    guest: Guest<SocketAddr>,
    slot: u8,
    delay: u32,
    hash_every: u32,
    text: String,
    nonce: [u8; 16],
}

/// A guest's join, before it loads anything (sections 5.4, 5.7 and 7): `Hello` every 250 ms for 20 s until the host's `Welcome`, then
/// the lobby until the host starts the match, then the match's text a part at a time, checked against the hash the start gave.
fn join_host(sock: &UdpSocket, to: SocketAddr, secret: &[u8], raw: &[u8], slot: u8, own_text: Option<&str>, name: &str, epoch: Instant, a: &Args) -> Result<Joined, String> {
    let nonce = random::<16>();
    let config = own_text.map(|t| *blake3::hash(t.as_bytes()).as_bytes()).unwrap_or([0u8; 32]);
    let dh = random::<{ mac::DH }>();
    let hello = Hello { nonce, slot, config, build: build_digest(), data: data_digest(&a.game), key: mac::dh_public(&dh), name: name.to_string() }.seal(secret);
    let start = Instant::now();
    let mut last: Option<Instant> = None;
    let mut buf = [0u8; 2048];
    let mut heard = false;
    let mut replied = false;
    let mut punched = false;
    let cancelled = || a.cancel.as_ref().is_some_and(|c| c.load(std::sync::atomic::Ordering::SeqCst));
    let welcome = loop {
        if cancelled() {
            return Err("left".to_string());
        }
        if start.elapsed() > Duration::from_secs(if replied { 60 } else { 20 }) {
            return Err(if heard { "the host's address answers, but not with a welcome" } else { "no answer from the host's address" }.to_string());
        }
        // nothing came back: the host's router lets no stranger in. This machine's address from outside, as a reply code, lets the
        // host send first and so open its router (section 5.4, step 4)
        // no reply code as a step of joining a host on this network, or one whose router forwards its port: the code alone is
        // enough, and when the host does not answer it is its firewall (the failure says so)
        let no_reply = Invite::decode(a.join.as_deref().unwrap_or("")).map_or(false, |i| i.mapped || (invite::is_private(i.addr) && !i.addr.is_loopback()));
        if !replied && !no_reply && !a.no_stun && start.elapsed() >= Duration::from_millis(a.reply_after_ms) && (!to.ip().is_loopback() || !a.stun.is_empty()) {
            replied = true;
            let servers: Vec<String> = if a.stun.is_empty() { DEFAULT_STUN.iter().map(|s| s.to_string()).collect() } else { a.stun.clone() };
            eprintln!("netplay: no answer yet. To make a reply code, these STUN servers are about to be asked for this machine's address from outside: {}", servers.join(", "));
            eprintln!("netplay: they will see this machine's public IP address and nothing else. --stun HOST:PORT names other servers; --no-stun asks none.");
            let answers: Vec<SocketAddrV4> = stun_probe(sock, &servers).unwrap_or_default().into_iter().flatten().collect();
            match (answers.first(), raw.try_into()) {
                (Some(mine), Ok(sec)) => {
                    let symmetric = answers.iter().any(|x| x != mine);
                    let code = Invite { addr: *mine.ip(), port: mine.port(), secret: sec, symmetric, mapped: false }.encode();
                    eprintln!("netplay: the reply code, for the host to paste:");
                    eprintln!("    {code}");
                    if let Some(p) = &a.panel {
                        let mut pl = p.lock().unwrap();
                        pl.reply = code.clone();
                        pl.rev += 1;
                    }
                    eprintln!("netplay: it holds this machine's address ({mine}) and the session's secret: send it only the way the invite came.");
                    if symmetric {
                        eprintln!("netplay: this machine's router maps per destination: the host's packets may not find the way back");
                    }
                }
                _ => eprintln!("netplay: no STUN server answered, so there is no reply code to give"),
            }
        }
        if last.map_or(true, |t| t.elapsed() >= Duration::from_millis(250)) {
            last = Some(Instant::now());
            let _ = sock.send_to(&hello, to);
        }
        if let Ok((n, from)) = recv_within(sock, &mut buf, Duration::from_millis(20)) {
            heard |= from == to;
            if !punched && packet::open(&mac::hello_key(secret), &buf[..n]).is_ok_and(|p| p.ty == Type::Punch) {
                punched = true;
                eprintln!("netplay: the host's punch arrived from {from}");
            }
            match Welcome::open(secret, &nonce, &buf[..n]) {
                Some(Welcome::Refused(why)) => return Err(format!("the host answered but refused: {}", why.text())),
                Some(w) => break w,
                None => {}
            }
        }
    };
    let Welcome::Joined { nonce: hn, key: hk, link, slot: lobby_slot, first_tick, delay, hash_every, .. } = welcome else { unreachable!() };
    let shared = mac::dh_shared(&dh, &hk).ok_or("the host's welcome holds a key that is not one")?;
    let (to_host, to_guest) = join::link_keys(secret, &nonce, &hn, &shared);
    // the host is told at once when this guest goes before the match: a `Bye` of the link, sent a few times since one may be lost
    let bye = || {
        for n in 0..3 {
            if let Some(d) = packet::seal(&to_host, Type::Bye, link, n, &[]) {
                let _ = sock.send_to(&d, to);
            }
        }
    };
    let removed = "the host removed this player from the match";
    // the host's `Bye` of this link: it left its lobby, and says so at once
    let host_left = |d: &[u8]| packet::open(&to_guest, d).is_ok_and(|p| p.ty == Type::Bye && p.link == link);
    let closed = "the host closed the game";
    // the changes the game's menus ask for this guest's own seat, as lines (`side 0|1`, `color 0-9`, `team 0-4`): each goes to the host
    // as a `Seat` of the link, three times since one may be lost (the host takes the same change again as nothing)
    let typed = a.typed.as_ref().and_then(|t| t.lock().unwrap().take());
    let mut seat_number: u64 = 1 << 32;
    eprintln!("netplay: joined the lobby in slot {lobby_slot}; waiting for the host to start the match");
    if let Some(p) = &a.panel {
        let mut pl = p.lock().unwrap();
        pl.me = lobby_slot;
        pl.joined = true;
        pl.rev += 1;
    }
    // the lobby: this guest says it is there every 250 ms, and the host answers with who is in and whether the match is fixed
    let mut rev: Option<u32> = None;
    let mut heard_at = Instant::now();
    let mut asked: Option<Instant> = None;
    let (theirs, text_len, slot) = loop {
        if heard_at.elapsed() > Duration::from_millis(btm_net::session::DROP_MS) {
            return Err("the host stopped answering in the lobby".to_string());
        }
        if cancelled() {
            bye();
            return Err("left".to_string());
        }
        if asked.map_or(true, |t| t.elapsed() >= Duration::from_millis(250)) {
            asked = Some(Instant::now());
            let _ = sock.send_to(&hello_packet(secret, Type::Ready, &join::here(&nonce)), to);
        }
        while let Some(line) = typed.as_ref().and_then(|rx| rx.try_recv().ok()) {
            let mut w = line.split_whitespace();
            let what = match w.next().unwrap_or("") {
                "side" => join::SEAT_SIDE,
                "color" => join::SEAT_COLOR,
                "team" => join::SEAT_TEAM,
                _ => continue,
            };
            let Some(v) = w.next().and_then(|v| v.parse::<u8>().ok()) else { continue };
            for _ in 0..3 {
                if let Some(d) = packet::seal(&to_host, Type::Seat, link, seat_number, &join::seat_request(what, v)) {
                    let _ = sock.send_to(&d, to);
                }
                seat_number += 1;
            }
        }
        let Ok((n, _)) = recv_within(sock, &mut buf, Duration::from_millis(20)) else { continue };
        if host_left(&buf[..n]) {
            return Err(closed.to_string());
        }
        let Some(l) = Lobby::open(secret, &nonce, &buf[..n]) else { continue };
        heard_at = Instant::now();
        if rev != Some(l.rev) {
            rev = Some(l.rev);
            let me = match l.state {
                LobbyState::Started { slot, .. } => slot,
                _ => lobby_slot,
            };
            for line in roster_lines(&l, me, false) {
                eprintln!("{line}");
            }
            if let Some(p) = &a.panel {
                p.lock().unwrap().set_lobby(&l, me, matches!(l.state, LobbyState::Started { .. }));
            }
        }
        match l.state {
            LobbyState::Waiting => {}
            LobbyState::Kicked => return Err(removed.to_string()),
            LobbyState::Started { config, text_len, slot } => break (config, text_len, slot),
        }
    };
    // the match's text, a part at a time
    let mut text: Vec<u8> = Vec::new();
    let mut asked: Option<Instant> = None;
    let since = Instant::now();
    while text.len() < text_len as usize {
        if since.elapsed() > Duration::from_secs(20) {
            bye();
            return Err("the host started the match but did not send it".to_string());
        }
        if cancelled() {
            bye();
            return Err("left".to_string());
        }
        let want = (text.len() / join::CHUNK) as u8;
        if asked.map_or(true, |t| t.elapsed() >= Duration::from_millis(100)) {
            asked = Some(Instant::now());
            let mut body = join::here(&nonce);
            body.push(want);
            let _ = sock.send_to(&hello_packet(secret, Type::Ready, &body), to);
        }
        if let Ok((n, _)) = recv_within(sock, &mut buf, Duration::from_millis(20)) {
            if Lobby::open(secret, &nonce, &buf[..n]).is_some_and(|l| l.state == LobbyState::Kicked) {
                return Err(removed.to_string());
            }
            if host_left(&buf[..n]) {
                return Err(closed.to_string());
            }
            if let Ok(p) = packet::open(&mac::hello_key(secret), &buf[..n]) {
                if p.ty == Type::Start && p.body.len() > 16 && p.body[..16] == nonce {
                    if let Some((i, part)) = join::read_chunk(&p.body[16..]) {
                        if i == want {
                            text.extend_from_slice(part);
                            asked = None;
                        }
                    }
                }
            }
        }
    }
    if text.len() != text_len as usize || *blake3::hash(&text).as_bytes() != theirs {
        bye();
        return Err("the match the host sent is not the one it named".to_string());
    }
    let Ok(text) = String::from_utf8(text) else {
        bye();
        return Err("the match the host sent is not text".to_string());
    };
    // a guest given a scenario of its own: the host checked it at the hello, and the match it fixed is that scenario with the names
    if own_text.is_some_and(|t| !text.starts_with(t)) {
        bye();
        return Err(Refusal::Config.text().to_string());
    }
    let guest = Guest::new(link, to, to_guest, to_host, first_tick, epoch.elapsed().as_millis() as u64);
    Ok(Joined { guest, slot, delay, hash_every, text, nonce })
}

/// A peer that has its place in a match: the hook its match runs under, and what the match is.
pub struct Connected {
    pub hook: NetHook,
    /// the network thread; it ends when the hook is dropped
    pub net: std::thread::JoinHandle<()>,
    /// the match's text, without a `local_player` line
    pub shared: String,
    pub slot: u8,
    pub hash_every: u32,
}

pub enum Start {
    Connected(Box<Connected>),
    /// the join failed: the reason, in the words a match's end is said in
    Failed(String),
}

/// Binds the socket, makes the host's code or joins the host of the code given, and starts the network thread. `a.out` gets the
/// invite, the port and the record.
pub fn connect(a: &Args) -> Result<Start, String> {
    std::fs::create_dir_all(&a.out).map_err(|e| format!("netplay: cannot make {}: {e}", a.out))?;
    let own_text = match &a.scenario_text {
        Some(t) => Some(ls::shared_scenario(t)),
        None => match &a.scenario {
            Some(path) => Some(ls::shared_scenario(&std::fs::read_to_string(path).map_err(|e| format!("netplay: cannot read {path}: {e}"))?)),
            None => None,
        },
    };
    let epoch = Instant::now();
    // the port the router forwards, held while the session lasts (deleted when it ends)
    let mut held: Option<portmap::Mapping> = None;
    let (sock, role, secret, raw, delay, hash_every, nonce);
    let (mut shared, mut slot): (String, u8);
    #[cfg(feature = "mods")]
    let mut guest_session: Option<engine_core::mods::session::Session> = None;
    if a.host {
        // first, so that the rest of stdin is the host's terminal
        let stdin_secret = if a.secret_stdin { Some(read_secret(&mut std::io::stdin().lock()).map_err(|e| format!("netplay: {e}"))?) } else { None };
        // what the match is made of until the host starts it: a match of the flags, or a scenario
        let mut base = match &a.generate {
            Some(g) => Base::Generated(g.clone()),
            None => Base::File(own_text.clone().ok_or("netplay: a host needs a match")?),
        };
        // the maps of the game data, for a match of the flags: its map must be one, and `map NAME` chooses another
        let mut maps = Vec::new();
        if let Base::Generated(g) = &mut base {
            g.check_host_slot(a.slot).map_err(|e| format!("netplay: {e}"))?;
            maps = game_maps(a, false)?;
            match maps.iter().find(|m| m.eq_ignore_ascii_case(&g.map)) {
                Some(m) => g.map = m.clone(),
                None if maps.is_empty() => eprintln!("netplay: the maps of the game data could not be listed; the map is not checked"),
                None => return Err(format!("netplay: the game data has no map named {:?}", g.map)),
            }
        }
        shared = match &base {
            Base::Generated(g) => g.full_text(),
            Base::File(t) => t.clone(),
        };
        if shared.len() > join::MAX_MATCH_TEXT {
            return Err(format!("netplay: the scenario is longer than a match may be ({} bytes)", join::MAX_MATCH_TEXT));
        }
        check_ai_mod(&shared, a.ai_mod.as_deref()).map_err(|e| format!("netplay: {e}"))?;
        #[cfg(feature = "mods")]
        let mod_lines = {
            let lines = engine_core::mods::session::host_lines(&a.mods, own_text.as_deref())?;
            if shared.len() + lines.len() + engine_core::mods::session::client_mod_lines(&a.mods, 9).len() > join::MAX_MATCH_TEXT {
                return Err(format!("netplay: the scenario and the mod set are longer than a match may be ({} bytes)", join::MAX_MATCH_TEXT));
            }
            lines
        };
        // every seat of a match of the flags is a person's or a computer player's, and `open SLOT` may turn one into the other
        let humans: Vec<u8> = match &base {
            Base::Generated(g) => (0..g.sides.len() as u8).collect(),
            Base::File(_) => human_slots(&shared),
        };
        let computers = match &base {
            Base::Generated(g) => g.ai.iter().filter(|c| **c).count(),
            Base::File(_) => 0,
        };
        let expected = a.players.saturating_sub(1 + computers);
        slot = if a.slot == join::ANY_SLOT { *humans.first().ok_or("netplay: the scenario has no slot of a person")? } else { a.slot };
        if !humans.contains(&slot) {
            return Err(format!("netplay: slot {slot} is not a person's in this scenario"));
        }
        if humans.len() < a.players {
            return Err(format!("netplay: the scenario has {} slots of people, and --players is {}", humans.len(), a.players));
        }
        // where the socket listens, and what address the code holds
        let bind_ip = if a.advertise.is_some_and(|ip| ip.is_loopback()) { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        sock = UdpSocket::bind((bind_ip, a.port)).map_err(|e| format!("netplay: cannot bind: {e}"))?;
        let port = sock.local_addr().map_err(|e| e.to_string())?.port();
        let mut symmetric = false;
        let mut keep = None;
        let mut mapped: Option<portmap::Mapping> = None;
        let addr = if let Some(ip) = a.advertise {
            SocketAddrV4::new(ip, port)
        } else if a.lan {
            SocketAddrV4::new(lan_address()?, port)
        } else if a.no_stun {
            return Err("netplay: with --no-stun, say --lan or --advertise IP: the code needs an address".to_string());
        } else {
            let servers: Vec<String> = if a.stun.is_empty() { DEFAULT_STUN.iter().map(|s| s.to_string()).collect() } else { a.stun.clone() };
            // said once, before the first request
            eprintln!("netplay: to learn this machine's address from outside, these STUN servers are about to be asked: {}", servers.join(", "));
            eprintln!("netplay: they will see this machine's public IP address and nothing else. --stun HOST:PORT names other servers; --no-stun asks none.");
            // beside them, this machine's own router is asked to forward the port (portmap.rs): then the code alone lets a player in.
            // Not when the servers are a test's on loopback, unless a test knob names a fake router
            let test_servers = !a.stun.is_empty() && a.stun.iter().all(|s| s.rsplit_once(':').and_then(|(h, _)| h.parse::<Ipv4Addr>().ok()).is_some_and(|ip| ip.is_loopback()));
            let knobs = std::env::var_os("BTM_NET_TEST_GATEWAY").is_some() || std::env::var_os("BTM_NET_TEST_UPNP").is_some();
            let asking = (!a.no_portmap && (knobs || !test_servers)).then(|| std::thread::spawn(move || portmap::map(port)));
            let got = stun_probe_at(&sock, &servers);
            let mapping = asking.and_then(|t| t.join().ok().flatten());
            let got = match (got, &mapping) {
                (Ok(g), _) => g,
                (Err(_), Some(_)) => Vec::new(),
                (Err(e), None) => return Err(e),
            };
            let answers: Vec<SocketAddrV4> = got.iter().filter_map(|(_, a)| *a).collect();
            symmetric = answers.first().is_some_and(|f| answers.iter().any(|x| x != f));
            // the servers that answered are asked again while the lobby is open, the one whose answer made the code first
            let answered: Vec<SocketAddr> = got.iter().filter(|(_, a)| a.is_some()).map(|(s, _)| *s).collect();
            let first = match (answers.first(), mapping) {
                // the router's outside address is the one the servers saw: its forwarded port is the code's
                (Some(f), Some(m)) if m.external.ip() == f.ip() => {
                    let e = m.external;
                    mapped = Some(m);
                    symmetric = false;
                    e
                }
                (Some(f), Some(m)) => {
                    // another router between this one and the internet: the forwarded port is of no use
                    eprintln!("netplay: the router forwards a port at {}, but the servers saw this machine at {}: another router is in the way, the forwarded port is not used", m.external, f.ip());
                    *f
                }
                (Some(f), None) => *f,
                (None, Some(m)) => {
                    let e = m.external;
                    mapped = Some(m);
                    e
                }
                (None, None) => return Err("netplay: no STUN server answered (is UDP blocked?)".to_string()),
            };
            keep = Some(Keep { pending: Vec::new(), last: Instant::now(), addr: first, symmetric, asked: 0, servers: answered, mapped: mapped.is_some() });
            if symmetric {
                eprintln!("netplay: two servers saw this socket at different addresses: this router maps per destination, and direct play through it will only work for a guest it can reach by a forwarded port");
            }
            first
        };
        let sec: [u8; invite::SECRET] = match stdin_secret.as_ref().or(a.secret.as_ref()) {
            Some(s) => s[..].try_into().map_err(|_| "netplay: the secret is 5 bytes")?,
            None => random::<{ invite::SECRET }>(),
        };
        let code = Invite { addr: *addr.ip(), port: addr.port(), secret: sec, symmetric, mapped: mapped.is_some() }.encode();
        eprintln!("netplay: this build is {}", build_commit_short());
        if a.auto_start {
            eprintln!("netplay: hosting as slot {slot}; it begins the match when {expected} more have joined. The invite code:");
        } else {
            eprintln!("netplay: hosting as slot {slot}; type start when everyone has joined (players, map NAME, kick SLOT also work). The invite code:");
        }
        if mapped.is_some() {
            eprintln!("netplay: the router forwards this port: the code is all a player needs.");
        } else if !invite::is_private(*addr.ip()) {
            eprintln!("netplay: the router did not forward the port. If a guest cannot get through, it will show a reply code: paste it here and press Enter.");
        }
        eprintln!("    {code}");
        eprintln!(
            "netplay: the code holds this machine's {} address ({addr}) and the session's secret, readable by anyone who sees it. Give it only to the people invited.",
            if invite::is_private(*addr.ip()) { "private" } else { "public" }
        );
        let _ = std::fs::write(format!("{}/invite.txt", a.out), format!("{code}\n"));
        let _ = std::fs::write(format!("{}/port.txt", a.out), format!("{port}\n"));
        if let Some(p) = &a.panel {
            let mut pl = p.lock().unwrap();
            pl.code = code.clone();
            pl.me = slot;
            pl.public = !invite::is_private(*addr.ip());
            pl.symmetric = symmetric;
            pl.portmap = if mapped.is_some() { 1 } else if keep.is_some() { 2 } else { 0 };
            pl.rev += 1;
        }
        held = mapped;
        let base_config = *blake3::hash(shared.as_bytes()).as_bytes();
        let mut host = Host::new(1, a.delay, slot);
        if let Some(d) = a.drop_ms {
            host.drop_ms = d;
        }
        raw = sec.to_vec();
        // the session's keys are made of the secret, slowly, once (mac::stretch)
        secret = mac::stretch(&sec, invite::VERSION).to_vec();
        (delay, hash_every, nonce) = (a.delay, a.hash_every, [0u8; 16]);
        role = Role::Host {
            host,
            expected,
            joined: Vec::new(),
            humans,
            room: Room {
                rev: 1,
                base,
                base_config,
                auto_start: a.auto_start,
                host_name: join::clean_name(&a.name),
                maps,
                kicked: Vec::new(),
                fixed: None,
                people: Vec::new(),
                #[cfg(feature = "mods")]
                mods: (mod_lines.clone(), a.mods.clone()),
            },
            text: Vec::new(),
            loaded: false,
            started: None,
            due: Instant::now(),
            paused: false,
            keep,
            typed: match a.typed.as_ref().and_then(|t| t.lock().unwrap().take()) {
                // the game's menus send their lines in the place of a terminal
                Some(rx) => rx,
                None => {
                // the terminal is read on a thread of its own: a line may never come
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let mut line = String::new();
                    while std::io::stdin().read_line(&mut line).map(|n| n > 0).unwrap_or(false) {
                        if tx.send(std::mem::take(&mut line)).is_err() {
                            break;
                        }
                    }
                });
                rx
                }
            },
            punching: Vec::new(),
            deaf: a.deaf,
            closed: 0,
            max_ticks: 0,
            ready: VecDeque::new(),
        };
    } else {
        // the code, or for the tests an address with the secret given apart
        let mut given = a.join.clone().unwrap_or_default();
        if given.is_empty() {
            eprint!("invite code: ");
            std::io::stdin().read_line(&mut given).map_err(|e| e.to_string())?;
        }
        let (to, sec): (SocketAddr, Vec<u8>) = match given.trim().parse::<SocketAddr>() {
            Ok(addr) => {
                if !addr.ip().is_loopback() {
                    return Err("netplay: an address in place of a code is for tests on this machine; join another machine with its invite code".to_string());
                }
                (addr, a.secret.clone().ok_or("netplay: an address in place of a code needs --secret")?)
            }
            Err(_) => {
                let inv = Invite::decode(&given).map_err(|e| format!("netplay: {}", e.text()))?;
                if inv.symmetric {
                    eprintln!("netplay: the code says the host's router maps per destination: joining works only if the host forwarded its port");
                }
                (SocketAddr::V4(SocketAddrV4::new(inv.addr, inv.port)), inv.secret.to_vec())
            }
        };
        let bind_ip = if to.ip().is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        sock = UdpSocket::bind((bind_ip, a.port)).map_err(|e| format!("netplay: cannot bind: {e}"))?;
        eprintln!("netplay: this build is {}", build_commit_short());
        eprintln!("netplay: joining the host at {to}");
        let key = mac::stretch(&sec, invite::VERSION);
        let j = match join_host(&sock, to, &key, &sec, a.slot, own_text.as_deref(), &join::clean_name(&a.name), epoch, a) {
            Ok(j) => j,
            Err(why) => {
                // said in the words the match's end is said in, so that one reader serves both
                let msg = format!("lockstep: ended before tick 1: {why}");
                eprintln!("{msg}");
                write_reason(&a.out, &msg);
                return Ok(Start::Failed(msg));
            }
        };
        if j.hash_every != a.hash_every {
            eprintln!("netplay: the host hashes every {} ticks; this peer does the same", j.hash_every);
        }
        eprintln!("netplay: joined as slot {}", j.slot);
        if let Err(why) = check_ai_mod(&j.text, a.ai_mod.as_deref()) {
            let msg = format!("lockstep: ended before tick 1: {why}");
            eprintln!("{msg}");
            write_reason(&a.out, &msg);
            // the host is told at once, so that it does not wait for this peer to load
            let mut g = j.guest;
            for _ in 0..3 {
                for (to, d) in g.bye() {
                    let _ = sock.send_to(&d, to);
                }
            }
            return Ok(Start::Failed(msg));
        }
        // every refusal of the guest's mods comes before it loads, so that it leaves as section 4.11 says
        #[cfg(feature = "mods")]
        match engine_core::mods::session::guest_check(&a.mods, &j.text).and_then(|_| engine_core::mods::session::start(&a.mods, Some(&j.text), None)) {
            Ok(s) => guest_session = Some(s),
            Err(why) => {
                eprintln!("{why}");
                write_reason(&a.out, &format!("lockstep: ended before tick 1: {why}"));
                let mut g = j.guest;
                for _ in 0..3 {
                    for (to, d) in g.bye() {
                        let _ = sock.send_to(&d, to);
                    }
                }
                return Ok(Start::Failed(why));
            }
        }
        shared = j.text;
        secret = key.to_vec();
        raw = sec;
        (slot, delay, hash_every, nonce) = (j.slot, j.delay, j.hash_every, j.nonce);
        role = Role::Guest { guest: j.guest };
    }
    let inner = Arc::new(Mutex::new(Inner { role, secret, raw_secret: raw, guesses: Guesses::default(), build: build_digest(), data: data_digest(&a.game), slot, nonce, tick_ms: a.tick_ms, speed: 10, delay, hash_every, epoch, desync: None, failed: None, lost: false, notes: Vec::new(), done: false, leaving: false, end_tick: 0, byes: 0, closing: None, said_paused: false, said_waiting: false, fixed: None, panel: a.panel.clone(), _portmap: held }));
    // the network thread owns the socket: it reads, hands each datagram to the session, and sends what the session says
    let net = {
        let inner = inner.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 2048];
            loop {
                let got = recv_within(&sock, &mut buf, Duration::from_millis(2)).ok();
                let mut g = inner.lock().unwrap();
                if g.done {
                    return;
                }
                if let Some((n, from)) = got {
                    // a datagram longer than any packet is dropped unread
                    if n <= packet::MAX_DATAGRAM {
                        g.receive(from, &buf[..n], &sock);
                    }
                }
                g.pump(&sock);
            }
        })
    };
    if a.host {
        // the lobby is open until the host starts the match, which fixes its text and the host's slot in it
        loop {
            {
                let mut g = inner.lock().unwrap();
                if let Some((text, s)) = g.fixed.take() {
                    (shared, slot) = (text, s);
                    break;
                }
                // the game's menus left the lobby: the network thread ends, and the socket with it
                if a.cancel.as_ref().is_some_and(|c| c.load(std::sync::atomic::Ordering::SeqCst)) {
                    // every guest is told at once, a few times since a datagram may be lost; the network thread then ends
                    g.closing = Some(Instant::now());
                    return Ok(Start::Failed("left".to_string()));
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let replays = format!("{}/replays", a.out);
    std::fs::create_dir_all(&replays).map_err(|e| e.to_string())?;
    let rec_path = format!("{replays}/match-{}-slot{slot}.btmrec", stamp());
    #[cfg(feature = "mods")]
    {
        use engine_core::mods::session;
        session::set_launch(a.mods.clone());
        let s = match guest_session.take() {
            Some(s) => s,
            None => session::start(&a.mods, Some(&shared), None)?,
        };
        session::activate(Some(s));
        session::note_game_data_of(std::path::Path::new(&a.game))?;
    }
    let large = large_armies();
    if large {
        if let Role::Host { host, .. } = &mut inner.lock().unwrap().role {
            host.max_waiting = btm_net::session::MAX_WAITING_COMMANDS;
        }
    }
    let record = RecordWriter::create(&rec_path, slot, delay, hash_every, &shared)?;
    let _ = std::fs::write(format!("{}/record.txt", a.out), format!("{rec_path}\n"));
    Ok(Start::Connected(Box::new(Connected { hook: NetHook { inner, record: Some(record), last: 0, backlog: Default::default(), max_backlog: if large { MAX_BACKLOG } else { 0 } }, net, shared, slot, hash_every })))
}

/// Says where the program died when it dies of a fault the system raises (an access violation, a stack overflow): the fault, its
/// address, the program's base, the address touched and the thread, on stderr. Without it such an end leaves only an exit status.
#[cfg(windows)]
pub fn install_crash_report() {
    use std::ffi::c_void;
    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        next: *mut Record,
        address: *mut c_void,
        params: u32,
        info: [usize; 15],
    }
    #[repr(C)]
    struct Pointers {
        record: *mut Record,
        context: *mut c_void,
    }
    extern "system" {
        fn AddVectoredExceptionHandler(first: u32, handler: unsafe extern "system" fn(*mut Pointers) -> i32) -> *mut c_void;
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }
    unsafe extern "system" fn handler(p: *mut Pointers) -> i32 {
        let r = &*(*p).record;
        // the faults that end a program; anything else is somebody's ordinary exception
        if matches!(r.code, 0xC000_0005 | 0xC000_00FD | 0xC000_001D | 0xC000_0409 | 0xC000_0006) {
            let base = GetModuleHandleW(std::ptr::null()) as usize;
            let at = r.address as usize;
            let what = match r.info[0] {
                0 => "reading",
                1 => "writing",
                _ => "running",
            };
            eprintln!(
                "crash: fault {:#x} at {at:#x} (the program is at {base:#x}: offset {:#x}), {what} address {:#x}, on thread {:?}",
                r.code,
                at.wrapping_sub(base),
                r.info[1],
                std::thread::current().name().unwrap_or("unnamed")
            );
        }
        // let the system go on as it would have
        0
    }
    unsafe {
        AddVectoredExceptionHandler(1, handler);
    }
}

#[cfg(not(windows))]
pub fn install_crash_report() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_match_of_the_flags_is_made_again_for_the_people_present() {
        let mut g = Generated::new("Painted Desert", 4, &["CORE".to_string()], 0, Some(300)).unwrap();
        g.seeds = [11, 22, 33];
        assert_eq!(g.sides, ["CORE", "CORE", "ARM", "CORE"]);
        let full = g.full_text();
        assert!(full.starts_with("ticks 300\ngame_type 2\nmap Painted Desert\ngame_seed 11\ncrt_seed 22\nview_seed 33\nstart_positions fixed\ncommander_death 0\n"));
        assert!(full.contains("player3.controller human\nplayer3.side CORE\n"));
        // lobby slots 0 and 2 present: two players, each with the side of its lobby slot
        let t = g.text(&[0, 2]);
        assert!(t.contains("player0.side CORE\nplayer1.controller human\nplayer1.side ARM\n") && !t.contains("player2."));
        assert!(Generated::new("Painted Desert", 2, &["GOK".to_string()], 0, None).is_err());
        assert!(Generated::new("Painted Desert", 2, &[], 2, None).is_err());
        assert!(Generated::new("Painted Desert", 11, &[], 0, None).is_err());
        assert!(Generated::new("  ", 2, &[], 0, None).is_err());
        assert_eq!(Generated::new("\"Red Hot Lava\"", 2, &[], 0, None).unwrap().map, "Red Hot Lava");
    }

    #[test]
    fn a_datagram_is_waited_for_and_the_wait_ends() {
        let (a, b) = (UdpSocket::bind("127.0.0.1:0").unwrap(), UdpSocket::bind("127.0.0.1:0").unwrap());
        let to = a.local_addr().unwrap();
        let mut buf = [0u8; 16];
        let t = Instant::now();
        assert_eq!(recv_within(&a, &mut buf, Duration::from_millis(30)).unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        assert!(t.elapsed() >= Duration::from_millis(30));
        let sender = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            b.send_to(b"hello", to).unwrap();
            b.local_addr().unwrap()
        });
        let (n, from) = recv_within(&a, &mut buf, Duration::from_secs(20)).unwrap();
        assert_eq!((&buf[..n], from), (&b"hello"[..], sender.join().unwrap()));
    }

    #[test]
    fn a_name_in_the_match_is_safe() {
        let names = vec![(0, "Alice".to_string()), (1, "  ".to_string()), (2, "a\nmap Other\x07".to_string()), (3, "x".repeat(40)), (12, "Nobody".to_string())];
        let t = with_names("ticks 9\n", &names);
        assert_eq!(t, format!("ticks 9\nplayer0.name Alice\nplayer2.name a map Other\nplayer3.name {}\n", "x".repeat(20)));
        // a text with no last line end gets one before the names
        assert_eq!(with_names("ticks 9", &[(0, "A".to_string())]), "ticks 9\nplayer0.name A\n");
    }

    fn room_of(g: Generated) -> Room {
        Room {
            rev: 1,
            base: Base::Generated(g),
            base_config: [0; 32],
            auto_start: false,
            host_name: "A".to_string(),
            maps: Vec::new(),
            kicked: Vec::new(),
            fixed: None,
            people: Vec::new(),
            #[cfg(feature = "mods")]
            mods: Default::default(),
        }
    }

    #[test]
    fn a_seat_is_changed_only_to_what_the_host_allows() {
        let mut r = room_of(Generated::new("Painted Desert", 4, &[], 0, Some(300)).unwrap());
        let filled = [0u8, 1, 3];
        assert_eq!(set_seat(&mut r, &filled, 1, join::SEAT_COLOR, 5), Ok("slot 1 has colour 5".to_string()));
        // a colour another taken seat has, a value out of range, a seat nobody has
        assert_eq!(set_seat(&mut r, &filled, 3, join::SEAT_COLOR, 5), Err("colour 5 is slot 1's".to_string()));
        assert!(set_seat(&mut r, &filled, 1, join::SEAT_COLOR, 10).is_err());
        assert!(set_seat(&mut r, &filled, 1, join::SEAT_TEAM, 5).is_err());
        assert!(set_seat(&mut r, &filled, 2, join::SEAT_SIDE, 0).is_err());
        // the same again says nothing
        assert_eq!(set_seat(&mut r, &filled, 1, join::SEAT_COLOR, 5), Ok(String::new()));
        // the colour of a seat nobody has may be anything: a seat that is taken then gets a free one
        if let Base::Generated(g) = &mut r.base {
            g.colors[2] = 5;
        }
        r.own_colour(&[0, 1, 2, 3], 2);
        assert!(matches!(&r.base, Base::Generated(g) if g.colors[2] == 1));
        // everybody on one team may not start
        for s in filled {
            set_seat(&mut r, &filled, s, join::SEAT_TEAM, 2).unwrap();
        }
        assert!(start_refused(&r, &filled).is_some_and(|w| w.starts_with("Everybody is on one team")));
        set_seat(&mut r, &filled, 3, join::SEAT_TEAM, 0).unwrap();
        assert_eq!(start_refused(&r, &filled), None);
        assert!(start_refused(&r, &[0]).is_some());
    }

    #[test]
    fn the_match_of_the_room_names_computer_players_colours_and_teams() {
        let mut g = Generated::new("Painted Desert", 4, &[], 0, Some(300)).unwrap();
        g.ai[3] = true;
        g.colors[3] = 7;
        g.teams[0] = 1;
        g.teams[3] = 2;
        // the players of lobby slots 0 and 3: slots 0 and 1 of the match
        let t = g.text(&[0, 3]);
        assert!(t.contains("player0.controller human\nplayer0.side ARM\nplayer0.team 1\nplayer1.controller ai\nplayer1.side CORE\nplayer1.color 7\nplayer1.team 2\n"), "{t}");
        assert!(!t.contains("player0.color") && !t.contains("player2."));
    }

    fn args(s: &str) -> Result<Args, String> {
        parse_args(&s.split_whitespace().map(str::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn the_seat_flags_make_the_match_of_the_flags() {
        let a = args("--game G --out O --host --map Painted_Desert --players 4 --sides ARM,CORE,ARM,CORE --teams 1,2,1,2 --colors 3,1,2,0 --ai 2,3 --lan").unwrap();
        let g = a.generate.unwrap();
        assert_eq!((g.teams, g.colors, g.ai), (vec![1, 2, 1, 2], vec![3, 1, 2, 0], vec![false, false, true, true]));
        // the defaults, as before
        let g = args("--game G --out O --host --map M --players 3 --lan").unwrap().generate.unwrap();
        assert_eq!((g.teams, g.colors, g.ai), (vec![0, 0, 0], vec![0, 1, 2], vec![false, false, false]));
        for bad in [
            "--teams 1,2,1",
            "--teams 1,2,1,5",
            "--teams 2,2,2,2",
            "--colors 0,1,2",
            "--colors 0,1,2,10",
            "--colors 0,1,1,3",
            "--ai 0",
            "--ai 4",
            "--ai 2,2",
            "--ai x",
            "--slot 2",
            "--ai 3 --slot 3",
        ] {
            assert!(args(&format!("--game G --out O --host --map M --players 4 --lan {bad}")).is_err(), "{bad}");
        }
        assert_eq!(args("--game G --out O --host --map M --players 4 --lan --ai 3 --slot 0").unwrap().slot, 0);
        assert!(args("--game G --out O --host --map M --players 4 --lan --ai 3 --slot 3").err().unwrap_or_default().contains("--ai gives that seat to the computer"));
        assert!(args("--game G --out O --host scenario.txt --lan --teams 1,2").is_err());
        assert!(args("--game G --out O --join --ai 1").is_err());
    }

    #[test]
    fn the_secret_is_given_or_read_from_the_first_line_of_stdin() {
        let a = args("--game G --out O --host --map M --lan --secret 0123456789").unwrap();
        assert_eq!(a.secret, Some(vec![0x01, 0x23, 0x45, 0x67, 0x89]));
        let a = args("--game G --out O --host --map M --lan --secret -").unwrap();
        assert!(a.secret_stdin && a.secret.is_none());
        assert!(args("--game G --out O --join --secret -").is_err());
        assert!(args("--game G --out O --host --map M --lan --secret 01234567").is_err());
        let mut stdin = std::io::Cursor::new(b"a1b2c3d4e5\nstart\n".to_vec());
        assert_eq!(read_secret(&mut stdin), Ok(vec![0xa1, 0xb2, 0xc3, 0xd4, 0xe5]));
        // the terminal's lines are left for the lobby
        let mut rest = String::new();
        std::io::BufRead::read_line(&mut stdin, &mut rest).unwrap();
        assert_eq!(rest, "start\n");
        for bad in [&b""[..], b"start\n", b"a1b2c3d4\n", b"a1b2c3d4e5f6\n"] {
            let e = read_secret(&mut std::io::Cursor::new(bad.to_vec())).unwrap_err();
            assert!(!e.contains("a1b2"), "{e}");
        }
    }

    #[test]
    fn a_guest_binds_the_port_given() {
        let a = args("--game G --out O --join --port 40123 --no-stun").unwrap();
        assert_eq!((a.port, a.no_stun, a.join.as_deref()), (40123, true, Some("")));
    }

    #[test]
    fn the_end_of_a_match_is_told_by_the_exit_status() {
        assert_eq!(Outcome::of(false, 900, false), Outcome::Ended);
        assert_eq!(Outcome::of(false, 0, false), Outcome::NotStarted);
        assert_eq!(Outcome::of(false, 0, true), Outcome::NotStarted);
        assert_eq!(Outcome::of(false, 12, true), Outcome::Lost);
        assert_eq!(Outcome::of(true, 12, true), Outcome::Desync);
        assert_eq!(Outcome::of(true, 0, false), Outcome::Desync);
        assert_eq!([Outcome::Ended, Outcome::Error, Outcome::NotStarted, Outcome::Lost, Outcome::Desync].map(Outcome::code), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_run_leaves_one_line_of_reason_and_never_an_old_one() {
        let out = std::env::temp_dir().join(format!("btm-netplay-reason-{}", std::process::id())).join("out");
        let out = out.to_str().unwrap();
        let read = || std::fs::read_to_string(format!("{out}/{REASON_FILE}")).ok();
        clear_reason(out).unwrap();
        write_reason(out, "lockstep: reached tick 900");
        clear_reason(out).unwrap();
        assert_eq!(read(), None);
        leave_reason(out, &Ok(0));
        assert_eq!(read(), None);
        leave_reason(out, &Ok(4));
        assert_eq!(read().as_deref(), Some("lockstep: ended with status 4 and no reason given\n"));
        write_reason(out, "lockstep: desync at tick 12");
        leave_reason(out, &Ok(4));
        assert_eq!(read().as_deref(), Some("lockstep: desync at tick 12\n"));
        leave_reason(out, &Err("netplay: cannot bind: in use\nusage: ...".to_string()));
        assert_eq!(read().as_deref(), Some("lockstep: error: netplay: cannot bind: in use\n"));
        let _ = std::fs::remove_dir_all(std::path::Path::new(out).parent().unwrap());
    }

    #[test]
    fn the_version_is_one_line() {
        let c = "a7e3c43d0f1e2b3c4d5e6f708192a3b4c5d6e7f8";
        assert_eq!(version_line("btm-playtest", "0.1.3", c), "btm-playtest 0.1.3 (a7e3c43)\n");
        assert_eq!(version_line("btm-netplay", "0.1.3-dev", &format!("{c}-dirty")), "btm-netplay 0.1.3-dev (a7e3c43+dirty)\n");
        assert_eq!(version_line("btm-playtest", "0.1.3", "unknown"), "btm-playtest 0.1.3 (unknown)\n");
        let v = version_text("btm-playtest");
        let rest = v.strip_prefix(&format!("btm-playtest {VERSION} (")).unwrap();
        let short = rest.strip_suffix(")\n").unwrap();
        let hex = short.trim_end_matches("+dirty");
        assert!(short == "unknown" || (hex.len() == 7 && hex.bytes().all(|x| x.is_ascii_hexdigit())), "{v}");
        assert!(!VERSION.is_empty() && !VERSION.starts_with('v'), "{VERSION}");
    }

    #[test]
    fn the_commit_is_shown_short() {
        let s = build_commit_short();
        assert!(s == "unknown" || s.len() == 12 || (s.len() == 18 && s.ends_with("-dirty")), "{s}");
    }

    #[cfg(feature = "mods")]
    #[test]
    fn a_host_chooses_of_the_maps_its_mod_set_leaves() {
        use engine_core::mods::{hex, sha256};
        let dir = std::env::temp_dir().join(format!("btm-netplay-maps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("game/maps")).unwrap();
        std::fs::write(dir.join("game/maps/Old.ota"), "old").unwrap();
        let put = |bytes: &[u8]| {
            let d = sha256(bytes);
            let h = hex(&d);
            let at = dir.join("store/blobs").join(&h[..2]);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join(&h), bytes).unwrap();
            d
        };
        let map = hex(&put(b"new"));
        let set = put(format!(r#"{{"format": 1, "name": "Maps", "version": "1", "parts": [{{"kind": "data", "digest": "{map}", "path": "maps/New Map.ota"}}], "hides": ["maps"]}}"#).as_bytes());
        let mut a = Args::new();
        a.game = dir.join("game").display().to_string();
        assert_eq!(game_maps(&a, false).unwrap(), ["Old"]);
        a.mods.mod_set = Some(vec![set]);
        a.mods.store = Some(dir.join("store").display().to_string());
        assert_eq!(game_maps(&a, false).unwrap(), ["New Map"]);
        assert_eq!(game_maps(&a, true).unwrap_err(), "netplay: the mod set leaves no maps", "a mission is no map of a room");
        let map = hex(&put(b"[GlobalHeader]\n{\nSCHEMACOUNT=1;\n[Schema 0]\n{\nType=Network 1;\n}\n}\n"));
        let two = put(format!(r#"{{"format": 1, "name": "Two", "version": "1", "parts": [{{"kind": "data", "digest": "{map}", "path": "maps/Z.ota"}}, {{"kind": "data", "digest": "{map}", "path": "maps/{}.ota"}}]}}"#, "L".repeat(65)).as_bytes());
        a.mods.mod_set = Some(vec![two]);
        assert_eq!(game_maps(&a, false).unwrap(), ["Old", "Z"]);
        assert_eq!(game_maps(&a, true).unwrap(), ["Z"]);
        let none = put(br#"{"format": 1, "name": "None", "version": "1", "parts": [], "hides": ["maps"]}"#);
        a.mods.mod_set = Some(vec![none]);
        assert_eq!(game_maps(&a, false).unwrap_err(), "netplay: the mod set leaves no maps");
        a.mods.mod_set = Some(vec![[0; 32]]);
        assert!(game_maps(&a, false).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
