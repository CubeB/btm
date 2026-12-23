# units implementation notes

## What was built
`units/` is a `no_std` Rust cdylib written from `specs/units.md` and the data kit.
- `src/lib.rs`: all 23 exported slots (Apply, the unit pass, Create/Kill/Death, Build/Repair, the queries, the references, the factory index), the four data words and the imports of the manifest entry, nothing else.
- `src/math.rs`: the kit runtime's `rotate_point`, `angle_of_vector` and `scaled_cosine` (Align and Bob need them). `rotate_point` computes sin and cos to a correctly rounded 64-bit mantissa with 120-bit fixed-point (i128) Taylor series, then rounds each product to a double as the runtime rule says; there is no 65536-entry table because the window is 32 KiB. `angle_of_vector` is an f64 atan (table of atan(k/16) plus a short series). Both were checked off-line against `runtime/vectors/rotate_point.bin` and `angle_of_vector.bin` (0 mismatches of 5152 and 22795), and `scaled_cosine` against its vector.
- Speed: a turn works in doubles, and `turn_exact`, the 120-bit way above, is only for a point too near the middle of two ints for them to settle it
  (`turns_are_the_kit_s` in `src/math.rs` compares the two).
- Speed: `rotate_point` is `Turn::new(angle).apply(x, z)`, so Align finds the heading's sin and cos once for its four
  corners, not four times. The series' 128-bit products (`mul64`) and divisions by its small constants (`divs`) use
  64-bit words and constant shifts, since a `u128` multiply or variable shift is a call into `compiler_builtins` in
  wasm. A std harness comparing the old and new `math.rs` found no difference: `sincos` at all 65535 angles and 2x10^6
  random arguments, `mulfix`, `divs` and `mulround` at 2x10^7 random inputs each, and the old `rotate_point` against
  `Turn` at 5.4x10^6 points.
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

## units (not gated, not submittable this session)
Only `units/src/lib.rs` changed: the two calls `scripts.SetCob` and `scripts.CreatePlayerObjectState` now pass the unit
type's `UnitDef` address (`d`) instead of the script data address (`d.data`); the import declarations' parameter names
changed, their signatures `[block, block]` and `[linear, block, block]` are the same wasm types. Nothing else of units
changed. `units/build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 31587 -> 31478 bytes`.
The units module was not submitted or gated.

The scripts 4.0 behaviour is in `scripts/IMPLEMENTATION-NOTES.md`.


# Load slots (branch impl/units-load)

## What was built
`src/load.rs` has the five load slots of spec section 4 and the readers they need; `src/fbi_tab.rs` (made by `tools/gen_fbi.py`) is the table of the numeric
FBI fields and flag bits in the order of the spec's table; `src/sine.rs` now keeps a quarter of the sine table (129 entries) and mirrors it, to make room.
- `InitUnitCategories` empties the table of category names (a static array of text address, length and mask offset; the texts are the FBI buffers kept in
  the load region, or the module's own `none` and `ALL`).
- `LoadUnitTypes`: moveinfo classes (`LoadAlloc` copy of the name), filter, `_strcmpi` insertion sort of whole records (stable; a 585-byte static is the
  spare record), `unitDefCountBits`, the sound category names of `gamedata\sound.TDF` (address and length into the kept file), `MODEL PTRS`, then each type:
  FBI rules in the spec's order (imports: `MissionTypeFromName`, the category masks, `FindOrLoadFeatureType`, five `FindWeaponByName`, `BUILDING YARD`),
  3DO (relocation, face order, mirror, height), gui files, `scripts.LoadScript`; then `sidedata.TDF` for the lists of what builders build (`CANBUILD <name>`).
- `LoadDownloadMenus`: `FindFirst`/`FindNext`/`FindClose` on `download\*.TDF` into a 280-byte static record, `DOWNLOADMENU`, then each file; the page counts,
  the download flag and the appended ids are done as each entry is read (spec steps 2 to 4 as one pass: same result, see Q5).
- `AllocateUnitMemory`: three allocations, the pool, the insertion sort of the players with one `GetGameType` call a comparison, the slices.
- `GetMovementLimits`: the defined classes (`name` not 0) in index order.
- TDF reading: `item` is the one tokenizer (field, section with its body, end); comments are blanked in place in the kept buffer; a field lookup is the last
  match among the direct fields of a section, a section lookup the first match; `atoi` wraps; `atof` is a plain decimal reader (mantissa of 17 digits scaled by
  an exact power of ten, one rounding), not the kit's 80-bit rule: it differs from MSVC's only when the 80-bit result is a double tie, which no FBI value of the
  recording does (a field read as a float or as 16.16 would have to land within one unit of a rounding boundary).
- Memory: everything kept is `LoadAlloc` (files read whole, class names); working memory is the window (statics: path, text, find record, spare record, the
  tables of category names, sound names and download names) and the stack. No `SimAlloc` is made, because the recording holds none.
- `build.sh` strips the custom sections (`wasm-tools strip -a`), as weapons does: 40,527 bytes of the entry's 41,000.

## A local test of the load (`tools/loadtest.js`)
`node tools/loadtest.js module.wasm /data/tests/replay/units/orders-guard-reclaim.txt` instantiates the module with stub imports over a block built from the
recording's `r` lines, makes FBI, 3DO, moveinfo, sound and sidedata files from the recording's own results (inverting the rules), runs `InitUnitCategories`,
`LoadUnitTypes`, `AllocateUnitMemory`, `GetMovementLimits` and `LoadDownloadMenus`, checks every import in order against the `i` lines and compares the `w`
lines. Result on the last build: all 2,411 imports of `LoadUnitTypes` in order with their arguments, 21,104 fields equal, `AllocateUnitMemory` 21 imports and
12,295 fields equal, `GetMovementLimits` equal but for the last two classes (the test's moveinfo lacks a `BadWaterSlope` line), the spec's `ARMAAP` download
example, and a model with faces, a sibling and a child equal to an independent reading of the spec's model rules. It tests the module against the same
reading of the spec, with files of the test's own making: it cannot tell whether the real files differ in form.

## Verdicts, in order (this branch)
1. req1 (first build, 47,652 bytes, the load code at its first size): `differs`; the eight tick recordings `equal`; `orders-guard-reclaim` differs at call 1
   (`LoadUnitTypes`), field `MovementClass#0.name`, value `alloc#?`. The gate did not refuse the module for its size (the entry is blocked: `budgets` not judged).
2. req2 (the class name copy made with `LoadAlloc(104)` in place of `LoadAlloc(len + 1)`, a probe): the same verdict. Q3 in SPEC-QUESTIONS.md (blocking).
3. req3 (final module, 40,527 bytes, after the size work): the same verdict, nine of the ten recordings' results unchanged (the eight tick recordings `equal`).
A verdict names the first difference of a call only, so nothing of the load past `MovementClass#0.name` is visible in it. The local test above is the only
evidence for the other writes and the imports.

`build.sh`: exit status 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 45582 -> 45998 bytes` (the strip follows it, silently: 40,527 bytes).

## Unclear points in the spec or kit (load)
- Q3 (blocking): `MovementClass.name` is a `ptr` to an `alloc` in the replay schema; the replayer reads a `LoadAlloc` address as `alloc#?`.
- Q4 (steps 2 to 4 of `LoadDownloadMenus` done in one pass) and Q5 (`atof` is not the kit's scanner: the exact one costs 3.7 KB, the size budget has 473 bytes
  left): non-blocking.
- The spec branch `spec-load-units` of /work is one commit behind `origin/spec-load-units` ("Answer the third completeness review", same file, 20 lines). The
  branch merges both (the second as a merge of `origin/spec-load-units`); its amendments (a field lookup sees the fields of the section only, the same *k* for
  the extra category words, a word of at most 99 bytes, the vacated records not cleared, `atof` of the kit's scanner) are what the module reads.
- The spec's FBI table says `unitname` is read from the file with the default empty text: a file with no `unitname` key empties the record's name (the module
  does as written); the path of the FBI is made from the name before the rules, the path of the gui and script files from the name after them.
- `FBI_T`, the table of the numeric keys, is generated: `python3 tools/gen_fbi.py src/fbi_tab.rs`.
- Size: K15's 41,000 bytes fit only after the sine table was folded to a quarter, `put_text`, `cz` and `swap_faces` were kept out of line, and the bounds
  checks of the load's static tables were removed; 473 bytes are left.

## Load slots: exact atof and the verdicts (this round)
- `src/atof/` (from the weapons module's reader: 80-bit scanner, truncated multiplication, rule R, the power tables) replaces the plain decimal reader for every *dbl* reading (`load.rs` `atof` wraps it). Off-line check against `double_text.bin`: 3203 of 3203. Module 44,270 bytes (budget 48,000). `build.sh` exits 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 49305 -> 49910 bytes`.
- Verdicts: req1 (module unchanged): `differs` only on `units/orders-guard-reclaim`, `MovementClass#0.name`, value `alloc#?`; req2 (exact atof): the same, the other eight `equal`.
- Unclear: the `alloc#?` of a `LoadAlloc` address persists after the announced judge fix (SPEC-QUESTIONS.md, Q3); the verdict's kit says no interfaces tag and /data/MANIFEST.json has `version: null`.

## Final verdict (rebuilt judge)
- req4 (module unchanged, 44,270 bytes, sha256 e39f410f...fdcd3853fae): `equal` on all nine recordings of `units`, including `orders-guard-reclaim` (`MovementClass#0.name` now judged correctly). So the `alloc#?` of req1 to req3 was the host's out-of-date replayer, not the module. Q3 and Q5 are answered.
- `build.sh`: exit status 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 49305 -> 49910 bytes`.

## Code review of the load (answers)
Fixed: (1) the `CANBUILD <unitname>` tag is made by `bpx(.., cut = false)`, the whole name; (2) `GetMovementLimits` stops at the first entry whose 16 bytes are
not in memory (`mem_ok`); (3) `model_ok` checks a 3DO against the file before `make_model` (nodes, vertex, face and index ranges, the first face, vertex indices,
depth 16, node count by file length; a model that fails is treated as one that is missing: no relocation, no table word) and `item` stops at 24 nested sections;
(4) the yard cell count is clamped at 0 from below (the product of two `i16` cannot wrap an `i32`); (6) a 0 from `SimAllocTagged` is not written through for the
`CANBUILD`, `BUILDING YARD` and `CATEGORY MASK` allocations; (7) `load.rs` calls the crate's `atoi` (its own copy, `sgn`, `dig`, `wsp` removed); (8) `tools/gen_tables.py` prints `QSINE`
(checked identical to `src/sine.rs`).
Answered: (5) the spec (line 1242) says the category table holds at least 64 texts and the unit files name 57; the table holds 255, the sound-category table 128 and the
download table 256 (the spec bounds none of them above, the data names far fewer); the caps are a size choice, noted here. (6, rest) a refusal of a load allocation
is outside the contract (spec "not covered": "a refusal of any of the five load slots"), so `MODEL PTRS`, `DOWNLOADMENU` and the unit memory are not guarded.
(9) one load costs 105,732,127 fuel units in the local test (`loadtest.js`), 5% of the budget 2,147,483,647; no change.
Verdict req5 (module 44,873 bytes, budget 48,000): `equal`. `build.sh`: exit status 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 49899 -> 50556 bytes`.

## Second code review of the load (answers)
Spec merge: `spec-load-units` gained a commit (`bb0c132`); merged into this branch. Its diff: K15 and the manifest bullet now name both budgets (41000 in `interfaces-v205`, 48000 in the kit with #1753; the module stays within its kit's), and `LoadDownloadMenus` step 1 says any search of the table finds the type.
Budget (6): the kit in /data says 48000; the module is 45,332 bytes. It targets the kit's figure, as the spec now says.
1. Fixed: `model_ok` records every node (52 bytes) and face list it reaches as a file range (`claim`, up to 512) and refuses a model in which two ranges overlap, so no node or face is relocated twice.
2. Fixed: the slice loop stops at `poolCount`; allocations use the 16-bit pool.
3. Fixed: min corners are `fx * -0x100000 / 2` in 32-bit wrapping arithmetic; sizes and radius follow from them.
4. Fixed: `align` returns when `first` is not below the node's face count or the face has fewer than 4 indices (vertex indices are checked by `model_ok`).
5. Answered: the spec now says the game's type names are all different and any search of the table finds the type; the binary search stays.
7. Fixed: `add_to` ignores ids of 512 and over. 8. Fixed: past the table's 255 texts `mask_of` gives 0 (no mask) instead of a new mask a call.
9a. Kept: spec line 1221 says bits 9 and 10 both get `canreclamate`'s bit 0; the two rows are how the table says that, and removing one would cost code to save 20 bytes. 9b. Fixed: `sl` returns an empty slice for 0 bytes and the copies skip 0 bytes.
Verdict req11 (module 45,332 bytes): `equal`. `build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 50392 -> 51055 bytes`.

## Kit move to interfaces-v212 / reference-traces-v108
Merged `spec-load-units` (pin moved to the new kit; K14 and K15 settled, size budget 48000). No module change.
Verdict req1 (kit interfaces-v212 / reference-traces-v108, module 45,332 bytes): `equal` on all 9 `units` recordings. `build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 50392 -> 51055 bytes`.
