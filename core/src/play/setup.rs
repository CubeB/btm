//! The match setup of engine-play.md 4.2: the options and the player records, before the load.
use super::host::*;
use super::layout_gen as L;
use super::machine::*;
use super::scenario::{Scenario, SlotKeys};
use super::view::tables::DEFAULT_LIMIT;
use crate::wasm::AsContextMut;

/// One side of the game's side data.
#[derive(Clone, Debug, Default)]
pub struct Side {
    pub name: Vec<u8>,
    pub prefix: Vec<u8>,
    pub commander: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Setup {
    pub game_type: u32,
    pub player_count: u32,
    pub num_players: u32,
    pub local_player: u32,
    /// per slot: the game-record type (0 open, 1 human, 2 computer, 3 remote)
    pub types: [u8; 10],
    pub sides: Vec<Side>,
    pub slot_side: [u32; 10],
    pub slot_color: [u32; 10],
    pub slot_team: [u32; 10],
    pub slot_metal: [f32; 10],
    pub slot_energy: [f32; 10],
    pub start_random: bool,
    pub difficulty: u32,
    /// the record of the map's own name as the scenario spells it
    pub map: String,
    pub campaign: Option<String>,
    pub netgame_flags: u16,
    pub max_units: u32,
}

/// The block offset of the array of eleven `PlayerInfo` records and of the skirmish options, allocated once.
pub fn alloc_records<C: AsContextMut<Data = Host>>(c: &mut C) -> Result<(), String> {
    let h = host(c);
    let mut first = 0;
    for i in 0..11u32 {
        let a = h.sim_alloc(L::PlayerInfo::SIZE)?;
        if i == 0 {
            first = a;
        }
        h.mem.w32(h.game + L::Game::infos + 4 * i, h.off(a));
        h.mem.w32(h.game + L::Game::players + L::Player::SIZE * i + L::Player::info, h.off(a));
    }
    let _ = first;
    let o = h.sim_alloc(32 * 10)?;
    h.gw32(L::Game::options, h.off(o));
    Ok(())
}

/// Reads `gamedata\sidedata.tdf` into `Game.sideDefs` and returns the sides.
pub fn load_sides<C: AsContextMut<Data = Host>>(c: &mut C) -> Vec<Side> {
    let h = host(c);
    let data = match h.files.as_ref().map(|f| f.load(b"gamedata\\sidedata.tdf")) {
        Some(files::vfs::LoadOutcome::Data(d)) => d,
        _ => return Vec::new(),
    };
    let Ok(doc) = files::tdf::Document::parse(&data) else { return Vec::new() };
    let mut sides = Vec::new();
    // the sides are the sections SIDE0, SIDE1, ... up to the first one that is missing, at most 5
    for i in 0..5usize {
        let want = format!("SIDE{i}");
        let Some(sec) = doc.root().sections().find(|s| s.name().eq_ignore_ascii_case(want.as_bytes())) else { break };
        let get = |k: &str| sec.string_value(k, b"").0.to_vec();
        let side = Side { name: get("name"), prefix: get("nameprefix"), commander: get("commander") };
        let base = h.game + L::Game::sideDefs + L::SideDef::SIZE * i as u32;
        let put = |off: u32, n: usize, v: &[u8]| {
            let m = v.len().min(n - 1);
            h.mem.write(base + off, &v[..m]);
        };
        put(L::SideDef::name, 30, &side.name);
        put(L::SideDef::nameprefix, 4, &side.prefix);
        put(L::SideDef::commander, 32, &side.commander);
        sides.push(side);
    }
    h.gw32(L::Game::sides, sides.len() as u32);
    sides
}

fn put_name(h: &Host, p: u32, off: u32, text: &[u8]) {
    // the text and its terminator; the bytes after it are left as they were
    h.mem.write(p + off, text);
    h.mem.w8(p + off + text.len() as u32, 0);
}

/// Engine-play 4.2 items 1 to 9 for a scenario that starts in a match.
pub fn setup_match<C: AsContextMut<Data = Host>>(c: &mut C, sc: &Scenario, sides: Vec<Side>) -> Result<Setup, String> {
    let mut st = Setup { game_type: sc.game_type, sides, start_random: sc.start_random, difficulty: sc.difficulty, ..Default::default() };
    st.map = sc.map.clone().unwrap_or_default();
    st.campaign = sc.campaign.clone();
    // a campaign mission keeps the stock tables: its own `maxunits` is the mission's
    st.max_units = if sc.game_type == 1 { DEFAULT_LIMIT } else { sc.max_units };
    let highest = (0..10).filter(|i| sc.slots[*i].named).max();
    let count = match sc.player_slots {
        Some(n) => n.min(10),
        None => highest.map(|h| h as u32 + 1).unwrap_or(0),
    };
    st.player_count = count;
    // the players' controllers, sides, groups, colours and resources
    let mut num_players = 0;
    for i in 0..count as usize {
        let k = &sc.slots[i];
        let t = if k.named {
            match k.controller.as_deref() {
                Some("human") => 1,
                _ => 2,
            }
        } else {
            0
        };
        st.types[i] = t;
        if t != 0 {
            num_players += 1;
        }
        let nsides = st.sides.len().max(1) as u32;
        let def_side = if (i as u32 % 2) < nsides { i as u32 % 2 } else { 0 };
        let side = match &k.side {
            Some(name) => match st.sides.iter().position(|s| s.name.eq_ignore_ascii_case(name.as_bytes())) {
                Some(p) => p as u32,
                None => return Err(format!("testmode: the game has no side \"{name}\"")),
            },
            None => def_side,
        };
        st.slot_side[i] = side;
        st.slot_team[i] = k.team.map(|t| t as u32).unwrap_or(5);
        st.slot_color[i] = k.color.map(|t| t as u32).unwrap_or(i as u32);
        st.slot_metal[i] = k.metal.map(|v| v as f32).unwrap_or(1000.0);
        st.slot_energy[i] = k.energy.map(|v| v as f32).unwrap_or(1000.0);
        if k.remote {
            st.types[i] = 3;
        }
    }
    st.num_players = num_players;
    let h = host(c);
    // the options table
    let opt = h.blk(h.g32(L::Game::options));
    for i in 0..10u32 {
        let o = opt + 32 * i;
        h.mem.fill(o, 32, 0);
        if i < count {
            let ctrl = match st.types[i as usize] {
                0 => 0,
                1 | 3 => 1,
                _ => 2,
            };
            h.mem.w32(o, ctrl);
            h.mem.w32(o + 4, st.slot_side[i as usize]);
            h.mem.w32(o + 8, st.slot_color[i as usize]);
            h.mem.w32(o + 12, st.slot_team[i as usize]);
            h.mem.wf32(o + 16, st.slot_metal[i as usize]);
            h.mem.wf32(o + 20, st.slot_energy[i as usize]);
        }
    }
    // the player records: cleared but for the info link, named, with only themselves for allies
    for i in 0..11u32 {
        let p = h.game + L::Game::players + L::Player::SIZE * i;
        let info = h.mem.r32(p + L::Player::info);
        h.mem.fill(p, L::Player::SIZE as usize, 0);
        h.mem.w32(p + L::Player::info, info);
        put_name(h, p, L::Player::name, format!("Player {i} First").as_bytes());
        put_name(h, p, L::Player::fullName, format!("Player {i} Second").as_bytes());
        h.mem.w8(p + L::Player::allied + i, 1);
        h.mem.w8(p + L::Player::alliedBy + i, 1);
        h.mem.w32(p + L::Player::id, 0xffff_ffff);
        h.mem.w8(p + L::Player::index, 10);
        h.mem.w8(p + L::Player::alliance, 5);
    }
    // the player info records
    for i in 0..11u32 {
        let p = h.game + L::Game::players + L::Player::SIZE * i;
        let info = h.blk(h.mem.r32(p + L::Player::info));
        h.mem.fill(info, L::PlayerInfo::SIZE as usize, 0);
    }
    Ok(st)
}

/// Sets slot `i` up (players' `SetupPlayerSlot`, engine-play 4.2 item 5).
pub fn setup_slot(h: &Host, st: &Setup, i: usize) {
    let p = h.game + L::Game::players + L::Player::SIZE * i as u32;
    let t = st.types[i];
    let m = h.mem;
    for (off, _) in [(L::Player::allied, 0), (L::Player::alliedBy, 0), (L::Player::shareLos, 0), (L::Player::shareVision, 0), (L::Player::shareMapping, 0)] {
        m.fill(p + off, 11, 0);
    }
    m.w8(p + L::Player::type_, if t == 3 { 3 } else { t });
    m.w8(p + L::Player::allied + i as u32, 1);
    m.w8(p + L::Player::alliedBy + i as u32, 1);
    m.w32(p + L::Player::ai, 0);
    m.w8(p + L::Player::index, i as u8);
    m.w8(p + L::Player::rank, i as u8);
    m.w8(p + L::Player::startPos, i as u8);
    m.w32(p + L::Player::active, 1);
    m.w8(p + L::Player::alliance, 5);
    m.w32(p + L::Player::id, i as u32);
    m.w32(p + L::Player::lobbyDataSynced, 0);
    m.w8(p + L::Player::rejectReason, 0);
    if (t == 1 || t == 2) && st.game_type != 3 {
        let text: Vec<u8> = if t == 1 {
            b"Player".to_vec()
        } else if st.slot_side[i] == 0 {
            b"Arm".to_vec()
        } else {
            b"Core".to_vec()
        };
        put_name(h, p, L::Player::name, &text);
        put_name(h, p, L::Player::fullName, &text);
    }
}

/// The sides of a campaign mission the menus start, whose record names none (engine-play 4.2 item 8): slot 0, the human, has the side
/// `campaignside` names (exact case), slot 1 the other one; `ALL`, a missing key or an unknown name gives the human side 0.
pub fn menu_mission_sides(slots: &mut [SlotKeys], sides: &[Side], campaignside: Option<&[u8]>) {
    if slots[0].side.is_some() || slots[1].side.is_some() || sides.len() < 2 {
        return;
    }
    let human = campaignside.and_then(|n| sides.iter().position(|s| s.name == n)).filter(|p| *p < 2).unwrap_or(0);
    for (i, side) in [human, 1 - human].into_iter().enumerate() {
        slots[i].side = Some(String::from_utf8_lossy(&sides[side].name).into_owned());
    }
}

/// The names a scenario gives its players (`playerN.name`, a match between people names its players so), in the two fields the
/// setup gave "Player" or a side's name. Only a slot that is a human's or a computer's, and not in game type 3; a scenario with no
/// name key changes nothing.
pub fn put_player_names(h: &Host, sc: &Scenario, game_type: u32) {
    if game_type == 3 {
        return;
    }
    for (i, k) in sc.slots.iter().enumerate() {
        let Some(name) = k.name.as_deref().filter(|n| !n.is_empty()) else { continue };
        let p = h.game + L::Game::players + L::Player::SIZE * i as u32;
        if matches!(h.mem.r8(p + L::Player::type_), 1 | 2) {
            put_name(h, p, L::Player::name, name.as_bytes());
            put_name(h, p, L::Player::fullName, name.as_bytes());
        }
    }
}

/// The player record's fields that depend on the options, set for the slots below the count (items 5 and 6).
pub fn apply_players<C: AsContextMut<Data = Host>>(c: &mut C, st: &mut Setup, sc: &Scenario) {
    let h = host(c);
    let mut local = None;
    for i in 0..st.player_count as usize {
        let t = st.types[i];
        // an open slot is set up as type 0, with no colour or side taken
        setup_slot(h, st, i);
        let p = h.game + L::Game::players + L::Player::SIZE * i as u32;
        let info = h.blk(h.mem.r32(p + L::Player::info));
        if t != 0 {
            h.mem.w8(info + L::PlayerInfo::side, st.slot_side[i] as u8);
            h.mem.w8(info + L::PlayerInfo::color, st.slot_color[i] as u8);
        }
        if t == 1 {
            local = Some(i as u32);
        }
    }
    // the ally groups
    for i in 0..st.player_count as usize {
        if st.types[i] == 0 || st.slot_team[i] == 5 || st.game_type == 1 {
            continue;
        }
        let p = h.game + L::Game::players + L::Player::SIZE * i as u32;
        for k in 0..st.player_count as usize {
            if st.types[k] != 0 && st.slot_team[k] == st.slot_team[i] {
                h.mem.w8(p + L::Player::allied + k as u32, 1);
            }
        }
    }
    if st.game_type == 1 {
        // a campaign mission has two players
        st.num_players = 2;
        for i in 0..2usize {
            st.types[i] = if i == 0 { 1 } else { 2 };
            let p = h.game + L::Game::players + L::Player::SIZE * i as u32;
            let nsides = st.sides.len().max(1) as u32;
            let side = sc.slots[i].side.as_ref().and_then(|n| st.sides.iter().position(|s| s.name.eq_ignore_ascii_case(n.as_bytes())).map(|p| p as u32)).unwrap_or(if (i as u32 % 2) < nsides { i as u32 % 2 } else { 0 });
            st.slot_side[i] = side;
            st.slot_color[i] = sc.slots[i].color.map(|v| v as u32).unwrap_or(i as u32);
            setup_slot(h, st, i);
            h.mem.fill(p + L::Player::allied, 11, 0);
            h.mem.fill(p + L::Player::alliedBy, 11, 0);
            h.mem.w8(p + L::Player::allied + i as u32, 1);
            h.mem.w8(p + L::Player::alliedBy + i as u32, 1);
            let info = h.blk(h.mem.r32(p + L::Player::info));
            h.mem.w8(info + L::PlayerInfo::side, side as u8);
            h.mem.w8(info + L::PlayerInfo::color, st.slot_color[i] as u8);
        }
        for i in 2..10u32 {
            let p = h.game + L::Game::players + L::Player::SIZE * i;
            h.mem.w32(p + L::Player::active, 0);
            h.mem.w8(p + L::Player::type_, 0);
            h.mem.w8(p + L::Player::index, 10);
            h.mem.w32(p + L::Player::id, 0xffff_ffff);
        }
    }
    // the local player
    let lp = match sc.local_player {
        Some(l) => l,
        None => (0..st.player_count as usize).find(|i| st.types[*i] == 1).map(|i| i as u32).unwrap_or(0),
    };
    let _ = local;
    st.local_player = lp;
    h.gw8(L::Game::localPlayer, lp as u8);
    h.gw8(L::Game::playerIndex, lp as u8);
    h.mem.w16(h.game + L::Game::numPlayers, st.num_players as u16);
    h.gw32(L::Game::playerCount, st.player_count);
}

/// Game type 3 fills in the lobby state the game expects (engine-play 4.2 item 7): the slot table, and the host record of each named slot, which
/// holds the map, the host flag (the local player's slot), the settings and the slot's metal and energy (the start resources are those times 100: players' recording of `allied-victory` has storage bonuses of 100000 for the default 1000).
pub fn lobby_state(h: &Host, st: &Setup, sc: &Scenario, local: u32) {
    // diagnostic: a reading of the slot table that also numbers the players by it, on the scenarios whose index in the kit's list has bit 2 set
    let stem = std::path::Path::new(&sc.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ids_by_table = include_str!("scenario_names.txt").lines().position(|l| l == stem).is_some_and(|idx| idx % 8 >= 4);
    for i in 0..10u32 {
        let named = (i as usize) < st.player_count as usize && st.types[i as usize] != 0;
        h.gw32(L::Game::table_2c28 + 4 * i, if named { i + 1 } else { 0xffff_ffff });
        if false && ids_by_table {
            let p = h.game + L::Game::players + L::Player::SIZE * i;
            h.mem.w32(p + L::Player::id, if named { i + 1 } else { 0xffff_ffff });
        }
        if !named {
            continue;
        }
        let p = h.game + L::Game::players + L::Player::SIZE * i;
        let info = h.blk(h.mem.r32(p + L::Player::info));
        let name = st.map.as_bytes();
        let n = name.len().min(127);
        h.mem.write(info + L::PlayerInfo::map, &name[..n]);
        h.mem.w8(info + L::PlayerInfo::map + n as u32, 0);
        if i == local {
            let b = h.mem.r8(info + 151);
            h.mem.w8(info + 151, b | 1);
        }
        let mut b = (sc.mapping & 1) | (sc.line_of_sight & 1) << 1 | (sc.los_type & 1) << 2 | (sc.commander_death & 3) << 3;
        if !st.start_random {
            b |= 1 << 6;
        }
        h.mem.w8(info + 156, b as u8);
        h.mem.w16(info + L::PlayerInfo::maxUnits, st.max_units as u16);
        h.mem.w16(info + L::PlayerInfo::energy, st.slot_energy[i as usize] as u16);
        h.mem.w16(info + L::PlayerInfo::metal, st.slot_metal[i as usize] as u16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sides() -> Vec<Side> {
        ["Arm", "Core"].iter().map(|n| Side { name: n.as_bytes().to_vec(), ..Default::default() }).collect()
    }

    fn after(campaignside: Option<&[u8]>) -> (Option<String>, Option<String>) {
        let mut slots: [SlotKeys; 10] = Default::default();
        menu_mission_sides(&mut slots, &sides(), campaignside);
        (slots[0].side.clone(), slots[1].side.clone())
    }

    #[test]
    fn menu_mission_takes_the_human_side_from_the_campaign() {
        let s = |a: &str, b: &str| (Some(a.to_string()), Some(b.to_string()));
        assert_eq!(after(Some(b"Core")), s("Core", "Arm"));
        assert_eq!(after(Some(b"Arm")), s("Arm", "Core"));
        assert_eq!(after(Some(b"ALL")), s("Arm", "Core"));
        assert_eq!(after(Some(b"CORE")), s("Arm", "Core"));
        assert_eq!(after(None), s("Arm", "Core"));
    }

    #[test]
    fn menu_mission_keeps_sides_the_record_names() {
        let mut slots: [SlotKeys; 10] = Default::default();
        slots[0].side = Some("Arm".into());
        menu_mission_sides(&mut slots, &sides(), Some(b"Core"));
        assert_eq!((slots[0].side.as_deref(), slots[1].side.as_deref()), (Some("Arm"), None));
    }
}
