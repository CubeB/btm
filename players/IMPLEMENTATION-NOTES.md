# players implementation notes

## What was built
`players/` is a `no_std` Rust cdylib (`src/lib.rs`), built by `build.sh`:
- `ld-wrap.sh` (the same linker wrapper as wind_meteors') drops rustc's `--stack-first`, `--allow-undefined`, `__heap_base` and `__data_end`.
- Link options: data base 524288, table base 368, stack 4096. The stack falls after the data, inside the window (`__stack_pointer` starts at 528512).
- Fuel: `/data/tools/wasm_fuel.py` runs on the linked module (rule v1); `--check` passes.
- All twelve exports and the five data words follow the manifest entry; imports are exactly the entry's list.
- All block access is unaligned raw loads and stores at the offsets of `layout.json`. The module has no statics beyond the five data words and a two-entry function-pointer table (`UpdatePlayers`, `load_alloc`) that keeps the table import and the `services.LoadAlloc` import (two statics read volatile in `Shutdown`).
- Buffers (path event 28 bytes, 64 waypoints, 256 unit ids, mission params) are on the stack, about 1 KiB at the deepest.
- The module is 16290 bytes (see the last review section). The entry is `blocked`, so there is no size or fuel budget to meet.

## Verdicts, in order
1. req1 (first session): `equal` on all 11 recordings (`budgets: not_judged`, scenarios not judged: the entry is blocked).
2. req1 (after the review fixes, 15245 bytes; the mailbox restarted at req1): `equal` on all 11 recordings.
3. req1 (after the second review, 15283 bytes; the mailbox restarted again): `equal` on all 11 recordings.
4. req1 (third review fixes, 15284 bytes): `failed` — `mission-kill-of-type` gave `host-runtime`, the other ten `equal`; the module was unchanged between this and the next.
5. req2 (same module): `equal` on all 11 recordings.

## Unclear or open points in the spec and kit
- A radius condition (`VictoryMoveUnitToRadius`) already satisfied: the spec states the clamp and the `UnitsInRange` walk without a `satisfied == 0` guard (unlike the passes and build classes), so the module repeats them on every check. No recording shows it.
- A scan of a slice whose `unitsBegin` is null is not defined; the module visits nothing.
- The condition count is capped at 16 where the lists are walked (the spec says "at most 16").
- `PLAYERS_KILL_UNITS` is specified to test only alive and dying flags, not `unitDefIndex`; implemented as written.
- Everything the spec lists under "Not covered by any recording" (respawn, watch mode, rank pass, cheats, SEND_UNIT, unannounced transfer, etc.) is implemented from the text alone and unverified by the gate.
- `docs/module-abi.md` §3.1 asks for `--no-stack-first`; the local wasm-ld (20.1.8) doesn't list it, so the wrapper only adds it when the help does. The resulting layout (stack after data) was checked by hand.

## Answers to /srv/inbox/review.md
1. Null `info`: reads give 0 and writes are skipped (`info8`, and guards in SET_TYPE, watch mode and the respawn's host figures). A second review found `commander_name` and the unit-type name unguarded: both now return 0 (null player, info or def, or a side of 5 or more), and a name match against 0 is false. The spec defines no null case; this keeps the module off address 0.
2. A null `services.SimAlloc` result: the check returns 0 and stores nothing.
3. `Apply`'s size is read as `i32`; a negative size is refused like a size below 8.
4. The slice walks stop when `u + 280` would wrap.
5. `event_size` has arms for 208, 209 (12) and 210 (48); `player_addr` is removed.
6. The stack pointer starts at 528512 (the stack is 524416..528512). The wrapper adds `--no-stack-first` when the linker lists it; not run against 22.1.8 here.

## Second review (findings 1-6)
1-3: fixed as above; notes corrected. 4: `tg` read once. 5: left as is (the defeat and victory rules differ per class; the repetition is small). 6: `build.sh` quotes the linker path; `--no-stack-first` is added when the local wasm-ld lists it (20.1.8 doesn't; 22.1.8 does).

## Third review
1. Fixed: null `player` of a unit in `kill_units` (selfDestruct 1) and `give_unit` (the owner doesn't play); null entries of a condition list are skipped (a victory check counts one as not met); a negative or large count is clamped to 0..16.
2. Answered, not changed: the respawn follows section 4 for any type index and side byte, as the spec says ("for any *t*, 0 included"); the spec defines no guard, and a guard would change the imports the recordings expect. A side of 5 or more in the respawn reads past `sideDefs`; the engine keeps sides below 5.
3. Fixed in these notes (the stack pointer starts at 528512).
4. Left: `ld-wrap.sh` adds `--no-stack-first` whenever the linker lists it (22.1.8 does); the local 20.1.8 doesn't and already puts the stack after the data. `/data/tools/wasm_fuel.py` is the kit's path.
5. Shutdown's table read is kept for the table import (ABI 9.1); the source comment says it isn't spec behaviour.

## The load slot (`InitPlayers`)
Added `InitPlayers` (spec section 4) and the imports `ai.CreateSquads`, `ai.CreateSquadManager`, `ai.CreatePlayerAI`, `ai.LoadProfiles`, `los_radar.CreateUnitIndex`, `units.CreateFactoryIndex` and `services.LoadAlloc`. `LoadAlloc` is never called; a volatile read of a one-entry function-pointer table in `Shutdown` keeps the import (as for the table import). Module: 16160 bytes.
Verdicts, in order: req1 (mailbox restarted): `equal` on all 12 recordings, `skirmish2` included.
`build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/players.wasm: 15899 -> 16160 bytes`.
Unclear: none new. The recordings do not judge the clocks, `displayTimer`, `unused_100/102`, the clearing of flags bit 0, nor a `type` 3, an inactive set-up slot or a zero-size `explored`; those follow the spec's text.

## Review of the load slot
1. Fixed: `PLAYERS_SET_WATCHING` (206) is now in `Apply` (size 16; refused above 9 or for an inactive player; bit 7 of `info.flags_9b` set or cleared; then `network.BroadcastPlayerInfo`; outcome 1). The earlier claim that every unjudged kind was implemented was wrong for this one.
2. Notes corrected. Left to the text alone, unjudged: a negative size *n* (SimAlloc refuses it), a non-null `econ` (kept) and K9 (a non-null `explored` is overwritten; the old array is dropped, there is no free import).
3. The `econ` and `displayTimer` offsets are named (`P_ECON`, `P_DISPLAY`); the other offsets in `InitPlayers` are checked against `layout.json` and left bare.
Verdicts, in order: req1 (mailbox restarted again, with the SET_WATCHING fix, 16299 bytes): `equal` on all 12 recordings, `skirmish2` included.
`build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/players.wasm: 16048 -> 16299 bytes`.
The kit has no check-module tool in /data/tools; the gate's own check passed.

## Review round 2 and spec merge
Merged `spec-load-players` (adds K10: no commander name for a side of 5 or more, left open). Review finding 1 fixed: the respawn with a side of 5 or more skips `FindUnitTypeId` and uses type 0 (open case, K10). Finding 2: notes corrected (stack pointer 528512; two-entry table). Finding 3: left, the slice walk follows the spec's definition and unmetered work is the fuel pass's job.
`build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/players.wasm: 16062 -> 16313 bytes`.
Verdicts, in order: req1 (mailbox restarted, 16313 bytes): `equal` on all 12 recordings, `skirmish2` included.

## Review round 3
1. Chose "refuse": the respawn of a player whose `side` is 5 or more does nothing (no unit, no import call, no event), as `commander_name` returns no name for it. K10 leaves the case open; creating unit type 0 had no support in the text.
2. Fixed: `PLAYERS_SET_WATCHING` for an active player with a null `info` returns 0 and does not broadcast.
3. Fixed: the numbers above (16290 bytes, stack pointer 528512, two statics).
4. Fixed: the waypoint buffer of a pass is uninitialised, as "not cleared" says.
5. Answered: the Shutdown anchors stay; ABI 9.1 makes the import and table lists exact, and the volatile static is retained by the linker (the module passes the gate's check).
`build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/players.wasm: 16039 -> 16290 bytes`.
Verdicts, in order: req1 (mailbox restarted, 16290 bytes): `equal` on all 12 recordings, `skirmish2` included.
