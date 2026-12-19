# Measurements behind the ESP32 plan

Taken 2026-12-19 on a Windows x86-64 desktop, branch `pi-perf` at `1a3a663`, with the stock game directory (855 MB
of archives in 30 files). The figures are in `docs/esp32-plan.md`, section 3; this file says how to get them again.

## Method

`memscan.patch` (beside this file) is applied to a scratch copy of the tree, never committed. It adds:

- `CORE_MEMSCAN=1`: at the end of a test-mode run, for each region of the modules' memory, the number of 4 KiB pages
  holding a non-zero byte, the non-zero bytes and the highest non-zero address; the high-water mark of each module's
  32 KiB window; the block's top, live allocations and largest allocations; the load region's allocations and the
  block's live allocations by the module slot that was running when they were made;
- counters in `files/src/vfs/hpi.rs`: bytes read from archive files and bytes of decoded file data asked for.

"Touched" means non-zero at the end of the run. A page written and zeroed again is not counted; a freed block that
still holds old data is.

Build and run, from the root of the scratch copy, with the modules already in `core/modules/`:

    cargo build --release --features jit --manifest-path core/Cargo.toml
    CORE_MEMSCAN=1 CORE_TIMES=1 core play --game DIR docs/esp32/battle80.txt --out OUT
    CORE_MEMSCAN=1 CORE_TIMES=1 CORE_NOPRES=1 core play --game DIR bench/duel.txt --out OUT
    CORE_PROFILE=1 CORE_NOPRES=1 core play --game DIR docs/esp32/battle80.txt --out OUT

On Windows the scratch copy's path must be short, or the build fails at the link of a proc-macro (path over 260
characters); `--target-dir` with a short path is enough.

`battle80.txt` puts 40 ARMSTUMP and 40 CORRAID on Painted Desert at tick 5 and sends them at each other at tick 40,
for 3000 ticks. It is like, but not the same file as, the 80-tank battle of the pi-perf profiling.

## Raw results

80 tanks, with the presentation module, 3000 ticks (memory of 689,569,792 bytes):

| Region | Size KiB | Non-zero pages | KiB | Non-zero bytes | High water KiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| module windows | 512 | 43 | 172 | 30,041 | 505 |
| scratch | 320 | 9 | 36 | 4,659 | 87 |
| block | 262,144 | 8,021 | 32,084 | 7,135,567 | 36,934 |
| load | 65,536 | 5,484 | 21,936 | 16,815,657 | 22,021 |
| view | 17,024 | 47 | 188 | 15,765 | 16,986 |
| presentation | 65,536 | 2,033 | 8,132 | 5,977,531 | 49,692 |
| second load region | 262,144 | 0 | 0 | 0 | 0 |

- Window high water, bytes, in the manifest's order (wind_meteors to presentation):
  5443 4121 5024 19517 4189 21568 28699 4304 30655 17872 3916 4122 4698 5694 19 25901.
- Block: top at 36,934 KiB; 1443 live allocations of 12,932 KiB. Largest, bytes: 4,388,176; 3,247,888; 2,097,152;
  700,280; 168,784; 168,776; 163,216; 120,048; 111,360; 100,000; 98,304; then sixteen of 85,544.
- Archives: 43,264,156 bytes read in 8670 reads; 82,182,300 bytes decoded in 3816 file reads. Without the
  presentation module: 39,684,948 in 6223; 75,878,794 in 2623.
- Times: session 11.8 s, 9.8 s without the state hash (3.27 ms a tick). Without the presentation module: tick logic
  5.72 s (1.905 ms a tick).

The duel, 9000 ticks, with the presentation module: block 30,964 KiB touched, top 36,693 KiB, 1034 live allocations
of 12,813 KiB; load the same; presentation 8,996 KiB; session less the state hash 9.5 s (1.056 ms a tick).
The duel, 1800 ticks, simulation alone: tick logic 185.9 ms (0.103 ms a tick); session less the state hash 1.77 s,
so about 1.6 s of loading.

Load region by caller, KiB: `los_radar.LoadTntMap` 8601; `features.ResolveFeatureLinks` 3438; `units.LoadUnitTypes`
2194; `features.FindOrLoadFeatureType` 2085; engine 1488; `scripts.LoadScript` 1295; `weapons.LoadWeaponTypes` 1008;
`features.LoadFeatureType` 779; `features.LoadFeatureFileList` 733; `weapons.InitExplosions` 384.

Live block by caller, KiB: engine 5516 (24 allocations); `los_radar.LoadTntMap` 4679 (304); `map.BuildAllPassMaps`
1253 (15); `units.AllocateUnitMemory` 713 (3); `players.InitPlayers` 164; `features.ResolveFeatureLinks` 108;
`weapons.InitExplosions` 97; `features.InitFeatureAnimPool` 96; `scripts.CreatePlayerObjectState` 81;
`scripts.NewUnitScript` 62; the rest under 40 each.

Profile of the 80-tank battle without the presentation module (self time, 6.99 s in all): `scripts.GetSweetSpot`
2402 ms in 54,049 calls; `units.UpdateAllUnits` 1008 ms; `services.Emit` 551 ms in 573,010 calls;
`weapons.UpdateUnitWeapons` 375 ms; `pathfinding.Step` 347 ms; `movement.UpdateMotion` 286 ms;
`services.SchedPassDeliver` 236 ms in 2,092,815 calls; `targeting.GetWeaponTargetPos` 187 ms;
`players.UpdatePlayers` 175 ms; `units.Apply` 168 ms; `map.BuildAllPassMaps` 120 ms (once, at load).

## Module binaries

From the built modules (`wasm-tools print`, counting instructions): float operations, imports and indirect calls.

| Module | Bytes | `f64` ops | `f32` ops | Imports | `call_indirect` |
| --- | ---: | ---: | ---: | ---: | ---: |
| units | 84,976 | 153 | 29 | 49 | 0 |
| scripts | 40,946 | 377 | 2 | 15 | 0 |
| weapons | 107,479 | 979 | 33 | 38 | 0 |
| targeting | 5,890 | 11 | 0 | 9 | 0 |
| movement | 35,567 | 610 | 16 | 14 | 0 |
| pathfinding | 19,406 | 0 | 0 | 20 | 1 |
| map | 21,856 | 0 | 8 | 9 | 0 |
| los_radar | 37,180 | 3 | 2 | 23 | 1 |
| features | 45,298 | 12 | 5 | 31 | 0 |
| orders | 127,144 | 483 | 37 | 57 | 0 |
| players | 24,150 | 0 | 11 | 40 | 0 |
| economy | 10,671 | 148 | 121 | 19 | 0 |
| ai | 34,210 | 194 | 57 | 22 | 0 |
| mission | 3,297 | 0 | 0 | 2 | 0 |
| wind_meteors | 9,129 | 24 | 10 | 18 | 0 |
| presentation | 984,625 | 533 | 115 | 75 | 8 |

These are pi-perf's builds (optimised for speed); upstream's are built for size and are smaller.

## Not measured

The native stack depth of a tick and a frame; the engine's own heap; the rasteriser's caches and reads; anything on
a board. The P4 figures in the plan are scaled from the desktop and are estimates until stage 4.
