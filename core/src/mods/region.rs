//! The mod region (`specs/mods.md`, section 3): its layout, what the resolution writes in it, the seeding of the script streams
//! (`specs/hooks.md`, section 4.7) and the sync step and sync hash with mods (sections 3.5 and 5.3).
use super::manifest::{Filter, PartKind};
use super::resolve::Resolved;
use super::{h_sync, Digest, HOOKS};

/// *N*: the hook ids of the `hooks` version this engine implements.
pub const N: u32 = 19;
pub const MAGIC: u32 = 0x524d_5442;
pub const RECORD: u32 = 1048;
pub const LUA_WINDOW: u32 = 3145728;
/// The Lua module's fixed place, so one build with a fixed GLOBAL_BASE fits every set.
pub const LUA_WINDOW_AT: u32 = 65536;
/// The function-table slots the Lua module takes from `table_size`, before the handler modules' 32 each.
pub const LUA_TABLE_SLOTS: u32 = 256;
pub const CUSTOM_KEY_AREA: u32 = 4194304;
pub const MAX_SIZE: u64 = 1 << 30;

pub const HASHED: u32 = 1;
pub const HASHED_IN_TURN: u32 = 2;

fn up(x: u64, a: u64) -> u64 {
    x.div_ceil(a) * a
}

/// What the layout follows from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// Per mod, in load order: its settings, the size of its store and of its Lua arena.
    pub mods: Vec<(u32, u32, u32)>,
    pub handler_modules: u32,
    /// The manifest's `window`.
    pub window: u32,
    pub has_lua: bool,
    pub custom_keys: bool,
    /// The hook id of each handler, in the hook handler order.
    pub handlers: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub id: u32,
    pub off: u32,
    pub len: u32,
    pub flags: u32,
}

/// Where one mod's state lies, as offsets from the region's start (0 for none).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModAt {
    pub settings: u32,
    pub settings_count: u32,
    pub record: u32,
    pub store: u32,
    pub store_size: u32,
    pub arena: u32,
    pub arena_size: u32,
    pub store_digest: u32,
    pub arena_digest: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub size: u32,
    pub directory: u32,
    pub sections: Vec<Section>,
    pub mods: Vec<ModAt>,
    pub handler_windows: Vec<u32>,
    pub lua_window: u32,
    pub custom_keys: u32,
    /// The interest bitset of each hook that has a handler: its id and offset.
    pub bitsets: Vec<(u32, u32)>,
    /// The filter record of each handler, in the hook handler order.
    pub filters: Vec<u32>,
    /// Word *h* of the hook-active words: the handlers on hook *h*.
    pub counts: [u32; N as usize],
}

fn range_of(hook: u32) -> u32 {
    HOOKS.iter().find(|h| h.1 == hook).map_or(0, |h| h.2)
}

impl Layout {
    pub fn section(&self, id: u32) -> Option<Section> {
        self.sections.iter().copied().find(|s| s.id == id)
    }

    /// The bytes of the sync span: from the sync prefix to the end of the digests, or of the hook state records.
    pub fn sync_span(&self) -> (u32, u32) {
        let start = self.section(15).map_or(0, |s| s.off);
        let end = self.section(17).or(self.section(16)).map_or(start + 64, |s| s.off + s.len);
        (start, end)
    }

    /// The layout of section 3.4; an error when the region would be larger than 1 GiB.
    pub fn of(s: &Shape) -> Result<Layout, String> {
        let p = up(4 * (1 + 2 * N as u64), 64);
        let m = s.mods.len() as u64;
        let mut l = Layout { counts: [0; N as usize], ..Default::default() };
        for h in &s.handlers {
            l.counts[*h as usize - 1] += 1;
        }
        let hooks_used: Vec<u32> = (1..=N).filter(|h| l.counts[*h as usize - 1] > 0).collect();
        // each section: id, alignment, flags, and the sizes of its items, each at a multiple of the item alignment
        type Plan = (u32, u64, u32, u64, Vec<u64>);
        let mut plan: Vec<Plan> = vec![
            (1, 64, 0, 64, vec![64 * m]),
            (2, 64, 0, 64, vec![4 * s.mods.iter().map(|x| x.0 as u64).sum::<u64>()]),
            (4, 65536, 0, 65536, if s.has_lua { vec![LUA_WINDOW as u64] } else { vec![] }),
            (3, 65536, 0, 65536, vec![s.window as u64; s.handler_modules as usize]),
            (5, 64, 0, 64, if s.custom_keys { vec![CUSTOM_KEY_AREA as u64] } else { vec![] }),
            (6, 64, 0, 64, s.mods.iter().filter(|x| x.1 > 0).map(|x| x.1 as u64).collect()),
            (15, 64, HASHED, 64, vec![64]),
            (16, 64, HASHED, 64, vec![RECORD as u64 * m]),
            (17, 8, HASHED, 8, vec![32 * (s.mods.iter().filter(|x| x.1 > 0).count() + s.mods.iter().filter(|x| x.2 > 0).count()) as u64]),
            (18, 64, 0, 64, hooks_used.iter().map(|h| range_of(*h) as u64 / 8).collect()),
            (19, 64, 0, 64, s.handlers.iter().map(|h| 80 + range_of(*h) as u64 / 8).collect()),
            (32, 65536, HASHED_IN_TURN, 65536, s.mods.iter().filter(|x| x.2 > 0).map(|x| x.2 as u64).collect()),
        ];
        plan.retain(|(.., items)| items.iter().sum::<u64>() > 0);
        l.directory = (128 + p) as u32;
        let mut cursor = 128 + p + 16 * plan.len() as u64;
        let mut items_at: Vec<(u32, Vec<u64>)> = Vec::new();
        for (id, align, flags, item_align, items) in &plan {
            let off = up(cursor, *align);
            let mut at = off;
            let mut offs = Vec::new();
            for (i, n) in items.iter().enumerate() {
                if i > 0 {
                    at = up(at, *item_align);
                }
                offs.push(at);
                at += n;
            }
            let len = at - off;
            if at > MAX_SIZE {
                return Err(format!("mods: the mod region would be {at} bytes, more than 1073741824"));
            }
            l.sections.push(Section { id: *id, off: off as u32, len: len as u32, flags: *flags });
            items_at.push((*id, offs));
            cursor = at;
        }
        if let Some(lua) = l.section(4).filter(|x| x.off != LUA_WINDOW_AT) {
            return Err(format!("mods: the settings leave no room for the Lua window at {LUA_WINDOW_AT}: it would be at {}", lua.off));
        }
        l.sections.sort_by_key(|x| x.id);
        let size = up(cursor, 65536);
        if size > MAX_SIZE {
            return Err(format!("mods: the mod region would be {size} bytes, more than 1073741824"));
        }
        l.size = size as u32;
        let items = |id: u32| items_at.iter().find(|(i, _)| *i == id).map(|(_, v)| v.iter().map(|x| *x as u32).collect::<Vec<u32>>()).unwrap_or_default();
        let (stores, arenas) = (items(6), items(32));
        let digests = l.section(17).map_or(0, |s| s.off);
        let (mut si, mut ai, mut settings) = (0usize, 0usize, l.section(2).map_or(0, |s| s.off));
        let store_count = s.mods.iter().filter(|x| x.1 > 0).count() as u32;
        let records = l.section(16).map_or(0, |s| s.off);
        for (i, (n, store, arena)) in s.mods.iter().enumerate() {
            let mut a = ModAt { settings_count: *n, record: records + RECORD * i as u32, store_size: *store, arena_size: *arena, ..Default::default() };
            if *n > 0 {
                a.settings = settings;
                settings += 4 * n;
            }
            if *store > 0 {
                a.store = stores[si];
                a.store_digest = digests + 32 * si as u32;
                si += 1;
            }
            if *arena > 0 {
                a.arena = arenas[ai];
                a.arena_digest = digests + 32 * (store_count + ai as u32);
                ai += 1;
            }
            l.mods.push(a);
        }
        l.handler_windows = items(3);
        l.lua_window = items(4).first().copied().unwrap_or(0);
        l.custom_keys = items(5).first().copied().unwrap_or(0);
        l.bitsets = hooks_used.iter().copied().zip(items(18)).collect();
        l.filters = items(19);
        Ok(l)
    }
}

impl Shape {
    pub fn of(r: &Resolved, window: u32) -> Shape {
        Shape {
            mods: r.mods.iter().map(|m| (m.values.len() as u32, m.manifest.store, m.manifest.arena_size())).collect(),
            handler_modules: r.handler_modules().len() as u32,
            window,
            has_lua: r.has_lua,
            custom_keys: r.mods.iter().any(|m| m.manifest.data_keys.is_some()),
            handlers: r.handlers.iter().map(|h| h.hook).collect(),
        }
    }
}

/// The region of a match: where it starts, its layout and the set it was laid out for.
#[derive(Clone, Debug)]
pub struct Region {
    pub base: u32,
    pub layout: Layout,
    pub digest: Digest,
    pub table_size: u32,
    /// Per handler, in the hook handler order: its hook, its mod and its filter.
    handlers: Vec<(u32, u32, Subjects)>,
    words: Vec<Vec<u32>>,
    mod_digests: Vec<Digest>,
}

/// A handler's filter as the resolution knows it.
#[derive(Clone, Debug)]
enum Subjects {
    Every,
    Listed(Vec<i64>),
    /// Filled at the mods' load point, from the custom keys.
    Key(String),
    /// A Lua handler, whose script registers its filter at the match load: the empty set until then.
    Unregistered,
}

/// What the region needs of the shared memory: words and bytes at linear addresses.
pub trait Memory {
    fn w32(&self, a: u32, v: u32);
    fn write(&self, a: u32, b: &[u8]);
    fn read(&self, a: u32, n: usize) -> Vec<u8>;
    fn fill(&self, a: u32, n: usize, v: u8);
}

impl Region {
    pub fn new(r: &Resolved, base: u32, window: u32, table_size: u32) -> Result<Region, String> {
        let layout = Layout::of(&Shape::of(r, window))?;
        let handlers = r
            .handlers
            .iter()
            .map(|h| {
                let m = &r.mods[h.mod_index].manifest;
                let is_lua = m.parts.iter().any(|p| p.name() == Some(m.hooks[h.index].part.as_str()) && matches!(p.kind, PartKind::Lua { .. }));
                let s = match &m.hooks[h.index].filter {
                    _ if is_lua => Subjects::Unregistered,
                    None => Subjects::Every,
                    Some(Filter::Subjects(s)) if s.is_empty() => Subjects::Every,
                    Some(Filter::Subjects(s)) => Subjects::Listed(s.clone()),
                    Some(Filter::Key(k)) => Subjects::Key(k.clone()),
                };
                (h.hook, h.mod_index as u32, s)
            })
            .collect();
        Ok(Region {
            base,
            layout,
            digest: r.digest,
            table_size,
            handlers,
            words: r.mods.iter().map(|m| m.values.iter().map(|v| v.word()).collect()).collect(),
            mod_digests: r.mods.iter().map(|m| m.digest).collect(),
        })
    }

    pub fn pages(&self) -> u32 {
        self.layout.size / 65536
    }

    /// `g_hookWords`: the address of hook-active word 0.
    pub fn hook_words(&self) -> u32 {
        self.base + 128
    }

    /// The address of a handler module's window, its `__memory_base` (section 3.4). It has a function table of its own, none of the shared table.
    pub fn handler_base(&self, j: usize) -> u32 {
        self.base + self.layout.handler_windows[j]
    }

    /// Writes what the resolution writes (section 4.3, step 6): the header, the options record, the hook-active words, the
    /// directory, the mod table, the mod settings, the sync prefix and the custom-key area's first word.
    pub fn write(&self, mem: &dyn Memory, options: &[u32; 16]) {
        let (b, l) = (self.base, &self.layout);
        mem.fill(b, l.size as usize, 0);
        mem.w32(b, MAGIC);
        mem.w32(b + 4, 1);
        mem.w32(b + 8, l.size);
        mem.w32(b + 12, l.mods.len() as u32);
        mem.write(b + 16, &self.digest);
        mem.w32(b + 56, l.sections.len() as u32);
        mem.w32(b + 60, l.directory);
        for (i, w) in options.iter().enumerate() {
            mem.w32(b + 64 + 4 * i as u32, *w);
        }
        mem.w32(b + 128, N);
        for h in 1..=N {
            mem.w32(b + 128 + 4 * h, l.counts[h as usize - 1]);
            if let Some((_, off)) = l.bitsets.iter().find(|(id, _)| *id == h) {
                mem.w32(b + 128 + 4 * (N + h), b + off);
            }
        }
        for (k, s) in l.sections.iter().enumerate() {
            let e = b + l.directory + 16 * k as u32;
            for (i, v) in [s.id, s.off, s.len, s.flags].iter().enumerate() {
                mem.w32(e + 4 * i as u32, *v);
            }
        }
        let table = l.section(1).map_or(0, |s| s.off);
        for (i, a) in l.mods.iter().enumerate() {
            let e = b + table + 64 * i as u32;
            mem.write(e, &self.mod_digest(i));
            for (k, v) in [a.settings, a.settings_count, a.record, a.store, a.store_size, a.arena, a.arena_size].iter().enumerate() {
                mem.w32(e + 32 + 4 * k as u32, *v);
            }
            for (k, w) in self.words[i].iter().enumerate() {
                mem.w32(b + a.settings + 4 * k as u32, *w);
            }
        }
        let prefix = b + l.section(15).map_or(0, |s| s.off);
        mem.write(prefix, b"btm sync 1");
        mem.write(prefix + 16, &self.digest);
        if l.custom_keys != 0 {
            mem.w32(b + l.custom_keys, 64);
        }
    }

    /// Writes the handler filters and the interest bitsets (`specs/hooks.md`, section 3.5), at the mods' load point.
    pub fn write_filters(&self, mem: &dyn Memory) {
        self.write_records(mem);
        self.write_bitsets(mem);
    }

    /// Writes every handler filter record but a Lua handler's bytes 8 on, which hold the empty set until its script's
    /// filter is written: a key filter holds the subjects whose custom-key list has the key, read from the tables the match
    /// load made.
    pub fn write_records(&self, mem: &dyn Memory) {
        let (b, l) = (self.base, &self.layout);
        if let Some(s) = l.section(19) {
            mem.fill(b + s.off, s.len as usize, 0);
        }
        let r32 = |a: u32| u32::from_le_bytes(mem.read(a, 4).try_into().unwrap_or([0; 4]));
        for (k, (hook, m, filter)) in self.handlers.iter().enumerate() {
            let r = range_of(*hook);
            let f = b + l.filters[k];
            mem.w32(f, *hook);
            mem.w32(f + 4, *m);
            let mut subjects: Vec<u32> = Vec::new();
            match filter {
                Subjects::Every => {}
                Subjects::Listed(s) => {
                    mem.w32(f + 8, 1);
                    subjects = s.iter().filter(|x| (0..r as i64).contains(x)).map(|x| *x as u32).collect();
                }
                Subjects::Key(key) => {
                    mem.w32(f + 8, 2);
                    mem.w32(f + 12, key.len() as u32);
                    let key = key.to_ascii_lowercase();
                    mem.write(f + 16, key.as_bytes());
                    let table = r32(b + if *hook == 1 { 52 } else { 48 });
                    if table != 0 {
                        for s in 0..r32(table).min(r) {
                            let list = r32(table + 4 + 4 * s);
                            if list != 0 && (0..r32(list)).any(|e| {
                                let e = list + 4 + 16 * e;
                                mem.read(r32(e), r32(e + 4) as usize) == key.as_bytes()
                            }) {
                                subjects.push(s);
                            }
                        }
                    }
                }
                Subjects::Unregistered => mem.w32(f + 8, 1),
            }
            for s in subjects {
                set_bit(mem, f + 80, s);
            }
        }
    }

    /// Writes a Lua handler's record as the empty set: `kind` 1 and every subject bit 0.
    pub fn write_empty(&self, mem: &dyn Memory, k: usize) {
        let f = self.base + self.layout.filters[k];
        mem.fill(f + 8, 72 + range_of(self.handlers[k].0) as usize / 8, 0);
        mem.w32(f + 8, 1);
    }

    /// Writes the interest bitsets from the handler filter records.
    pub fn write_bitsets(&self, mem: &dyn Memory) {
        let (b, l) = (self.base, &self.layout);
        if let Some(s) = l.section(18) {
            mem.fill(b + s.off, s.len as usize, 0);
        }
        for (k, (hook, ..)) in self.handlers.iter().enumerate() {
            let Some(bs) = l.bitsets.iter().find(|(id, _)| id == hook).map(|(_, o)| b + o) else { continue };
            let n = range_of(*hook) as usize / 8;
            let f = b + l.filters[k];
            if u32::from_le_bytes(mem.read(f + 8, 4).try_into().unwrap_or([0; 4])) == 0 {
                mem.fill(bs, n, 0xff);
                continue;
            }
            let (have, add) = (mem.read(bs, n), mem.read(f + 80, n));
            let or: Vec<u8> = have.iter().zip(&add).map(|(a, x)| a | x).collect();
            mem.write(bs, &or);
        }
    }

    fn mod_digest(&self, i: usize) -> Digest {
        self.mod_digests.get(i).copied().unwrap_or([0; 32])
    }

    /// The match load's part (`specs/hooks.md`, section 4.7): every hook state record, store, digest and arena back to 0, each
    /// store's digest then that of its zero bytes, the prefix's sync hash 0, and each mod's script stream seeded from `game_seed` and the mod-set digest; the custom-key
    /// area zero-filled but its first free offset, 64, and the custom-key words 0 (section 3.4).
    pub fn start_match(&self, mem: &dyn Memory, game_seed: u32) {
        let (b, l) = (self.base, &self.layout);
        for id in [5, 6, 16, 17, 32] {
            if let Some(s) = l.section(id) {
                mem.fill(b + s.off, s.len as usize, 0);
            }
        }
        mem.write(b + 48, &[0; 8]);
        if l.custom_keys != 0 {
            mem.w32(b + l.custom_keys, 64);
        }
        let prefix = b + l.section(15).map_or(0, |s| s.off);
        mem.write(prefix + 48, &[0; 8]);
        for a in l.mods.iter().filter(|a| a.store_size > 0) {
            mem.write(b + a.store_digest, &h_sync(&vec![0; a.store_size as usize]));
        }
        let mut s = game_seed as u64 ^ u64::from_le_bytes(self.digest[..8].try_into().unwrap_or([0; 8]));
        for a in &l.mods {
            let v = splitmix64(&mut s);
            mem.write(b + a.record + 8, &v.to_le_bytes());
        }
    }

    /// Sets mod `i`'s `storeMarked` (`specs/hooks.md`, section 3.2), as a `StoreWrite` to its store does.
    pub fn mark_store(&self, mem: &dyn Memory, i: usize) {
        if let Some(a) = self.layout.mods.get(i) {
            mem.w32(self.base + a.record + 20, 1);
        }
    }

    /// The end of the match load (section 3.5): every store's digest made and its mark cleared, then every arena digest of a
    /// mod not dropped, so ticks 0 and 1, which are sync ticks, hash what the load left.
    pub fn load_digests(&self, mem: &dyn Memory) {
        let (b, l) = (self.base, &self.layout);
        let r32 = |a: u32| u32::from_le_bytes(mem.read(a, 4).try_into().unwrap_or([0; 4]));
        for a in l.mods.iter().filter(|a| a.store_size > 0) {
            mem.write(b + a.store_digest, &h_sync(&mem.read(b + a.store, a.store_size as usize)));
            mem.w32(b + a.record + 20, 0);
        }
        for a in l.mods.iter().filter(|a| a.arena_size > 0 && r32(b + a.record) == 0) {
            let mark = r32(b + a.arena).min(a.arena_size);
            mem.write(b + a.arena_digest, &h_sync(&mem.read(b + a.arena, mark as usize)));
        }
    }

    /// The end of tick `tick` in a match whose sync ticks are `every` apart: the digest step unless it is a sync tick.
    pub fn end_of_tick(&self, mem: &dyn Memory, tick: u32, every: u32) {
        if !crate::play::lockstep::is_sync_tick(tick, every) {
            let every = every.max(1);
            self.digest_step(mem, tick % every, every);
        }
    }

    /// The digest step at the end of a tick that is not a sync tick (section 3.5), at `position` in a cycle of `every`
    /// ticks: every marked store's digest, its mark cleared, then the arena digests of the mods whose turn it is.
    pub fn digest_step(&self, mem: &dyn Memory, position: u32, every: u32) {
        let (b, l) = (self.base, &self.layout);
        let r32 = |a: u32| u32::from_le_bytes(mem.read(a, 4).try_into().unwrap_or([0; 4]));
        for a in l.mods.iter().filter(|a| a.store_size > 0 && r32(b + a.record + 20) != 0) {
            let d = h_sync(&mem.read(b + a.store, a.store_size as usize));
            mem.write(b + a.store_digest, &d);
            mem.w32(b + a.record + 20, 0);
        }
        if every < 2 {
            return;
        }
        for (i, a) in l.mods.iter().enumerate() {
            if a.arena_size > 0 && position == 1 + i as u32 % (every - 1) && r32(b + a.record) == 0 {
                let mark = r32(b + a.arena).min(a.arena_size);
                let d = h_sync(&mem.read(b + a.arena, mark as usize));
                mem.write(b + a.arena_digest, &d);
            }
        }
    }

    /// The sync hash with mods of a sync tick (section 5.3): `without_mods` into the prefix, then the first 8 bytes of
    /// `H_sync` of the sync span, little-endian, the digests as they stand.
    pub fn sync_hash(&self, mem: &dyn Memory, without_mods: u64) -> u64 {
        let prefix = self.base + self.layout.section(15).map_or(0, |s| s.off);
        mem.write(prefix + 48, &without_mods.to_le_bytes());
        let (s, e) = self.layout.sync_span();
        let d = h_sync(&mem.read(self.base + s, (e - s) as usize));
        u64::from_le_bytes(d[..8].try_into().unwrap_or([0; 8]))
    }
}

fn set_bit(mem: &dyn Memory, at: u32, s: u32) {
    let a = at + s / 8;
    let v = mem.read(a, 1)[0] | (1 << (s % 8));
    mem.write(a, &[v]);
}

/// SplitMix64 (`specs/hooks.md`, section 5): the next output, the state advanced.
pub fn splitmix64(x: &mut u64) -> u64 {
    *x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Vm(RefCell<Vec<u8>>, u32);

    impl Memory for Vm {
        fn w32(&self, a: u32, v: u32) {
            self.write(a, &v.to_le_bytes());
        }
        fn write(&self, a: u32, b: &[u8]) {
            let a = (a - self.1) as usize;
            self.0.borrow_mut()[a..a + b.len()].copy_from_slice(b);
        }
        fn read(&self, a: u32, n: usize) -> Vec<u8> {
            let a = (a - self.1) as usize;
            self.0.borrow()[a..a + n].to_vec()
        }
        fn fill(&self, a: u32, n: usize, v: u8) {
            let a = (a - self.1) as usize;
            self.0.borrow_mut()[a..a + n].fill(v);
        }
    }

    impl Vm {
        fn r32(&self, a: u32) -> u32 {
            u32::from_le_bytes(self.read(a, 4).try_into().unwrap())
        }
    }

    /// Example 3 of section 7: one mod with one setting, a store of 1000 bytes, no lua part and one handler module with one
    /// handler, on `CanTarget` with no filter.
    fn example_3() -> Shape {
        Shape { mods: vec![(1, 1000, 0)], handler_modules: 1, window: 32768, has_lua: false, custom_keys: false, handlers: vec![1] }
    }

    #[test]
    fn the_layout_of_example_3() {
        let l = Layout::of(&example_3()).unwrap();
        assert_eq!(l.directory, 320);
        let ids: Vec<u32> = l.sections.iter().map(|s| s.id).collect();
        assert_eq!(ids, [1, 2, 3, 6, 15, 16, 17, 18, 19]);
        let at = |id| l.section(id).map(|s| (s.off, s.len)).unwrap();
        assert_eq!(at(1), (512, 64));
        assert_eq!(at(2), (576, 4));
        assert_eq!(at(3), (65536, 32768));
        assert_eq!(at(6), (98304, 1000));
        assert_eq!(at(15), (99328, 64));
        assert_eq!(at(16), (99392, 1048));
        assert_eq!(at(17), (100440, 32));
        assert_eq!(at(18), (100480, 32));
        assert_eq!(at(19), (100544, 112));
        assert_eq!(l.size, 131072);
        assert_eq!(l.sync_span(), (99328, 100472));
        assert_eq!(l.mods[0], ModAt { settings: 576, settings_count: 1, record: 99392, store: 98304, store_size: 1000, arena: 0, arena_size: 0, store_digest: 100440, arena_digest: 0 });
        assert_eq!(l.counts, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let flags: Vec<u32> = l.sections.iter().map(|s| s.flags).collect();
        assert_eq!(flags, [0, 0, 0, 0, 1, 1, 1, 0, 0]);
    }

    #[test]
    fn the_region_of_example_3_in_memory() {
        let base = 689569792;
        let l = Layout::of(&example_3()).unwrap();
        assert_eq!(6426 + 4096 + l.size / 65536, 10524);
        let r = Region {
            base,
            layout: l.clone(),
            digest: [7; 32],
            table_size: 560,
            handlers: vec![(1, 0, Subjects::Every)],
            words: vec![vec![25]],
            mod_digests: vec![[9; 32]],
        };
        assert_eq!(r.handler_base(0), 689635328);
        assert_eq!(r.hook_words(), base + 128);
        let vm = Vm(RefCell::new(vec![0; l.size as usize]), base);
        let mut options = [0u32; 16];
        options[0] = 1;
        r.write(&vm, &options);
        r.write_filters(&vm);
        assert_eq!(&vm.read(base, 4), b"BTMR");
        assert_eq!([vm.r32(base + 4), vm.r32(base + 8), vm.r32(base + 12)], [1, 131072, 1]);
        assert_eq!(vm.read(base + 16, 32), [7; 32]);
        assert_eq!([vm.r32(base + 48), vm.r32(base + 52), vm.r32(base + 56), vm.r32(base + 60)], [0, 0, 9, 320]);
        assert_eq!(vm.r32(base + 64), 1);
        assert_eq!(vm.r32(base + 128), 19);
        assert_eq!(vm.r32(base + 132), 1);
        assert_eq!(vm.r32(base + 128 + 4 * 20), 689670272);
        assert_eq!(vm.read(base + 100480, 32), [0xff; 32]);
        assert_eq!([vm.r32(base + 320), vm.r32(base + 324), vm.r32(base + 328), vm.r32(base + 332)], [1, 512, 64, 0]);
        let e = base + 512;
        assert_eq!(vm.read(e, 32), [9; 32]);
        let words: Vec<u32> = (0..8).map(|k| vm.r32(e + 32 + 4 * k)).collect();
        assert_eq!(words, [576, 1, 99392, 98304, 1000, 0, 0, 0]);
        assert_eq!(vm.r32(base + 576), 25);
        assert_eq!(&vm.read(base + 99328, 16), b"btm sync 1\0\0\0\0\0\0");
        assert_eq!(vm.r32(base + 100544), 1);
        r.start_match(&vm, 1);
        assert_eq!(super::super::hex(&vm.read(base + 100440, 32)), "e8d303b248309a611deca3391a7b07adfca71e98d91e216bd23dab50a4765ee3");
        let h = r.sync_hash(&vm, 0x1122334455667788);
        assert_eq!(vm.read(base + 99328 + 48, 8), 0x1122334455667788u64.to_le_bytes());
        let span = vm.read(base + 99328, 1144);
        assert_eq!(h, u64::from_le_bytes(h_sync(&span)[..8].try_into().unwrap()));
    }

    #[test]
    fn arenas_are_hashed_in_turn_and_a_dropped_mod_keeps_its_digest() {
        let s = Shape { mods: vec![(0, 0, 1048576), (0, 64, 0), (0, 0, 1048576)], window: 32768, has_lua: true, ..Default::default() };
        let l = Layout::of(&s).unwrap();
        let ids: Vec<u32> = l.sections.iter().map(|s| s.id).collect();
        assert_eq!(ids, [1, 4, 6, 15, 16, 17, 32]);
        assert_eq!(l.section(32).unwrap().flags, HASHED_IN_TURN);
        assert_eq!(l.mods[1].store_digest, l.section(17).unwrap().off);
        assert_eq!(l.mods[0].arena_digest, l.section(17).unwrap().off + 32);
        assert_eq!(l.mods[2].arena_digest, l.section(17).unwrap().off + 64);
        assert_eq!(l.mods[0].arena % 65536, 0);
        assert_eq!(l.mods[2].arena, l.mods[0].arena + 1048576);
        let r = Region { base: 0, layout: l.clone(), digest: [0; 32], table_size: 560, handlers: vec![], words: vec![vec![]; 3], mod_digests: vec![[0; 32]; 3] };
        let vm = Vm(RefCell::new(vec![0; l.size as usize]), 0);
        r.write(&vm, &[0; 16]);
        r.start_match(&vm, 1);
        let (a0, a2) = (l.mods[0], l.mods[2]);
        vm.w32(a0.arena, 64);
        vm.w32(a2.arena, 128);
        r.digest_step(&vm, 1, 30);
        assert_eq!(vm.read(a0.arena_digest, 32), h_sync(&vm.read(a0.arena, 64)));
        assert_eq!(vm.read(a2.arena_digest, 32), [0; 32], "mod 2's turn is position 3");
        r.digest_step(&vm, 3, 30);
        let d2 = h_sync(&vm.read(a2.arena, 128));
        assert_eq!(vm.read(a2.arena_digest, 32), d2);
        vm.w32(a2.record, 1);
        vm.w32(a2.arena, 192);
        r.digest_step(&vm, 3, 30);
        assert_eq!(vm.read(a2.arena_digest, 32), d2, "a dropped mod's digest stays");
        let turns = |i: u32| (1..30).filter(|p| *p == 1 + i % 29).collect::<Vec<_>>();
        assert_eq!((turns(0), turns(28), turns(29)), (vec![1], vec![29], vec![1]));
    }

    fn lua_and_store() -> (Region, Vm) {
        let s = Shape { mods: vec![(0, 64, 1048576), (0, 0, 1048576)], window: 32768, has_lua: true, ..Default::default() };
        let l = Layout::of(&s).unwrap();
        let r = Region { base: 0, layout: l.clone(), digest: [0; 32], table_size: 560, handlers: vec![], words: vec![vec![]; 2], mod_digests: vec![[0; 32]; 2] };
        let vm = Vm(RefCell::new(vec![0; l.size as usize]), 0);
        r.write(&vm, &[0; 16]);
        r.start_match(&vm, 1);
        vm.w32(l.mods[0].arena, 128);
        vm.w32(l.mods[1].arena, 128);
        (r, vm)
    }

    fn digests(r: &Region, vm: &Vm) -> Vec<u8> {
        let d = r.layout.section(17).unwrap();
        vm.read(d.off, d.len as usize)
    }

    #[test]
    fn no_digest_is_made_on_a_sync_tick() {
        let (r, vm) = lua_and_store();
        let a = r.layout.mods[0];
        for t in 0u32..=90 {
            vm.write(a.arena + 64, &(t + 100).to_le_bytes());
            vm.write(a.store, &(t + 100).to_le_bytes());
            r.mark_store(&vm, 0);
            let before = digests(&r, &vm);
            r.end_of_tick(&vm, t, 30);
            let sync = t <= 1 || t % 30 == 0;
            assert_eq!(digests(&r, &vm) == before, sync, "tick {t}");
            assert_eq!(vm.r32(a.record + 20), sync as u32, "tick {t}: storeMarked");
        }
    }

    #[test]
    fn the_end_of_the_load_makes_every_digest() {
        let (r, vm) = lua_and_store();
        let (a0, a1) = (r.layout.mods[0], r.layout.mods[1]);
        vm.write(a0.store, &[3; 64]);
        r.mark_store(&vm, 0);
        vm.write(a1.arena + 64, &[4; 8]);
        vm.w32(a0.record, 1);
        r.load_digests(&vm);
        assert_eq!(vm.read(a0.store_digest, 32), h_sync(&[3; 64]));
        assert_eq!(vm.r32(a0.record + 20), 0);
        assert_eq!(vm.read(a1.arena_digest, 32), h_sync(&vm.read(a1.arena, 128)));
        assert_eq!(vm.read(a0.arena_digest, 32), [0; 32], "a mod dropped during the load keeps its digest");
    }

    #[test]
    fn a_store_written_on_a_sync_tick_is_hashed_the_tick_after() {
        let (r, vm) = lua_and_store();
        let a = r.layout.mods[0];
        vm.write(a.store, &[5; 64]);
        r.mark_store(&vm, 0);
        r.end_of_tick(&vm, 30, 30);
        assert_eq!(vm.read(a.store_digest, 32), h_sync(&[0; 64]));
        r.end_of_tick(&vm, 31, 30);
        assert_eq!(vm.read(a.store_digest, 32), h_sync(&[5; 64]));
        assert_eq!(vm.r32(a.record + 20), 0);
    }

    #[test]
    fn an_arena_change_is_caught_at_the_sync_tick_after_its_turn() {
        let run = |change: Option<u32>| {
            let (r, vm) = lua_and_store();
            let mut hashes = vec![];
            for t in 0..=90 {
                if change == Some(t) {
                    vm.write(r.layout.mods[1].arena + 64, &[1]);
                }
                r.end_of_tick(&vm, t, 30);
                if t <= 1 || t % 30 == 0 {
                    hashes.push((t, r.sync_hash(&vm, 0)));
                }
            }
            hashes
        };
        let (same, changed) = (run(None), run(Some(33)));
        let first = same.iter().zip(&changed).find(|(a, b)| a != b).map(|(a, _)| a.0);
        assert_eq!(first, Some(90), "mod 1's turn is position 2: tick 62, after its change at 33 and its turn at 32");
        assert_eq!(run(Some(31)).iter().zip(&same).find(|(a, b)| a != b).map(|(a, _)| a.0), Some(60));
    }

    #[test]
    fn a_restored_region_keeps_its_marks() {
        let (r, vm) = lua_and_store();
        let a = r.layout.mods[0];
        vm.write(a.store, &[9; 64]);
        r.mark_store(&vm, 0);
        r.end_of_tick(&vm, 60, 30);
        let saved = vm.0.borrow().clone();
        let back = Vm(RefCell::new(saved), 0);
        assert_eq!(back.r32(a.record + 20), 1);
        r.end_of_tick(&back, 61, 30);
        assert_eq!(back.read(a.store_digest, 32), h_sync(&[9; 64]));
    }

    #[test]
    fn a_marked_store_has_its_digest_made_at_the_next_digest_step() {
        let s = Shape { mods: vec![(0, 64, 0), (0, 64, 0)], window: 32768, ..Default::default() };
        let l = Layout::of(&s).unwrap();
        let r = Region { base: 0, layout: l.clone(), digest: [0; 32], table_size: 560, handlers: vec![], words: vec![vec![]; 2], mod_digests: vec![[0; 32]; 2] };
        let vm = Vm(RefCell::new(vec![0; l.size as usize]), 0);
        r.write(&vm, &[0; 16]);
        r.start_match(&vm, 1);
        let (a0, a1) = (l.mods[0], l.mods[1]);
        let zero = h_sync(&[0; 64]);
        assert_eq!((vm.read(a0.store_digest, 32), vm.read(a1.store_digest, 32)), (zero.to_vec(), zero.to_vec()));
        vm.write(a0.store, &[7; 64]);
        vm.write(a1.store, &[8; 64]);
        r.mark_store(&vm, 0);
        assert_eq!(vm.r32(a0.record + 20), 1, "storeMarked");
        let marked = r.sync_hash(&vm, 0);
        r.digest_step(&vm, 5, 30);
        assert_eq!(vm.read(a0.store_digest, 32), h_sync(&[7; 64]));
        assert_eq!(vm.read(a1.store_digest, 32), zero, "a store written without StoreWrite keeps its digest");
        assert_eq!(vm.r32(a0.record + 20), 0);
        assert_ne!(r.sync_hash(&vm, 0), marked);
    }

    #[test]
    fn the_script_streams_are_seeded_as_example_4() {
        let mut s = 1u64;
        assert_eq!(splitmix64(&mut s), 0x910a_2dec_8902_5cc1);
        assert_eq!(splitmix64(&mut s), 0xbeeb_8da1_658e_ec67);
        let mut first = 0x910a_2dec_8902_5cc1u64;
        let out = splitmix64(&mut first);
        assert_eq!(first, 0x2f41_a7a6_084c_d8d6);
        assert_eq!(out, 0x5e41_ab08_7439_611e);
        assert_eq!((out >> 32) as i32, 1581361928);
        assert_eq!((splitmix64(&mut first) >> 32) as i32, -242389783);
    }

    #[test]
    fn the_lua_window_has_its_fixed_place_and_the_handler_windows_follow_it() {
        let s = Shape { mods: vec![(2, 0, 1048576), (0, 0, 0)], handler_modules: 2, window: 32768, has_lua: true, handlers: vec![1], ..Default::default() };
        let l = Layout::of(&s).unwrap();
        assert_eq!(l.lua_window, LUA_WINDOW_AT);
        assert_eq!(l.handler_windows, [LUA_WINDOW_AT + LUA_WINDOW, LUA_WINDOW_AT + LUA_WINDOW + 65536]);
        let ids: Vec<u32> = l.sections.iter().map(|s| s.id).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "the directory stays in id order: {ids:?}");
        let without = Layout::of(&Shape { has_lua: false, ..s }).unwrap();
        assert_eq!(without.handler_windows[0], 65536);
        let r = |l: &Layout| Region { base: 0, layout: l.clone(), digest: [0; 32], table_size: 560, handlers: vec![], words: vec![], mod_digests: vec![] }.handler_base(1);
        assert_eq!((r(&l), r(&without)), (LUA_WINDOW_AT + LUA_WINDOW + 65536, 65536 + 65536));
    }

    #[test]
    fn a_region_above_1_gib_is_refused() {
        let s = Shape { mods: vec![(0, 0, 67108864); 17], has_lua: true, window: 32768, ..Default::default() };
        assert!(Layout::of(&s).unwrap_err().contains("more than 1073741824"));
    }
}
