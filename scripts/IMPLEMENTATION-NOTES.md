# scripts implementation notes

## What was built
`scripts/` is a `no_std` Rust cdylib (`src/lib.rs`, with the bit-exact maths in `src/math.rs`), built by
`scripts/build.sh`:
- `ld-wrap.sh` is the linker wrapper of the wind_meteors module (drops `--stack-first`, `--allow-undefined`
  and the `__heap_base`/`__data_end` exports; adds `--no-stack-first` when the linker lists it).
- Link options: data base 589824, table base 432, stack 4096, `--import-memory --import-table`.
- The fuel pass is the kit's `tools/wasm_fuel.py` (rule v1); `--check` accepts the module (29255 bytes).
- `target-cpu=mvp` plus sign-ext and bulk-memory. No saturating float conversion is left in the module
  (`trunc64` in `math.rs` truncates a double by its bits).
- All 21 slots of the entry are exported. `UpdateObjectState` implements the update rule on the unit record. The three engine slots are not exported.
- Imports: the eleven of the entry (some unused). `Emit` publishes SET_YARD, AIM_DONE, EXPLODE_PIECE, ATTACH_TO_PIECE and
  SCRIPT_VALUE with the sizes of the entry's `publishes` (12, 16, 16, 20, 16).
- No statics but the four data words and constants (the strings, the table anchor, the maths tables).
- Rotation of a point, the angle of a vector, hypot and `bx_ftol` are the kit's runtime ported to Rust
  (`runtime/*.c`; the double-double arctangent tables are in `math.rs`). The sine and cosine of a 16-bit
  angle at 64 bits are computed (a 120-bit fixed-point Taylor series, rounded to nearest even) rather than
  read from the 65536-entry table, which would not fit the 32 KB window. `mathtest/` (a std crate that
  includes `math.rs`) checks them against `runtime/vectors` (`rotate_point`, `angle_of_vector`, `hypot`,
  `ftol`: no difference) and against the kit's generator for all 65536 angles (no difference).
- A direct-mapped cache of 16 `Trig` entries lives on the stack of one slot call (no static).
- `tools/replay.js` replays the four recordings of `tests/replay/scripts/` against the module with node
  (`node tools/replay.js module.wasm RECORDING [--cob=ptr|off] [--smoke]`). It names objects as the format
  does, sets the `r` lines, calls the slot, compares imports, `w` and `o` lines. `--smoke` also poses every
  unit's model and checks that the posed `offset` of each piece equals the piece-offset rule, and prints
  the stack depth reached (about 1.1 KB of the 4 KB).

## Update to spec v101/v102 (this session)
- (Superseded by the 4.0 section below: `GetCobChecksum` is no longer imported, the module computes the checksum.)
  The relocation guesses are gone (the table words are addresses). `CanPlaceUnitFootprint` is called by DROP_UNIT.
- Pose rule: a record is restored when it or any ancestor has `modified` 0 (walk up the parent links).
- The query, wait, unit value 4, SET_YARD and heading rules of the new spec were already as the code had them.
- `tools/replay.js` now puts each script and model in the `load_data` region of a 5136-page memory and checks that a call leaves the load data, the table header and the
  statics/pieces alone unless a `w` line says so. Locally 74 of 78 calls are equal; the other 4 are RunScripts calls flagged by my own extra check (a hash of a fixed 64 bytes of statics / 1344 bytes of pieces, not the real extent), which the gate judged `equal`.

## Verdicts, in order
1. req1 (kit interfaces-v102 in the verdict): `differs` on all four recordings, call 0, `RunScripts`,
   field `CobScript#1.statics`, value `0 elements`.
2. req2 (the same module with `RunScripts` returning at once): the same verdict on all four, so the cause
   is not in what the slot does. Raised as question A in `SPEC-QUESTIONS.md`.

3. Session 2, after merging main and spec-scripts (kit interfaces-v102, reference-traces-v64): req1 `equal` on all four
   recordings (module 30143 bytes). The old `CobScript#N.statics` verdicts came from the gate's length bug, now fixed;
   question A is resolved.

## Unclear points in the spec or kit
No question is open (`SPEC-QUESTIONS.md`: question A was the gate's length bug, resolved by the session-2 verdict).
Points the spec left unclear and later settled, or that I resolved by reading it:
- `UnitDraw View` has no layout in the kit; `UpdateObjectState` implements the spec's update rule on the unit record.
- TURN reads the rotation as an unsigned 16-bit value (`r16`), as the spec says.
- Unit values 12 and 14 are masked to 16 bits unsigned.
- The kit has no `map` import for the drop of a carried unit, so DROP_UNIT calls `map.CanPlaceUnitFootprint` with the
  address of the unit's `def`; `RecordSimEvent` is not used.
- Old-kit claims (checksum code, relocation guesses, `CobScript.table` as an offset) are gone: the kit is interfaces-v103,
  tables are linear addresses and `services.GetCobChecksum` gives the checksum.

## Review round 1 (this session)
- (Superseded: `RANDOM` now calls `services.RandomInt` every time; there is no `KEEP_RANDOM`.)
- DROP: `CanPlaceUnitFootprint` gets the address of `def` (block base + offset), as spec v102 says.
- EXPLODE_PIECE/effect piece range: spec now says it is not judged; left as is. Pose rule: the spec now says
  "equivalently, any ancestor with modified 0 at the start of the pass"; kept. `strend` removed.
- INIT_STATE with a null feature model: feature index outside the contract; left.
- The wind_meteors notes that were mixed into this file are removed.

4. Session 3 (merged main and spec-scripts, review fixes): req1 `equal` on all four recordings (module 30162 bytes).

5. Session 4 (merged main and spec-scripts; review round 2): req1 `equal` on all four recordings (module 30311 bytes).
   - Pose rule: only the root's subtree is posed and `pos` is added only for the root itself (new spec); a top-level
     sibling is restored but not posed. Piece offset adds the unit's angles for any parentless record.
   - Null `root` is guarded in `pose_unit_state` and `update_state`. INIT_STATE with a null feature model is now
     outside the contract (spec §4), so it is left. EXPLODE_PIECE out-of-range is not judged (left as dropped).
   - Stale notes (UpdateObjectState, imports, TURN signedness) corrected: TURN reads the rotation unsigned (`r16`).

6. Session 5 (merged main and spec-scripts; review round 3): req1 `equal` on all four recordings (module 30273 bytes).
   - Spec change: unit index 0 is no unit and `Game.poolCount` is not tested (unit values 9-11, attach, drop). `find_unit`
     returns 0 for index 0 and callers treat 0 as absent. This answers review item 5 (poolCount is deliberately not tested).
   - Review nits 1-3 (null-root early return in `update_state`, redundant ancestor walks, table anchor) left as they are: a built
     state always has a root, the walks only cost fuel, and the anchor keeps the table import for ABI 9.1. Item 4 (stale note) fixed.

7. Session 6 (merged main and spec-scripts; spec pinned to interfaces-v103 / reference-traces-v65, a view region above the load
   data that this module does not touch). Notes brought up to date; no source change. Gate: req1 `equal` on all four recordings (module 30273 bytes).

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

## Review round 2 (4.0)
- `par` (pose ancestors) was O(n) per call. `pose_model` now builds the parent table once per pose
  (`par_table`, one pass over the child chains, first record in piece order wins, as the scan did) in a 64-entry
  array on the stack (256 bytes); models of more than 64 pieces fall back to the scan. Result unchanged.
- `LoadScript`: the unused `r32(ty + UD_DATA)` is deleted; the spec's load sequence does not judge a read of it.
- The stale `GetCobChecksum` / `KEEP_RANDOM` passages above are marked superseded.
- The 4.0 notes live here only; the root and units notes point here.
- Verdict (review round 2 submission, req1, module 30913 bytes): `equal` on all nine recordings (console-iwin included).
- build.sh: scripts exit 0, last line `metered /tmp/tmp.DFmkfP/raw.wasm: 30089 -> 30913 bytes`; units exit 0, last line
  `metered target/wasm32-unknown-unknown/release/units.wasm: 31587 -> 31478 bytes`.
