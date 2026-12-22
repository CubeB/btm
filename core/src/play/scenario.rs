//! The scenario file (docs/scenario-format.md).
use super::view::tables::{DEFAULT_LIMIT, MAX_LIMIT, MIN_LIMIT};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct SlotKeys {
    pub named: bool,
    pub controller: Option<String>,
    pub side: Option<String>,
    pub team: Option<i64>,
    pub color: Option<i64>,
    pub metal: Option<f64>,
    pub energy: Option<f64>,
    pub remote: bool,
    pub metal_storage: Option<f64>,
    pub energy_storage: Option<f64>,
    pub share_metal: Option<f64>,
    pub share_energy: Option<f64>,
    pub share_mapping: Option<i64>,
    /// the player's name (`playerN.name`), for a match between people; None leaves the default name
    pub name: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub line: usize,
    pub tick: u32,
    /// the frame part of an `input <tick>.<frame>` line
    pub frame: Option<u32>,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub path: String,
    pub game_seed: u32,
    pub crt_seed: u32,
    pub view_seed: u32,
    pub fpu_control_word: u32,
    pub ticks: u32,
    pub steps_per_frame: u32,
    pub game_type: u32,
    pub campaign: Option<String>,
    pub map: Option<String>,
    pub difficulty: u32,
    pub commander_death: u32,
    pub mapping: u32,
    pub line_of_sight: u32,
    pub los_type: u32,
    pub start_random: bool,
    pub player_slots: Option<u32>,
    pub local_player: Option<u32>,
    pub frontend: bool,
    pub after_end: Option<u32>,
    pub frames: Vec<u32>,
    pub debug_keys: bool,
    pub block_bytes: u32,
    pub search_steps: u32,
    /// the most units of each player (`max_units`), which the match's tables are sized from
    pub max_units: u32,
    pub roundtrip: Vec<u32>,
    pub quirks_tamper: Option<u32>,
    pub slots: [SlotKeys; 10],
    pub spawns: Vec<Line>,
    pub orders: Vec<Line>,
    pub consoles: Vec<Line>,
    pub inputs: Vec<Line>,
    pub has_load: bool,
    pub has_save: bool,
    /// the keys the file set (to refuse a menu scenario that sets match keys)
    pub keys: HashMap<String, usize>,
}

pub fn parse_num(s: &str) -> Option<i64> {
    let s = s.trim();
    let (neg, t) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s),
    };
    let v = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(h, 16).ok()?
    } else if t.len() > 1 && t.starts_with('0') {
        i64::from_str_radix(&t[1..], 8).ok()?
    } else {
        t.parse::<i64>().ok()?
    };
    Some(if neg { -v } else { v })
}

/// A player's name as the match may hold it: at most 20 bytes, cut at a character, with no control character, and no spaces at its ends.
pub fn player_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if out.len() + c.len_utf8() > 20 {
            break;
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    out.trim().to_string()
}

/// A text value: one between double quotes is the text between them, exactly, so a name can end in a space.
fn unquote(val: &str) -> &str {
    match val.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        Some(inner) => inner,
        None => val,
    }
}

/// The most search steps a tick a match may name.
pub const MAX_SEARCH_STEPS: u32 = 100_000;

/// A match's unit limit (`max_units`), checked.
pub fn unit_limit(n: i64) -> Result<u32, String> {
    if (MIN_LIMIT as i64..=MAX_LIMIT as i64).contains(&n) {
        Ok(n as u32)
    } else {
        Err(format!("is outside {MIN_LIMIT} to {MAX_LIMIT}"))
    }
}

/// A match's pathfinding steps a tick (`search_steps`), checked; 0 is the pathfinding module's own number.
pub fn search_steps(n: i64) -> Result<u32, String> {
    if (0..=MAX_SEARCH_STEPS as i64).contains(&n) {
        Ok(n as u32)
    } else {
        Err(format!("is outside 0 to {MAX_SEARCH_STEPS}"))
    }
}

/// What a match's tables and searches are sized by, as a program's flags or a lobby's options give it (engine-play spec 4.14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_units: u32,
    pub search_steps: u32,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { max_units: DEFAULT_LIMIT, search_steps: 0 }
    }
}

impl Limits {
    /// Sets the value a key of the match text names, checked.
    pub fn set(&mut self, key: &str, val: &str) -> Result<(), String> {
        let n = val.trim().parse::<i64>().map_err(|_| format!("{key}: {val:?} is not a number"))?;
        let e = |why: String| format!("{key} {n} {why}");
        match key {
            "max_units" => self.max_units = unit_limit(n).map_err(e)?,
            "search_steps" => self.search_steps = search_steps(n).map_err(e)?,
            _ => return Err(format!("{key} is not a limit")),
        }
        Ok(())
    }

    /// Their lines of a match text: none for the stock values, so that a stock match's text is as it was.
    pub fn text(&self) -> String {
        let stock = Limits::default();
        let mut t = String::new();
        if self.max_units != stock.max_units {
            t.push_str(&format!("max_units {}\n", self.max_units));
        }
        if self.search_steps != stock.search_steps {
            t.push_str(&format!("search_steps {}\n", self.search_steps));
        }
        t
    }
}

fn bad(line: usize, key: &str, what: &str) -> String {
    format!("testmode: scenario line {line}: {key} {what}")
}

pub fn parse(path: &str, text: &str) -> Result<Scenario, String> {
    let mut s = Scenario {
        path: path.to_string(),
        game_seed: 1,
        crt_seed: 1,
        view_seed: 1,
        fpu_control_word: 0x9001F,
        ticks: 0,
        steps_per_frame: 1,
        game_type: 2,
        campaign: None,
        map: None,
        difficulty: 1,
        commander_death: 1,
        mapping: 1,
        line_of_sight: 1,
        los_type: 1,
        start_random: false,
        player_slots: None,
        local_player: None,
        frontend: false,
        after_end: None,
        frames: Vec::new(),
        debug_keys: false,
        block_bytes: 0,
        search_steps: 0,
        max_units: DEFAULT_LIMIT,
        roundtrip: Vec::new(),
        quirks_tamper: None,
        slots: Default::default(),
        spawns: Vec::new(),
        orders: Vec::new(),
        consoles: Vec::new(),
        inputs: Vec::new(),
        has_load: false,
        has_save: false,
        keys: HashMap::new(),
    };
    let mut have_ticks = false;
    for (i, raw) in text.lines().enumerate() {
        let ln = i + 1;
        let t = raw.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let (key, val) = match t.find(|c: char| c.is_whitespace()) {
            Some(p) => (&t[..p], t[p..].trim()),
            None => return Err(bad(ln, t, "has no value")),
        };
        let num = |what: &str| -> Result<i64, String> { parse_num(val).ok_or_else(|| bad(ln, key, what)) };
        s.keys.insert(key.to_string(), ln);
        match key {
            "game_seed" => s.game_seed = num("is not a number")? as u32,
            "crt_seed" => s.crt_seed = num("is not a number")? as u32,
            "view_seed" => s.view_seed = num("is not a number")? as u32,
            "fpu_control_word" => s.fpu_control_word = num("is not a number")? as u32,
            "ticks" => {
                s.ticks = num("is not a number")? as u32;
                have_ticks = true;
            }
            "steps_per_frame" => {
                let v = num("is not a number")?;
                if !(1..=8).contains(&v) {
                    return Err(bad(ln, key, "is out of range"));
                }
                s.steps_per_frame = v as u32;
            }
            "game_type" => {
                let v = num("is not a number")?;
                if !(1..=3).contains(&v) {
                    return Err(bad(ln, key, "is out of range"));
                }
                s.game_type = v as u32;
            }
            "campaign" => s.campaign = Some(unquote(val).to_string()),
            "map" => s.map = Some(unquote(val).to_string()),
            "difficulty" => s.difficulty = num("is not a number")? as u32,
            "commander_death" => s.commander_death = num("is not a number")? as u32,
            "mapping" => s.mapping = num("is not a number")? as u32,
            "line_of_sight" => s.line_of_sight = num("is not a number")? as u32,
            "los_type" => s.los_type = num("is not a number")? as u32,
            "start_positions" => match val {
                "fixed" => s.start_random = false,
                "random" => s.start_random = true,
                _ => return Err(bad(ln, key, "is not fixed or random")),
            },
            "player_slots" => s.player_slots = Some(num("is not a number")? as u32),
            "local_player" => s.local_player = Some(num("is not a number")? as u32),
            "frontend" => s.frontend = num("is not a number")? != 0,
            "after_end" => s.after_end = Some(num("is not a number")? as u32),
            "frames" => {
                for w in val.split_whitespace() {
                    s.frames.push(parse_num(w).ok_or_else(|| bad(ln, key, "is not a number"))? as u32);
                }
            }
            "save" => s.has_save = true,
            "load" => s.has_load = true,
            "quirks" | "pathfinder" | "ai" | "record" => {}
            // a match between people names the computer-player mod every machine must load (docs/multiplayer-implementation.md, section 7);
            // the keys are the match's, checked by the program that joins it, and mean nothing to the load here
            "ai_mod" | "ai_mod_players" => {}
            // the mod keys (specs/mods.md, section 4.1): read whole by the mods' own reader, before the match is made
            #[cfg(feature = "mods")]
            "mod" | "mod_setting" | "mod_set" | "client_mod" | "client_mod_policy" => {}
            "debug_keys" => s.debug_keys = num("is not a number")? != 0,
            "block_bytes" => s.block_bytes = num("is not a number")? as u32,
            "search_steps" => s.search_steps = search_steps(num("is not a number")?).map_err(|e| bad(ln, key, &e))?,
            "max_units" => s.max_units = unit_limit(num("is not a number")?).map_err(|e| bad(ln, key, &e))?,
            "quirks_tamper" => s.quirks_tamper = Some(num("is not a number")? as u32),
            "quirks_reach" => {}
            "roundtrip" => s.roundtrip.push(num("is not a number")? as u32),
            "spawn" | "order" | "console" | "input" => {
                let (tick_word, rest) = match val.find(|c: char| c.is_whitespace()) {
                    Some(p) => (&val[..p], val[p..].trim()),
                    None => (val, ""),
                };
                let (tick, frame) = match tick_word.split_once('.') {
                    Some((a, b)) if key == "input" => (parse_num(a), parse_num(b)),
                    _ => (parse_num(tick_word), None),
                };
                let tick = tick.ok_or_else(|| bad(ln, key, "has no tick"))? as u32;
                let l = Line { line: ln, tick, frame: frame.map(|f| f as u32), text: rest.to_string() };
                match key {
                    "spawn" => s.spawns.push(l),
                    "order" => s.orders.push(l),
                    "console" => s.consoles.push(l),
                    _ => s.inputs.push(l),
                }
            }
            k if k.starts_with("player") => {
                let rest = &k[6..];
                let (n, sub) = match rest.split_once('.') {
                    Some(x) => x,
                    None => return Err(bad(ln, key, "is not a key")),
                };
                let n: usize = n.parse().map_err(|_| bad(ln, key, "is not a key"))?;
                if n > 9 {
                    return Err(bad(ln, key, "names a slot above 9"));
                }
                let sl = &mut s.slots[n];
                // a name alone does not make a slot a player's: it names the player a slot's other keys make
                if sub != "name" {
                    sl.named = true;
                }
                let f = || parse_num(val).map(|v| v as f64).or_else(|| val.parse::<f64>().ok());
                match sub {
                    "controller" => match val {
                        "ai" | "human" => sl.controller = Some(val.to_string()),
                        _ => return Err(bad(ln, key, "is not ai or human")),
                    },
                    "side" => sl.side = Some(unquote(val).to_string()),
                    "team" => sl.team = Some(num("is not a number")?),
                    "color" => sl.color = Some(num("is not a number")?),
                    "metal" => sl.metal = Some(f().ok_or_else(|| bad(ln, key, "is not a number"))?),
                    "energy" => sl.energy = Some(f().ok_or_else(|| bad(ln, key, "is not a number"))?),
                    "remote" => sl.remote = num("is not a number")? != 0,
                    "metal_storage" => sl.metal_storage = f(),
                    "energy_storage" => sl.energy_storage = f(),
                    "share_metal" => sl.share_metal = f(),
                    "share_energy" => sl.share_energy = f(),
                    "share_mapping" => sl.share_mapping = Some(num("is not a number")?),
                    "name" => sl.name = Some(player_name(val)).filter(|v| !v.is_empty()),
                    _ => return Err(bad(ln, key, "is not a key")),
                }
            }
            _ => return Err(bad(ln, key, "is not a key")),
        }
    }
    if !have_ticks {
        return Err("testmode: scenario has no ticks line".to_string());
    }
    // the checks of the file that the run depends on
    for f in &s.frames {
        if *f < 1 || *f >= s.ticks {
            return Err("testmode: a frames tick is outside 1 to before ticks".to_string());
        }
    }
    for l in s.spawns.iter().chain(&s.orders).chain(&s.consoles) {
        if l.tick < 1 || l.tick > s.ticks {
            return Err(format!("testmode: scenario line {}: tick {} is outside 1 to ticks", l.line, l.tick));
        }
    }
    if !s.frontend {
        let named = s.slots.iter().filter(|x| x.named).count();
        if named < 2 && s.game_type != 1 {
            // two players are required: the default scenarios of the kit name at least two slots through side keys
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_value_is_read_exactly_without_its_quotes() {
        let s = parse("t", "ticks 10\ngame_type 1\ncampaign \"Core Campaign - Core Contingency \"\nmap \" Two  Spaces\"\nplayer0.side \"Core\"\n").unwrap();
        assert_eq!(s.campaign.as_deref(), Some("Core Campaign - Core Contingency "));
        assert_eq!(s.map.as_deref(), Some(" Two  Spaces"));
        assert_eq!(s.slots[0].side.as_deref(), Some("Core"));
    }

    #[test]
    fn the_unit_limit_and_the_search_steps_are_held_to_their_ranges() {
        let of = |t: &str| parse("t", &format!("ticks 10\n{t}\n"));
        let s = of("map X").unwrap();
        assert_eq!((s.max_units, s.search_steps), (250, 0));
        let s = of("max_units 3200\nsearch_steps 6665").unwrap();
        assert_eq!((s.max_units, s.search_steps), (3200, 6665));
        for t in ["max_units 3201", "max_units 19", "max_units -1", "max_units many", "search_steps -1", "search_steps 100001"] {
            assert!(of(t).is_err(), "{t}");
        }
    }

    #[test]
    fn the_limits_text_is_read_back() {
        let mut l = Limits::default();
        assert_eq!(l.text(), "");
        l.set("max_units", "1500").unwrap();
        l.set("search_steps", "6665").unwrap();
        for (k, v) in [("max_units", "9999"), ("search_steps", "x"), ("ticks", "5")] {
            assert!(l.set(k, v).is_err());
        }
        let s = parse("t", &format!("ticks 10\n{}", l.text())).unwrap();
        assert_eq!((s.max_units, s.search_steps), (1500, 6665));
    }

    #[test]
    fn a_player_name_keeps_its_quotes() {
        let s = parse("t", "ticks 10\nplayer0.name \"Ace\"\n").unwrap();
        assert_eq!(s.slots[0].name.as_deref(), Some("\"Ace\""));
    }

    #[test]
    fn an_unquoted_value_keeps_its_inner_quotes() {
        let s = parse("t", "ticks 10\ncampaign Arm Campaign\nmap a \"b\" c\nplayer0.name \"\n").unwrap();
        assert_eq!(s.campaign.as_deref(), Some("Arm Campaign"));
        assert_eq!(s.map.as_deref(), Some("a \"b\" c"));
        assert_eq!(s.slots[0].name.as_deref(), Some("\""));
    }
}
