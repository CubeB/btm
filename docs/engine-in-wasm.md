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

One exception keeps a duty native even though it decides the outcome: **I/O behind a versioned interface with its own
conformance check**, such as the files service, which the files gate judges. The host has to get it right, and a
record names its major (section 7).

Performance makes no exception. Where the cost of a path is the crossing between module and host, WebAssembly is
faster (section 3.3). Where the cost is the work itself, a path stays native only if it doesn't decide the outcome.
The hash walk is the one such path (section 3.8).

## 3. What the native core decides today

Roughly 13,000 lines of `core/src/play` decide the outcome of a match. Some of `machine.rs` (the loader and the store)
stays native.

### 3.1 The engine-kept slots of the modules

`core/manifest.json` gives each module an `engine` key: slots of the module's own interface that the engine implements
natively (`engine_slots.rs`, `eslots_*.rs`, about 3,800 lines). There are 101 of them. About three quarters are save,
load, free, dump or menu queries, which no match reaches. The 27 that change a match:

| Module | Slots | Where |
| --- | --- | --- |
| mission | `SetMissionType`, `LoadCampaign`, `LoadMissionByName`, `SelectMission`, `AdvanceMission`, `SelectSchema`, `RefreshMapList`, `SetMissionUnitPosition` | `eslots_mission.rs` |
| players | `SetupPlayerSlot`, `InitPlayerResources`, `RebuildAIFeatureCells`, `NewConditions`, `RegisterConditions`, `DeleteConditions`, `FreeConditions`, `LoadDefaultAIScript` | `eslots_players.rs`, `eslots_mission.rs` |
| ai | `LoadProfiles`, `ResetAIPlayers`, `ParseDownloadableAiWeightScripts`, `ReparseAiWeightScriptsIfLimitNotSticky` | `eslots_ai.rs` |
| units | `UnitTypeSetAddTypeOrCategory`, `FindMissionUnit`, `ReloadUnitType`, `KillUnitsOfType`, `KillAllUnits` | `eslots_ai.rs`, `eslots_misc.rs` |
| map | `AllocateBuckets`, `FreeBuckets` | `eslots_misc.rs` |

### 3.2 The services group

`services.rs`, `files_svc.rs`, `gaf_tables.rs`, `events.rs`, `rand.rs`: about 1,200 lines.

- `GameRand`, `RandomInt`: the three random words, which are hashed every tick.
- `SimAlloc`, `SimAllocTagged`, `SimFree`, `SimRealloc`, `LoadAlloc`: the addresses the allocator returns, its overhead
  and where an allocation lies are free and never hashed, since a pointer hashes as an ID or as `heap`
  (`specs/engine-core.md`, section 3, "Pointers are IDs"). Which table element an object takes is judged where the
  module that owns the table chooses it.
- `RecordSimEvent`, `SimCaptureAlloc`: the sim event queue and the radar arena, which are the second judged output.
- `Emit`, `SchedPassDeliver`: outboxes, inboxes and the order of delivery.
- `TdfFile_*`, `TdfRecord_*`, `BuildDataPath`: the parser of the game's text data. Its output is what every unit,
  weapon and feature definition becomes.
- `GetGafFrame`, `InitGafSequence`, `StepGafSequence`, `GetGafSequenceFrame`: the frame tables the logic reads.
- `GetSlotDpid`, `FindSlotByDpid`: reads of the game record's player slots.

### 3.3 The world views

`worlds.rs`, about 1,300 lines: `econworld` (15 imports) and `pathworld` (18 imports). These are native reads of the
state block. They decide what economy and pathfinding see: which units are in play, which are moving, the pass maps,
the line of sight. The unit walk (`FirstUnit`, `LastUnit`, `NextUnit`) is the hottest crossing in a tick: about 2,660
calls a tick in `bench/duel.txt`, and about 3,300 in the match ozgb/btm#236 measured. It already runs module to module. `fastimports.rs` builds a small module that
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

`core/src/nan.rs` rewrites each module at load time so that every float result that can be a NaN comes out canonical
(`core/src/wasm.rs` turns off Cranelift's own canonicalization for that reason). So the bytes that run are not the
bytes that were hashed, and the rewrite's version is part of the match. Fuel is already compiled into each module
(`__fuel_set`), so it is not a problem.

### 3.8 The hash walk

`statehash.rs` and `lockstep.rs` don't change a match, but the sync hashes in a record come from them. An `h` line
holds the sync hash, which is not the trace's `tick` row. It is the judged walk with split classes
(`set_split_classes(true)`), taken with the viewer's fields masked: `Game.localPlayer`, `Game.playerIndex`, each
player's `displayTimer`, and bits 8 to 10 of every unit's flags. The mask writes those fields in place and restores them
afterwards (`docs/multiplayer-implementation.md` 8.4).

**It stays native.** One hash costs 1.5 to 4.6 times a whole tick of logic (section 11). The walk and the mask share
one version number, and a record names it. A replay whose version doesn't match the host's plays unverified instead of
reading every hash as a desync.

### 3.9 The network group

The `network` group has 22 imports (`SendUnitDamage`, `BroadcastPlayerEconomy` and the rest). `worlds::network_stub`
answers every one of them with 0, because btm's multiplayer runs lockstep and doesn't replicate events. The modules see
those answers, so the stub moves into the engine module, unchanged.

## 4. What stays native

| Duty | Why it can stay |
| --- | --- |
| Loader, linker, memory, table, fuel budgets | Specified by the ABI and the manifest, and named by the manifest's digest. The host sets each budget before each slot call (section 5.2) |
| Files service (`files` group): archive bytes, listing order, case folding | Versioned (`files` major 3) and judged by the files gate. The data is named by a digest (section 7.1) |
| The hash walk and its mask | The cost is the work, and it only verifies a match. Versioned and named in a record |
| Clock and pacer | Decide only how many ticks run per frame, never what a tick does. In lockstep, the turns decide |
| Window, display, sound, input: the `display`, `sound` and `interface` groups | Only presentation imports them, and presentation isn't judged state (section 7.2) |
| The `commands` group | Presentation hands the host a command as bytes. The host carries them to lockstep and the record. The engine module decodes them (section 3.5) |
| Network transport, turn sequencing, the record writer | Move commands around. They don't interpret them |
| Diagnostics, profiling, the gate harness | Outside a match |

The other majors of the manifest (`host`, `quirks`, `ref`, `rand_stream`, `sim_events`, `state_writer`, `view`) aren't
import groups. They version layouts and constants that the modules and the engine module share, so a record names them
through the manifest's digest.

The scenario parser moves into the engine module with the setup (section 10, step 6).

## 5. The shape after the move

### 5.1 Module-owned duties go home

Each slot in section 3.1 moves into the module whose interface it belongs to. mission becomes a whole module, the
conditions and player setup go into players, profile loading into ai, the lookups into units, and the buckets into
map. Then the manifest's `engine` keys list only slots that no match reaches, and those can move later or be dropped.

### 5.2 A new `engine` module

Everything that belongs to no subsystem goes into one new module, `engine`. It owns setup and the scenario parser, the
load sequence, the tick schedule, routes and inboxes, the random words, the allocators, the sim event queue and radar
arena, the text and frame parsers, command decoding and validation, the viewer, the network stub, the end test and
removal.

It **exports** the `services`, `econworld`, `pathworld` and `network` groups as interface groups. The ABI already
resolves one module's import to another module's slot (`docs/module-abi.md` 9.2), so to the other modules nothing
changes but who implements them. The unit walk that `fastimports.rs` generates today becomes part of this module.

It **imports** from the host only these, and gets no clock, no random source and no network:

| Import | What the host does |
| --- | --- |
| `files` | the files service, major 3 |
| `Fail(msg, len)` | ends the run with the message once the call has unwound, as `FatalError` does today. The engine module makes every judged failure through it: a full queue or arena, a service refusing a call with `docs/module-abi.md` 13's text (`import <name>: …`). So the run ends at the same call with the same text on every host (`specs/engine-core.md` 4.8) |
| `Log(msg, len)` | a diagnostic line |
| `TestMode()` | 1 in a test-mode run, 0 in a live one, so a full queue or arena ends the run or is counted (step 2; the group of these three is `engine_host`, `kit:interfaces/engine.h`) |

At step 2 the module imports only these three (no `files`: the parsers come at step 4), and it is the first entry of the manifest because the other modules import from it.

Traps (a module's `unreachable`, fuel run out) stay the host's to report, naming the module and the tick, because the
host makes every slot call (section 5.3).

What the host calls:

| Slot | What it does |
| --- | --- |
| `Setup(scenario, len, seat) -> int` | parses the scenario and starts the setup and the load (`engine-play.md` 4.2, 4.3); 0 if the scenario is accepted |
| `Tick(commands, len) -> int` | gives one tick's commands in their wire form and starts the tick |
| `Next(out, cap) -> int` | the next batch of slot calls of the setup, load or tick under way (section 5.3); 0 when it is done |
| `Events(out, cap) -> int` | the sim events of the last tick, for the event digest |
| `Remove()` | starts the removal of 4.8 |

**Fuel.** The host makes each slot call, so it still gives each instance its budget before the call, from the
manifest's `fuel_budget`, the engine module's own entry included. In play today every budget is `i64::MAX / 4`, so
nothing traps on fuel. A judged run uses the manifest's budgets, and since a record names the manifest, a trap happens
at the same call everywhere. The host keeps refuelling presentation as it does now.

**The seat** is an input of `Setup`, not of the display alone. The setup writes it to `Game.localPlayer` and
`Game.playerIndex`, the viewer reads it during the tick (the radar snapshots are made in the seat's turn,
`docs/multiplayer-implementation.md` 8.2), and its fields sit in hashed state. Peers on different seats still agree on
the sync hash because the mask covers those fields (section 3.8). A replay can be watched from another seat for the
same reason, but its radar snapshots then differ from the recorder's.

The host computes the sync hash itself, over the memory (section 3.8).

### 5.3 The engine plans the tick, the host runs it

WebAssembly can't start threads, so the engine module doesn't call the other modules itself. It decides *what* runs and
the host decides *how*: `Next` hands the host a batch of slot calls and says which of them may run together. The host
runs the batch and asks for the next one until the setup, the load or the tick is done. Today every batch is one call,
run on one thread.

This leaves room for a concurrent scheduler in the host's executor, but it doesn't make one free:

- **It needs a module set built for it.** Every module shares one linear memory, so running modules on several threads
  needs WebAssembly shared memory (the threads proposal). A module that imports a shared memory has to declare it
  shared, so its bytes and digest change, and section 6 has the loader refuse threads. wasmi can't load such a module
  at all. Each instance's fuel counter and stack pointer are its own globals, so instances on different threads need
  their own. A parallel host plays a parallel set, and a record of a serial set plays serially.
- **The shared services.** The order of random draws, allocations, outbox entries and sim events is judged. A batch can
  only hold slots that don't touch them, or the slots have to write into buffers that get merged in a fixed order. In
  `bench/duel.txt` these calls are rare inside a tick: about 10 a tick, and almost no random draws (the load makes
  nearly all of them).

## 6. What the host must still guarantee

WebAssembly is deterministic only within these limits, and the loader should enforce each of them:

- **Canonical NaNs** are done at build time, not load time (section 3.7). The loader checks for them, or refuses a
  module whose float operations aren't wrapped. The bytes it runs are then exactly the bytes whose digest a replay names.
  The kit's modules, which the core runs beside its own (`specs/engine-core-transition.md`), aren't built that way.
  Either the kit rebuilds them with the wrapping, or the load-time rewrite stays for them alone. Either way, step 1 of
  section 10 changes the kit.
- **No non-deterministic features**: no threads, no relaxed SIMD, no memory growth (the memory never grows already).
  The loader refuses a module that uses them.
- **Fuel** traps at the same call on every host, because it is counted in the module and the budgets come from the
  manifest (section 5.2).
- **Stack exhaustion is not deterministic today.** wasmi keeps its frames on the heap with no bound, while wasmtime
  stops at `max_wasm_stack` (256 MiB), so a deep recursion can trap on one and not the other. The ABI needs a call
  depth limit that every runtime counts the same way, or a rule that a module must not get near one. Open question.

## 7. What a replay holds

Once section 5 is done, a record (`btmrec 2`) names its code and data and carries neither:

```text
btmrec 2
modules <digest>          the logic's module set: ordered (name, blake3) pairs, without presentation (section 7.2)
manifest <digest>         core/manifest.json: memory layout, table, majors, signatures. Each module's entry is embedded in the module
host <majors>             the host groups the logic imports (files 3)
hash <version>            the sync hash the h lines hold (section 3.8)
spec <digest>             the tree of specs/, the host spec (section 8)
data <digest>             the game files the match read (section 7.1)
presentation <digest>     optional: the presentation it was played with (section 7.2)
slot <n>                  the recorder's seat
delay <n>                 the input delay, in ticks
hash_every <n>            the interval of the h lines
scenario <hex>
c <tick> <slot> <hex>
h <tick> <hex>
s <tick> <section> <hex>  optional: one section's hash (section 8.4)
end <tick>
```

A reader skips a line whose first word it doesn't know, so a later record can add a line without a new version. A
change to what an existing line means needs a new version. `btmrec 1`'s reader refuses unknown lines, and version 2
changes that.

Any host that speaks the record's majors and loads its manifest plays the record. It checks the `h` lines only if its
sync hash has the record's version.

### 7.1 The game data

Today's data digest hashes the sorted names and sizes of the archives, not their contents
(`docs/multiplayer-implementation.md` 7). That's a courtesy check at join, not a name for the data.

In a record, `data` is the digest of every file the logic read, the load and the match together: each file's name as
the logic asked for it and the blake3 of its bytes, in the order of first read. The files service computes it while it
serves the reads. That costs one more pass over bytes it reads anyway, not a hash of a multi-gigabyte install. A replay
client computes its own during its load and compares it before tick 1, and a mismatch can say which file differs. At
join, the name-and-size digest stays the quick check, and the sync hash of tick 0 stays the proof.

### 7.2 Presentation

The presentation module isn't in `modules`. The build digest includes `presentation` and `presentation_mp` today
(`machine.rs`, `builtin_modules`), because peers had to show the same screens. A record doesn't need that. It may name
the presentation it was played with, so the match can be watched as it looked, and a client may use another.

Two things have to hold for that:

- **Presentation imports only display-side groups**: `display`, `sound`, `interface`, `commands`, `files` (and
  `netlobby` in the multiplayer build). That's true today.
- **It can't write judged state.** Today it shares the one linear memory, with its own region at
  `presentation_memory` and its own table base, so only convention stops a write into the state block. It needs a
  memory of its own, with the view copied in as now. That changes the manifest.

### 7.3 Who fetches

btm doesn't fetch. Under the lobby direction (ozgb/btm#237), the lobby program sets matches up and hands btm its input,
and fetching by digest belongs there too. The lobby resolves a record's digests before it starts btm on it. btm only
checks that it has everything the record names, and refuses with the reason if it doesn't.

## 8. The host spec

The host is the one part of a replay that can't be fetched by digest and run. A replay names it by its majors, but
majors only help someone who already has a host that speaks them. The host spec closes that gap. It is **btm's
`specs/` folder, with the oracle kit each spec pins**. That's the same two inputs every btm module is built from:
an implementer works from a spec and the kit, and a spec cites the kit (`kit:docs/module-abi.md`) instead of copying
it. Together they say everything a host must do for a record to play, so that a person or an agent can build a host
from scratch, using only those, and check it against the record.

### 8.1 What it holds

A host can implement the spec in tiers, by what it wants to do with a record. A host that implements only the first
tier can still play every record.

| Tier | What a host must do | Where `specs/` states it |
| --- | --- | --- |
| Play | load the manifest and the modules into one memory, with the data words, the table, fuel and the NaN rule; answer `files`, `Fail` and `Log`; run the engine module's batches; read the record and give the engine module the seat and each tick's commands | `engine-core-transition.md` and `files.md` today, with the kit documents they cite (`kit:docs/module-abi.md`, `kit:docs/files-gate.md`, `kit:interfaces/files.h`); new specs for the engine module's host interface (sections 5.2, 5.3) and the record format (section 7) |
| Verify | compute the sync hash, to compare it with the `h` lines | `engine-core.md` today, with `kit:docs/trace-format.md`; a new spec for the sync hash with its mask and split classes (section 3.8), under the hash version the record names |
| Watch | answer the presentation module's groups: `display`, `sound`, `interface`, `commands` | `host-display.md` and `host-window.md`. None of it has to be bit-exact |

The spec leaves out what a host gets elsewhere: the game data, which the user supplies and the record names by
digest; the modules, the engine module among them, which come by digest from the mod store; and everything the host
is free to do its own way, such as the clock, the pacer, menus and the network.

### 8.2 How a record names it

A record names the spec with a `spec <digest>` line (section 7): the git tree hash of `specs/` at the commit the build
came from. That hash is already content-addressed, so the store can serve the tree by it, and most records name the
same one. The tree names the kit too: each spec opens its section 8 with the kit pin it's judged at, and the same
commit holds each pin's `MANIFEST.json` in `kit/manifests/`, giving every kit file's path, sha256 and size. So the
spec digest fixes the exact kit files a host is built from, without the record naming them.

What decides compatibility is still the majors and the hash version. The digest only says where to read them. A
change to what a spec requires bumps the major of the interface it describes, and with it the digest. An editorial
change gives a new digest too, but either tree describes a host that plays the record.

To archive a match independently of any store, an export can pack the record, its modules, the `specs/` tree and the
manifests of the pins it names, leaving out the game data. The archive names the kit by pin. A reader rebuilds it
from byte-tactics-moddable at that tag, with their own game data, and checks each file against the manifest by its sha256.
The oracle kits are not published: anyone with the game data and a build of that public repository (byte-tactics-moddable) can build one with
`oraclekit export` at the pinned tag (the export reads types from the build's `compile_commands.json`). btm cites kit files as `kit:<path>` at a pin, with the sha256 in `kit/manifests/`. Nothing assumes a download.

### 8.3 Standing on specs/ and the kit

The rule: a host must be buildable from `specs/` and the kit its specs pin. A spec cites a kit file as `kit:<path>`.
Any other reference to a document outside the folder is a gap, unless it names a well-established external standard
(the WebAssembly core specification, BLAKE3, an RFC). `tools/spec_citations.py` (ozgb/btm#244) keeps it that way:
it checks each `kit:` citation against the manifest of its spec's pin, and fails on a new gap, against a baseline of
today's gaps that can only shrink.

By its count on 2026-12-19, `specs/` cites the kit 1,589 times and has no gaps left: the last few were
rewordings, since none needed a file outside both inputs.

Three things no document stated as a spec:

- **The record format.** `btmrec 1` is now in `specs/multiplayer.md` 4.9 (ozgb/btm#250). `btmrec 2` (section 7) goes
  there when it's built.
- **The sync mask.** It's now in `specs/multiplayer.md` 4.5 and 3.2 (ozgb/btm#250). The split classes and the hash
  version of section 3.8 join it.
- **The engine module's host interface**: the slots and imports of section 5.2 and the batches of 5.3, once they're
  built. It needs a spec of its own.

### 8.4 Checking a rebuilt host

A record is its own end-to-end test: a host that plays it and computes every `h` line correctly conforms for that
match. The first line that differs gives the tick, but not where in the state. To narrow that down, a record can
also carry the hash of each section of the state at a coarse interval (`syncdiag.rs` already computes these):

```text
s <tick> <section> <hex>   the hash of one section of the state after <tick>
```

Beside `specs/`, the store keeps a few small vectors for the Play tier: files service calls with their results, and a manifest
with modules that exercise the loader's rules. Then a host can be checked one part at a time before it plays a whole
match.

## 9. Conformance and the oracle kit

`specs/engine-core.md`, section 1, describes the core as native and the modules as the WebAssembly that it loads.
Section 4.9 leaves free how the core meets its modules, and what is judged is the outputs (the `tick` rows and the
event digest). Moving the core's logic into a module keeps the outputs and departs from the architecture as the
spec states it. **This is a non-conformant decision, and the PRs that make it should say so.**

- `wasm/modules.json` changes: a new `engine` entry, the moved slots taken out of the `engine` keys, and the
  `services`, `econworld`, `pathworld` and `network` groups resolved to a module. Step 1 changes the kit's modules or
  its loader rule (section 6), and section 7.2 gives presentation a memory of its own. Every such PR carries
  `oracle-kit-change-requested`.
- Every step must leave the stored scenarios' traces, event digests and display files byte for byte the same. Every
  group of the core gate must still pass: `hash`, `rand`, `events`, `commands`, `console`, `runtime`, `loader`,
  `fuel`, `host` and `files` (`specs/engine-core.md` 2 and 4.9). The `host` group judges the services' refusals,
  which the engine module then makes through `Fail` (section 5.2). The gate's static binary embeds the engine module and
  answers the moved groups through it. Every step carries `oracle-kit-check-requested`.

## 10. Order of work

Each step leaves traces identical, so each one is a PR on its own.

1. **Canonical NaNs at build time**, with the loader checking. Module digests become digests of the bytes that run.
   Changes the kit (section 6).
2. **The `engine` module, with the services that are pure functions of the state**: the random words, the allocators
   (the load allocator included, through the host-called `LoadBegin` and `LoadEnd`), the sim event queue and radar
   arena, `Fail`, `TestMode` and the network stub. The module is the first entry of the manifest, imports only
   `engine_host.Fail`, `Log` and `TestMode`, and keeps the load's depth, fill mark and mark in the block header's words
   0x20, 0x24 and 0x28. `Emit` and `SchedPassDeliver` are not here: they move in step 7 with the routes and inboxes
   they deliver through. Measure `bench/duel.txt` under both runtimes (`docs/performance.md`). Its spec is `specs/engine.md`.
3. **The world views**, into the engine module, taking over the unit walk of `fastimports.rs`. Measure again.
4. **The text and frame parsers** (`TdfFile_*`, `TdfRecord_*`, GAF). Measure the load time under the interpreter.
5. **The module-owned slots** of section 3.1, into their modules.
6. **Setup, the scenario parser and the load sequence**, with the seat as an input of `Setup`.
7. **The tick**: the plan of section 5.3, routes, inboxes, `Emit` and `SchedPassDeliver` (which need the inboxes,
   the route table, a way for the module to know its caller and a way to call another module's `Apply`, so the
   ABI's resolution of an import changes: a decision for the human when this step is groomed), `before_step`, the end
   test, removal.
8. **Commands, lockstep validation and the viewer.** After this step a record depends on the host only through the
   majors it names.
9. **A version number for the sync hash** (walk and mask), and a rule that any change to what either computes bumps it.
10. **The host spec**: write the spec of the engine module's host interface, and add the vectors.
11. **`btmrec 2`** with the lines of section 7, the data digest of 7.1 and presentation in a memory of its own (7.2). Records of version 1 stay playable only on a build that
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

  The hash walk is the opposite case: the cost is the work. It took 11.1 s over 9,000 rows, about 1.24 ms a hash.
  Against the tick figures of `docs/performance.md`, that is 1.5 times a tick of logic interpreted (0.83 ms) and 4.6
  times compiled (0.27 ms). Native code does that work best, so it stays native.
- **The engine module's host interface** (section 8.3) is the one part of the host spec no document states yet.
- **Presentation's own memory** (section 7.2): the view has to be copied across each frame. Measure what that costs.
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
