use super::engine_slots::engine_slots;
use super::host::Host;
use super::routes::Module;
use super::machine::*;
use crate::wasm::{AsContextMut, Val};

use super::layout_gen as L;

engine_slots! {
    (Players, "SetupPlayerSlot", setup_player_slot),
    (Players, "InitPlayerResources", init_player_resources_slot),
    (Players, "UpdateBlink", update_blink),
    (Players, "RebuildAIFeatureCells", rebuild_ai_feature_cells),
}

/// The record of `SkirmishOption` (the table `Game.options` points at, a block offset): ten records of 32 bytes.
pub mod opt {
    pub const SIZE: u32 = 32;
    pub const CONTROLLER: u32 = 0; // u32: 0 open, 1 human, 2 computer
    pub const SIDE: u32 = 4; // i32
    pub const COLOR: u32 = 8; // i32
    pub const TEAM: u32 = 12; // i32, 5 none
    pub const METAL: u32 = 16; // f32
    pub const ENERGY: u32 = 20; // f32
}

fn player_addr(h: &Host, i: u32) -> u32 {
    h.game + L::Game::players + L::Player::SIZE * i
}

/// The game type: `Mission.type` of the record `Game.net` points at (0 without one).
fn game_type(h: &Host) -> u32 {
    let net = h.g32(L::Game::net);
    if net == 0 {
        0
    } else {
        h.mem.r32(h.blk(net) + L::Mission::type_)
    }
}

/// The address of option record `i`, or 0 when `Game.options` is null.
fn opt_addr(h: &Host, i: u32) -> u32 {
    let o = h.g32(L::Game::options);
    if o == 0 {
        0
    } else {
        h.blk(o) + opt::SIZE * i
    }
}

/// The text of a name field: `text`, a terminator, and the bytes after it left as they were.
fn put_text(h: &Host, field: u32, text: &str) {
    h.mem.write(field, text.as_bytes());
    h.mem.w8(field + text.len() as u32, 0);
}

/// `players.SetupPlayerSlot(player, type)` (engine-play.md 4.2, item 5).
pub fn setup_player<C: AsContextMut<Data = Host>>(c: &mut C, player: i32, ty: i32) {
    if !(0..=10).contains(&player) {
        return;
    }
    let side = side_of(host(c), player as u32);
    setup_player_of_side(c, player as u32, ty, side);
}

fn setup_player_of_side<C: AsContextMut<Data = Host>>(c: &mut C, i: u32, ty: i32, side: i32) {
    let h = host(c);
    let p = player_addr(h, i);
    for f in [L::Player::allied, L::Player::alliedBy, L::Player::shareLos, L::Player::shareVision, L::Player::shareMapping] {
        h.mem.fill(p + f, 11, 0);
    }
    h.mem.w8(p + L::Player::type_, ty as u8);
    h.mem.w8(p + L::Player::allied + i, 1);
    h.mem.w8(p + L::Player::alliedBy + i, 1);
    h.mem.w32(p + L::Player::ai, 0);
    h.mem.w8(p + L::Player::index, i as u8);
    h.mem.w8(p + L::Player::rank, i as u8);
    h.mem.w8(p + L::Player::startPos, i as u8);
    h.mem.w32(p + L::Player::active, 1);
    h.mem.w8(p + L::Player::alliance, 5);
    h.mem.w32(p + L::Player::id, i);
    h.mem.w32(p + L::Player::lobbyDataSynced, 0);
    h.mem.w8(p + L::Player::rejectReason, 0);
    let gt = game_type(h);
    if (ty == 1 || ty == 2) && (gt == 1 || gt == 2) {
        let text = match (ty, side) {
            (1, _) => "Player",
            (_, 0) => "Arm",
            _ => "Core",
        };
        put_text(h, p + L::Player::name, text);
        put_text(h, p + L::Player::fullName, text);
    }
}

/// The slot's side: the options' entry, else the side of its `info` record.
fn side_of(h: &Host, i: u32) -> i32 {
    let o = opt_addr(h, i);
    if o != 0 {
        return h.mem.r32(o + opt::SIDE) as i32;
    }
    let info = h.mem.r32(player_addr(h, i) + L::Player::info);
    if info == 0 {
        0
    } else {
        h.mem.r8(h.blk(info) + L::PlayerInfo::side) as i32
    }
}

fn setup_player_slot<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    setup_player(c, ai32(a, 0), ai32(a, 1) as i8 as i32);
    Ok(())
}

/// Clears the eleven records except the `info` link and gives them their set-up texts (item 5, first sentence).
pub fn reset_player_records<C: AsContextMut<Data = Host>>(c: &mut C) {
    let h = host(c);
    for i in 0..11u32 {
        let p = player_addr(h, i);
        let info = h.mem.r32(p + L::Player::info);
        h.mem.fill(p, L::Player::SIZE as usize, 0);
        h.mem.w32(p + L::Player::info, info);
        // every slot's info starts with the colour of its number (the stored views show it for the slots nobody takes)
        if info != 0 && i < 10 {
            h.mem.w8(h.blk(info) + L::PlayerInfo::color, i as u8);
        }
        put_text(h, p + L::Player::name, &format!("Player {} First", i));
        put_text(h, p + L::Player::fullName, &format!("Player {} Second", i));
        h.mem.w8(p + L::Player::allied + i, 1);
        h.mem.w8(p + L::Player::alliedBy + i, 1);
        h.mem.w32(p + L::Player::id, u32::MAX);
        h.mem.w8(p + L::Player::index, 10);
        h.mem.w8(p + L::Player::alliance, 5);
    }
}

/// The match setup's player records (engine-play.md 4.2, items 1 to 8, from the options table `Game.options` the setup has filled):
/// `count` is the player count, `local_player` the scenario's `local_player`, `remote` a bit mask of the slots marked remote,
/// `mission` the side and colour of a campaign mission's two slots, which the options hold only for slots below the count.
/// Writes the records, `Game.numPlayers`, `Game.playerCount`, `Game.localPlayer` and `Game.playerIndex`.
/// The color and side of a human or computer slot go to its `info` record when it has one (`PlayerInfo.side`, `.color`).
/// Diagnostic: 1 open slots below the count inactive, 2 with index 10 and id -1, 3 both.
pub static OPEN_MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn setup_players_from_options<C: AsContextMut<Data = Host>>(c: &mut C, count: u32, local_player: Option<u8>, remote: u16, mission: [(u32, u32); 2]) {
    reset_player_records(c);
    let gt = game_type(host(c));
    let count = count.min(10);
    let slots = if gt == 1 { count.min(2) } else { count };
    let ctrl = |h: &Host, i: u32| -> u32 {
        let o = opt_addr(h, i);
        if o == 0 { 0 } else { h.mem.r32(o + opt::CONTROLLER) }
    };
    let put_info = |h: &Host, i: u32, ty: u32, side: u32, color: u32| {
        let info = h.mem.r32(player_addr(h, i) + L::Player::info);
        if info != 0 {
            let ia = h.blk(info);
            h.mem.w8(ia + L::PlayerInfo::side, side as u8);
            h.mem.w8(ia + L::PlayerInfo::color, color as u8);
            // the kind of player: 1 for a human (`econworld.PlayerInfo.human` reads it), 2 for a computer player
            h.mem.w8(ia + L::PlayerInfo::kind, if ty == 1 { 1 } else { 2 });
        }
    };
    let mut local_human: Option<u32> = None;
    let mut named = 0u32;
    for i in 0..slots {
        let k = ctrl(host(c), i);
        if k != 0 {
            named += 1;
        }
        let ty = match k { 1 => 1, 2 => 2, _ => 0 };
        if ty != 0 {
            // a human or computer slot takes its color and side from the options
            let h = host(c);
            let o = opt_addr(h, i);
            put_info(h, i, ty as u32, h.mem.r32(o + opt::SIDE), h.mem.r32(o + opt::COLOR));
        }
        setup_player(c, i as i32, ty);
        if k == 1 {
            if local_human.is_none() && remote & (1 << i) == 0 {
                local_human = Some(i);
            }
        }
    }
    let h = host(c);
    if gt != 1 {
        for i in 0..slots {
            if ctrl(h, i) == 0 {
                continue;
            }
            let team = h.mem.r32(opt_addr(h, i) + opt::TEAM) as i32;
            if team == 5 {
                continue;
            }
            let p = player_addr(h, i);
            for k in 0..slots {
                if ctrl(h, k) != 0 && h.mem.r32(opt_addr(h, k) + opt::TEAM) as i32 == team {
                    h.mem.w8(p + L::Player::allied + k, 1);
                }
            }
        }
    }
    if gt == 3 {
        for i in 0..10u32 {
            for k in 0..10u32 {
                if h.mem.r8(player_addr(h, k) + L::Player::allied + i) != 0 {
                    h.mem.w8(player_addr(h, i) + L::Player::alliedBy + k, 1);
                }
            }
        }
    }
    let mut num = named;
    if gt == 1 {
        // item 8: two players, slot 0 a human, slot 1 a computer, whatever the scenario says
        num = 2;
        for (i, (side, color)) in (0u32..).zip(mission) {
            let ty = i + 1;
            put_info(host(c), i, ty, side, color);
            setup_player_of_side(c, i, ty as i32, side as i32);
        }
    }
    let h = host(c);
    for i in 0..10u32 {
        if remote & (1 << i) != 0 && i < slots {
            h.mem.w8(player_addr(h, i) + L::Player::type_, 3);
        }
    }
    // diagnostic: a reading of the open slots below the count, tried on one scenario each
    let mode = OPEN_MODE.load(std::sync::atomic::Ordering::Relaxed);
    if mode != 0 {
        for i in 0..slots {
            if ctrl(h, i) != 0 {
                continue;
            }
            let p = player_addr(h, i);
            if mode == 1 || mode == 3 {
                h.mem.w32(p + L::Player::active, 0);
            }
            if mode == 2 || mode == 3 {
                h.mem.w8(p + L::Player::index, 10);
                h.mem.w32(p + L::Player::id, 0xffff_ffff);
            }
        }
    }
    let lp = local_player.map(|v| v as u32).or(local_human).unwrap_or(0);
    h.gw16(L::Game::numPlayers, num as u16);
    h.gw32(L::Game::playerCount, count);
    h.gw8(L::Game::localPlayer, lp as u8);
    h.gw8(L::Game::playerIndex, lp as u8);
}

fn init_player_resources_slot<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    init_player_resources(c);
    Ok(())
}

/// `players.InitPlayerResources()`: every slot 0 to 9 gets its resources by the game type (engine-play.md 4.3, Q2, Q3).
/// The match load runs it twice in game type 2 (after the commanders and after the seal) and once in the others.
pub fn init_player_resources<C: AsContextMut<Data = Host>>(c: &mut C) {
    let h = host(c);
    let gt = game_type(h);
    let mission = h.blk(h.g32(L::Game::net));
    // the host slot's info for game type 3
    let mut host_info = 0u32;
    if gt == 3 {
        for i in 0..10u32 {
            let info = h.mem.r32(player_addr(h, i) + L::Player::info);
            if info != 0 && h.mem.r16(h.blk(info) + L::PlayerInfo::host) & 1 != 0 {
                host_info = h.blk(info);
                break;
            }
        }
    }
    for i in 0..10u32 {
        let p = player_addr(h, i);
        match gt {
            1 => {
                let metal = h.mem.rf32(mission + L::Mission::startMetal + 4 * i);
                let energy = h.mem.rf32(mission + L::Mission::startEnergy + 4 * i);
                h.mem.wf32(p + L::Player::metal, metal);
                h.mem.wf32(p + L::Player::energy, energy);
                h.mem.wf32(p + L::Player::metalStorageBonus, if metal < 200.0 { 200.0 } else { metal });
                h.mem.wf32(p + L::Player::energyStorageBonus, if energy < 200.0 { 200.0 } else { energy });
                let f = h.mem.r16(p + L::Player::flags);
                h.mem.w16(p + L::Player::flags, f | 1);
            }
            2 => {
                let o = opt_addr(h, i);
                if o != 0 {
                    h.mem.wf32(p + L::Player::metal, h.mem.rf32(o + opt::METAL));
                    h.mem.wf32(p + L::Player::energy, h.mem.rf32(o + opt::ENERGY));
                }
            }
            3 => {
                let (m, e) = if host_info == 0 {
                    (0, 0)
                } else {
                    (h.mem.r16(host_info + L::PlayerInfo::metal) as u32, h.mem.r16(host_info + L::PlayerInfo::energy) as u32)
                };
                h.mem.wf32(p + L::Player::metal, (m * 100) as f32);
                h.mem.wf32(p + L::Player::energy, (e * 100) as f32);
            }
            _ => {}
        }
    }
}

/// `players.UpdateBlink()`: steps the blink of the player markers, which only the display reads. The module's own blink fields are
/// presentation state outside the judged state, so there is nothing to write (docs/replay-format.md: "UpdateBlink is not recorded").
fn update_blink<C: AsContextMut<Data = Host>>(_c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    Ok(())
}

/// `players.RebuildAIFeatureCells()`: for each slot 0 to 9 whose `ai` is not 0, in slot order, `ai.RebuildFeatureCells(slot)`.
fn rebuild_ai_feature_cells<C: AsContextMut<Data = Host>>(c: &mut C, _a: &[Val], _r: &mut [Val]) -> Result<(), crate::wasm::Error> {
    for i in 0..10u32 {
        let h = host(c);
        if h.mem.r32(player_addr(h, i) + L::Player::ai) != 0 {
            call_void(c, Module::Ai, "RebuildFeatureCells", &[i as i32])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::host::{BLOCK_BASE, ModInfo};
    use crate::play::mem::Mem;
    use std::collections::HashMap;
    use crate::wasm::{Engine, Store};

    fn mod_info(m: Module) -> ModInfo {
        ModInfo {
            name: m.name().to_string(), module: m, data_base: 0, table_base: 0, exports: vec![], data_words: vec![],
            instance: None, funcs: HashMap::new(), region: 0, publishes: HashMap::new(), fuel_set: None, on_stack: 0, handles: 0,
        }
    }

    fn fixture(mem: &mut Vec<u8>, game_type: u32) -> Store<Host> {
        let mut h = Host::new(Mem::new(mem.as_mut_ptr(), mem.len()));
        h.mods = [Module::Engine, Module::Economy, Module::Units].iter().map(|m| mod_info(*m)).collect();
        h.game = BLOCK_BASE + 0x1000;
        h.sim = (h.game + L::Game::SIZE + 15) & !15;
        h.alloc_top = (h.sim + L::SimGlobals::SIZE + 15) & !15;
        let m = sim_alloc(c, L::Mission::SIZE).unwrap();
        h.mem.w32(m + L::Mission::type_, game_type);
        h.gw32(L::Game::net, h.off(m));
        let o = sim_alloc(c, 10 * opt::SIZE).unwrap();
        h.gw32(L::Game::options, h.off(o));
        Store::new(&Engine::default(), h)
    }

    fn set_opt(h: &Host, i: u32, ctrl: u32, side: i32, color: i32, team: i32, metal: f32, energy: f32) {
        let o = opt_addr(h, i);
        h.mem.w32(o + opt::CONTROLLER, ctrl);
        h.mem.w32(o + opt::SIDE, side as u32);
        h.mem.w32(o + opt::COLOR, color as u32);
        h.mem.w32(o + opt::TEAM, team as u32);
        h.mem.wf32(o + opt::METAL, metal);
        h.mem.wf32(o + opt::ENERGY, energy);
    }

    fn text(h: &Host, i: u32, f: u32) -> Vec<u8> {
        h.mem.read(player_addr(h, i) + f, 30)
    }

    #[test]
    fn skirmish_setup() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem, 2);
        let h = st.data_mut();
        for i in 0..11 {
            let info = sim_alloc(c, L::PlayerInfo::SIZE).unwrap();
            h.mem.w32(player_addr(h, i) + L::Player::info, h.off(info));
        }
        set_opt(h, 0, 1, 0, 0, 0, 1000.0, 1000.0);
        set_opt(h, 1, 2, 1, 1, 0, 500.0, 600.0);
        set_opt(h, 2, 0, 0, 2, 5, 1000.0, 1000.0);
        set_opt(h, 3, 2, 0, 3, 5, 1000.0, 1000.0);
        let info1 = h.mem.r32(player_addr(h, 1) + L::Player::info);
        setup_players_from_options(&mut st, 4, None, 0, [(0, 0); 2]);
        let h = st.data_mut();
        assert_eq!(h.g16(L::Game::numPlayers), 3);
        assert_eq!(h.g32(L::Game::playerCount), 4);
        assert_eq!((h.g8(L::Game::localPlayer), h.g8(L::Game::playerIndex)), (0, 0));
        let p = |i, f| h.mem.r8(player_addr(h, i) + f);
        assert_eq!((p(0, L::Player::type_), p(1, L::Player::type_), p(2, L::Player::type_), p(4, L::Player::type_)), (1, 2, 0, 0));
        assert_eq!(h.mem.r32(player_addr(h, 1) + L::Player::active), 1);
        assert_eq!(h.mem.r32(player_addr(h, 4) + L::Player::active), 0);
        assert_eq!(h.mem.r32(player_addr(h, 4) + L::Player::id), u32::MAX);
        assert_eq!(p(4, L::Player::index), 10);
        assert_eq!(p(1, L::Player::index), 1);
        assert_eq!(p(2, L::Player::alliance), 5);
        // names: text, terminator, then the bytes of "Player <i> First" past it (Q4)
        let n0 = text(h, 0, L::Player::name);
        let mut want = b"Player 0 First".to_vec();
        want[6] = 0;
        assert_eq!(&n0[..14], &want[..]);
        assert!(n0[14..].iter().all(|b| *b == 0));
        let n1 = text(h, 1, L::Player::fullName);
        let mut want = b"Player 1 Second".to_vec();
        want[..4].copy_from_slice(b"Core");
        want[4] = 0;
        assert_eq!(&n1[..15], &want[..]);
        assert_eq!(&text(h, 2, L::Player::name)[..16], b"Player 2 First\0\0");
        assert_eq!(&text(h, 10, L::Player::fullName)[..16], b"Player 10 Second");
        // allies: 0 and 1 are team 0
        assert_eq!(h.mem.read(player_addr(h, 0) + L::Player::allied, 11), vec![1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.mem.read(player_addr(h, 0) + L::Player::alliedBy, 11), vec![1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(h.mem.read(player_addr(h, 3) + L::Player::allied, 11), vec![0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
        // side and color of slot 1 went to its info record
        assert_eq!(h.mem.r8(h.blk(info1) + L::PlayerInfo::side), 1);
        assert_eq!(h.mem.r8(h.blk(info1) + L::PlayerInfo::color), 1);
        // resources: the options' values for all ten slots (Q3: open slot below the count too)
        init_player_resources(&mut st);
        let h = st.data_mut();
        assert_eq!(h.mem.rf32(player_addr(h, 1) + L::Player::metal), 500.0);
        assert_eq!(h.mem.rf32(player_addr(h, 1) + L::Player::energy), 600.0);
        assert_eq!(h.mem.rf32(player_addr(h, 2) + L::Player::metal), 1000.0);
        assert_eq!(h.mem.rf32(player_addr(h, 7) + L::Player::metal), 0.0);
    }

    #[test]
    fn local_player_and_remote() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem, 3);
        let h = st.data_mut();
        set_opt(h, 0, 1, 0, 0, 1, 1000.0, 1000.0);
        set_opt(h, 1, 1, 1, 1, 1, 1000.0, 1000.0);
        set_opt(h, 2, 1, 0, 2, 5, 1000.0, 1000.0);
        setup_players_from_options(&mut st, 3, None, 0b001, [(0, 0); 2]);
        let h = st.data_mut();
        // slot 0 is remote: the lowest human slot that is not remote is 1
        assert_eq!(h.g8(L::Game::localPlayer), 1);
        assert_eq!(h.mem.r8(player_addr(h, 0) + L::Player::type_), 3);
        // game type 3 keeps the default texts and mirrors the two arrays
        assert_eq!(&text(h, 1, L::Player::name)[..14], b"Player 1 First");
        assert_eq!(h.mem.r8(player_addr(h, 0) + L::Player::alliedBy + 1), 1);
        assert_eq!(h.mem.r8(player_addr(h, 2) + L::Player::alliedBy + 0), 0);
        setup_players_from_options(&mut st, 3, Some(2), 0, [(0, 0); 2]);
        assert_eq!(st.data_mut().g8(L::Game::localPlayer), 2);
    }

    #[test]
    fn mission_and_host_resources() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem, 1);
        let h = st.data_mut();
        let m = h.blk(h.g32(L::Game::net));
        h.mem.wf32(m + L::Mission::startMetal, 150.0);
        h.mem.wf32(m + L::Mission::startEnergy, 4000.0);
        h.mem.wf32(m + L::Mission::startMetal + 4, 700.0);
        init_player_resources(&mut st);
        let h = st.data_mut();
        let p0 = player_addr(h, 0);
        assert_eq!(h.mem.rf32(p0 + L::Player::metal), 150.0);
        assert_eq!(h.mem.rf32(p0 + L::Player::metalStorageBonus), 200.0);
        assert_eq!(h.mem.rf32(p0 + L::Player::energyStorageBonus), 4000.0);
        assert_eq!(h.mem.r16(p0 + L::Player::flags) & 1, 1);
        assert_eq!(h.mem.rf32(player_addr(h, 1) + L::Player::metalStorageBonus), 700.0);
        // game type 3: the host slot's info times 100
        h.mem.w32(m + L::Mission::type_, 3);
        let info = sim_alloc(c, L::PlayerInfo::SIZE).unwrap();
        h.mem.w16(info + L::PlayerInfo::host, 1);
        h.mem.w16(info + L::PlayerInfo::metal, 12);
        h.mem.w16(info + L::PlayerInfo::energy, 34);
        h.mem.w32(player_addr(h, 4) + L::Player::info, h.off(info));
        init_player_resources(&mut st);
        let h = st.data_mut();
        assert_eq!(h.mem.rf32(player_addr(h, 9) + L::Player::metal), 1200.0);
        assert_eq!(h.mem.rf32(player_addr(h, 0) + L::Player::energy), 3400.0);
    }

    #[test]
    fn menu_mission_setup() {
        use crate::play::{scenario, setup};
        // the menus' record has no slot and a player count of 0 (presentation-frontend 4.B.9)
        // a mod's side name need not be UTF-8
        for (campaignside, core, human) in [(&b"Arm"[..], &b"Core"[..], 0u8), (b"Core", b"Core", 1), (b"Arm", b"Cor\xe9", 0)] {
            let mut mem = vec![0u8; 0x1800_0000];
            let mut st = fixture(&mut mem, 1);
            let h = st.data_mut();
            for i in 0..11 {
                let info = sim_alloc(c, L::PlayerInfo::SIZE).unwrap();
                h.mem.w32(player_addr(h, i) + L::Player::info, h.off(info));
            }
            let mut sc = scenario::parse("mission", "ticks 1\ngame_type 1\ncampaign C\nmap M\n").unwrap();
            sc.player_slots = Some(0);
            let sides: Vec<setup::Side> = [b"Arm", core].iter().map(|n| setup::Side { name: n.to_vec(), ..Default::default() }).collect();
            setup::menu_mission_sides(&mut sc.slots, &sides, Some(campaignside));
            let s = setup::setup_match(&mut st, &sc, sides).unwrap();
            let mission = [0, 1].map(|i| (s.slot_side[i], s.slot_color[i]));
            setup_players_from_options(&mut st, s.player_count, None, 0, mission);
            let h = st.data_mut();
            let info = |i: u32| {
                let a = h.blk(h.mem.r32(player_addr(h, i) + L::Player::info));
                (h.mem.r8(a + L::PlayerInfo::side), h.mem.r8(a + L::PlayerInfo::color))
            };
            assert_eq!((info(0), info(1)), ((human, 0), (1 - human, 1)));
            let computer = if human == 0 { &b"Core\0"[..] } else { b"Arm\0" };
            assert_eq!(&text(h, 1, L::Player::name)[..computer.len()], computer);
            // the options of a slot at or above the count stay 0
            assert_eq!(h.mem.read(opt_addr(h, 1), opt::SIZE as usize), vec![0; opt::SIZE as usize]);
        }
    }

    #[test]
    fn campaign_setup() {
        let mut mem = vec![0u8; 0x1800_0000];
        let mut st = fixture(&mut mem, 1);
        let h = st.data_mut();
        set_opt(h, 0, 1, 0, 0, 0, 0.0, 0.0);
        set_opt(h, 1, 1, 1, 1, 0, 0.0, 0.0); // a "human" slot 1 is a computer in a campaign
        set_opt(h, 2, 2, 0, 2, 0, 0.0, 0.0);
        setup_players_from_options(&mut st, 3, None, 0, [(0, 0), (1, 1)]);
        let h = st.data_mut();
        assert_eq!(h.g16(L::Game::numPlayers), 2);
        assert_eq!(h.mem.r8(player_addr(h, 1) + L::Player::type_), 2);
        assert_eq!(h.mem.r8(player_addr(h, 2) + L::Player::type_), 0);
        assert_eq!(h.mem.r32(player_addr(h, 2) + L::Player::active), 0);
        assert_eq!(h.mem.read(player_addr(h, 1) + L::Player::allied, 11), vec![0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&text(h, 1, L::Player::name)[..5], b"Core\0");
    }
}
