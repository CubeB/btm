# The play core: what an engine-side author needs (written for the people adding native slots)

The core (`/work/core`, crate `engine-core`, binary `core`) plays a match with the game's WebAssembly modules (`/work/<name>/`, built into
`/work/core/modules/*.wasm` by `build_modules.sh`; they are already built — do not rebuild them, do not edit them). Everything here is in
`/work/core/src/play/`. Build with `cd /work/core && cargo build --release` (about 1 minute). The other agents and the lead edit other files
at the same time: edit only the files your task names, and if a build error is in somebody else's file, wait a minute and retry.

## The memory and the records
* All modules share ONE linear memory (docs/module-abi.md section 2). `host::Host` (the wasmi store's data) keeps `mem: Mem` (`mem.rs`: `r8 r16
  r32 r64 rf32 w8 w16 w32 w64 wf32 read write fill copy cstr field_str ok`, addresses are linear `u32`; an address outside the memory reads 0 and
  writes nothing). Never hold a slice across a call into a module.
* The state block starts at `host::BLOCK_BASE` (1048576). A pointer STORED in a record of the block (a `Ref`) is a block OFFSET (linear address =
  `BLOCK_BASE + offset`, 0 is null); a pointer ARGUMENT of a slot or an import is a linear address (docs/module-abi.md 7.1). `Host::blk(off)` and
  `Host::off(addr)` convert. Pointers into the load-data region (`LOAD_BASE`..) are absolute linear addresses.
* `host.game` is the linear address of the `Game` record, `host.sim` the `SimGlobals` record. Field offsets of every record of the kit's
  `layout.json` are constants in `layout_gen.rs`: `layout_gen::Game::players`, `layout_gen::Player::SIZE`, `layout_gen::Player::type_` (Rust keywords get a
  trailing `_`), `Player::energy_SZ` (the field's size). `Host::g32(off) g16 g8 gw32 gw16 gw8` read/write a field of Game. Players are at
  `Game::players + 331 * i` (`Player::SIZE` = 331, ten slots plus an eleventh).
* `Host::sim_alloc(n)` / `sim_free(addr)`: the block allocator the modules' `SimAlloc` uses (zeroed, 8-aligned). `Host::load_alloc(n)`: the load region
  (only legal while `host.load_depth > 0`).  `host.rng` is `crate::rand::Rng { main, load, seed }` with `game_rand(stream) -> (value, word)`, `random_int(range)`,
  `shuffle_draw`. The engine's tick counter is `host.tick` and `Game::ticks`; `host.queue` is the sim event queue (`crate::events::Queue::record(kind, flags, &args)`).
* The files service: `host.files: Option<files::vfs::GameFiles>` (crate `btm-files`, `/work/files`, already mounted: `load(name)`, `read_at`, `length_by_name`,
  `find`, ... names use `\` or `/` and any case). Parsers: `files::tdf::Document`, `files::ota`, `files::tnt`, `files::three_do`, `files::gaf`, `files::cob`.

## Calling modules, publishing events
* `machine::call_i(c, Module::Units, "FindUnitTypeId", &[ptr as i32]) -> Result<i32, wasmi::Error>`, `call_void`, or `invoke(c, module, slot, &[Val], &mut [Val])` for floats.
  `c` is anything implementing `wasmi::AsContextMut<Data = Host>`: a `&mut Store<Host>` (engine code) or a `&mut Caller<Host>` (inside an import). Arguments of kind
  `linear`/`block` are linear addresses of memory you filled: put temporary data in the scratch area with `host(c).scratch_put(&bytes) -> Option<u32>` and restore
  `host(c).scratch_top` (save it before) when you are done. `machine::host(c)` gives `&mut Host` (do not keep it across a call into a module).
* The module's slot is called with the data words written and its inbox delivered first where the interface says so; slots are listed in
  `/data/wasm/modules.json` (`slots` of each entry, kinds `int linear block f32 f64 handle`; `Val::I32` for all but f32/f64).
* `machine::publish(c, Module::Engine, &payload_bytes)` publishes an effect/event from the ENGINE's outbox (route table `routes.rs`; payload layouts and kind values
  in `routes_gen.rs`: `routes::kind::PLAYERS_SET_STORE`, `routes::field(kind, "amount") -> (offset, size)`, `routes::payload_size(kind)`). Outside a tick (`host.in_tick == false`) the
  subscriber handles it at once.
* An error is `Err(wasmi::Error)`; call `machine::fatal(c, "message".to_string())` to record the message of the fatal error (exit status 2) and return its Err.

## Native ("engine") slots
A slot the manifest keeps in the engine (the module's entry lists it under `engine`) is a generic function
```rust
fn name<C: AsContextMut<Data = Host>>(c: &mut C, a: &[Val], r: &mut [Val]) -> Result<(), wasmi::Error>
```
(`a` = arguments as the header declares them, pointers as `Val::I32` linear addresses, result in `r[0]`), registered in your area file's `engine_slots! { (Module::Players, "SetupPlayerSlot", setup_player_slot), ... }`
(see `engine_slots.rs`; each area file `eslots_<area>.rs` starts with an empty registry). A module's import of that slot and the engine's `call_engine_slot(c, module, "Name", &a, &mut r)` both reach it.
Besides the registered slots you may export plain helper functions (e.g. `pub fn load_mission_for_match(c, ...)`) that the match setup calls directly.

## Testing without a game
There is no game data on this machine. Test with `#[cfg(test)]` unit tests: build a `Store<Host>` over a `Vec<u8>` memory (`Mem::new(vec.as_mut_ptr(), len)`, a zeroed `vec![0u8; 0x1800_0000]` is lazy
and cheap), set `host.game`/`host.sim` and `Host::alloc_top`, fill records with the `layout_gen` offsets, and call your function; for file reads make a throw-away
game directory with files (see `/data/tools/filesfixtures.py` and the files crate's test support for how archives and loose files are laid out; loose files in a temp directory are enough).
The recordings of each module in `/data/tests/replay/<module>/` (format `/data/docs/replay-format.md`) show real values of the state the engine hands to a module (`r` lines) and the calls the module makes.
