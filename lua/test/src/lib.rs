//! Runs lua.wasm as the engine would: the shared memory with a fake mod region (specs/mods.md), the hooks imports
//! mocked by [`Host`] (specs/hooks.md, section 2), the data words written and the fuel set before each call.

use std::path::PathBuf;

pub const PAGE: u32 = 65536;
/// The mod region's start with this btm's manifest (specs/mods.md, section 3.1).
pub const REGION: u32 = 689_569_792;
/// The Lua module's window, the GLOBAL_BASE lua/build.sh is given for a set with no handler module.
pub const WINDOW: u32 = REGION + PAGE;
pub const WINDOW_SIZE: u32 = 3 << 20;
pub const STACK_SIZE: u32 = 1 << 20;
pub const TABLE_BASE: u32 = 560;
const KEYS_AREA: u32 = WINDOW + WINDOW_SIZE;
const KEYS_SIZE: u32 = 1 << 20;
const STORES: u32 = KEYS_AREA + KEYS_SIZE;
const STORE_ROOM: u32 = 1 << 20;
const MAX_MODS: u32 = 8;
const ARENAS: u32 = STORES + STORE_ROOM * MAX_MODS;

/// Outside the region: the block, the hook buffer and a scratch area for names, texts and messages.
pub const BLOCK_BASE: u32 = 16 << 20;
pub const GAME: u32 = BLOCK_BASE + 0x1000;
/// kit:layout.json: Game.units and Game.unitsEnd, Unit's size, unitDefIndex and flags.
const G_UNITS: u32 = 82775;
const G_UNITSEND: u32 = 82779;
pub const UNIT_SIZE: u32 = 280;
const U_DEFINDEX: u32 = 166;
const U_FLAGS: u32 = 272;
const UNITS_OFFSET: u32 = 0x20_0000;
pub const POOL: u32 = 300;
const HOOK_BUFFER: u32 = 8 << 20;
const SCRATCH: u32 = 12 << 20;

pub const FUEL_CALL: i64 = 110_000_000;
pub const FUEL_LOAD: i64 = 1_100_000_000;

pub const CAN_TARGET: i32 = 1;
pub const COB_GET_VALUE: i32 = 2;
pub const COB_SET_VALUE: i32 = 3;
pub const UNIT_CREATED: i32 = 4;
pub const ALLOW_RECLAIM: i32 = 5;
pub const CAN_FIRE: i32 = 6;
pub const PROJECTILE_LEAVES_WATER: i32 = 8;
pub const VETERANCY_LEVEL: i32 = 9;
pub const DEATH_WEAPON: i32 = 10;

pub fn module_path() -> PathBuf {
    std::env::var_os("LUA_WASM")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../lua.wasm")))
}

pub fn module_bytes() -> Vec<u8> {
    let p = module_path();
    std::fs::read(&p)
        .unwrap_or_else(|e| panic!("{}: {e} (build it with lua/build.sh)", p.display()))
}

fn leb(b: &[u8], at: &mut usize) -> u64 {
    let (mut v, mut s) = (0u64, 0);
    loop {
        let x = b[*at];
        *at += 1;
        v |= ((x & 0x7f) as u64) << s;
        s += 7;
        if x & 0x80 == 0 {
            return v;
        }
    }
}

fn sleb32(b: &[u8], at: &mut usize) -> i32 {
    let (mut v, mut s) = (0i64, 0);
    loop {
        let x = b[*at];
        *at += 1;
        v |= ((x & 0x7f) as i64) << s;
        s += 7;
        if x & 0x80 == 0 {
            if s < 64 && x & 0x40 != 0 {
                v |= -1i64 << s;
            }
            return v as i32;
        }
    }
}

/// The initial stack pointer, global 0: the top of the stack, which follows the module's statics.
pub fn stack_top(wasm: &[u8]) -> u32 {
    let mut at = 8;
    while at < wasm.len() {
        let id = wasm[at];
        at += 1;
        let size = leb(wasm, &mut at) as usize;
        if id == 6 {
            let mut p = at;
            leb(wasm, &mut p);
            assert_eq!(
                &wasm[p..p + 3],
                &[0x7f, 0x01, 0x41],
                "global 0 is the mutable i32 stack pointer"
            );
            p += 3;
            return sleb32(wasm, &mut p) as u32;
        }
        at += size;
    }
    panic!("lua.wasm has no globals")
}

/// A call into the module that trapped.
#[derive(Debug)]
pub struct Trap(pub String);

fn splitmix(s: &mut u64) -> u64 {
    *s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *s;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The engine's side of the hooks imports, for the mod whose call is running.
#[derive(Default)]
pub struct Host {
    pub current: Option<usize>,
    pub loading: bool,
    pub streams: Vec<u64>,
    pub names: Vec<String>,
    pub stores: Vec<(u32, u32)>,
    pub sent: Vec<(usize, Vec<u8>)>,
    pub outcomes: Vec<i32>,
    /// Every import call, in order.
    pub log: Vec<String>,
}

fn refuse(name: &str) -> String {
    format!("import hooks.{name}: no handler is running")
}

impl Host {
    fn mod_of(&self, name: &str) -> Result<usize, String> {
        self.current.ok_or_else(|| refuse(name))
    }
    pub fn random(&mut self) -> Result<i32, String> {
        let m = self.mod_of("Random")?;
        let v = (splitmix(&mut self.streams[m]) >> 32) as i32;
        self.log.push(format!("Random {v}"));
        Ok(v)
    }
    pub fn send(&mut self, mem: &[u8], p: i32, n: i32) -> Result<i32, String> {
        let m = self.mod_of("Send")?;
        if self.loading {
            return Err(refuse("Send"));
        }
        let b = mem[p as usize..p as usize + n as usize].to_vec();
        self.log
            .push(format!("Send {}", String::from_utf8_lossy(&b)));
        self.sent.push((m, b));
        self.outcomes.push(2);
        Ok(self.sent.len() as i32)
    }
    pub fn outcome(&mut self, t: i32) -> Result<i32, String> {
        self.mod_of("Outcome")?;
        self.log.push(format!("Outcome {t}"));
        Ok(if t >= 1 && t as usize <= self.outcomes.len() {
            self.outcomes[t as usize - 1]
        } else {
            -1
        })
    }
    pub fn self_index(&mut self) -> Result<i32, String> {
        let m = self.mod_of("Self")?;
        self.log.push("Self".into());
        Ok(m as i32)
    }
    pub fn find_mod(&mut self, mem: &[u8], p: i32) -> Result<i32, String> {
        self.mod_of("FindMod")?;
        let s = &mem[p as usize..];
        let name =
            String::from_utf8_lossy(&s[..s.iter().position(|&c| c == 0).unwrap()]).to_string();
        self.log.push(format!("FindMod {name}"));
        Ok(self
            .names
            .iter()
            .position(|n| *n == name)
            .map_or(-1, |i| i as i32))
    }
    pub fn store(&mut self, m: i32) -> Result<i32, String> {
        self.mod_of("Store")?;
        Ok(match self.stores.get(m as usize) {
            Some(&(a, s)) if m >= 0 && s > 0 => a as i32,
            _ => 0,
        })
    }
    pub fn store_size(&mut self, m: i32) -> Result<i32, String> {
        self.mod_of("StoreSize")?;
        Ok(if m >= 0 {
            self.stores.get(m as usize).map_or(0, |s| s.1 as i32)
        } else {
            0
        })
    }
    pub fn store_write(
        &mut self,
        mem: &mut [u8],
        off: i32,
        src: i32,
        n: i32,
    ) -> Result<i32, String> {
        let m = self.mod_of("StoreWrite")?;
        self.log.push(format!("StoreWrite {off} {n}"));
        let (a, size) = self.stores[m];
        if off < 0 || n < 0 || off as i64 + n as i64 > size as i64 {
            return Ok(0);
        }
        mem.copy_within(
            src as usize..src as usize + n as usize,
            (a + off as u32) as usize,
        );
        Ok(1)
    }
}

/// What the tests need from a runtime.
pub trait Runtime {
    fn call(&mut self, name: &str, args: &[i32]) -> Result<i32, Trap>;
    fn set_fuel(&mut self, fuel: i64);
    fn fuel(&mut self) -> i64;
    fn read(&mut self, at: u32, len: usize) -> Vec<u8>;
    fn write(&mut self, at: u32, bytes: &[u8]);
    fn host(&mut self) -> &mut Host;
    /// The address a data word's export gives.
    fn data_word(&mut self, name: &str) -> u32;
    /// A new instance over the same memory and table: the module's globals as instantiation makes them.
    fn reinstantiate(&mut self);
}

/// A mod of the fake set.
#[derive(Clone)]
pub struct ModSpec {
    pub name: String,
    pub arena: u32,
    pub store: u32,
    pub settings: Vec<i32>,
}

impl ModSpec {
    pub fn new(name: &str, arena: u32) -> Self {
        ModSpec {
            name: name.into(),
            arena,
            store: 0,
            settings: vec![],
        }
    }
    pub fn store(mut self, n: u32) -> Self {
        self.store = n;
        self
    }
    pub fn settings(mut self, s: &[i32]) -> Self {
        self.settings = s.to_vec();
        self
    }
}

pub struct ModAt {
    pub arena: u32,
    pub size: u32,
}

/// A custom-key list's entries: (name, value).
pub type Keys<'a> = &'a [(&'a str, &'a str)];

/// The memory the fake set needs, in pages.
pub fn pages(mods: &[ModSpec]) -> u32 {
    let end = ARENAS
        + mods
            .iter()
            .map(|m| m.arena.div_ceil(PAGE) * PAGE)
            .sum::<u32>();
    end / PAGE + 1
}

/// The module over a fake mod set.
pub struct Lua<R> {
    pub rt: R,
    pub mods: Vec<ModAt>,
    statics: Vec<u8>,
    data_end: u32,
    words: Vec<(String, u32, u32)>,
    /// Checks after each call that the module's statics are as before it (kit:docs/module-abi.md, section 12).
    pub check_statics: bool,
    /// The fuel the last call burnt.
    pub burnt: i64,
}

impl<R: Runtime> Lua<R> {
    pub fn with(mut rt: R, specs: &[ModSpec]) -> Self {
        assert!(specs.len() as u32 <= MAX_MODS);
        let wasm = module_bytes();
        let top = stack_top(&wasm);
        assert!(
            top <= WINDOW + WINDOW_SIZE,
            "the statics and stack end at {top}, past the window"
        );
        let data_end = top - STACK_SIZE;
        // The region: header, directory, mod table and settings (specs/mods.md, sections 3.2 and 3.4).
        let mut w = |a: u32, v: u32| rt.write(a, &v.to_le_bytes());
        w(REGION, 0x524d_5442);
        w(REGION + 4, 1);
        w(REGION + 12, specs.len() as u32);
        let mod_table = REGION + 1024;
        let settings = REGION + 2048;
        let dir = [
            (1, mod_table - REGION, 64 * specs.len() as u32),
            (2, settings - REGION, 4096),
            (4, PAGE, WINDOW_SIZE),
            (5, KEYS_AREA - REGION, KEYS_SIZE),
            (6, STORES - REGION, STORE_ROOM * MAX_MODS),
        ];
        w(REGION + 56, dir.len() as u32 + 1);
        w(REGION + 60, 192);
        for (i, (id, off, len)) in dir.iter().enumerate() {
            let e = REGION + 192 + 16 * i as u32;
            w(e, *id);
            w(e + 4, *off);
            w(e + 8, *len);
        }
        let mut arena = ARENAS;
        let mut mods = vec![];
        let mut setting = settings;
        for (i, s) in specs.iter().enumerate() {
            let e = mod_table + 64 * i as u32;
            w(e + 32, setting - REGION);
            w(e + 36, s.settings.len() as u32);
            for v in &s.settings {
                w(setting, *v as u32);
                setting += 4;
            }
            let store = STORES + STORE_ROOM * i as u32;
            w(e + 44, if s.store > 0 { store - REGION } else { 0 });
            w(e + 48, s.store);
            w(e + 52, arena - REGION);
            w(e + 56, s.arena);
            mods.push(ModAt {
                arena,
                size: s.arena,
            });
            arena += s.arena.div_ceil(PAGE) * PAGE;
        }
        let e = REGION + 192 + 16 * dir.len() as u32;
        w(e, 32);
        w(e + 4, ARENAS - REGION);
        w(e + 8, arena - ARENAS);
        w(e + 12, 2);
        w(REGION + 8, arena - REGION);
        // The block: Game.units and a pool of POOL empty unit records.
        w(GAME + G_UNITS, UNITS_OFFSET);
        w(GAME + G_UNITSEND, UNITS_OFFSET + UNIT_SIZE * (POOL - 1));
        {
            let h = rt.host();
            h.streams = (0..specs.len() as u64)
                .map(|i| 0x1234_5678_9abc_def0 ^ i)
                .collect();
            h.names = specs.iter().map(|s| s.name.clone()).collect();
            h.stores = specs
                .iter()
                .enumerate()
                .map(|(i, s)| (STORES + STORE_ROOM * i as u32, s.store))
                .collect();
        }
        let names = [
            "g_game",
            "g_simGlobals",
            "g_extTdf",
            "g_blockBase",
            "g_modRegion",
        ];
        let values = [GAME, 0, 0, BLOCK_BASE, REGION];
        let words = names
            .iter()
            .zip(values)
            .map(|(n, v)| (n.to_string(), rt.data_word(n), v))
            .collect();
        let statics = rt.read(WINDOW, (data_end - WINDOW) as usize);
        Lua {
            rt,
            mods,
            statics,
            data_end,
            words,
            check_statics: true,
            burnt: 0,
        }
    }

    fn enter(&mut self, m: Option<usize>, loading: bool, fuel: i64) {
        for (_, a, v) in self.words.clone() {
            self.rt.write(a, &v.to_le_bytes());
        }
        let h = self.rt.host();
        h.current = m;
        h.loading = loading;
        self.rt.set_fuel(fuel);
    }

    /// One export call as the engine makes it; after a trap, the module's globals and statics are put back.
    pub fn raw(
        &mut self,
        name: &str,
        m: Option<usize>,
        loading: bool,
        fuel: i64,
        args: &[i32],
    ) -> Result<i32, Trap> {
        self.enter(m, loading, fuel);
        let before = if self.check_statics {
            self.rt.read(WINDOW, (self.data_end - WINDOW) as usize)
        } else {
            vec![]
        };
        let r = self.rt.call(name, args);
        self.burnt = fuel - self.rt.fuel();
        let h = self.rt.host();
        h.current = None;
        h.loading = false;
        match &r {
            Ok(_) if self.check_statics => {
                let after = self.rt.read(WINDOW, (self.data_end - WINDOW) as usize);
                if let Some(i) = (0..after.len()).find(|&i| after[i] != before[i]) {
                    panic!(
                        "{name} changed the static byte at {:#x}",
                        WINDOW as usize + i
                    );
                }
            }
            Ok(_) => {}
            Err(_) => self.recover(),
        }
        r
    }

    pub fn recover(&mut self) {
        self.rt.reinstantiate();
        let s = self.statics.clone();
        self.rt.write(WINDOW, &s);
    }

    pub fn start(&mut self, m: usize) -> i32 {
        let a = &self.mods[m];
        let args = [a.arena as i32, a.size as i32];
        self.raw("Start", Some(m), true, FUEL_LOAD, &args)
            .expect("Start trapped")
    }

    pub fn try_load(&mut self, m: usize, script: i32, name: &str, text: &str) -> Result<i32, Trap> {
        self.rt.write(SCRATCH, name.as_bytes());
        let t = SCRATCH + 4096;
        self.rt.write(t, text.as_bytes());
        let args = [
            self.mods[m].arena as i32,
            script,
            SCRATCH as i32,
            name.len() as i32,
            t as i32,
            text.len() as i32,
        ];
        self.raw("Load", Some(m), true, FUEL_LOAD, &args)
    }

    pub fn load(&mut self, m: usize, script: i32, name: &str, text: &str) -> i32 {
        self.try_load(m, script, name, text).expect("Load trapped")
    }

    /// Event (kind 0), Allow (1) or Value (2): the status and the out words.
    /// The count is 1 for Event, else that of `current`.
    pub fn try_handler(
        &mut self,
        kind: u32,
        m: usize,
        script: i32,
        hook: i32,
        args: &[i32],
        current: &[i32],
    ) -> Result<(i32, Vec<i32>), Trap> {
        let count = if kind == 0 { 1 } else { current.len() as i32 };
        let bytes: Vec<u8> = args.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.rt.write(HOOK_BUFFER, &bytes);
        let (cur, out) = if kind == 0 {
            (0, 0)
        } else {
            (HOOK_BUFFER + 0x10_0000, HOOK_BUFFER + 0x20_0000)
        };
        if kind != 0 {
            let c: Vec<u8> = current.iter().flat_map(|v| v.to_le_bytes()).collect();
            self.rt.write(cur, &c);
            let o: Vec<u8> = if kind == 1 { vec![0; c.len()] } else { c };
            self.rt.write(out, &o);
        }
        let name = ["Event", "Allow", "Value"][kind as usize];
        let a = [
            self.mods[m].arena as i32,
            script,
            hook,
            HOOK_BUFFER as i32,
            count,
            cur as i32,
            out as i32,
        ];
        let st = self.raw(name, Some(m), false, FUEL_CALL, &a)?;
        let words = if kind == 0 {
            vec![]
        } else {
            self.rt
                .read(out, 4 * current.len())
                .chunks(4)
                .map(|c| i32::from_le_bytes(c.try_into().unwrap()))
                .collect()
        };
        Ok((st, words))
    }

    pub fn event(&mut self, m: usize, script: i32, hook: i32, args: &[i32]) -> i32 {
        self.try_handler(0, m, script, hook, args, &[])
            .expect("Event trapped")
            .0
    }
    pub fn allow(
        &mut self,
        m: usize,
        script: i32,
        hook: i32,
        args: &[i32],
        count: i32,
        current: &[i32],
    ) -> (i32, Vec<i32>) {
        assert_eq!(count as usize, current.len());
        self.try_handler(1, m, script, hook, args, current)
            .expect("Allow trapped")
    }
    pub fn value(
        &mut self,
        m: usize,
        script: i32,
        hook: i32,
        args: &[i32],
        count: i32,
        current: &[i32],
    ) -> (i32, Vec<i32>) {
        assert_eq!(count as usize, current.len());
        self.try_handler(2, m, script, hook, args, current)
            .expect("Value trapped")
    }

    /// The mod's last error text, read through a buffer of `size` bytes, and Message's result.
    pub fn message_in(&mut self, m: usize, size: i32) -> (String, i32) {
        let buf = SCRATCH + (2 << 20);
        let fill = vec![0xaau8; 2048];
        self.rt.write(buf, &fill);
        let n = self
            .raw(
                "Message",
                None,
                false,
                FUEL_CALL,
                &[self.mods[m].arena as i32, buf as i32, size],
            )
            .expect("Message trapped");
        let got = self.rt.read(buf, 2048);
        let k = (n.max(0) as usize).min(size.max(0) as usize);
        assert!(
            got[k..].iter().all(|&b| b == 0xaa),
            "Message wrote past its text or its buffer"
        );
        (String::from_utf8_lossy(&got[..k]).to_string(), n)
    }

    pub fn message(&mut self, m: usize) -> String {
        self.message_in(m, 2048).0
    }

    /// Filter's result and the record's bytes 8 on (kind, keyLength, key, subjects).
    pub fn filter(&mut self, m: usize, script: i32, hook: i32) -> (i32, Vec<u8>) {
        let weapon = hook == CAN_TARGET || (CAN_FIRE..=PROJECTILE_LEAVES_WATER).contains(&hook);
        let range = if weapon { 256 } else { 65536 };
        let out = SCRATCH + (3 << 20);
        let len = 72 + range / 8;
        self.rt.write(out, &vec![0xaa; len + 16]);
        let st = self
            .raw(
                "Filter",
                None,
                false,
                FUEL_CALL,
                &[self.mods[m].arena as i32, script, hook, out as i32],
            )
            .expect("Filter trapped");
        let got = self.rt.read(out, len + 16);
        assert!(
            got[len..].iter().all(|&b| b == 0xaa),
            "Filter wrote past the record"
        );
        (st, got[..len].to_vec())
    }

    pub fn mark(&mut self, m: usize) -> u32 {
        let a = self.mods[m].arena;
        u32::from_le_bytes(self.rt.read(a, 4).try_into().unwrap())
    }

    pub fn arena(&mut self, m: usize) -> Vec<u8> {
        let (a, n) = (self.mods[m].arena, self.mods[m].size);
        self.rt.read(a, n as usize)
    }

    pub fn store_bytes(&mut self, m: usize) -> Vec<u8> {
        let (a, n) = self.rt.host().stores[m];
        self.rt.read(a, n as usize)
    }

    pub fn set_unit(&mut self, k: u32, def: u16, flags: u32) {
        let u = BLOCK_BASE + UNITS_OFFSET + UNIT_SIZE * k;
        self.rt.write(u + U_DEFINDEX, &def.to_le_bytes());
        self.rt.write(u + U_FLAGS, &flags.to_le_bytes());
    }

    /// Writes at an offset in unit *k*'s record.
    pub fn write_unit(&mut self, k: u32, at: u32, bytes: &[u8]) {
        self.rt.write(BLOCK_BASE + UNITS_OFFSET + UNIT_SIZE * k + at, bytes);
    }

    /// Lays out the custom-key area as specs/units.md and specs/weapons.md, "The custom keys", give it, and points
    /// the region's words at its tables.
    pub fn set_custom_keys(
        &mut self,
        weapons: &[(u32, Keys)],
        units: &[(u32, Keys)],
        unit_def_count: u32,
    ) {
        let mut free = KEYS_AREA + 64;
        let mut alloc = |n: u32| {
            let a = free.div_ceil(8) * 8;
            free = a + n;
            a
        };
        for (word, count, lists) in [
            (REGION + 52, 256, weapons),
            (REGION + 48, unit_def_count, units),
        ] {
            let table = alloc(4 + 4 * count);
            self.rt.write(table, &count.to_le_bytes());
            self.rt.write(word, &table.to_le_bytes());
            for (k, keys) in lists {
                let mut keys = keys.to_vec();
                keys.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
                let list = alloc(4 + 16 * keys.len() as u32);
                self.rt.write(table + 4 + 4 * k, &list.to_le_bytes());
                self.rt.write(list, &(keys.len() as u32).to_le_bytes());
                for (i, (n, v)) in keys.iter().enumerate() {
                    let na = alloc(n.len() as u32 + 1);
                    self.rt.write(na, n.as_bytes());
                    let va = alloc(v.len() as u32 + 1);
                    self.rt.write(va, v.as_bytes());
                    let e = list + 4 + 16 * i as u32;
                    for (j, x) in [na, n.len() as u32, va, v.len() as u32].iter().enumerate() {
                        self.rt.write(e + 4 * j as u32, &x.to_le_bytes());
                    }
                }
            }
        }
    }
}

macro_rules! hooks_imports {
    ($linker:expr, $mem:expr, $Caller:ident, $err:expr) => {{
        let m = $mem;
        $linker
            .func_wrap("hooks", "Random", move |mut c: $Caller<'_, Host>| {
                c.data_mut().random().map_err($err)
            })
            .unwrap();
        $linker
            .func_wrap(
                "hooks",
                "Send",
                move |mut c: $Caller<'_, Host>, p: i32, n: i32| {
                    let (d, h) = m.data_and_store_mut(&mut c);
                    h.send(d, p, n).map_err($err)
                },
            )
            .unwrap();
        $linker
            .func_wrap(
                "hooks",
                "Outcome",
                move |mut c: $Caller<'_, Host>, t: i32| c.data_mut().outcome(t).map_err($err),
            )
            .unwrap();
        $linker
            .func_wrap("hooks", "Self", move |mut c: $Caller<'_, Host>| {
                c.data_mut().self_index().map_err($err)
            })
            .unwrap();
        $linker
            .func_wrap(
                "hooks",
                "FindMod",
                move |mut c: $Caller<'_, Host>, p: i32| {
                    let (d, h) = m.data_and_store_mut(&mut c);
                    h.find_mod(d, p).map_err($err)
                },
            )
            .unwrap();
        $linker
            .func_wrap("hooks", "Store", move |mut c: $Caller<'_, Host>, i: i32| {
                c.data_mut().store(i).map_err($err)
            })
            .unwrap();
        $linker
            .func_wrap(
                "hooks",
                "StoreSize",
                move |mut c: $Caller<'_, Host>, i: i32| c.data_mut().store_size(i).map_err($err),
            )
            .unwrap();
        $linker
            .func_wrap(
                "hooks",
                "StoreWrite",
                move |mut c: $Caller<'_, Host>, o: i32, s: i32, n: i32| {
                    let (d, h) = m.data_and_store_mut(&mut c);
                    h.store_write(d, o, s, n).map_err($err)
                },
            )
            .unwrap();
    }};
}

/// The engine's table: room for every module's range, the Lua module's at TABLE_BASE.
const TABLE: u32 = 1024;

pub mod interp {
    use super::*;
    use wasmi::{
        Caller, Engine, Linker, Memory, MemoryType, Module, Ref, RefType, Store, Table, TableType,
        Val,
    };

    pub struct Wasmi {
        store: Store<Host>,
        inst: wasmi::Instance,
        linker: Linker<Host>,
        module: Module,
        mem: Memory,
    }

    /// The module under wasmi, configured as core configures it (core/src/wasm.rs).
    pub fn lua(mods: &[ModSpec]) -> Lua<Wasmi> {
        let mut cfg = wasmi::Config::default();
        cfg.ignore_custom_sections(true);
        let engine = Engine::new(&cfg);
        let wasm = module_bytes();
        let module = Module::new(&engine, &wasm).unwrap();
        let mut store = Store::new(&engine, Host::default());
        let pages = pages(mods);
        let mem = Memory::new(&mut store, MemoryType::new(pages, Some(pages))).unwrap();
        let n = TABLE;
        let table = Table::new(
            &mut store,
            TableType::new(RefType::Func, n, Some(n)),
            Ref::Func(wasmi::Nullable::Null),
        )
        .unwrap();
        let mut linker = Linker::<Host>::new(&engine);
        linker.define("env", "memory", mem).unwrap();
        linker
            .define("env", "__indirect_function_table", table)
            .unwrap();
        hooks_imports!(linker, mem, Caller, |e: String| wasmi::Error::new(e));
        let inst = linker.instantiate_and_start(&mut store, &module).unwrap();
        Lua::with(
            Wasmi {
                store,
                inst,
                linker,
                module,
                mem,
            },
            mods,
        )
    }

    impl Runtime for Wasmi {
        fn call(&mut self, name: &str, args: &[i32]) -> Result<i32, Trap> {
            let f = self
                .inst
                .get_func(&self.store, name)
                .unwrap_or_else(|| panic!("no export {name}"));
            let a: Vec<Val> = args.iter().map(|&x| Val::I32(x)).collect();
            let mut r = vec![Val::I32(0); f.ty(&self.store).results().len()];
            f.call(&mut self.store, &a, &mut r)
                .map_err(|e| Trap(e.to_string()))?;
            Ok(r.first().map_or(0, |v| v.i32().unwrap()))
        }
        fn set_fuel(&mut self, fuel: i64) {
            let f = self
                .inst
                .get_func(&self.store, "__fuel_set")
                .expect("lua.wasm is metered");
            f.call(&mut self.store, &[Val::I64(fuel)], &mut []).unwrap();
        }
        fn fuel(&mut self) -> i64 {
            let f = self
                .inst
                .get_func(&self.store, "__fuel_get")
                .expect("lua.wasm is metered");
            let mut r = [Val::I64(0)];
            f.call(&mut self.store, &[], &mut r).unwrap();
            r[0].i64().unwrap()
        }
        fn read(&mut self, at: u32, len: usize) -> Vec<u8> {
            self.mem.data(&self.store)[at as usize..at as usize + len].to_vec()
        }
        fn write(&mut self, at: u32, bytes: &[u8]) {
            self.mem.data_mut(&mut self.store)[at as usize..at as usize + bytes.len()]
                .copy_from_slice(bytes);
        }
        fn host(&mut self) -> &mut Host {
            self.store.data_mut()
        }
        fn data_word(&mut self, name: &str) -> u32 {
            self.inst
                .get_global(&self.store, name)
                .unwrap_or_else(|| panic!("no data word {name}"))
                .get(&self.store)
                .i32()
                .unwrap() as u32
        }
        fn reinstantiate(&mut self) {
            self.inst = self
                .linker
                .instantiate_and_start(&mut self.store, &self.module)
                .unwrap();
        }
    }
}

#[cfg(feature = "jit")]
pub mod jit {
    use super::*;
    use wasmtime::{
        Caller, Config, Engine, Linker, Memory, MemoryType, Module, Ref, RefType, Store, Table,
        TableType, Val,
    };

    pub struct Wasmtime {
        store: Store<Host>,
        inst: wasmtime::Instance,
        linker: Linker<Host>,
        module: Module,
        mem: Memory,
    }

    /// The module under wasmtime, with core's settings (core/src/wasm.rs).
    pub fn lua(mods: &[ModSpec]) -> Lua<Wasmtime> {
        let mut cfg = Config::new();
        cfg.cranelift_opt_level(wasmtime::OptLevel::Speed);
        cfg.max_wasm_stack(256 << 20);
        cfg.async_stack_size(256 << 20);
        cfg.cranelift_nan_canonicalization(false);
        let engine = Engine::new(&cfg).unwrap();
        let wasm = module_bytes();
        let module = Module::new(&engine, &wasm).unwrap();
        let mut store = Store::new(&engine, Host::default());
        let pages = pages(mods);
        let mem = Memory::new(&mut store, MemoryType::new(pages, Some(pages)).unwrap()).unwrap();
        let n = TABLE;
        let table = Table::new(
            &mut store,
            TableType::new(RefType::FUNCREF, n, Some(n)).unwrap(),
            Ref::Func(None),
        )
        .unwrap();
        let mut linker = Linker::<Host>::new(&engine);
        linker.define(&store, "env", "memory", mem).unwrap();
        linker
            .define(&store, "env", "__indirect_function_table", table)
            .unwrap();
        hooks_imports!(linker, mem, Caller, |e: String| wasmtime::Error::msg(e));
        let inst = linker.instantiate(&mut store, &module).unwrap();
        Lua::with(
            Wasmtime {
                store,
                inst,
                linker,
                module,
                mem,
            },
            mods,
        )
    }

    impl Runtime for Wasmtime {
        fn call(&mut self, name: &str, args: &[i32]) -> Result<i32, Trap> {
            let f = self
                .inst
                .get_func(&mut self.store, name)
                .unwrap_or_else(|| panic!("no export {name}"));
            let a: Vec<Val> = args.iter().map(|&x| Val::I32(x)).collect();
            let mut r = vec![Val::I32(0); f.ty(&self.store).results().len()];
            f.call(&mut self.store, &a, &mut r)
                .map_err(|e| Trap(format!("{e:?}")))?;
            Ok(r.first().map_or(0, |v| v.unwrap_i32()))
        }
        fn set_fuel(&mut self, fuel: i64) {
            let f = self
                .inst
                .get_func(&mut self.store, "__fuel_set")
                .expect("lua.wasm is metered");
            f.call(&mut self.store, &[Val::I64(fuel)], &mut []).unwrap();
        }
        fn fuel(&mut self) -> i64 {
            let f = self
                .inst
                .get_func(&mut self.store, "__fuel_get")
                .expect("lua.wasm is metered");
            let mut r = [Val::I64(0)];
            f.call(&mut self.store, &[], &mut r).unwrap();
            r[0].unwrap_i64()
        }
        fn read(&mut self, at: u32, len: usize) -> Vec<u8> {
            self.mem.data(&self.store)[at as usize..at as usize + len].to_vec()
        }
        fn write(&mut self, at: u32, bytes: &[u8]) {
            self.mem.data_mut(&mut self.store)[at as usize..at as usize + bytes.len()]
                .copy_from_slice(bytes);
        }
        fn host(&mut self) -> &mut Host {
            self.store.data_mut()
        }
        fn data_word(&mut self, name: &str) -> u32 {
            self.inst
                .get_global(&mut self.store, name)
                .unwrap_or_else(|| panic!("no data word {name}"))
                .get(&mut self.store)
                .unwrap_i32() as u32
        }
        fn reinstantiate(&mut self) {
            self.inst = self
                .linker
                .instantiate(&mut self.store, &self.module)
                .unwrap();
        }
    }
}
