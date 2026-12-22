# Spec questions

## Q1. The wind_meteors module of /work/wind_meteors/ is an older interface than the kit the core is judged against

**What I found.** `/work/wind_meteors/build.sh` builds a module for the wind_meteors interface 1.2
(`git show origin/main:specs/wind_meteors.md`), not for 3.1 (`/data/interfaces/wind_meteors.h`, the kit
`interfaces-v59`, `/work/specs/engine-core.md` section 8). Evidence (`wasm-tools print module.wasm`, `src/lib.rs`):

- exports `UpdateWindOnStream`, `EnableMeteors`, `DisableMeteors`, `SetMeteorParams`, `CmdMeteor`, and
  `UpdateWind` with no argument; it has no `Apply`. The manifest entry of the kit (`/data/wasm/modules.json`,
  `wind_meteors`) lists the exports `UpdateWind(int)`, `UpdateMeteors`, `Apply`, `InitMeteors`,
  `EmptyShutdownPreCleanup`, `LoadMeteorDefaults`, `SaveMeteors`, `LoadMeteors`, and nothing else
  (`docs/module-abi.md` 9.1: the exports must equal the entry's exports, the data words and the two fuel
  functions).
- imports `weapons.SpawnProjectile` and `services.CommandArgs_GetIntArg`, which the kit's manifest and
  `interfaces/services.h` 4.0 do not have, and does not import `services.Emit`. The loader refuses it:
  `cannot find definition for import (weapons,SpawnProjectile)`, class `instantiate`.
- its `SimGlobals` offsets (`S_NEXT_STRIKE` 568 ... `S_GAP` 648) are 4 bytes above those of the kit's
  `layout.json` (`g_meteorNextStrikeTime` 564 ... `g_meteorScheduleGap` 644).

**Consequence.** The core gate's `host` group replays `tests/replay/wind_meteors/` against the submitted
module with `Apply` calls (kinds 64 to 69) and `i services.Emit` lines. The module of /work/wind_meteors/ cannot
answer them, so the `host` group cannot be `equal` with it, whatever the core does. I was told not to change
/work/wind_meteors/ and I did not.

**What I did instead of guessing.** I checked the core's host side with a throw-away copy of the module that I
patched in /tmp (`Apply` over the old slots, `Emit` for the spawn, the sim offsets of the kit, `UpdateWind(stream)`;
it is not in the repository and is not what I submit). With it the core's replay equals every `w` and closing `o`
line of all three recordings in `tests/replay/wind_meteors/` (`tools/host_check.py`: 613, 349 and 309 calls
equal, no fuel overrun at the 250 budget). So the remaining difference is the module.

**Question.** Is the module at /work/wind_meteors/ meant to be rebuilt for 3.1 (by whom: the module's own
session), or is the `host` group expected to be judged with the module as it is? I submitted the module as built.

## Q2. The row order of the `hash` group (resolved)

The current `core-gate.md` and `engine-core.md` section 5 say the rows come by tick and then in the row order, whatever
the order of the dump's blocks. The core sorts them so (session 5); a block that comes back replaces its earlier rows.

## Q3. Unknown order-effect class in the `hash` group (resolved)

`engine-core.md` section 5 and `trace-format.md` section 11 say a class above 5 fails the run. The core now answers `[]`
for such a dump (as for every dump it cannot hash).

## Q-ai-profiles

Questions the kit leaves open for the engine's AI profile code (`/work/core/src/play/eslots_ai.rs`):

1. The category table (units K10): the names are the units module's own and are never published, so the engine cannot read them. The native
   `UnitTypeSetAddTypeOrCategory` rebuilds the table from `units\<unitname>.FBI` (`[UNITINFO] Category`, units.md "The categories", with the extra-word
   rule and `ALL`), once per profile load. Is that the intended source? A type with no FBI is left out of every category, `ALL` included.
2. A type's name is looked up with the `FindUnitTypeId` bisection over `unitname` (no `*`/`?` wildcard in a profile line). Is a wildcard allowed there?
3. `LoadProfiles` step 1: when the file named by name slot 7 cannot be read, does it fall back to `ai\default.txt`? The code does; the spec's "when there is none" may mean only an empty name.
4. A `weight`/`limit` line whose word names neither a type nor a category still publishes the event (empty set, `fix` 0); the spec says it "sets no type", the console page says the event is always published. Same for a line with no second token.
5. `#` ends the line anywhere (also inside a token); a NUL byte ends it too. The scale is read as C `atof` (decimal forms only: no hex, `inf`, `nan`), converted double to float.
6. `ParseDownloadableAiWeightScripts` for a player whose `PlayerAI` is null (or whose vector is shorter than the type): the entry counts as 0, so the script runs.
7. The unit-table reset in `ResetAIPlayers` covers `min(unitDefCount, vector size)` entries and does not re-run the base weights (`vec_8d`, `vec_65`), as the spec says.
8. `plan` lines publish AI_PLAN; the engine writes `g_aiCommandsEnabled` itself only in `ParseDownloadable...` (set to 1, as the spec says). In a profile run outside the tick the module gets the event at once.
9. `parse_ai_command_line` with `harness` false does nothing (class `ai` is the harness's only); the console's own tokenizer rules (comments, white space) are assumed equal to the profile lines'.

## Q-engine-slots

1. **`UpdateBlink` writes.** `specs/players.md` names the slot ("presentation") and `docs/replay-format.md` says it is not recorded; no spec says which block field it
   steps (`Game.blinkTimer`, a u16 at 82671, is the only blink-like field of `layout.json` besides `BlinkWord`). The core's slot writes nothing. If a judged field
   (a row hash) depends on it, which field and which step?
2. **The `storage` bit of `InitPlayerResources` (game type 1).** engine-play.md 4.3 says "with the `storage` bit set". The core sets bit 0 of `Player.flags`
   (the bit players.md 3 calls "the respawn", which the respawn sets together with the two storage bonuses). Is that the bit `econworld.PlayerInfo.storage` reads?
3. **`units.FindMissionUnit` matching.** The header says "by its name"; the core compares the mission unit's `ident` (the name the mission's units and
   conditions know it by), ignoring case, not its `name` (the type). Case rule and field are guesses. Also: `after` not found in the table gives null.
4. **Where `SetupPlayerSlot` reads the side of a computer slot** (`Arm` vs `Core`): the core reads the options table's `side` of that slot
   (`Game.options`, the 32-byte `SkirmishOption`), else `PlayerInfo.side` of its `info`. And `PlayerInfo.kind` is not written by the core's set-up.
5. **Game type 3 `InitPlayerResources`** with no host slot found (no `PlayerInfo.host` bit set in any `Player.info`) gives 0 to every slot.

## Q-conditions

`players.RegisterConditions(conditions, file)` should read the mission's victory and defeat rules from the mission file. The kit never names the
keys or sections of the `.OTA`/`.TDF` that hold them: `interfaces/players.h` says only "Reads the victory and defeat conditions from a mission file",
`specs/players.md` section 3 lists the 18 classes and their fields (`name`, `id`, `count`, `pos`, `radius`, `x`, `z`, `endTick`, `numLeftToKill`)
but not the text keys that make them, and no recording or scenario shows a mission file. I do not know the retail format with enough certainty to write it
down, so `RegisterConditions` (`eslots_mission.rs`, `register_conditions`) reads NOTHING from the file and implements the default behaviour that
`docs/replay-format.md` (players, "A victory or defeat check of an empty condition list") and `specs/players.md` "Checks" state: an empty victory list gets one
`VictoryDestroyAllUnits` (`SimAlloc(12)`, word 0 = class word table entry 34) and an empty defeat list one `DefeatAllUnitsKilled` (`SimAlloc(16)`, word 0 = entry 6,
bytes 12 to 15 = entry 7), each count 1. `NewConditions` gives a 140-byte zeroed object with `active` 1. This is exact for skirmish maps and for every mission whose
file names no condition; a stored mission with its own conditions (`mission-kill-mobile`, `mission-kill-of-type`, `mission-build-unit`, `mission-timer`,
`mission-passes-x/z`, `mission-capture`, `mission-defeat-*` of the reference traces) would differ: its lists would hold the file's conditions (up to 16 each)
instead of the default pair. What is missing, precisely: (1) the names of the keys/records in the mission file for each of the 18 classes, (2) how a record's fields
map onto the class fields (e.g. whether `VictoryMoveUnitToRadius` takes x, z as map cells or world units, the unit of `endTick`: ticks or seconds), (3) the order the
conditions are appended in (victory list then defeat list, file order?), (4) whether an unknown or malformed condition is skipped, and (5) the class sizes
(only the two default classes' sizes 12 and 16 are given). Also the default is added by `RegisterConditions` for every game type (replay-format says "run by every mission
and every skirmish map"); the spec text of `Checks` adds it lazily only in a game-type-1 check.

## Q-mission

What `specs/mission.md` leaves to the engine and the core takes a position on (all in `eslots_mission.rs`):

1. **`headerChecksum`** is "the checksum the parser keeps for the map file's `GlobalHeader` record" (section 4, "The header"); no spec or kit file says how the parser
   computes it. The core writes 0. It only changes `ComputeMapChecksum`'s result (the lobby's map check, never run in a match; not hashed in the trace).
2. **The language and the translation table** (section 2, "What the engine's slots need", item 4) have no source in the kit. The core keeps them in `eslots_mission::set_language`
   and `set_translations(prefix, table)`; the defaults are no language, an empty prefix and no translation (a key is its own translation), which is what every scenario run needs.
3. **The front end's list of maps** (item 6; `RefreshMapList`): its content and order are not defined. The core lists the base names of the `Maps\*.OTA` files (loose and archived)
   that have a `Network 1..4` schema, sorted ignoring case, for skirmish and multiplayer alike. No match calls it.
4. **The message boxes** (item 5) are collected (`take_messages()`), not shown.
5. **The campaign file's "current record"** after a lookup (section 4, "Campaign records": "nothing else reads that") is not kept; `Mission.list`'s second word stays 0.
6. **A TDF that fails to parse** (not a missing file) is a fatal error of the load, as `TdfFile_LoadFile` makes it in `services.rs`.
7. **Side data**: `gamedata\sidedata.tdf` is not in `mission.md`; the mission module does not read it (the engine-play setup's "the game's side data" belongs to units/players' set-up).

## Q-sightmasks (session 2)

`Game.losTable` is "a frame table loaded from a GAF" (module-abi.md 7.1; los_radar.md, "The sight masks"), and los_radar.md says "where they are read from is not final
(ozgb/btm#41)". No spec or kit file names the GAF file or the entry. The core finds the entry by what the los_radar recordings show of it (ten frames, frame 4 is 19 by 19 with
centre (9, 9), transparency 9, first row 7 transparent / 5 covered / 7 transparent, `console-sight`), scanning every `anims\*.gaf`. If the retail data keeps the masks elsewhere,
or the first row differs in a way the recording's single frame does not show, `Game.losTable` stays 0 and every sight is empty. Which file and entry hold them?

## Q-sides-listing (session 2)

`Game.defs` is "the unit files in the order of a listing of the `units` directory" (units.md, "Read"). The core lists `units\*.fbi` with `FindFirst(state -1, recursive 1)` (the disk,
then every archive, hidden entries left out) and keeps every file it lists. The recording `orders-guard-reclaim` shows an order that is neither sorted nor the order of one
archive that this reader can check without the retail data: is the listing of the game exactly this call?

## Session 4 questions

### Q-pause-same-pass. The pass that closes a dialog by a click has its tick (engine-play.md 4.9; presentation-interface.md, "Input passes")

4.9 says `Pause(0)` "takes effect in the pass after the call" and "an unpause does not lag". The stored runs of the options menu (`view-anti-alias-off`,
`ui-options-speed-undo`, `ui-dialogs` frame 53, ...) show the frame in which the module handles the release of the closing click already has
`steps` 1: its tick ran before the call. In the reference the input pass comes before the pass's tick; the module handles the release inside
`Frame`, after the core has run the tick, so a core that follows 4.9 literally has the tick one frame late (the stored display digests differ in `tick`
from that frame on). `engine-play.md` does not say how a core is to know before the call that the module will unpause. The core now makes a trial
call as a stopped frame when a release is delivered while paused, takes it back (module memory, host logs, session counters) when the module asked
`Pause(0)`, runs the tick and makes the frame again. If the reference's core does something simpler (a rule it can read from the scenario), the spec should say it.

### Q-watch-pause. `ui-watch-speed` is a game type 3 run whose options panel stops the ticks

`presentation-interface.md` 4.8.2 says the options menu pauses only in game types 1 and 2 ("options in `gameType` 3 (no pause)", also in the list of
unrecorded cases), and `ui-watch-prompt` has `steps` 1 with the watch prompt open. `ui-watch-speed` (`game_type 3`, the local commander lost,
the options panel opened by F2 at tick 345) has 26 frames of tick 346 with `input 346.<n>` lines, so the ticks did stop. The module (as built here) does not call
`Pause(1)` there, so the core runs tick 347 at once and the first line of the UI log that differs is the plain `input 347` line placed before the frame lines.
Which side stops the ticks in a game of type 3 when the local player is in watch mode?

### Q-open-slots. Open slots below the player count (`view-acid-plants`, the four `frontend-*` skirmishes) differ at tick 1

All five have slots that are open and below `playerCount` (slots 1 to 4 of 6; slots 2 and 3 of 4); their events, displays, sounds and UI logs are equal and
their tick 1 hash differs. 4.2 and Q3 give what is set up for such a slot; I read them as written (type 0, `active` 1, `index`, `rank`, `startPos` and `id` the slot's
number, 1000 metal and energy, `kind` 0, no side or color in the info record) and tried the variants the text leaves open (active and index of the open slots,
the number of archive mounts before the load) without a change. Is there a field of an open slot the text does not name?

### Q-campaign-record. The record of a menu campaign start does not name the mission

`presentation-frontend.md` 4.B.9 says `map` of the record is the stored settings' map (`Canal Crossing`) and "does not name" the mission; the engine-play 4.7
does not say how the core finds the mission. The core plays the first mission of the campaign file (mission index 0, `A Hero Returns`, `AC01`), which is what the
stored run plays; and it mounts the remaining archives when the menu asks for a mission file that is not mounted (`maps\AC01.OTA`), because
the ten-archives-a-mount limit leaves it unmounted when the campaign menu reads it. Is that the reference's order of mounts?
