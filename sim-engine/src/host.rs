//! The host side of the imports: the shared state held in the wasmtime Store, the services, the world views,
//! the cross-module trampolines, and nested slot calls.
use crate::rand::Rng;
use crate::world as wv;
use sim::alloc::SimHeap;
use sim::layout;
use sim::manifest::manifest;
use sim::mem::Mem;
use sim::plan::{Delivery, Router};
use std::collections::{HashMap, HashSet};
use wasmtime::error::{bail, format_err, Result};
use wasmtime::{AsContext, AsContextMut, Caller, Func, Memory, Val};

pub const ARENA_SIZE: u32 = 2 << 20;
pub const MAX_DEPTH: usize = 16;
const QUEUE_CAP: u32 = 4096;
const LAST_SIM_EVENT_KIND: u32 = 35;

/// Where the records of the state block live (absolute wasm addresses).
#[derive(Clone, Copy, Debug, Default)]
pub struct Where {
    pub block_base: u32,
    pub block_size: u32,
    pub game: u32,
    pub globals: u32,
    /// the sim event queue (SimEventQueue, 131088 bytes)
    pub queue: u32,
    pub arena_base: u32,
    pub scratch: (u32, u32),
    pub load_data: (u32, u32),
}

pub struct HostState {
    pub mem: Option<Memory>,
    pub funcs: HashMap<(String, String), Func>,
    pub router: Option<Box<dyn Router>>,
    pub heap: SimHeap,
    pub rng: Rng,
    pub logged: HashSet<String>,
    pub depth: usize,
    pub stack: Vec<String>,
    pub scratch_sp: u32,
    pub in_tick: bool,
    pub skip: HashSet<String>,
    pub loaded: HashSet<String>,
    pub at: Where,
    pub arena_top: u32,
    pub verbose: bool,
    pub stub_calls: HashMap<String, u64>,
}

impl HostState {
    pub fn log_once(&mut self, key: &str, msg: String) {
        if self.logged.insert(key.to_string()) {
            eprintln!("{msg}");
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// which imports are implemented

pub const SERVICES_IMPL: &[&str] = &[
    "GameRand", "RandomInt", "FatalError", "BuildDataPath", "TdfFile_Construct", "TdfFile_Destruct", "SimAlloc",
    "SimAllocTagged", "SimFree", "SimRealloc", "RecordSimEvent", "SimCaptureAlloc", "GetGafFrame", "InitGafSequence",
    "StepGafSequence", "GetGafSequenceFrame", "GetSlotDpid", "FindSlotByDpid", "SchedPassDeliver", "Emit", "GetCobChecksum",
];
pub const ECONWORLD_IMPL: &[&str] = &[
    "Tick", "Difficulty", "SharingEnabled", "Wind", "PlayerInfo", "Allied", "FirstUnit", "LastUnit", "NextUnit", "UnitSlot",
    "Emit", "UnitInfo", "TypeInfo", "CellMetal", "Tide",
];
pub const PATHWORLD_IMPL: &[&str] = &[
    "Tick", "SearchStepLimit", "PlayerCount", "IsPlaying", "UnitsPerPlayer", "FirstUnit", "LastUnit", "NextUnit",
    "BeginSearch", "EndSearch", "UnitState", "Pass", "InBounds", "Seen", "SeenSize", "TerrainPass", "LineOfSight", "MoveClass",
];

pub fn is_implemented(group: &str, name: &str) -> bool {
    match group {
        "services" => SERVICES_IMPL.contains(&name),
        "econworld" => ECONWORLD_IMPL.contains(&name),
        "pathworld" => PATHWORLD_IMPL.contains(&name),
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------------------------
// nested slot calls

fn to_i32(v: &Val) -> i32 {
    match v {
        Val::I32(x) => *x,
        Val::F32(b) => *b as i32,
        Val::F64(b) => f64::from_bits(*b) as i32,
        Val::I64(x) => *x as i32,
        _ => 0,
    }
}

/// Calls an export of a loaded module with i32-encoded arguments (f32 arguments are bit patterns) and returns its
/// first result as an i32 (0 for none). Counts the depth (cap 16, ABI 9.3) and keeps the call stack for messages.
pub fn invoke<C: AsContextMut<Data = HostState>>(ctx: &mut C, module: &str, slot: &str, args: &[i32]) -> Result<i32> {
    let f = ctx
        .as_context()
        .data()
        .funcs
        .get(&(module.to_string(), slot.to_string()))
        .copied()
        .ok_or_else(|| format_err!("no export {module}.{slot}"))?;
    let ty = f.ty(ctx.as_context());
    let mut params = Vec::new();
    for (i, t) in ty.params().enumerate() {
        let a = args.get(i).copied().unwrap_or(0);
        params.push(match t {
            wasmtime::ValType::I32 => Val::I32(a),
            wasmtime::ValType::F32 => Val::F32(a as u32),
            wasmtime::ValType::F64 => Val::F64((a as f64).to_bits()),
            wasmtime::ValType::I64 => Val::I64(a as i64),
            _ => bail!("{module}.{slot}: unsupported parameter type"),
        });
    }
    let mut results: Vec<Val> = ty.results().map(|t| Val::default_for_ty(&t).unwrap_or(Val::I32(0))).collect();
    enter(ctx.as_context_mut().data_mut(), module, slot)?;
    let r = f.call(&mut *ctx, &params, &mut results);
    leave(ctx.as_context_mut().data_mut());
    r?;
    Ok(results.first().map(to_i32).unwrap_or(0))
}

fn enter(st: &mut HostState, module: &str, slot: &str) -> Result<()> {
    if st.depth >= MAX_DEPTH {
        bail!("slot {module}.{slot}: called past the cap of {MAX_DEPTH} module calls on the stack: {} > {module}.{slot}", st.stack.join(" > "));
    }
    st.depth += 1;
    st.stack.push(format!("{module}.{slot}"));
    Ok(())
}

fn leave(st: &mut HostState) {
    st.depth -= 1;
    st.stack.pop();
}

/// Copies `payload` into the scratch area (above anything an outer call has there) and calls `sub.Apply(addr, size)`.
pub fn apply_payload<C: AsContextMut<Data = HostState>>(ctx: &mut C, sub: &str, payload: &[u8]) -> Result<i32> {
    let mem = ctx.as_context().data().mem.expect("memory");
    let len = ((payload.len() + 15) & !15) as u32;
    let addr = {
        let (data, st) = mem.data_and_store_mut(&mut *ctx);
        if st.scratch_sp + len > st.at.scratch.1 {
            bail!("Apply of {sub}: the scratch area is full ({} of {} bytes in use)", st.scratch_sp, st.at.scratch.1);
        }
        let a = st.at.scratch.0 + st.scratch_sp;
        data[a as usize..a as usize + payload.len()].copy_from_slice(payload);
        st.scratch_sp += len;
        a
    };
    let r = invoke(ctx, sub, "Apply", &[addr as i32, payload.len() as i32]);
    ctx.as_context_mut().data_mut().scratch_sp -= len;
    r
}

/// Performs deliveries in order; deliveries to skipped or absent modules are dropped.
pub fn deliver<C: AsContextMut<Data = HostState>>(ctx: &mut C, dels: Vec<Delivery>) -> Result<()> {
    for d in dels {
        if !can_apply(ctx.as_context_mut().data_mut(), &d.subscriber) {
            continue;
        }
        apply_payload(ctx, &d.subscriber, &d.payload)?;
    }
    Ok(())
}

fn can_apply(st: &mut HostState, sub: &str) -> bool {
    if st.skip.contains(sub) {
        return false;
    }
    if !st.funcs.contains_key(&(sub.to_string(), "Apply".to_string())) {
        st.log_once(&format!("noapply.{sub}"), format!("engine: delivery to {sub} dropped: no loaded module with an Apply export"));
        return false;
    }
    true
}

/// Takes every queued effect of `sub` from the router and applies them, until the queue stays empty.
pub fn drain_subscriber<C: AsContextMut<Data = HostState>>(ctx: &mut C, sub: &str) -> Result<()> {
    if !can_apply(ctx.as_context_mut().data_mut(), sub) {
        // still empty the queue so that it does not grow without bound
        let mut c = ctx.as_context_mut();
        let st = c.data_mut();
        if let Some(mut r) = st.router.take() {
            r.drain(sub);
            st.router = Some(r);
        }
        return Ok(());
    }
    for _ in 0..10_000 {
        let taken = ctx.as_context_mut().data_mut().router.take();
        let Some(mut r) = taken else { return Ok(()) };
        let q = r.drain(sub);
        ctx.as_context_mut().data_mut().router = Some(r);
        if q.is_empty() {
            return Ok(());
        }
        for p in q {
            apply_payload(ctx, sub, &p)?;
        }
    }
    bail!("drain of {sub} did not settle after 10000 rounds")
}

// ---------------------------------------------------------------------------------------------------------------
// reading the block

fn rd32(d: &[u8], a: u32) -> u32 {
    let a = a as usize;
    u32::from_le_bytes(d[a..a + 4].try_into().unwrap())
}
fn rd16(d: &[u8], a: u32) -> u32 {
    let a = a as usize;
    u16::from_le_bytes(d[a..a + 2].try_into().unwrap()) as u32
}
fn wr32(d: &mut [u8], a: u32, v: u32) {
    let a = a as usize;
    d[a..a + 4].copy_from_slice(&v.to_le_bytes());
}

fn set0(r: &mut [Val], v: Val) {
    if let Some(s) = r.get_mut(0) {
        *s = v;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// services

/// The dispatcher of an implemented `services.*` import (also `econworld.Emit`).
pub fn svc(c: &mut Caller<'_, HostState>, me: &str, name: &str, p: &[Val], r: &mut [Val]) -> Result<()> {
    let a = |i: usize| -> i32 { p.get(i).and_then(|v| v.i32()).unwrap_or(0) };
    match name {
        "Emit" => return emit(c, me, a(0) as u32, a(1) as u32),
        "SchedPassDeliver" => return sched_pass(c, a(0)),
        _ => {}
    }
    let mem = c.data().mem.expect("memory");
    let (data, st) = mem.data_and_store_mut(&mut *c);
    let mut m = Mem::new(data);
    let ok = |m: &Mem, addr: u32, len: u32| (addr as u64 + len as u64) <= m.bytes.len() as u64;
    match name {
        "GetCobChecksum" => set0(r, Val::I32(0)), // no script checksums in the hack; quiet
        "GameRand" => set0(r, Val::I32(st.rng.game_rand(a(0)) as i32)),
        "RandomInt" => set0(r, Val::I32(st.rng.random_int(a(0)) as i32)),
        "FatalError" => {
            let msg = if ok(&m, a(0) as u32, 1) { m.cstr(a(0) as u32) } else { "<bad pointer>".into() };
            bail!("FatalError from {me}: {msg}");
        }
        "BuildDataPath" => {
            let (buf, dir, nm, ext) = (a(0) as u32, a(1) as u32, a(2) as u32, a(3) as u32);
            let s = {
                let (d, n, e) = (m.cstr(dir), m.cstr(nm), m.cstr(ext));
                let base = if d.is_empty() { n } else { format!("{d}/{n}") };
                if e.is_empty() { base } else { format!("{base}.{e}") }
            };
            m.write_cstr(buf, &s, 260);
            set0(r, Val::I32(buf as i32));
        }
        "TdfFile_Construct" => {
            if a(0) != 0 && ok(&m, a(0) as u32, 12) {
                m.fill(a(0) as u32, 12, 0);
            }
        }
        "TdfFile_Destruct" => {}
        "SimAlloc" | "SimAllocTagged" => {
            let size = if name == "SimAlloc" { a(0) } else { a(1) } as u32;
            let p = st.heap.alloc(&mut m, size);
            if p == 0 {
                bail!("{me}: {name}({size}) failed: the state block heap is exhausted");
            }
            set0(r, Val::I32(p as i32));
        }
        "SimFree" => st.heap.free(&mut m, a(0) as u32),
        "SimRealloc" => {
            let (old, size) = (a(0) as u32, a(1) as u32);
            let p = st.heap.realloc(&mut m, old, size);
            if p == 0 && size != 0 && old == 0 {
                bail!("{me}: SimRealloc(0, {size}) failed: the state block heap is exhausted");
            }
            set0(r, Val::I32(p as i32));
        }
        "RecordSimEvent" => record_sim_event(&mut m, st, a(0), a(1), a(2) as u32, a(3)),
        "SimCaptureAlloc" => {
            let (size, off_ptr) = (a(0) as u32, a(1) as u32);
            let mut res = 0u32;
            if off_ptr != 0 && ok(&m, off_ptr, 4) {
                let want = (size.max(1) + 7) & !7;
                if st.arena_top + want <= ARENA_SIZE {
                    let addr = st.at.arena_base + st.arena_top;
                    m.fill(addr, want, 0);
                    m.w32(off_ptr, st.arena_top);
                    st.arena_top += want;
                    res = addr;
                } else {
                    st.log_once("arena", "engine: SimCaptureAlloc: the radar arena is full, snapshot dropped".into());
                }
            }
            set0(r, Val::I32(res as i32));
        }
        "GetGafFrame" => set0(r, Val::I32(crate::gaf::get_frame(&m, a(0) as u32, a(1)) as i32)),
        "InitGafSequence" => crate::gaf::init(&mut m, a(0) as u32, a(1) as u32, a(2)),
        "StepGafSequence" => set0(r, Val::I32(crate::gaf::step(&mut m, a(0) as u32))),
        "GetGafSequenceFrame" => set0(r, Val::I32(crate::gaf::sequence_frame(&m, a(0) as u32) as i32)),
        "GetSlotDpid" => set0(r, Val::I32(slot_dpid(&m, st, a(0)))),
        "FindSlotByDpid" => {
            let d = a(0);
            let mut res = 10;
            if d != -1 {
                for s in 0..10 {
                    if slot_dpid(&m, st, s) == d {
                        res = s;
                        break;
                    }
                }
            }
            set0(r, Val::I32(res));
        }
        other => bail!("services.{other} is listed as implemented but has no implementation"),
    }
    Ok(())
}

fn player_addr(st: &HostState, i: u32) -> u32 {
    st.at.game + layout::game::PLAYERS as u32 + i * layout::player::SIZE as u32
}

fn slot_dpid(m: &Mem, st: &HostState, slot: i32) -> i32 {
    if !(0..10).contains(&slot) {
        return -1;
    }
    let pa = player_addr(st, slot as u32);
    if m.r8(pa + layout::player::TYPE as u32) == 0 {
        return -1;
    }
    m.r32(pa + layout::player::ID as u32) as i32
}

/// RecordSimEvent: one record per six arguments (at least one), written into the queue in the block.
fn record_sim_event(m: &mut Mem, st: &mut HostState, kind: i32, flags: i32, args: u32, count: i32) {
    let k = kind as u32;
    if !(1..=LAST_SIM_EVENT_KIND).contains(&k) || k == 24 || count < 0 || (count > 0 && args == 0) {
        return;
    }
    if count > 0 && (args as u64 + 4 * count as u64) > m.bytes.len() as u64 {
        return;
    }
    let q = st.at.queue;
    let n = ((count as u32).div_ceil(6)).max(1);
    let (head, tail) = (m.r32(q + layout::sim_event_queue::HEAD as u32), m.r32(q + layout::sim_event_queue::TAIL as u32));
    if tail.wrapping_sub(head) + n > QUEUE_CAP {
        let d = m.r32(q + layout::sim_event_queue::DROPPED as u32);
        m.w32(q + layout::sim_event_queue::DROPPED as u32, d.wrapping_add(1));
        st.log_once("simq_full", "engine: the sim event queue is full, events are dropped (nobody drains it)".into());
        return;
    }
    let tick = m.r32(st.at.game + layout::game::TICKS as u32);
    let mut tail = tail;
    for i in 0..n {
        let rec = q + layout::sim_event_queue::RECORDS as u32 + (tail % QUEUE_CAP) * 32;
        m.w16(rec, k as u16);
        let f = (flags as u16) | if i > 0 { 0x8000 } else { 0 };
        m.w16(rec + 2, f);
        m.w32(rec + 4, tick);
        for j in 0..6u32 {
            let idx = i * 6 + j;
            let v = if (idx as i32) < count { m.r32(args + 4 * idx) } else { 0 };
            m.w32(rec + 8 + 4 * j, v);
        }
        tail = tail.wrapping_add(1);
    }
    m.w32(q + layout::sim_event_queue::TAIL as u32, tail);
}

fn emit(c: &mut Caller<'_, HostState>, me: &str, addr: u32, size: u32) -> Result<()> {
    let mem = c.data().mem.expect("memory");
    let (payload, in_tick, router) = {
        let (data, st) = mem.data_and_store_mut(&mut *c);
        if addr == 0 || addr as usize >= data.len() {
            bail!("{me}: Emit: the pointer is outside the module memory");
        }
        if !(4..=128).contains(&size) {
            bail!("{me}: Emit: the size {size} is outside an effect (4 to 128)");
        }
        if addr as usize + size as usize > data.len() {
            bail!("{me}: Emit: the effect runs past the module memory");
        }
        let payload = data[addr as usize..(addr + size) as usize].to_vec();
        let kind = u32::from_le_bytes(payload[0..4].try_into().unwrap());
        if let Some(m) = manifest().module(me) {
            match m.publishes.get(&kind.to_string()) {
                None => bail!("{me}: Emit: kind {kind} is not in the module's publishes table"),
                Some(&want) if want != size => bail!("{me}: Emit: kind {kind} has payload size {want}, not {size}"),
                _ => {}
            }
        }
        (payload, st.in_tick, st.router.take())
    };
    // the router is not borrowed across the nested calls
    let mut router = router;
    let dels = match router.as_mut() {
        Some(rt) => rt.on_emit(me, &payload, in_tick),
        None => Vec::new(),
    };
    c.data_mut().router = router;
    deliver(c, dels)
}

pub const SCHED_IDS: &[(i32, &str)] =
    &[(2, "units"), (3, "orders"), (4, "players"), (6, "weapons"), (10, "ai"), (11, "los_radar"), (13, "scripts"), (14, "movement")];

fn sched_pass(c: &mut Caller<'_, HostState>, id: i32) -> Result<()> {
    match SCHED_IDS.iter().find(|(i, _)| *i == id) {
        Some((_, name)) => drain_subscriber(c, name),
        None => Ok(()),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// world views

pub fn world(c: &mut Caller<'_, HostState>, group: &str, me: &str, name: &str, p: &[Val], r: &mut [Val]) -> Result<()> {
    let a = |i: usize| -> i32 { p.get(i).and_then(|v| v.i32()).unwrap_or(0) };
    if name == "Emit" {
        return emit(c, me, a(0) as u32, a(1) as u32);
    }
    match name {
        "Pass" | "TerrainPass" | "InBounds" | "LineOfSight" => return path_cells(c, name, p, r),
        _ => {}
    }
    let mem = c.data().mem.expect("memory");
    let (data, st) = mem.data_and_store_mut(&mut *c);
    let g = st.at.game;
    let gl = |f: usize| g + f as u32;
    let psz = layout::player::SIZE as u32;
    let usz = layout::unit::SIZE as u32;
    let pl = |i: i32| -> u32 { g + layout::game::PLAYERS as u32 + (i.clamp(0, 9) as u32) * psz };
    match name {
        "Tick" => set0(r, Val::I32(rd32(data, gl(layout::game::TICKS)) as i32)),
        "Difficulty" => set0(r, Val::I32(rd32(data, gl(layout::game::DIFFICULTY)) as i32)),
        "SharingEnabled" => set0(r, Val::I32(0)), // no network play in the hack
        "Wind" => set0(r, Val::F32(rd32(data, gl(layout::game::WIND_STRENGTH)))),
        "SearchStepLimit" => set0(r, Val::I32(0)), // 0: the implementation's own default budget
        "PlayerCount" => set0(r, Val::I32(rd16(data, gl(layout::game::NUM_PLAYERS)) as i32)),
        "IsPlaying" => {
            let pa = pl(a(0));
            let on = (0..10).contains(&a(0)) && data[(pa + layout::player::TYPE as u32) as usize] != 0;
            set0(r, Val::I32(on as i32));
        }
        "UnitsPerPlayer" => set0(r, Val::I32(rd16(data, gl(layout::game::UNITS_PER_PLAYER)) as i32)),
        "FirstUnit" => set0(r, Val::I32(rd32(data, pl(a(0)) + layout::player::UNITS_BEGIN as u32) as i32)),
        "LastUnit" => set0(r, Val::I32(rd32(data, pl(a(0)) + layout::player::UNITS_END as u32) as i32)),
        "NextUnit" => set0(r, Val::I32((a(0) as u32).wrapping_add(usz) as i32)),
        "UnitSlot" => {
            let base = rd32(data, gl(layout::game::UNITS));
            set0(r, Val::I32(((a(0) as u32).wrapping_sub(base) / usz) as i32));
        }
        "Allied" => {
            let (f, t) = (a(0), a(1));
            let v = if f == t { 1 } else if (0..10).contains(&f) && (0..10).contains(&t) {
                data[(pl(f) + layout::player::ALLIED as u32 + t as u32) as usize] as i32
            } else {
                0
            };
            set0(r, Val::I32((v != 0) as i32));
        }
        "PlayerInfo" => {
            // EconPlayerInfo (9 ints): active, controller, index, human, shareMetal, shareEnergy, shareMapping,
            // inGame, storage. The field mapping is a guess from Player's layout (see the report).
            let (i, out) = (a(0), a(1) as u32);
            if (0..10).contains(&i) && out != 0 && (out as usize + 36) <= data.len() {
                let pa = pl(i);
                let ty = data[(pa + layout::player::TYPE as u32) as usize] as u32;
                let active = rd32(data, pa + layout::player::ACTIVE as u32);
                let v = [
                    active,
                    ty,
                    data[(pa + layout::player::INDEX as u32) as usize] as u32,
                    (ty != 0 && ty != 2) as u32,
                    (rd32(data, pa + layout::player::SHARE_METAL as u32) != 0) as u32,
                    (rd32(data, pa + layout::player::SHARE_ENERGY as u32) != 0) as u32,
                    0,
                    (active != 0) as u32,
                    1,
                ];
                for (k, x) in v.iter().enumerate() {
                    wr32(data, out + 4 * k as u32, *x);
                }
            }
        }
        "BeginSearch" | "EndSearch" => {}
        "Tide" => set0(r, Val::F32(0)), // no tide in the block (Game has no tide field): 0.0
        "UnitInfo" => set0(r, Val::I32(wv::unit_info(data, &st.at, a(0), a(1) as u32))),
        "TypeInfo" => wv::type_info(data, &st.at, a(0), a(1) as u32),
        "CellMetal" => set0(r, Val::I32(wv::cell_metal(data, &st.at, a(0), a(1)))),
        "UnitState" => set0(r, Val::I32(wv::unit_state(data, &st.at, a(0), a(1) as u32))),
        "SeenSize" => wv::seen_size(data, &st.at, a(0) as u32, a(1) as u32),
        "Seen" => set0(r, Val::I32(wv::seen(data, &st.at, a(0), a(1), a(2)))),
        "MoveClass" => set0(r, Val::I32(wv::move_class(data, &st.at, a(0)))),
        other => bail!("{group}.{other} is listed as implemented but has no implementation"),
    }
    Ok(())
}

/// Pass / TerrainPass / InBounds / LineOfSight: asked of map's `PassMapGet` and `PassMapInBounds` (the pass maps of
/// `BuildAllPassMaps`). Permissive when no pass map has been built: in bounds = inside Game.width x Game.height,
/// pass state 2 (open) there. TerrainPass is Pass (the pass maps are the only terrain data; no unit stamps removed).
fn path_cells(c: &mut Caller<'_, HostState>, name: &str, p: &[Val], r: &mut [Val]) -> Result<()> {
    let a = |i: usize| -> i32 { p.get(i).and_then(|v| v.i32()).unwrap_or(0) };
    let class = a(0);
    let res = match name {
        "InBounds" => cell_state(c, class, a(1), a(2))?.0 as i32,
        "Pass" | "TerrainPass" => cell_state(c, class, a(1), a(2))?.1,
        _ => {
            let (x0, y0, x1, y1) = (a(1), a(2), a(3), a(4));
            let mut failure = None;
            let v = wv::line_of_sight(
                |x, y| match cell_state(c, class, x, y) {
                    Ok((inb, pass)) => inb && pass != 0,
                    Err(e) => {
                        failure = Some(e);
                        false
                    }
                },
                x0,
                y0,
                x1,
                y1,
            );
            if let Some(e) = failure {
                return Err(e);
            }
            v
        }
    };
    set0(r, Val::I32(res));
    Ok(())
}

fn cell_state(c: &mut Caller<'_, HostState>, class: i32, x: i32, y: i32) -> Result<(bool, i32)> {
    let mem = c.data().mem.expect("memory");
    let (at, idx, dims, fallback) = {
        let (data, st) = mem.data_and_store_mut(&mut *c);
        let at = st.at;
        let idx = wv::class_index(&at, class);
        let dims = idx.map(|i| wv::pass_dims(data, &at, i));
        (at, idx, dims, wv::map_size(data, &at))
    };
    let _ = at;
    match (idx, dims) {
        (Some(i), Some((w, h, true))) if w > 0 && h > 0 && c.data().funcs.contains_key(&("map".to_string(), "PassMapGet".to_string())) => {
            let inb = (x as u32) < w && (y as u32) < h;
            let pass = if inb { invoke(c, "map", "PassMapGet", &[i as i32, x, y])? } else { 0 };
            Ok((inb, pass))
        }
        _ => {
            let inb = x >= 0 && y >= 0 && x < fallback.0 && y < fallback.1;
            Ok((inb, if inb { 2 } else { 0 }))
        }
    }
}
