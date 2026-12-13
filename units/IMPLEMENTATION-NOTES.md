# units implementation notes

## What was built
`units/` is a `no_std` Rust cdylib written from `specs/units.md` and the data kit.
- `src/lib.rs`: all 23 exported slots (Apply, the unit pass, Create/Kill/Death, Build/Repair, the queries, the references, the factory index), the four data words and the imports of the manifest entry, nothing else.
- `src/math.rs`: the kit runtime's `rotate_point`, `angle_of_vector` and `scaled_cosine` (Align and Bob need them). `rotate_point` computes sin and cos to a correctly rounded 64-bit mantissa with 120-bit fixed-point (i128) Taylor series, then rounds each product to a double as the runtime rule says; there is no 65536-entry table because the window is 32 KiB. `angle_of_vector` is an f64 atan (table of atan(k/16) plus a short series). Both were checked off-line against `runtime/vectors/rotate_point.bin` and `angle_of_vector.bin` (0 mismatches of 5152 and 22795), and `scaled_cosine` against its vector.
- `src/sine.rs`: the 512-entry sine table, made by `tools/gen_tables.py` and checked against `sine.bin`.
- `build.sh` / `ld-wrap.sh`: link at data base 491520, table base 336, stack 4096, then the kit's `wasm_fuel.py` for the fuel rule v1. `tools/submit.sh N` builds and submits as reqN.
- Every field access is an unaligned load or store at the `layout.json` offset (the records are packed).
- Pointers in the block are offsets; slot `block` arguments and import `block` arguments are addresses; `economy.RequestGranted` and `UpdateMetalExtraction` take offsets (their kind is `int`).

## Verdicts, in order
1. req1: `refused`: the manifest lists `env.__indirect_function_table` and the module did not import it.
2. req2: `differs` on 8 of 9 recordings (first field `Game.f14353`, `SimGlobals.g_factoryIndex`): my module read the data words one indirection too far.
3. req3: `equal` (all 9 recordings, recordings route, budgets not judged).
4. req4 (warning clean-up): `equal`.
5. req5 (last unused variable removed, the submitted source): `equal`, 9 of 9 recordings.

## Unclear points in the spec or kit
- The data words: ABI 8.2 says each exported global is the address of a 4-byte location, and the host writes the address of the record there. Section 2 of the spec says the module "reads `g_game`"; it is the location's content that is the record's address (one indirection, not two).
- ABI 9.1 requires the table import, which a module with no indirect call does not get; a static function pointer read (`ANCHOR`) keeps it, as the wind_meteors notes did.
- The spec's `Apply` rule "any kind whose unit is not alive where the table reads its `state` or its script" is read narrowly: only FINISH_CONSTRUCTION, and only when Finish would reach `state` and it is 0, answers 0.
- A death's reference loop: a reference at `head` whose `owner` is not the unit is taken out of the list and zeroed without an effect (the spec leaves its result to the module).
- Loops over lists (references, cargo, vectors) have an iteration cap so that a corrupt list cannot hang the module; no recording reaches it.
- Paths no recording reaches (the spec's "not covered" list: network step, FreeFactoryIndex, GetFactoriesInRadius, Build with a negative amount, SEND, CAPTURE, KILL_ALL, RELOAD_TYPE, wrecks that are placed, Align corner cases, rank changes) follow the spec text only and are untested.
- K8: RELOAD_TYPE does the kills and not the reload (engine slot), as the spec says.

6. req6, req7 (review fixes, with an alignment and a block-start check on UNLINK's `ref`): `differs` on 7 recordings; references live in memory the caller owns, unaligned and below the block.
8. req8 (UNLINK checks only that `ref` is non-zero and inside memory): `equal`, 9 of 9 recordings.

## Review answers (review.md)
1. Fixed: Place compares the raw `mode` with `flags & 3`.
2. Kept as is. The spec names only FINISH_CONSTRUCTION with a `state` of 0 as a read of `state` or `script` that has no defined result; the other table rows (SFX_OCCUPY, SET_STATE_BITS, SCRIPT_VALUE) only emit effects naming the unit and read neither word, so there is nothing to refuse. Refusing them on a missing script would change what a recording-covered call does. Asked as a non-blocking question in SPEC-QUESTIONS.md.
3. Fixed: UNLINK checks that `ref` is non-zero and inside memory (not aligned or inside the block: references are in caller memory) before it reads `owner`, then that it is in its owner's list.
4, 5, 7, 8. Not changed: no wrong result today, and the gate judges recordings; the list caps are a guard against a corrupt list, not spec behaviour.
6. Fixed: the second `GetGameType` result must be 2.

## Second review (review.md, findings 1-5)
1. Fixed: every node the UNLINK membership walk and `ref_unlink` visit is checked to lie in memory; a walk that leaves memory answers 0 (UNLINK) or stops.
2. Fixed: `Apply` answers 0 when the event (up to 64 bytes of it) is not inside memory; `GetFactoriesInRadius` answers 0 for a `pos` outside memory and skips `out` words outside memory. The spec names no such case, so this is the ABI 9.3 no-trap rule only.
3. Fixed: a `SimAlloc` that gives 0 makes `CreateFactoryIndex` and the vector growth do nothing. The spec defines no failure result (non-blocking question in SPEC-QUESTIONS.md).
4. Fixed: the dead `psize` and the duplicate range test are gone.
5. The UNLINK cap is now 4,000,000 steps, far above any list in memory; it only stops a cyclic list.
9. req9 (second review fixes): `equal`, 9 of 9 recordings. This is the last submission.

## Third review (review.md, findings 1-10)
1. Fixed: `Apply` checks `mem_ok` before it reads `kind` and `unit`.
2. Fixed: `create` answers 0 when the player's slice is unset (`begin` 0 or `end` < `begin`).
3. Fixed for `CreateUnit` (`pos`) and the `UnitRef*` slots (`r`, 16 bytes), by `mem_ok`. `FindUnitType*` still scan `name` unbounded: the string is the engine's, NUL-terminated, and no bound is defined.
4. Kept: the list caps only stop a corrupt or cyclic list; the cargo cap of 1,000 is far above `transportcapacity` of any type and no recording gets near it.
5, 6, 7, 10. Fixed (one size table, the always-true REPAIR test removed, merged arms, losses hoisted).
8. Fixed: named constants `CLASS_WORD_BASE`, `CLASS_PATH_ORDER_ATTACH` with their sources.
9. Kept: the anchor read is one volatile load, needed on a hot slot only because any exported slot may be the first call; it keeps the table import ABI 9.1 requires.
10. req10 (third review fixes): `equal`, 9 of 9 recordings.

## scripts 4.0 update (branch impl/scripts-load)
- `LoadScript(type, name)`: `files.LengthByName`, one `files.ReadAt` of the whole file into a `LoadAlloc` buffer, a second
  `LoadAlloc` of a 48-byte header (version, count, pieceCount, checksum, staticCount, 0, entries, names, piece names, code;
  absolute addresses into the buffer; the name tables are rewritten in place from file offsets to addresses). The checksum
  is computed by the module (section 5). A missing/empty file or failed read writes `UnitDef.data` 0 and returns 0.
  `UnitDef.data` is at offset 398 (`layout.json`).
- `SetCob(script, type)` and `CreatePlayerObjectState(model, type, owner)` read `type.data`; `SetCob` stores the checksum
  kept in the header. `services.GetCobChecksum` is no longer imported; `files.*` and `services.LoadAlloc` are.
- `RANDOM` calls `services.RandomInt(range)` every time (the replayer advances `rng.seed`); the module no longer touches the seed.
- Pose: ancestors are found from the `child`/`sibling` links, not `parent` (the pose recordings hold no read of `parent`;
  `mission-build-unit` call 21 differed until this). The piece-position slots still use `parent`.
- Other spec 4.0 behaviour changes (parent rule of the state build, START_WAIT's channel number, INIT_STATE's zeroed extent,
  rounding) were already as the old code had them.
- build.sh: exit 0, last line `metered /tmp/tmp.hABoHD/raw.wasm: 29792 -> 30586 bytes` (module 30586 bytes).
- Verdicts: req1 `differs` (mission-build-unit call 21, `RecordSimEvent 29` y coordinate; 8 recordings equal);
  req2 `equal` on all nine recordings (console-iwin included).
- Unclear: the kit gap the spec names (no read of `parent` in pose calls) is what caused req1; the spec's ancestor definition
  by child/sibling links resolves it. No open question.

## units (not gated, not submittable this session)
Only `units/src/lib.rs` changed: the two calls `scripts.SetCob` and `scripts.CreatePlayerObjectState` now pass the unit
type's `UnitDef` address (`d`) instead of the script data address (`d.data`); the import declarations' parameter names
changed, their signatures `[block, block]` and `[linear, block, block]` are the same wasm types. Nothing else of units
changed. `units/build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 31587 -> 31478 bytes`.
The units module was not submitted or gated.
