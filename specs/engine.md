# engine

## 1. Role

The engine module answers, for the other modules, the engine services whose state lives in the state block: the
three random words, the allocators of the block and of the load region, the sim event queue and its radar arena,
and the `network` group, which a lockstep engine answers with a stub. It also answers the two world views, `econworld`
and `pathworld`, through which economy and pathfinding read the match: the players, the unit table, the map and the
visibility grid (section 4.9), but for three calls that stay the host's; and the text and frame parsers: the TDF reader,
the frame tables and sequence cursors of the animations, and the building of a data path (section 4.10). It implements no subsystem and plays no part
of the tick of its own. The host answers every other service (`kit:docs/module-abi.md`, section 9.3, "Who answers a
service") and the three world view calls (`kit:docs/module-abi.md`, section 9.2, "A world view answered by a module").

## 2. Interface

### Slots (`kit:interfaces/engine.h`, version 1.2)

The slots are the 70 members of `EngineEntries`, in the header's order. The host calls `LoadBegin` and `LoadEnd`
itself; it defines every other slot as the answer to the import of the same name (`kit:docs/module-abi.md`,
section 19, "How the others reach it").

| Slot | Answers | Kinds |
| --- | --- | --- |
| `GameRand` | `services.GameRand` | `[int] -> int` |
| `RandomInt` | `services.RandomInt` | `[int] -> int` |
| `SimAlloc` | `services.SimAlloc`, and `services.SimAllocTagged` with its size (the tag is dropped) | `[int] -> linear` |
| `SimFree` | `services.SimFree` | `[linear] -> void` |
| `SimRealloc` | `services.SimRealloc` | `[linear, int] -> linear` |
| `LoadAlloc` | `services.LoadAlloc` | `[int] -> linear` |
| `RecordSimEvent` | `services.RecordSimEvent` | `[int, int, linear, int] -> void` |
| `SimCaptureAlloc` | `services.SimCaptureAlloc` | `[int, linear] -> linear` |
| the 22 of `NetworkSeam`, in the order of `kit:interfaces/network.h` | the `network` import of the same name | the kinds of `signatures.network` of `kit:wasm/modules.json` |
| `LoadBegin`, `LoadEnd` | no import: called by the host only | `[int] -> void` |
| the 14 of `econworld` but `Emit`, in the order of `EconomyWorldView` of `kit:interfaces/economy.h` | the `econworld` import of the same name; `Tick`, `FirstUnit`, `LastUnit` and `NextUnit` answer the `pathworld` import of the name too | the kinds of the world view rows of the table under "Slot kinds" below |
| the 12 of `pathworld` that `econworld` has not, in the order of `PathWorldView` of `kit:interfaces/pathfinding.h` | the `pathworld` import of the same name | the kinds of the world view rows of the table under "Slot kinds" below |
| the 12 parser slots, in the order of `kit:interfaces/services.h` | the `services` import of the same name | the kinds of the parser rows of the table under "Slot kinds" below |

The 22 network slots are `BroadcastPlayerInfo`, `SendNewUnit`, `SendBuilderLink`, `SendUnitKilled`, `SendUnitDamage`,
`SendAttach`, `SendOwnershipTransfer`, `SendActivateFlags`, `SendWeaponFire`, `SendWeaponFireAt`,
`SendProjectileDetonated`, `SendFeatureHit`, `SendFeatureKilled`, `SendFeatureBurning`, `SendFeatureReclaimed`,
`SendScriptCall`, `SendScriptCallByName`, `SendShareMetal`, `SendShareEnergy`, `SendShareMapInfo`,
`BroadcastPlayerEconomy` and `SendUnitStates`.

The 26 world view slots, after `LoadEnd`, are `Tick`, `Difficulty`, `SharingEnabled`, `Wind`, `Tide`, `PlayerInfo`, `Allied`,
`FirstUnit`, `LastUnit`, `NextUnit`, `UnitSlot`, `UnitInfo`, `TypeInfo`, `CellMetal` (the 14 of `econworld`), then
`SearchStepLimit`, `PlayerCount`, `IsPlaying`, `UnitsPerPlayer`, `UnitState`, `MoveClass`, `InBounds`, `Pass`, `SeenSize`,
`Seen`, `LineOfSight` and `TerrainPass` (the 12 of `pathworld`). The other four calls of `pathworld` (`Tick`, `FirstUnit`,
`LastUnit`, `NextUnit`) are the four slots both groups share. The host calls a slot of the 26 by its export name, like any
other slot: only the first 32 slots have an entry in the module's table (`kit:docs/module-abi.md`, section 2.3).

The 12 parser slots, after the world view slots, are `BuildDataPath`, `TdfFile_Construct`, `TdfFile_Destruct`, `TdfFile_LoadFile`,
`TdfFile_SelectRecord`, `TdfRecord_GetFieldInt`, `TdfRecord_GetFieldDouble`, `TdfRecord_GetFieldString`, `GetGafFrame`,
`InitGafSequence`, `StepGafSequence` and `GetGafSequenceFrame`. A slot's arguments are those of the import of the same name
(`kit:docs/module-abi.md`, section 9.3), but that the first argument of the three `TdfRecord_*` slots is the address of the record where the import's is a
handle: the host turns the handle into the address, and the handles of a file's two record words into addresses and back, around the slot
(section 4.10, "Records and handles").

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`) has the entry, and the module must match it exactly (ABI 9.1). In full:

- `name` `engine`, `interface` `engine`. The entry named `engine` is this module; the key `engine` of other entries
  names slots a module leaves to the host (`kit:docs/module-abi.md`, section 4.2).
- `exports`, the 70 slots of the table above in this order: `GameRand`, `RandomInt`, `SimAlloc`, `SimFree`,
  `SimRealloc`, `LoadAlloc`, `RecordSimEvent`, `SimCaptureAlloc`, the 22 network slots, `LoadBegin`, `LoadEnd`, the 26 world
  view slots in the order above, the 12 parser slots in the order above.
- `data`: `g_game`, `g_simGlobals`, `g_blockBase` (ABI 8.2). No `g_extTdf`, no `g_region`.
- `majors`: `engine` 1, `engine_host` 1, `files` 3, `econworld` 5 and `pathworld` 4: a host refuses a module built for another major of any of them.
- `data_base` 163840 (0x28000) and `table_base` 16: the first entry of the manifest. `layout` 1. `blocked`: the
  repository builds no engine module, so the entry is judged by a core that embeds the module and by
  `check-module` (ABI 19, "The in-repo game").
- No `publishes`, no `engine` key, no `fuel_budget`, no `size_budget`: a blocked entry is judged without budgets
  (ABI 11.3).
- Slot kinds: for the services slots the table above; for the world view slots the nine rows of the first table below that follow the network rows (a unit, a movement class and a unit type are `int`: a block offset or a number); for the parser slots the rows of the second table below; and for the network slots, the first rows of the first table, with `block` for a `Unit*`, `Player*`, `Projectile*`, `UnitWeaponSlot*` or `WeaponDef*` argument,
  `linear` for a `Vec3*` or a text, `f32` for an amount, `int` for the rest:

| Slot | Kinds |
| --- | --- |
| `BroadcastPlayerInfo` | `[] -> void` |
| `SendNewUnit`, `SendActivateFlags`, `BroadcastPlayerEconomy`, `SendUnitStates` | `[block] -> void` |
| `SendBuilderLink`, `SendOwnershipTransfer`, `SendProjectileDetonated` | `[block, block] -> void` |
| `SendUnitKilled` | `[block, int, int, int] -> void` |
| `SendUnitDamage` | `[block, block, int, int, int] -> void` |
| `SendAttach` | `[block, block, int, int] -> void` |
| `SendWeaponFire` | `[block, block, block, linear, linear] -> void` |
| `SendWeaponFireAt` | `[int, linear, linear] -> void` |
| `SendFeatureHit`, `SendFeatureReclaimed` | `[block, int, int] -> void` |
| `SendFeatureKilled`, `SendFeatureBurning`, `SendShareMapInfo` | `[int, int] -> void` |
| `SendScriptCall` | `[block, int, int, int, int, int, int] -> int` |
| `SendScriptCallByName` | `[block, linear, int, int, int, int, int] -> int` |
| `SendShareMetal`, `SendShareEnergy` | `[int, int, f32] -> void` |
| `Tick`, `Difficulty`, `SharingEnabled`, `SearchStepLimit`, `PlayerCount`, `UnitsPerPlayer` | `[] -> int` |
| `Wind`, `Tide` | `[] -> f32` |
| `FirstUnit`, `LastUnit`, `NextUnit`, `UnitSlot`, `IsPlaying`, `MoveClass` | `[int] -> int` |
| `Allied`, `CellMetal` | `[int, int] -> int` |
| `InBounds`, `Pass`, `Seen`, `TerrainPass` | `[int, int, int] -> int` |
| `LineOfSight` | `[int, int, int, int, int] -> int` |
| `PlayerInfo`, `TypeInfo` | `[int, linear] -> void` |
| `UnitInfo`, `UnitState` | `[int, linear] -> int` |
| `SeenSize` | `[linear, linear] -> void` |

The parser slots (an address of the module's memory, of a record or of load data is `linear`; a `char*` text is `linear`):

| Slot | Kinds |
| --- | --- |
| `BuildDataPath` | `[linear, linear, linear, linear] -> linear` |
| `TdfFile_Construct`, `TdfFile_Destruct` | `[linear] -> void` |
| `TdfFile_LoadFile`, `TdfFile_SelectRecord` | `[linear, linear] -> int` |
| `TdfRecord_GetFieldInt` | `[linear, linear, int] -> int` |
| `TdfRecord_GetFieldDouble` | `[linear, linear, f64] -> f64` |
| `TdfRecord_GetFieldString` | `[linear, linear, linear, int, linear] -> int` |
| `GetGafFrame` | `[linear, int] -> linear` |
| `InitGafSequence` | `[linear, linear, int] -> void` |
| `StepGafSequence` | `[linear] -> int` |
| `GetGafSequenceFrame` | `[linear] -> linear` |

- Imports of `engine_host`, every one listed and nothing else of that group (besides `env.memory`, `env.__indirect_function_table` and the two `files` imports below the table):

| Import | Kinds | Used for |
| --- | --- | --- |
| `engine_host.Fail` | `[linear, int] -> void` | ending the run with a message, given as an address and a length in bytes, no NUL |
| `engine_host.Log` | `[linear, int] -> void` | a diagnostic line, given the same way; nothing a run does depends on it |
| `engine_host.TestMode` | `[] -> int` | the mode of the run: 1 in a test-mode run, 0 in a live run, the same answer for the whole run, since a run's mode never changes (`kit:interfaces/engine.h`; `kit:docs/core-gate.md`, the `events` group, whose `mode` call a vector gives once, as its first) |

  The module imports all three (ABI 9.1: the lists are exact); what it writes with `Log`, and when, is free, and no verdict reads it. It has no `services`,
  clock, random source or network import, and of the `files` group only these two (`kit:docs/module-abi.md`, section 19, "What it imports"), which it
  makes in `TdfFile_LoadFile` alone (section 4.10) and which the host answers under the checks and with the answers it gives any module:

| Import | Kinds | Used for |
| --- | --- | --- |
| `files.LengthByName` | `[linear] -> int` | the size in bytes of the file a path names, 0 when it has none or it is empty |
| `files.ReadAt` | `[linear, linear, int, int] -> linear` | the bytes of a file, given the path, the buffer, the position and the size, answering the buffer, or 0 when it reads none |
- Fuel: the module meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`. The
  entry has no `fuel_budget`, so the host never sets the counter (`specs/engine-core-transition.md`, section 5,
  "Fuel") and no budget is judged.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3). The only float arithmetic it does is the reading of a text as a double (section 4.10),
  and the slots that take an `f32` (the two share slots) ignore it, while `Wind` and `Tide` return one they only copy and `TdfRecord_GetFieldDouble` returns the default it is given as it got it (Unrecorded for a NaN default); its build still runs the kit's canonical-NaN pass, or one written
  from the rule, and last the pass's `--check` on the module as it ships (`specs/TEMPLATE.md`, section 2, "NaNs",
  gives the tool, its exit status and why the order of the two passes does not matter). The engine's loader refuses a
  module that breaks the rule (`specs/engine-core.md`, section 4.9).

### Arguments outside the block

- **`RecordSimEvent`'s array:** `count` unsigned 32-bit words at the address, read when `count` is above 0.
- **`SimCaptureAlloc`'s offset:** the address of one 32-bit word the call writes.
- **`SendScriptCallByName`'s text:** a NUL-terminated string the slot never reads.
- **`engine_host` messages:** `length` bytes of the module's memory with no NUL.
- **The parsers' texts:** a path, a key, a name, a default and the `dir`, `name` and `ext` of `BuildDataPath` are NUL-terminated strings of the module's memory
  (`ext` and a default may be null; a null path, key, record name, `dir` or `name` is outside the contract); the host has checked each lies in the memory, ends before its end and is at most 65536 bytes (`kit:docs/module-abi.md`, section 13).
- **A file's layout:** `TdfFileLayout` (`kit:interfaces/services.h`), three 32-bit words in the module's memory: `root` at 0, `current` at 4 and `flags` at 8. `root` and
  `current` hold the address of a record or 0.
- **`TdfRecord_GetFieldString`'s `dst`:** `size` bytes of the module's memory, `size` at least 1 (the host refuses a smaller one).
- **`BuildDataPath`'s buffer:** the first argument: room for the longest path the three strings can build (the host has checked it).
- **A GAF cursor:** 12 bytes of the module's memory at a non-null address (section 4.10, "The GAF services"); **a frame table or an animation:** an address of the load region (section 4.10).
- **The world view slots' buffers:** `PlayerInfo`, `UnitInfo`, `TypeInfo` and `UnitState` write the 36, 60, 44 and 24 bytes of
  `EconPlayerInfo`, `EconUnitInfo`, `EconTypeInfo` and `PathUnitState` at the address they are given (the headers' layouts,
  `kit:interfaces/economy.h` and `kit:interfaces/pathfinding.h`: every member a 32-bit word, but the 16-bit coordinates and
  heading of `PathUnitState`, which the interface passage of `specs/pathfinding.md` lays out, with the two bytes after the heading,
  which the slot does not write); `SeenSize` writes the two words
  its arguments point to.

### Events

None. The module records no sim event kind of its own: it stores the events other modules record
(`kit:docs/sim-events.md`, "The queue").

## 3. State

Section 12 of `kit:docs/module-abi.md` holds for the module with no exception: everything it keeps from one call to
the next is in the state block, which a capture carries. Its own memory holds no state that outlives a call.

### The block's head

The head is the first 64 bytes of the block, and `kit:docs/module-abi.md`, section 19, "The block's head", gives every
word of it: the word of the main stream at 0x10 and of the load stream at 0x14 (the host seeds them, `GameRand` steps them),
the block size at 0x18 (the host writes it, "The block size" there), the load words at 0x20, 0x24 and 0x28, and the block
offsets of the queue and the arena at 0x2c and 0x30 (the host writes them). The module reads the words the host writes and
never writes them; it never seeds or resets a stream word; it never writes 0x1c, and reads it only to answer `SearchStepLimit`
(4.9; `kit:docs/module-abi.md`, section 19, the row of 0x1c). The words 0x00 to 0x0c are its
own, and a new block starts with them at 0. The three load words are the module's, and a host that loads the module keeps
them through the drop of a match's block (section 19, "What it keeps").

The word of the generator of `RandomInt` is `SimGlobals.g_randomSeed` (`kit:layout.json`, offset 48172 of the record whose
address the 4-byte location of the data word `g_simGlobals` holds, `kit:docs/module-abi.md`, section 8.2), not a word of the head;
a call of `RandomInt` with that address 0 is outside the contract.

### The queue and the arena

The host allocates both in each block through the module's `SimAlloc` and writes their block offsets at 0x2c and 0x30
before the first call that can record an event or take a snapshot (`kit:docs/module-abi.md`, section 19, "The queue and
the arena"). The module never allocates, moves or frees them, and a call of `SimFree` or `SimRealloc` with the address of either is outside the contract. While a word is 0 the block has none (4.6 and 4.7).

- **The queue** is the layout of section 19 and `kit:docs/sim-events.md`, "The queue": `head`, `tail`, `dropped` and `reserved`
  as four 32-bit words, then the ring of 4096 `SimEvent` records of 32 bytes. The module writes records, `tail` and `dropped`,
  and never `head` or `reserved`.
- **The arena** is the layout of section 19: a header of four words, `used` and `dropped` the first two, then 2097152 bytes.
  An offset `SimCaptureAlloc` writes counts from the first byte after the header. The module writes the header and the
  snapshot bytes. The host empties the arena as section 19 says.

### Larger sizes (btm's own)

Two head words that the kit leaves unused let the host give a match a larger queue and arena (`specs/engine-play.md`, section 4.14). The host
writes them, and the module only reads them:

| Word | Holds | 0 means |
| --- | --- | --- |
| 0x34 | the queue's records, a power of two | 4096 |
| 0x38 | the arena's bytes after its header, a multiple of 8 | 2097152 |

Where this spec says 4096 records or 2097152 bytes of the arena, a word that is not 0 takes that number's place, in the ring's indices too. The
offsets at 0x2c and 0x30 may then name memory after the block. The host leaves both words 0 in every match without a mod that raises the unit
limit, so the module there does what the kit says.

### The tick counter

A record carries the tick counter, `Game.ticks` (`kit:layout.json`, offset 232007 of the game record, a 32-bit word at an
odd offset): the record whose address the 4-byte location of the data word `g_game` holds, read at the moment of the call. When that
address is 0 the counter reads 0.

### The load region

The region is `load_data` of the manifest: base 269484032 (0x10100000) and 67108864 bytes (`kit:docs/module-abi.md`,
section 2.1). The module reads and writes its bytes by address; it keeps no state of it but the three load words.

### Parsed files

The records of a TDF file, and the text of a file while it is being read, are allocations of the block, made and freed as `SimAlloc` and `SimFree` do
(4.3 and 4.4: where they lie, how many there are, how much space they take and which free space serves them are the module's own and are not judged; the outcome of a block that cannot hold a large file is Unrecorded). They stay until a `TdfFile_Destruct` or a later
`TdfFile_LoadFile` of the same file frees them, across calls and ticks, and a capture of the block carries them. The module keeps nothing else of a file: the layout is the caller's, and a
record is known by its address. A file that no `TdfFile_Destruct` unloads leaves its records allocated, which nothing judges
(`kit:docs/module-abi.md`, section 9.3, "The parsers in the engine module"). The frame tables and cursors of the GAF slots are not the module's state: the tables are load data, and a
cursor is 12 bytes of the caller's memory.

## 4. Behaviour

Within one call only the order of import calls is observable. The block writes are compared at the end of the call, so
the order they are listed in carries no meaning. The module makes no import call except `engine_host.Fail`,
`Log` and `TestMode`, and, in `TdfFile_LoadFile` only, `files.LengthByName` and `files.ReadAt` (4.10; their order and number of calls are Unrecorded). A call that ends the run with `Fail` does not return to the module; what the module wrote before
it is not judged.

Every size, count and address argument is an unsigned 32-bit value unless a slot says otherwise. In `LoadAlloc` a size is rounded up to a multiple of 8 as a
number, not in 32 bits: the rounding does not wrap, so a size near 4294967295 stays above any region. The ranges below are the
contract: an argument outside a range a slot states is outside it, and no module and no vector passes one.

### 4.1 `GameRand(stream)`

`stream` is 0 (the main stream, `RAND_STREAM_MAIN`) or 1 (the load stream). The word of the stream at the head (0x10 or
0x14) becomes the next word of section 5, and the result is the draw of section 5.

The shuffle of a range (`specs/engine-core.md`, section 5) is the core's: each of its draws is a `GameRand` draw of section 5
of this spec, and the module has no shuffle slot.

Any other `stream` is a malformed argument (`kit:docs/module-abi.md`, section 9.3): the result is 0 and no word changes.
No module and no vector passes one.

### 4.2 `RandomInt(range)`

`range` is a signed 32-bit value. With a range below 2 the result is 0 and the generator's word is left as it is.
Otherwise the word `SimGlobals.g_randomSeed` becomes the next word of section 5 and the result is the draw of section 5,
which is below `range`.

### 4.3 `SimAlloc(size)`

The result is the address (the block's base, the data word `g_blockBase`, plus a block offset) of `size` bytes of the
block, 8-byte aligned and all 0, which no other live allocation overlaps and which stay until they are freed, across
ticks. A size of 0 is allocated like any small size: it returns a new address that is never null, which `SimFree` takes
back. Which free space of the block serves the call is the module's own (`specs/engine-core.md`, section 3, "Pointers are IDs").

**Capacity.** The block's space for allocations is the space inside the block above its head (the first 64 bytes), up to the block's size
(the word at 0x18). A size from 0 to the block's size is in the contract. How much space an allocation takes besides its size, which
free space serves a call and where an allocation lies are the module's own and are not judged, as the allocator's words at 0x00 to 0x0c
are not. A request the block cannot hold ends the run without a trap:
`Fail` with the message of `kit:docs/module-abi.md`, section 13, "The sim block runs out", whose `size` is the word at 0x18 and
whose `ceiling` is `block_max` of the manifest, 268435456; both are printed in decimal.

### 4.4 `SimFree(address)`

- A null address changes nothing.
- An address inside the block that is not a live allocation (never returned by `SimAlloc` or `SimRealloc`, or already
  returned) changes nothing and does not trap. Live is a fact about the calls the module has answered, not about the
  bytes at the address, which are the caller's.
- An address that is not null and not inside the block (below the block's base or at or above its base plus its size) is
  refused: `Fail` with the text of section 13 for `SimFree`'s pointer outside the sim block, the whole text from `import SimFree: ` on.
- Otherwise the allocation is returned to the block. Its bytes are free to be reused; the next allocation of them is zeroed
  again.

### 4.5 `SimRealloc(address, size)`

| `address` | `size` | Result |
| --- | --- | --- |
| null | any | as `SimAlloc(size)` (4.3), a size of 0 included |
| not null, outside the block | any | `Fail` with the text of section 13 for `SimRealloc`'s pointer outside the sim block, from `import SimRealloc: ` on |
| inside the block, not live | any | 0, and nothing changes (`kit:docs/module-abi.md`, section 9.3, "A malformed argument") |
| live | 0 | the allocation is freed as `SimFree` frees it (4.4); the result is 0 |
| live | above 0 | the address of the resized allocation, 8-byte aligned, which may differ from `address` |

For a live allocation and a size above 0: the bytes up to the smaller of the old and the new size are kept; those past the
old size (the size the allocation was last asked for, not the space it holds) are 0; and when the result differs from
`address`, `address` is returned to the block as `SimFree` returns it. The new size is then the size the allocation
holds for a later call. A size from 0 to the block's size, as in 4.3, is in the contract; one of those the block cannot hold ends the run as in 4.3.

### 4.6 `RecordSimEvent(kind, flags, args, count)`

The call changes nothing, and the host never sees an event, in these cases:

- `kind` (unsigned, so 4294967295 is above 35) is 24 or above 35, which are no `SimEventKind` of `kit:interfaces/sim_events.h` (`record_event_kind`, `record_event_kind_24`);
- `count` is above 0 and `args` is null.

A kind of 1 to 23 or of 25 to 35 and kind 0 (`SIM_EVENT_NONE`) are queued alike (`record_event_kind_zero`: kind 0 with one argument, 5, is recorded as any kind is).

When the word at 0x2c is 0 the block has no queue: in a test-mode run (`engine_host.TestMode`) the call ends the run with
`Fail` and the message of section 19, "What each slot does", for a block with no queue; in a live run it returns at once and
counts nothing.

`count` from 0 to 12 is in the contract (an event of 12 arguments is two records). The event is recorded as `kit:docs/sim-events.md`, "The record" and "The queue", say, and as section 5 states it:
it needs `max(1, ceil(count / 6))` records. When the queue has room (`tail` - `head` + the records the event needs is at most
4096) the records are written at ring indices `tail` mod 4096 and the next ones, and `tail` grows by the number of records.
When it has not, nothing of the event is written and the call asks `engine_host.TestMode`:

| Mode | Result |
| --- | --- |
| test (1) | `Fail` with the message section 19 gives for a full queue |
| live (0) | `dropped` grows by 1 and the call returns |

The buffer's size is checked by the host before the call (`kit:docs/module-abi.md`, section 13, "the buffer runs past the
module memory").

### 4.7 `SimCaptureAlloc(bytes, offset)`

`bytes` from 0 to 2097152 is in the contract.

- A null `offset` gives the result 0 and writes nothing; this is checked first, before the arena's word.
- When the word at 0x30 is 0 the block has no arena: in a test-mode run the call ends the run with `Fail` and the message of
  section 19 for a block with no arena; in a live run it returns 0 and writes nothing.
- Otherwise the size is `bytes` rounded up to a multiple of 8. When `used` plus that size is at most 2097152, the call zeroes
  the size's bytes at the arena's offset `used`, writes `used` to the word at `offset`, adds the size to `used`, and returns the
  address of the first of those bytes: the block's base plus the arena's block offset plus 16 plus the old `used`. The arena's
  third and fourth header words are the module's own (section 19), and the head words 0x34 to 0x3c are left as they are ("Larger sizes" of section 3 reads the first two).
- When it does not fit, nothing is reserved and the call asks `engine_host.TestMode`: in a test-mode run it ends the run with
  `Fail` and the message section 19 gives for a full arena; in a live run it adds 1 to the arena's `dropped`, writes nothing and
  returns 0.

A size of 0 reserves nothing and returns the address at `used`.

### 4.8 The load: `LoadBegin`, `LoadEnd`, `LoadAlloc`

`LoadBegin(kind)` and `LoadEnd(kind)` take an `EngineLoadKind` (`kit:interfaces/engine.h`): 0 the process-start load, 1 a match load,
2 a reload. The host calls them where `kit:docs/module-abi.md`, section 18.4, opens and closes a bracket.

- `LoadBegin(kind)`: when the depth word is 0, `kind` is 1 and the mark is above 0 (a process-start load has closed), the fill mark
  takes the mark's value; with a mark of 0 it is left as it is. Then the depth grows by 1.
- `LoadEnd(kind)`: the depth falls by 1; when it has become 0 and `kind` is 0, the mark takes the fill mark's value. A call at
  depth 0 changes nothing.
- `LoadAlloc(size)`: at depth 0 it ends the run with `Fail` and the text of section 13 for a `LoadAlloc` outside a load. Otherwise the allocation's
  size is `size` rounded up to a multiple of 8, and 8 when that is 0. When the fill mark plus that size exceeds 67108864, the call ends
  the run with `Fail` and the text of section 13 for a full region. Otherwise it zeroes the allocation's bytes at the region's offset equal to
  the fill mark, adds the size to the fill mark and returns the region's base plus the old fill mark. The bytes of the region the
  module has not allocated are not touched. Any `size` from 0 to 4294967295 is in the contract (the kit's vectors give 2147483647 and 4294967295, which the region
  cannot hold): a size the region cannot hold, 4294967295 included, is full.

Each time the outermost bracket of kind 0 closes the mark is taken again; `LoadEnd` acts on the `kind` it is given, and a `kind` different
from its `LoadBegin`'s, or a `kind` other than 0, 1 or 2, is outside the contract. The module reads the load words from the block at each call, so a block restored from a
capture holds whatever those words were in the capture. The fill mark starts at 0, so the first allocation of a process, the class word table the host writes through this slot inside a
bracket it opened before, lies at the region's base (`kit:docs/module-abi.md`, section 18.4). Brackets of different kinds nest in any
order.

### 4.9 The world views

The 26 world view slots of section 2 answer the imports of the same name of the two world views of the kit: `econworld`,
the `EconomyWorldView` of `kit:interfaces/economy.h` (major 5), and `pathworld`, the `PathWorldView` of
`kit:interfaces/pathfinding.h` (major 4), in the sense of `kit:docs/module-abi.md`, sections 4.2, 9.2 ("A world view answered
by a module") and 19. Economy and pathfinding call them; to those modules nothing changes but who answers.

Three calls are not the module's: `econworld.Emit`, which publishes through the routes, and `pathworld.BeginSearch` and
`pathworld.EndSearch`, which deliver a pending inbox and call the map module. The host answers them, and the module has no slot
of those names. `Tick`, `FirstUnit`, `LastUnit` and `NextUnit` are calls of both groups with the same kinds and the same
behaviour, so each is one slot that answers both. A later major of either header that changes one of the four splits its slot
into two (`kit:docs/module-abi.md`, section 19); this spec is written for the majors of section 8.

**What every one of the 26 slots does.** It reads the state block, writes nothing but what its arguments point to (the buffers
of section 2), keeps nothing from one call to the next, calls no import and never refuses or ends the run: the host's checks of an
argument come before the slot runs (`kit:docs/module-abi.md`, section 9.2). An argument outside the ranges the importing modules
use (`specs/economy.md`, `specs/pathfinding.md`) is outside the contract: a player outside 0 to 9 for a call that takes
one, a unit that is not the block offset of a record of the unit table, a class that is not the block offset of one of the 32
movement class records, a cell a call does not say it takes, a class index below 0 or above 31, a `Seen` cell outside the visibility grid, a `UnitInfo` or `UnitState` of the record one past the unit table (what `NextUnit` of the last player's last slot gives). The slots read the records below, as `kit:layout.json` places
them (a field's offset in its record, and for a bit its place in the word):

| Record | Field | Offset | Type |
| --- | --- | --- | --- |
| `Game` | `players` (10 `Player` records of 331 bytes) | 7011 | |
| | `numPlayers` | 10812 | u16 |
| | `netGameFlags` | 10820 | u8 |
| | `width`, `height` | 82483, 82487 | i32 |
| | `tidal` | 82535 | f32 |
| | `visibilityMask` | 82547 | block offset of u16 entries |
| | `cells` | 82567 | block offset of `Cell` records of 13 bytes |
| | `unitsPerPlayer` | 82767 | u16 |
| | `units` | 82775 | block offset of the first `Unit` record |
| | `unitDefCount` | 82831 | i32 |
| | `defs` | 82843 | block offset of `UnitDef` records of 585 bytes |
| | `windStrength` | 229086 | f32 |
| | `difficulty` | 229102 | i32 |
| | `ticks` | 232007 | i32 |
| `Player` | `active` | 0 | i32 |
| | `info` | 39 | block offset of a `PlayerInfo` |
| | `unitsBegin`, `unitsEnd` | 103, 107 | block offsets of `Unit` records |
| | `type`, `index` | 115, 326 | u8 |
| | `allied` | 264 | 11 bytes |
| | `unitsCreated` | 320 | i32 |
| | `unitCount` | 324 | u16 |
| | `flags` | 329 | u16 |
| `PlayerInfo` | `kind` | 148 | u8 |
| | `shareMetal`, `shareEnergy`, `shareMapping` | 151, bits 1, 2 and 5 | |
| `Unit` (280 bytes) | `motion` | 0 | block offset of a `UnitMotion` |
| | `extraction` | 88 | 32 bits |
| | `heading` | 102 | i16 |
| | `cell`, `footprint` | 118, 126 | two i16 (x, y) |
| | `player` | 150 | block offset of a `Player` |
| | `script` | 154 | block offset, 0 for none |
| | `unitDefIndex` | 166 | u16 |
| | `workTime` | 176 | i32 |
| | `playerIndex` | 255 | u8 |
| | `buildLeft` | 260 | 32 bits |
| | `activateFlags` | 270 | u8 |
| | `flags` | 272 | u32 |
| `UnitMotion` | `movementClass` | 4 | block offset of a movement class record |
| `UnitDef` | `energymake`, `energyuse`, `metalmake`, `extractsMetal`, `windgenerator`, `tidalgenerator`, `cloakcost`, `cloakcostmoving`, `energystorage`, `metalstorage` | 450 to 486, 4 apart | f32 |
| | `makesMetal` | 557 | u8 |
| `Cell` | `metal` | 7 | u8 |
| `MovementClass` (16 bytes) | `name` | 0 | 32 bits |
| | `footprintX`, `footprintZ` | 4, 6 | i16 |
| `SimGlobals` | `g_movementClasses` (32 `MovementClass` records) | 676 | |
| | `g_passMaps` (32 `PassMap` records of 32 bytes: `width` at 16, `height` at 20, `cells` at 24, a block offset of u32 words) | 48188 | |

`Game` is the record `g_game` addresses and `SimGlobals` the one `g_simGlobals` addresses (section 3): those two data words hold linear addresses.
Every other reference between records (a `Ref` field, a unit, a class) is a block offset, counted from the block's base, the data word `g_blockBase`
(`kit:docs/module-abi.md`, section 8.2), so reading one means adding the base. A "unit" the world view
passes and returns is the block offset of its `Unit` record, 0 for none; slot *k* of the table is the record at `Game.units` +
280 *k*, slot 0 included. A movement class is the block offset of its `MovementClass` record, and its *index* is that offset minus
the block offset of the first record of `g_movementClasses`, divided by 16; the class's pass map is record *index* of `g_passMaps`.

**The unit walk: `FirstUnit(player)`, `LastUnit(player)`, `NextUnit(unit)`** (both groups). `FirstUnit` returns `Player.unitsBegin`
and `LastUnit` `Player.unitsEnd` of player `player`, each as it is: the offsets of the player's first and last slot, both
slots of the player's range (`specs/players.md`). `NextUnit` returns `unit` + 280, the record after it in the table, with no test
against the end of the player's range: after a player's last slot it is the next player's first, which the walk neither skips nor
wraps. A caller that walks stops when it has seen `LastUnit`. A unit removed between two calls changes nothing of what `NextUnit` gives, and
`UnitInfo` of its slot answers 0 (below).

**`econworld`.**

- **`Tick()`** returns `Game.ticks` as an unsigned word, for `pathworld.Tick` too.
- **`Difficulty()`** returns `Game.difficulty`. **`Wind()`** returns `Game.windStrength` and **`Tide()`** `Game.tidal`, each as the
  float it holds, bit for bit. (Every recording holds +0.0 for both.)
- **`SharingEnabled()`** returns 1 when bit 0 of `Game.netGameFlags` is set, or when the run is a test-mode run (`engine_host.TestMode`
  returns 1) whose scenario has a remote slot (`kit:docs/scenario-format.md`, section 3.4), and 0 otherwise. The reading here is that a remote slot is one of the ten player records with `Player.type` 3, active or not; the kit does not say it (Unrecorded). A live run with a remote player and bit 0 clear, and any run that gives 0, are Unrecorded.
- **`PlayerInfo(player, out)`** fills `EconPlayerInfo` from the record of the player: `active` is `Player.active` as it is, `controller`
  `Player.type` and `index` `Player.index`. With *i* the record `Player.info` names (0 for none, which makes the next four 0):
  `human` is 1 when `PlayerInfo.kind` of *i* is 1; `shareMetal`, `shareEnergy` and `shareMapping` are its bits 1, 2 and 5 of the byte at 151.
  `inGame` is 1 when `Player.unitCount` is not 0 or `Player.unitsCreated` is 0, and 0 otherwise; `storage` is bit 0 of `Player.flags`.
- **`Allied(from, to)`** returns 1 when byte `to` (0 to 10, the eleven bytes of the field) of `Player.allied` of player `from` is not 0, else 0.
- **`UnitSlot(unit)`** returns (`unit` − `Game.units`) divided by 280, as a signed int.
- **`UnitInfo(unit, out)`** fills `EconUnitInfo` from the record, whether or not the unit is in play: `player` is `Unit.playerIndex`; `type`
  `Unit.unitDefIndex`; `structure` bit 29 of `Unit.flags`; `active` bit 0 of `Unit.activateFlags`; `cloakOn` bit 11 of `Unit.flags` (the bit
  that `Unit.cloakOn` is); `cloakBlocked` bit 12; `moving` 1 when bit 2 or bit 3 of `Unit.flags` is set (`kit:layout.json` names those two bits `unknown_110_2`, so the kit does not define them; the recordings carry no `Unit.flags`, so no recording confirms the reading (Unrecorded), and the bit 16 that the layout calls `moved` is not it); `workTime` `Unit.workTime` read as unsigned; `buildLeft` and `extraction` the two words as they are;
  `cellX`, `cellY`, `footprintX` and `footprintY` the four 16-bit values of `Unit.cell` and `Unit.footprint`, sign-extended;
  `hasScript` 1 when `Unit.script` is not 0. It returns 1 when bit 28 of `Unit.flags` is set (the unit is in play) and 0 otherwise. A
  slot no unit occupies has `Unit.flags` 0 and every field but `playerIndex` 0, and the recordings show it: result 0, `player` the
  slot's and every other member 0 (`i econworld.UnitInfo Unit#254 = 0`, then `o uinfo (1,0,0,0,0,0,0,0,f32:0x00000000,f32:0x00000000,0,0,0,0,0)`).
  A removed unit's other members are not judged.
- **`TypeInfo(type, out)`** fills `EconTypeInfo` with the ten floats of element `type` of `Game.defs` (`energymake`, `energyuse`, `metalmake`,
  `extractsMetal`, `windgenerator`, `tidalgenerator`, `cloakcost`, `cloakcostmoving`, `energystorage`, `metalstorage`, in that order), as they
  are, then `makesMetal` as an int. A `type` from 0 to `Game.unitDefCount` − 1 is the contract.
- **`CellMetal(x, y)`** returns `Cell.metal` of cell *y* × `Game.width` + *x* of `Game.cells`, as an unsigned byte, when 0 ≤ *x* < `Game.width` and
  0 ≤ *y* < `Game.height`, and −1 otherwise (`specs/los_radar.md`, `GetMapCell`).

**`pathworld`.**

- **`SearchStepLimit()`** returns the word at 0x1c of the block's head, unsigned: the search steps per tick the match sets
  (`kit:docs/scenario-format.md`, the key `search_steps` and the `search` console command, which the host writes there whenever the setup or the
  command sets it; the slot reads the word at each call), or 0 for none. Every recording holds 0, and no
  vector or recording judges another value: Unrecorded.
- **`PlayerCount()`** returns `Game.numPlayers` and **`UnitsPerPlayer()`** `Game.unitsPerPlayer`, each as an unsigned 16-bit value.
- **`IsPlaying(player)`** says whether the player is in the match and plays: it returns 1 when 0 ≤ `player` < 10 (signed), `Player.active` is not 0, `Player.type` is 1, 2 or 3 and `Player.index` is not
  10, and 0 otherwise, for any `player`.
- **`UnitState(unit, out)`** answers whether the slot's unit has a movement class, from its definition, motion and class alone, not from bit 28 of
  `Unit.flags` as `UnitInfo` does (whether a removed unit that keeps them gives 1 is Unrecorded). It returns 0, writing nothing, when `Unit.unitDefIndex` is 0, or `Unit.motion` is 0, or the
  `UnitMotion.movementClass` of its record is 0. Otherwise it writes `PathUnitState` and returns 1: `player` is the index in `Game.players` of the
  record `Unit.player` names (its block offset minus the block offset of the first record of `Game.players`, divided by 331; 0 when `Unit.player` is 0); `cell` the two 16-bit values
  of `Unit.cell`; `heading` `Unit.heading` as unsigned 16 bits; `moveClass` the `UnitMotion.movementClass` offset; `footprintX` and
  `footprintY` the `MovementClass.footprintX` and `footprintZ` of that class, sign-extended to 32-bit words (half cells).
- **`MoveClass(index)`** returns the block offset of record `index` (0 to 31) of `g_movementClasses`, or 0 when the number is unused: the kit does not
  say what unused is, and the reading here is that the record's `name` word is 0 (Unrecorded).
  (The pathfinding module never calls it, and no recording or vector does: Unrecorded.)
- **`InBounds(class, x, y)`** and **`Pass(class, x, y)`** answer from the pass map of the class's index (the pass map words of `specs/map.md`): `InBounds` is 1 when *x* < `width` and *y* < `height` of that pass map, both compared as unsigned, and 0 otherwise; `Pass` is the 2-bit
  value of word `width` × ⌊*y* / 16⌋ + *x* of the map's `cells`, at bit 2 × (*y* mod 16), a result 0 to 3 (2 is never stored). Neither looks at
  the map's `defined`, and `Pass` is asked only for a cell inside the map.
- **`SeenSize(width, height)`** writes `Game.width` shifted right by 1 (arithmetic) to the word `width` points to and `Game.height` shifted
  right by 1 to the word `height` points to.
- **`Seen(player, x, y)`** returns 1 when bit `player` of u16 entry *y* × (`Game.width` >> 1) + *x* of `Game.visibilityMask` is set, else 0.
- **`LineOfSight`**, given a class and two cells (*x0*, *y0*) and (*x1*, *y1*), returns 1 when every cell the straight segment between the
  centres of the two cells crosses, both ends included, has a pass value of at least 1 (the 2-bit value of the map's words, as for `Pass`), and 0 otherwise; two equal cells make a segment
  of that one cell. Which cells the segment enters is decided exactly, with no rounding; a call with an end cell outside the class's pass map answers 0. Where it passes
  exactly through the corner shared by four cells, the two cells beside the corner that it does not enter must also have a pass value of at least 1, and the segment then goes on into the cell diagonally across, one of the cells it crosses. (The pathfinding module never calls it, and no recording or vector does: Unrecorded.)
- **`TerrainPass(class, x, y)`** returns 0 when the cell is outside the class's pass map (its *x* not below `width` or its *y* not below `height`, both unsigned), and otherwise the footprint value of the class at (*x*, *y*) as `specs/map.md`
  gives it, from the terrain and the features alone: each cell's pass value without its condition on a unit standing on the cell, from the cell,
  feature and class fields that `specs/map.md` names there (`Cell.high` at 5, `Cell.low` at 6, `Cell.feature` at 8, `Cell.offsetY` at 10 and
  `Cell.offsetX` at 11; `Game.features` at 82543, records of 256 bytes with the flags byte at 254, `Game.featureCount` at 82515 and `Game.seaLevel` at 82559; the
  class's limits in its `PassMap` record, `specs/map.md`), and bounded by `Game.width` and `Game.height` as that footprint value is. (The pathfinding
  module never calls it, and no recording or vector does: Unrecorded.)

### 4.10 The parsers

The 12 parser slots of section 2 answer the `services` imports of the same name (`kit:interfaces/services.h`), as `kit:docs/module-abi.md`, section 9.3,
"The parsers in the engine module", and section 19 say: the importers see the same names, kinds, majors and refusal texts whichever answers. The modules that import them are listed in `kit:wasm/modules.json`: `wind_meteors` (`BuildDataPath` and the seven TDF services), `weapons`, `features`, `los_radar`, and, for some of the TDF services, `players` and `mission`. The host's own checks of an import's arguments come before the slot (`kit:docs/module-abi.md`, section 19,
"How the others reach it"), so a slot never sees a string that runs past the memory, a buffer that does not fit or a cursor that runs past the end of the memory.
No parser slot calls an import but `files.LengthByName`, `files.ReadAt` and `engine_host.Fail`, and `Fail` only for the refusals named below.

**Records and handles.** A record, for the module, is the address of an allocation of the block that is not null; two live records have two addresses. The
host keeps the handles of `kit:docs/module-abi.md`, section 8.1: before a `TdfRecord_*` slot it checks the handle and passes the record's address as the first argument;
before `TdfFile_Destruct`, `TdfFile_LoadFile` and `TdfFile_SelectRecord` it turns the handles in the layout's `root` and `current` words into addresses (`TdfFile_Construct` reads neither word), and after each of the four `TdfFile_*` slots it turns the addresses the slot left there into
handles; at `TdfFile_Destruct` it releases the handles of the file's records. So the module reads and writes addresses only, and a handle's number, the
table's size of 32 and the refusals of an unknown, a null and a stale handle (frozen `host` vectors `import_unknown_handle`, `import_null_handle`, `import_stale_handle`,
`handles_32` and `handles_full`) are the host's. A `TdfRecord_*` slot is called with the address of a live record only: a read through the handle of a record of a destroyed file is refused by the host (`tdf_destruct`), and a read through the handle of a record that a second `TdfFile_LoadFile` freed is outside the contract (no module and no vector does it). A select
or a read on a file that has no root (never loaded, or unloaded) is outside the contract: no module and no vector does it.

#### `BuildDataPath(buffer, dir, name, ext)`

Writes into the buffer, with a 0 byte after it, the text `dir`, a backslash and `name`; then, when `ext` is neither null nor empty, cuts that text at its last full stop (when it has
one, whether it lies in `dir` or in `name`) and appends a full stop and `ext`. It returns `buffer`, and writes nothing past the 0 byte. A null `dir` or `name` is outside the contract (Unrecorded: no recording or vector passes one). No language directory is tried: the path is
the plain one in every run (`kit:docs/module-abi.md`, section 18.3, "The data language directory"). The calls never fail.

#### `TdfFile_Construct(file)`

Writes 0 to `root`, `current` and `flags` of the layout (the vectors write the words after it, not before: what a layout that held other words gets is Unrecorded).

#### `TdfFile_Destruct(file)`

Frees every record of the file (the root and all records inside it) (only the freeing of the file's records is judged, as for what `TdfFile_LoadFile` allocates for the bytes), and writes 0 to `root`, `current` and `flags`. With a root of 0 it frees nothing and writes the same (Unrecorded: no vector destroys a file that was never loaded).

#### `TdfFile_LoadFile(file, path)`

1. Asks `files.LengthByName` for the size of the file `path` names, and returns 0, changing nothing of the file, when the size is 0 (no file has that name, or it is empty).
2. Otherwise reads the whole file with a `files.ReadAt` of that size from position 0 into a buffer it allocates (that it is one call is Unrecorded). When the read gives no buffer, the call returns 0 and changes nothing of the
   file (Unrecorded: no vector or recording has a file that has a size and cannot be read).
3. Reads the bytes as a TDF text (below). When it parses, the file's old records, if it had any, are freed, `root` becomes the address of the new root record, `current` becomes 0, `flags`
   becomes 0, and the call returns 1. `flags` is 0: no module reads that word (`kit:docs/module-abi.md`, section 9.3).
4. When it does not parse, the call ends the run with `Fail` and the text below.

Whatever the call allocates for the bytes is freed no later than the file's `TdfFile_Destruct`, which frees what the module holds for the file (`kit:docs/module-abi.md`, section 9.3); when is not judged. A file the block cannot hold (the bytes, then the records) ends the run as 4.3 says for an allocation the block cannot hold.
A path is read as it is given (the `files` service resolves the backslashes, the case and the archives: `kit:docs/files-gate.md`); the module does not change it.

**The TDF text.** The text is the bytes read, up to the first 0 byte if the file has one (Unrecorded: no fixture has a 0 byte).
Every comment is blanked before any item is read, and the rest is read as items, as follows.

*Comments.* First every comment is blanked, in one pass from the start of the text and wherever a comment mark lies, a name or a value included (the text `a//b` has a comment from its first `/`): a `//` and the rest of its line, up to
but not including the line's line feed, becomes spaces, and so does a `/*` and everything up to and including the first `*/` after it, line feeds included (what a `/*` with no `*/` after it blanks is Unrecorded). The star of the opening `/*` is not the star of a `*/`: `/*/` does not close a comment, `/**/` does. A `/` that opens no comment is kept. The fixtures record a `//` line and a block comment that spans lines and ends before a field; the other cases of this passage (a mark inside a name or a value, `/*/`, `/**/`, a lone `/`) are Unrecorded.

*Records.* The root record has the name `root`, and a record's body is a run of items, each after any run of spaces, tabs, carriage returns and line feeds:

| The next character | The item |
| --- | --- |
| `[` | a record: its name is the text between the `[` and the first `]` that follows it anywhere in the text, trimmed (below); after the `]`, spaces and the like may come, and then a `{` is required; the text after the `{` is the body of the new record, a child of this one, in file order, which ends at its `}`; reading goes on after that `}` |
| `}` | the end of this record's body; in the root it ends the whole reading, and whatever follows is not read (Unrecorded: no fixture has a `}` outside a record) |
| the end of the text | the end of the body; in the root it ends the reading, and inside a record it is a parse error (below) |
| anything else | a field: its name is the trimmed text from here up to the first `=` that follows anywhere in the text, its value the trimmed text after that `=` up to the first `;` that follows it anywhere in the text; reading goes on after the `;` |

Trimmed text is the text without the spaces, tabs, carriage returns and line feeds at either end; text with nothing else is empty. A name and a value keep every other
byte, a space inside them included (`Spaced key` is a name, `a = b` a value: `kit:reference/files/formats.json`, vector `tdf`). The `=`, `;`, `]` searches are over the rest of the text, not the line
or the record, so a `;` or `=` that lies after a `}` is the one a field before it takes (Unrecorded beyond the fixtures below).

*What a record keeps.* A record keeps its records in file order, and its fields so that a lookup finds what this rule gives (only lookups observe them). Reading a field *n* = *v* into a record that has fields already:
let *G* be the fields already kept whose names equal *n* when ASCII letters are compared without case, in list order. When *G* is empty the field is kept. When the first of *G* has exactly the name *n*, case
included, its value becomes *v*. Otherwise the field is kept as a new one placed before the first of *G*. So `Name`, `name`, `Name` keep three fields, the last `Name` first,
and a name read again with the case of the first of its group replaces that field's value (`kit:docs/files-gate.md`, "The TDF reading": the same rule, as the sorted list the file reading shows). A lookup of a key takes the first field of its *G*.

*Errors.* A text that fails ends the run (`Fail`) with `Parse error in .TDF File! ` and the cause, then ` - name = '` and the name of the record being read when it failed (`root` for the root, the trimmed name for another), `' from file ` and the path as it was
given to the slot. The causes are a field with no `=` after it, whose cause text is `Data field - '=' not found` (judged by `tdf_parse_error`: `Parse error in .TDF File! Data field - '=' not found - name = 'Meteor' from file gamedata\bad.tdf`); a field with no `;` after its `=`; a `[` with no `]` after it; a `]` not followed by a `{`; and the end of the text inside a record. For each of the last four the run ends the same way with a cause text of its own, which is Unrecorded: the kit stores only the first cause's text, so a module's text for the others is not judged.

#### `TdfFile_SelectRecord(file, name)`

Looks for the first record, in file order, whose name equals `name` ignoring ASCII case, among the records of the record `current` holds, or of the root when `current` is 0. When it finds one, `current`
becomes its address and the result is 1; when it finds none, `current` becomes 0 and the result is 0, A select never changes `root` or `flags`.

#### `TdfRecord_GetFieldInt(record, key, default)`

When the record has a field for `key` (the lookup of "What a record keeps"), the result is its value read as a C integer: after any leading white space, an optional sign and the decimal digits that follow, whatever follows the digits ignored, and 0 when there are no digits (`0x10` reads 0, `42abc` 42, an empty value 0:
`kit:docs/files-gate.md`, "The TDF reading"). Otherwise it is `default`. A field that is present with an empty value gives 0, not the default. A value above the 32-bit range is Unrecorded.

#### `TdfRecord_GetFieldDouble(record, key, default)`

The same with the value read as a C double: after any leading white space, an optional sign, the digits with an optional fraction and exponent, whatever follows ignored, 0 when it starts with no number (`42abc` 42, `0x10` 0, a word 0, `1.5`, `7.25`, `0.15`: the nearest double
of the text for the values the kit stores in `kit:reference/files/formats.json`, vector `tdf`, which gives the 64 bits of each). The read of an exponent, of more than 17 digits, of a word such as `inf` or `nan` and of a field that is not a number but starts with a sign or a point is Unrecorded. A missing field gives `default`, as it was passed.

#### `TdfRecord_GetFieldString(record, dst, key, size, default)`

When the record has a field for `key`, the call writes at `dst` the value cut to its first `size` - 1 bytes and a 0 byte, and returns 1. What the call writes after that 0 byte, up to `size`, is Unrecorded
(no vector reads it). When there is none, it returns 0: with a `default` that is not null it writes that text whole, with its 0 byte, whatever `size` is (the host has checked that it fits the memory, not `dst`'s `size`: `import_default_past`), and with a null `default`
it writes nothing.

#### The GAF services

A **frame table**, or **animation**, is load data: an address of the load region (`kit:docs/module-abi.md`, section 2.1 and 7.1). Its bytes: a 16-bit frame count at offset 0; at offset 2 the loop byte, 0 for an animation that does not loop; and for frame *i*, from the offset 40 + 8*i*, a 32-bit address (the frame, in the same region or 0)
then a 16-bit duration in ticks (the other two bytes of the second word are not read). No other byte of a table is read. A **cursor** is 12 bytes of the caller's memory: the frame index (16 bits) at 0, the ticks left (16 bits) at 2, the loop byte at 4, the
address of the animation (32 bits, 0 for none) at 8; the bytes 5 to 7 are not read or written.

**Load addresses.** A frame table, an animation (an argument or the one a cursor holds) and a frame address a table gives that is not 0 must lie in the used part of the load region, from its base to its base plus the fill mark (the word at 0x24 of the head). One that does not ends the run with `Fail`
and `load_data: ` followed by the address in lower-case hexadecimal, with no prefix or leading zeros, and ` is not a load address` (`kit:docs/module-abi.md`, sections 9.3 and 13; vector `gaf_not_load_address`: `load_data: 14000000 is not a load address`, an address past the fill mark; an address exactly at the fill mark, or one just past it, is Unrecorded). The check is on the
address alone, not on the frame count or the entries: an address inside the used part that lies in no allocation or copy is outside the contract (no module and no vector passes one), and so is a table whose count or entries run past its allocation. A 0 address is never refused. An address below the region's base is refused with the same text. The animation of `InitGafSequence`, of `StepGafSequence` (the one its cursor holds) and of `GetGafSequenceFrame` is checked the same way as a table.

- **`GetGafFrame(table, index)`**: with a null table the result is 0 and nothing else happens. Otherwise the table is checked first, even when the index is out of range (Unrecorded); then, for an index that is negative or not below the frame count, the result is 0; else the result is the frame address in entry *index*,
  after the check of a frame address that is not 0 (a frame address that is 0 gives 0). It changes nothing. (Judged: `gaf_frame_null_table`; and the recordings of `weapons` and `los_radar`.)
- **`InitGafSequence(cursor, animation, index)`**: with a null cursor, a null animation or a negative index nothing happens (`gaf_init_null_animation`). Otherwise, after the check of the animation, the cursor's frame index becomes `index` when it is below the animation's frame count and 0 when it is not (so an index not below the count starts the first frame), its ticks left
  becomes the duration of that frame, the cursor's loop byte (at 4) becomes the animation's loop byte (at 2), and its animation address becomes `animation`. An animation with a count of 0 is outside the contract.
- **`StepGafSequence(cursor)`**: with a null cursor the result is 0 and nothing happens (`gaf_step_null_cursor`). With a cursor whose animation is 0 the result is 0 and the cursor stays. Otherwise, after the check of the animation: with 2 or more ticks left, the ticks left falls by 1 and the result is 0; with 0 or 1 left the frame index grows by 1 and the result is 1,
  and then: when the new index is below the frame count, the ticks left becomes that frame's duration; when it is not and the cursor's loop byte is not 0, the index becomes 0 and the ticks left the first frame's duration; when it is not and the cursor's loop byte is 0, the animation address becomes 0 (the cursor keeps the
  ticks it had, and its index is the frame count: Unrecorded).
- **`GetGafSequenceFrame(cursor)`**: with a null cursor, or a cursor whose animation is 0, the result is 0 (`gaf_sequence_frame_null_cursor`); otherwise, after the check of the animation, the result is 0 when the cursor's frame index is not below the animation's frame count, and else the frame address in the entry of the cursor's index, after the check of a frame address that is not 0.
  It changes nothing.

The cursor's frame index and ticks left are 16-bit words and the frame count is read as an unsigned 16-bit word.

## 5. Exactness

- **A stream** (main at 0x10, load at 0x14) is one word *w*. A draw sets *w* = *w* × 214013 + 2531011 modulo 2^32 and
  returns (*w* >> 16) AND 0x7fff.
- **The generator of `RandomInt`**: *g* = `SimGlobals.g_randomSeed`; *q* = *g* div 127773 (unsigned), *t* = *g* × 16807 −
  *q* × 2147483647 modulo 2^32; when *t* read as signed is 0 or below, *t* becomes *t* + 2147483647 modulo 2^32; then *g* = *t*
  and the result is *t* mod `range`, both unsigned. The host seeds it with *s*: *g* = (*s* XOR 0x66e29572) OR 1.
  (`specs/engine-core.md`, section 5, "The random streams", gives the same.)
- **Records.** An event of up to six arguments is one record; of seven to twelve, two; in general one per six arguments, at
  least one. Record *r* (from 0) has `kind` the low 16 bits of the call's `kind`; `flags` the low 16 bits of the call's `flags`, kept as given including bit 15 (the core gate's vectors pass 32768 and 65535),
  for *r* = 0 and, for the others, those bits with 0x8000 set; `tick` as section 3 states; and arguments *6r* to *6r*+5,
  each 0 past `count`.
- **Ring indices** are `tail` mod 4096; the counters are 32-bit and only grow.
- **Sizes of the arena and the load region** are rounded up to a multiple of 8.
- **Texts** (observable): the messages of the full queue, the full arena and the absent queue and arena are those of
  `kit:docs/module-abi.md`, section 19, "What each slot does"; the two `load_data:` texts of `LoadAlloc` are section 13's.
- **Network stubs.** Each network slot sends nothing and writes nothing; `SendScriptCall` and `SendScriptCallByName` return 0.
- **Parsers.** The text of a TDF file is read as 4.10 states, the comments first; a field's name and value are trimmed of spaces, tabs, carriage returns and line feeds only. A lookup compares names with ASCII letters folded and no other byte folded (Unrecorded for bytes above 127). A text reads as an integer
  or a double as a C `atoi` and `atof` read it, to the digits that make a number. The default of `TdfRecord_GetFieldDouble` is returned as it was passed (Unrecorded for a NaN default).
- **GAF.** A table's count, a cursor's index and ticks left and a frame's duration are unsigned 16-bit words, a frame address and an animation address 32-bit words, all little-endian; the offsets are those of 4.10. The text of a refused address is `load_data: ` and the address in lower-case hexadecimal, with no prefix or leading zeros.
- **Paths.** `BuildDataPath` writes `dir` + `\` + `name`, and with an extension the path cut at its last `.` + `.` + `ext`: `gamedata\meteor` with `tdf` is `gamedata\meteor.tdf`.
- **The world views** (4.9) copy words: the floats `Wind`, `Tide`, the ten floats of `TypeInfo`, and `buildLeft` and `extraction` of `UnitInfo` are
  written with the bits they have in the block, with no arithmetic on them.

## 6. Quirks

- **Q1.** A size of 0 is a size like any other for `SimAlloc`, `SimRealloc` of null and `LoadAlloc`: each returns a new
  address that is not null, and `LoadAlloc` advances by 8.
- **Q2.** Seeding the generator of `RandomInt` sets the lowest bit of its word, so two seeds that differ only there give the
  same generator (`specs/engine-core.md`, Q2).
- **Q3.** `SimRealloc` zeroes the bytes past the size the allocation was last asked for, not past the space it holds: an allocation
  shrunk and grown again reads 0 where it grew.
- **Q4.** The kinds that `RecordSimEvent` ignores are 24 (a gap in the numbering) and everything above 35.
- **Q5.** A match load that opens before any process-start load has closed leaves the fill mark as it is.
- **Q6.** `NextUnit` of a player's last slot is not 0 and not the player's first slot: it is the record after the last, the first of the next
  player's, and for the last player one past its range (`walk_end`).
- **Q7.** `UnitInfo` answers 0 for a unit no longer in play but still fills `EconUnitInfo` from its record, so a caller that ignores the result
  reads whatever that record holds, which nothing judges (`walk_removed`).
- **Q8.** `pathworld.UnitState` takes `footprintX` and `footprintY` from the movement class and not from the unit's own footprint.
- **Q9.** Of two fields of a record that differ only in the case of their names, both are kept, and a lookup finds the one placed first by the rule of 4.10 (the one most recently kept as new), not the first in the file: `Name=first; name=second;` reads `second` (vector `tdf_values`).
- **Q10.** A field with no value reads as 0 as an integer and a double and as the empty text as a string, and does not take the default; `0x10` reads 0 and `42abc` reads 42.
- **Q11.** A comment mark blanks a comment wherever it lies, in a value too, before any field is read, so a `//` in a value ends it at the line's end.
- **Q12.** `TdfFile_SelectRecord` that finds nothing leaves no record current, and the select after it looks in the root.
- **Q13.** A second `TdfFile_LoadFile` into a file frees the first load's records and leaves no record current; a load of a missing or empty file changes nothing (`tdf_reload`, `tdf_not_read`).
- **Q14.** `StepGafSequence` of a cursor that is on its last tick on a frame that is not followed by one, in an animation that does not loop, gives up the animation (its address becomes 0) and returns 1; the cursor then shows no frame.
- **Q15.** `InitGafSequence` with an index not below the frame count starts the first frame, not the last.

## 7. Examples

Examples 1 to 4 and 13 to 20 are vectors of the kit's core gate that run the module's slots through the host; the rest are its recordings.

1. **A stream.** `kit:reference/core/rand.json`, `main-seed-1`: the host seeds the word at 0x10 with 1. The first `GameRand(0)`
   sets it to 1 × 214013 + 2531011 = 2745024 and returns 2745024 >> 16 = 41; the eighth leaves 1924036713. `load-seed-1`
   does the same at 0x14.
2. **The generator.** `int-seed-1`: seed 1 gives *g* = (1 XOR 0x66e29572) OR 1 = 1726125427. `RandomInt(0)` and `RandomInt(1)` give 0 and
   leave it. `RandomInt(2)`: *q* = 13509, *t* = 633464266, result 0; the next `RandomInt(2)` gives 1 and leaves 1557480483.
3. **Two records.** `kit:reference/core/events.json`, `two-record`: at tick 9 (`Game.ticks` 9), an event of kind 3, flags 1 and
   seven arguments leaves `tail` 2 and the records `[3, 1, 9, [18953, ...]]` and `[3, 32769, 9, [68075, 0, 0, 0, 0, 0]]`.
4. **A full queue.** `test-overflow`: 4095 one-record events and then one more leave `tail` 4096; the next call, in test mode, ends the run
   with the queue's text; in `play-overflow` it leaves `dropped` 1, then 2.
5. **The load region.** `kit:reference/core/host/`, vectors `load_alloc_exact` and `load_alloc_full_by_one`: the host's class
   word table (196 bytes, 200 rounded) takes the first 200 bytes, `LoadAlloc(62914560)` the next, and `LoadAlloc(4194104)`
   ends at 200 + 62914560 + 4194104 = 67108864 and is allocated; `LoadAlloc(4194105)` rounds to 4194112 and 67108872 exceeds the region,
   so it ends the run with `load_data: the region is full`. `load_alloc_full_unsigned`: `LoadAlloc(-1)` is the size 4294967295, which the region cannot hold.
6. **The mark.** `load_alloc_again`: the first match's `InitMeteors` allocates 24 and 40 bytes; the second match's load begins
   with the fill mark back at the mark, so it gets the same two addresses, in zeroed bytes.
7. **Allocation.** `alloc_zero`: `SimAlloc(0)` is not null; `free_twice`: a second `SimFree` of an address already returned
   does nothing.
8. **Ignored events.** `record_event_kind`: kind 36 changes nothing; `record_event_null_array`: kind 1 with a null array and
   count 3 changes nothing; `record_event_kind_24`: kind 24 changes nothing; `record_event_kind_zero`: kind 0 with one argument, 5, is queued;
   `capture_null_offset`: `SimCaptureAlloc(8, 0)` returns 0.
9. **A snapshot.** `kit:tests/replay/los_radar/ai-antinuke-intercept.txt`, `i services.SimCaptureAlloc 104 = snapshot#1` at the start
   of a drain interval: `used` is 0, so the offset is 0 and `used` becomes 104.
10. **The walk.** `kit:reference/core/host.json`, vectors `walk_empty`, `walk_end` and `walk_removed`: an economy fixture walks player 0's slots
    `Unit#1` to `Unit#3` with `FirstUnit`, `LastUnit`, `NextUnit` and `UnitInfo`, then calls `UnitInfo` on the slot after the last, and
    returns the slots it visited, plus 100 for each unit in play, plus 10000 when the slot after the last holds a unit in play. With no unit in
    play the result is 3; with `Unit#1` to `Unit#4` in play, 3 + 300 + 10000 = 10303 (`NextUnit` of `Unit#3` is `Unit#4`, not 0 and not
    `Unit#1`); with `Unit#2` removed (`flags` 0x221), 3 + 200 = 203 (the walk goes on past it, and `UnitInfo` answers 0 for it).
11. **A unit's state.** `kit:tests/replay/pathfinding/orders-move-attack.txt`, the call due at tick 181: `i pathworld.UnitState 3385864 = 1`,
    `o out (1,(210,87),1030,780,2,2)`: player 1, cell (210, 87), heading 1030, class 780 and footprint (2, 2). Then `i pathworld.SeenSize` gives
    `o width 112` and `o height 51` on a map of 224 by 102 cells, and `i pathworld.Seen 1 105 43 = 1` reads bit 1 of entry 43 × 112 + 105.
12. **A player's info.** `kit:tests/replay/economy/console-economy.txt`, `i econworld.PlayerInfo 0 = (1,1,0,1,0,0,0,1,1)`: active, controlled
    locally (1), index 0, human, sharing nothing, in the game, storage on. `kit:tests/replay/economy/edges-economy-targeting.txt`, the call
    at tick 5 of `UpdateMetalExtraction(Unit#2)`: `CellMetal(-1, -1)` is −1 (off the map), and a cell inside gives 3.
13. **A TDF read.** `kit:reference/core/host/tdf/gamedata/walk.tdf.txt` (read by `tdf_walk` and the vectors after it, the text of `walk.tdf`): `TdfFile_LoadFile` of `gamedata\walk.tdf` gives 1 and `TdfFile_SelectRecord` of `meteor` finds
    `[Meteor]`. `Weapon` reads `Hailstone` and gives 1, `Radius` (written `  250 `) reads 250, `Density` 1.5, and a missing field gives its default: `Absent` as a double with the default 2.5 gives 2.5 and as an integer with 7 gives 7.
14. **Two names of one spelling but the case, and the readings of a text.** The same record has `Name=first;` then `name=second;`: the string read of `NAME` gives `second`. `Trail=42abc;` reads 42 as an integer and 42 as a double, `Hex=0x10;` reads 0 and 0, `Weapon=Hailstone;`
    reads 0 and 0, and `Radius` as a double gives 250 (`tdf_values`; `kit:reference/files/formats.json`, vector `tdf`, gives the other values of this kind with their bits).
15. **A cut string.** `tdf_string`: `Weapon` read with `size` 5 and the default `dflt` copies `Hail` and gives 1; `Absent` with the default `dflt` copies `dflt` and gives 0; `Absent` with a null default copies nothing and gives 0.
16. **Selecting.** `tdf_select`: from the root, `Meteor` is found (1); then `INNER` finds `[Inner]`, the first of the two records named so in file order (1), whose `Duration` is 7.25 and `Label` is `inner text`; `Missing` finds none (0) and leaves no record current; `Other`
    is then looked for in the root (1) and its `Radius` is 3; `Meteor` inside `Other` finds none (0), and `Meteor` again, in the root, finds one (1): the six results read 1, 1, 0, 1, 0, 1. The root has no fields: its `Radius` is the default (the module reads the root through the layout's `root` word, since a select never makes it current).
17. **A reload and a file that is not read.** `tdf_reload`: `walk.tdf` loaded twice into one file; after the second load no record is current, so `Inner` is not found (it is inside `Meteor`) while `Other` is, and the reads answer from the second load's records (`Weapon` `Hailstone`, `Radius` 250 of
    `Meteor`, 3 of `Other`). `tdf_not_read`: the load of a file no archive or directory has, and of the empty `empty.tdf`, each gives 0 and leaves the file's three words 0.
18. **A parse error.** `tdf_parse_error`, the text of `bad.tdf` (`[Meteor]`, `{`, `Weapon Hailstone;`, `}`): the run ends with `Parse error in .TDF File! Data field - '=' not found - name = 'Meteor' from file gamedata\bad.tdf`.
19. **A path.** `build_data_path`: `BuildDataPath` of `gamedata`, `meteor.old` and `tdf` gives `gamedata\meteor.tdf`; with an empty extension or a null one, `gamedata\meteor.old`; of `game.data`, `meteor` and `tdf` gives `game.tdf`.
20. **A sequence.** `gaf_own` (a table of three frames made with `LoadAlloc`, durations 2, 1 and 3, the loop byte 1): `GetGafFrame` of index 2 gives the third frame's address, and of 3 and -1 gives 0; `InitGafSequence` at index 1 leaves the cursor at index 1 with 1 tick left; four
    `StepGafSequence` calls give 1, 0, 0 and 1 (the first moves to index 2 with 3 ticks, the next two count them down, the last wraps to index 0 with 2 ticks) and `GetGafSequenceFrame` gives the first frame. `gaf_not_load_address`: a table whose first frame address is 0x14000000, past the fill mark, ends the run at
    `GetGafFrame` of index 0 with `load_data: 14000000 is not a load address`.
21. **Recorded reads.** `kit:tests/replay/wind_meteors/meteors-hailstorm.txt`: `BuildDataPath "gamedata" "meteor" "tdf" = "gamedata\\meteor.tdf"`, `TdfFile_LoadFile` of that path gives 1, `TdfFile_SelectRecord` of `Default` gives 1, and `TdfRecord_GetFieldInt` of `MeteorRadius` with the default 0 gives 300 (the replayer
    answers them; the host vectors above make the module do it).

The recordings do call `SimAllocTagged`, `SimRealloc` of a live address, 13 of the 22 network slots and `SendScriptCall*` (which return 0), but the
replayer answers those calls, so they do not judge the module. The parser slots are judged the same way: by a core that embeds the module, by the kit's TDF fixtures (`kit:reference/core/host/tdf/`) through the `host` vectors of examples 13 to 20, and by what the recordings of `wind_meteors`, `features`, `weapons` and `los_radar` carry of their answers. The world view slots are judged by a core that embeds this module and plays a scenario, and by what the recordings carry of their answers; the core
gate's `host` vectors judge only the unit walk and `UnitInfo`'s result (example 10), and the kit's replay core answers no other world view call
once a recording's lines have run out (`kit:docs/core-gate.md`, "The world view vectors"). Unrecorded, so unjudged: `SearchStepLimit` of a nonzero word, `SharingEnabled` of 0, `PlayerInfo.inGame` of 0 (every recording gives 1),
`InBounds` of 0, `CellMetal` of a cell past the width or height, `IsPlaying` of a player whose `Player.type` is 3, or whose `Player.active` is 0 with a `Player.index` other than 10 (the recorded 0s are slots with active 0, type 0 and index 10), `PlayerInfo.human` of 0 for a local
player, `UnitInfo.hasScript` of 0 for a unit in play, a movement class other than the one recorded, `Seen` for a player above 1, `Wind` and `Tide` other than +0.0 (a NaN word in `Game.windStrength` or `Game.tidal` included), `Difficulty` other than 0 and 1, `Allied` of a pair that is not allied, `MoveClass`, `LineOfSight` and
`TerrainPass`, a `UnitState` that answers 0, an argument the economy never passes to `TypeInfo`, and the walk of `pathworld` (its units are block
offsets, which the allocator's placement decides). The recordings' `r` lines restore only what economy and pathfinding read, not what the world views read, so a recorded answer
of most slots cannot be recomputed from the recording (Unrecorded: the kit has no vector for it, ozgb/byte-tactics-moddable#1971). Still judged by no recording or vector
(`kit:docs/core-gate.md`, "Known limits", is the kit's own list): the point at which a block runs out (only a request larger than the block, `alloc_past_block`, and a free chunk that serves a request, `free_chunk_reused`, are judged), a long churn of mixed sizes in a nearly full block, the 22 network stubs (only the check of their pointer arguments is judged, `weapon_fire_origin` and the other refusal vectors), the capture and restore of a block (`alloc_dirty_again` judges what a restore must keep true of the allocator), and what `LoadEnd` at depth 0 does to the mark (`load-end-at-depth-0` leaves it unjudged).

Unrecorded, so unjudged, for the parsers: a field read straight into the root, and an empty select name, key or record name; the depth of nesting and the time a large file takes; the white-space characters that precede a number beyond space, tab and line break; the reading of a double to the last bit, beyond the values the kit stores; a `BuildDataPath` call of `weapons`, and the calls of `players`, `mission`, `features`, `weapons` and `los_radar` with a file or table the module itself made, which no recording of a module run shows; what happens to the handles of the records a second load freed: whether and when the host releases them, and whether they count towards the 32, is the host's and Unrecorded (`kit:docs/module-abi.md`, section 8.1); a text that fails to parse in any way but a field with no `=` (the texts of the other four causes; a `;`, `]` or `=` that lies past a `}`, a `[`, or a line end); a `}` in the root; a 0 byte in a file; a file that has a size and cannot be read; a name or key with a byte above 127;
an integer above the 32-bit range, a double with an exponent, more than 17 digits, a leading point, `inf` or `nan`; the bytes `TdfRecord_GetFieldString` writes after the value's first 0 byte; a field with an empty name; a frame table's address that fails the load address check when the index is also out of range; a frame
address of `GetGafSequenceFrame` that is not a load address; the index a cursor holds after its animation is dropped; an animation with a frame count of 0; and the module's reading of the game's own TDF files, which the recordings show answered by the replayer and not by the module.

## 8. Kit version

Kit `interfaces-v267` and `reference-traces-v128`. The interface is `kit:interfaces/engine.h`, version 1.2, and the contract
of the module is `kit:docs/module-abi.md`, section 19. `services` 4.8, `network` 2, `sim_events` 1.0, `rand_stream` 1.0.
`econworld` 5 and `pathworld` 4 (the majors of `kit:interfaces/economy.h` and `kit:interfaces/pathfinding.h`) are those of the world views of section 4.9, which was written at this pair from `kit:layout.json`, the two
headers and the recordings it names. `files` 3 (`kit:interfaces/files.h`) is the major of the two calls of the module's `files` imports. The parsers of section 4.10 were written at this pair from `kit:interfaces/services.h`, `kit:docs/module-abi.md`, sections 9.3 and 19,
`kit:docs/files-gate.md` and the `host` vectors of `kit:reference/core/host.json` that `kit:docs/core-gate.md`, "The parser vectors", lists.
