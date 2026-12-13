//! `data/modules.json` (docs/module-abi.md section 4). Regions are `[base, size]`.
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// `(argument kinds, result kind)`; kinds: int f32 f64 void linear block scratch handle.
pub type Sig = (Vec<String>, String);

#[derive(Debug, Clone, Deserialize)]
pub struct Module {
    pub name: String,
    pub interface: String,
    pub data_base: u32,
    pub table_base: u32,
    /// slot names in interface order, WITHOUT the engine slots
    #[serde(default)]
    pub exports: Vec<String>,
    /// the loader data words (g_game, g_simGlobals, g_extTdf, g_blockBase[, g_region])
    #[serde(default)]
    pub data: Vec<String>,
    /// slots that stay in the engine: slot -> reason
    #[serde(default)]
    pub engine: BTreeMap<String, String>,
    /// string reason or `true`: the module has no wasm of the repository's own build
    #[serde(default)]
    pub blocked: Option<serde_json::Value>,
    #[serde(default)]
    pub majors: BTreeMap<String, u32>,
    /// slot -> signature (sorted by name; use `exports` for order)
    #[serde(default)]
    pub slots: BTreeMap<String, Sig>,
    /// group (services / interface / world view) -> import -> signature
    #[serde(default)]
    pub imports: BTreeMap<String, BTreeMap<String, Sig>>,
    /// event kind (decimal string) -> payload bytes
    #[serde(default)]
    pub publishes: BTreeMap<String, u32>,
    #[serde(default)]
    pub fuel_budget: Option<u64>,
    #[serde(default)]
    pub size_budget: Option<u64>,
}

impl Module {
    pub fn is_blocked(&self) -> bool {
        self.blocked.is_some()
    }
    pub fn is_engine_slot(&self, slot: &str) -> bool {
        self.engine.contains_key(slot)
    }
    /// Table index of export number `i` is `table_base + i` (docs/module-abi.md section 2.3).
    pub fn export_index(&self, name: &str) -> Option<usize> {
        self.exports.iter().position(|e| e == name)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub memory_pages: u32,
    pub table_size: u32,
    pub window: u32,
    pub table_slots: u32,
    pub stack_size: u32,
    pub block_base: u32,
    pub block_size: u32,
    pub block_max: u32,
    /// [base, size]
    pub scratch: (u32, u32),
    pub load_data: (u32, u32),
    pub view: (u32, u32),
    pub presentation_memory: (u32, u32),
    pub majors: BTreeMap<String, u32>,
    /// interface -> slot -> signature
    pub signatures: BTreeMap<String, BTreeMap<String, Sig>>,
    pub modules: Vec<Module>,
}

impl Manifest {
    pub fn module(&self, name: &str) -> Option<&Module> {
        self.modules.iter().find(|m| m.name == name)
    }
    pub fn memory_bytes(&self) -> usize {
        self.memory_pages as usize * 65536
    }
}

pub fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| {
        serde_json::from_str(include_str!("../data/modules.json")).expect("data/modules.json does not parse")
    })
}
