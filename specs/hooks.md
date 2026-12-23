# hooks

This spec is part of Milestone 3 ("Mods", #1) and of the mods MVP (#251). It is behind the `mods` build
feature: a build without it has no hook, and every module plays as its own spec states (`specs/mods.md`
says what the feature covers). With it, and a mod set that has no handler, the game also plays as the
module specs state: the same traces, the same random draws and one check per unused hook.

## 1. Role

A hook is a point where a module stops at a decision or an event, asks the mods' code, and goes on with the
answer. The engine runs the *handlers* that the resolved mod set (`specs/mods.md`) puts on the hook, in a fixed
order, combines their answers by the hook's kind, and hands the result back to the module. A handler reads
state and answers at once. It changes engine data only by sending effects, which the engine applies, each
checked by the module that owns the data, when the module's run is over. Each mod also has a synced random
stream, a store that other mods can read, and a hook state record, all saved and covered by the sync hash.
This spec defines the hook kinds, how a module raises a hook, how handlers are called and combined, what
they may read and change, errors and limits, and the catalogue of hook points.

Terms used below:

- A **mod set**, **mod** and **load order** are those of `specs/mods.md`. A mod's **index** is its position in the
  load order, from 0.
- A **handler** is one entry of a mod's hook handler list (`specs/mods.md`, the mod manifest): a hook name, the
  part that answers it (a WASM module of the mod, or a Lua script that the Lua runtime runs, `specs/lua.md`), and
  for a WASM module the name of the export. A mod may have several handlers on one hook.
- The **raising module** is the module that raises a hook: a subsystem module, or the engine's native code when it
  runs a subsystem itself (a `blocked` entry, `kit:docs/module-abi.md`, section 4.2). Native code follows the same
  rules: it reads the same hook-active word and calls the same dispatch.
- A **module run** is one outermost slot call: a call the engine makes into a module that is not made while an
  import of another call runs (`specs/engine-core-transition.md`, section 4.3). Slot calls that one module makes
  of another through its imports belong to the run of the outermost one.
- A **unit number** is a unit's slot in the unit pool: the unit at block offset `Game.units` + 280 *k* has unit
  number *k* (280 is the size of `Unit`, `kit:layout.json`). No unit is −1.
- A **hooking build** of a module is its **mods build**: the module's build with btm's `mods` feature, the one that
  runs with a set other than the base set (`specs/mods.md`, section 4.5), which reads `g_modRegion` and raises the
  hooks this spec gives it. At version 1.3 those are targeting, units, scripts, orders, weapons and economy. A module's spec, or this spec's
  catalogue (section 4.9), states each raise.

## 2. Interface

### Kinds of hook

| Kind | The engine's answer | A handler's answer | The result |
| --- | --- | --- | --- |
| Event | none | none | none: the handlers are told that something happened |
| Allow | allowed, refused, or refused and overrulable, per item | per item: no opinion, yes or no | per item: allowed or refused (section 4.4) |
| Value | a 32-bit value per item | per item: a 32-bit value | per item: the value the last handler left (section 4.4) |

A hook is **batched** when one raise carries a list of items, each with its own answer. A hook with no item
words (section 4.9) carries one item, the raise itself.

### The `hooks` import group, version 1.3

The group's major is 1: a module built against it lists `"hooks": 1` in its manifest entry's `majors`, as for any
other group (`kit:docs/module-abi.md`, section 10). Its signatures, as the game manifest's `signatures` table
writes them:

```
"hooks": {
  "Raise": [["int", "linear", "int", "linear"], "int"],
  "Random": [[], "int"],
  "Send": [["linear", "int"], "int"],
  "Outcome": [["int"], "int"],
  "Self": [[], "int"],
  "FindMod": [["linear"], "int"],
  "Store": [["int"], "linear"],
  "StoreSize": [["int"], "int"],
  "StoreWrite": [["int", "linear", "int"], "int"]
}
```

| Import | Who may import it | Used for |
| --- | --- | --- |
| `Raise(hook, args, count, answers)` | a raising module only | raising a hook (section 4.2) |
| `Random()` | a handler module and the Lua runtime | a draw from the calling mod's script stream (section 4.7) |
| `Send(effect, size)` | a handler module and the Lua runtime | sending an effect, applied after the module run (section 4.5) |
| `Outcome(ticket)` | a handler module and the Lua runtime | whether a sent effect was applied (section 4.5) |
| `Self()` | a handler module and the Lua runtime | the calling mod's index |
| `FindMod(name)` | a handler module and the Lua runtime | the index of the mod whose manifest name is the zero-ended text at *name*, or −1 when the mod set has none |
| `Store(mod)` | a handler module and the Lua runtime | the address of mod *mod*'s store, 0 when *mod* is no index or its store has size 0 (section 4.8) |
| `StoreSize(mod)` | a handler module and the Lua runtime | the size of mod *mod*'s store in bytes, 0 when *mod* is no index |
| `StoreWrite(offset, src, size)` | a handler module and the Lua runtime | writing the calling mod's own store (section 4.8) |

An import list is exact (ABI section 9.1), so a module imports only the names it uses. The loader refuses a
handler module, or the Lua runtime, that imports `Raise`, and a raising module that imports any other name of the
group (`manifest`, `kit:docs/module-abi.md`, section 5.2). Every import but `Raise` acts for the mod whose handler is
running. The Lua runtime's `Start` and `Load` calls for a mod at the match load (`specs/lua.md`, sections 4.1 and 4.2)
count as a handler of that mod running for every import but `Send`: `Random`, `Self`, `FindMod`, `Store`, `StoreSize`,
`StoreWrite` and `Outcome` act for the mod being loaded, and `Send` refuses the call there. Called when no handler is
running, each of them refuses the call (a trap with the text of `kit:docs/module-abi.md`, section 13,
`import <name>: no handler is running`).

### A raising module's manifest entry

A hooking build's entry is the module's plain entry with these additions, and nothing else:

- `majors` has `"hooks": 1`.
- `imports` has `"hooks": {"Raise": [["int", "linear", "int", "linear"], "int"]}`.
- `data` has two more words after the module's others: `g_modRegion`, the mod region's start (`specs/mods.md`,
  section 3.1), then `g_hookWords`, the address of hook-active word 0 (section 3.1). The engine writes them before
  each slot call, as it writes the other data words (ABI section 8.2).
- `raises`: the names of the hooks the module raises, in catalogue order (section 4.9). The resolver uses it in
  section 4.10.
- `fuel_budget` and `size_budget` may be larger.

### A handler module's manifest entry

A mod's WASM module that answers hooks is a **relocatable** module of the resolved module set: one file works at any
window. It is built position-independent, as `wasm-ld --experimental-pic -shared` leaves it, without bulk memory, and
imports `env.__memory_base`, an immutable `i32` that the engine sets to its window's address (`specs/mods.md`,
section 3.4). It may also import:

- `env.__stack_pointer`, a mutable `i32`, which the engine sets to the window's end before every call of the module
  (each handler call and each relocation call below), so a trap that leaves it lowered costs nothing later;
- `env.__table_base`, an immutable `i32`, which is 0;
- `env.__indirect_function_table`, a `funcref` table of at most 1024 slots, which the engine creates for this module
  alone and never shares;
- `GOT.mem.<word>` for any of its data words: an `i32` holding that word's address.

Its data words are exported `i32` globals whose values are offsets in its window; the engine writes each word at
`__memory_base` plus its offset. If it exports `__wasm_apply_data_relocs` or `__wasm_call_ctors` (no arguments, no
result), the engine calls them, in that order, once, after instantiation and before any handler, with the module's
fuel set to its `fuel_budget`; a trap there refuses the set, with the line
`mods: <mod>: module <part> traps in <export>: <trap>`. A module may define its own table instead of importing one;
either way its table is its own, never the shared one, so an indirect call reaches only its own functions, never a
base module's, and a handler changes engine data only through `Send` (section 4.5). It has no `data_base` and no
`table_base` in any manifest. It keeps the module ABI: metered by fuel rule version 1, exporting `__fuel_set` and
`__fuel_get`, and keeping the canonical-NaN rule, version 1, which the loader judges as for every module
(`specs/engine-core.md`, section 4.9). Its entry:

- `exports`: the exports its mod's handler list names, in the order they are first named there.
- `data`: `g_game`, `g_simGlobals`, `g_extTdf`, `g_blockBase`, as every module (ABI section 8.2), then `g_modRegion`,
  the mod region's start (`specs/mods.md`, section 3.1), through which it reads its mod's settings words in the mod
  table's entry at its index (`specs/mods.md`, sections 3.4 and 4.7).
- `majors`: `"hooks": 1`.
- `imports`: names of the `hooks` group other than `Raise`, and nothing else. A handler module imports no
  `services` name and no interface group.
- `fuel_budget`: the fuel of one handler call (section 4.6), from 1 to 2147483647. It is required.
- `publishes`: none. A handler module sends through `hooks.Send`, never `services.Emit`.

Each handler export has the kinds `[["int", "linear", "int", "linear", "linear"], "int"]`:
`handler(hook, args, count, current, out)` (section 4.3).

The loader refuses a handler module (`specs/mods.md`, section 4.14) that, checked in this order:

1. doesn't import `env.__memory_base`, with the line
   `mods: <mod>: module <part> doesn't import env.__memory_base, so it isn't relocatable`;
2. has an export other than its handler exports, `__fuel_set`, `__fuel_get`, `__wasm_apply_data_relocs`,
   `__wasm_call_ctors` and its data words;
3. has a data word other than the five above, or one whose offset + 4 doesn't lie within its window;
4. has an import other than the shared memory, the relocation imports above (a table import of more than 1024 slots
   is refused) and the `hooks` names its entry lists;
5. has a data segment that is passive, or whose offset is not `__memory_base` or `__memory_base` plus a constant, or
   that doesn't lie wholly inside its window measured from `__memory_base`; or an element segment that targets a table
   other than its own, whose offset is not a constant or `__table_base` plus a constant, or that runs past the
   table's size;
6. has a `memory.grow`; a table write (`table.set`, `table.grow`, `table.fill`, `table.copy` or `table.init`); a
   start function; or a mutable global it defines other than its fuel counter, since the engine can neither reset nor
   save such a global, so state outside the window and the stores would persist across matches and escape saves;
7. has fuel metering other than rule version 1's (ABI section 11): `__fuel_get` and `__fuel_set` must be exactly a
   read and a write of one mutable `i64` global that the module defines; every other function must take the rule's
   step at its entry and at the top of every loop; and no other instruction may write that global.

But for item 1, the line names the mod, the part and the first such item: `mods: <mod>: module <part> has <item>, which
its entry doesn't allow`, where *item* is `export <name>`, `data word <name>`, `import <module>.<name>`, `data segment
<index>`, `element segment <index>`, `memory.grow in function <index>`, `mutable global <index>`, `table write in function <index>`, `a start
function`, or `fuel metering in function <index>`, function indices counted as the module's function index space
counts them. The `__wasm_apply_data_relocs` and `__wasm_call_ctors` calls come after these checks.

### Events

None. No sim event kind is recorded by the hook dispatch. A handler's effects are events of the modules that
own them (section 4.5), and those modules record whatever their specs say.

### Fuel and NaNs

The dispatch is the engine's and burns no module fuel. A raising module's `Raise` call is an import, so the
raising module burns nothing for the handlers' work; building the argument list burns its own fuel by rule
version 1. Handler fuel is section 4.6. Every module this spec names keeps the canonical-NaN rule, version 1
(`specs/TEMPLATE.md`, section 2, "NaNs").

## 3. State

### 3.1 The hook-active words

The hook-active words are 32-bit little-endian words in the mod region (`specs/mods.md`), fixed when the mod set
is resolved and never written during a match:

| Word | Value |
| --- | --- |
| 0 | the number *N* of hook ids of the `hooks` version the engine implements: 19 at version 1.3 |
| *h*, for 1 ≤ *h* ≤ *N* | the number of handlers, over every mod of the set, on the hook whose id is *h* (section 4.9); 0 when it has none |
| *N* + *h*, for 1 ≤ *h* ≤ *N* | the address of hook *h*'s interest bitset (section 3.5), or 0 when word *h* is 0 |

A hook is **unused** when its word is 0. The words keep their values when a mod is dropped (section 4.6). With a mod
set that has no handler, *N* is still 19 and every other word is 0. Words *N* + 1 to 2*N* are written when the
region is laid out, and the bitsets they point at as section 3.5 says. Their values follow from the mod set alone,
which the mod-set digest covers; whether the sync hash reads them as well is `specs/mods.md`'s.

### 3.2 A mod's hook state record

Each mod of the set has one hook state record, 1048 bytes, in the mod region (`specs/mods.md` places it), zero
at the start of a match except as stated:

| Bytes | Field | Type | Meaning |
| --- | --- | --- | --- |
| 0 to 3 | `status` | unsigned 32-bit | 0 while the mod runs; 1 once it is dropped (section 4.6) |
| 4 to 7 | `sent` | unsigned 32-bit | the number of tickets issued in the match (section 4.5) |
| 8 to 15 | `stream` | unsigned 64-bit | the mod's script stream (section 4.7); set at the match load |
| 16 to 19 | `tickFirst` | unsigned 32-bit | `sent` as it was when the current tick began |
| 20 to 23 | `storeMarked` | unsigned 32-bit | 1 when `StoreWrite` has written the mod's store since its store digest was last made, else 0 (`specs/mods.md`, section 3.5) |
| 24 to 1047 | `outcomes` | 1024 bytes | ticket *t*'s outcome at byte 24 + (*t* − 1) mod 1024: 0 refused, 1 applied, 2 waiting |

### 3.3 A mod's store

Each mod has a store of the size its manifest gives (`specs/mods.md`), from 0 to 1048576 bytes, in the mod region,
zero at the start of a match. Only the mod's own handlers write it (section 4.8).

### 3.4 What is kept between ticks

The hook-active words, every mod's hook state record and store, and the state the Lua runtime keeps for each mod
(`specs/lua.md`). The records, the stores and the Lua state affect the simulation, so saved games cover all three.
The sync hash, on the sync ticks, covers the records, the stores' digests, made again after a tick that wrote them,
and each mod's Lua arena's digest, which changes only through its mod's calls and is made again once in every 30 ticks,
the mods taking turns (`specs/mods.md`, section 3.5, places them and gives the hash and save). Nothing else of the dispatch lasts past a
module run: the hook buffer (section 4.3) and the queue of sent effects (section 4.5) are empty when each module
run ends. A handler module keeps nothing of its own between calls: its statics are checked as every module's
are (ABI section 12).

### 3.5 Subjects and filters

Each hook has a **subject**, one of its fixed words (section 4.9), with a **range** of 0 to *R* − 1:

| Hook | Subject | *R* |
| --- | --- | --- |
| `CanTarget` | the weapon's ID, fixed word 3 | 256 |
| `CobGetValue` | the value number, fixed word 2 | 65536 |
| `CobSetValue` | the value number, fixed word 2 | 65536 |
| `UnitCreated` | the new unit's type, its `unitDefIndex`, fixed word 2 | 65536 |
| `AllowReclaim` | the reclaiming unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `CanFire` | the weapon's ID, fixed word 3 | 256 |
| `CanReachOutOfWater` | the weapon's ID, fixed word 3 | 256 |
| `ProjectileLeavesWater` | the weapon's ID, fixed word 2 | 256 |
| `VeterancyLevel` | the unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `DeathWeapon` | the dying unit's type, its `unitDefIndex`, fixed word 4 | 65536 |
| `GameFrame` | the tick's phase, fixed word 2; it is never 30 or 31 | 32 |
| `UnitFinished`, `UnitDestroyed`, `UnitTransfer`, `UnitDamaged`, `DamageAmount` | the unit's type, its `unitDefIndex`, fixed word 2 | 65536 |
| `WeaponFired` | the weapon's ID, fixed word 3 | 256 |
| `WeaponSlotsForOrder` | the unit's type, its `unitDefIndex`, fixed word 3 | 65536 |
| `ResourceIncome` | the player's number, fixed word 1 | 32 |

A subject below 0 or at or above *R* is **out of range**.

A handler's **filter** is the set of subjects it is called for:

- **every subject**, when the handler gives no filter or a list of subjects that is empty: no guard;
- **the listed subjects**, when it gives a list that is not empty, each in the hook's range;
- **a key**, for a hook whose subject is a weapon ID or a unit type: every subject whose custom-key list holds that key,
  whatever its value (`specs/units.md` and `specs/weapons.md`, "The custom keys"). This set may be empty, and then the
  handler is never called: an empty key filter is not "no guard".

An out-of-range subject is in a filter of every subject and in no other. A WASM handler's filter is the `filter` of its
handler object (`specs/mods.md`, the mod manifest), and a Lua handler's is the one its script registers (`specs/lua.md`,
`Mod.on`).

**The handler filters** keep every handler's filter, one record per handler in the hook handler order (`specs/mods.md`
places them in the mod region, section id 19), each at a multiple of 64:

| Bytes | Field | Meaning |
| --- | --- | --- |
| 0 to 3 | `hook` | the hook's id |
| 4 to 7 | `mod` | the handler's mod's index |
| 8 to 11 | `kind` | 0 every subject, 1 the subjects whose bits are set (none, for an empty set), 2 a key |
| 12 to 15 | `keyLength` | the key's length in bytes for kind 2, else 0 |
| 16 to 79 | `key` | the key, in lower case as custom-key names are, then 0 bytes |
| 80 on | `subjects` | *R* / 8 bytes: subject *s* is in the filter when bit *s* mod 8 of byte 80 + *s* div 8 is 1; every bit 0 for kind 0 |

**The interest bitsets** (`specs/mods.md` places them, section id 18) hold, for each hook that has at least one
handler, in increasing order of id, *R* / 8 bytes at a multiple of 64: bit *s* mod 8 of byte *s* div 8 is 1 when *s* is
in the filter of any handler on the hook, of any mod. Hook-active word *N* + *h* is the address of hook *h*'s bitset,
or 0 when the hook has no handler (section 3.1).

Both are written by the engine at the **mods' load point** of the match load: after row 13 of the load's table in
`specs/engine-play.md`, section 4.3, and before row 14, the start units. That is after the load slots that write the
custom keys (`weapons.LoadWeaponTypes` in row 5 and `units.LoadUnitTypes` in row 7), and no row before it reaches a
hook point. When the set has the Lua module, the Lua runtime's `Start` and `Load` calls (`specs/lua.md`) run there
first, and both are written after the last of them. The engine writes bytes 0 to 7 of every record and the whole
record of each WASM handler. For each Lua handler of the manifest whose mod is not dropped (its hook state record's `status` is 0), in the hook
handler order, it calls the Lua runtime's `Filter` export (`specs/lua.md`), which writes the record's bytes 8 on, filling a key filter's subject bits from
the custom-key tables, and returns 0; when `Filter` returns 1 it has written nothing, and the engine writes `kind` 1
with every `subjects` bit 0 (below). For a Lua handler of a dropped mod (`status` 1) it doesn't call `Filter`, and
writes `kind` 1 with every `subjects` bit 0 itself. The bitsets are written last, from the records. So the units the match load creates, the start units of row 14
and a mission's units of row 16, raise `UnitCreated` as a unit created during a tick does. Custom keys don't change after the match load, a reload of a unit type included (`specs/units.md`, K8), so neither do
the handler filters and the interest bitsets. A dropped mod's handlers stay in them, as in the hook-active words. They follow from the
resolved set and the game's data, so the sync hash doesn't read them (`specs/mods.md`, section 3.5).

A Lua handler of the manifest whose script never registers it with `Mod.on` (the script doesn't, or stops at an error
before it does), for which `Filter` returns 1, and a Lua handler of a dropped mod, for which the engine doesn't call
`Filter`, have the empty set as their filter: each one's record has
`kind` 1 with every `subjects` bit 0, it adds no bit to the hook's bitset, and it is never called.

## 4. Behaviour

Within one module run only the order of import calls, handler calls and the deliveries of sent effects is
observable. A raise makes the order of a module's block writes observable to handlers: each hook point says which
writes of the raising call are made before the raise (section 4.9), and no other write of that call is.

### 4.1 The module's test before a raise

At each hook point a hooking build reads the hook-active word of the hook's id *h*, at `g_hookWords` + 4 × *h*. When
it is 0 it does nothing more for the hook. Otherwise it takes the raise's subject *s* (section 3.5) and, when *s* is
in range, reads bit *s* mod 8 of the byte at the address in word *N* + *h* (`g_hookWords` + 4 × (*N* + *h*), *N* being
word 0) plus *s* div 8; when that bit is 0 it does nothing more for the hook either. Doing nothing more means it builds
no argument list, calls no import and makes no other read, write or draw for the hook, and goes on with the engine's
answer. Only when the word is not 0 and the subject's bit is 1, or the subject is out of range, does it call
`hooks.Raise`.

### 4.2 `Raise(hook, args, count, answers)`

The arguments, all in the raising module's memory:

- `hook`: the hook id (section 4.9).
- `args`: the address of the argument list, 32-bit little-endian words: the hook's *F* fixed words, then `count`
  items of *I* words each, in the order the catalogue gives (section 4.9). For a hook with *I* = 0, `count` is 1.
- `count`: the number of items, from 0 to 8192.
- `answers`: for an Allow or Value hook, the address of `count` 32-bit little-endian answer words, which the raising
  module fills with the engine's answer before the call: for Allow, 1 allowed, 0 refused, 2 refused and
  overrulable; for Value, the engine's value. For an Event hook it is not read and may be 0.

The result, and what is written:

| Case | Handlers called | Written | Result |
| --- | --- | --- | --- |
| `hook` is not 1 to *N*, or is not in the module's `raises`, or `count` is outside 0 to 8192, or is not 1 for a hook with *I* = 0, or an Allow answer word is not 0, 1 or 2, or `args` or `answers` runs past the module memory | none | nothing | the import refuses the call (a trap, `import hooks.Raise: ` and the cause) |
| `count` is 0 | none | nothing | 0 |
| otherwise | the hook's handlers that are not of a dropped mod and whose filter holds the raise's subject (section 3.5), in order (section 4.3) | for Allow and Value, each answer word becomes the item's result (section 4.4): for Allow, 1 allowed or 0 refused; for Event, nothing | the number of items whose result differs from the engine's answer, an overrulable refusal (2) that stays refused counting as unchanged; 0 for Event |

`Raise` reads the argument list and the answer words once, when it is called, and writes the answer words once,
after the last handler; the effects the handlers sent are applied after the module run (section 4.5), not before
`Raise` returns. `Raise` draws from no random stream and records no sim event. A raising module takes each item's
result from its answer word as `Raise` wrote it back, never from `Raise`'s result, which only counts the items that
changed.

### 4.3 Calling the handlers

The handlers of a hook run in the load order of their mods, and those of one mod in the order of its handler list.
WASM and Lua handlers are called alike, from the same list. A handler of a dropped mod is skipped, and so is a handler
whose filter doesn't hold the raise's subject (section 3.5, read from the handler filters).

Before the first handler, the engine copies the argument list into the **hook buffer**: the 126976 bytes from address
69632 to 196607, after the zero area at 65536 and before the first module window, wind_meteors' at its `data_base` 196608 in `kit:wasm/modules.json` (`specs/mods.md`, section 3.1), which the engine owns and no module writes but
through a handler's `out`. It holds the largest raise of version 1.0, 98328 bytes for 8192 items with its `current`
and `out`. The raising module's own `args` and `answers` stay in its memory (section 4.2). For each handler it then fills two arrays of `count` words in the hook buffer:

- `current`: each item's answer so far (section 4.4): for Allow, 1 allowed, 0 refused, 2 refused and overrulable;
  for Value, the value so far.
- `out`: for Allow, every word 0; for Value, a copy of `current`.

A WASM handler is the call `handler(hook, args, count, current, out)` of its export, with the addresses in the
hook buffer, and a Lua handler is the Lua runtime's entry for the hook's kind with the same five values and the
handler's mod and script (`specs/lua.md`). For an Event hook `current` and `out` are 0. The handler reads
`args` and `current` and writes its answers to `out`:

- Allow: per item 0 no opinion, 1 yes, 2 no.
- Value: per item the value it gives; a word left as it is keeps the value.

The handler **succeeds** when it returns 0, and for Allow every word of `out` is 0, 1 or 2. Otherwise it
**fails**. Section 4.6 gives every other way a handler fails. A handler that fails gives no opinion and no value
on any item of the raise, and every effect it sent during the call is discarded (section 4.5). Writes it made to
its own store during the call stay.

### 4.4 Combining the answers

**Allow.** Each item's answer starts as the engine's: allowed, refused, or refused and overrulable. Each handler
that succeeds then changes it, item by item:

| Answer so far | No opinion | Yes | No |
| --- | --- | --- | --- |
| allowed | allowed | allowed | refused |
| refused and overrulable | refused and overrulable | allowed | refused |
| refused | refused | refused | refused |

So the hook receives the engine's answer, no opinion keeps it, a yes overrules a refusal that the hook marks
overrulable, and a no from any handler refuses whatever the others say: once a handler says no, the answer is
refused, which no later yes changes. A refusal the raising module marks 0 is never overruled. The item's result is
allowed when its answer after the last handler is allowed, and refused otherwise.

**Value.** Each item's value starts as the engine's. After each handler that succeeds, the value becomes the
handler's `out` word. The result is the value after the last handler.

**Event.** Nothing is combined. Every handler is called, in order.

### 4.5 Changes as effects

A handler changes engine data only by sending an effect with `Send(effect, size)`. The effect is `size` bytes at
`effect`, a payload of the kind in its first 32-bit word, laid out as the interface that handles that kind states
it: an inbox kind of a subsystem's `Apply` (the module specs list each kind and its payload size).

| Case | Queued | Result |
| --- | --- | --- |
| no handler is running, or a Lua `Start` or `Load` call is (section 2) | | the import refuses the call |
| `effect` runs past the module memory | | the import refuses the call |
| the kind is not in the mod's `sends` list (`specs/mods.md`), or its module's `Apply` doesn't handle it, or `size` is not its payload size | no | 0 |
| the mod has sent 1024 effects in the current tick (`sent` − `tickFirst` is 1024) | no | 0 |
| otherwise | yes | the new ticket: `sent` is incremented, and its value is the ticket *t*; outcome byte of *t* becomes 2 |

A refused `Send` changes no state and issues no ticket.

**Applying.** When a module run ends, the engine applies the queued effects, oldest first, before it makes its next
call: each effect is delivered to the `Apply` slot of **its kind's module**, the module whose name, in capitals, begins
the kind's name as the module's interface header in the kit declares it (`TARGETING_RESET`, of targeting's
`TargetingEventKind`, goes to targeting's `Apply`; `WIND_METEORS_` kinds to wind_meteors'), as an event of its kind and size, in a call of its own (a module run). The effect's ticket outcome becomes 1 when `Apply`
returns a value other than 0, or when that subsystem's `Apply` returns nothing, and 0 when it returns 0. The
receiving `Apply` checks the effect against the state as it is when it is applied, as for any event of its kind
(#21): two handlers that each send a reset of the same target have the first applied and the second refused
(section 7, example 3). Sent effects take no route of the route table and do not pass through an inbox; they reach only the one
`Apply`.

**A refusal** is learned through `Outcome(ticket)`: 1 applied, 0 refused, 2 not yet applied. It gives −1 for a
ticket that is 0, above `sent`, or more than 1024 below `sent` + 1 (its byte has been reused). A handler's effects
are applied after the run of the module that raised the hook, so the handler learns the outcome in a later call.
An effect discarded because its handler failed (section 4.3) has outcome 0.

**Recursion.** Applying an effect is a module run, and it may raise hooks. Effects their handlers send join the end
of the same queue, and are applied in the same delivery, after every effect queued before them. A hook raised
again while its own effects are applied is raised as any other time. The 1024 sends a mod may make in a tick bound
the delivery.

When the tick counter is incremented (`specs/engine-core.md`, section 4.2, step 1), `tickFirst` of every mod becomes
its `sent`.

### 4.6 Errors and limits

| What happens in a handler call | The handler | The mod |
| --- | --- | --- |
| it returns a value other than 0, or (Allow) writes an `out` word other than 0, 1 or 2 | fails | runs on |
| a Lua handler raises a Lua error, reaches its instruction limit or its memory limit (`specs/lua.md`) | fails | runs on |
| the handler module traps: an `unreachable`, a fault, its fuel run out, or an import's refusal | fails | dropped |
| the Lua runtime traps while it runs the handler, its fuel run out among the causes | fails | dropped |

**Handler fuel.** Before each call of a WASM handler, the engine sets its module's fuel to the entry's
`fuel_budget` through `__fuel_set`. The Lua runtime's fuel is set before each Lua handler call to the fuel that
`specs/lua.md` gives. Running out is a trap.

**A dropped mod.** `status` of its hook state record becomes 1, for the rest of the match, saved and hashed with
the record. None of its handlers is called again. Its store stays as it is and stays readable. A trap inside the Lua
runtime drops only the mod whose handler ran; the Lua runtime keeps running the other mods' handlers
(`specs/lua.md`). A trap in a handler never ends the match: it is not the fatal error of `specs/engine-core.md`,
section 4.8. A trap of the raising module, `Raise`'s refusals among them, is.

The Lua runtime also drops a mod at the match load, before the first tick, when its `Start` or a `Load` for the mod
fails or traps (`specs/lua.md`, sections 4.1, 4.2 and 4.6). It is then dropped as above, and none of its handlers is
ever called.

Every case above follows from the module bytes, the state and the fuel rule, so it happens at the same call on
every machine.

### 4.7 The script streams

Each mod has its own synced random stream, its *script stream*: the 64-bit `stream` field of its hook state record.
The engine's streams (`specs/engine-core.md`, section 4.4) are never drawn from for a hook: neither a raise, nor
a handler, nor the Lua runtime draws from `GameRand` or `RandomInt`, and none of them imports `services`.

- **Seeding**, at the match load, before any module's load slot: let *s* = `game_seed` (`kit:docs/scenario-format.md`,
  section 3.1), zero-extended to 64 bits, XOR the first 8 bytes of the mod-set digest (`specs/mods.md`) read as a
  little-endian unsigned 64-bit number. Then for each mod in load order, `stream` is the next output of the
  generator below run on *s*: the first mod gets the first output, the second the second.
- **A draw**, `Random()`: the next output of the generator run on the calling mod's `stream`, which keeps the
  new state; the result is the output's high 32 bits, read as a signed 32-bit value.
- **The Lua runtime** seeds Lua's `math.random` for a mod from draws of that mod's stream (`specs/lua.md` says
  which and when); `math.random` never seeds from anything else.

The generator (section 5) is SplitMix64.

**The engine's draws when a hook changes a decision.** A raise adds no draw to any engine stream. After the raise
the module makes the draws its spec gives for the decision as the hook answered it, so a handler's answer can
change the engine's later draws in the same way that the engine's own rules would. With every hook unused, the
draws are exactly those of the module specs.

### 4.8 The script store

- **Names.** A store belongs to a mod and is named by the mod's index; `FindMod` turns a mod's manifest name into
  its index, and `Self` gives the caller's own. What a store's bytes mean is the mod's.
- **Reading.** Any mod's handlers may read any store, at the address `Store(mod)` gives, for `StoreSize(mod)`
  bytes. Only `StoreWrite` writes a store: a write through that address is outside these rules, and the sync hash,
  which reads each store's digest, doesn't see it, since a digest changes only after a `StoreWrite` to its store
  (`specs/mods.md`, section 3.5).
- **Writing.** `StoreWrite(offset, src, size)` copies `size` bytes from `src` to the calling mod's store at
  `offset`, and returns 1, when `offset` and `size` are not negative and `offset` + `size` is at most the store's
  size; otherwise it writes nothing and returns 0. When `src` runs past the module memory the import refuses the
  call. The write is seen at once by every later read, the same handler's and the other handlers' of the same raise
  included. A write that returns 1 sets the mod's `storeMarked` to 1 (section 3.2), so its store's digest is made
  again at the end of the next tick that is not a sync tick (`specs/mods.md`, section 3.5). Nothing else writes a
  store.
- **Size, hash and save.** Section 3.3 and `specs/mods.md`.

From Lua, a mod reaches its store and others' through the API of `specs/lua.md`. A Lua script's other data is
private to its mod's Lua state (`specs/lua.md`).

### 4.9 The catalogue of hook points

Version 1.3 of the group has these hooks; version 1.2 had the first seventeen, version 1.1 the first ten, and version 1.0 the first five, `CanTarget` raised by targeting only. *F* is the number of fixed words and *I* the number of words per item.
Every word is a signed 32-bit value unless a row says otherwise.

| Id | Hook | Kind | Fixed words | Item words | Raised by |
| --- | --- | --- | --- | --- | --- |
| 1 | `CanTarget` | Allow, batched | 3: shooter's unit number, weapon slot (0 to 2), the weapon's ID (its index in `Game.weapons`, `kit:layout.json`) | 1: the candidate's unit number | targeting, orders, weapons |
| 2 | `CobGetValue` | Value | 6: the script's unit number (−1 when the script has no unit, as a feature's script), the value number, the four arguments *a*, *b*, *c*, *d* | 0 | scripts |
| 3 | `CobSetValue` | Event | 3: the script's unit number (−1 when the script has no unit), the value number, the value | 0 | scripts |
| 4 | `UnitCreated` | Event | 3: the new unit's unit number, its `unitDefIndex`, its `playerIndex` | 0 | units |
| 5 | `AllowReclaim` | Allow | 3: the reclaiming unit's unit number, the target's unit number, the reclaiming unit's `unitDefIndex` | 0 | units |
| 6 | `CanFire` | Allow | 4: the unit's unit number, weapon slot (0 to 2), the weapon's ID, the target's unit number (−1 when the slot aims at a ground position) | 0 | weapons |
| 7 | `CanReachOutOfWater` | Allow | 4: the shooter's unit number, weapon slot, the weapon's ID, the target's unit number | 0 | weapons, orders |
| 8 | `ProjectileLeavesWater` | Allow | 3: the unit number of the unit that fired it (−1 none), the weapon's ID, the target's unit number (−1 none) | 0 | weapons |
| 9 | `VeterancyLevel` | Value | 3: the unit's unit number, the use (0 to 6), its `unitDefIndex` | 0 | weapons, targeting, orders |
| 10 | `DeathWeapon` | Value | 4: the dying unit's unit number, 1 for a self-destruction else 0, 1 when it is carried else 0, its `unitDefIndex` | 0 | units |
| 11 | `GameFrame` | Event | 2: the tick (`Game.ticks`), its phase, the tick modulo 30 | 0 | units |
| 12 | `UnitFinished` | Event | 4: the finished unit's unit number, its `unitDefIndex`, its `playerIndex`, the builder's unit number | 0 | units |
| 13 | `UnitDestroyed` | Event | 5: the dying unit's unit number, its `unitDefIndex`, its `playerIndex`, its attacker's unit number (−1 none), the kill type | 0 | units |
| 14 | `UnitTransfer` | Event | 5: the new unit's unit number, its `unitDefIndex`, its `playerIndex`, the old unit's unit number, the old unit's `playerIndex` | 0 | units |
| 15 | `UnitDamaged` | Event | 5: the unit's unit number, its `unitDefIndex`, the amount, the attacker's unit number (−1 none), the damage kind | 0 | weapons |
| 16 | `DamageAmount` | Value | 4: the unit's unit number, its `unitDefIndex`, the attacker's unit number (−1 none), the damage kind | 0 | weapons |
| 17 | `WeaponFired` | Event | 4: the unit's unit number, weapon slot (0 to 2), the weapon's ID, the target's unit number (−1 when the slot aims at a ground position) | 0 | weapons |
| 18 | `WeaponSlotsForOrder` | Allow | 3: the unit's unit number, the order's kind (`specs/orders.md`), the unit's `unitDefIndex` | 0 | orders |
| 19 | `ResourceIncome` | Value | 3: the player's number, its `controller`, the match's difficulty (`econworld.Difficulty`) | 0 | economy |

Kill types and damage kinds are those of `kit:docs/sim-events.md`, Terms.

Each hook's subject, one of these fixed words, is section 3.5's.

#### `CanTarget`

May this weapon pick, or keep, this unit as its target on its own? One raise covers a candidate list.

- **The engine's answer** is allowed for every candidate: the engine's own rules stay where its
  module specs put them, and `CanTarget` adds a test beside them. So a yes changes nothing, and a no removes the
  candidate.
- **Where it is raised.** At every place where the engine chooses or keeps a unit as a weapon's target without a
  player's order naming that unit:
  - the target search of targeting (`FindWeaponTarget` and `FindBestTargetIfFireAtWill`): in each search, over
    the whole candidate list, in the list's order, after the candidates are listed and before the first pick, as
    consecutive raises of at most 64 candidates each (`specs/targeting.md`), each a raise of its own; a
    candidate whose result is refused is not eligible (`specs/targeting.md` states the point);
  - retaliation, when a unit that is attacked takes its attacker as a target: before the attack order it gives itself,
    with its first slot that has a weapon, and before each free weapon takes the attacker, with that weapon's slot (`specs/orders.md`, "The hooks");
  - guarding, when a guarding unit takes the attacker of the unit it guards as a target: at the same two places
    (`specs/orders.md`, "The hooks");
  - chasing, when a weapon that no order holds keeps a unit target that its unit's attack order doesn't aim it at: each tick that the weapon is ready
    (`specs/weapons.md`, "The hooks"). A weapon that is reloading keeps its target unasked, and can't fire at it.

  The module spec that owns each place states the exact point and what a refusal does there, which is what the
  engine's own refusal of that unit does at that point. Each place but the search raises with one candidate.
- **A player's explicit order.** A target that a player's attack order names is not a candidate: `CanTarget` is not
  raised for it, and the order is obeyed whatever a handler would answer. The engine keeps no mark of who gave an order, so an
  attack order that a unit gave itself, in retaliation, in guarding or from a target its own search found (standing by or on
  patrol), is asked about once, when its target is chosen, and not again for the slots the order aims while it lasts.
- **Up to date.** The search writes nothing before the raise. The shooter is as its slot call found it; other units
  are as the tick's order has left them (`kit:docs/schedule.md`, "Passes"), so some may have been updated in this
  tick and others not.

#### `CobGetValue`

A unit script reads a unit value that is not built in.

- **Raised** by scripts for a GET_UNIT_VALUE or GET_UNIT_VALUE_4 whose value number is not 1 to 20 and not in a
  built-in value set that the mod set's options record turns on (`specs/scripts.md`, `specs/mods.md`). Values 1 to
  20 are never raised, so a mod cannot replace them.
- **The engine's answer** is 0, the value the read pushes without a handler. The read pushes the answer word `Raise` wrote back.
- **Up to date.** The unit's fields as the module has left them; the script's own state (its stack and threads) is
  not defined during the raise.
- Two mods answering the same number: both run, in load order, and the later one's value is the result; a handler
  that does not know a number leaves its `out` word as it is.

#### `CobSetValue`

A unit script sets a unit value that is not built in.

- **Raised** by scripts for a SET_UNIT_VALUE whose value number is not 1 to 20 and not settable in a built-in value
  set that the options record turns on, after the effects the set publishes (`specs/scripts.md`, "Setting a unit
  value"). Whether those effects are applied by then follows their routes.
- **Up to date.** As `CobGetValue`.

#### `UnitCreated`

- **Raised** by units' `CreateUnit` when it returns a unit (not null), after every other import of the call and with
  every write of the call made, during the match load too (section 3.5, the mods' load point); and by units' `Apply`
  of a CREATE event (the scenario's and the console's spawns) when it makes a unit, at the same point of that event
  (`specs/units.md`). A unit that changes owner by capture is not created, and `UnitCreated` is not raised for it.
- **Up to date.** The new unit's every field that `CreateUnit`, or the CREATE event, writes.

#### `AllowReclaim`

May this unit reclaim this unit? A simple Allow hook, overrulable in part.

- **Raised** by units' `CanReclaim(unit, target)` at the end of the call, when *target* is not null. The slot returns
  the answer word `Raise` wrote back, 1 allowed or 0 refused, in place of the engine's answer (`specs/units.md`, `CanReclaim`).
- **The engine's answer**, with *d* the unit's definition, *t* the target and *e* its definition: refused (0) when
  `t.flags & 3` is 2; otherwise refused and overrulable (2) when *d*.`flags2` lacks 0x400 or *e*.`flags2` has 0x1000;
  otherwise allowed (1). So a yes lets a unit reclaim that its type, or the target's, forbids, and never a target that
  the first test refuses.
- **Up to date.** `CanReclaim` writes nothing.

#### `CanFire`

May this weapon act now? It covers a player's order too: a no stops every use of the weapon while it lasts.

- **Raised** by weapons' `UpdateUnitWeapons`, for each slot whose weapon has a target and is ready, each tick, before the
  weapon aims (`specs/weapons.md`, "The hooks"). Refused, the slot keeps its target and does nothing more in
  the tick but to say, as ever, when that target is out of its reach, so an attack order still follows it.
- **The engine's answer** is allowed. Its later tests, of reach, cost and aim, stay.
- **Up to date.** The unit as its `UpdateUnitWeapons` call found it, its earlier slots done.

#### `CanReachOutOfWater`

May this water weapon take a target that is above the water?

- **Raised** by weapons' `WeaponCanReachUnit` for a `waterWeapon` when either of its tests for a target above the water
  refuses (`specs/weapons.md`). One yes answers both tests, and the range test still follows. Every caller of the slot gets the
  answer: the target search, retaliation, guarding and a player's order. Also by orders' `GetOrderType`, where it refuses an attack
  on a unit above the water to a hovering unit for its water weapon in slot 0 or 1 (`specs/orders.md`, "The hooks").
- **The engine's answer** is refused and overrulable (2).
- **Up to date.** Neither slot writes anything.

#### `ProjectileLeavesWater`

Does this water weapon's projectile keep its propulsion above the water?

- **Raised** by weapons' `UpdateProjectiles`, each tick, for each projectile of a `selfProp` `waterWeapon` that is at or above
  sea level and has flight time left (`specs/weapons.md`). Allowed, the projectile speeds up, steers and moves in that tick as one of
  a weapon that is no `waterWeapon`; refused, it falls.
- **The engine's answer** is refused and overrulable (2).
- **Up to date.** The projectiles before it in the table have moved in this tick, and it and those after it have not.

#### `VeterancyLevel`

How veteran is this unit, for this use? Kills are the unit's `killCount`, read unsigned, and every division drops the remainder.

| Use | The level is | The engine's value | Raised by | Bounds |
| --- | --- | --- | --- | --- |
| 0 | the damage the unit deals: (level × 6 + 100)% | kills ÷ 5, at most 5 | weapons | 0 to 1000 |
| 1 | the damage it takes: (25 − level) × 4% | kills ÷ 5, at most 5 | weapons | 0 to 25 |
| 2 | its reload: (100 − level × 6)% | kills ÷ 5, at most 5 | weapons | 0 to 16 |
| 3 | its accuracy: a level above 1 divides the spread | kills ÷ 12 | weapons | 0 to 65535 |
| 4 | aiming ahead of a moving target: a level above 0 leads | 1 when kills > 5, else 0 | targeting | none |
| 5 | the time its capture takes, of the unit being captured: (level + 10) × 10% | kills ÷ 5 | orders | 0 to 1000 |
| 6 | its reclaim pulse: a factor of level + 1 | kills ÷ 5 | orders | 0 to 1000 |

- **Raised** where the raising module's spec reads the level, once for each reading. A result outside the bounds becomes the
  nearest one. For use 0 the level is also held to the highest whose damage, before the game's double and half damage options, is at most 14999, or to
  the engine's value when that is higher: a doubled damage of 30000 or more would skip the armour, and one past 32767 would wrap the health. For use 1 nothing is raised for a damage of 30000 or more, which is a death the engine orders.
- **The engine's answer** is the engine's value of the table.
- **Up to date.** The kills count every death before this point of the tick.

#### `DeathWeapon`

Which weapon does a dying unit set off?

- **Raised** by units in Death, step 9, and in `Apply`'s KILL with `selfDestruct` 1, in place of each DETONATE
  (`specs/units.md`, "The `DeathWeapon` hook"). A unit whose death sets nothing off, such as one still being built, raises nothing.
- **The engine's answer** is the ID of the unit type's `selfdestructas` weapon for a self-destruction and of its `explodeas`
  weapon otherwise, −1 for none.
- **The result.** −1 sets nothing off; 0 to 255 sets off that weapon; any other value leaves the engine's.
- **Carried** is 1 for a unit that a transport holds, and for the cargo that a dying transport takes with it, cargo that was dying already included.
- **Up to date.** The unit is off the map, and is already let go by its transport, when Death raises it.

#### `GameFrame`

- **Raised** by units' `UpdateAllUnits`, once a tick, before everything else of the call, so before any unit is updated.
- The phase makes a slow clock cheap: a handler whose filter is `{0}` is called once every 30 ticks, and nothing is
  called in the ticks between.
- **Up to date.** The match as the tick before left it, with this tick's number.

#### `UnitFinished`

- **Raised** by units' Finish, after its writes and imports (`specs/units.md`, "The event hooks"). A unit that is made whole,
  as the start units, a scenario's spawns and a captured unit are, is not finished by a builder, and raises nothing.
- **Up to date.** The finished unit's `buildLeft` is 0.0.

#### `UnitDestroyed`

- **Raised** by units' Death, before everything else of it, for every kill type: a unit that is captured or reclaimed
  dies too, and a handler tells these apart by the kill type.
- **Up to date.** The unit is whole: on the map, with its cargo, its transport and its orders. The kill counts don't have
  this death yet.

#### `UnitTransfer`

A unit changes owner. The engine makes a new unit for the new owner, and the old one dies.

- **Raised** by units' `Apply` of a CAPTURE event that makes a unit, after its other imports and writes. `UnitCreated` is not
  raised for the new unit. The old unit's `UnitDestroyed`, of kill type 4, comes later.
- **Up to date.** The new unit has the old one's health, build state and heading; both units are in the pool.

#### `UnitDamaged`

- **Raised** by weapons' damage rule when it takes an amount from a unit, before its other imports: for every damage kind
  but 10, which gives health. A dying unit is not damaged. The amount is what the unit takes, after its armour and
  `DamageAmount`; it may be 0, and more than the unit has left. A damage the engine orders to end a unit has 30000.
- **Up to date.** The unit's health doesn't have this damage yet.

#### `DamageAmount`

How much health does this hit take?

- **Raised** by weapons' damage rule after the unit's armour, for every damage kind but 10, and only when the amount given to
  the rule is below 30000, as for `VeterancyLevel`'s use 1, and the unit is alive and not dying.
- **The engine's answer** is the amount after the armour.
- **The result**, when it isn't the engine's, is held to 0 to 29999. A paralysing hit (kind 2) takes no health: its amount is the
  paralysis.
- **Up to date.** As `UnitDamaged`.

#### `WeaponFired`

- **Raised** by weapons' `UpdateUnitWeapons`, for each slot that fires, after the projectile is made and before the shot is
  paid for and the reload begins (`specs/weapons.md`, "The hooks"). A weapon that a death sets off is not fired.
- **Up to date.** The unit as its `UpdateUnitWeapons` call has left it so far.

#### `WeaponSlotsForOrder`

May this order, by which a unit works on something, hold the unit's weapons? A weapon that an order holds picks no target of its own.

- **Raised** by orders where a unit begins to capture, to build, to help build, to reclaim a unit or to repair one, in place of
  the claim of all three slots (`specs/orders.md`, "The hooks"). Orders that aim the weapons themselves, and orders of an
  aircraft's flight, raise nothing. Reclaiming a feature holds no weapon.
- **The engine's answer** is allowed. Refused, the three slots are released, so each picks targets as an idle unit's does. The order
  goes on either way.
- **Up to date.** As the order's run found the unit.

#### `ResourceIncome`

What share of its income does this player get, in thousandths?

- **Raised** by economy wherever it reads a player's handicap, for an active player (`specs/economy.md`, "The hook"): once in a
  settlement for each run of units of one owner, and once for each INCOME event, such as a reclaimed feature's.
- **The engine's answer** is 500 for a computer player at difficulty 0, 700 at difficulty 1, and 1000 otherwise.
- **The result**, when it isn't the engine's, is held to 0 to 1000000, and the handicap is that number ÷ 1000.
- **Up to date.** The units settled before this one have been.

#### Deferred points

These are named by #199, #196 or the kit's interface headers and are not in version 1.3. Each gets an id, its words and
its raise when its spec is written:

- Does this projectile hit this unit.
- What work a patrolling builder may look for.
- Does this unit give sight.
- AI decisions.
- `UnitWaterState`, `SelfHeal`.
- `AllowCommand`, `AllowBuild`, `AllowCloak`, `RepairAmount`, `StatsAccumulate`,
  `AircraftSeekRepair`, `IdleBuilderAction`, `WeaponSpread`, `ProjectileExpired`.
- `GuardResponse` and other points whose answer is richer than the three kinds, such as a chosen action.
- Hooks that do not affect the simulation, such as the interface's, are not of this spec: `specs/client-lua.md` has them.

### 4.10 Checks when the mod set is resolved

The resolver (`specs/mods.md`) refuses a mod set, naming the first mod in load order that fails, when:

- a handler names a hook that is not 1 to *N* of this build's version;
- a handler names a hook that no module of the resolved set lists in its `raises`, so a fork that stops raising a
  hook is found before the match;
- a handler names a WASM export its module's entry does not list, or a Lua script the mod does not have;
- a module lists a hook in `raises` and does not import `hooks.Raise`;
- a WASM handler's `filter` lists a subject outside its hook's range, or gives a key for a hook whose subject has no
  custom keys (a COB value number, a tick's phase).

Unsynced code (`specs/mods.md`, section 4.16) is never a handler: no hook of this spec calls it, and it can't call `Send`
or `StoreWrite`. It runs as `specs/client-lua.md` says, with callbacks of its own, and version 1 of that API reads no
store.

### 4.11 The questions of #199

| Question | Where it is answered |
| --- | --- |
| What state a handler sees | section 4.9, "Up to date", for each hook; section 4.8 for stores |
| The shared store | sections 3.3 and 4.8 |
| Refused changes | section 4.5, `Outcome` |
| Recursion | section 4.5, "Recursion" |
| Random numbers, and the engine's draws | section 4.7 |
| Calls inside a module | every hook is raised from inside the module that owns the decision (section 4.9); no hook is raised by wrapping a slot |
| Forked modules | section 4.10 |
| Errors and limits | section 4.6 |
| WASM handlers | sections 2 and 4.3 |
| Cost | deferred: the budget is set from the measurement of `nottoair` in a large battle (#196) |
| The oracle kit | the `hooks` group is btm's own (section 8); naming new points in the kit's headers is a kit request, which btm does not wait for |

## 5. Exactness

- **Words.** Every word of an argument list, of `current`, `out` and `answers`, and of the hook-active words is a
  32-bit little-endian value. Unit numbers, weapon slots, weapon IDs and value numbers are signed; an Allow word is
  read unsigned and must be 0, 1 or 2.
- **Counts.** `Raise`'s result counts items, from 0 to `count`. A Value item's result differs from the engine's when
  the 32 bits differ.
- **SplitMix64.** The state is an unsigned 64-bit word *x*; every sum and product wraps modulo 2^64. The next output:
  *x* becomes *x* + 0x9e3779b97f4a7c15; then *z* = *x*; *z* = (*z* XOR (*z* >> 30)) × 0xbf58476d1ce4e5b9;
  *z* = (*z* XOR (*z* >> 27)) × 0x94d049bb133111eb; the output is *z* XOR (*z* >> 31). The shifts are logical.
- **Tickets** are unsigned 32-bit; a match never issues 2^32 of them for one mod. `Outcome`'s argument is read signed:
  0 or below is no ticket.
- **Order.** Handler calls, sent-effect deliveries and the store writes of handlers happen in the order section 4
  gives, which is the same on every machine.

## 6. Quirks

None. This spec states btm's own behaviour: no recording of 3.1c has a hook.

## 7. Examples

No recording of the kit raises a hook. These are worked from this spec's own definitions.

1. **A batched `CanTarget`.** Shooter unit number 251, weapon slot 0, weapon ID 16, candidates 2, 3 and 4.
   `CanTarget`'s word (`g_hookWords` + 4) is 1, and its handler has no filter, so bit 0 of byte 2 of the hook's
   interest bitset (subject 16) is 1. The argument list is the six words 251, 0, 16, 2, 3, 4, `count` 3,
   and the answers 1, 1, 1. One handler answers no for candidate 3 (`out` 0, 2, 0). The answers become 1, 0, 1 and
   `Raise` returns 1: candidate 3 is not eligible, and the search makes no distance draw for it.
2. **A yes that overrules, and a no that wins.** `AllowReclaim` for a unit whose type lacks 0x400 in `flags2` and a
   target whose `flags & 3` is 0: the engine's answer is 2. Mod 0's handler answers yes: the answer becomes allowed,
   and mod 1's handler sees `current` 1. If mod 1 answers no, the result is refused (0) and `Raise` returns 0; if it
   gives no opinion, the result is allowed (1) and `Raise` returns 1. With `t.flags & 3` equal to 2 the engine's
   answer is 0, and mod 0's yes leaves it refused.
3. **The same reset twice.** A mod whose `sends` is `[99]`: in one module run, two of its handlers each send a
   `TARGETING_RESET` (99, 12 bytes: the kind, the unit's block offset, weapon 0) for the same unit, whose weapon 0 has
   a unit target: tickets 1 and 2, outcomes 2 and 2. After the run the first is applied: targeting's `Apply` clears
   the target and returns 1 (outcome 1). The second finds the slot with no target, and `Apply` returns 0 (outcome 0,
   `specs/targeting.md`). In a later call, `Outcome(2)` gives 0.
4. **Seeding.** With `game_seed` 1 and a mod-set digest whose first 8 bytes are 0, *s* = 1. The first mod's `stream`
   is 0x910a2dec89025cc1 and the second's 0xbeeb8da1658eec67. The first mod's first `Random()` takes its stream to
   0x2f41a7a6084cd8d6, outputs 0x5e41ab087439611e and gives 1581361928; its second outputs 0xf18d6ce93d6cf1ee and
   gives −242389783.
5. **An unused hook.** With a mod set whose handlers are all on `CanTarget`, units reads word 4 (`UnitCreated`) in
   each `CreateUnit` that returns a unit, finds 0, and calls nothing: the call's imports, writes and draws are those
   of `specs/units.md`.

**Not covered:** every behaviour of this spec is new to btm, so the kit's gate judges none of it. The mods MVP's tests
(#199, "Done when") cover it.

## 8. Kit version

Kit `interfaces-v239` and `reference-traces-v116`, for the kit's names this spec uses: the module ABI, `kit:layout.json`,
`kit:docs/schedule.md` and `kit:docs/scenario-format.md`. The `hooks` group, version 1.3, is btm's own and is not in the
kit: the kit's interface headers name hook points ("Hooks:" lines, ABI section 6) and define no way to raise one.
