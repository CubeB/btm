//! The imports of the groups `sound`, `interface` and `commands`: each call records what the docs say (sound.txt, ui.txt, commands.txt,
//! setup.txt) and queues the requests the core applies.
use super::dispimp::rstr;
use super::*;
use crate::wasm::{Caller, Val};

type R = Result<(), crate::wasm::Error>;

fn refuse<T>(c: &mut Caller<'_, Host>, name: &str, cause: &str) -> Result<T, crate::wasm::Error> {
    fatal(c, format!("import {name}: {cause}"))
}

fn st<'a>(c: &'a mut Caller<'_, Host>) -> &'a mut PresentState {
    host(c).present.get_or_insert_with(Default::default)
}

/// A sound name: at most 255 bytes, each from 0x20 to 0x7e.
fn sound_name(c: &mut Caller<'_, Host>, imp: &str, a: u32) -> Result<String, crate::wasm::Error> {
    let s = rstr(c, imp, 0, a)?;
    if s.len() > 255 {
        return refuse(c, imp, "a sound name is longer than 255 bytes");
    }
    if s.iter().any(|b| *b < 0x20 || *b > 0x7e) {
        return refuse(c, imp, "a sound name has a byte outside 0x20 to 0x7e");
    }
    // the path normalisation of docs/sound-log.md: the name without its directory
    let base = match s.iter().rposition(|b| *b == b'\\' || *b == b'/') {
        Some(p) => &s[p + 1..],
        None => &s[..],
    };
    Ok(base.iter().map(|b| *b as char).collect())
}

fn placed(c: &mut Caller<'_, Host>, p: &[Val], imp: &str, kind: &str, file_name_32: bool) -> R {
    let mut name = sound_name(c, imp, au32(p, 0))?;
    if file_name_32 {
        name.truncate(32);
    }
    let vol = ai32(p, 1);
    let s = st(c);
    let t = s.cur_tick;
    let line = if ai32(p, 2) == 1 { format!("{t} {kind} {name} {vol} {} {} {}", ai32(p, 3), ai32(p, 4), ai32(p, 5)) } else { format!("{t} {kind} {name} {vol} - - -") };
    s.sound.push(line);
    Ok(())
}

fn plain(c: &mut Caller<'_, Host>, p: &[Val], imp: &str, kind: &str) -> R {
    let name = sound_name(c, imp, au32(p, 0))?;
    let s = st(c);
    let t = s.cur_tick;
    s.sound.push(format!("{t} {kind} {name} - - - -"));
    Ok(())
}

fn units(c: &mut Caller<'_, Host>, imp: &str, count: i32, a: u32) -> Result<Vec<i32>, crate::wasm::Error> {
    if count < 0 || count > 1_000_000 {
        return refuse(c, imp, "the count is outside 0 to 1000000");
    }
    if count > 0 && !host(c).mem.ok(a, 4 * count as usize) {
        return refuse(c, imp, "pointer argument is outside the module memory");
    }
    let m = host(c).mem;
    let mut v: Vec<i32> = (0..count as u32).map(|i| m.r32(a + 4 * i) as i32).collect();
    v.sort();
    Ok(v)
}

fn list(v: &[i32]) -> String {
    if v.is_empty() {
        "-".to_string()
    } else {
        v.iter().map(|u| u.to_string()).collect::<Vec<_>>().join(",")
    }
}

/// Takes a command of the player's: what `Send` does once the payload is read, and what a client mod's order does.
pub(crate) fn send(s: &mut PresentState, payload: &[u8]) -> Result<(), &'static str> {
    let kind = payload.first_chunk().map_or(0, |b| u32::from_le_bytes(*b));
    let Some(entry) = KINDS.iter().find(|k| k.0 == kind && payload.len() >= 4) else {
        return Err("the kind is not a PresentationCommandKind");
    };
    if payload.len() != entry.2 {
        return Err("the size is not the payload's size of its kind");
    }
    let hex: String = payload.iter().map(|b| format!("{b:02x}")).collect();
    let t = s.cur_tick + 1;
    s.commands.push(format!("{t} interface - 1 {} {hex}", entry.1));
    s.requests.push(Request::Send { kind, payload: payload.to_vec() });
    Ok(())
}

/// The kinds of `PresentationCommandKind`: (value, name without the prefix, sizeof of its payload).
const KINDS: [(u32, &str, usize); 13] = [
    (226, "AI_SET_SQUAD", 12),
    (136, "LOS_RADAR_SHARE_MAP", 12),
    (296, "ORDERS_CANCEL", 12),
    (298, "ORDERS_GROUP_BUILD", 112),
    (297, "ORDERS_GROUP_COMMAND", 112),
    (289, "ORDERS_QUEUE_BUILD", 44),
    (205, "PLAYERS_COMPACT_RANKS", 8),
    (192, "PLAYERS_GIVE_UNIT", 48),
    (202, "PLAYERS_LEAVE_GAME", 8),
    (197, "PLAYERS_SET_STORE", 24),
    (206, "PLAYERS_SET_WATCHING", 16),
    (196, "PLAYERS_TRANSFER", 28),
    (398, "UNITS_FORGET_ATTACKER", 8),
];

pub fn kind_name(kind: u32) -> Option<&'static str> {
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.1)
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|x| *x as char).collect()
}

/// The basic checks of 4.7 of a `PresentationMatch`; the first fault, as a text.
fn basic_checks(r: &MatchRecord, sides: &[String]) -> Option<String> {
    let bad = |s: &str| s.bytes().any(|b| b < 0x20 || b == 0x7f);
    let Some(map) = &r.map else { return Some("a null map".into()) };
    if bad(map) {
        return Some("a map with a byte below 0x20 or 0x7f".into());
    }
    if let Some(cp) = &r.campaign {
        if bad(cp) {
            return Some("a campaign with a byte below 0x20 or 0x7f".into());
        }
    }
    if !(0..=10).contains(&r.player_slots) {
        return Some("a playerSlots outside 0 to 10".into());
    }
    for (i, p) in r.players.iter().enumerate().take(r.player_slots as usize) {
        if p.controller == 0 {
            continue;
        }
        if let Some(s) = &p.side {
            if bad(s) || !sides.iter().any(|n| n.eq_ignore_ascii_case(s)) {
                return Some(format!("the side of slot {i} is not a side of the game"));
            }
        }
    }
    None
}

/// The setup log of a record (4.7, "The setup log"), with the sides spelled as the game spells them.
pub fn setup_text(r: &MatchRecord, sides: &[String]) -> String {
    let mut o = String::from("# bt-setup 1\n");
    let spell = |s: &str| sides.iter().find(|n| n.eq_ignore_ascii_case(s)).cloned().unwrap_or_else(|| s.to_string());
    if r.game_type != 2 {
        o.push_str(&format!("game_type {}\n", r.game_type));
    }
    if r.game_type == 1 {
        if let Some(cp) = &r.campaign {
            if !cp.is_empty() {
                o.push_str(&format!("campaign {cp}\n"));
            }
        }
    }
    o.push_str(&format!("map {}\n", r.map.clone().unwrap_or_default()));
    if r.difficulty != 1 {
        o.push_str(&format!("difficulty {}\n", r.difficulty));
    }
    let n = r.player_slots.clamp(0, 10) as usize;
    let slots = &r.players[..n.min(r.players.len())];
    let highest = slots.iter().rposition(|p| p.controller != 0).unwrap_or(0) as i32;
    if r.game_type != 1 {
        for (k, v) in [("commander_death", r.commander_death), ("mapping", r.mapping), ("line_of_sight", r.line_of_sight), ("los_type", r.los_type)] {
            if v != 1 {
                o.push_str(&format!("{k} {v}\n"));
            }
        }
        if r.start_positions == 1 {
            o.push_str("start_positions random\n");
        }
        if r.player_slots != highest + 1 {
            o.push_str(&format!("player_slots {}\n", r.player_slots));
        }
    }
    let first_human = slots.iter().position(|p| p.controller == 2).unwrap_or(0) as i32;
    if r.local_player != first_human {
        o.push_str(&format!("local_player {}\n", r.local_player));
    }
    let nsides = sides.len().max(1) as i32;
    for (i, p) in slots.iter().enumerate() {
        if p.controller == 0 {
            continue;
        }
        let i = i as i32;
        o.push_str(&format!("player{i}.controller {}\n", if p.controller == 2 { "human" } else { "ai" }));
        let default = if i % 2 < nsides { i % 2 } else { 0 };
        if let Some(s) = &p.side {
            let idx = sides.iter().position(|n| n.eq_ignore_ascii_case(s));
            if idx.map(|x| x as i32) != Some(default) {
                o.push_str(&format!("player{i}.side {}\n", spell(s)));
            }
        }
        if p.team != 5 {
            o.push_str(&format!("player{i}.team {}\n", p.team));
        }
        if p.color != i {
            o.push_str(&format!("player{i}.color {}\n", p.color));
        }
        if r.game_type != 1 {
            if p.metal != 1000 {
                o.push_str(&format!("player{i}.metal {}\n", p.metal));
            }
            if p.energy != 1000 {
                o.push_str(&format!("player{i}.energy {}\n", p.energy));
            }
        }
    }
    o
}

fn read_match(c: &mut Caller<'_, Host>, a: u32) -> Result<MatchRecord, crate::wasm::Error> {
    if !host(c).mem.ok(a, 284) {
        return refuse(c, "StartMatch", "pointer argument 0 is outside the module memory");
    }
    let m = host(c).mem;
    let opt = |c: &mut Caller<'_, Host>, p: u32| -> Result<Option<String>, crate::wasm::Error> {
        if p == 0 {
            Ok(None)
        } else {
            Ok(Some(latin1(&rstr(c, "StartMatch", 0, p)?)))
        }
    };
    let i = |o: u32| m.r32(a + o) as i32;
    let mut r = MatchRecord {
        game_type: i(0),
        campaign: opt(c, m.r32(a + 4))?,
        map: opt(c, m.r32(a + 8))?,
        difficulty: i(12),
        commander_death: i(16),
        mapping: i(20),
        line_of_sight: i(24),
        los_type: i(28),
        start_positions: i(32),
        player_slots: i(36),
        local_player: i(40),
        players: Vec::new(),
        setup: String::new(),
    };
    for k in 0..10u32 {
        let q = a + 44 + 24 * k;
        let side = opt(c, m.r32(q + 4))?;
        r.players.push(MatchPlayer { controller: m.r32(q) as i32, side, team: m.r32(q + 8) as i32, color: m.r32(q + 12) as i32, metal: m.r32(q + 16) as i32, energy: m.r32(q + 20) as i32 });
    }
    Ok(r)
}

pub fn resolve(group: &str, name: &str) -> Option<Native> {
    Some(match (group, name) {
        ("sound", "Play") => |c, p, _| placed(c, p, "Play", "play", true),
        ("sound", "Loop") => |c, p, _| placed(c, p, "Loop", "loop", true),
        ("sound", "PlayFile") => |c, p, _| {
            let name = sound_name(c, "PlayFile", au32(p, 0))?;
            let vol = ai32(p, 1);
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} play_file {name} {vol} - - -"));
            Ok(())
        },
        ("sound", "Wav") => |c, p, _| plain(c, p, "Wav", "wav"),
        ("sound", "WavLoop") => |c, p, _| plain(c, p, "WavLoop", "wav_loop"),
        ("sound", "WavFile") => |c, p, _| plain(c, p, "WavFile", "wav_file"),
        ("sound", "StopAll") => |c, _, _| {
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} stop_all - - - - -"));
            Ok(())
        },
        ("sound", "StopStream") => |c, _, _| {
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} stop_stream - - - - -"));
            if let Some(m) = &mut s.music {
                m.cancel_narration();
            }
            Ok(())
        },
        // with no player, the gate's host (host-display.md, 4.8, "Music"): nothing plays; the fade's end comes on the frame clock
        ("music", "TrackCount") => |c, _, r| {
            let n = st(c).track_count.unwrap_or(0);
            ret_i32(r, n);
            Ok(())
        },
        ("music", "Playing") => |c, _, r| {
            let playing = st(c).music.as_mut().is_some_and(|m| m.playing());
            ret_i32(r, playing as i32);
            Ok(())
        },
        ("music", "SetCategory") => |c, p, _| {
            let (cat, fade) = (ai32(p, 0), ai32(p, 1));
            if !(0..=4).contains(&cat) {
                return refuse(c, "SetCategory", "a music category is outside 0 to 4");
            }
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} music_category {cat} {fade} - - -"));
            if let Some(m) = &mut s.music {
                m.set_category(cat, fade != 0);
            } else if fade != 0 {
                s.fade_end = Some(s.cur_frame + if cat == 0 { 159 } else { 38 });
            }
            Ok(())
        },
        ("music", "PlayTrack") => |c, p, _| {
            let k = ai32(p, 0);
            if k < 1 || k > st(c).track_count.unwrap_or(0) {
                return refuse(c, "PlayTrack", "a music track is outside 1 to TrackCount");
            }
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} music_track {k} - - - -"));
            if let Some(m) = &mut s.music {
                m.play_track(k);
            }
            Ok(())
        },
        ("music", "StartNarration") => |c, p, _| {
            let name = sound_name(c, "StartNarration", au32(p, 0))?;
            let path = String::from_utf8_lossy(&rstr(c, "StartNarration", 0, au32(p, 0))?).into_owned();
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} narration {name} - - - -"));
            if let Some(m) = &mut s.music {
                m.start_narration(&path);
            }
            Ok(())
        },
        ("music", "StopMusic") => |c, _, _| {
            let s = st(c);
            let t = s.cur_tick;
            s.fade_end = None;
            s.sound.push(format!("{t} music_stop - - - - -"));
            if let Some(m) = &mut s.music {
                m.stop();
            }
            Ok(())
        },
        ("music", "PauseMusic") => |c, _, _| {
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} music_pause - - - - -"));
            if let Some(m) = &mut s.music {
                m.pause();
            }
            Ok(())
        },
        ("music", "ResumeMusic") => |c, _, _| {
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} music_resume - - - - -"));
            if let Some(m) = &mut s.music {
                m.resume();
            }
            Ok(())
        },
        ("music", "SetMusicVolume") => |c, p, _| {
            let v = ai32(p, 0);
            if !(0..=64).contains(&v) {
                return refuse(c, "SetMusicVolume", "a music volume is outside 0 to 64");
            }
            let s = st(c);
            let t = s.cur_tick;
            s.sound.push(format!("{t} music_volume {v} - - - -"));
            if let Some(m) = &mut s.music {
                m.set_volume(v);
            }
            Ok(())
        },
        ("interface", "Scroll") => |c, p, _| {
            let s = st(c);
            let (t, x, z) = (ai32(p, 0), ai32(p, 1), ai32(p, 2));
            s.ui.push(format!("{t} scroll {x} {z}"));
            s.requests.push(Request::Scroll { tick: t, x, z });
            Ok(())
        },
        ("interface", "View") => |c, p, _| {
            let s = st(c);
            let (t, d) = (ai32(p, 0), ai32(p, 1));
            s.ui.push(format!("{t} view {d}"));
            s.requests.push(Request::View { tick: t, draws: d });
            Ok(())
        },
        ("interface", "Select") => |c, p, _| {
            let v = units(c, "Select", ai32(p, 0), au32(p, 1))?;
            let s = st(c);
            // the select of a pass's first frame carries the pass's first tick (4.10)
            let t = if s.cur_match_event == 1 && s.cur_steps > 1 { s.cur_tick - s.cur_steps + 1 } else { s.cur_tick };
            s.ui.push(format!("{t} select {}", list(&v)));
            s.requests.push(Request::Select(v));
            Ok(())
        },
        ("interface", "Group") => |c, p, _| {
            let v = units(c, "Group", ai32(p, 1), au32(p, 2))?;
            let s = st(c);
            let (t, n) = (s.cur_tick, ai32(p, 0));
            s.ui.push(format!("{t} group {n} {}", list(&v)));
            s.requests.push(Request::Group { n, units: v });
            Ok(())
        },
        ("interface", "Groupsel") => |c, p, _| {
            let v = units(c, "Groupsel", ai32(p, 1), au32(p, 2))?;
            let s = st(c);
            let (t, n) = (s.cur_tick, ai32(p, 0));
            s.ui.push(format!("{t} groupsel {n} {}", list(&v)));
            s.requests.push(Request::Groupsel { n, units: v });
            Ok(())
        },
        ("interface", "Pause") => |c, p, _| {
            st(c).requests.push(Request::Pause(ai32(p, 0) != 0));
            Ok(())
        },
        ("interface", "Console") => |c, p, _| {
            let line = rstr(c, "Console", 0, au32(p, 0))?;
            if line.first() == Some(&b'+') {
                st(c).requests.push(Request::Console(line));
            }
            Ok(())
        },
        ("interface", "Speed") => |c, p, _| {
            let sp = ai32(p, 0).clamp(1, 20);
            let s = st(c);
            let t = s.cur_tick;
            s.ui.push(format!("{t} speed {sp}"));
            s.requests.push(Request::Speed(sp));
            Ok(())
        },
        // `LeaveMatch` and `GraphicsRuntimeTooOld` (engine-play.md 4.9): only a live session acts on a leave (live.rs); the gate's host
        // does not end the match at one, and answers 1.
        // The platform's own graphics check is not made here.
        ("interface", "LeaveMatch") => |c, _, _| {
            let s = st(c);
            if s.match_loaded {
                s.requests.push(Request::LeaveMatch);
            }
            Ok(())
        },
        ("interface", "GraphicsRuntimeTooOld") => |_, _, r| {
            ret_i32(r, 1);
            Ok(())
        },
        ("interface", "RestoreSpeed") => |c, p, _| {
            st(c).requests.push(Request::RestoreSpeed(ai32(p, 0).clamp(1, 20)));
            Ok(())
        },
        ("interface", "StartMatch") => |c, p, r| {
            let mut rec = read_match(c, au32(p, 0))?;
            let s = st(c);
            let sides: Vec<String> = if s.sides.is_empty() { vec!["Arm".to_string(), "Core".to_string()] } else { s.sides.clone() };
            let refused = s.match_loaded || s.start_pending || basic_checks(&rec, &sides).is_some();
            rec.setup = setup_text(&rec, &sides);
            let accepted = !refused && match s.start_match_hook.as_mut() {
                Some(h) => h(&rec),
                None => true,
            };
            if accepted {
                s.start_pending = true;
                s.setup = Some(rec.setup.clone());
                s.requests.push(Request::StartMatch(rec));
            }
            ret_i32(r, if accepted { 0 } else { 1 });
            Ok(())
        },
        ("commands", "Send") => |c, p, _| {
            let (a, size) = (au32(p, 0), au32(p, 1));
            let len = host(c).mem.len();
            if a == 0 || !host(c).mem.ok(a, 1) {
                return refuse(c, "Send", "pointer argument 0 is outside the module memory");
            }
            if (a as u64) + (size as u64) > len as u64 {
                return refuse(c, "Send", "the event runs past the module memory");
            }
            let m = host(c).mem;
            if let Err(why) = send(st(c), &m.read(a, size as usize)) {
                return refuse(c, "Send", why);
            }
            Ok(())
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(controller: i32, i: i32) -> MatchPlayer {
        MatchPlayer { controller, side: Some(if i % 2 == 0 { "ARM" } else { "core" }.to_string()), team: 5, color: i, metal: 1000, energy: 1000 }
    }

    #[test]
    fn setup_of_a_skirmish() {
        let sides = vec!["Arm".to_string(), "Core".to_string()];
        let mut r = MatchRecord { game_type: 2, map: Some("Coast To Coast".into()), difficulty: 1, commander_death: 1, mapping: 1, line_of_sight: 1, los_type: 0, player_slots: 4, local_player: 0, ..Default::default() };
        for i in 0..10 {
            r.players.push(slot(if i == 0 { 2 } else if i == 1 { 1 } else { 0 }, i));
        }
        assert_eq!(setup_text(&r, &sides), "# bt-setup 1\nmap Coast To Coast\nlos_type 0\nplayer_slots 4\nplayer0.controller human\nplayer1.controller ai\n");
        r.players[1].side = Some("Arm".into());
        r.players[1].metal = 2000;
        r.start_positions = 1;
        r.local_player = 1;
        assert!(setup_text(&r, &sides).contains("player1.side Arm\nplayer1.metal 2000\n"));
        assert!(setup_text(&r, &sides).contains("start_positions random\nplayer_slots 4\nlocal_player 1\n"));
    }

    #[test]
    fn setup_of_a_campaign() {
        let sides = vec!["Arm".to_string(), "Core".to_string()];
        let mut r = MatchRecord { game_type: 1, campaign: Some("Arm Campaign".into()), map: Some("Canal Crossing".into()), difficulty: 1, player_slots: 10, ..Default::default() };
        for _ in 0..10 {
            r.players.push(MatchPlayer { controller: 0, ..Default::default() });
        }
        assert_eq!(setup_text(&r, &sides), "# bt-setup 1\ngame_type 1\ncampaign Arm Campaign\nmap Canal Crossing\n");
    }
}
