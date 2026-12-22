# TADR keys

A reference mod (#196) that gives the custom unit and weapon keys of the community patch TADR their behaviour, as synced Lua
scripts on the hooks of `specs/hooks.md` (catalogue version 1.0) and the script API of `specs/lua.md`. It has one script per
key it implements. It carries no game data: the keys come from the content mods that use them, and this mod declares the
ones it reads in `data_keys`, so that a set with it keeps them (`specs/mods.md`, section 3.4).

| File | What it is |
| --- | --- |
| `mod.json` | the mod manifest (`specs/mods.md`, section 2), naming each script by its SHA-256 digest |
| `nottoair.lua` | `nottoair` on `CanTarget` |

To play it, put `mod.json` and each script in a mod store under their digests (`blobs/<first 2 hex digits>/<digest>`) and
name the manifest's digest in `--mod-set`, after the content mods that set the keys. A change to a script changes its digest,
which `mod.json` must then name: `core/tests/tadr_keys.rs` checks it.

## The keys

With catalogue version 1.0 and the Lua API of `specs/lua.md`, only `nottoair` can be done. For every other key, this is what
is missing. "Deferred" names a point in `specs/hooks.md`, section 4.9, "Deferred points".

**Weapon keys**

| Key | State | Missing |
| --- | --- | --- |
| `nottoair` | Done, in the target search | Nothing for the search. `CanTarget` is raised only by targeting's search at version 1.0: retaliation and guarding (orders) and chasing (weapons) state no raise point yet, so there a keyed weapon may still take a flying attacker, or keep a target that took off. Those raise points, in `specs/orders.md` and `specs/weapons.md` |
| `nottounderwater` | Missing | A reader of whether a unit is submerged (for example `Unit.submerged(u)`, or its height and `Game.seaLevel`). `CanTarget` itself is enough, with the same gaps as `nottoair` |
| `surfacefire` | Missing | Three hooks: `CanTarget` with the engine's own refusals marked overrulable (at 1.0 its engine answer is always allowed, and a water weapon's reach test refuses outside it, so a handler can't allow a target above the water); "may this weapon act now" (deferred) to let it fire; and a hook on how its projectile steers and what it hits ("does this projectile hit this unit", deferred, does not cover the steering) |
| `notoverwater`, `notoverland` | Missing | "May this weapon act now" (deferred), since the key stops every use of the weapon, a player's order included; and a reader of the terrain under a unit (its position, and the map's height and sea level) |
| `nomapweaponalert` | Missing | A hook on the "under attack" alert, which is the interface's (deferred: hooks that do not affect the simulation), and unsynced Lua, which this version doesn't run (`specs/mods.md`, section 4.16) |
| `reloadbar` | Missing | Display only: unsynced Lua, an interface drawing API, and a reader of a weapon's reload state |

**Unit keys**

| Key | State | Missing |
| --- | --- | --- |
| `VeterancyThresholds` | Missing | `VeterancyLevel(unit, use)` (deferred), which damage, reload, accuracy, aiming and capture time would all ask |
| `VeterancyAccuracyBuffRate` | Missing | `VeterancyLevel(unit, use)` with the accuracy use (deferred), or a Value hook on a shot's accuracy |
| `TransportedExplodeAs`, `TransportedSelfDestructAs` | Missing | "Which weapon a dying unit sets off while it is carried" (deferred), and a reader from a weapon's name to its ID, since the values are weapon names and `WeaponDefs` is read by ID |
| `Rotations` | Missing | Not a hook: building facing and the record layout of #200 |
| `PreviewPieces`, `PreviewFaceOpponent`, `PreviewObject3D` | Missing | Display only: unsynced Lua and build preview hooks of the interface; `PreviewFaceOpponent` also needs a reader of only what the player may see |

## `nottoair`

A weapon whose `nottoair` value reads as a number other than 0 (Lua's `tonumber`) answers no to every `CanTarget` candidate
that `Unit.flying` gives as flying, so its target search never picks one. A landed aircraft is not flying and stays a target.
Blast damage is unchanged, and a player's attack order naming a flying unit is obeyed, since `CanTarget` is not raised for it.
Any other value, `0` or text, gives no opinion. The script registers with the key filter `{key = "nottoair"}`, so it is called
only for weapons that have the key, and keeps each weapon's answer once read, since the custom keys don't change after the
match load.

Its cost in a large battle is measured by the ignored test `cost` of `core/tests/tadr_keys.rs` on `bench/air-battle.txt`
(40 ground units and 16 aircraft a side, 1800 ticks, the first weapons of six ground types keyed). On the desktop it was first
run on, with the tick logic the least of five runs:

| | compiled (`jit`) | interpreter |
| --- | ---: | ---: |
| tick logic, no mod | 1.21 ms | 6.96 ms |
| tick logic, the keys kept and no script | 2.26 ms | 8.09 ms |
| tick logic, a script with no opinion on the same raises | 2.23 ms | 8.03 ms |
| tick logic, TADR keys | 2.62 ms | 9.33 ms |
| `CanTarget` raises a tick | 0.65 | 0.65 |
| candidates a tick (a raise) | 7.2 (11.2) | 7.2 (11.2) |
| a raise, the handler included (`CORE_PROFILE`) | 14 µs | 59 µs |
| the raises' share of the tick logic | 0.3% | 0.4% |

The script itself costs about 0.01 ms a tick compiled. The rest of the difference with TADR keys is the match it changes: the
aircraft are no longer shot at by the keyed weapons, and the fight goes another way. Most of the difference between no mod and
any mod set is not the script's: with a mod set the core computes the full state hash at every tick, for the sync hash with
mods (`specs/mods.md`, section 5.3).
