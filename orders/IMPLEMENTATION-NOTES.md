# orders implementation notes

## What was built

`orders/` is a `no_std` Rust cdylib for the `orders` subsystem (interface 6.2), built by `build.sh`
(`cargo rustc` for `wasm32-unknown-unknown`, then the kit's `wasm_fuel.py` for fuel rule v1):

- `src/lib.rs`: the seven exported slots (`Apply`, `RunOrders`, `RunSecondaryOrders`, `GetOrderFlags`,
  `GetOrderType`, `MissionTypeFromName`, `ExpandGroupCommand`) and the four data words.
- `src/mem.rs`: raw (unaligned) access to the shared memory and the field offsets of `layout.json`
  that the module reads (every block record is packed). Pointers in the block are offsets; the code
  keeps linear addresses and converts with `lin` / `off`.
- `src/api.rs`: the 54 imports of the manifest entry and one function per publish (`services.Emit`
  payloads) and sim event.
- `src/ord.rs`: making an order, the list operations, the end of an order, the movement goals
  (release / attach / approach / ring / marker / move), the shared helpers of the kinds (build gap,
  leash, climb preparation, pad query, units in range, enemy list, attack and repair order, free
  weapons) and the module's scratch buffers (zeroed at the end of each slot call).
- `src/slots.rs`: `Apply` (all nine kinds), `ExpandGroupCommand`, the `RunOrders` frame with its
  result table and default order, `RunSecondaryOrders`.
- `src/gettype.rs`: `GetOrderType` (modes 1 to 14, the mode-3 table) and `MissionTypeFromName`.
- `src/kinds.rs`, `kinds_a.rs`, `kinds_b.rs`, `kinds_c.rs`: the run of each of the 68 order kinds,
  one function per kind, dispatched by the order's `kind`.
- `src/rt.rs`, `src/tables.rs`: the kit runtime's arithmetic ported from `runtime/*.c` (scaled sine
  and cosine, angle of a vector with the double-double arctangent, the extended-precision hypot,
  sqrt, ftol). `tools/gen_tables.py` writes `tables.rs` from the kit's table generator. The port was
  checked against `runtime/vectors/*.bin` (angle_of_vector, hypot, sqrt, ftol, scaled_sine,
  scaled_cosine: no difference).
- No float-to-int `as` cast is used where the value can be out of range (`ftol` is the kit's);
  build flags are `target-cpu=mvp` plus sign-ext and bulk-memory, so no non-trapping conversions.
- `submit.sh N` builds, validates and submits request N and prints the verdict (the gate answers in
  about six seconds).

## Verdicts, in order

1. req1: `differs` on six of the eight recordings: `units.UnitRefSetValue PathOrderAttach#1 Order#?`.
   The replayer names a block as an `Order` by its class word, so the word has to be written right
   after `services.SimAlloc`, before the reference imports (it was written last).
2. req2: `differs` on `orders-air` (tick 4100, `VTOL_Patrol` state 2): the move goal is
   `O.pos + Step(...)`, the module added the step to `U.pos`.
3. req3: `equal` on all eight recordings (`orders-air`, `orders-air-repair`, `orders-build-patrol`,
   `orders-factory`, `orders-guard-attacked`, `orders-move-attack`, `ui-right-click`,
   `units-transport`). Budgets, scenarios, digest and view are `not_judged` (the entry is `blocked`).
4. req4 (scratch zeroed only by the outermost slot call): `equal` on all eight recordings.

5. req5 (after merging `spec-load-orders`): `equal` on all 20 recordings; budgets, scenarios, digest and view `not_judged`.

Spec change merged: publishes are now recorded as `services.Emit (<kind>,<fields>) <size>` (no code change), and SET_ANGLES `heading` is an unsigned 16-bit word (`bank`, `pitch` stay signed). Fix: `kinds_b.rs` reads the heading with `r16`.

Hand-over check: `build.sh` exit 0; last line `metered target/wasm32-unknown-unknown/release/orders.wasm: 77631 -> 74825 bytes`.

Three read-only reviews of the code against the spec (ordering, widths, payloads, every kind) found no discrepancy at the time; they missed the signed heading, which req5 (first submission after the merge) showed as `differs` until the `r16` fix. The claim does not cover that fix.

## Where the spec or kit was unclear

See `SPEC-QUESTIONS.md`. In short: the two calls the entry does not import (`economy.RequestGranted`,
the reclaim pick), the BUSY placement in `ReclaimUnit` state 5, the `VTOL_Follow` circle row (the
example settles it), the `SelfDestruct` voice slots for 6 and 7, reads through a null target, and the
pointer kind of the order table's `name`.

Other notes:
- Only recorded paths are checked by the gate; every other kind follows the spec text and was
  reviewed against it, but is untested.
- The class word of a new order is written before the first reference import (the replayer's naming
  depends on it).
- A freed order is written after its end (`state` after a result 5), as the spec's frame says; the
  replayer ignores freed blocks.

## Review response

5. req5 (after the review): `equal` on all eight recordings.

- Finding 1 (stack overflow, bug): fixed. The 512-word lists (`list`, `all`) now live in `SCRATCH`
  (`all`, `list`), zeroed with the rest; the largest stack frame in the module is 192 bytes (stack is 4096).
- Finding 2 (second-call clamp to `BIG_LEN` = 1024): kept. The block holds fewer than 1024 visible units or
  factories, so `n > 1024` is unreachable; the clamp only avoids a write outside the buffer.
- Findings 3 to 5 (fuel spent on `hyp`/`head` before the state match, duplicated helpers, bare kind
  literals, unused imports): not changed. They do not alter behaviour; budgets are `not_judged`.
  Deliberately left to avoid risk to the recorded paths.

## Second review

6. req6: `equal` on all eight recordings.

- Finding 1 (list caps): kept. The statics must fit the 32768-byte window, so the lists cannot grow to 5001 entries. The recordings never exceed them. Not settled by the spec.
- Finding 2: fixed. `def_of` takes the order's `ticks` masked to 16 bits (the spec's id rule), so no read leaves `Game.defs`.
- Finding 3: fixed. `upos_of` of a null target reads the record at the block base, as SPEC-QUESTIONS #5 says.
- Finding 4: fixed. The scratch is cleared with one `write_bytes` (memory.fill) instead of loops.
- Finding 5: unused `rt` imports removed; other dead code left.
- Finding 6 (aliasing in `scratch()`): not changed; the fields are disjoint and the build is correct.

## Third review

7. req7: `equal` on all eight recordings.

- Finding 4: fixed. `valid_order` bounds the offset by the entry's `block_size` (33554432), not 256 MiB.
- Finding 1 (list caps): kept, as in the second review; the 32768-byte window cannot hold lists of 5001 entries, and the recordings stay far below 512.
- Finding 2 (kind literals): kept. Section 4 lists the kinds by index of the table, and the run dispatch is by that index; the literals match the recordings' table. A table with other indices is not handled by name. Untested beyond the recordings.
- Finding 3 (aliasing in `scratch()`): kept; the fields are disjoint. Finding 5/6 (fuel): budgets are `not_judged`. Findings 7/8 (dead code, duplicates): left to avoid risk to the recorded paths.

## Spec change: list sizes

8. req8: `equal` on all eight recordings. The spec's new "List sizes" bullet removes the caps. The 512-word
   `all`/`list` buffers are gone; one 5001-word pool (`SCRATCH.big`) holds the units in range (filtered in place for the
   repairable and ground-ally lists) and the second-call buffers of the enemy and pad queries (never live together),
   with capacity up to the 5000-unit cap. The scratch is still zeroed at the end of the outermost slot call.
   The earlier "list caps kept" answers in the reviews are superseded.

## Fourth review

9. req9: `equal` on all eight recordings.

- Finding 1 (valid_order bound): fixed. The bound is now the entry's `block_max` (268435456), the block's real extent.
- Finding 2 (delete_all second list): fixed. The head of `Unit.list2` is unlinked directly, so progress is guaranteed.
- Finding 3 (`OrderTableEntry.name` as a Ref): kept. SPEC-QUESTIONS #6 records the evidence that the replayer stores the pointer as a linear address; no recording calls the slot, so it is untested.
- Findings 4 and 5 (dead stub code, full scratch clear, hyp/head before the match): kept. Budgets are `not_judged`; changing them risks the recorded paths.

## Fifth session (economy import, review of `ce211bf`)

- `ce211bf`: `economy.RequestGranted` is imported and called by `BuildWeapon`; judged `equal` on all sixteen recordings.
- An earlier attempt at review finding 1 (kinds by `MissionTypeFromName`) was submitted several times and every
  submission was `differs`, because the replay's order type table `name` words hold no addresses the module can read
  the names at. That was then a kit gap (SPEC-QUESTIONS #7); it is resolved since (kinds are found by name with `kid()`).
- Resubmitted `ce211bf` unchanged: `equal` (req1 of this session).
- Finding 2 (two live `&mut` borrows of `SCRATCH`): fixed. `scratch()` is gone; `scratch_ids/words/big()` return raw
  field pointers, so no reference to the whole static is formed, and the helpers that run while a list is live touch
  only other fields. req2: `equal` on all sixteen recordings.
- Findings 3 to 6: unchanged (budgets `not_judged`; the reclaim pick is now an import, see below).

## Update for the v109 kit

- Order kinds are found by name: `gettype::kid(n)` gives the index of the name of entry `n` of the recordings' table
  (`names.rs`) through `MissionTypeFromName` semantics, at each use; `gettype::canon(k)` gives the recordings' number
  of table entry `k` by its name. `new_order` callers, kind comparisons, `GetOrderType`'s answers and the queue build
  kinds use `kid`; the run of an order is chosen by `canon` of the entry at the order's kind (see SPEC-QUESTIONS 8).
- `map.PickRandomReclaimableResourcesInRadius` is imported; `reclaim_pick` (kinds_b.rs) passes a `PICK` static in the
  window and is used by `RepairPatrol` and `VTOL_RepairPatrol` (new row).
- The scratch statics are reached only through raw pointers (`scratch_*()` return `*mut`; the list helpers take
  `*mut u32`); no `&mut` to them is formed.
- Verdicts: req1: `equal` on all 20 recordings (including `mission-passes-z-renumbered`, `mission-build-unit`,
  `mission-kill-of-type`).
- Unclear: the opaque `notify` word (SPEC-QUESTIONS 8); the earlier questions 2 to 6 stand.

## Review of the v109 submission

- Fixed: `PICK` is zeroed before `reclaim_pick` returns, so the statics are byte-identical between calls (ABI 12).
- Fixed: bare kind numbers in `ExpandGroupCommand` (25/54), the three GETBUILT adds (19) and PARK (28) now use `kid()`.
- Fixed: `BuildWeapon` masks the slot once (`& 3`), so the read and the ADD_STOCKPILE publish use the same index.
- Removed dead code (`K_VTOL_LANDING`, `D_UNITNAME`, `alloc_u16_of`, `kind_of`, the `let _ =` leftovers).
- Not part of this pass: findings 4, 5, 7 to 11 and 13 (see SPEC-QUESTIONS.md for 9, 10, 11, 13).

## Review of the SET_ANGLES fix

- Finding 1 (unchecked spot index in `k_resurrect`): kept. `orders.md:1964` says the spot is used without testing it; a check would diverge from the reference on a bad index. Comment added at the read.
- Finding 2: fixed. `set_angles` takes `heading: u32`, so the unsigned rule is in the type.
- Finding 3: fixed (the sentence above is corrected).
- Findings 4 and 5: fixed (`ri8` removed, extra parentheses removed).
- Finding 6 (kit: `orders` entry is `blocked` yet has budgets): not a module matter; added to /work/SPEC-QUESTIONS.md. README says such budgets are provisional, ABI 4.2/`orders.md:52` say there are none.
- Verdict: req10 `equal` on all 20 recordings (budgets, scenarios, digest, view `not_judged`).
- Hand-over check: `build.sh` exit 0; last line `metered target/wasm32-unknown-unknown/release/orders.wasm: 77631 -> 74825 bytes`.

## Review of the SET_ANGLES fix (second round) and merge of `spec-load-orders`

Merged `spec-load-orders` (f31a7e9: spec clarifications for `buildRange`, `BuildWeapon`, `VTOL_MobileBuild`).

- Finding 1 (line-number cites): fixed; the comment cites "Value widths" and "`Resurrect`, state 5" and is wrapped.
- Finding 2 (SPEC-QUESTIONS format): fixed; the entry is now `O-Q1` with an **Evidence.** paragraph.
- Finding 3 (`scripts` major 3 vs 4): spec/kit mismatch, added as `O-Q2`; no code change.
- Finding 4 (`BuildWeapon` slot 3): kept. The merged spec says any slot other than 0 to 2 "is not specified"; the single `& 3` keeps read and publish on one index.
- Finding 5 (`VTOL_MobileBuild` T = 0 in states 3/4): kept. The merged spec says that case is not specified (state 2 ends the order with 8 when T is 0).
- Finding 6 (def read in every state): fixed. The def and footprint are read only in states 1 and 2, as the merged spec says.
- `buildRange` signedness: the merged spec now says a signed 32-bit comparison with the unsigned 16-bit value; `out_of_build_range` already does that.
- Verdict: req11 `equal` on all 20 recordings (budgets, scenarios, digest, view `not_judged`).
- Hand-over check: `build.sh` exit 0; last line `metered target/wasm32-unknown-unknown/release/orders.wasm: 77789 -> 74995 bytes`.

## Fifth review

Merged `spec-load-orders` (180242e: `scripts` major 4 in both places; `maxHealth` 0 in the capture time not specified).

- Finding 1 (`VTOL_MobileBuild` T = 0 in states 3/4): fixed. `air_build_pass` ends the order with 8 when T is 0, as state 2 does. The spec leaves the case open, so no recording can differ.
- Finding 2 (`Resurrect` state 5 unchecked index): kept. The spec says the index is used untested; only corrupt map data reaches it.
- Finding 3 (`BuildWeapon` slot 3, `capture_time` zero guard): kept. Slot 3 and `maxHealth` 0 are both "not specified" in the merged spec; the guard only avoids a trap.
- Finding 4 (O-Q1 in the root file): the root `/work/SPEC-QUESTIONS.md` is where spec questions go for the host to answer; kept there.
- Finding 5 (byte count): O-Q1 now says 75026 (final build). The `77631 -> 74825` line under req5 is superseded by `77789 -> 74995`. Line cites in O-Q1 are by file and kept as evidence of the kit at the time.
- Finding 6 (`g_extTdf`, `scripts` major): `g_extTdf` stays exported, as the manifest lists it. O-Q2 is settled by the spec change and removed from `/work/SPEC-QUESTIONS.md`.

- Verdict: req1 (this round) `equal` on all recordings (budgets, scenarios, digest, view `not_judged`).
- Hand-over check: `build.sh` exit 0; last line `metered target/wasm32-unknown-unknown/release/orders.wasm: 77787 -> 75026 bytes`.

## Load slot `RegisterAllOrderTypes`

- `slots::register_all_order_types` (exported in `lib.rs`) makes the imports of the spec in order: `SimAlloc` 25, 575,
  `SimFree` of the first, `SimAlloc` 1125, `SimFree` of the second, `SimAlloc` 1700, `SimFree` of the third. The 1700-byte
  storage is the table: for each of the 68 entries `value` and `name` are zero-terminated copies made with
  `services.LoadAlloc` (entry 0's name is one zero byte), `notify` is j + 1, `draw` stays 0, then `drawMask`, `markerAnim`, `flags`.
  The vector's `first`, `last`, `end` words (SimGlobals 656, 660, 664) are the block offset of the storage, +1700, +1700.
- `src/otable.rs` is generated from the spec's table by `tools/gen_otable.py <spec> src/otable.rs`.
- The slot reads no field and never frees the table; fuel is not judged (blocked entry).
- Verdict: req2 (the first verified one; no earlier verdict file exists): `equal` on all 20 recordings, including the load recording `orders-reclaim-feature` (call 0).
- Checked: the module imports all 55 functions of the entry (including `services.LoadAlloc`) and exports all its slots and data words.
- Unclear: nothing new. The export order in the built file differs from the manifest list (the linker orders them); the gate accepts it.

## Review answers

- Export order (risk): the spec's manifest `exports` list gives the slot order for the manifest; the ABI names no order for
  the wasm file's export section, which the toolchain's linker fixes. Exports match the entry as a set and the gate loads by name. Not changed.
- `draw` write removed; `TABLE.len()` and `S_ORDER_TABLE_END` used.
- Duplicate name storage (`NAMES` and `TABLE`): kept; the cost is rodata only, within the size budget. Size is 78261 bytes (`build.sh`: 80981 -> 78261; before: 75026). The earlier "78276" was a miscount.
- `LoadAlloc` once per text (136 calls) is kept for simplicity; load fuel is not judged.

## Review round 2

- Storage size of the table is now `TABLE.len() * ENTRY_SIZE` for both the allocation and the vector words.
- `g_extTdf` carries a comment (exported for the manifest, unused).
- The verdict line "req2 (the first verified one)" meant: the inbox held no earlier verdict file when the load slot was first verified, so the number is only that session's request id. The re-submission after these fixes is below.
- Re-submission (req1 of this session, after the fixes): `equal` on all 20 recordings, including `orders-reclaim-feature`; size 78261 bytes.
