//! The state the core keeps beside the modules: the host data of the wasmi store.
use super::mem::Mem;
use super::routes::{Built, Module, RouteCtx};
use crate::events::Queue;
use crate::rand::Rng;
use std::collections::{HashMap, VecDeque};
use wasmi::{Func, Instance};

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
pub const GAME_OFF: u32 = 0x1000;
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
    /// The loaded model-texture GAF files (their base addresses), in the order a face's texture is searched.
    pub tex_gafs: Vec<u32>,
    pub mem: Mem,
    pub mods: Vec<ModInfo>,
    pub game: u32,
    pub sim: u32,
    pub rng: Rng,
    pub queue: Queue,
    pub fatal: Option<String>,
    pub tick: u32,
    pub in_tick: bool,
    // block allocator
    pub alloc_top: u32,
    pub alloc_live: HashMap<u32, u32>,
    pub alloc_free: HashMap<u32, Vec<u32>>,
    // load region
    pub load_top: u32,
    pub load_mark: u32,
    pub load_depth: u32,
    // radar arena
    pub arena_base: u32,
    pub arena_top: u32,
    // inboxes by Module index
    pub inbox: Vec<VecDeque<Vec<u8>>>,
    pub delivering: bool,
    // calls
    pub stack: Vec<(Module, String)>,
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
    pub present: Option<Box<super::present::PresentState>>,
    /// the records handed over by drains since the last `take_collected`, with the radar snapshot bytes of the radar kinds
    pub collect: bool,
    pub collected: Vec<(crate::events::Rec, Vec<u8>)>,
}

impl Host {
    pub fn new(mem: Mem) -> Host {
        Host {
            mem,
            mods: Vec::new(),
            game: 0,
            sim: 0,
            rng: Rng::default(),
            queue: Queue::new(),
            fatal: None,
            tex_gafs: Vec::new(),
            sweet_memo: HashMap::new(),
            pose_key: HashMap::new(),
            pose_epoch: 0,
            sweet_hits: 0,
            sweet_calls: 0,
            tick: 0,
            in_tick: false,
            alloc_top: 0,
            alloc_live: HashMap::new(),
            alloc_free: HashMap::new(),
            load_top: LOAD_BASE,
            load_mark: LOAD_BASE,
            load_depth: 0,
            arena_base: 0,
            arena_top: 0,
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
            present: None,
            collect: false,
            collected: Vec::new(),
        }
    }

    pub fn module(&self, m: Module) -> &ModInfo {
        &self.mods[m as usize]
    }
    pub fn module_mut(&mut self, m: Module) -> &mut ModInfo {
        &mut self.mods[m as usize]
    }

    /// An allocation of the block (zeroed, 8-byte aligned).
    pub fn sim_alloc(&mut self, size: u32) -> Result<u32, String> {
        let want = (size.max(1).wrapping_add(7)) & !7;
        let addr = if let Some(a) = self.alloc_free.get_mut(&want).and_then(|v| v.pop()) {
            a
        } else {
            let a = self.alloc_top;
            let end = (a as u64) + want as u64;
            if end > (BLOCK_BASE as u64 + BLOCK_MAX as u64) {
                return Err(format!(
                    "sim block: out of memory, the match setup's block size is too small (size {}, ceiling {})",
                    BLOCK_MAX, BLOCK_MAX
                ));
            }
            self.alloc_top = end as u32;
            a
        };
        self.alloc_live.insert(addr, want);
        self.mem.fill(addr, want as usize, 0);
        Ok(addr)
    }

    /// Returns an allocation; false when the address is not a live one.
    pub fn sim_free(&mut self, addr: u32) -> bool {
        match self.alloc_live.remove(&addr) {
            Some(n) => {
                self.alloc_free.entry(n).or_default().push(addr);
                true
            }
            None => false,
        }
    }

    pub fn load_alloc(&mut self, size: u32) -> Result<u32, String> {
        let want = (size.wrapping_add(7)) & !7;
        let a = self.load_top;
        if (a as u64) + (want as u64) > (LOAD_BASE as u64 + LOAD_SIZE as u64) {
            return Err("load_data: the region is full".to_string());
        }
        self.load_top = a + want;
        self.mem.fill(a, want as usize, 0);
        Ok(a)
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
        self.queue.tick = t;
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
