# lua

This spec is part of Milestone 3 ("Mods", #1) and of the mods MVP (#251, phase 4). It is behind the `mods` build
feature: a build without it has no Lua runtime. With it, the runtime is loaded only when the resolved mod set has a
Lua script (`specs/mods.md`), so with the base set nothing here runs and traces are unchanged.

## 1. Role

The Lua runtime runs mods' Lua scripts. It is a WebAssembly module like the subsystems, run under the same runtime,
fuel and sandbox, and named by its digest in the resolved module set, so a replay names it as it names every other
module. It holds one Lua state per mod, in an arena of the shared memory, loads each mod's scripts at the match load,
and runs a script's function when the engine calls one of the mod's Lua handlers (`specs/hooks.md`, section 4.3). The
language is Lua 5.4, as PUC Lua 5.4.9 implements it, with the configuration of section 5 so that every machine gives
the same results. A script reads unit and weapon definitions and a little unit state, answers hooks, sends effects,
and reads and writes its mod's store, and nothing else: it has no files, no clock, no output and no host random
source.

Terms used below:

- **Mod**, **mod set**, **load order** and a mod's **index** are those of `specs/hooks.md`, section 1. A mod's
  **scripts** are the synced `lua` parts its manifest lists (`specs/mods.md`, section 4.16), in the order of its `parts`; a script's **number**
  is its position in that list, from 0, and its **name** is the part's `name`.
- A **handler** is an entry of a mod's hook handler list whose part is a Lua script (`specs/hooks.md`, section 1).
- The **Lua manual** is the Lua 5.4 Reference Manual, https://www.lua.org/manual/5.4/manual.html. Where this spec says
  "as Lua 5.4.9", it means the C sources of the Lua 5.4.9 release (section 5, "Build inputs") built with the
  configuration of section 5.
- An **arena** is the area of the shared memory that holds one mod's Lua state (section 3.1).
- An **error** is a Lua error, which a script can catch with `pcall`; a **trap** is a WebAssembly trap, which no
  script can catch (`kit:docs/module-abi.md`, section 13).

## 2. Interface

### Entry points

| Export | When the engine calls it |
| --- | --- |
| `Start` | at the match load, once for each mod with at least one script, in load order (section 4.1) |
| `Load` | right after a mod's `Start`, once for each of its scripts, in the manifest's order (section 4.2) |
| `Event`, `Allow`, `Value` | for each call of a Lua handler on a hook of that kind (`specs/hooks.md`, sections 2 and 4.3; section 4.3 here) |
| `Message` | when the host wants the text of a mod's last error, for a player or a log; never during a module run |
| `Filter` | at the mods' load point, after the last `Load`, once for each Lua handler of the manifest whose mod is not dropped, in the hook handler order (section 4.9) |

`Start` and the `Load` calls of every mod run at the mods' load point of the match load (`specs/hooks.md`, section
3.5): after row 13 of the load's table in `specs/engine-play.md`, section 4.3, so after the load slots that write the
custom-key tables (units' and weapons' loads, `specs/units.md` and `specs/weapons.md`, "The custom keys"), and before
row 14, the start units, so before the first raise of any hook. The units the match load creates raise `UnitCreated`
to scripts that have loaded. A Lua handler that its script never registers is never called (`specs/hooks.md`, section
3.5).

### The manifest entry

The Lua runtime is btm's own module; it is not in the kit's `kit:wasm/modules.json`. Its entry in btm's game manifest:

- `name` and `interface`: `lua`, interface version 1.0 (btm's own; the kit has no `lua` header).
- `exports`, in this order: `Start`, `Load`, `Event`, `Allow`, `Value`, `Message`, `Filter`.
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase` (ABI section 8.2), then `g_modRegion`, the
  address of the mod region (`specs/mods.md`), which the engine writes before each call as it writes the others.
- `majors`: `lua` 1, `hooks` 1.
- `publishes`: none. The runtime sends effects through `hooks.Send`, never `services.Emit`.
- The window: 3145728 bytes (3 MiB) at its `data_base`, holding the module's static data and its stack, and
  `stack_size` 1048576 for this entry. These two replace the game manifest's `window` and `stack_size` for this
  entry only. `data_base` and `table_base` are placed by `specs/mods.md`, in the mod region, outside every other
  module's window and the block.
- `fuel_budget` 110000000: the fuel of one `Event`, `Allow`, `Value`, `Message` or `Filter` call (section 4.4). A
  `Start` or `Load` call gets ten times as much, 1100000000. `size_budget` 600000.
- Slot kinds:

| Export | Kinds | Arguments |
| --- | --- | --- |
| `Start` | `[linear, int] -> int` | the mod's arena and its size in bytes |
| `Load` | `[linear, int, linear, int, linear, int] -> int` | the arena, the script's number, its name and the name's length, its text and the text's length |
| `Event`, `Allow`, `Value` | `[linear, int, int, linear, int, linear, linear] -> int` | the arena, the script's number, then `hook`, `args`, `count`, `current` and `out` as `specs/hooks.md`, section 4.3, gives them |
| `Message` | `[linear, linear, int] -> int` | the arena, a buffer and its size |
| `Filter` | `[linear, int, int, linear] -> int` | the arena, the script's number, the hook's id, and the address of byte 8 of the handler's filter record |

- Imports, every one listed and nothing else: the shared memory and table, as every module (ABI section 2), and these
  of the `hooks` group (`specs/hooks.md`, section 2), with the kinds that spec gives:

| Import | Used for |
| --- | --- |
| `hooks.Random` | seeding `math.random` (section 4.1, and `math.randomseed` in section 4.5) |
| `hooks.Send` | `Mod.send` |
| `hooks.Outcome` | `Mod.outcome` |
| `hooks.Self` | `Mod.index`, read once in `Start` |
| `hooks.FindMod` | `Mod.find` |
| `hooks.Store`, `hooks.StoreSize` | `Store.read`, `Store.load` and `Store.size` |
| `hooks.StoreWrite` | `Store.write` and `Store.save` |

  The runtime imports no `services` name, no interface group, no WASI name and no `hooks.Raise`. A `Start` or
  `Load` call acts for the mod it loads, for every `hooks` import but `Send` (`specs/hooks.md`, section 2), so those
  imports do not refuse with "no handler is running" there.
- Fuel: the module meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`.
  Unlike a subsystem's budget, which covers a tick, the engine sets the fuel before each call of this module, to the
  amounts above (section 4.4).
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3). Its build runs the canonical-NaN pass
  and the fuel pass on the linked module, and last the pass's `--check` on the module as it ships, which must exit 0
  (`specs/TEMPLATE.md`, section 2, "NaNs"). Its libc is built with the same flags as the module, `-mno-nontrapping-fptoint`
  among them, so the rule and the flags cover the libc's code too. The engine's loader refuses a module that breaks
  the rule (`specs/engine-core.md`, section 4.9).
- The module uses no exception-handling instruction and never runs `memory.grow`. A Lua error, a coroutine yield
  and a memory refusal are handled inside the module and never trap.

### Arguments outside the block

- **The arena** (every export's first argument): the address of the mod's arena, 8-byte aligned, and in `Start`
  its size, a multiple of 65536 (section 3.1).
- **A script's name and text** (`Load`): bytes in the shared memory, given by address and length; neither needs a
  NUL. The name is the `name` of the script's `lua` part in the mod's manifest. The text is the bytes of the part's file.
  The host places both in its scratch area (the manifest's `scratch`, 327680 bytes from 720896, `kit:docs/module-abi.md`,
  section 2.1), valid for the call alone; a part whose name and file together are more than 327664 bytes refuses the
  set (`specs/mods.md`, sections 4.14 and 4.16).
- **`args`, `count`, `current`, `out`**: in the hook buffer, laid out as `specs/hooks.md`, sections 4.2 and 4.3, gives.
- **The message buffer** (`Message`): an address and a size in bytes.
- **The custom-key tables**: the mod region's words `unitCustomKeys` and `weaponCustomKeys` (`specs/mods.md`), each the
  address of a table laid out as `specs/units.md` and `specs/weapons.md`, "The custom keys", state, or 0 when there is none.

### Events

None. The runtime records no sim event kind. The effects a script sends are events of the modules that own them
(`specs/hooks.md`, section 4.5).

## 3. State

### 3.1 The arenas

Each mod with at least one script has one arena: a region of the mod region (`specs/mods.md` places it), of the size
the mod's manifest gives as its Lua memory (`lua_memory`, `specs/mods.md`), a multiple of 65536 from 1048576 (1 MiB) to
67108864 (64 MiB), 4194304 (4 MiB) when the manifest gives none. Its place and size are fixed when the mod set is
resolved and never change during the match. It is zero at the start of the match. Its address follows from the mod
region's layout (`specs/mods.md`, section 3.4) alone, so it is the same on every peer, and so are the addresses of the
Lua objects in it, which `tostring` of a table or function and the order `pairs` walks table and function keys depend
on.

The arena holds the mod's whole Lua state: every Lua object, the allocator's own records, and the mod's position in
the runtime's bookkeeping (its index, whether its scripts have loaded, its last error). Its first 64 bytes are its
**header**: word 0 is its in-use mark (below); words 1 to 4 are reserved for the module, what they hold fixed by its
digest (section 5); words 5 to 15 are 0. What the other bytes mean is the
runtime's own; no other module reads or writes an arena, and btm reads only its bytes below the in-use mark, to hash
them (`specs/mods.md`, section 3.5).

**The allocator.** Every allocation of the mod's Lua state is in its arena, and the allocator never grows it. The
arena's **in-use mark**, the 32-bit little-endian word at its offset 0, is the offset from the arena's start of the end of
the highest byte the allocator has ever handed out, its own records included. `Start` sets it to 64, and it is never
more than the arena's size. The allocator takes new memory only by raising the mark, as a program break: it places a
request in a free range below the mark when one fits, and otherwise at the mark, which then becomes the end of the
request. A free never lowers the mark, so the mark never decreases during the match. Everything the runtime keeps in
the arena lies below the mark, and it writes no byte at or past it, so those bytes stay 0, as the region starts them.
A request that fits neither below the mark nor between the mark and the arena's end is refused, and Lua 5.4.9 then
collects garbage in full and tries once more before it raises the error `not enough memory` (section 4.6). Which
address an allocation gets, and so where the mark is, is a function of the sequence of requests and frees alone
(section 5, "What the module's digest fixes").

### 3.2 What the module keeps between calls

Nothing outside the arenas. The module's statics are the same after every call as before it (ABI section 12), and
its stack holds nothing between calls. After a trap (section 4.6), every later call, for any mod, gives the same results
as if the trapped call had never been made: the engine instantiates the module again, so its window (statics and stack,
`specs/mods.md`, section 3.4) is zeroed and its globals and statics are as at instantiation. The arenas are not in the
window but in their own section of the mod region: the instantiation leaves every arena as it is, the other mods'
whole and the trapped mod's as the trap left it (section 4.6).

### 3.3 State it reads

- **Units**, through `g_game`: `Game.units` and the unit pool (`specs/units.md` lays it out), and of a unit record
  (`Unit`, 280 bytes, `kit:layout.json`) its `unitDefIndex`, bits 0 and 1 of `flags`, the movement
  mode (1 on the ground, 2 in the air; `specs/units.md`), `pos`, `killCount`, and of its three weapon slots bit 1 of the flags and
  `reloadTimer`; and `modelMaxYHigh` of its `UnitDef`. A unit number *k* is the record at `Game.units` + 280 *k*
  (`specs/hooks.md`, section 1).
- **The map**, through `g_game`: `width`, `height`, `seaLevel` and the cells' heights, as `specs/map.md` reads them for
  `GetGroundHeight`.
- **The weapons' names** of `Game.weapons`.
- **The custom-key tables** of section 2, read only, each time a script reads an entry of `UnitDefs` or `WeaponDefs`
  (section 4.7).
- **The mod's settings words**, through `g_modRegion` and the mod's entry of the mod table (`specs/mods.md`, sections
  3.4 and 4.7), read only.
- **Stores**, any mod's, at the address `hooks.Store` gives.

### 3.4 Saves and the sync hash

- **Saves** keep every arena whole, byte for byte, and a load puts it back at the same address, which the mod set
  fixes. So a loaded game keeps every script's data and the order `pairs` walks every table. The module's window is not
  saved.
- **The sync hash**, computed on the sync ticks (tick 0, tick 1 and every multiple of 30) and the tick a match ends
  on, covers the mod-set digest, the hook state records and the latest digest of every store and arena, and hashes
  nothing more. Every store's and arena's digest is made once at the end of the match load, after the `Start` and
  `Load` calls, so tick 0's hash covers what they built. After that, a store's digest is made again at the end of the
  first tick that is not a sync tick after a `StoreWrite` to it; each arena of a mod that is not dropped is hashed
  again once in every 30 ticks, mod *i* at the ticks *t* other than tick 1 with *t* mod 30 = 1 + (*i* mod 29), from its
  start up to its in-use mark (`specs/mods.md`, sections 3.5 and 5.3). A Lua state changes only through its mod's
  calls, and what those change outside the arena (answers, sent effects, store writes, draws and drops) reaches the hook
  state records or the stores. A script keeps the match state it owns in its store (`Store.save`, section 4.7), so a
  difference there is found at most 30 ticks after it happens, and one in an arena at most 58 (60 for a change at tick
  0 or 1).

## 4. Behaviour

Within one call, only the order of import calls is observable, and what the call leaves in the arena, the hook
buffer's `out` words and the stores. The bytes of an arena are compared at the end of the call.

### 4.1 `Start(arena, size)`

Makes the mod's Lua state in the arena, in this order:

1. The arena's header is written, its in-use mark 64, the allocator is set up over the bytes from 64 to *size*, and a
   new Lua state is made in it.
2. The libraries of section 4.5 are opened, and the names it removes are removed.
3. `hooks.Self()` gives the mod's index, which becomes `Mod.index`.
4. `math.random` is seeded: two calls of `hooks.Random()` give *d1* and *d2*, and the state is seeded as
   `math.randomseed(d1, d2)` seeds it, each draw read as a signed 32-bit value.
5. The globals of section 4.7 are made: `UnitDefs` and `WeaponDefs`, which read the custom-key tables when used, `Unit`,
   `Weapon`, `Store` and `Mod`.

The imports, in order: `hooks.Self`, `hooks.Random`, `hooks.Random`.

| Outcome | Result |
| --- | --- |
| every step done | 0 |
| a step needs more memory than the arena has | 1; the mod is dropped (`specs/hooks.md`, section 4.6), and its scripts are not loaded |

### 4.2 `Load(arena, script, name, nameLength, text, length)`

Compiles the text as a Lua chunk, in text mode only, with the chunk name `@` followed by the script's name (so messages
start `<name>:<line>:`), and runs it once with no arguments, on the mod's main thread, with the instruction limit of
a load (section 4.4). While it runs, `Mod.on` registers handlers for this script's number.

| Outcome | Result |
| --- | --- |
| the chunk compiles and runs to its end | 0 |
| the text is a binary chunk (its first byte is 0x1b), or it does not compile, or running it raises an error it does not catch, or reaches its instruction limit | 1; the error becomes the mod's last error, the mod is dropped, and its later scripts are not loaded |
| the mod has been dropped already | 1, and nothing runs |

What a chunk does before its error stays in the arena: globals it set, handlers it registered and store writes. A
dropped mod's handlers are never called (`specs/hooks.md`, section 4.6).

### 4.3 `Event`, `Allow` and `Value`

Each runs one handler: the function that script number *script* of the mod registered for the hook *hook* (section
4.7, `Mod.on`). It is called on the mod's main thread, from outside any Lua function, as `lua_pcall` from C calls it,
with the instruction limit of a handler call (section 4.4).

**The arguments** the function receives, in order:

1. The hook's *F* fixed words (`specs/hooks.md`, section 4.9), each a Lua integer: the signed 32-bit word.
2. For a batched hook (*I* at least 1): `items`, a new table of `count` entries at keys 1 to `count`, entry *i*
   the item *i*: a Lua integer when *I* is 1, a table of its *I* words at keys 1 to *I* otherwise. A hook with *I* = 0
   passes no `items`.
3. For Allow and Value, the answers so far, from `current`: for a hook with *I* = 0 one Lua integer, otherwise a new
   table of `count` integers at keys 1 to `count`. Allow's words are 1 allowed, 0 refused, 2 refused and
   overrulable; Value's are signed 32-bit values. Event passes nothing here.

**The answer** is the function's first result. The runtime writes `out` from it:

| Kind | Hook with *I* = 0 | Batched hook |
| --- | --- | --- |
| Event | ignored | ignored |
| Allow | `nil` (or no result): 0, no opinion; `true`: 1, yes; `false`: 2, no | `nil`: no opinion on every item; a table: item *i*'s word from the value at key *i*, as the cell to the left |
| Value | `nil`: the word keeps its value; a number: the word becomes it | `nil`: every word keeps its value; a table: item *i*'s word from the value at key *i*, as the cell to the left |

A number given for a Value word must be an integer from −2147483648 to 2147483647, or a float whose value is one;
the word becomes that value's 32 bits. In a table, keys other than 1 to `count` are ignored. An answer table is read
raw (`rawget`), with no metamethod: an `__index` doesn't supply a missing key.

**The result:**

| Outcome | `out` | Result |
| --- | --- | --- |
| the function returns, and its answer has only the values above | written as above | 0: the handler succeeds |
| the answer has any other value (a string, a Value number with no 32-bit integer value, an Allow value other than `true`, `false`, `nil`, a first result that is neither `nil` nor a table for a batched hook) | unchanged | 1: the handler fails |
| the function raises an error it does not catch, or reaches its instruction limit | unchanged | 1: the handler fails, and the error becomes the mod's last error |
| the mod has been dropped, or the script registered no function for the hook | unchanged | 1: the handler fails |
| the export called is not the one of the hook's kind (`Event` for an Event hook, and so on) | unchanged | 1: the handler fails, and nothing runs |

A handler that fails gives no opinion and no value, and the effects it sent are discarded (`specs/hooks.md`, section
4.3). What it did to its Lua state and its store stays. The mod runs on.

### 4.4 Limits

**The instruction limit.** Lua counts the instructions each thread runs, as Lua 5.4.9's count hook counts them
(`lua_sethook` with `LUA_MASKCOUNT`). Every thread of every mod has a count hook of period 1000; a coroutine takes
its creator's hook and starts a fresh period when it is made, and a thread's partial period carries over from one call
to the next. Each call of `Load`, `Event`, `Allow` and `Value` has a tally, 0 when it starts, and every firing of
the hook in any thread of the mod during the call adds 1. The firing that brings the tally to the call's limit raises
the error `instruction limit reached` (that string, with no position), and so does every later firing in the same call:

| Call | Limit (firings) | About this many instructions |
| --- | ---: | ---: |
| `Load` | 10000 | 10,000,000 |
| `Event`, `Allow`, `Value` | 1000 | 1,000,000 |

A script that catches the error with `pcall` runs on at most to the next firing (Q1). Instructions run inside C
functions (a `string.rep`, a pattern match, the sort's own loop) are not Lua instructions and are not counted;
fuel bounds them.

**Memory.** A mod's Lua state never uses more than its arena (section 3.1). When the allocator refuses, Lua 5.4.9
raises the error `not enough memory` after one full collection, which a script can catch.

**Fuel.** Before each call of the module the engine sets its fuel, through `__fuel_set`, to 1100000000 for `Start`
and `Load` and to 110000000 for the other exports. Fuel is a backstop for work the instruction limit doesn't count, not
a bound a script within its limit always stays under: code heavy in C functions can run out of fuel before the
instruction limit. In the runtime's measurements, within a handler call's 1,000,000 instructions, `table.unpack(t, 1,
200)` in a loop burnt 61,000,000 of the 110,000,000 and string concatenation 51,000,000. Running out is a trap, and the
mod is dropped as for any trap (section 4.6).

**The C stack.** `LUAI_MAXCCALLS` is 100: nested C calls and nested syntax in a chunk raise the error `C stack overflow`
past it, as Lua 5.4.9 does, well before the runtime's frame limit (section 5). The Lua stack's limit is Lua's default,
1000000 slots, past which Lua raises `stack overflow`. A deep recursion may run out of its arena first, since even a
64 MiB arena runs out before 1000000 slots of simple recursion: either error, `not enough memory` or `stack overflow`,
may come first, and a script can catch both.

### 4.5 The libraries

A script gets these, as the Lua manual, chapter 6, defines them:

| Library | What it has |
| --- | --- |
| basic | every function of section 6.1 but `dofile`, `loadfile`, `print` and `warn`, which are `nil`; `load` loads text chunks only (below) |
| `coroutine` | all of section 6.2 |
| `table` | all of section 6.6 |
| `string` | all of section 6.4 |
| `math` | all of section 6.7; `math.randomseed` as below |
| `utf8` | all of section 6.5 |

There is no `io`, `os`, `package` (so no `require`) or `debug` library. Every script in this version is synced.

**Synced and unsynced.** A synced script runs here, in its mod's arena in the mod region, may answer hooks, send
effects and write its mod's store, and is saved and hashed as section 3.4 says. An unsynced part (`specs/mods.md`,
section 4.16) would run in a Lua state of its own on one client, outside the mod region and the match state, never
hashed or saved, answering no hook, with no `Send` or `StoreWrite`, and acting on the match only through the player's
input. This runtime runs no unsynced part: running them, client mods included, is a later version, the issue "Mods:
Unsynced Lua and client mods", under the rules of `specs/mods.md`, section 4.16.

- **`load`** treats its *mode* argument as `"t"` whatever it is given: a binary chunk gives `nil` and the message
  `attempt to load a binary chunk (mode is 't')`.
- **`math.randomseed()`** with no argument seeds as `math.randomseed(d1, d2)`, where *d1* and *d2* are two fresh
  `hooks.Random()` draws, signed; with arguments it is Lua's. `math.random` is Lua 5.4.9's generator, whose state is in
  the arena; nothing else seeds it.
- No seed and no value a script can see is taken from an address, a clock or the host: the string-hash seed is a
  constant (section 5) and `math.random` is seeded only from `hooks.Random` (sections 4.1 and 4.5). What does follow
  from addresses (section 5, "What the module's digest fixes") is the same on every peer, because the arenas are (section
  3.1).
- `collectgarbage` keeps every option of section 6.1; `"count"` counts the bytes of the mod's own state.
- `_VERSION` is `"Lua 5.4"`.

### 4.6 Traps and dropped mods

A trap while the module runs a call for a mod (fuel run out, a fault, a full stack, an import's refusal) ends the call.
The engine then drops that mod for the rest of the match, on every machine at the same call (`specs/hooks.md`, section
4.6): the handler fails, the hook takes the answer it would have had without that handler, and none of the mod's
handlers is called again. Its arena is left as the trap left it, and is saved as it is (section 3.4). A trap drops only
the mod whose call was running; the runtime goes on running the other mods' handlers (section 3.2). A trap here never
ends the match.

### 4.7 The script API

Globals that `Start` makes, beside the libraries. They are ordinary Lua values in the mod's own state: a script may
change them, and changes only its own copy.

**`UnitDefs`** and **`WeaponDefs`**: readers of the custom-key tables as they are when a script reads them.
`UnitDefs[k]`, for a unit type *k* from 0 below the unit custom-key table's count (`unitDefCount`), and
`WeaponDefs[i]`, for a weapon ID *i* from 0 to 255, give a new table each time they are read, with one field, `custom`:
a new table that maps each custom key's name to its value, both Lua strings, as the type's or weapon's custom-key
list holds them at that moment (names in lower case, values as text, `specs/units.md` and `specs/weapons.md`, "The custom
keys"). The lists don't change after the match load: a reload of a unit type keeps them (`specs/units.md`, K8). A type or
weapon with no list has an empty `custom`; any other key, and every key when the table's word is 0, gives `nil`. `UnitDefs`
and `WeaponDefs` themselves are empty tables whose metatables give these entries, so `pairs` and `#` see none; a key a
script sets in one is its own, and hides the entry.
Values are never read as numbers: `WeaponDefs[i].custom.nottoair` is `"1"` for `nottoair=1;` and a script uses
`tonumber` itself.

**`Unit`**, readers of the unit pool as it is when the function is called (`specs/hooks.md`, section 4.9, "Up to
date"). *u* is a unit number:

| Function | Result |
| --- | --- |
| `Unit.type(u)` | the record's `unitDefIndex` as an integer, or `nil` when it is 0 (the slot holds no unit) |
| `Unit.flying(u)` | `true` when the slot holds a unit whose movement mode (`flags` AND 3) is 2, `false` when it holds another unit, `nil` when it holds none |
| `Unit.kills(u)` | its `killCount` as an integer |
| `Unit.height(u)` | the whole part of its *y* |
| `Unit.submerged(u)` | `true` when the whole part of its *y* plus its definition's `modelMaxYHigh` is at or below `Game.seaLevel`, else `false` |
| `Unit.ground(u)` | the ground's height at its position, as map's `GetGroundHeight` gives it (`specs/map.md`); `nil` where that gives −1, off the map |
| `Unit.overwater(u)` | `true` when `Unit.ground(u)` is below `Game.seaLevel`, else `false`; `nil` off the map |
| `Unit.reload(u, slot)` | the ticks left of the reload of its weapon slot *slot* (0 to 2), 0 when ready; `nil` when the slot has no weapon. Another *slot* raises the error `bad weapon slot` |

| `Unit.position(u)` | three integers: the whole parts of its *x*, *y* and *z* |
| `Unit.heading(u)` | its `heading`, 0 to 65535 |
| `Unit.player(u)` | its `playerIndex` |
| `Unit.health(u)` | two integers: its `health`, read signed, and its definition's `maxHealth` |
| `Unit.finished(u)` | `true` when its `buildLeft` is 0.0, else `false` |

Each gives one `nil` when the slot of the unit pool holds no unit, and raises the error `bad unit number` when *u* is not an integer, or
is not a slot of the unit pool. Three more take no unit number:

| Function | Result |
| --- | --- |
| `Unit.all([player])` | a new table of the unit numbers of the slots that hold a unit, in increasing order, from key 1; with *player*, only those whose `playerIndex` is *player* |
| `Unit.typeName(k)` | the `unitname` of unit type *k*, as `"ARMCOM"`; `nil` when *k* is not from 1 to `Game.unitDefCount` − 1 |
| `Unit.findType(name)` | the unit type whose `unitname` is the string *name*, in any case, or `nil` when there is none |

**`Weapon`**: `Weapon.find(name)` gives the ID of the weapon whose name is the string *name*, as weapons'
`FindWeaponByName` finds it (`specs/weapons.md`), or `nil` when there is none. `Weapon.name(i)` gives the name of weapon ID
*i*, or `nil` when it has none or *i* is not from 0 to 255.

**`Game`** and **`Player`**, readers of the match as it is when the function is called:

| Function | Result |
| --- | --- |
| `Game.tick()` | `Game.ticks` |
| `Game.size()` | two integers, the map's width and height in the units of `Unit.position`: 16 times `Game.width` and `Game.height` |
| `Game.sea()` | `Game.seaLevel` |
| `Player.energy(p)`, `Player.metal(p)` | two floats: what player *p* has of the resource, and its capacity; one `nil` when *p* is not an active player, 0 to 9 |

**`Store`**, the stores of `specs/hooks.md`, section 4.8, as Lua strings of bytes (`string.pack` and
`string.unpack` read and write numbers in them):

| Function | Result |
| --- | --- |
| `Store.size([mod])` | `hooks.StoreSize(mod)`; *mod* is `Mod.index` when absent |
| `Store.read(mod, offset, size)` | the *size* bytes of mod *mod*'s store from *offset*, as a string; `nil` when *offset* or *size* is negative or `offset + size` is past `StoreSize(mod)` |
| `Store.write(offset, bytes)` | `hooks.StoreWrite(offset, bytes, #bytes)` on the mod's own store: `true` when it gives 1, `false` when it gives 0 |
| `Store.save(value)` | writes *value*'s store encoding to the mod's own store (below) |
| `Store.load([mod])` | the value whose store encoding is in mod *mod*'s store, *mod* being `Mod.index` when absent (below) |

A non-integer *mod*, *offset* or *size*, or a non-string *bytes*, raises an error.

**Integer arguments.** Where a function of this section takes an integer (a mod, an offset, a size, a unit number, a
subject), it accepts a Lua integer or a float whose value is an integer, and not a string, even one that reads as a
number. An integer outside the 32-bit signed range that is passed on to an import is passed as −1.

**`Store.save(value)`** writes *value*'s **store encoding** at offset 0 of the mod's own store, with one
`hooks.StoreWrite`, and returns `true`. **`Store.load([mod])`** reads the encoding at offset 0 of mod *mod*'s store
(`Mod.index` when absent) and returns a new value equal to the one saved. State of the match that a mod's scripts own
belongs in its store, whose digest is made after each tick that writes it, so a desync in it is found at the next sync
tick or the one after, at most 30 ticks later; the arena is hashed only once in every 30 ticks (section 3.4), so a desync
in it is found up to 58 ticks later. The encoding is observable through `Store.read`, so it is exact:

- The stored bytes are a 32-bit little-endian length *L*, then the *L* bytes of the value's encoding.
- A value's encoding is a tag byte, then: nothing for `nil` (0x00), `false` (0x01) and `true` (0x02); for an integer
  (0x03), its 8 bytes, little-endian two's complement; for a float (0x04), the 8 bytes of its IEEE 754 binary64 bits,
  little-endian, kept exactly (so `-0.0` and a NaN's sign survive); for a string (0x05), its length as a 32-bit
  little-endian integer, then its bytes; for a table (0x06), the number *n* of its keys as a 32-bit little-endian
  integer, then *n* pairs, each the key's encoding and then the value's, in the order of the keys below.
- **The order of keys** is total: `false`, then `true`, then numbers by their mathematical value (an integer and a float
  are never equal keys, since Lua stores a float key of integral value as an integer), then strings compared byte by byte
  as unsigned values, a prefix first. A table's keys and values are read raw (`rawget` and `next`), with no metamethod;
  metatables are not saved.
- A table reached twice that is not an ancestor of itself is encoded twice, and loads as two tables.
- **Errors**, raised by `Store.save` before anything is written: a function, userdata or thread anywhere in the tree; a
  table used as a key; a cycle (a table inside itself); tables nested more than 100 deep; and an encoding whose 4 + *L*
  bytes don't fit in the store (`store full`).
- `Store.load` gives `nil` when the store is smaller than 4 bytes, and when *L* is 0, as in a store never saved to. It raises the error `bad store encoding` when
  4 + *L* is past the store's size, the bytes run out, a tag is unknown, a key is `nil` or a table, the keys of a table
  are not in the order above or repeat, tables are nested more than 100 deep, or bytes are left over after the value: so
only a canonical encoding loads.

**`Mod`**:

| Name | What it is |
| --- | --- |
| `Mod.index` | the mod's index (load order, from 0) |
| `Mod.find(name)` | `hooks.FindMod(name)`: another mod's index, or `nil` for −1 |
| `Mod.on(hook, fn[, filter])` | registers *fn* as the running script's handler for the hook named *hook* (a catalogue name of `specs/hooks.md`, section 4.9, as `"CanTarget"`), with *filter* as its filter (below). Only while a `Load` runs; at any other time, for a name not in the catalogue, for a *fn* that is not a function, for a bad *filter*, or a second time for the same script and hook, it raises an error, which fails the `Load` when the chunk doesn't catch it (section 4.2). The mod's manifest decides which handlers are called (`specs/mods.md`); a registration the manifest does not name is never called |
| `Mod.send(effect)` | `hooks.Send(effect, #effect)` with the string's bytes: the ticket, or `nil` when it gives 0. Only inside a handler call; during a `Load` it raises an error |
| `Mod.outcome(ticket)` | `hooks.Outcome(ticket)`: 1 applied, 0 refused, 2 not yet applied, −1 no such ticket |
| `Mod.setting(n)` | the word of the mod's own setting number *n*, counted from 1 in declaration order (`specs/mods.md`, section 4.7), as an integer: 0 or 1 for a boolean, the integer for an integer, the choice's index from 0 for a choice; `nil` when the mod has no setting *n*. A non-integer *n* raises an error |

**A handler's filter** (`specs/hooks.md`, section 3.5) is the third argument of `Mod.on`:

- left out (`nil`), or `{subjects = {}}`, an explicitly empty list: **no guard**, the handler is called for every
  subject. These two are the only filters that mean every subject;
- `{subjects = {s1, s2, ...}}`: the handler is called only for those subjects. Each is an integer in the hook's range
  (0 to 255 for a weapon ID, 0 to 65535 for a value number or a unit type, 0 to 31 for `GameFrame`'s phase), at most 4096 of them, at keys 1 to *n* with
  no other key. A subject may repeat, and counts once in the set;
- `{key = "name"}`: the handler is called for every subject whose custom-key list holds the key *name* with any value:
  for `CanTarget`, `CanFire`, `CanReachOutOfWater`, `ProjectileLeavesWater` and `WeaponFired`, the weapon's list; for `UnitCreated`,
  `AllowReclaim`, `VeterancyLevel`, `DeathWeapon`, `UnitFinished`, `UnitDestroyed`, `UnitTransfer`, `UnitDamaged` and
  `DamageAmount`, the unit type's list (`specs/units.md` and
  `specs/weapons.md`, "The custom keys"). *name* is 1 to 64 bytes of ASCII letters, digits and `_`, and is compared in
  lower case. A key filter that matches no subject is an empty set: the handler is **never** called for that hook. It is
  not "no guard". The set follows the data, which doesn't change after the match load (`specs/hooks.md`, section 3.5).

A bad *filter* raises an error: a value that is neither `nil` nor a table; a table with both `subjects` and `key`, with
neither, or with another key; `subjects` that is not a table, holds a key other than 1 to *n*, holds a value that is not
an integer, or a subject outside the hook's range, or more than 4096 of them; a `key` that is not a string of the bytes
above; and a `key` on `CobGetValue`, `CobSetValue` or `GameFrame`, whose subject has no custom keys.

### 4.8 `Message(arena, buffer, size)`

Copies the mod's last error text to *buffer*: at most *size* bytes, no NUL. Returns the length of the kept text (at most
1024, below), 0 when there is none. It runs no Lua, calls no metamethod, allocates nothing and writes nothing in the arena.
The host doesn't call it for a mod that a trap dropped, since the trap may have left the arena's bookkeeping half
written: it reports the trap instead (section 4.6).

**The last error text** is made when the error ends a `Load`, `Event`, `Allow` or `Value` call, inside that synced
call, by a fixed rule that runs no Lua code: a string error object gives its bytes; an integer, its decimal digits as
`%lld` writes them; a float, the text `tostring` gives a float (section 5); any other value, metamethods or not,
`(error object is a <type> value)` with *type* the name Lua's `type` gives it. The text is kept in a fixed record of
1024 bytes in the arena's bookkeeping, its first 1024 bytes when it is longer, so making it needs no allocation; each
such error replaces the record.

### 4.9 `Filter(arena, script, hook, out)`

Writes the filter that script number *script* of the mod registered with `Mod.on` for the hook whose id is *hook*
(section 4.7) as bytes 8 on of that handler's filter record (`specs/hooks.md`, section 3.5), *out* being the address of
byte 8: `kind` (0 every subject, 1 listed subjects, 2 a key), `keyLength` (the key's length for kind 2, else 0),
the 64 bytes of `key` (the key in lower case, then 0 bytes; all 0 but for kind 2), and the *R* / 8 bytes of
`subjects`, *R* the hook's range: the listed subjects' bits for kind 1; for kind 2 the bits of every subject whose
custom-key list holds the key, read from the custom-key tables (the weapon table for a hook whose
subject is a weapon ID, the unit table for one whose subject is a unit type), none when the table's word is 0; every bit 0 for kind 0. It returns 0.

When that script registered nothing for that hook, or the mod's `Start` or a `Load` failed (returned 1) without a
trap, it writes nothing and returns 1, and the engine writes `kind` 1 with every `subjects` bit 0, the empty set. The
engine doesn't call `Filter` for a mod that is dropped (its hook state record's `status` is 1, a trap's drop among
them) and writes the empty set itself (`specs/hooks.md`, section 3.5).
It runs no Lua function and makes no import.

## 5. Exactness

**The language and the configuration.** Lua 5.4.9, 64-bit integers (`long long`) and 64-bit floats (`double`),
built for wasm32 (4-byte pointers and `size_t`), with the defaults of Lua's configuration header except these, which a script can
see:

| Setting | Value | What a script sees |
| --- | --- | --- |
| The string-hash seed (`luai_makeseed`) | the constant 0x9e3779b9 | the order `pairs` and `next` walk string keys, the same on every machine and every run |
| `table.sort`'s pivot randomisation (`l_randomizePivot`) | 0 | the same order of comparator calls for the same input, every time |
| The decimal point (`lua_getlocaledecpoint`) | `'.'` | numbers are written and read with `.` |
| String collation (`strcoll`) | `strcmp` | `<` on strings compares bytes as unsigned values, a prefix first |
| `LUAI_MAXCCALLS` | 100 | `C stack overflow` (section 4.4) |
| `LUA_COMPAT_5_3` | not defined | `math` has no `pow`, `ldexp`, `frexp`, `cosh`, `sinh`, `tanh` or `log10`; `__lt` does not stand in for `__le` |
| The C library's locale | `"C"` | the character classes of patterns (`%a`, `%d` and the rest) and `string.upper` and `lower` know ASCII only: a byte from 0x80 to 0xff is in no class and has no case |

**Numbers and text.**

- `tostring` of a float is C's `%.14g`, with `.0` added when the result looks like an integer
  (`LUAI_NUMFFORMAT`); of an integer, `%lld`. `string.format` uses C's conversions. Every decimal conversion is
  correctly rounded, at any precision, and so is every reading of text as a number (`tonumber`, the lexer), hexadecimal
  included. An infinity is written `inf` or `-inf`, a NaN `nan` or `-nan` by its sign bit.
- **NaNs.** Every float operation of the canonical-NaN rule's list (ABI section 3.3) that gives a NaN gives the
  canonical one, 0x7ff8000000000000, whose sign bit is clear; negation, `math.abs` and the like keep or set the sign as
  their bits say. So `tostring(0/0)` is `nan`, `tostring(-(0/0))` is `-nan`, and
  `string.pack("<d", 0/0)` is the bytes 00 00 00 00 00 00 f8 7f (Q2).
- **Maths.** `math.sqrt`, `floor`, `ceil`, `fmod`, `modf`, `abs` and the arithmetic operators are exact as IEEE 754 states.
  `math.sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `exp`, `log` (with its base: `log2` for 2, `log10` for 10, else
  `log(x)/log(b)`) and the `^` operator (C's `pow`) give the results of musl's implementations as wasi-libc, tag
  `wasi-sdk-35`, carries them.
- **`math.random`**: Lua 5.4.9's `xoshiro256**`, seeded as section 4.1 and 4.5 say; the draws of the script
  stream are `specs/hooks.md`, section 4.7.

**What the module's digest fixes.** These are the same on every machine that runs the same module, so a match and its
replay stay in sync, but this spec does not fix them, and a module rebuilt from it may differ, under a new digest
(Q3):

- the addresses of Lua objects, and so `tostring` and `%p` of a table, function, thread or userdata, and the order
  `pairs` and `next` walk keys of those types;
- the addresses of library functions;
- the counts `collectgarbage("count")` gives, when the collector runs, and so the order and timing of `__gc` calls
  and the clearing of weak tables;
- the exact point at which a growing state runs out of its arena, and the in-use mark after each call.

**Build inputs.** A replay names the module by its digest, so these matter for rebuilding it, not for playing a replay:

| Input | Pin |
| --- | --- |
| Lua | the C sources of Lua 5.4.9: btm's git submodule of https://github.com/lua/lua at tag `v5.4.9`, commit 312b9efaa1061c2c4cad08554dbc1351c3270eef, which holds the same source files as the Lua 5.4.9 release. The module leaves out `lua.c`, `luac.c`, `linit.c` and the `io`, `os`, `package` and `debug` libraries, and edits no Lua source file: every setting above is a macro Lua lets a build define |
| libc | wasi-libc, tag `wasi-sdk-35`, or a smaller libc giving the same results for what Lua uses, built with the module flags |
| Tools | clang 22.1.8 and `wasm-tools` 1.262.0 as for every module; Binaryen 133 |

## 6. Quirks

- **Q1.** After the instruction limit is reached, a script that catches the error runs up to 999 more instructions
  before the next firing raises it again; a coroutine's partial period carries over between calls, so the first firing
  of a call may come after fewer than 1000 of its instructions.
- **Q2.** NaNs are canonical, so `tostring(0/0)` is `nan`, where Lua built natively for x86-64 writes `-nan`.
- **Q3.** Some results a script can see are fixed by the module's digest, not by this spec (section 5). A script whose
  synced decisions depend on them still plays in sync, but may play differently under another build of the runtime.
- **Q4.** `LUAI_MAXCCALLS` of 100 also limits how deeply a chunk's syntax nests: a chunk with about a hundred nested
  parentheses does not compile, and the error is `C stack overflow`.

## 7. Examples

No recording of the kit runs Lua. These follow from this spec's definitions; the `pairs` order was computed with Lua
5.4.9 built with section 5's settings.

1. **`nottoair` on `CanTarget`.** A mod's manifest names script 0, `nottoair.lua`, as its handler on `CanTarget`:

   ```lua
   Mod.on("CanTarget", function(shooter, slot, weapon, items, current)
     local def = WeaponDefs[weapon]
     if not def or def.custom.nottoair ~= "1" then return nil end
     local out = {}
     for i = 1, #items do
       if Unit.flying(items[i]) then out[i] = false end
     end
     return out
   end)
   ```

   For the raise of `specs/hooks.md`, section 7, example 1 (shooter 251, slot 0, weapon 16, candidates 2, 3, 4), with
   weapon 16's list holding `nottoair` = `1` and only unit 3's `flags` AND 3 equal to 2, the function gets
   `(251, 0, 16, {2, 3, 4}, {1, 1, 1})`, returns `{nil, false}`, and `Allow` writes `out` 0, 2, 0 and returns 0.
   For a weapon whose `custom` has no `nottoair`, it returns `nil` and `out` stays 0, 0, 0.
2. **A bad answer.** The same function returning `{"no"}` makes `Allow` return 1 with `out` unchanged: the handler fails,
   gives no opinion, and the mod runs on.
3. **The `pairs` order.** `t = {}`, then the four statements `t.alpha = true`, `t.beta = true`, `t.gamma = true` and
   `t.delta = true`, in that order: `pairs(t)` walks `beta`, `delta`, `gamma`, `alpha`, on every machine. (A
   multiple assignment `t.alpha, t.beta, t.gamma, t.delta = ...` assigns from right to left in Lua 5.4.9, so it inserts
   the keys in another order, and the walk differs.)
4. **Numbers.** `tostring(2^63)` is `9.2233720368548e+18`, `tostring(1e100)` is `1e+100`, `tostring(3/2)` is `1.5`,
   `tostring(10//3)` is `3`, `tostring(1/3)` is `0.33333333333333`, and `string.format("%a", 1.0)` is `0x1p+0`.
5. **A binary chunk.** `load(string.dump(function() end), "x", "b")` gives `nil` and
   `attempt to load a binary chunk (mode is 't')`.
6. **The instruction limit.** A handler `function() while true do end end` fails on the 1000th firing of its count hook,
   after about a million instructions, with the mod's last error `instruction limit reached`; the mod runs on. The same loop
   inside a pattern match's C code (no Lua instructions) runs until the call's 110000000 fuel is gone, which traps and
   drops the mod.
7. **A mod's own unit value.** A mod's manifest names a script as its handler on `CobGetValue`, and the script runs
   `Mod.on("CobGetValue", function(u, n) return 7 end, {subjects = {5000}})`. A unit script's GET_UNIT_VALUE of 5000
   calls the function with `(u, 5000, 0, 0, 0, 0, 0)`: the hook's six fixed words (the script's unit number *u*, the
   value number, and the arguments *a* to *d*, all 0 for GET_UNIT_VALUE, `specs/scripts.md`), then the answer so far,
   the engine's 0 (section 4.3). The script pushes 7. With value set 1 on, a GET_UNIT_VALUE of 71 pushes the unit's
   `id` and calls no handler, even one whose list holds 71: a number of a value set that is on is never raised
   (`specs/hooks.md`, `CobGetValue`).

**Not covered:** the runtime is new to btm, so the kit's gate judges none of it. The mods MVP's tests (#199, #196,
"Done when") cover it.

## 8. Kit version

Kit `interfaces-v239` and `reference-traces-v116`, for the kit's names this spec uses: the module ABI and
`kit:layout.json`. The `lua` interface, version 1.0, is btm's own and is not in the kit.
