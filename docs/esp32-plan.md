# btm on an ESP32: a plan for a non-conformant port

Status: plan only, nothing built. Branch `esp32` of the CubeB fork; not for upstream, whose purpose is conformance.
Measurements are of 2026-12-19, on the `pi-perf` branch at `1a3a663` (method and raw output: `docs/esp32/measurements.md`).

## 1. Goal and non-goals

**Goal.** A playable Total Annihilation skirmish against one computer player on an ESP32-P4 board, built from btm's
modules, at the original's 30 ticks a second for small battles (about 50 units in all), with the game's own
640x480 8-bit picture. The game data stays the user's own copy, read from an SD card.

**Non-goals.**
- The oracle kit, the gate, fuel budgets, module digests, replays that upstream btm can play.
- Large maps, more than 2 players, hundreds of units, the campaign, the multiplayer menus, at first.
- The ESP32-S3 (section 2.2 says why).

**What "non-conformant" means here, stage by stage.** The native build of stage 2 is expected to compute exactly
what the wasm build computes (section 4.5), and the plan uses that as its test. Results are allowed to differ from
stage 3 on (smaller layout, another allocator) and are meant to differ from stage 6 on (cheaper maths). After that
the port must only agree with other copies of itself.

## 2. Target hardware

### 2.1 ESP32-P4 (the target)

| | ESP32-P4 | Source |
| --- | --- | --- |
| CPU | 2 cores RV32IMAFC, 360 MHz (chip rev v1.x) or 400 MHz (rev v3.x) | datasheet v0.7; rev v3 user guide |
| FPU | single precision only: every `f64` operation is a software call | datasheet |
| Internal RAM | 768 KB (L2MEM), 8 KB TCM | datasheet |
| Cache | L1 16 KB code + 64 KB data; L2 128 to 512 KB | datasheet |
| PSRAM | 16 or 32 MB in the package, 16-line, 200 MHz in ESP-IDF | datasheet |
| Display | MIPI-DSI, 2 lanes; PPA (scale, rotate, blend, fill) | datasheet, ESP-IDF PPA docs |
| USB | 2.0 high-speed OTG host; HID keyboard and mouse through `usb_host_hid` | Espressif component registry |
| Storage | SDMMC, 4-bit, SDIO 3.0 | datasheet |
| Audio | I2S (an ES8311 codec on the EV board) | EV board guide |
| Radio | none (boards add an ESP32-C6 for Wi-Fi) | EV board guide |
| CoreMark | 6.92 per MHz for both cores; about 1250 (360 MHz) to 1385 (400 MHz) a core, inferred | datasheet; arithmetic |

Points that shape the plan:
- Rev v1.x and v3.x chips cannot share a firmware image; v3.x needs ESP-IDF 5.5.3 or later. Buy a v3.x board
  ("P4X-Function-EV-Board") if there is a choice.
- The PPA driver takes ARGB8888, RGB888, RGB565, YUV and GRAY8 as scaling sources, not an 8-bit palette picture.
  The palette lookup to RGB565 is done on the CPU; the PPA can then scale.
- Boards: ESP32-P4-Function-EV-Board (16 MB flash, 32 MB PSRAM, 7" 1024x600 DSI panel, USB-A host, microSD, codec);
  Waveshare ESP32-P4-WIFI6-Touch-LCD-7B (1024x600, about $47); Guition and M5Stack Tab5 boards with other panels.
- Reference ports on the P4: Espressif's Quake at 512x300 scaled to 1024x600, 20 to 25 frames a second; OpenLara at
  320x240 scaled by the PPA, 30 a second, with the game heap in the 32 MB PSRAM; Doom at 30 a second once the PPA
  scales in place of the CPU.

### 2.2 ESP32-S3 (out of scope)

2 Xtensa LX7 cores at 240 MHz, 614 CoreMark a core (half a P4 core), single-precision FPU, 512 KB SRAM, and usually
8 MB of octal PSRAM at 80 MHz (16 MB on a few modules; the 32 MB of mappable address space is shared with flash).
Section 3.2 measures 44 MiB for a match today and section 6 budgets 30 MiB after every planned cut. An S3 would
need a second halving of both memory and time. It also needs the forked Rust toolchain (`espup`). Revisit only if
stage 5 shows the P4 with a factor of two to spare in both.

### 2.3 The original's requirements, for scale

From the game's README: minimum a Pentium 100 with 16 MB; recommended a Pentium 133 with 24 MB; 8 players wanted a
Pentium 166 with 32 MB. A P4 core is about 7 to 9 times a Pentium 100 by integer benchmarks and has twice the
recommended memory. So the machine is adequate for the original program. It is not adequate for btm as it stands:
btm spends its time emulating the original's x87 arithmetic bit for bit and its memory on a layout made for
checking, not for size. The plan is about closing that gap.

## 3. What btm costs today (measured)

Desktop x86-64, `core play` in test mode, modules compiled by wasmtime (Cranelift), fuel meter in.

### 3.1 Time

| Run | Per tick |
| --- | ---: |
| `bench/duel.txt` (two computer players, Painted Desert), first 1800 ticks, simulation alone, tick logic | 0.10 ms |
| The same, 9000 ticks, with the presentation module, whole session less the state hash | 1.06 ms |
| 80 tanks (`docs/esp32/battle80.txt`), 3000 ticks, simulation alone, tick logic | 1.9 ms |
| 80 tanks, with the presentation module, whole session less the state hash | 3.3 ms |
| 80 tanks interpreted (wasmi), from the pi-perf work | 12.7 ms |
| Drawing a frame (host rasteriser), from the pi-perf work | 0.25 ms |

Where the 80-tank battle's module time goes (`CORE_PROFILE=1`, self time, 7.0 s in all over 3000 ticks):

| Slot | Share | What it is |
| --- | ---: | --- |
| `scripts.GetSweetSpot` | 34% | poses the model with bit-exact x87 trig (`scripts/src/math.rs`, `trig`: a 120-bit Taylor series) |
| `units.UpdateAllUnits` | 14% | the unit loop, with `align` |
| `services.Emit` | 8% | the engine's router: 573,000 effects, about 1 µs each |
| `weapons.UpdateUnitWeapons` | 5% | |
| `pathfinding.Step` | 5% | |
| `movement.UpdateMotion` | 4% | double-double and 80-bit maths (`movement/src/math.rs`) |
| `services.SchedPassDeliver` | 3% | 2.1 million calls across the module boundary |

Loading a match takes about 1.6 s on the desktop before the first tick.

### 3.2 Memory

The modules share one memory that never grows (`core/src/play/machine.rs`, `Machine::build`). Its layout is in
`core/manifest.json` and repeated as constants in `core/src/play/host.rs`. The host makes `HOST_PAGES` = 10,522 pages,
658 MiB; the 421 MB of the earlier draft is the manifest's part (`MEMORY_PAGES`), without the second load region.

What an 80-tank match on Painted Desert touches, with the presentation module, after 3000 ticks:

| Region | Address | Reserved | Touched (4 KiB pages) | Notes |
| --- | --- | ---: | ---: | --- |
| Module windows, 16 of 32 KiB | 196,608 | 512 KiB | 172 KiB | statics and a 4 KiB stack each; the fullest uses 30.7 KiB |
| Scratch | 720,896 | 320 KiB | 36 KiB | arguments the engine hands to modules |
| Block (match state) | 1 MiB | 256 MiB | 32.1 MiB | 12.9 MiB live in 1443 allocations; the top is at 36.9 MiB |
| Load data | 257 MiB | 64 MiB | 21.9 MiB | 22.0 MiB allocated; never freed |
| View | 321 MiB | 16.6 MiB | 188 KiB | sparse: fixed addresses up to the end |
| Presentation | 337.6 MiB | 64 MiB | 8.1 MiB (9.0 in the duel) | sparse: fixed addresses up to 49.7 MiB |
| Second load region | 421 MiB | 256 MiB | 0 | for game directories with many added units |
| **Total** | | 658 MiB | **62.5 MiB** | **about 44 MiB** if the block held only its live allocations |

The block's allocator (`Host::sim_alloc`, `host.rs`) keeps freed blocks in lists by exact size and never joins them,
so loading leaves 24 MiB of dead space under the top. Its live 12.9 MiB:

| Allocated in | Live | What |
| --- | ---: | --- |
| the engine | 5.5 MiB | the map's cell grid, the 2 MiB radar arena (`ARENA_SIZE`), the `Game` record (234 KB), the event queue |
| `los_radar.LoadTntMap` | 4.7 MiB | the map's grids (two allocations of 4.4 and 3.2 MB are the largest in the match) |
| `map.BuildAllPassMaps` | 1.3 MiB | one passability map for each movement class |
| `units.AllocateUnitMemory` | 0.7 MiB | the unit pool (280 bytes a unit) |
| everything else | 0.7 MiB | scripts' object state, players, features, weapons, orders |

The load region's 22.0 MiB:

| Allocated in | Size | What |
| --- | ---: | --- |
| `los_radar.LoadTntMap` | 8.6 MiB | the map file's data |
| features (four slots) | 7.0 MiB | every feature type of the game, not only the map's |
| `units.LoadUnitTypes` | 2.2 MiB | every unit type (585 bytes each, and names and menus) |
| the engine | 1.5 MiB | |
| weapons (two slots) | 1.4 MiB | every weapon type, the explosions |
| `scripts.LoadScript` | 1.3 MiB | every unit's script file, whole |

Not in these figures, and not yet measured separately: the engine's own heap (the archive directories, parsed TDF
files, inboxes, hash maps), the rasteriser's decoded pictures and models (`host/src/raster.rs` keeps every one it
has ever drawn, in `HashMap`s that are never emptied), sound. A live desktop session peaks at 121 MB resident, which
includes all of those and the compiled code.

### 3.3 Game data read

The files crate opens each archive, reads its directory, and reads and decompresses a file only when asked
(`files/src/vfs/hpi.rs`, `Archive::open` and `read_record_range`). The install measured holds 855 MB of archives in
30 files. Loading the match above, the simulation side alone:

- 39.7 MB read from the archives in 6223 reads (directories included), decoding to 75.9 MB in 2623 file reads;
- with the presentation module, 43.3 MB read and 82.2 MB decoded.

The rasteriser's reads (terrain tiles, unit models and textures, GAF pictures, fonts) are not in these numbers:
test mode does not draw.

## 4. How the pieces fit today, and what that means for a port

### 4.1 Modules address memory as raw pointers

Each module is a `#![no_std]` `cdylib` built for `wasm32-unknown-unknown` with `--import-memory`, `--import-table`,
`--global-base=<data_base>`, `--table-base=<table_base>` and a 4 KiB stack (`units/build.sh`). Its memory helpers
turn a 32-bit address straight into a pointer (`units/src/lib.rs`):

    unsafe fn r32(a: u32) -> u32 { read_unaligned(a as *const u32) }

Three things follow.

1. Addresses are stored in the shared memory and passed between modules as `u32`, and a module passes the address of
   its own locals to other modules and to the engine (`w.as_ptr() as u32`: about 125 places in the simulation
   modules). So in a native build the module's stack and statics must be reachable by a 32-bit address too. On a
   32-bit machine every pointer is one. **The native build must be a 32-bit program, on the desktop as well**
   (`i686-pc-windows-msvc` or `i686-unknown-linux-gnu`); on a 64-bit desktop a stack address does not fit.
2. A few addresses are compiled in: the load region's base `0x1010_0000` in units, scripts, weapons, players and
   orders (the class word table), and the presentation module's fixed pools. The block's base is not compiled in:
   the engine writes it to each module's `g_blockBase` before every call (`machine.rs`, `invoke_raw`, `data_word`).
3. Raw casts are few enough to route through the helpers where they are not already: 10 to 32 a simulation module,
   142 in the presentation module.

Two ways to place the memory on a 32-bit target, to be chosen in stage 1:

- **Real addresses.** Make the layout constants the board's real addresses (the P4 maps PSRAM at a fixed virtual
  address). The helpers stay as they are. The compiled-in `0x1010_0000` becomes a constant of the build.
- **A wrapping base.** `r32(a)` reads at `BASE.wrapping_add(a)`, and an address is a pointer less `BASE`. Layout
  constants stay as they are; one add on every access; every raw cast must go through a helper.

### 4.2 Calls in both directions

**Module to engine and module to module.** Imports are `extern "C"` blocks named by group:
`#[link(wasm_import_module = "services")] extern "C" { #[link_name = "Emit"] fn svc_emit(p: u32, size: i32); }`.
The groups the engine answers are `services` (30 functions: random numbers, `SimAlloc`, `LoadAlloc`, TDF files, GAF
frames, `RecordSimEvent`, `Emit`), `files` (13), `pathworld` (18), `econworld` (15), `network` (22, a stub), and for
the presentation module `display` (41), `sound` (8), `interface` (10), `commands` (1). A group named after a module
is that module's exports, or the engine's own code for the 101 slots the engine keeps
(`core/src/play/engine_slots.rs`, `eslots_*.rs`). `machine.rs`, `resolve_import`, is the whole table.

**Engine to module.** By export name, through a `HashMap<String, Func>` looked up on every call (`invoke_raw`).
Around each call the engine writes the data words, pushes a call record (cap of 16 nested calls, `CALL_CAP`),
resets the scratch area, and delivers the module's inbox first when the interface says so (`pre_deliver`).

**Indirect calls.** Nearly none: one `call_indirect` each in pathfinding and los_radar, eight in the presentation
module. The shared function table (560 entries) exists for the ABI, not for the work.

**Effects.** A module publishes an effect with `Emit`; the engine's router (`machine.rs`, `publish`;
`core/src/play/routes.rs`) turns it into events in the subscribers' inboxes or into direct calls.

What a static link needs:
- every module exports `Apply`, `Init`, `g_game` and so on with `#[no_mangle]`, and import names repeat across
  groups (`services.Emit`, `econworld.Emit`): the names must be prefixed by module and by group, by a `cfg` in each
  crate or a macro;
- each module has its own `#[panic_handler]` (it calls the wasm `unreachable`); a native build needs one for all;
- the engine's functions all have the shape `fn(&mut Caller<Host>, &[Val], &mut [Val])` (`machine.rs`, `Native`)
  and reach the runtime only through the shim `core/src/wasm.rs`, which already has two back ends (wasmi and
  wasmtime). **A third back end, "direct", in which a `Func` is a function pointer and the memory is a plain
  allocation, keeps the 24,000 lines of `core/src/play` unchanged at first.** Its cost is packing arguments into
  `Val`s on every crossing; the busiest crossings (`Emit`, `SchedPassDeliver`, the `pathworld` queries) get typed
  shortcuts afterwards, as `core/src/play/fastimports.rs` does today for the unit walk.

### 4.3 The fuel meter and the NaN rewrite

Both are applied to the module binary, not its source: the meter by the build (`tools/meter.py` upstream, about ten
instructions at every function entry and loop top), the NaN rewrite at load (`core/src/nan.rs`). A native build has
neither. A frame that would never end hangs instead of trapping; a watchdog on the board covers that.

### 4.4 What the core uses of `std`

| Use | Where | On ESP-IDF's `std` |
| --- | --- | --- |
| Files, directories, seek | `files/src/vfs/` | works (FAT on SD through the VFS) |
| Threads, channels, sleep, `Instant` | `playtest/src/main.rs`, `core/src/play/live.rs` | works (pthreads on FreeRTOS) |
| Thread stacks of 1 GiB (simulation) and 64 MiB (drawing) | `playtest/src/main.rs`; `WASM_STACK` in `wasm.rs` | must become a measured size; stacks live in internal RAM by default |
| `std::env::var` for switches, some on hot paths (`publish`, `drain`, `invoke`) | `core/src/play/` | works but slow; read once (the `perf/env-once` branch) or compile out |
| `serde_json` for the manifests, `HashMap`s by name | `machine.rs`, `host.rs` | works; costs heap and time at start |
| `panic = "unwind"` | `core/Cargo.toml` | the target aborts; nothing in a session relies on catching a panic, to be confirmed |
| 64-bit atomics | none in `core`, `files`, `host` | the target has none wider than 32 bits; no change needed |
| wasmi, wasmtime, wasm-encoder, wasmparser | `core/Cargo.toml` | dropped behind the direct back end |
| winit, wgpu, cpal, symphonia | `host-window/` | replaced by the board's display, USB and I2S code |

Rust on the P4: the target `riscv32imafc-esp-espidf` is tier 3, builds with upstream nightly and
`-Zbuild-std=std,panic_abort`, and is supported by `esp-idf-sys`. How much of the DSI, PPA and USB host drivers
`esp-idf-hal` and `esp-idf-svc` wrap is unverified; expect to call `esp-idf-sys` bindings directly.

### 4.5 Floats and determinism

The earlier draft said the simulation would hold no floats. Today it holds many. The simulation modules do `f32`
and `f64` arithmetic directly (in the built modules: weapons about 980 `f64` operations, movement 610, orders 480,
scripts 380, ai 190, units 150, economy 150 `f64` and 120 `f32`), and on top of that emulate the x87's 80-bit
results in integer code (`units/src/math.rs`, `scripts/src/math.rs`, `movement/src/math.rs`, `weapons/src/kmath.rs`).

For the port this cuts two ways:
- **Determinism is not at risk from floats.** The modules call no maths library; they use only the basic
  operations, which IEEE 754 defines exactly, in hardware (`f32` on the P4) or in software (`f64`). Rust does not
  fuse a multiply and an add. So a native build should produce the wasm build's results bit for bit, and two boards
  each other's. One caveat: the NaN rewrite is gone, so a NaN's payload could differ between machine kinds; RISC-V
  always produces the canonical NaN.
- **Speed is at risk.** Every `f64` operation is a library call on the P4. No benchmark figure in this document
  accounts for that; stage 4 measures it.

## 5. Architecture of the port

### 5.1 Decision 1: how the modules run on the board

| Path | Module source changes | Expected speed | Verdict |
| --- | --- | --- | --- |
| Interpreter (wasmi, wasm3, WAMR, Pulley) | none | 5 times the compiled time on the desktop (12.7 against 2.6 ms); on the board, 10 times or more over budget | no |
| WAMR ahead-of-time | none | "near native" claimed; no report of it on a P4 found | not first; an escape route |
| wasm2c, then the C compiler | none | typically 1.1 to 1.5 times native; memory accesses add a base already | **the fallback** |
| Native Rust, 32-bit | a `native` feature in each crate: names, panic handler, perhaps helpers | best; the compiler sees through the helpers | **first choice** |

Native is first because stages 3 and 6 change the module sources anyway (sizes, maths), and because a 32-bit target
makes the memory model nearly free (4.1). wasm2c is the fallback because it takes the module binaries as they are:
it solves addressing, name clashes and statics in one step, works on a 64-bit desktop, and tracks upstream without
merge work. Its costs are a C step in the build, bounds checks to switch off, and the fuel meter, which
`core/src/wasm/unmeter.rs` on pi-perf can strip. Stage 1 builds one module both ways and decides.

### 5.2 Decision 2: screen

The game's interface is drawn for 640x480, 8 bits a pixel with a palette. The host rasteriser (`host/src/raster.rs`)
draws into such a buffer (300 KB). Options on a 1024x600 panel:
- 640x480 shown 1:1 in the middle (first choice: one palette lookup pass, no scaling);
- 640x480 scaled by the PPA to 800x600 (1.25 times; the PPA scales in steps of 1/16);
- 320x240 doubled: a quarter of the drawing, but the menus and build panels become unreadable. Only if drawing is
  the thing over budget, and then only for the map view.

### 5.3 Decision 3: how a match is loaded

Loading on the board as the desktop does would read 40 MB from SD, decompress 76 MB, parse thousands of TDF files
and build the pass maps: 1.6 s on the desktop, so on the order of a minute or two on the board, and it needs the
parsers' heap. Two options:

- **A baked match image (first choice).** A desktop tool runs the load, then writes the load region and the block
  as they stand at tick 0 to one file for each (map, unit set). The board reads 20 to 30 MB straight into PSRAM
  (a few seconds). This works because everything in the shared memory is at a known address or a block offset.
  The image holds data derived from the user's game files, so it is made by the user from their copy, like the SD
  card itself. It ties an image to a build of the port; a digest in the header checks that.
- **Load on the board.** No desktop step. Keep as the later, convenient path if the time and heap turn out
  acceptable.

### 5.4 Layout

    Core 0                                  Core 1
    ------                                  ------
    tick: engine core (direct back end)     frame: presentation module's Frame
          + 15 simulation modules                  rasteriser -> 640x480 8-bit
    input events in, view out               palette -> RGB565 -> DSI
                                            audio mixer -> I2S, USB HID in

    PSRAM (32 MB): block, load data, presentation memory, picture caches
    Internal RAM (768 KB): stacks, the 8-bit frame, the hottest tables, DMA buffers
    SD card: the user's archives; baked match images

Today the presentation module runs on the simulation thread and shares the modules' memory; the play-test runs only
the rasteriser on a second thread (`playtest/src/main.rs`, `draw_frames`). Moving the presentation module's frame to
core 1 means it reads the view region while core 0 runs the next tick. The view is already a copy made at the end
of a tick (`core/src/play/view.rs`); stage 7 checks what else the frame reads and gives it a snapshot or a lock.

### 5.5 Smaller memory

In order of gain for effort:
1. A real allocator for the block (first fit with joining, or a size-class heap): 36.9 MiB down to the live 12.9.
2. Load only the features the map uses: about 7 MiB down to under 1 (to be measured).
3. A small map. Painted Desert costs 8.6 MiB of load data and about 10 MiB of block (cells, grids, pass maps).
   These scale with the map's area; pick the first target map by this number.
4. Radar arena from 2 MiB to what two players need; event queue and `Game` record sized for 2 players.
5. One side's unit types only, or only the types a match can build: 2.2 + 1.3 + 1.4 MiB down by half or more.
6. Presentation: no menus, campaign or multiplayer screens in the image; start straight in a match. 8 to 9 MiB
   today, target 3.
7. Rasteriser caches with a byte limit and least-recently-used eviction in place of keep-forever.

### 5.6 Cheaper maths (only if stage 5 says so)

Replace, in this order, measuring after each: the pose trig of `scripts` (a 4096-entry sine table and 64-bit
fixed point in place of the 120-bit series and the 80-bit multiply); `units`' `align`; `movement`'s double-double
square root and arctangent; then `f64` on the hottest remaining paths by fixed point. Each replacement changes
results and ends byte-equality with the wasm build for good, so it comes after everything that can be checked
against it.

## 6. Memory budget (32 MB PSRAM, 768 KB internal)

Targets, not measurements, except the "today" column.

| Item | Today | Target | How |
| --- | ---: | ---: | --- |
| Block | 32.1 MiB touched, 12.9 live | 7 MiB | allocator; small map; smaller arena |
| Load data | 21.9 MiB | 7 MiB | map's features only; small map; fewer unit types |
| Presentation memory | 8.1 to 9.0 MiB | 3 MiB | match screens only; pack the fixed pools |
| View, windows, scratch | 0.4 MiB | 0.5 MiB | as is |
| Rasteriser pictures, models, tiles | unmeasured | 6 MiB | cache with a byte limit |
| Engine heap (archive directories, queues, tables) | unmeasured | 2 MiB | baked image removes the parsers; mount only the archives needed |
| Sound samples | unmeasured | 2 MiB | few channels, 11 kHz, loaded on first use |
| RGB565 frame for the panel (1024x600) | - | 1.2 MiB | or 0.6 MiB if only the 640x480 window is kept |
| Slack | | 1.3 MiB | |
| **PSRAM total** | | **30 MiB** | |
| 8-bit frame 640x480 | - | 300 KB internal | |
| Stacks (tick, frame, audio, USB) | 1 GiB + 64 MiB reserved | 200 KB internal | measure the real depth in stage 2 |
| ESP-IDF, drivers, DMA | - | about 200 KB internal | |

Program size: the simulation modules are 0.64 MB of wasm and the presentation module 1.0 MB; expect 3 to 6 MB of
machine code with the engine, inside the EV board's 16 MB flash. Code runs from flash through the cache; the
hottest functions can be placed in internal RAM.

## 7. CPU budget (33.3 ms a tick, 33.3 ms a frame, one core each)

**Assumptions**, each to be replaced by a board measurement in stage 4:
- A P4 core runs this code 30 to 60 times slower than the desktop core measured. CoreMark gives 24 to 35 (about
  1250 to 1385 against 33,000 to 50,000); the upper end allows for a working set that does not fit the 64 KB + 512 KB
  caches and falls through to PSRAM, and for code run from flash.
- Software `f64` is not in that factor and adds to it.
- Native code is no slower than wasmtime's, and saves the meter and part of the crossing cost: taken as equal.

| Work | Desktop | P4 at 30x | P4 at 60x | Budget |
| --- | ---: | ---: | ---: | ---: |
| Early skirmish, simulation (duel, first minute) | 0.10 ms | 3 ms | 6 ms | 33 ms |
| 80-tank battle, simulation | 1.9 ms | 57 ms | 114 ms | 33 ms |
| 80-tank battle, simulation, pose and `align` at a tenth of their cost | about 1.1 ms | 33 ms | 66 ms | 33 ms |
| Presentation frame, 80 tanks (3.3 less 1.9, load time included) | under 1.4 ms | 42 ms | 84 ms | 33 ms |
| Rasteriser frame | 0.25 ms | 8 ms | 15 ms | shares core 1 |
| Palette pass, 307,200 pixels at about 10 cycles | - | 8 ms | 8 ms | shares core 1 |

Reading: an early skirmish fits easily. The 80-tank battle does not fit as the code stands, and fits at the kind
end of the range only after the maths work. So the honest first target is about 50 units in all at 30 ticks a
second, with the tick rate allowed to drop in large fights (the original did the same on slow machines). The frame
side is over budget at 30 frames a second with 80 units on screen; it can run at 15 without touching the tick.

## 8. Roadmap

Each stage ends with a result that can be checked. Stage 4 needs only a board and can run beside 1 to 3.

**Stage 0. Finish measuring on the desktop** (partly done, section 3).
Remaining: the deepest native stack of a tick and of a frame; the engine's heap and the rasteriser's caches in a
live session; block and load figures for three small maps, to pick the target map; the unit count of the duel over
time, to tie the 0.10 ms figure to a number of units.
*Done when* `docs/esp32/measurements.md` has those numbers and a target map is named.

**Stage 1. One module, two ways.** Take `economy` (10 KB, 19 imports, float-heavy, no load step). Build it natively
for a 32-bit desktop target behind a `native` feature and link it into the core through a first cut of the direct
back end, with the other modules still in wasm (the shared memory then has to sit below 4 GiB with one of 4.1's two
placements). Separately, run `economy.wasm` through wasm2c and link that.
*Done when* `bench/duel.txt` for 9000 ticks writes the same `trace.txt` and `events.txt` as the all-wasm build, both
ways, and decision 1 and the placement of 4.1 are written down with the reasons.

**Stage 2. All simulation modules native on the desktop.** The direct back end complete; wasmi and wasmtime behind
a feature; module and group prefixes on every export and import; one panic handler.
*Done when* the duel, the 80-tank battle and the scenarios under `netplay/scenarios/` write files identical to the
wasm build's; the per-tick time is no worse than wasmtime's; and the stack depth is measured.

**Stage 3. Shrink.** The allocator, the map's features only, the smaller arena, the baked match image and its
desktop tool (5.3, 5.5). Results may now differ from upstream (block offsets are part of the state), so the check
changes.
*Done when* a match on the target map fits 14 MiB of block and load data; the build loaded from an image and the
build loaded from the archives write the same files as each other; and `events.txt` still matches stage 2's, or
each difference is explained.

**Stage 4. Board bring-up.** P4 board, ESP-IDF 5.5.3 or later, Rust `std`. Mount the SD card, open an archive with
the `files` crate, draw the target map's terrain into a 640x480 8-bit buffer, palette it to the panel, scroll it
with a USB mouse.
*Done when* the map scrolls at 30 frames a second, and these are measured and entered in section 7: PSRAM copy
speed, SD read speed, the time of 10,000 `GetSweetSpot`-style poses, the time of a million `f64` multiplies and
divides, the palette pass.
*Decision:* if the measured factor against the desktop is above 60, stop and reconsider the goal before stage 5.

**Stage 5. The simulation on the board, headless.** Stage 3's build for `riscv32imafc-esp-espidf`; load a baked
image; run the duel and the battle without drawing; print the events digest and the time of each tick over serial.
*Done when* the digest equals the desktop native build's, and the per-tick times (mean, 95th percentile, worst) are
in section 7.
*Decision:* which of 5.6's replacements are needed, from the board's own profile.

**Stage 6. Speed.** The maths replacements chosen in stage 5, typed shortcuts for the busiest crossings, hot code
and tables in internal RAM.
*Done when* the duel holds 33 ms at the 95th percentile for its first ten minutes, and two boards (or the board and
the 32-bit desktop build of the same source) write the same digest.

**Stage 7. A playable match.** The presentation module (match screens only) and the rasteriser on core 1, the
palette pass, USB mouse and keyboard, sound effects over I2S.
*Done when* a person can play a skirmish against the computer player on the target map from start to victory
screen, at 30 ticks a second with 50 units and no fewer than 15 frames a second.

**Stage 8. Later.** Loading on the board without a baked image; more maps; lockstep play between two boards through
the C6; music; an S3 demo.

## 9. Risks

| Risk | Likelihood | What to do |
| --- | --- | --- |
| A match does not fit 32 MB after the cuts | medium | stage 3 proves it on the desktop before any board work depends on it; next cuts in section 10 |
| The P4 is more than 60 times slower than the desktop on this code (PSRAM misses, software `f64`, code in flash) | medium | stage 4 measures before the port; lower the unit target; maths work earlier |
| The native build does not match the wasm build and the cause is hard to find | medium | `events.txt` and the per-tick state hash in `trace.txt` name the first differing tick; fall back to wasm2c, which keeps wasm's semantics |
| Module code relies on wasm behaviour a native build lacks: out-of-range reads returning without a fault, wrapping of 32-bit address sums, trapping float-to-int conversion (`-mno-nontrapping-fptoint`) | medium | 32-bit target keeps the wrapping; audit the conversions; run stage 2 with address checks in the helpers |
| Native stack use is far above what internal RAM can give | low to medium | measure in stage 2; put the tick's stack in PSRAM |
| Rust on the P4: tier 3 target, nightly, thin wrappers for DSI, PPA, USB host | medium | stage 4 is exactly this; drivers can be C components called from Rust |
| The frame reading shared memory from core 1 while core 0 ticks | medium | snapshot the view at the end of a tick, as now; otherwise run the frame on core 0 between ticks |
| Drift from upstream with every module change | certain | keep stages 1 and 2 as a thin `native` feature that could be offered upstream; keep maths and layout changes in few files; or take the wasm2c path, which has no drift before stage 6 |
| Chip revision: v1.x boards at 360 MHz, not image-compatible with v3.x | low | buy v3.x; one build configuration |

## 10. What is dropped first if over budget

Memory, in order: music; the second side's unit types; sound channels and sample rate; picture caches (more SD
reads while playing); the panel-sized RGB565 frame (keep only the 640x480 window); the presentation module's
remaining menus; a smaller map still.

Time, in order: frames to 15 a second; the unit cap; the computer player's thinking spread over more ticks; line of
sight and radar updated every second tick (changes play); ticks to 15 a second with double steps (changes feel);
320x240 map view.

## 11. Open questions

1. How deep is the native stack in a tick? (1 GiB is reserved today; nobody has measured the need.)
2. What does software `f64` cost on the P4 across the weapons, movement and orders modules?
3. How big are the engine's heap and the rasteriser's caches in a match?
4. Which stock map is the smallest that still plays well with two players, and what does it cost?
5. Does anything in the presentation module's frame read simulation memory outside the view region?
6. Native Rust or wasm2c (stage 1)? Real addresses or a wrapping base (stage 1)?
7. Does the block's allocator order change `events.txt`, or only the state hash?

## 12. Sources

- ESP32-P4 datasheet v0.7 and chip revision v3.x user guide, documentation.espressif.com; ESP-IDF PPA and external
  RAM guides, docs.espressif.com; ESP32-P4-Function-EV-Board user guide.
- ESP32-S3 datasheet and product page (CoreMark 613.86 a core).
- Rust platform support pages for `*-esp-espidf` and Xtensa, doc.rust-lang.org; `esp-rs/esp-idf-sys`, `esp-rs/esp-hal`.
- WAMR build documentation and Espressif's `wasm-micro-runtime` component; wasm3 and WAMR figures on ESP32-C6,
  arxiv.org/html/2512.00035; wasmi, Pulley and WAMR on RP2350, arxiv.org/html/2604.27570v1.
- Total Annihilation CD README (system requirements).
- github.com/espressif/esp32-quake; github.com/alexkid77/openlara_esp32p4.
