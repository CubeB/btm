# Moving the engine's simulation duties into WebAssembly

Status: proposal, 2026-12-19. Nothing here is built yet.

## 1. Summary

A match is meant to be a function of four inputs: the code that runs the logic, the scenario (setup and seeds), the
game data, and the commands of each tick. The subsystem modules are WebAssembly, and WebAssembly runs the same everywhere
once NaNs are canonical. That would make a module set's digest a complete name for the code, *except* that the native
core still does a large share of the logic itself. It loads missions, sets up players, steps the random generators,
allocates the state block, schedules the tick, routes effects, decodes commands and decides what each multiplayer peer
sees. Change any of that and the same modules with the same inputs play a different match.

This document moves the duties that can change the judged state or the sim events out of native code and into
WebAssembly. After the move the native host does I/O, timing, the window and the network, plus the hash walk, a hot
path that only verifies a match (section 4). Nothing else it does can make two runs of one record diverge. Then:

- **Replays** are the scenario, the commands and the sync hashes, plus *digests* (the module set, the manifest and the
  game data), the majors of the native interfaces the logic uses, and the digest of a host spec that says what a
  host must do to play them (section 8). They hold no code. The blobs come from the same store that will download mods by digest, and the base
  modules are just the default mod set. Most replays share one set, so embedding the blobs would only repeat it.
- **Multiplayer** peers agree on a match by agreeing on digests, and the host build stops mattering.
- **The native host** gets small enough to port to another platform, or to the browser, without porting game logic.

## 2. The rule

For each piece of native code, ask: *if two hosts did this differently, could the same record play out differently?*
If yes, it moves into WebAssembly. If no, it stays native.

Two exceptions keep a duty native even though it decides the outcome:

- **I/O behind a versioned interface with its own conformance check**, such as the files service, which the files gate
  judges.
- **Hot paths**, where a crossing into WebAssembly or interpreted code would cost too much (section 11). Each one has to
  sit behind a versioned interface. Any change to what it computes bumps the major, and a record names the majors it
  was played with (section 7).

The host has to get these duties right, but a replay can name their versions.

## 3. What the native core decides today

Roughly 13,000 lines of `core/src/play` decide the outcome of a match. Some of `machine.rs` (the loader and the store)
stays native.

### 3.1 The engine-kept slots of the modules

`wasm/modules.json` gives each module an `engine` key: slots of the module's own interface that the engine implements
natively (`engine_slots.rs`, `eslots_*.rs`, about 3,800 lines). About half are save, load, free, dump or menu queries,
which no match reaches. The ones that change a match:

| Module | Slots | Where |
| --- | --- | --- |
| mission | `SetMissionType`, `LoadCampaign`, `LoadMissionByName`, `SelectMission`, `AdvanceMission`, `SelectSchema`, `RefreshMapList`, `SetMissionUnitPosition` | `eslots_mission.rs`; the manifest marks the module `blocked` |
| players | `SetupPlayerSlot`, `InitPlayerResources`, `RebuildAIFeatureCells`, `NewConditions`, `RegisterConditions`, `DeleteConditions`, `FreeConditions`, `LoadDefaultAIScript` | `eslots_players.rs`, `eslots_mission.rs` |
| ai | `LoadProfiles`, `ResetAIPlayers`, `ParseDownloadableAiWeightScripts`, `ReparseAiWeightScriptsIfLimitNotSticky` | `eslots_ai.rs` |
| units | `UnitTypeSetAddTypeOrCategory`, `FindMissionUnit`, `ReloadUnitType`, `KillUnitsOfType`, `KillAllUnits` | `eslots_ai.rs`, `eslots_misc.rs` |
| map | `AllocateBuckets`, `FreeBuckets` | `eslots_misc.rs` |

### 3.2 The services group

`services.rs`, `files_svc.rs`, `gaf_tables.rs`, `events.rs`, `rand.rs`: about 1,200 lines.

- `GameRand`, `RandomInt`: the three random words, which are hashed every tick.
- `SimAlloc`, `SimAllocTagged`, `SimFree`, `SimRealloc`, `LoadAlloc`: the allocator decides which table element
  an object takes, and the hash judges that (`specs/engine-core.md`, section 3, "Pointers are IDs").
- `RecordSimEvent`, `SimCaptureAlloc`: the sim event queue and the radar arena, which are the second judged output.
- `Emit`, `SchedPassDeliver`: outboxes, inboxes and the order of delivery.
- `TdfFile_*`, `TdfRecord_*`, `BuildDataPath`: the parser of the game's text data. Its output is what every unit,
  weapon and feature definition becomes.
- `GetGafFrame`, `InitGafSequence`, `StepGafSequence`, `GetGafSequenceFrame`: the frame tables the logic reads.
- `GetSlotDpid`, `FindSlotByDpid`.

### 3.3 The world views

`worlds.rs`, about 1,300 lines: `econworld` (15 imports) and `pathworld` (18 imports). These are native reads of the
state block. They decide what economy and pathfinding see: which units are in play, which are moving, the pass maps,
the line of sight. The unit walk (`FirstUnit`, `LastUnit`, `NextUnit`) is the hottest crossing in a tick: about 2,600
calls a tick for pathfinding alone. It already runs module to module. `fastimports.rs` builds a small module that
answers it, and that was 3–4% faster than the host functions under the interpreter and about 2% faster compiled
(ozgb/btm#236). A call between modules costs less than a call out to the host, so the world views move into the
engine module with the rest (section 5.2).

### 3.4 The match

About 5,600 lines across `setup.rs`, `load.rs`, `initial_missions.rs`, `tick.rs`, `removal.rs`, `routes.rs`,
`routes_gen.rs`, `scenario.rs` and the router half of `machine.rs`:

- **Setup** (`specs/engine-play.md` 4.2): side data, the unit definition table and its order, slots, player records,
  the local player, game type 3 host records, settings.
- **Load** (4.3): seeds, game-type settings, the use-only list, state block sizes, the class word table, movement
  classes, the frame tables, the initial missions (a native `%f` scanner and `_ftol`), the order of the load's
  module calls.
- **Tick** (4.4, 4.5): `before_step` (scenario keys applied at tick 1), `logic` (the schedule of module calls),
  routes and inbox order, drains, and `match_over`.
- **Removal** (4.8): kill every unit in table order and drain once.

### 3.5 Commands

`cmds.rs`, `iface_cmds.rs` and `commands.rs`, about 870 lines: scripted `spawn`, `order` and `console` lines,
and presentation commands with their unit refs, turned into event payloads. In multiplayer, `lockstep_hook.rs` also
validates commands and skips some of them, and every peer has to skip the same ones.

### 3.6 The multiplayer viewer

`viewer.rs`, about 350 lines. In multiplayer, the logic runs under a viewer that every machine shares: which player is
viewed and which is local during each player's turn, and around calls that name a player. Each player's radar, sonar
and jammed bits are swapped in and out of `Unit.flags`. A multiplayer match depends on this code as much as on any
module.

### 3.7 Preparing a module

`nan.rs` rewrites each module at load time so that every float result that can be a NaN comes out canonical
(`core/src/wasm.rs` turns off Cranelift's own canonicalization for that reason). So the bytes that run are not the
bytes that were hashed, and the rewrite's version is part of the match. Fuel is already compiled into each module
(`__fuel_set`), so it is not a problem.

### 3.8 The hash walk

`statehash.rs` doesn't change a match, but the sync hashes in a record come from it. **It stays native**: one hash
costs more than a whole tick of logic (section 11). The walk gets a version number of its own, and a record names it. A
replay whose version doesn't match the host's plays unverified instead of reading every hash as a desync.

## 4. What stays native

| Duty | Why it can stay |
| --- | --- |
| Loader, linker, memory, table, fuel budget checks | Specified by the ABI and the manifest, and named by the manifest's digest |
| Files service (`files` group): archive bytes, listing order, case folding | Versioned (`files` major 3) and judged by the files gate. The data is named by its digest |
| The hash walk | Hot path, and it only verifies a match. Versioned and named in a record |
| Clock and pacer | Decide only how many ticks run per frame, never what a tick does. In lockstep, the turns decide |
| Window, display, sound, input, the presentation's host groups | Presentation isn't judged state. Its groups are versioned by their majors |
| Network transport, turn sequencing, the record writer | Move commands around. They don't interpret them |
| Diagnostics, profiling, the gate harness | Outside a match |

The scenario parser can stay native **only** if its output is a fixed binary layout that the engine module reads.
Otherwise it moves too. Moving it is simpler.

## 5. The shape after the move

### 5.1 Module-owned duties go home

Each slot in section 3.1 moves into the module whose interface it belongs to. mission becomes a whole module, the
conditions and player setup go into players, profile loading into ai, the lookups into units, and the buckets into
map. Then the manifest's `engine` keys list only slots that no match reaches, and those can move later or be dropped.

### 5.2 A new `engine` module

Everything that belongs to no subsystem goes into one new module, `engine`. It owns setup, the load sequence, the tick
schedule, routes and inboxes, the random words, the allocators, the sim event queue and radar arena, the text and
frame parsers, command decoding and validation, the viewer, the end test and removal.

It **exports** the `services`, `econworld` and `pathworld` groups as interface groups. The ABI already resolves one
module's import to another module's slot (`docs/module-abi.md` 9.2), so to the other modules nothing changes but who
implements them. The unit walk that `fastimports.rs` generates today becomes part of this module.

It **imports** from the host only `files` and a log line. It gets no clock, no random source and no network.

What the host calls is small:

| Slot | What it does |
| --- | --- |
| `Setup(scenario, len) -> int` | the setup and the load (`engine-play.md` 4.2, 4.3); 0 on success |
| `Tick(commands, len) -> int` | delivers one tick's commands in their wire form and starts the tick (section 5.3) |
| `Remove()` | the removal of 4.8 |
| `Events(out, cap) -> int` | the sim events of the last tick, for the event digest |

The host computes the sync hash itself, over the memory (section 3.8).

The presentation module keeps reading the view. In multiplayer, the host tells the engine which seat to put back for
the display after each tick. This is the only seat-dependent input, and it never reaches judged state.

### 5.3 The engine plans the tick, the host runs it

WebAssembly can't start threads, so if `engine` called every module slot itself, a concurrent scheduler would be
impossible. Instead the engine module decides *what* runs and the host decides *how*. `Tick` and a `Next(out, cap)`
slot hand the host the next batch of slot calls and say which of them may run together. The host runs the batch and
asks for the next one until the tick is done. Today every batch is one call and the host runs it on one thread. A
concurrent scheduler later changes only the host.

Running slots in parallel needs two more things, and neither depends on this move:

- **Shared memory.** Every module shares one linear memory, so parallel slots need WebAssembly shared memory (the
  threads proposal). wasmtime has it and wasmi doesn't, so the interpreter stays serial and gives the same results.
- **The shared services.** The order of random draws, allocations, outbox entries and sim events is judged. A batch can
  only hold slots that don't touch them, or the slots have to write into buffers that get merged in a fixed order. In
  `bench/duel.txt` these calls are rare inside a tick: about 10 a tick, and almost no random draws (the load makes
  nearly all of them).

## 6. What the host must still guarantee

WebAssembly is deterministic only within these limits, and the loader should enforce each of them:

- **Canonical NaNs** are done at build time, not load time (section 3.7). The loader checks for them, or refuses a
  module whose float operations aren't wrapped. The bytes it runs are then exactly the bytes whose digest a replay names.
- **No non-deterministic features**: no threads, no relaxed SIMD, no memory growth (the memory never grows already).
  The loader refuses a module that uses them.
- **Fuel** traps at the same call on every host, because it is counted in the module.
- **Stack exhaustion is not deterministic today.** wasmi keeps its frames on the heap with no bound, while wasmtime
  stops at `max_wasm_stack` (256 MiB), so a deep recursion can trap on one and not the other. The ABI needs a call
  depth limit that every runtime counts the same way, or a rule that a module must not get near one. Open question.

## 7. What a replay holds

Once section 5 is done, a record (`btmrec 2`) names its code and data and carries neither:

```text
btmrec 2
modules <digest>        the module set: ordered (name, blake3) pairs, the same digest the mod store resolves
manifest <digest>       the memory layout, table, majors and budgets
host <majors>           the host groups the logic imports (files 3)
hash <version>          the hash walk the h lines were computed with
spec <digest>           the host spec (section 8)
data <digest>           the game data
scenario <hex>
c <tick> <slot> <hex>
h <tick> <hex>
end <tick>
```

A replay client resolves `modules` through the mod store. If it lacks the set, it fetches it, and the base set is one
it already has. Any host that speaks those majors and loads that manifest plays the record. It checks the `h` lines
only if its hash walk has the record's version. Viewing needs the
presentation groups as well, which the client's own presentation module provides, so a replay can be viewed with a newer
presentation than it was played with.

## 8. The host spec

The host is the one part of a replay that can't be fetched by digest and run. A replay names it by its majors, but
majors only help someone who already has a host that speaks them. The host spec closes that gap. It is a bundle of
documents that says everything a host must do for a record to play, so that a person or an agent can build a host
from scratch and check it against the record.

### 8.1 What it holds

The bundle is split into tiers by what a host wants to do with a record. A host that implements only the first tier
can still play every record.

| Tier | What a host must do | Documents |
| --- | --- | --- |
| Play | load the manifest and the modules into one memory, with the data words, the table, fuel and the NaN rule; answer `files`; read the record and give the engine module each tick's commands | `docs/module-abi.md` (minus the services of 9.3, which the engine module implements), `interfaces/files.h` and `docs/files-gate.md`, the record format of section 7 (section 8.3) |
| Verify | compute the sync hash, to compare it with the `h` lines | `docs/trace-format.md` and `data/trace_schema.json`, at the hash version the record names |
| Watch | answer the presentation module's groups: `display`, `sound`, `interface`, `commands` | `specs/host-display.md`, `specs/host-window.md` and the groups' headers. None of it has to be bit-exact |

The bundle leaves out what a host gets elsewhere: the game data, which the user supplies and the record names by
digest; the modules, the engine module among them, which come by digest from the mod store; and everything the host
is free to do its own way, such as the clock, the pacer, menus and the network.

### 8.2 How a record names it

The bundle is content-addressed and lives in the same store as the modules. A record names it with a `spec <digest>`
line (section 7). Most records name the same bundle, so no record carries its own.

What decides compatibility is still the majors and the hash version. The digest only says where to read them. A
change to what a document requires bumps the major of the interface it describes, and with it the bundle's digest.
An editorial change gives a new digest too, but either bundle describes a host that plays the record. Bundles are
immutable once published, so an old record's bundle can always be fetched.

To archive a match independently of any store, an export can pack the record, its modules and its host spec into one
file, leaving out only the game data.

### 8.3 Standing alone

A bundle is only useful if it needs nothing outside itself. Every path a document in it cites has to be in the bundle
too, and a check that lists the citations and fails on a missing one runs whenever a bundle is built.

One part isn't written down well enough for that yet: **the record format**. It is the doc comment in
`lockstep_hook.rs` and `docs/multiplayer-implementation.md`, 4.8. `btmrec 2` needs a document of its own that the
bundle can hold.

### 8.4 Checking a rebuilt host

A record is its own end-to-end test: a host that plays it and computes every `h` line correctly conforms for that
match. The first line that differs gives the tick, but not where in the state. To narrow that down, a record can
also carry the hash of each section of the state at a coarse interval (`syncdiag.rs` already computes these):

```text
s <tick> <section> <hex>   the hash of one section of the state after <tick>
```

The bundle also carries a few small vectors for the Play tier: files service calls with their results, and a manifest
with modules that exercise the loader's rules. Then a host can be checked one part at a time before it plays a whole
match.

## 9. Conformance and the oracle kit

`specs/engine-core.md`, section 1, describes the core as native and the modules as the WebAssembly that it loads.
Section 4.9 leaves free how the core meets its modules, and what is judged is the outputs (the `tick` rows and the
event digest). Moving the core's logic into a module keeps the outputs and departs from the architecture as the
spec states it. **This is a non-conformant decision, and the PRs that make it should say so.**

- `wasm/modules.json` changes: a new `engine` entry, the moved slots taken out of the `engine` keys, and the
  `services`, `econworld` and `pathworld` groups resolved to a module. Every such PR carries
  `oracle-kit-change-requested`.
- Every step must leave the stored scenarios' traces, event digests and display files byte for byte the same. The gate
  groups `rand`, `events`, `commands` and `console` must still pass, which means the gate's static binary embeds the
  engine module and answers those groups through it. Every step carries `oracle-kit-check-requested`.

## 10. Order of work

Each step leaves traces identical, so each one is a PR on its own.

1. **Canonical NaNs at build time**, with the loader checking. Module digests become digests of the bytes that run.
2. **The `engine` module, with the services that are pure functions of the state**: random words, allocators, sim
   event queue, `Emit`, `SchedPassDeliver`. Measure `bench/duel.txt` under both runtimes (`docs/performance.md`).
3. **The world views**, into the engine module, taking over the unit walk of `fastimports.rs`. Measure again.
4. **The text and frame parsers** (`TdfFile_*`, `TdfRecord_*`, GAF). Measure the load time under the interpreter.
5. **The module-owned slots** of section 3.1, into their modules.
6. **Setup and the load sequence.**
7. **The tick**: the plan of section 5.3, routes, inboxes, `before_step`, the end test, removal.
8. **Commands, lockstep validation and the viewer.** After this step a record depends on the host only through the
   majors it names.
9. **A version number for the hash walk**, and a rule that any change to what the walk computes bumps it.
10. **The host spec**: the record format document of section 8.3, the bundle, its citation check and its vectors.
11. **`btmrec 2`** with the digests and versions of section 7. Records of version 1 stay playable only on a build that
    matches them.

## 11. Open questions and risks

- **Performance.** Measured on `bench/duel.txt` (9,000 ticks, simulation only, interpreter build of 2026-12-17,
  `CORE_PROFILE=1`):

  | Native work in a tick | Calls a tick |
  | --- | ---: |
  | `pathworld.LastUnit` + `NextUnit` (module to module since ozgb/btm#236) | about 2,660 |
  | `SchedPassDeliver` | 144 |
  | `econworld`, mostly `UnitInfo` and `NextUnit` | about 67 |
  | `Emit`, `RecordSimEvent`, the allocator | about 10 |

  All the tick's imports together take at most about 8% of tick time. That's an upper bound, because the profiler's
  clock costs about as much as an 11 ns call. ozgb/btm#236 measured the unit walk module to module against host
  functions: 3–4% faster under the interpreter, about 2% compiled. When the cost is the crossing and not the work, wasm
  wins, so moving the rest should cost nothing and may gain a little. Steps 2 and 3 of section 10 measure it.

  The hash walk is the opposite case: the cost is the work. It took 11.1 s over 9,000 rows, about 1.24 ms a hash, 2.5
  times all the tick logic. Native code does that work best, so it stays native.
- **The state block layout.** `layout_gen.rs` (about 5,700 lines) is generated from `layout.json` for native
  Rust. The engine module needs the same generator with a wasm32 target.
- **Stack depth** (section 6).
- **Menus.** The mission queries that serve the menus and the map list (`GetBriefing`, `CountMissions` and the rest)
  don't affect a match. They can move with mission or stay native, but two copies of the mission parser is a bad
  outcome, so they should move.
- **Saving and loading a game** are outside the contract of `specs/engine-core.md` and out of scope here. Their engine-kept slots move
  whenever saving is built.
- **Mods replacing engine duties.** With the engine as a module, a mod set could replace it. Whether that is allowed
  is a separate decision. The digest scheme handles it either way.
