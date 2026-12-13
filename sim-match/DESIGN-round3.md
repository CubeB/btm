## Combat, AI, features, wind/mission, factories and events: work list

Tags: [R] means I read it in the file cited, [G] means a guess. "lib" is `sim-match/src/lib.rs`.

### 1. Order of work (soonest visible result for least work)

1. **Mission record.** Nothing sets `Game.net` (233961, a `Ref<Mission>`), yet `mission.GetGameType` and `GetMissionParams` are called all through the tick, so today they read whatever sits at block offset 0 [R mission.md §3, schedule.md]. NOTES says `Game.mission`, but that is the wrong field. This has to be fixed before combat (weapons reads its sea and lava settings from it, and units reads the game type on a death).
2. **Wind.** Write `windSpeedDenominator` 5000 and `windCounter` 0 (what RESET 69 does), then remove the skip. Wind generators earn nothing today: `econworld.Wind` returns `Game.windStrength` (229086), which stays 0 [R host.rs:509, economy.md:329].
3. **Hand sim events to presentation.** linuxhost already has a `simevents` feature waiting for a `Match::take_sim_events` that sim-match does not have yet [R realsim.rs:199, Cargo.toml:14]. This gives sounds and unit speech, including "Building complete", with no new simulation work.
4. **Corpse guard.** sim-defs never writes `UnitDef.corpse` (444), so it is 0. The first death would then place feature type 0 from an empty table [R units.md:595]. Write 0xffff until features load.
5. **Combat.** Load the weapons, fill the unit-def references, allocate the category sets, and add the effect translations in section 3.
6. **AI.**
7. **Factories.**
8. **Features.**
9. **Explosion animations and poses.**

### 2. Work list by area

**Combat**
- The chain [R weapons.md, targeting.md:380-410, units.md:547-630]:
  - `units.UpdateAllUnits` calls `weapons.UpdateUnitWeapons(u)`. That finds a target (`FindBestTargetIfFireAtWill` / `FindWeaponTarget`), sends `START_SCRIPT` AIM (278, translated to 416), and gets `AIM_DONE` 263 back from scripts.
  - Before firing it checks `WeaponCanReachPos`, then pays with `economy.Spend`, spawns the projectile, sends `START_SCRIPT` FIRE and ROCK_UNIT, and sends `SHOT_FIRED` 280.
  - `UpdateProjectiles` resolves the hit, which publishes 274, 272, 275 and 276.
  - The units tail kills the unit, then `Death` publishes `DETONATE` 258 and `Wreck` publishes `FEATURES_PLACE` 32.
- **Real `weapons.LoadWeaponTypes` native.** Parse `weapons/*.tdf` into `Game.weapons` (11507), at index = the TDF `ID` key, 277 bytes each [R presentation-battle.md:924]. Fields are in `sim::layout::weapon_def`; at minimum `name`, `index` (266), `fire` (96, non-zero means it has a fire handler), `flags` (273), `damage` (212), `areaOfEffect`, `edgeDamage`, `range` (220), `reloadTime` (228), `speed`/`startSpeed`/`acceleration`, `burst`/`burstRate`, `sound`/`soundHit`, `explosionSeq` (120), `energyPerShot`/`metalPerShot`.
- **Damage table.** `table` (100) points to a `DamageTable` whose entries are (name, value) pairs, sorted by name ignoring case [R weapons.md:222].
- **Flag bits named in the specs:** 5 meteor, 7 paralyzer, 8 dropped, 14 unitsOnly, 16 waterWeapon, 17 toAirWeapon, 25 cruise, 26 commandFire, 27 noAutoRange, 30 interceptor, and stockpile is bit 1 [R]. turret, lineOfSight, ballistic, startSmoke and the other render flags have no bit given anywhere I am allowed to read.
- **sim-defs.**
  - Fill `UnitDef.weapons[3]` (494; block offsets of `Game.weapons` entries from weapon1..3), `explodeas` (544) and `selfdestructas` (548).
  - Set `flags1 |= 0x10000` for armed: units copies that into `Unit.flags` bit 31 [R units.md:354].
- **Category sets.** Allocate `UnitDef.categories` (573) and `weaponCategories[3]` (561) as 64-byte `UnitTypeSet`s. A null set is outside the contract [R targeting.md:607].
  - `categories` is the no-chase set. `weaponCategories[w]` is the fallback set, i.e. bad targets [R targeting.md:400,408].
  - The FBI keys are probably `NoChaseCategory` and `BadTargetCategory`, matched against each type's `Category` text [G].
  - `units.InitUnitCategories` can stay a no-op: the spec says it does nothing [R schedule.md step 2].
- **Targeting gate.** A shooter may target only if its player has type 2, or the target def has `flags1` bit 15, or `Game.uiOptionFlags` bit 10 is set [R targeting.md:397]. So human-owned units will not pick targets on their own until one of those holds.
- **Headless test.** Two commanders of different players, about 150 units apart, 600 ticks. Expect HEALTH to fall, `SHOT_FIRED`, one slot losing `alive`, and a DETONATE.

**AI**
- In `init_players`, for each type-2 player call `ai.CreateSquads(p)`, `CreateSquadManager(p)` and `CreatePlayerAI(p)` [R schedule.md step 25, ai.md:350-445]. Then remove `ai` from `set_skip` and from the list in `send_command`.
- Tick slots: `players.UpdatePlayers` already imports `ai.UpdateSquads` and `UpdatePlayerAI` today; both return at once because nothing was created [R schedule.md:270-276].
- No TDF reading: `LoadProfiles` belongs to the engine, so make it a no-op. The base weights come from the unit definitions alone [R ai.md:311,403].
- What a game with only unit definitions does:
  - The commander is a builder and so joins squad 4, the ScoutTimer. It sends `ADD_ORDER` builds (`GetOrderType` 14), so it does build [R ai.md:564].
  - Factories join squad 1, the BuildTimer, and send `QUEUE_BUILD` [R ai.md:555].
  - Unarmed mobile units join no squad, so there is **no attack until weapons load** (attackers are squad 3, the AssaultTimer) [R ai.md:499-605].
- Fix today's 241 to 289 translation: it renames the kind only, but the payload must be rebuilt (section 3).

**Features**
- Engine natives to write [R features.md:536-547]:
  - `LoadFeatureFileList`: parse `features/**/*.tdf`.
  - The map's feature types, loaded inside `los_radar.LoadTntMap`: the TNT feature names and per-cell indices.
  - Unit corpses, from `LoadUnitTypes`.
  - `ResolveFeatureLinks`: dead, burnt and reclamate types, in index order.
- Fill `Game.features` / `featureCount` (82543 / 82515) with 256-byte `Feature` records: `footprint`, `object`, the `seq*` GAF pointers, `burnweapon`, `damage`, `energy`, `metal`, `dead`/`burnt`/`reclamate` (0xffff for none), and the `flags16` bits 0, 1, 4, 5 and 9 [R features.md:212].
- Place map features as D9 places them: `Cell.feature` on the origin cell, 0xfffe on the covered cells. A model type needs the INIT_STATE route (49 to 419).
- After placement, `map.BuildAllPassMaps` must see the features (load step 13).
- Add `StampFeatureMetal` and `PlaceMissionFeatures`.
- Wrecks: set `UnitDef.corpse` to the corpse feature's index.
- Test: count non-0xffff `Cell.feature` after load. A reclaim order should send RECLAIM 35 and an INCOME.

**Wind and mission**
- Wind: limits are already written by sim-map from `minwindspeed`/`maxwindspeed` (a [G] in sim-map/src/lib.rs:357). Add RESET (or write 229064 = 5000 and 229060 = 0) before load step 14 [R wind_meteors.md:182]. With a denominator of 0, step 5 divides by zero.
- Meteors stay idle without ENABLE 64.
- Mission: allocate 3780 bytes and set `Game.net` to it.
  - `type` 2 (skirmish); `names[1]` = the TNT path.
  - `surfaceMetal`, `minWindSpeed`, `maxWindSpeed`, `gravity` = −1, and `tidalStrength` = −1.0 (−1 means "the terrain file's"); `waterDoesDamage` 0.
  - `startMetal[]`/`startEnergy[]` 1000; the rules give the start positions [R mission.md:142-180]. Then remove the skip.

**Factories**
- Send `ORDERS_QUEUE_BUILD` 289 (44 bytes: unit, name[32], count) through `send_command`. Because the factory's `Unit.motion` is 0, Apply creates a `BuildingBuild` order (kind 12), not `MobileBuild` (25) [R orders.md:890].
- `BuildingBuild`, state by state [R orders.md:1434]:
  - It sends SET_STATE_BITS(1,1); that runs the Activate script, which opens the yard (`MAP_SET_YARD` 164 from scripts).
  - It runs the `QueryBuildInfo` script for the build piece, reads `GetPiecePosition`, checks `CanPlaceUnitFootprint`, and calls `CreateUnit(...,0,1,0)`.
  - It attaches the new unit at that piece (`ATTACH_TO_PIECE` 306 to 357, already translated) and gives it a `GETBUILT` order.
  - The rest: SET_STATE_BITS(8,1), AddBuildProgress, and at the end FINISH_CONSTRUCTION with `radius−1`.
- How the finished unit leaves the yard is unknown [G].
- Test: the commander builds ARMLAB, then queue 1 ARMPW. A new slot should appear attached and under construction, get finished, then move.

**Events and animation**
- In the `sim_events.Drain` native (lib:503), keep the records `drain_sim_events()` returns instead of discarding them; `take_sim_events()` hands them over.
- PresentationEvent is 32 bytes: tick, kind/flags, args[6]. main.rs already packs them.
- Drop kinds 34 and 35 (radar) or copy their arena bytes first: the arena is emptied at every drain [R sim-events.md:67].
- Presentation wants: `SOUND_AT` 30 (sound index and hear mask), `UNIT_SPEECH` 1, `BUILD_QUEUE_SOUND` 23, `SCORE_FLASH` 14, `SMOKE` 27, `WHITE_SMOKE` 28, `SCREEN_SHAKE` 11, `WEAPON_SMOKE` 9, `CD_ACTIVITY` 12.
- The view's `messages` table should hold the per-viewer filtered subset [R view.md:476].
- Explosions are not events. They come from the view's `debris`, `explodedPieces` and `projectiles` tables [R view.md:356].
- Animation: the view's `pieces` come from `Unit.state` (ModelState +34, 54-byte pieces), which viewbuild.rs:163 already reads. Poses only affect the kept-picture cache [R presentation-battle.md:1678].
  - After each tick, emit a pose when `ModelState.pos` (+24, three shorts) changes, with `dropped` = `bitmap` became 0 [G]. An empty `poses` array is acceptable.

### 3. Effect-kind translations still missing (to add to `SharedSched`)

| Effect | Becomes | Payload change |
|---|---|---|
| 272 ATTACKED (to units) | 388 ATTACKED_SPEECH | header only; routes.csv lists units twice, so apply once [G] |
| 272 (to ai) | 224 REACT_TO_ATTACK | same layout [R] |
| 273 HIT (to units) | none | drop: units has no such kind [G] |
| 274 | 389 MARK_DAMAGED | header only [R] |
| 275 | 390 DAMAGE_RECORD | same layout [R] |
| 276 | 391 SET_HEALTH | same layout [R] |
| 281 BUSY | 355 SET_WORK_TIME | same layout [R] |
| 280 / 282 / 283 (to units) | no units kind | probably orders `STATUS_FLAGS` 292 on `Unit.list`; bits unknown, kit gap [G] |
| 278 START_SCRIPT (44 bytes) | 416 START (76 bytes) | form = withArgs ? 1 : 0; name from the WeaponsScript enum (FirePrimary..TakeDamage; 0 = ""); callback, update, count, args copied [R structs, G name map] |
| 279 | 417 DETACH_PIECE | same layout [R] |
| 112 TARGETING_CLEARED | 416 | form 1, name "TargetCleared", count 1, args[0] = weapon [R header comment] |
| 17 EXTRACTOR | 416 | "SetSpeed"(metal) [G] |
| 48 / 49 | 418 / 419 | insert unit word 0: (kind, 0, state, feature) [R] |
| 50 PASS_MAPS | map 168 | insert unit word 0 [R] |
| 51 AREA_DAMAGE | weapons 265 | insert unit word 0 [R] |
| 80 WIND_METEORS_SPAWN | weapons 266 | insert unit word 0 [R] |
| 16 CLOAK | units 352 | unit = w(8), mask 4, set = keep [G] |
| 18 SHARE | players 196 TRANSFER | layout not given [R players.md:494] |
| 208 / 209 / 210 | units 392 / 393 / 394 | same layouts [R] |
| 245 ACTIVATE | units 352 | same layout [R] |
| 246 SET_STATES | units 362 | fields = 3, moveOrder, fireOrder, group 0 [G] |
| 241 | orders 289 | rebuild: 44 bytes with `name` = the first 31 bytes of `UnitDef.unitname` of the type [R orders.md:227] |

These need no translation: 260 CLAIM, and every other orders/units/scripts publish to weapons or targeting (256–269, 96–100), which already use the subscriber's own kinds [R routes.csv].

### 4. Risks and unknowns
- The weapon TDF key to WeaponDef field mapping is not given anywhere I may read: units (ticks or seconds, 16.16 or not) and most flag bits (turret, ballistic, beam and so on). This is the biggest unknown.
- Explosion GAFs: `InitExplosions` builds `Game.lists` from three animations with about 391,606 load-stream draws [R schedule.md:102]. With null `explosionSeq` animations, `StepGafSequence` never reports an end, so debris may never expire and the 300 slots fill up [G]. Give them stub animations.
- `targeting` condition 2 (above) may stop human units from auto-firing.
- The routes deliver 280/282/283 and 273 to units, which has no such kinds (kit gap).
- How a finished factory unit leaves the yard is unknown.
- The engine runs calls into skipped modules anyway (`set_skip` only drops plan calls and deliveries), so ai and mission code runs today with null state.
