# los_radar implementation notes

## What I built
`src/lib.rs`: a `#![no_std]` Rust module (no crates) for the `los_radar` entry. It follows spec sections 3 and 4
slot by slot: sight add/take-off/reveal/move/place (circle and true types), `Apply` with its limits, eyeballs,
`RECALCULATE`, the two radar snapshots, the sensor/jam/cloak passes, the unit index (lists, push, refresh), the radius
queries, `ClampWorldPosToTerrain`, `SoundHeardMask`, and the cell queries. No static state: the region comes from the
`g_region` data word, the unit-slot limit from `Game.poolCount` (equal to `map.unitSlots` in the recordings).
`build.sh` links at data base 425984 / table base 272 (stack 4096, `ld-wrap.sh` as in wind_meteors) and meters the
result with the kit's `tools/wasm_fuel.py`.

## Verdicts, in order
1. req1: `refused`: "has no data segment" (early kit, with `g_extTdf`; that word is gone from the manifest now and the module has a `.rodata` segment).
2. req2: `refused`: the module did not import `env.__indirect_function_table`. Fixed with a function pointer read
   and called in `Shutdown` (keeps the table import and an element segment at 272).
3. req3 to req9: no verdict. Each answer is `the gate wrote no usable result (exit 2): No such file or directory:
   .../gate/reqN/out/result.json`, returned within seconds. req7 was a stub module whose slots all return at once
   (same surface), and it failed the same way, so the fault is in the gate's replay of los_radar and not in the
   module's behaviour. req3, 4, 5, 6, 8, 9 are the same 18671-byte module.

10. req10 (after the gate was fixed): `differs` on all three recordings at call 40 (the first `Apply`, kind 137),
    field `result`, value 0 (recorded 1).
11. req11 to req16: probes (not the real module) that return values computed from `Apply`'s arguments. They show the
    gate passes `size` 4 and a zero payload (`event.unit` 0) where the recording says `a size 8`, `a event.unit Unit#1`.
    The module follows the spec (size below the payload: outcome 0), so it cannot match. Question in
    SPEC-QUESTIONS.md (Q-gate-1). The source is unchanged from req10's.

(Superseded: Q-gate-1 to 3 were answered and the module is now `equal`; see the later sections.)

## Unclear points
- The kit's interface tag is `interfaces-v214` (earlier notes saying v69, v70, v74 are obsolete).
- Where `unitSlots` comes from after `Init`: the spec says the limits use `Init`'s map, but no slot gets the map
  later, and the region size is not in a data word. I use `Game.poolCount` (WriteState does too).
- Behaviours the spec leaves outside the contract are guarded rather than reproduced: a null `def`/`player` of a unit
  in a pass is skipped; a null projectile `attacker` counts as not the viewer's; a sight mask the import gives as null
  adds and reveals nothing; a division by zero in `ClampWorldPosToTerrain` leaves `p` as found.
- Comparisons of the 32-bit distance with a squared radius are signed (spec section 5 says signed for "the others").

## Update after the Q-gate-1 fix

Verdicts in order: req10 to req16 (see Q-gate-1; `differs` at the first `Apply`, call 40), req20 (req10's module
again, with the gate passing the recorded event): `failed` on all three recordings, the gate's message being
`import SimCaptureAlloc: returned a pointer outside the module memory`; req21 (probe, `SimCaptureAlloc(8, ..)`):
`differs` at call 44 on the import's arguments, so the failure comes from the gate's answer to the recorded call
(5724 bytes). Q-gate-2 in SPEC-QUESTIONS.md asks about it. The module itself is unchanged.

## Update after the Q-gate-2 fix

Verdicts: req30 `differs` on `console-sight` at call 505 (tick 30), `Game.visibilityMask`; `console-units` and
`sensors-sonar-jam` `equal`. req31 to req46 were probes (not the module) that write diagnostics into the mask entry the
verdict names; they show the gate's frame and frame table are all zero when read (Q-gate-3).

Change from req10: the mask index reads `FrameTable.count` only when the index is 9 or more, since the reference
reads it once (call 0) and the replayer's table has no `count` at call 505 (req10 asked for frame −1). (Superseded: the clamp now always reads the count.)

## Final: req60

req60 (the module as committed, no change) is `equal` on `console-sight`, `console-units` and `sensors-sonar-jam`
(the gate now maps the load data, so Q-gate-3 is answered). The verdict lists the rule notes `queries:
services.GetGafFrame` and `unread_arguments: los_radar.GetMapCellAtPosition pos.y`.

## Review round (req70)

req70 is `equal` on all three recordings. Changes for review.md:
1. `Apply` takes `size` as `i32`; a negative size gives outcome 0.
2. `mask_index` always clamps to `FrameTable.count - 1` (spec section 4); the Q-gate-3 workaround is gone.
3. Not changed, open spec question: the unit-slot limit still uses `Game.poolCount`. `Init` gets `size` (so
   `unitSlots` = size / 5) but spec section 3 says the module keeps nothing else, and storing it would add state
   the spec does not list. The recordings cannot tell the two apart (`poolCount` = `unitSlots`). Spec question:
   should the module keep `unitSlots` from `Init`, or is `poolCount` the intended bound?
4. `Shutdown` writes 0 to `g_region` after reading it.
5. Nit, not changed: the circle-mask loop in `add_sight` and `reveal` stays duplicated; the two copies differ in
   what they do per pixel and the module is equal, so I did not risk a refactor. Extra `GetGafFrame` calls are
   allowed by spec section 2.
6. Notes brought up to date (this file).

Open question: the `unitSlots` source (item 3), not blocking.

## Review round 2 (submission req80)

1. `has_ready`, `CreateUnitIndex`, `FreeUnitIndex`: `p >= 10` is now a no-op / false. Fixed.
2. `UpdateUnitLineOfSight`: returns when the slot is not below `Game.poolCount`. Fixed.
3. `ExpireEyeballs`: returns when the count is outside 0..=20 (as ADD_EYEBALL does). Fixed.
4. New `last_slot()` gives 0 when `unitsEnd` < `units`; replaces the four wrapping uses. Fixed.
5. SHARE_MAPPING/SHARE_RADAR return 0 when the player's `info` is 0; `add_sight` returns when `explored` is 0. Fixed.
6. `ClampWorldPosToTerrain` uses `wrapping_div`. Fixed.
7. Stale notes: the `poolCount`-versus-`unitSlots` question is answered by spec §4 (Apply limits: the module reads `Game.poolCount`). No longer open; the code was already right.
8. `Init` no longer writes `g_region` (the host writes the data word); `Shutdown` no longer zeroes it. Fixed.
9. `build.sh` quotes the linker path. The `/data/tools/wasm_fuel.py` path stays: it is the kit's tool.

## Review round 3 (submissions from req90)

req90 is `equal` on all three recordings.

Fixed: (1) `RECALCULATE` step 2 skips a player whose `explored` is null. (5) `RefreshUnitIndex`, `GetVisibleEnemiesInRadius`,
`GetSeenUnitsInRadius` return at once for `p >= 10`. (6) The panic handler traps with `unreachable`. (7) `last_slot`
doc comment now says the empty-range edge still scans slot 0. (10) Notes cleaned up (round-1 item 4 `Shutdown`
zeroing is superseded by round-2 item 8: `Shutdown` leaves `g_region` alone).

Answered, not changed:
- 2 (bounds against `exploredSize` / mask length): the spec's contract gives `exploredWidth`/`Height` of the map's half
  grid and the writes follow §4 as specified; adding bounds would silently change behaviour the reference has, and
  Q8 is about which width is used, which the recordings confirm.
- 3 (slot numbers vs `unitSlots`): the spec bounds `Apply` by `Game.poolCount` (done); the `unitsEnd` slots and
  `UnitsInRange` ids are the map's own and are within the table by the contract.
- 4 (SHARE_* with null `info`): a null `info` is outside the spec's state contract; without the guard the module
  would write at the block base. The spec lists no outcome for it, so the guard stays.
- 8 (`proj_shown` null type / owner > 9): garbage-in cases outside the contract, no trap.
- 9 (`Shutdown` NOP call, empty `Init`): the function pointer is what keeps the table import and element segment
  (ABI 9.1); `Init` is empty because the host writes the `g_region` data word (ABI 8.2).
- Import order (10): ABI 9.1 requires only the set.

## Session 3 (spec: the count record; kit interfaces-v211, reference-traces-v107)
- Merged `spec-load-los_radar` (the count record of `InitFeatureAnimPool`: a 68-byte `TntInfo`, the judged word is the i32 at byte 28).
  `LoadTntMap` now passes a 17-word record on its stack holding the file's header words 0 to 16 (word 7 = the feature count).
- req91: 11 recordings `equal`, `ui-share-chat` differs (`Cell#274.feature`, value 65535, phase LoadTntMap). The earlier
  uncommitted probe edit (a static record, a copied name) was dropped.
- req92 (the header copy as the record): same verdict. No recording before this kit had the load slot with features.
- Q-place-1 was answered in session 4 (spec Q14).
- `build.sh` exit status 0; last line `metered target/wasm32-unknown-unknown/release/los_radar.wasm: 26132 -> 27266 bytes`.

## Session 4 (kit interfaces-v214, reference-traces-v109)
- Merged `spec-load-los_radar`. The spec's Q14 now says the replay applies the `FEATURES_PLACE` cell writes from the recording's `w` lines, so Q-place-1 is answered. No source change was needed.
- Verdicts: req1 `refused` (I submitted the unmetered `target/` wasm, no `__fuel_*`; my mistake). req2 (the metered `module.wasm`, 27266 bytes): `equal` on all 12 recordings, including `ui-share-chat`.
- `build.sh` exit status 0; last line `metered target/wasm32-unknown-unknown/release/los_radar.wasm: 26132 -> 27266 bytes`.

## Session 5 (kit interfaces-v214, reference-traces-v109; review round 4)
- `spec-load-los_radar` has no commits that `impl/los_radar` lacks; nothing to merge. Spec section 8 and Q14 are as session 4 used them.
- Review fixes: (2) `blank_comments` now starts the `*/` scan after the opener, so `/*/ x */` is one comment. (5) `4 * 0 + 4` is `+ 4`; the `idx >= n_actual` test is left (dead but harmless). (3), (4) notes and SPEC-QUESTIONS marked closed or corrected.
- req1: `equal` on all 12 recordings (budgets, scenarios, digest, view not judged).
- (1) Size: module is 27282 bytes against a `size_budget` of 23800 (the entry is `blocked`, so it is not judged today). `opt-level = "z"` is on already; I did not shrink further. This will fail when the entry is unblocked. Fuel use is not measured here.
- `build.sh` exit status 0; last line `metered target/wasm32-unknown-unknown/release/los_radar.wasm: 26148 -> 27282 bytes`.
- The root `/work/IMPLEMENTATION-NOTES.md` holds another module's notes (wind_meteors, from the shared tree); these los_radar notes are in `los_radar/IMPLEMENTATION-NOTES.md`.
