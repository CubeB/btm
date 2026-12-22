# TADR keys

A reference mod (#196) that gives the custom unit and weapon keys of the community patch TADR their behaviour, as synced Lua
scripts on the hooks of `specs/hooks.md` (catalogue version 1.1) and the script API of `specs/lua.md`. It has one script per
key it implements. It carries no game data: the keys come from the content mods that use them, and this mod declares the
ones it reads in `data_keys`, so that a set with it keeps them (`specs/mods.md`, section 3.4).

| File | What it is |
| --- | --- |
| `mod.json` | the mod manifest (`specs/mods.md`, section 2), naming each script by its SHA-256 digest |
| `nottoair.lua`, `nottounderwater.lua` | on `CanTarget` |
| `surfacefire.lua` | on `CanReachOutOfWater` and `ProjectileLeavesWater` |
| `notoverwater.lua`, `notoverland.lua` | on `CanFire` |
| `veterancythresholds.lua`, `veterancyaccuracybuffrate.lua` | on `VeterancyLevel` |
| `transportedexplodeas.lua`, `transportedselfdestructas.lua` | on `DeathWeapon` |

To play it, put `mod.json` and each script in a mod store under their digests (`blobs/<first 2 hex digits>/<digest>`) and
name the manifest's digest in `--mod-set`, after the content mods that set the keys. A change to a script changes its digest,
which `mod.json` must then name: `core/tests/tadr_keys.rs` checks it.

## The keys

What each script does is stated in `specs/mods.md`, section 4.18. Key names are read in lower case, so `VeterancyThresholds` and
`veterancythresholds` are one key.

**Weapon keys**

| Key | State | How |
| --- | --- | --- |
| `nottoair`, `nottounderwater` | Done | `CanTarget`, with `Unit.flying` or `Unit.submerged`: the target search, retaliation, guarding and chasing |
| `surfacefire` | Done | `CanReachOutOfWater` lets a water weapon take a target above the water, and `ProjectileLeavesWater` keeps its projectile propelled there |
| `notoverwater`, `notoverland` | Done | `CanFire`, with `Unit.overwater` of the weapon's own unit. A player's order is stopped too |
| `nomapweaponalert` | Missing | A hook on the "under attack" alert, which is the interface's, and unsynced Lua (#289) |
| `reloadbar` | Missing | Display only: unsynced Lua and an interface drawing API (#289). `Unit.reload` reads the reload state |

**Unit keys**

| Key | State | How |
| --- | --- | --- |
| `VeterancyThresholds` | Done | `VeterancyLevel`, every use but accuracy |
| `VeterancyAccuracyBuffRate` | Done | `VeterancyLevel`, the accuracy use |
| `TransportedExplodeAs`, `TransportedSelfDestructAs` | Done | `DeathWeapon`, with `Weapon.find` for the weapon's name |
| `Rotations` | Missing | Not a hook: building facing and the record layout of #200 |
| `PreviewPieces`, `PreviewFaceOpponent`, `PreviewObject3D` | Missing | Display only: unsynced Lua and build preview hooks of the interface (#289); `PreviewFaceOpponent` also needs a reader of only what the player may see |

The scripts were written from the keys' descriptions, not from TADR's source, so these readings are btm's own and are not checked
against TADR: a `VeterancyThresholds` level is the number of thresholds reached, and serves every use but accuracy;
"submerged" means the unit's whole model is under the water; and the cargo of a dying transport counts as carried.

One case is not covered: a unit that gave itself an attack order while its target was landed, in retaliation, in guarding, standing by
or on patrol, keeps shooting when the target takes off, since the engine can't tell the order from a player's.

## `nottoair`

A weapon whose `nottoair` value reads as a number other than 0 (Lua's `tonumber`) answers no to every `CanTarget` candidate
that `Unit.flying` gives as flying, so no search, retaliation or guard picks one, and a weapon drops one that takes off. A landed aircraft is not flying and stays a target.
Blast damage is unchanged, and a player's attack order naming a flying unit is obeyed, since `CanTarget` is not raised for it.
Any other value, `0` or text, gives no opinion. The script registers with the key filter `{key = "nottoair"}`, so it is called
only for weapons that have the key, and keeps each weapon's answer once read, since the custom keys don't change after the
match load.

Its cost in a large battle is measured by the ignored test `cost` of `core/tests/tadr_keys.rs` on `bench/air-battle.txt`
(40 ground units and 16 aircraft a side, 1800 ticks, the first weapons of six ground types keyed). On the desktop it was first
run on, when `nottoair` was the mod's only script, with the tick logic the least of five runs:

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
