//! Where a match's `PlayerView` comes from. The host plays the module's loading frames and view frames; a `MatchSource` makes
//! the view. `fakesim::FakeSim` is the stand-in; a real simulation can implement the same trait.

use crate::vfs::Vfs;

/// One slot of the match setup (a `PresentationMatch` player record, or the default of `--match`).
#[derive(Clone, Debug, Default)]
pub struct PlayerSetup {
    /// 0 open, 1 computer, 2 human (`PresentationController`).
    pub controller: i32,
    /// The side's name as the menus spell it ("ARM", "CORE"); empty when only `side` is known.
    pub side_name: String,
    /// The side's index in gamedata/sidedata.tdf, or -1 when only the name is known.
    pub side: i32,
    pub team: i32,
    pub color: i32,
    pub metal: i32,
    pub energy: i32,
}

/// What a match starts with.
#[derive(Clone, Debug, Default)]
pub struct MatchSetup {
    /// The map's name, as the map file is named (`maps/<map>.tnt`).
    pub map: String,
    /// 1 campaign, 2 skirmish, 3 multiplayer (`PresentationGameType`).
    pub game_type: i32,
    pub difficulty: i32,
    pub commander_death: i32,
    pub mapping: i32,
    pub line_of_sight: i32,
    pub los_type: i32,
    /// 0 fixed, 1 random (`PresentationStartPositions`).
    pub start_positions: i32,
    /// One entry for each slot, open ones included; the slot number is the player number of the view.
    pub players: Vec<PlayerSetup>,
    /// The slot of the player on this machine: the viewer and the controller.
    pub local_player: usize,
}

/// The game's files by name (loose files first, then the archives), as the module sees them.
pub struct GameFiles<'a> {
    vfs: &'a mut Vfs,
}

impl<'a> GameFiles<'a> {
    pub fn new(vfs: &'a mut Vfs) -> GameFiles<'a> {
        GameFiles { vfs }
    }
    /// The bytes of a file, `/` or `\` between the names, any case.
    pub fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        self.vfs.read(name)
    }
    /// The names of the files directly in a directory.
    pub fn list(&mut self, dir: &str) -> Vec<String> {
        self.vfs.list_files(dir)
    }
}

pub trait MatchSource {
    /// Called once when a match starts; map name and player setup.
    fn start(&mut self, setup: &MatchSetup, game: &mut GameFiles) -> Result<(), String>;
    /// Advance the simulation by `steps` ticks, applying the queued command payloads first (each is a `commands.Send` payload:
    /// the kind in the first word).
    fn step(&mut self, steps: u32, commands: &[Vec<u8>], mem: &mut [u8]);
    /// Write the PlayerView for `viewer` at 0x14100000 in `mem`; returns the current tick and whether the match ended.
    fn write_view(&mut self, viewer: u32, mem: &mut [u8]) -> (u32, bool);
    /// The sim events recorded since the last call, each a 32-byte record of docs/sim-events.md (kind u16, flags u16, tick
    /// u32, six u32 arguments), continuation records included. None by default.
    fn events(&mut self) -> Vec<[u8; 32]> {
        Vec::new()
    }
}
