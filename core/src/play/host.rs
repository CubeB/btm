//! The state the core keeps beside the modules: the host data of the wasmi store.
use super::mem::Mem;
use super::routes::{Built, Module, RouteCtx};
use super::layout_gen as L;
use crate::engine as eng;
use std::collections::{HashMap, VecDeque};
use crate::wasm::{Func, Instance};

pub const SCRATCH_BASE: u32 = 720896;
pub const SCRATCH_SIZE: u32 = 327680;
pub const BLOCK_BASE: u32 = 1048576;
pub const BLOCK_MAX: u32 = 268435456;
pub const LOAD_BASE: u32 = 269484032;
pub const LOAD_SIZE: u32 = 67108864;
pub const VIEW_BASE: u32 = 336592896;
pub const VIEW_SIZE: u32 = 17432576;
pub const PRES_BASE: u32 = 354025472;
pub const PRES_SIZE: u32 = 67108864;
pub const MEMORY_PAGES: u32 = 6426;
/// The load data's second region, the btm host's own (the manifest has none): it starts at the end of the manifest's memory, and
/// `LoadAlloc` takes from it once the first region is full. The stock data fills about a third of the first region; a game directory
/// with many added units, features or weapons can fill the whole of it (btm#181). The stored scenarios never reach this region.
pub const LOAD_MORE_BASE: u32 = MEMORY_PAGES * 65536;
pub const LOAD_MORE_SIZE: u32 = 256 << 20;
/// The pages of the memory the host makes: the manifest's and the room the mod region starts after.
pub const HOST_PAGES: u32 = MEMORY_PAGES + LOAD_MORE_SIZE / 65536;

/// True when `a` is an address of the load data.
pub fn in_load_region(a: u32) -> bool {
    (LOAD_BASE..LOAD_BASE + LOAD_SIZE).contains(&a)
}
/// The word the host keeps the game record's address in, for the unit walk of `fastimports.rs`: below every module's window, above the hook
/// words' zero area, written by nothing else.
pub const GAME_WORD: u32 = HOOK_ZERO_AREA + 64;
/// The 64 zero bytes `g_hookWords` points at with the base set (`specs/mods.md`, section 3.1): below every module's window,
/// outside the block, written by nothing.
pub const HOOK_ZERO_AREA: u32 = 65536;
pub const ARENA_SIZE: u32 = 2 << 20;
pub const INBOX_CAP: usize = 1024;
pub const CALL_CAP: usize = 16;

/// What the manifest says of a module.
pub struct ModInfo {
    pub name: String,
    pub module: Module,
    pub data_base: u32,
    pub table_base: u32,
    pub exports: Vec<String>,
    pub data_words: Vec<(String, u32)>,
    pub instance: Option<Instance>,
    pub funcs: HashMap<String, Func>,
    pub region: u32,
    pub publishes: HashMap<u32, u32>,
    pub fuel_set: Option<Func>,
    pub on_stack: u32,
    /// The handle table of the outermost call: labels are plain counters, 1 to 32.
    pub handles: u32,
}

/// A TDF file the services hold for a module.
pub struct TdfEntry {
    pub doc: files::tdf::Document,
    /// Path of the section for each record handle: a record is the document root (empty path) or a section path.
    pub records: Vec<Vec<usize>>,
}

pub struct Search {
    pub entries: Vec<files::vfs::FindEntry>,
    pub next: usize,
}

pub struct Host {
    /// `scripts.GetSweetSpot` answers by unit, and the key of the state each unit's model was last posed from (machine.rs, `sweet_spot`).
    pub sweet_memo: HashMap<u32, (u64, [u8; 12])>,
    pub pose_key: HashMap<u32, u64>,
    pub pose_epoch: u64,
    pub sweet_hits: u64,
    pub sweet_calls: u64,
    /// A unit script of a mod set's data, or a replacement scripts module, can make a sweet-spot query depend on more than the
    /// memo's key (a random draw, another unit), so then every query runs its script.
    pub sweet_memo_off: bool,
    /// The loaded model-texture GAF files (their base addresses), in the order a face's texture is searched.
    pub tex_gafs: Vec<u32>,
    pub mem: Mem,
    pub mods: Vec<ModInfo>,
    /// The slots of the modules by Module index, as a call needs them (machine.rs, `Slot`); empty until the modules are loaded.
    pub slots: Vec<super::machine::Slots>,
    pub game: u32,
    pub sim: u32,
    pub fatal: Option<String>,
    pub tick: u32,
    pub in_tick: bool,
    /// The block's size: the word at 0x18 of its head, which the module reads (`docs/module-abi.md`, section 19).
    pub block_size: u32,
    /// `engine_host.TestMode`: 1 in a test-mode run, 0 in a live one.
    pub test_mode: bool,
    /// The block offsets of the queue and the arena `start_block` made, which a match of the default unit limit uses.
    pub queue_stock: u32,
    pub arena_stock: u32,
    /// Where the areas of a match above the default unit limit start (`view/tables.rs`); the end of the second region when it has none.
    pub far_base: u32,
    // inboxes by Module index
    pub inbox: Vec<VecDeque<Vec<u8>>>,
    pub delivering: bool,
    // calls
    pub stack: Vec<(Module, &'static str)>,
    pub scratch_top: u32,
    // files
    pub files: Option<files::vfs::GameFiles>,
    pub searches: Vec<Option<Search>>,
    pub tdf: Vec<TdfEntry>,
    // counters for the run
    pub unit_has_script_cache: (),
    pub calls: u64,
    /// `CORE_PROFILE=1`: per slot (module.slot): calls, total ns, self ns (total minus the nested module calls)
    pub prof: Option<HashMap<String, (u64, u64, u64)>>,
    pub prof_child: Vec<u64>,
    pub prof_hash_ns: u64,
    pub prof_logic_ns: u64,
    /// when set, every Emit of an effect is also listed here (for the commands log of the engine's own publishes)
    pub emit_log: Option<Vec<(Module, Vec<u8>)>>,
    /// the engine-side hooks the router needs (set by the match setup)
    pub quiet_fuel: bool,
    pub pathfinding_search_steps: u32,
    /// what the mod set asks for (its options record), 0 for the stock value: the unit limit and the pathfinding steps of a tick
    pub mod_max_units: u32,
    pub mod_search_steps: u32,
    pub present: Option<Box<super::present::PresentState>>,
    /// the records handed over by drains since the last `take_collected`, with the radar snapshot bytes of the radar kinds
    pub collect: bool,
    pub collected: Vec<(crate::events::Rec, Vec<u8>)>,
    /// The mod region of the match (`specs/mods.md`, section 3): none with the base set.
    #[cfg(feature = "mods")]
    pub mod_region: Option<Box<crate::mods::region::Region>>,
    /// The match's ticks between sync ticks (`lockstep::is_sync_tick`), which the mods' digest step follows.
    #[cfg(feature = "mods")]
    pub hash_every: u32,
    /// The hook dispatch of a set other than the base set (`specs/hooks.md`).
    #[cfg(feature = "mods")]
    pub hooks: Option<Box<crate::mods::hooks::Hooks>>,
    /// The client mods of a machine a player plays on (`specs/client-lua.md`).
    #[cfg(feature = "mods")]
    pub client: Option<Box<super::client::Client>>,
}

impl Host {
    pub fn new(mem: Mem) -> Host {
        Host {
            mem,
            mods: Vec::new(),
            slots: Vec::new(),
            game: 0,
            sim: 0,
            fatal: None,
            tex_gafs: Vec::new(),
            sweet_memo: HashMap::new(),
            pose_key: HashMap::new(),
            pose_epoch: 0,
            sweet_hits: 0,
            sweet_calls: 0,
            sweet_memo_off: false,
            tick: 0,
            in_tick: false,
            block_size: 0,
            test_mode: false,
            queue_stock: 0,
            arena_stock: 0,
            far_base: LOAD_MORE_BASE + LOAD_MORE_SIZE,
            inbox: (0..17).map(|_| VecDeque::new()).collect(),
            delivering: false,
            stack: Vec::new(),
            scratch_top: SCRATCH_BASE,
            files: None,
            searches: (0..16).map(|_| None).collect(),
            tdf: Vec::new(),
            unit_has_script_cache: (),
            calls: 0,
            prof: if std::env::var_os("CORE_PROFILE").is_some() { Some(HashMap::new()) } else { None },
            prof_child: Vec::new(),
            prof_hash_ns: 0,
            prof_logic_ns: 0,
            emit_log: None,
            quiet_fuel: true,
            pathfinding_search_steps: 0,
            mod_max_units: 0,
            mod_search_steps: 0,
            present: None,
            collect: false,
            collected: Vec::new(),
            #[cfg(feature = "mods")]
            mod_region: None,
            #[cfg(feature = "mods")]
            hash_every: 30,
            #[cfg(feature = "mods")]
            hooks: None,
            #[cfg(feature = "mods")]
            client: None,
        }
    }

    pub fn module(&self, m: Module) -> &ModInfo {
        &self.mods[m as usize]
    }
    pub fn module_mut(&mut self, m: Module) -> &mut ModInfo {
        &mut self.mods[m as usize]
    }

    /// A word of the block's head.
    pub fn head(&self, off: u32) -> u32 {
        self.mem.r32(BLOCK_BASE + off)
    }

    pub fn set_head(&self, off: u32, v: u32) {
        self.mem.w32(BLOCK_BASE + off, v)
    }

    /// The word of a random stream (0 the main stream, 1 the load stream): the word a trace hashes as `rng.crtHoldrand` for the main one.
    pub fn stream_word(&self, which: u32) -> u32 {
        self.head(if which == 1 { eng::HEAD_LOAD } else { eng::HEAD_MAIN })
    }

    /// Seeds a stream: the word becomes the seed (the module never seeds one).
    pub fn seed_stream(&self, which: u32, seed: u32) {
        self.set_head(if which == 1 { eng::HEAD_LOAD } else { eng::HEAD_MAIN }, seed)
    }

    /// The word of the generator of `RandomInt`: `SimGlobals.g_randomSeed`.
    pub fn seed_word(&self) -> u32 {
        self.mem.r32(self.sim + L::SimGlobals::g_randomSeed)
    }

    /// Seeds the generator of `RandomInt` (`specs/engine-core.md`, section 5): only once the globals record is allocated.
    pub fn seed_generator(&self, seed: u32) {
        self.mem.w32(self.sim + L::SimGlobals::g_randomSeed, (seed ^ 0x66e2_9572) | 1)
    }

    /// The address of the sim event queue, 0 while the block has none.
    pub fn queue_addr(&self) -> u32 {
        self.blk(self.head(eng::HEAD_QUEUE))
    }

    /// The address of the radar arena (its header), 0 while the block has none.
    pub fn arena_addr(&self) -> u32 {
        self.blk(self.head(eng::HEAD_ARENA))
    }

    /// The first byte of the radar arena after its header, where an offset `SimCaptureAlloc` wrote counts from.
    pub fn arena_base(&self) -> u32 {
        match self.arena_addr() {
            0 => 0,
            a => a + 16,
        }
    }

    /// Gives the match of this unit limit its queue, arena and frame area: the head words name the block's own, or the larger ones outside it.
    pub fn place_areas(&mut self, limit: u32) {
        use super::view::tables;
        self.far_base = tables::far_base(limit);
        let (queue, records) = tables::queue(limit).map_or((self.queue_stock, 0), |(a, n)| (a - BLOCK_BASE, n));
        let (arena, bytes) = tables::arena(limit).map_or((self.arena_stock, 0), |(a, n)| (a - BLOCK_BASE, n));
        self.set_head(eng::HEAD_QUEUE, queue);
        self.set_head(eng::HEAD_QUEUE_RECORDS, records);
        self.set_head(eng::HEAD_ARENA, arena);
        self.set_head(eng::HEAD_ARENA_BYTES, bytes);
    }

    /// The counters of the queue: `head`, `tail` and `dropped`.
    pub fn queue_counters(&self) -> (u32, u32, u32) {
        let q = self.queue_addr();
        if q == 0 {
            return (0, 0, 0);
        }
        (self.mem.r32(q), self.mem.r32(q + 4), self.mem.r32(q + 8))
    }

    /// The records pending in the queue, oldest first.
    pub fn pending(&self) -> Vec<crate::events::Rec> {
        let q = self.queue_addr();
        let mut v = Vec::new();
        if q == 0 {
            return v;
        }
        let (mut i, tail) = (self.mem.r32(q), self.mem.r32(q + 4));
        let cap = match self.head(eng::HEAD_QUEUE_RECORDS) {
            0 => eng::QUEUE_RECORDS,
            n => n,
        };
        while i != tail {
            let at = q + 16 + (i % cap) * 32;
            v.push(crate::events::parse_rec(&self.mem.read(at, 32)));
            i = i.wrapping_add(1);
        }
        v
    }

    /// The end of a drain (`docs/sim-events.md`, "Draining"; `docs/module-abi.md`, section 19): `head` becomes `tail`, and the arena is
    /// emptied: its `used` and `dropped` are 0.
    pub fn end_drain(&self) {
        let q = self.queue_addr();
        if q != 0 {
            self.mem.w32(q, self.mem.r32(q + 4));
        }
        self.empty_arena();
    }

    pub fn empty_arena(&self) {
        let a = self.arena_addr();
        if a != 0 {
            self.mem.w32(a, 0);
            self.mem.w32(a + 4, 0);
        }
    }

    /// The start of a match's queue: `head`, `tail` and `dropped` 0, and the arena emptied.
    pub fn reset_queue(&self) {
        let q = self.queue_addr();
        if q != 0 {
            self.mem.w32(q, 0);
            self.mem.w32(q + 4, 0);
            self.mem.w32(q + 8, 0);
        }
        self.empty_arena();
    }

    /// The bytes of the load region in use: the module's fill mark.
    pub fn load_fill(&self) -> u32 {
        self.head(eng::HEAD_FILL)
    }

    /// The size an allocation was last asked for, from the chunk header the module keeps before it (`engine/src/lib.rs`): the key of the
    /// sweet-spot memo, which only has to cover the allocation's bytes (0 for an address that is none).
    pub fn alloc_size(&self, addr: u32) -> u32 {
        if addr < BLOCK_BASE + 16 || !self.mem.ok(addr, 1) {
            return 0;
        }
        self.mem.r32(addr - 12)
    }

    /// The end of what the block holds: the address after its last nonzero byte (a block starts all 0, and the module writes only what it is
    /// asked for), for the snapshot of a fresh block and the diagnostic dumps.
    pub fn block_extent(&self) -> u32 {
        // the module's bump offset (the head's word 0x00, a block offset, 0 before its first allocation) bounds everything it wrote
        let top = self.head(0).max(64);
        (BLOCK_BASE + top).min(self.mem.all().len() as u32)
    }

    /// The depth of the module's load brackets.
    pub fn load_depth(&self) -> u32 {
        self.head(eng::HEAD_DEPTH)
    }

    /// The used part of the load data, as (address, length).
    pub fn load_used(&self) -> Vec<(u32, u32)> {
        vec![(LOAD_BASE, self.load_fill())]
    }

    /// The bytes of the load data in use, for a message.
    pub fn load_in_use(&self) -> u64 {
        self.load_fill() as u64
    }

    /// A scratch copy of `bytes` (valid until the scratch top is restored); None when the area is full.
    pub fn scratch_put(&mut self, bytes: &[u8]) -> Option<u32> {
        let a = (self.scratch_top + 7) & !7;
        let end = a as u64 + bytes.len() as u64;
        if end > (SCRATCH_BASE + SCRATCH_SIZE) as u64 {
            return None;
        }
        self.mem.write(a, bytes);
        self.scratch_top = end as u32;
        Some(a)
    }

    pub fn scratch_zero(&mut self, n: u32) -> Option<u32> {
        let a = (self.scratch_top + 7) & !7;
        let end = a as u64 + n as u64;
        if end > (SCRATCH_BASE + SCRATCH_SIZE) as u64 {
            return None;
        }
        self.mem.fill(a, n as usize, 0);
        self.scratch_top = end as u32;
        Some(a)
    }

    // the Game and SimGlobals records
    pub fn g32(&self, off: u32) -> u32 {
        self.mem.r32(self.game + off)
    }
    pub fn g16(&self, off: u32) -> u16 {
        self.mem.r16(self.game + off)
    }
    pub fn g8(&self, off: u32) -> u8 {
        self.mem.r8(self.game + off)
    }
    pub fn gw32(&self, off: u32, v: u32) {
        self.mem.w32(self.game + off, v)
    }
    pub fn gw16(&self, off: u32, v: u16) {
        self.mem.w16(self.game + off, v)
    }
    pub fn gw8(&self, off: u32, v: u8) {
        self.mem.w8(self.game + off, v)
    }
    pub fn game_tick(&self) -> u32 {
        self.g32(super::layout_gen::Game::ticks)
    }
    pub fn set_game_tick(&mut self, t: u32) {
        self.tick = t;
        self.gw32(super::layout_gen::Game::ticks, t);
        #[cfg(feature = "mods")]
        crate::mods::hooks::new_tick(self);
    }
    /// A block offset to a linear address (0 stays 0).
    pub fn blk(&self, off: u32) -> u32 {
        if off == 0 {
            0
        } else {
            BLOCK_BASE + off
        }
    }
    /// A linear address inside the block to a block offset.
    pub fn off(&self, addr: u32) -> u32 {
        if addr == 0 {
            0
        } else {
            addr.wrapping_sub(BLOCK_BASE)
        }
    }
}

/// The data the router's rules read.
pub struct RuleCtx<'a> {
    pub host: &'a Host,
}

impl RouteCtx for RuleCtx<'_> {
    fn unit_has_script(&mut self, unit_block_off: u32) -> bool {
        use super::layout_gen::Unit;
        let a = BLOCK_BASE + unit_block_off;
        if unit_block_off == 0 {
            return false;
        }
        self.host.mem.r32(a + Unit::script) != 0
    }
    fn unit_type_name(&mut self, type_index: i32) -> Vec<u8> {
        use super::layout_gen::{Game, UnitDef};
        let h = self.host;
        if type_index < 0 {
            return Vec::new();
        }
        let defs = h.blk(h.g32(Game::defs));
        if defs == 0 {
            return Vec::new();
        }
        let a = defs + UnitDef::SIZE * type_index as u32;
        // the type's `unitname` (orders.md, section 2: QUEUE_BUILD's `name`), which `units.FindUnitTypeId` looks up
        h.mem.field_str(a + UnitDef::unitname, 31)
    }
}

pub fn build_event(host: &Host, route: &super::routes::Route, effect: &[u8]) -> Built {
    let mut ctx = RuleCtx { host };
    super::routes::build(route, effect, &mut ctx)
}
