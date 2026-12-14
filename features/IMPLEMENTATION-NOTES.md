# features implementation notes

## What was built
`features/` is a `no_std` Rust cdylib (`src/lib.rs`), built by `build.sh` (the wind_meteors build: `ld-wrap.sh` filters
the linker arguments, data base 262144, table base 112, stack 4096; the fuel pass is the kit's `tools/wasm_fuel.py`).
It exports the twenty slots of the manifest entry (eleven tick slots, nine load slots) and the four data words, and imports the entry's list exactly
(checked with `wasm-tools print`). The module is 32,457 bytes (the tick slots alone were about 12 KB; the size budget is not judged for a blocked entry, spec section 2).

The code follows the spec's definitions one for one: D4 to D19 are `move_spot`, `take_spot`, `remove`, `place`, `light`,
`fell`, `replace`, `burn_out`, `spread`, `hit`, `reclaim`, `animate` and `scan`; `smoke` is D16's smoke. Block
fields are read and written at the offsets of `layout.json`, with unaligned accesses. A pointer in the block
(`Game.cells`, `Game.features`, `Pool.entries`, a unit offset) is a block offset and gets `g_blockBase` added; the
`Feature.seq*` and `Spot.anim.src` fields are linear addresses passed on as they are. `FeatureTypeCount` reads a
static function table, which keeps the table import ABI 9.1 requires.

## Verdicts, in order
1. (first session, kit interfaces-v77) req1 to req8: differs. `mission-build-unit` and `orders-air-fights` at
   `scripts.ObjectStateSize`, `edges-targeting-lead` at `services.GameRand`; req3 to req8 were probes, not committed.
2. (second session, kit interfaces-v81, spec-features merged) req1: `equal` on all six recordings, with the same
   source as the first session's req1. The differences were in the kit, fixed in v81.

## Where the spec or kit was unclear
- `Feature.object` and `GetGafSequenceFrame` of the `anim` cursor differed at kit v77 and are fine at v81.
- D8's table: "FREE_STATE ... then PASS_MAPS" with a "when" that I read as applying to FREE_STATE only; the
  recordings that pass (console-features' REMOVE_ALL, 550 placements) agree.
- Apply's limits for PLACE on `feature`: I test the integer as given (below `featureCount`, or 0xffff, or 0xfffc), and
  place its low 16 bits. No recording has an event outside the limits.
- What the spec does not show and the recordings do not hold (a plain REMOVE, a model RECLAIM, game type 3, a full
  pool, the scan's seeding) is written from the spec alone and has not been run against a recording.

## Review (third session)
Verdict of the review's resubmission (req1, same kit): `equal` on all six recordings.
- Finding 1 (type index unchecked against `featureCount`): answered, not changed. The spec's D8, D9, D10 and D14 read
  the type of a cell's `Cell.feature` below 0xfffb as an index with no check, and the engine never builds a cell
  that holds a number at or above `featureCount`; a check would be an invented behaviour.
- Finding 2: `smoke` reads width, height and offsets as 0 when `GetGafSequenceFrame` gives 0 (the draws and the event
  are unchanged).
- Finding 3: `uiOptionFlags` is read as u16.
- Finding 4: `FeatureTypeCount` no longer recurses; it only reads the table slot to keep the table import alive.
- Finding 5: `AnimateFeatureType` ignores a type outside 0..featureCount; `UpdateFeatureSpot` gives -1 outside 0..2047.
- Finding 6: `build.sh` passes `--locked` and quotes the linker path (the fuel pass path is the kit's).

## Second review (fourth session)
Verdict of the resubmission (req1, kit interfaces-v81): `equal` on all six recordings.
- Findings 1 and 2 (index guards on `UpdateFeatureSpot` and `AnimateFeatureType`): kept, answered. The spec gives no
  bound; the guards only stop an out-of-pool or out-of-table index from reading outside the block. The engine never
  passes such an index (it walks the used list and 0..featureCount), so no recorded or specified behaviour changes.
  This is an unspecified edge, not a spec line; the earlier "Finding 1" refusal concerned cell contents, not call arguments.
- Finding 3: fixed. `GetCellFeature(0)`, `FindFeatureAtPos(0, ..)` give 0xffff; `GetFootprintCentre` with a null
  argument writes nothing.
- Finding 4: fixed for the scan (`Game.width` 0 reads x as 0, like the existing `height` guard). Other divisions are
  behind `Apply`'s limits, which reject width 0.
- Finding 5: the `KEEP` read stays: it is what keeps the table import (ABI 9.1); the branch is cheap and fuel is not yet judged.
- Finding 6: fixed, REMOVE_ALL has an explicit `36` arm, and `_` gives 0.
- Finding 7: `build.sh` now writes its temporary module under `target/`.

## Fifth session (kit interfaces-v123, spec with D20)
Changes: D8's PASS_MAPS is now emitted after every write of the removal (FREE_STATE still before any write); D9's
INIT_STATE is emitted after the spot's writes and before the cell writes, and the plume and PASS_MAPS come last, after
the owner and footprint cell writes (D20). The PLACE sink's `vel` words were already written after the placement.
D17's timer drop already precedes the AREA_DAMAGE, which ends the update (the result `prev` is read first).
Verdict: req1 `equal` on all six recordings; module 12258 bytes (size budget 15800).
Unclear / not checked: the fuel budget (253430) is not judged by the gate and I have not measured it; the order of
writes among imports is not visible in the recordings, so D20 is followed from the spec text alone.

## Sixth session (review of the fifth)
Changes: a removal's PASS_MAPS x and z are kept to signed 16 bits like a placement's (finding 3); `hit` clamps the
`playerIndex` to 9 before indexing `Game.players` (finding 5). Finding 4 (unreachable arm) is harmless, left.
Verdict: req1 `equal` on all six recordings; module 12268 bytes (budget 15800).
- Finding 1 (fuel): not measured here; there is no local runner, and the gate does not judge fuel for a blocked entry.
  The recorded phase driver is the realistic load; a pool of 2048 spots burning out in one tick is outside the recordings.
- Finding 2 (re-entrant `Apply` during the AREA_DAMAGE publish): spec D16/D17 says the walk continues from the `prev`
  read before the publish; followed literally, unchanged.
- D20's write order is judged by the game only (spec "Kit gaps"); it is followed from the spec text.

## Seventh session (review of the sixth, spec with the budgets)
- Finding 2: the `.min(9)` on `Game.playerIndex` is dropped (D14 gives no clamp).
- Finding 1 (fuel): the rule meters 1 per call and per loop iteration. The worst call is REMOVE_ALL: about 3 units per
  cell of the 224x102 map plus each removal's calls, well under 253430; no local runner measured it.
- Findings 3, 4: dead branches and the unguarded driver left; they cost a few units and change no specified behaviour.
- Finding 5: SPEC-QUESTIONS.md rewritten.
Verdicts this session: req1 (unchanged code) `equal` on six recordings; req2 (after the edits) `equal`, 12260 bytes.

## Eighth session (second review, spec with D20 and budgets)
Rechecked every D-definition against D20's table (FREE_STATE before any write; INIT_STATE after the spot's writes and
before the cell writes; PASS_MAPS last; AREA_DAMAGE after the timer drop and ends the update; the sink's `vel` after
PASS_MAPS): the code already does so. No code change. Verdict: req1 `equal` on six recordings, 12260 bytes.
- Correction to the seventh session: REMOVE_ALL costs about 1 fuel per cell (the review measured 24,502 on the recorded
  map), not 3. The review's finding 1 (about 1,580 simultaneous spreads would exceed 253430 in one tick, ~160 per
  spread) is accepted as a limit: no recording or realistic fire reaches it; not optimised.
- Review nits 2 and 3: answered as before (spec gives no clamp; dead branches are harmless).

## Ninth session (load slots, kit interfaces-v213, branch impl/features-load)
Built: `src/load.rs` holds the nine load slots (`LoadFeatureFileList`, `NopAfterFeatureEnum`, `FreeFeatureFileList`,
`InitFeatureAnimPool`, `LoadFeatureType`, `FindOrLoadFeatureType`, `ResolveFeatureLinks`, `PlaceMissionFeatures`,
`StampFeatureMetal`) with the manifest's new imports (`files.*`, `weapons.FindWeaponByName`, `mission.CountMissionFeatures`,
`mission.GetMissionFeature`, `services.SimRealloc`, `LoadAlloc`, `FatalError`). Checked with `wasm-tools print`: the exports and
imports are the entry's, plus `__fuel_set` and `__fuel_get`. Module 27,802 bytes (the entry's 15,800 is provisional and not judged).
- The TDF reader scans the file text in place (comments read as blanks by one function); an index of the records (hash, file,
  body, name position) is built by `LoadFeatureFileList`, so a lookup does not rescan the files. A field lookup takes the last
  field of the name in the section. The file list, the index and every scratch buffer are `LoadAlloc` memory; the only statics
  are five words cleared by `FreeFeatureFileList`.
- The walk of `features` is as the spec's E11: the disk (state -1), then each archive position where T(p) > T(p+1).
- GAF and model copies are built in place in a `LoadAlloc` buffer, as section 4 says. The double reading is a plain decimal
  scanner (exact for the short values the feature files hold); `burnTime` is guarded as the spec says.
- `build.sh`: exit status 0, last line `metered target/raw.wasm: 26757 -> 27802 bytes`.
- `tools/loadtest.js`: a node host with made-up files (a two-archive directory, TDF text with comments and repeated keys, two GAFs,
  a two-node model). It runs the slots, and the results agree with the spec's rules by hand (types, shared GAF, cursors, links
  with nested loads, mission placing, metal stamp, model face order and mirror). It cannot say whether the real files differ in form.

Verdicts, in order (this session): req1 (first build) `differs`: the five tick recordings `equal`; `mission-build-unit` at call 3
(`LoadFeatureType`), field `Feature#0.anims`, value `Gaf#?`; calls 0 to 2 (`LoadFeatureFileList`, `NopAfterFeatureEnum`,
`InitFeatureAnimPool`) pass. req2 (probe: the GAF address and size written into `Feature#0.description`; the value
`"101b85b00000322c"` shows the address is in the load region and the size is the file's 12844). req3 (copy in a second
`LoadAlloc` buffer) and req4 (address 8 bytes inside the allocation): the same verdict as req1. req5 (final): the same as req1.
The call's first difference is the only one reported, so nothing after `Feature#0.anims` (calls 3 to 480) is visible. Written to
SPEC-QUESTIONS.md as F-Q1: blocked on whether the judge binds a `LoadAlloc` address to a `Gaf`-target `ptr`.

Unclear in the spec: nothing blocking (F-Q1 and F-Q2 are answered). Not judged and written from the text alone: a missing record or model (`FatalError`),
a GAF that cannot be read, `burnweapon` text, a mission feature with no name or of a model type, the exact `strtod` rounding of
`sparktime` for long digit strings.

## Tenth session (kit interfaces-v215, spec merged)
Merged `spec-load-features` (only the F-Q1 answer: `Feature.anims` is a `LoadAlloc` address, 0 for a type the recording leaves null). The module already
does so; no code change. `build.sh`: exit 0, last line `metered target/raw.wasm: 26757 -> 27802 bytes`.
Verdicts: req1, req2, req3 (same 27,802-byte module): no verdict on the module, each answered `host-runtime` ("wine or the wasmtime runtime did not start",
a fault of the host). Whether `mission-build-unit` is now `equal` is therefore unknown; it needs a submission that reaches the replayer.

## Eleventh session
Rebuilt: `build.sh` exit 0, last line `metered target/raw.wasm: 26757 -> 27802 bytes` (module unchanged). Submitted three times (req1-req3, same module):
each answered `host-runtime` ("wine or the wasmtime runtime did not start"), so the host's replayer is still not starting. Whether
`mission-build-unit` is `equal` is still unknown; no hand-over bundle made, as the last verdict is not `equal`.

## Twelfth session
Rebuilt (`build.sh` exit 0, last line `metered target/raw.wasm: 29274 -> 30899 bytes`). Verdicts, in order:
- req1 (module of the last sessions, 27 802 bytes): five tick recordings `equal`; `mission-build-unit` `failed`, `module-trap` class `out_of_fuel`. The index of the 539 feature files
  (2.4 MB) burned more than the 7 797 520 of the manifest. Fix: the section scan skips with an eight-byte-at-a-time search (`find2`, `skip_to`, `walk_end`), the count pass counts `[` only, and the hot helpers are `inline(always)`.
  On a made-up 1.5 MB directory the list went from 7.45 M to 1.67 M fuel.
- req2, req3 (30 899 bytes): `mission-build-unit` `failed`, `unknown` (the same twice).
- req4: refused (the probe dropped the dead imports); req5 (probe: no index) and req6 (probe: no record found): `failed`, class `fatal`, as made, so the list and the index run.
- req7 (probe: `Feature.object` 0): `differs` at call 153 (`Feature#18.object`, `null`): calls 0 to 152 are equal.
- req8, req9 (probes: the file's buffer, an empty `LoadAlloc(64)`): `unknown`; req10 (0x10100004, in no allocation): `differs`, `Object3do#?`.
Conclusion: the replayer ends with no verdict when `Feature.object` holds an address inside a module's `LoadAlloc` allocation; written to SPEC-QUESTIONS.md as F-Q2.
The committed module is the req3 module (probes removed). No bundle of an `equal` verdict exists: handed over blocked on F-Q2.

## Thirteenth session (kit interfaces-v218)
Merged `spec-load-features` (F-Q2 answered: `Feature.object` is bound like `Feature.anims`). No code change. `build.sh`: exit 0, last line `metered target/raw.wasm: 29274 -> 30899 bytes`.
Verdict: req1 (30 899 bytes) `equal` on all six recordings, `mission-build-unit` included. F-Q1 and F-Q2 are both answered; no open question.

## Fourteenth session: the code review
Request names (req1, ...) restart every session; the verdicts above are read per session. This session's only submission, req1
(32,457 bytes), is `equal` on all six recordings. `build.sh`: exit status 0, last line `metered target/raw.wasm: 30714 -> 32457 bytes`.
Findings of the review and what was done:
1. `load_gaf` now checks every offset and count against the file size (`inb`, `fix`) and gives 0 (no animation, Q19) when the file does not hold together.
2. `load_model` checks the node, face, vertex and index ranges against the file, treats each node once (the node stack is sized from the file,
   the 1000 cap is gone) and ends with `FatalError("malformed model ...")` on a bad file or a cycle. The spec leaves a malformed model open; the fatal
   line is the same one a missing model gets.
3. Field lookups: one pass over the record (`scan_fields`) fills a table of the 36 keys the loader reads, instead of one walk per lookup. The file
   list's own cost (`count_t` per archive position) is dictated by the host listing and is unchanged; I have no local count of the whole load's fuel
   against the budget beyond the review's synthetic 74%, which this lowers.
4. The file array doubles when full (no 4096 cap).
5. Dead code removed: the `Option` key of the walk, `blen`, the `Place`
   wrapper. The table-keeping read of `KEEP` moved from the per-tick `FeatureTypeCount` to `FreeFeatureFileList`.
6. `walk_dir` skips an entry whose path would pass 253 bytes (ABI 17: 255 with the `\*`).
7. Notes brought up to date (slot count, size, open questions); the F-Q2 heading is marked answered in `SPEC-QUESTIONS.md`.

## Fifteenth session: the second code review
Findings and what was done:
1. (`fix` on a shared GAF record) Kept, by the spec: no GAF of the game shares a record or list (features.md ~893), and an unreadable GAF gives anims 0 (Q19). Making `fix` idempotent would cost fuel for a case outside the contract.
2. `FreeFeatureFileList` no longer branches on `KEEP`: the volatile read is discarded, so the table import stays and the five statics are always reset.
3. `walk_dir`: files now pass up to 255 bytes of path; only a directory needs 253 (the `\*` of `FindFirst`).
4. `add_file` still doubles the array (the spec has no limit; a full region is the host's fatal error). Kept; a fixed step would walk the list more often for no spec gain.
5. (superseded in the sixteenth session) `load_gaf` asked for 40 bytes per sequence record.
6. `NK = KEYS.len() + KEYS2.len()`, `MAXKEY` names the longest key, `key_slot` returns `Option`, so an unknown key gives `None` and cannot index out of range.
7. Malformed or shared 3DO nodes end in `FatalError`: allowed by Q19; kept.
8. `Apply`: `36 =>` restored; the final arm is `unreachable!()` (the first `match` already gives 0 for kinds outside 32..=36, spec ~614).
9. The blank line is gone. `Place` stays the one function, exported and called by `Apply` (kind 32); no wrapper, no behaviour change.
Not measured by anyone: the fuel of a whole load against the budget (the spec has the game judge it).
`build.sh`: exit status 0, last line `metered target/raw.wasm: 30718 -> 32461 bytes`.
Verdict: req1 (32,461 bytes) `equal` on all six recordings.

## Sixteenth session: the third code review
1. (risk) `load_gaf` asks for 46 bytes per sequence record again, so the duration word at byte 44 is always inside the file (spec ~869, ~885); supersedes fifteenth-session item 5.
2. (nit) The final arm of `Apply`'s second `match` is `unreachable!()`; the notes' citation of spec ~614 now points at the first `match`.
3. (nit) Fourteenth-session item 5 corrected.
`build.sh`: exit status 0, last line `metered target/raw.wasm: 30718 -> 32461 bytes`.
Verdict: req1 (32,461 bytes) `equal` on all six recordings.
