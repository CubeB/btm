# Spec questions for the orders module

None of these blocks the recordings route (every recording is `equal`); they are points where
the spec or kit leaves a choice that no recording settles. Each was resolved the way stated.

1. **Resolved.** `map.PickRandomReclaimableResourcesInRadius` is now an import of the entry and is called by `RepairPatrol` and `VTOL_RepairPatrol`.
2. **`ReclaimUnit` state 5, BUSY (900).** The row reads "when `radius` >= 15: DAMAGE (V, `ticks`, 5);
   BUSY (900); the nano point of U; ...". It is not clear whether BUSY belongs to the `radius` >= 15
   condition. The module publishes BUSY on every pulse of the row (as `Capture` and `Reclaim` do
   for each spray); `VTOL_ReclaimUnit` lists none. No recording reaches the row.
3. **`VTOL_Follow` circle row.** The row says "when `c` has any of 0xe0: `RandomInt(0x2000)`; the move
   goal (...)". The example in section 7 (code 0, no draw, a move goal made, `flags` 0xf9) shows the
   move goal is made whatever the code; the module draws and adjusts `ticks` only when `c` has 0xe0.
   The same reading is used for `VTOL_SeekGuard` step 3.
4. **`SelfDestruct` voice slots for `selfdestructcountdown` 6 and 7** are not given (spec gap). The
   module uses 22 - k for every k.
5. **Reads through a null target.** `AirToAir` state 1, `Ground_Unload` state 2, `AttackUType`'s unit
   scan, mode 8 of `GetOrderType` and `ReclaimUnit` state 5's second `UnitRefGet` read a record at
   block offset 0 when the pointer is 0 (the spec says so for the last three); the module reads the
   record at the block base in each case.
6. **Name pointer of the order type table** (`OrderTableEntry.name`): `MissionTypeFromName` reads it
   as a linear address (what the replayer stores for a `char *`). No recording calls the slot.
7. **Resolved.** The `name` words of the order type table are linear addresses of the names (spec section 3); `MissionTypeFromName` and every kind the module names is found through them.
8. **The `notify` word is opaque.** The spec says the run is the table entry's `notify` word, but the word's value in a replay is the replayer's own address for `orderNotify[j]`, and the kit does not say how a module reads j from it. The module chooses the run by the entry's `name` (which the spec's table pairs with j), so an entry with a name the recordings' table lacks runs as `Ready` (`orderNotify[0]`, as the two extra entries of `mission-passes-z-renumbered.txt` have). A table whose `notify` words differ from the names' pairing would differ; no recording has one.
9. **Bytes after a NUL in a QUEUE_BUILD name.** "N contains MAKENUKE/MAKEANTI anywhere": the module searches all 32 bytes, including those after the first NUL. The spec does not say whether the text ends at the NUL.
10. **Feature numbers 0xfffb to 0xfffe in `Reclaim`, `Resurrect` and `VTOL_Reclaim`.** Only 0xffff is excluded by the spec; `sim-events.md` calls 0xfffb and up markers, not features. The module excludes only 0xffff.
11. **Wake frame 0xffffffff.** "0xffffffff never wakes": the module tests `tick >= wakeFrame` with no exception; the tick 0xffffffff is unreachable in practice.
12. **Capture time with `maxHealth` 0.** Step 3 says only "the division unsigned"; the module returns 0 for a zero divisor to avoid a trap. The spec does not say what the result is.
