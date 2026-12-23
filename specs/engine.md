# engine

## 1. Role

The engine module answers, for the other modules, the engine services whose state lives in the state block: the
three random words, the allocators of the block and of the load region, the sim event queue and its radar arena,
and the `network` group, which a lockstep engine answers with a stub. It implements no subsystem and plays no part
of the tick of its own. The host answers every other service (`kit:docs/module-abi.md`, section 9.3, "Who answers a
service").

## 2. Interface

### Slots (`kit:interfaces/engine.h`, version 1.0)

The slots are the 32 members of `EngineEntries`, in the header's order. The host calls `LoadBegin` and `LoadEnd`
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

The 22 network slots are `BroadcastPlayerInfo`, `SendNewUnit`, `SendBuilderLink`, `SendUnitKilled`, `SendUnitDamage`,
`SendAttach`, `SendOwnershipTransfer`, `SendActivateFlags`, `SendWeaponFire`, `SendWeaponFireAt`,
`SendProjectileDetonated`, `SendFeatureHit`, `SendFeatureKilled`, `SendFeatureBurning`, `SendFeatureReclaimed`,
`SendScriptCall`, `SendScriptCallByName`, `SendShareMetal`, `SendShareEnergy`, `SendShareMapInfo`,
`BroadcastPlayerEconomy` and `SendUnitStates`.

### The manifest entry

The kit's manifest (`kit:wasm/modules.json`) has the entry, and the module must match it exactly (ABI 9.1). In full:

- `name` `engine`, `interface` `engine`. The entry named `engine` is this module; the key `engine` of other entries
  names slots a module leaves to the host (`kit:docs/module-abi.md`, section 4.2).
- `exports`, the 32 slots of the table above in this order: `GameRand`, `RandomInt`, `SimAlloc`, `SimFree`,
  `SimRealloc`, `LoadAlloc`, `RecordSimEvent`, `SimCaptureAlloc`, the 22 network slots, `LoadBegin`, `LoadEnd`.
- `data`: `g_game`, `g_simGlobals`, `g_blockBase` (ABI 8.2). No `g_extTdf`, no `g_region`.
- `majors`: `engine` 1 and `engine_host` 1.
- `data_base` 163840 (0x28000) and `table_base` 16: the first entry of the manifest. `layout` 1. `blocked`: the
  repository builds no engine module, so the entry is judged by a core that embeds the module and by
  `check-module` (ABI 19, "The in-repo game").
- No `publishes`, no `engine` key, no `fuel_budget`, no `size_budget`: a blocked entry is judged without budgets
  (ABI 11.3).
- Slot kinds: the table above, and for the network slots `block` for a `Unit*`, `Player*`, `Projectile*`, `UnitWeaponSlot*` or `WeaponDef*` argument,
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

- Imports, every one listed and nothing else (besides `env.memory` and `env.__indirect_function_table`):

| Import | Kinds | Used for |
| --- | --- | --- |
| `engine_host.Fail` | `[linear, int] -> void` | ending the run with a message, given as an address and a length in bytes, no NUL |
| `engine_host.Log` | `[linear, int] -> void` | a diagnostic line, given the same way; nothing a run does depends on it |
| `engine_host.TestMode` | `[] -> int` | the mode of the run: 1 in a test-mode run, 0 in a live run, the same answer for the whole run, since a run's mode never changes (`kit:interfaces/engine.h`; `kit:docs/core-gate.md`, the `events` group, whose `mode` call a vector gives once, as its first) |

  The module imports all three (ABI 9.1: the lists are exact); what it writes with `Log`, and when, is free, and no verdict reads it. It has no `services`, `files`,
  clock, random source or network import.
- Fuel: the module meters itself by rule version 1 (ABI section 11) and exports `__fuel_set` and `__fuel_get`. The
  entry has no `fuel_budget`, so the host never sets the counter (`specs/engine-core-transition.md`, section 5,
  "Fuel") and no budget is judged.
- NaNs: the module keeps the canonical-NaN rule, version 1 (ABI section 3.3). It does no float arithmetic of its own,
  and the three slots that take an `f32` ignore it; its build still runs the kit's canonical-NaN pass, or one written
  from the rule, and last the pass's `--check` on the module as it ships (`specs/TEMPLATE.md`, section 2, "NaNs",
  gives the tool, its exit status and why the order of the two passes does not matter). The engine's loader refuses a
  module that breaks the rule (`specs/engine-core.md`, section 4.9).

### Arguments outside the block

- **`RecordSimEvent`'s array:** `count` unsigned 32-bit words at the address, read when `count` is above 0.
- **`SimCaptureAlloc`'s offset:** the address of one 32-bit word the call writes.
- **`SendScriptCallByName`'s text:** a NUL-terminated string the slot never reads.
- **`engine_host` messages:** `length` bytes of the module's memory with no NUL.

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
never writes them; it never seeds or resets a stream word; it neither reads nor writes 0x1c. The words 0x00 to 0x0c are its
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

## 4. Behaviour

Within one call only the order of import calls is observable. The block writes are compared at the end of the call, so
the order they are listed in carries no meaning. The module makes no import call except `engine_host.Fail`,
`Log` and `TestMode`. A call that ends the run with `Fail` does not return to the module; what the module wrote before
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

## 6. Quirks

- **Q1.** A size of 0 is a size like any other for `SimAlloc`, `SimRealloc` of null and `LoadAlloc`: each returns a new
  address that is not null, and `LoadAlloc` advances by 8.
- **Q2.** Seeding the generator of `RandomInt` sets the lowest bit of its word, so two seeds that differ only there give the
  same generator (`specs/engine-core.md`, Q2).
- **Q3.** `SimRealloc` zeroes the bytes past the size the allocation was last asked for, not past the space it holds: an allocation
  shrunk and grown again reads 0 where it grew.
- **Q4.** The kinds that `RecordSimEvent` ignores are 24 (a gap in the numbering) and everything above 35.
- **Q5.** A match load that opens before any process-start load has closed leaves the fill mark as it is.

## 7. Examples

Examples 1 to 4 are vectors of the kit's core gate that run the module's slots through the host; the rest are its recordings.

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

The recordings do call `SimAllocTagged`, `SimRealloc` of a live address, 13 of the 22 network slots and `SendScriptCall*` (which return 0), but the
replayer answers those calls, so they do not judge the module. Still judged by no recording or vector (`kit:docs/core-gate.md`, "Known limits", is the kit's own list): the point at which a block runs out (only a request larger than the block, `alloc_past_block`, and a free chunk that serves a request, `free_chunk_reused`, are judged), a long churn of mixed sizes in a nearly full block, the 22 network stubs (only the check of their pointer arguments is judged, `weapon_fire_origin` and the other refusal vectors), the capture and restore of a block (`alloc_dirty_again` judges what a restore must keep true of the allocator), and what `LoadEnd` at depth 0 does to the mark (`load-end-at-depth-0` leaves it unjudged).

## 8. Kit version

Kit `interfaces-v262` and `reference-traces-v124`. The interface is `kit:interfaces/engine.h`, version 1.0, and the contract
of the module is `kit:docs/module-abi.md`, section 19. `services` 4.8, `network` 2, `sim_events` 1.0, `rand_stream` 1.0.
