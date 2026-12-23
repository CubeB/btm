# mods

This spec is not a module's. It states how btm reads mods from a local store, resolves an ordered list of them into the
**resolved mod set** a match is played with, and records that set: the mod manifest, the store, resolving, the mod-set
digest, the btm-owned **mod region** of the shared memory, the options record, and where the set is recorded (replays,
saved games, the sync hash and the battle room). #1 defines the terms **mod**, **mod preset** and **mod set**; #249 is
the issue. Hooks are `specs/hooks.md` (#199) and the Lua runtime is `specs/lua.md`; this spec names only what they
place in the mod set and in the mod region.

Everything in this spec is behind the `mods` cargo feature (section 4.12). A build without it plays only the base set
(section 4.13), and a build with it plays the base set exactly as a build without it does.

## 1. Role

A match is played with one resolved mod set: a fixed, ordered list of mods with their settings, and what follows from
them for the whole match: the data namespace, the module set, the order of hook handlers, the options record and the
mod region. Every player of a match plays the same set, identified by one 32-byte **mod-set digest**. btm reads mods
only from a local store, by digest, and never fetches one; finding and fetching mods, keeping mod presets and choosing
the order are the lobby program's (#237). The base game is a mod set too, the **base set**, and with it btm plays and
records exactly as it does without mods. Beside the set, each player may use **client mods**, unsynced Lua and data files of its own
that are not part of the set; each player's list of them is declared to every peer and recorded (section 4.16).

## 2. Interface

### Inputs

| Input | Where it is stated |
| --- | --- |
| The ordered list of mod digests and their settings | the launch arguments or the match text's keys (section 4.1) |
| The store | a folder of files named by digest (section 4.2) |
| A mod | its manifest file, in the store under its digest, and the parts it lists, each in the store under its digest (section 2, "The mod manifest") |
| The base modules | the modules this build of btm carries, each identified by the digest of its file |
| The player's client mods, and its switches of match mods' unsynced parts | the launch arguments (sections 4.16 and 4.17) |
| The game's data | the archives of the game directory, mounted as `specs/files.md` states; the mods' data is layered over it (section 4.4) |

### Outputs

| Output | Section |
| --- | --- |
| The resolved mod set and its mod-set digest | 4.3, 5.1 |
| The mod region, in the shared memory | 3 |
| The match text's mod keys, the record's mod lines and a saved game's mod set | 4.8, 4.9 |
| The sync hash of a tick, with a set other than the base set | 4.10, 5.3 |
| A refusal naming a mod, when the set can't be resolved or two players' sets differ | 4.11, 4.14 |
| Each player's declared client mods, in the match text and the record, and the host's check of them | 4.8, 4.16 |

### Digests

A **digest** is the 32-byte SHA-256 hash of a byte string, as FIPS 180-4 defines it
(https://csrc.nist.gov/pubs/fips/180-4/upd1/final). SHA-256 is the content hash that Nostr, through which mods are to
be published, uses natively. Written as text it is 64 lower-case hexadecimal digits, first byte first. A file's
digest is the digest of its bytes, and nothing else: not its name, its path, its times or the host. The **short form**
of a digest is its first 12 hexadecimal digits.

The **sync hash function** `H_sync` is BLAKE3 in its default hash mode (no key and no context string), with 32 bytes
of output, as the BLAKE3 specification defines it (https://github.com/BLAKE3-team/BLAKE3-specs). It is the one
function the sync hash uses (sections 3.5 and 5.3). BLAKE3 hashes the 1024-byte chunks of one input in parallel, so the
bytes that each sync tick hashes lie in one span of the region (section 3.5). Digests that name content (files, manifests,
mods, the mod set, the game data) are always SHA-256.

### The mod manifest

A mod is one manifest file. The **mod digest** is the digest of the manifest's bytes. The manifest lists every other
file of the mod by its digest, so a change to one byte of any file of a mod changes that file's digest, the manifest's
bytes and so the mod digest.

The manifest is a JSON text (RFC 8259, https://www.rfc-editor.org/rfc/rfc8259), encoded in UTF-8 without a byte order
mark, whose value is an object. The mod is refused (section 4.14) when the text is not that, when an object holds the
same key twice, when an object holds a key this section doesn't name for it, when a number that this section gives as
an integer has a fraction or an exponent or is outside its range, and when a required key is missing. Keys of the
top-level object:

| Key | Required | Value |
| --- | --- | --- |
| `format` | yes | the integer 1: the version of this manifest format |
| `name` | yes | the mod's name for people: 1 to 64 bytes, no byte below 0x20 and no 0x7f |
| `version` | yes | the mod's version for people: 1 to 32 bytes, the same bytes allowed. The digest, not the name or version, identifies the mod |
| `parts` | yes | an array of part objects (below), at most 4096, in the mod's own load order. It may be empty |
| `requires` | no | an object: the versions the mod was built for (below) |
| `options` | no | an object: the built-in options it turns on (section 4.6) |
| `data_keys` | no | an object with the optional keys `unit` and `weapon`, each an array of key names (1 to 64 bytes of ASCII letters, digits and `_`): the custom FBI and TDF keys its parts read (#196, section 4.15). A set keeps custom keys only when a mod of it has `data_keys` (section 3.4) |
| `hides` | no | an array of at most 256 paths, each as a `data` part's `path`: the files and directories of the game's own data that the set doesn't see (section 4.4) |
| `hooks` | no | an array of handler objects, in the mod's own order (below) |
| `settings` | no | an array of setting objects, at most 64, in their declaration order (section 4.7) |
| `sends` | no | an array of at most 1024 distinct integers, each from 0 to 2147483647: the effect kinds its handlers may send through `hooks.Send` (`specs/hooks.md`, section 4.5); the empty array when left out, so its handlers' sends are all refused |
| `store` | no | an integer from 0 to 1048576: the bytes of the mod's store (`specs/hooks.md`, section 3.3); 0 when left out |
| `lua_memory` | no | an integer: the bytes of the mod's Lua arena (section 3.4) |

**A part** is an object:

| Key | Kinds | Value |
| --- | --- | --- |
| `kind` | all | `data`, `lua` or `module` |
| `digest` | all | the digest of the part's file, as 64 lower-case hexadecimal digits |
| `path` | `data` | where the file sits in the game's namespace: 1 to 255 bytes of ASCII from 0x20 to 0x7e, components separated by `/`, none of them empty, `.` or `..` or with a space at either end, and no `\`, `:`, `*` or `?` |
| `name` | `lua`, `module` | 1 to 64 bytes of ASCII letters, digits, `_`, `-` and `.`; unique among the mod's `lua` and `module` parts, compared byte for byte |
| `replaces` | `module`, optional | the name of a base module this part takes the place of (section 4.5) |
| `fuel_budget` | `module` without `replaces` | required: the fuel of one handler call, from 1 to 2147483647 (`specs/hooks.md`, section 4.6) |
| `imports` | `module` without `replaces` | required: an array of the names of the `hooks` import group the module imports, each once, `Raise` not among them (`specs/hooks.md`, section 2) |
| `synced` | `data`, `lua`, optional | `true` or `false`: whether the part is synced; `true` when left out (section 4.16) |
| `when` | `data`, `lua`, optional | the name of a `bool` setting of the mod whose `scope` is `client` (section 4.7): the part is used only by a player whose value of it is true. Only on an unsynced part: on a synced one the mod is refused |

A `data` part is a file of the game's data, layered over the game's archives (section 4.4). A `lua` part is a text chunk
of a Lua script (`specs/lua.md`). A `data` or `lua` part is a **synced part** unless its `synced` is `false`, and an **unsynced part** then. A `module` part is a WebAssembly module: a handler module that answers hooks
(`specs/hooks.md`), or, with `replaces`, a replacement of a base module. A part's file must be in the store when the
set is resolved, whatever its kind. Two synced `data` parts of one mod whose paths are equal after folding (section 4.4) make
the mod refused, and so do two unsynced ones, whatever their `when`; a synced and an unsynced one may have the same path. An unsynced part makes the mod
refused when its folded path is that of a file the simulation and the presentation must read alike:

- a path that ends `.TDF`, `.FBI`, `.COB`, `.OTA` or `.TNT`: the definitions, the unit scripts and the maps. The simulation and the
  presentation each number the unit types, sounds, features and model pieces from these and pass each other the numbers, a build
  order's unit type among them; and the menus offer the sides, campaigns and maps they list, while the match is loaded from the
  simulation's namespace;
- a file directly in `GUIS/` that ends `.GUI` after a digit, `GEN` or `DL`, which are the names of the side panels: a button there
  named as a unit type orders it built, and the simulation doesn't check the order against the builder's list. The rule goes by
  the name alone, so it covers a few other screens too, as `LOUNGE2.GUI`.

So an unsynced part can be a picture, a model, an animation, a sound, a palette, a font, a text or any other screen. An unsynced
model keeps the piece names of the one it replaces, by which the presentation matches it to the unit's script.

**`requires`** maps each of these keys to a positive integer, the major version the mod needs:

| Key | What it versions | This btm supports |
| --- | --- | --- |
| `layout` | the record layout of `kit:layout.json` that modules are built against (#177) | 1 |
| `hooks` | the major of the `hooks` import group of `specs/hooks.md`: its imports and the catalogue of hook points | 1 (catalogue version 1.3) |
| `lua` | the Lua runtime and its API, `specs/lua.md` | 1 |
| `client_lua` | the client Lua runtime and its API, `specs/client-lua.md` | 1 |
| `fx` | the effects pass and what came with it in the client Lua API, `specs/client-lua.md`, sections 4.11 and 4.15 | 1 |
| `options` | the options record (section 3.3) and the `options` key | 1 |

A key that is left out is not needed. A value this btm doesn't support, and a key this table doesn't name, make the
mod refused, with a message naming the mod, the key and the version it needs (section 4.14).

**A handler** is an object with the keys `hook`, the name of a hook point of the catalogue of `specs/hooks.md`; `part`,
the `name` of one of the mod's `lua` or `module` parts; and, for a `module` part only, `export`, the name of the
module's function export that answers (1 to 64 bytes of ASCII letters, digits and `_`). A hook name the catalogue
doesn't have, a part the mod doesn't have, a handler on an unsynced part, a handler on a `module` part with `replaces`
(which stands in for a base module and is no handler part: it is refused as a part the mod doesn't have), a `module` handler without `export` and a
`lua` handler with one make the mod refused. A part may answer several hooks, and a hook may have several handlers
in one mod. How a Lua part's code is reached for a hook is `specs/lua.md`. A `module` handler may also have `filter`, an
object with exactly one of `subjects`, an array of at most 4096 integers, or `key`, a custom key name (1 to 64 bytes of
ASCII letters, digits and `_`): the subjects it is called for (`specs/hooks.md`, section 3.5). A `lua` handler with
`filter` is refused: a script gives its filter when it registers (`specs/lua.md`).

## 3. State

### 3.1 The mod region

The mod region is a span of the shared memory that btm owns, outside the kit's records: nothing in it is a record of
`kit:layout.json`, and no module's record layout changes because of it.

- **Where it sits.** The memory that the modules' manifest declares ends at `memory_pages` × 65536, the end of the
  presentation memory. The next 268435456 bytes (256 MiB) are the host's **second load region**, where
  `services.LoadAlloc` goes on once the manifest's load region (`kit:docs/module-abi.md`, section 18.4) can't hold an
  allocation (#181); the mod region never overlaps it. The mod region starts at the first byte after it, at
  `memory_pages` × 65536 + 268435456; with the manifest of this btm (`memory_pages` 6426) at 689569792. The memory has
  `memory_pages` + 4096 + the region's size / 65536 pages, and the shared
  module table has 256 slots more than the manifest's `table_size` when the set has the Lua module, that is, when any
  mod of the set has a synced `lua` part (section 3.4), and none more otherwise. A handler module has a table of its
  own and no slot in the shared table (`specs/hooks.md`, section 2).
- **Its size** is fixed when the set is resolved (section 3.4), is a multiple of 65536, and never changes during the
  match. No module grows the memory.
- **With the base set** the region is empty: its size is 0, the memory is what it is without mods (the manifest's
  `memory_pages` and the second load region), and nothing reads or writes the region. Traces, the sync hash and records are what they are without this spec.
- **How a module finds it.** Before each slot call the core writes two data words, as it writes a module's other data
  words (`kit:docs/module-abi.md`, section 8), into every module whose manifest entry names them:
  - `g_modRegion`: the region's start; 0 with the base set. A module that reads 0 there reads nothing of the region.
  - `g_hookWords`: the address of hook-active word 0 (section 3.2). With the base set it is 65536, the address of the
    **zero area**: the 64 bytes at 65536, which nothing writes and which stay 0 through a match, so every hook-active
    word a module reads there is 0 (`specs/hooks.md`, section 4.1).

  So with the base set a module touches no memory past the manifest's for the region.
- **Zero fill.** Every byte of the region is 0 until the resolution or the logic writes it.

### 3.2 The layout

Offsets are from the region's start. Every word is a 32-bit little-endian integer. An address is a linear address of
the shared memory, 0 for none. *N* is the number of hook ids of the `hooks` version the engine implements (19 at version
1.3, `specs/hooks.md`, section 3.1), and *P* is 4 × (1 + 2*N*) rounded up to a multiple of 64.

| Offset | Bytes | Name | Meaning | Written |
| --- | --- | --- | --- | --- |
| 0 | 4 | magic | 0x524d5442, the bytes `BTMR` | at the resolution |
| 4 | 4 | version | 1 | at the resolution |
| 8 | 4 | size | the region's size in bytes | at the resolution |
| 12 | 4 | mod count | the number of mods in the set | at the resolution |
| 16 | 32 | mod-set digest | the set's digest (section 5.1) | at the resolution |
| 48 | 4 | `unitCustomKeys` | the address of the unit custom-key table, or 0 (below) | during the match load only |
| 52 | 4 | `weaponCustomKeys` | the address of the weapon custom-key table, or 0 (below) | during the match load only |
| 56 | 4 | section count | the number *K* of entries of the directory | at the resolution |
| 60 | 4 | directory | the directory's offset: 128 + *P* | at the resolution |
| 64 | 64 | options record | section 3.3 | at the resolution |
| 128 | *P* | hook-active words | word 0 is *N*; word *h*, for *h* from 1 to *N*, the number of handlers of the set on the hook whose id is *h*; word *N* + *h* the address of that hook's interest bitset, or 0; the rest of the *P* bytes is 0 (`specs/hooks.md`, section 3.1) | at the resolution |
| 128 + *P* | 16 × *K* | directory | one entry per section, in increasing order of id | at the resolution |

Nothing in the header, the options record, the hook-active words or the directory changes during the match, but the two
custom-key words during the match load.

**The custom-key tables.** `unitCustomKeys` is the address of the unit custom-key table in the custom-key area
(section 3.4): a count word, `unitDefCount`, then one word per unit type ID; `weaponCustomKeys` is the address of the
weapon custom-key table in that area: a count word, 256, then one word per weapon ID. Each word after the count is the address of that
type's or weapon's list of custom keys, or 0 when it has none. The lists
and how the loaders fill them are `specs/units.md` and `specs/weapons.md` (#196). Both words are written during the
match load and never after it, a reload of a unit type included. With a custom-key area both tables are made and both
words written, even when no file holds a custom key (every list word is then 0); with no area both words stay 0.

**A directory entry** is four words: the section's id, its offset from the region's start, its length in bytes, and its
flags. Flag bit 0 (0x1) is **hashed**: the section is in the sync span; flag bit 1 (0x2) is **hashed in turn**: the
digests of its arenas are (section 3.5). Every other bit is 0. A section of length 0 has no entry. The
sections lie in the order of the directory, but for the Lua module's window (id 4), which lies before the handler
windows (id 3): each at the first offset at or after the end of the one before (the first, at or after the end of the
directory) that is a multiple of its alignment. The header, the options record, the hook-active words, the directory,
the mod table and the mod settings always end below offset 65536: at catalogue version 1.3 they take at most 20992
bytes (*K* at most 12, 64 mods of 64 settings each), and a later `hooks` version keeps them below it. So the first
section aligned to 65536 is at offset 65536: the Lua module's window when the set has the Lua module, else the first
handler window. Section ids:

| Id | Section | Alignment | Hashed | Section 3.4 gives |
| --- | --- | --- | --- | --- |
| 1 | the mod table | 64 | no | one entry per mod |
| 2 | the mod settings | 64 | no | one word per setting |
| 3 | the handler windows | 65536 | no | the memory of each handler module |
| 4 | the Lua module's window | 65536 | no | the memory of the Lua runtime module |
| 5 | the custom-key area | 64 | no | the custom-key tables, lists and texts of the loaders |
| 6 | the stores | 64 | no (their digests are) | each mod's store (`specs/hooks.md`, section 3.3) |
| 15 | the sync prefix | 64 | yes | 64 bytes that open the sync span |
| 16 | the hook state records | 64 | yes | one record of 1048 bytes per mod (`specs/hooks.md`, section 3.2) |
| 17 | the digests | 8 | yes | the store digests, then the arena digests |
| 18 | the interest bitsets | 64 | no | for each hook with a handler, in increasing order of id, its range / 8 bytes, each at a multiple of 64 (`specs/hooks.md`, section 3.5) |
| 19 | the handler filters | 64 | no | one record of 80 + range / 8 bytes per handler, in the hook handler order, each at a multiple of 64 (`specs/hooks.md`, section 3.5) |
| 32 | the Lua arenas | 65536 | in turn | each Lua arena (`specs/lua.md`) |

Ids 5 to 15 and 48 to 63 are kept for this spec and for the module specs; ids 18 to 31 for `specs/hooks.md` and 33 to 47
for `specs/lua.md`, each of which states the layout, alignment and hashed flag of any it uses. An id that no spec
defines is not used.

### 3.3 The options record

The 16 words at offset 64 hold every built-in option of the set, combined as section 4.6 says.

| Word | Name | Meaning |
| --- | --- | --- |
| 0 | `optionsVersion` | 1, kept for a later version of the record: no module reads or checks it |
| 1 | `cobValuesSet1` | 1 when COB value set 1 is on: the numbers 32 and 69 to 75 of #201 part 1; else 0 |
| 2 | `cobValuesSet2` | 1 when COB value set 2 is on: the read-only numbers of #201 part 2; else 0 |
| 3 | `maxUnits` | the most units each player can have, 250 to 3200 (`specs/engine-play.md`, 4.14); 0, the stock 250 |
| 4 to 10 | | reserved for the other table sizes of #200, which are deferred: 0, the stock size |
| 11 | `searchSteps` | the pathfinding steps of a tick, 1333 to 100000; 0, the stock number |
| 12 to 15 | | reserved: 0 |

What each set answers is `specs/scripts.md`. With the base set both toggles are off: there is no region, and a module
that finds `g_modRegion` 0 behaves as if every word of this record but `optionsVersion` were 0.

### 3.4 The sections of this spec, and the size of the region

**The mod table** (id 1) holds one entry of 64 bytes per mod, in load order. Offsets in it are from the region's start,
0 for none.

| Offset | Bytes | Meaning |
| --- | --- | --- |
| 0 | 32 | the mod digest |
| 32 | 4 | the offset of the mod's first settings word |
| 36 | 4 | the number of its settings words |
| 40 | 4 | the offset of its hook state record |
| 44 | 4 | the offset of its store |
| 48 | 4 | the size of its store in bytes |
| 52 | 4 | the offset of its Lua arena |
| 56 | 4 | the size of its Lua arena in bytes |
| 60 | 4 | 0 |

A mod's state, running or dropped, is the `status` of its hook state record (`specs/hooks.md`, section 4.6).

**The mod settings** (id 2) hold one word per setting, for each mod in load order and each of its settings in
declaration order (section 4.7).

**The handler windows** (id 3) hold, for each handler module (a `module` part without `replaces`), in load order and
within a mod in the order of its `parts`, the module's window: the manifest's `window` bytes, at a multiple of 65536.
The window's address is the module's `__memory_base` (`specs/hooks.md`, section 2): the first window is at offset
65536 + 3145728 = 3211264, after the Lua module's window, when the set has the Lua module, and at offset 65536
otherwise. A handler module is relocatable and has no `data_base` or `table_base` in any manifest, so one module file,
and one digest, works in every set and at every window. Its table is its own, never the shared one, so its indirect
calls reach only its own functions.

**The Lua module's window** (id 4) is present when any mod has a synced part: 3145728 bytes (3 MiB), the Lua runtime
module's static data and stack, always at offset 65536, so one Lua module with a fixed `data_base` fits every set. The
module's `data_base` is its address, the region's start + 65536 (689635328 with this btm's manifest), and its
`table_base` the manifest's `table_size`; it has 256 table slots, from `table_size` (560 to 815 with this btm's
manifest), of which it uses 137. Its entry in the modules' manifest gives its own `window`, 3145728, and `stack_size`, 1048576, which
replace the manifest's `window` and `stack_size` for that entry only (`specs/lua.md`); the loader checks its window
against those.

**The custom-key area** (id 5) is present when any mod of the set has `data_keys`: 4194304 bytes (4 MiB). It holds
the custom-key tables, lists and their texts (`specs/units.md` and `specs/weapons.md`, "The custom keys"), which the
loaders allocate from it and never from the load region, so every address of the load region, and so every address
that enters the block, is the same with or without custom keys. A loader finds the area through the directory, by its
id. Its first word is the offset, from the area's start, of its first free byte: 64 when the match load begins. An
allocation of *n* bytes takes the first free byte rounded up to a multiple of 8, and the word becomes the end of the
*n* bytes; the bytes are those of a zero-filled region. The loaders allocate in the order of the match load: weapons'
`LoadWeaponTypes` (step 5 of `kit:docs/schedule.md`, "The load") before units' `LoadUnitTypes` (step 7), and nothing
allocates from the area after the match load. Each loader allocates its table first, then, for each type or weapon
record in the order it reads them, the record's list and, for each key of the list in the order the loader gives
(`specs/units.md` and `specs/weapons.md`, "The custom keys"), a copy of its name and then a copy of its value. A
loader whose allocation doesn't fit traps (the module can do no more). The core reads any trap of
`weapons.LoadWeaponTypes` or `units.LoadUnitTypes` in a set with a custom-key area as the fatal error of
`specs/engine-core.md`, section 4.8, with the message `mods: the custom-key area is full`, whatever the trap's cause.
With no area, the loaders keep no custom key.

**The stores** (id 6) are each mod's store, in load order, each at a multiple of 64, of the size its `store` gives. A
store of size 0 takes no space, and its offset in the mod table is 0.

**The sync prefix** (id 15) is 64 bytes: the 10 ASCII bytes `btm sync 1`, 6 bytes of 0, the mod-set digest (32
bytes), the sync hash the tick has without mods as a 64-bit integer (8 bytes), and 8 bytes of 0. The resolution writes
all of it but that sync hash, which the engine writes at the end of each sync tick (section 3.5), and which is 0 before
the first.

**The hook state records** (id 16) are one record of 1048 bytes per mod, in load order, mod *i*'s at the section's
offset + 1048 × *i*. Their fields, and what writes them, are `specs/hooks.md`, section 3.2.

**The digests** (id 17) are the **store digests**, 32 bytes for each mod in load order whose store has a size above 0,
then the **arena digests**, 32 bytes for each mod in load order that has an arena. They are made once at the end of the match load and after that
only by the digest step (section 3.5). A saved game and a capture hold them, and a restored region keeps the digests it saved. A set with no store above size 0 and no arena has no
digests section.

**The Lua arenas** (id 32) are one arena per mod with a synced part, in load order, each at a multiple of 65536, of the
size its `lua_memory` gives: a multiple of 65536 from 1048576 (1 MiB) to 67108864 (64 MiB), 4194304 (4 MiB) when
left out. An arena's first 64 bytes are its header, whose word 0 is its in-use mark (`specs/lua.md`, section 3.1). A `lua_memory`
for a mod with no synced part makes the mod refused. An unsynced part has no arena in the region (section 3.5). What an arena holds is `specs/lua.md`.

**The region's size** is the end of its last section, or the end of the directory when it has none, rounded up to a
multiple of 65536. A set whose region would be larger than 1073741824 bytes (1 GiB) is refused (section 4.14).

### 3.5 What is hashed and saved

- **Saved and captured:** the whole region. A capture between two ticks (`specs/engine-core.md`, section 4.6) and a
  saved game (section 4.9) hold every byte of it, and restoring them gives the same later ticks.
- **Hashed:** the **sync span** is the bytes from the start of the sync prefix (id 15) to the end of the digests (id
  17), or of the hook state records when the set has no digests section, hashed on each sync tick (below, and section
  5.3). The layout leaves no gap in it: the prefix is 64 bytes at a multiple of 64, so the records start where it ends,
  and the digests, aligned to 8, start where the records end, 1048 × *M* being a multiple of 8. With *M* mods, *S* of
  them with a store above size 0 and *A* with an arena, its bytes are, in order:

  | Bytes | Meaning |
  | --- | --- |
  | 64 | the sync prefix (section 3.4) |
  | 1048 × *M* | the hook state records |
  | 32 × *S* | the store digests: for each such mod in load order, `H_sync` of its store as it was when its digest was last made |
  | 32 × *A* | the arena digests: for each such mod in load order, `H_sync` of its arena's in-use bytes when its digest was last made |

- **Sync ticks.** The **sync ticks** are tick 0, tick 1 and every tick *t* with *t* mod 30 = 0: the ticks at which the
  game without mods computes its sync hash. No other spec states this cadence yet (the multiplayer spec of #250 is to
  own it); this spec states it for the sync hash with mods, which keeps it. Only those ticks carry a sync hash, and
  the tick a match ends on (`specs/engine-play.md`, section 4.8), which carries one as without mods. A tick's **position** is *t*
  mod 30.
- **On a sync tick** no mod digest is made. At its end the engine writes the sync prefix's bytes 48 to 55, the sync hash
  the tick has without mods, and then computes the sync hash over the span with the digests as they stand. The tick a
  match ends on, when it is not a sync tick, has its digest step first, and then the same two writes.
- **The digest step** runs at the end of every tick that is not a sync tick, after the tick's last module run, so at
  no tick before tick 2. In order:
  1. each store whose hook state record's `storeMarked` is 1 (`specs/hooks.md`, section 3.2), in load order: its digest
     becomes `H_sync` of its store's bytes as they are then, and `storeMarked` becomes 0. `StoreWrite` sets the
     mark, so a store written in a tick that is not a sync tick has its digest made at that tick's end, and one written
     on a sync tick keeps its mark until the end of the next tick. A byte written to a store any other way, through the
     address `Store` gives, is outside the rules, and the sync hash doesn't see it until a later `StoreWrite` to that
     store;
  2. each arena whose turn the tick is: the arena of the mod whose **mod index** *i*, its 0-based place in the mod
     table counting every mod of the set whether it has an arena or not, has 1 + (*i* mod 29) equal to the tick's
     position, when the mod has an arena and is not dropped (its hook state record's `status` is 0). Its arena digest
     becomes `H_sync` of the arena's **in-use bytes**: the bytes from the arena's start up to its in-use mark
     (`specs/lua.md`, section 3.1), which include the arena's 64-byte header and so the mark itself. So mod 0's arena is
     hashed at position 1, mod 28's at position 29, and mod 29's at position 1 again, with mod 0's. An arena at
     position 1 is first hashed by the digest step at tick 31, tick 1 being a sync tick; one at position *p* from 2
     to 29, at tick *p*.

  Nothing else in the span changes at the digest step. A dropped mod's arena digest keeps the value it last had: none of
  its code runs again, and what it did reached the span. A saved game and a capture hold the digests and the marks, and
  a restored region keeps both. So a change to an arena or a store is caught at the first sync tick after its digest is
  next made, here or at the end of the match load (below): for a store, at most 30 ticks after the write; for an arena,
  at most 58 ticks, about two cycles, after the change, but for a change at tick 0 or 1 to an arena at position 1, which
  is caught at tick 60, 60 or 59 ticks after. A change made during the match load is caught at tick 0. Between its turns
  a Lua state changes only through its mod's handler calls, whose answers, sent effects, store writes, draws and drops
  reach the hook state records or the stores. A mod keeps the state of the match that its scripts own in its store
  (`specs/lua.md`).
- **At the end of the match load**, after its last row (`specs/engine-play.md`, section 4.3) and so after the mods'
  load point (`specs/hooks.md`, section 3.5), and before tick 0, the engine makes every digest once, in load order: each
  store's digest becomes `H_sync` of its store's bytes as the load left them, and each store's `storeMarked` becomes
  0; each arena's digest becomes `H_sync` of its in-use bytes, but for a mod the load dropped, whose arena is
  skipped and whose arena digest is 32 bytes of 0. So tick 0's sync hash covers the state the load built.
- **Not hashed:** the header, the options record, the hook-active words, the directory, the mod table and the mod
  settings, which follow from the resolved set alone, and the mod-set digest covers that; the stores and the Lua arenas
  themselves, whose digests are in the span; the handler windows and the
  Lua module's window, which keep nothing between calls (`specs/hooks.md`, section 3.4); the interest bitsets and the
  handler filters, which follow from the resolved set and the data and don't change after the match load (`specs/hooks.md`,
  section 3.5); and the custom-key words and the custom-key area,
  which are derived from data files that the mod-set digest covers and don't change after the match load (a reload of
  a unit type keeps them, `specs/units.md`, K8).
- Nothing in the region depends on the host, a clock, or an address that differs between machines.
- **Unsynced state** (section 4.16) is not in the region: it lives in the client's presentation memory, outside the match
  state, and is never hashed, saved, captured or recorded.

## 4. Behaviour

### 4.1 The input list

The input to resolving is an ordered list of mod digests, at most 64, each with settings (names and values for some of
that mod's settings). It comes from one of:

- **Launch arguments**, of every program that starts a match or a session (`btm-playtest`, `btm-netplay`, and the
  core's `play` and `live`):
  - `--mod-set D1,D2,...`: the mod digests in load order, separated by commas, each 64 hexadecimal digits (either case);
  - `--mod-setting N:NAME=VALUE`, any number of times: setting `NAME` of the `N`th mod of `--mod-set`, counted from 1;
  - `--mod-store DIR`: the store (section 4.2);
  - `--client-mod D`, any number of times: the player's client mods, in order (section 4.16);
  - `--mod-unsynced-off N`, any number of times: switches off the unsynced parts of the `N`th mod of `--mod-set`
    for this player (section 4.17);
  - `--client-setting D:NAME=VALUE`, any number of times: this player's value of the setting `NAME`, of scope `client`, of
    the mod whose digest is `D`, a mod of the set or one of the player's client mods (section 4.7). Of one setting given
    twice, the last value counts.

  A `--mod-setting` without `--mod-set`, or one whose `N` is not a position of the list, is an argument error.
- **The match text's keys**, in the scenario format (`kit:docs/scenario-format.md`): `mod D`, one line per mod, in load
  order (the order of the lines); `mod_setting N NAME VALUE`, with `N` counted from 1 over the `mod` lines and `VALUE` every byte of the
  line after the one space that follows `NAME`, to the end of the line, so a choice's text may hold spaces; and
  `mod_set D`, the mod-set digest the resolved set must have. A match text with none of these keys is of the base set.

When a session has both, the two lists must give the same resolved set, or the set is refused (section 4.14): the same
mod digests in the same order, and for each mod the same value of every setting, the value a list gives it or else its
default (section 4.7), so a setting given at its default equals one left out; a single-player scenario is a match text. With neither, the set is the base set. The
same digest twice in the list is refused.

In `--mod-setting`, `VALUE` is every byte after the first `=`. A setting's `VALUE` is text: `0` or `1` for a boolean, a decimal integer with an optional `-` for an integer, and the
choice's own text for a choice.

### 4.2 The store

The store is a folder that btm only reads. btm finds it in this order: the `--mod-store` argument; else the environment
variable `BTM_MOD_STORE`, when it is set and not empty; else `$XDG_DATA_HOME/btm/store`, or `$HOME/.local/share/btm/store`
when `XDG_DATA_HOME` is unset or empty, on Linux and other Unix systems; `%LOCALAPPDATA%\btm\store` on Windows; and
`$HOME/Library/Application Support/btm/store` on macOS.

- **Layout.** A file whose digest is *D* is at `blobs/<the first 2 digits of D>/<D>` under the store, *D* in lower
  case. A manifest, a data file, a Lua chunk and a module are all stored the same way. Everything else in the store is
  ignored. A program that adds files (the lobby program) writes each elsewhere in the store first and then renames it
  into place, so btm never sees half a file.
- **Importing an archive.** `btm-mod-import ARCHIVE --store DIR` (the `files` crate, with its `mods` feature) puts in the
  store a mod with a synced `data` part for each file of an `.hpi`, `.ufo`, `.ccx` or `.gp3` archive, in the archive's
  stored order, with its own bytes, and prints the mod digest. Of the entries of a directory with one folded name only the
  last is taken, as a lookup reaches only that one. The name is the archive's file name and the version the
  first 12 digits of the archive's SHA-256, unless `--name` and `--version` give others, so the same archive under the
  same name makes the same mod for every player. An archive with a path that a part can't have (section 2), such as one
  with a byte outside ASCII, or with a file that can't be unpacked, is refused with those files listed, and nothing is written;
  `--leave-out` imports the other files and lists the ones left out.
- **Reading.** btm reads the store only while it resolves a set (section 4.3), replays a record (section 4.8) or loads a
  saved game (section 4.9). It checks the digest of every file it reads; a file whose bytes don't have the digest of its
  name counts as missing, and the message says it doesn't match.
- **A missing file** refuses the set, naming the mod and the digest that is missing (section 4.14). btm never fetches a
  file and never writes the store.
- **The base modules** are resolved from the build, never from the store. A module digest that the build doesn't carry
  (in a record of another build) is looked up in the store like any other file.
- With the base set, btm doesn't look for the store, and a missing store is not an error.

### 4.3 Resolving

Resolving turns the input list into the resolved mod set, before the game's data is mounted (`specs/engine-play.md`,
section 4.1, step 1). Given the same list, the same store files and the same base modules it gives the same set on
every machine, and it reads no clock, path or property of the host. It is these steps, in this order, and the first
failure refuses the set (section 4.14):

1. For each mod, in load order: its manifest is read from the store and checked (section 2, "The mod manifest"); then
   its `requires`; then each of its parts' files is read from the store, in the order of `parts`; then its `options`,
   `hooks`, `settings`, `sends`, `store` and `lua_memory`; then the settings the list gives it (section 4.7).
2. **The data namespace** is formed (section 4.4).
3. **The module set** is formed (section 4.5), and the checks of `specs/hooks.md`, section 4.10, are made: a handler
   whose hook no module of the set lists in its `raises`, or whose `export` its module doesn't have, refuses the set.
4. **The hook handler order** is every handler of every mod, in load order, and within a mod in the order of its
   `hooks` array. Lua and module handlers are treated alike. A mod that is dropped during the match keeps its place,
   and its handlers are skipped (`specs/hooks.md`).
5. **The options record** is formed (section 4.6).
6. **The mod region** is laid out (section 3.4), and written when the shared memory is made: the header, the options
   record, the hook-active words, the directory, the mod table and the mod settings. The other sections are written as
   their specs state.
7. **The mod-set digest** is computed (section 5.1). When the input has a `mod_set` key and the digest differs, the set
   is refused.

The resolved set is fixed for the whole match. A session that starts at the menus resolves its set once, at the start
of the session, and every match of the session plays it, the matches of a campaign included.

### 4.4 The data namespace

The mods' `data` parts are layered over the game's data, which the files service mounts as `specs/files.md` states.

- **Names.** A part's path and a name the game looks up are compared after **folding**: every `\` becomes `/`, and the
  ASCII letters `a` to `z` become `A` to `Z`. No other byte changes.
- **Lookup.** A name resolves to the `data` part of the latest mod in load order whose folded path equals the folded
  name, and when no mod has one, to what it resolves to without mods. A mod's file comes before the disk and before every
  archive. A mod's file reads as an archived file: `IsInArchive` answers 1 for it, so a mod's weapon file is read where a
  loose weapon file is not (`specs/weapons.md`, Q12). Its length and bytes are those of the part's file.
- **Listing.** A search of a directory (`FindFirst` and `FindNext`, `CountDirectoryEntries`, `ListDirectory`,
  `FindFilesRecursive`) gives first the mods' files in that directory whose names match, the latest mod first and each
  mod's files in the order of its `parts`, then what the search gives without mods. An entry is left out when a file of
  the same folded path came earlier in the search, as the hidden entries of an archive are (`specs/files.md`, section
  5). A directory that only a mod's paths imply is listed once, before the entries of the game's data, in the order of
  the first part that implies it, and a search descends into it as into any other. A search of the disk alone
  (`FindFirst` with a state of -1 and a recursive argument of 0) gives the mods' files too, so finding a file with it
  doesn't make the file a loose one. `Seek` tells them apart: it gives the position for a loose file, and 0 for a mod's file
  as for any archived one. The presentation asks it whether a unit file is loose, which is no definition
  (`specs/presentation-battle.md`, 4.C.3), so it numbers the unit types of a mod as the simulation does.
- **Removing.** A path in a mod's `hides` takes the file at that path, or the directory and everything under it, out of the game's own
  data: a lookup and a search behave as if neither the disk nor an archive had it. Paths are compared after folding. The `data`
  parts of every mod stay, the hiding mod's and those before it, so a mod that hides a directory and has files in it replaces the
  whole directory. A set hides what any of its mods hides, from the simulation and from the player's view alike,
  and from the maps a host can choose, whose names have at most 64 bytes. A mod that hides the path of an unsynced `data` part of its own, or a directory above it, is refused
  unless it has a synced part at that path too: a player who switches the unsynced part off would have no file there.
- **The player's view.** The above is the namespace of the simulation, which only synced `data` parts make, and every
  module of the engine reads it. The presentation module and the window (its pictures, models, palette, sounds and music)
  read a namespace of the player's own by the same rules, with these files over the game's, the first winning: those of
  the player's client mods, the last of its list first; then those of the set's mods, the latest first, and of each its
  unsynced `data` parts, then its synced ones. An unsynced part is left out when its `when` is false for the player or its
  mod's unsynced parts are switched off (section 4.17). A module that the presentation calls reads the simulation's
  namespace. So an unsynced part changes what one player sees and hears, never the match; one that replaces a file the
  simulation reads too, such as a model, changes only what that player is shown of it. The files that both must read alike can't be unsynced (section 2).
- The namespace is the same for the menus and for every match of a session.

### 4.5 The module set

The module set is every module that plays the logic or answers hooks, each by name and digest:

- the base modules of the build: the modules of the modules' manifest other than `presentation`, each with the digest
  of the file the build carries. With a set other than the base set, the **mods builds** of scripts, units, weapons,
  targeting, orders and economy are the ones that run, and the module set names their digests: each is the module's build with the
  `mods` feature, whose manifest entry is its plain entry with the additions its spec gives (`g_modRegion`, and for a
  module that raises hooks `g_hookWords`, the `hooks` major, `hooks.Raise` and `raises`; `specs/hooks.md`, section 2).
  The base set names the plain modules;
- a mod's `module` part with `replaces` takes the place of the base module of that name, under that name, and must
  meet that module's manifest entry as the base module does (its exports, data words, imports and `raises`); the loader
  checks it as it checks the base module. A `replaces` that names no base module, and two parts of the set that replace
  the same module, refuse the set;
- the Lua runtime module, named `lua`, when any mod of the set has a synced `lua` part, with the digest of the file
  the build carries (`specs/lua.md`). A set whose `lua` parts are all unsynced doesn't have it, nor its window, its
  arenas or its table slots, and its digest doesn't name it;
- each handler module (a `module` part without `replaces`), named `mod<i>.<name>`, with *i* its mod's index in load
  order from 0, in decimal, and *name* the part's `name`. Its manifest entry is the one `specs/hooks.md`, section 2,
  states, with the `exports` its mod's handlers name and the `imports` and `fuel_budget` of its part; it has no
  `data_base` and no `table_base`, and its window's address of section 3.4 reaches it as `__memory_base`. The Lua module's `data_base`, `table_base`, `window` and `stack_size` are also
  section 3.4's.

The presentation module is not in the module set.

### 4.6 The options

A mod's `options` object may hold the key `cob_value_sets`: an array of the integers 1 and 2, the COB value sets it turns
on. The options record (section 3.3) is the union over the set: `cobValuesSet1` is 1 when any mod turns set 1 on, and
`cobValuesSet2` is 1 when any mod turns set 2 on.

It may also hold these keys, whose word of the options record is the largest value a mod of the set gives, or 0 when none gives one:

- `sizes`, an object with the key `max_units`, an integer from 250 to 3200: the most units each player can have (`maxUnits`);
- `search_steps`, an integer from 1333 to 100000: the pathfinding steps of a tick (`searchSteps`).

They change a match as `specs/engine-play.md`, section 4.14, says, and nothing else can: no key of the match text, launch argument or option of
the battle room sets them, so a match of the base set always has 3.1c's. Any other key, of `options` or of `sizes`, makes the mod refused, as an
option this btm doesn't support. `mods/examples/large-armies/` is an example.

### 4.7 Settings

A setting object has the keys:

| Key | Value |
| --- | --- |
| `name` | 1 to 64 bytes of ASCII letters, digits and `_`; unique in the mod |
| `type` | `bool`, `int` or `choice` |
| `scope` | optional: `synced`, when left out, or `client` |
| `default` | for `bool`, `true` or `false`; for `int`, an integer from `min` to `max`; for `choice`, one of `choices` |
| `min`, `max` | `int` only, and required: integers from -2147483648 to 2147483647, `min` at most `max` |
| `choices` | `choice` only, and required: an array of 1 to 64 distinct strings, each 1 to 64 bytes from 0x20 to 0x7e whose last byte is not 0x20 (a match text's reader drops the spaces at a line's end) |

A setting of scope `synced` is one of the match, the same for every player, and what follows of this section and every
other section that says "setting" without a scope is about these. A setting of scope `client` is each player's own: its value
is the one the player's `--client-setting` gives, else its default, until the player changes it in the mod menu
(`specs/client-lua.md`, section 4.10). It has no word in the mod settings, no synced code can
read it, and it is not in the canonical encoding, the mod-set digest, the match text or the record. A
`--client-setting` for a mod that is neither in the set nor among the player's client mods, or for a setting the mod
doesn't declare with scope `client`, a value its type doesn't allow, and an input list that names a setting of scope
`client`, are refused (section 4.14). The two scopes share the 64 settings a mod may have, and their names.

Each setting has one value for the match: the value the input list gives it, else its default. A setting the list names
that the mod doesn't declare, a value that is not of the setting's type, an integer outside `min` to `max`, and a choice
that isn't one of `choices` refuse the set. Its word in the mod settings (section 3.4) is 0 or 1 for a boolean, the
integer for an integer, and the index of the choice in `choices`, from 0, for a choice. A mod's code reads its own
settings words, through its entry of the mod table: a handler module through its data word `g_modRegion`
(`specs/hooks.md`, section 2), and a Lua script with `Mod.setting` (`specs/lua.md`).

### 4.8 Replays and the match text

- **The match text** of a match with a set other than the base set holds its `mod` lines, a `mod_setting` line for each
  setting whose value is not its default, and its `mod_set` line. With the base set it holds none of them, and is what
  it is without mods.
- **Client mods.** The match text also holds, with any set, a `client_mod P D` line for each client mod that player
  `P` declared, in the order of that player's list, and the host's `client_mod_policy` line when it is not `any`
  (section 4.16). In this version only the host's own list is written there (section 4.16, "Declaring it").
- **The record** (`btmrec`) of a match with a set other than the base set, or in which any player declared a client
  mod, starts `btmrec 2` and has, right after its
  `scenario` line, two more lines: `mod_set <hex>`, the canonical encoding of the set (section 5.1) in lower-case
  hexadecimal, and `game_data <D>`, the game data digest (section 5.2). After them comes a `client_mod P D` line for each
  client mod a player declared, as in the match text. Every other line is as in version 1. A record of the base set
  with no client mod is `btmrec 1`, with none of these lines, as without mods. Replaying a record runs no client mod.
- A record and a match text carry digests, never the bytes of a mod, a part or a module.
- **Replaying** a version 2 record resolves the set from its `mod_set` line: each module by its digest (the build's, else
  the store's), and each mod from the store with the settings the encoding gives. A file that isn't there refuses the
  replay, naming the first one missing. The resolved set's encoding must equal the line's. A `game_data` that differs from
  the replaying machine's is a warning, not a refusal. A version 1 record is replayed with the base set of the machine
  that replays it.

### 4.9 Saved games

btm writes no saved game yet (`specs/presentation-frontend.md`). A saved game written with a set other than the base set
holds the canonical encoding of the set (section 5.1) and every byte of the mod region, and never the bytes of a mod. To
load it, the set is resolved from that encoding as a replay's is (section 4.8); the region's header and options record
must equal what the resolution writes, but for the header's words at offsets 48 and 52 (`unitCustomKeys` and
`weaponCustomKeys`), which the match load writes and the save holds; and the region's bytes are then restored, so
the sync span after the load is that of the save. A saved game with no mod set, one of 3.1c included, is of the base set. Loading a saved game of
another set than the session's is refused, naming the first mod that differs (section 4.14). A campaign played with a
set saves and loads the same way.

### 4.10 The sync hash

With a set other than the base set, the sync hash that peers compare and records keep is section 5.3's, from tick 0
on, on the sync ticks (section 3.5): it covers the mod-set digest, the hook state records, the store digests and the
arena digests as well as the state. Client mods and unsynced parts never enter it. With the base set the sync
hash is the one without mods. The `tick` row of `trace.txt` stays the judged state hash of `specs/engine-core.md`,
section 3, with any set.

### 4.11 The battle room

A guest's own set is the one its launch arguments give, or the base set. The host's set is the one its match text
carries. When the guest has the match text (after the start), and before it loads, it compares the two resolved sets mod by
mod, in load order: each mod's digest, and each of its settings' values after defaults are filled in (section 4.1), so
a setting the host's text gives at its default equals one the guest leaves out. At the first mod that differs, or
where one list ends before the other, the guest leaves the room as a guest without the match's computer-player mod does (it says why and
sends `Bye`), and loads nothing. Its message names that mod: by position, name, version and short digest for a mod in its
store, and by position and short digest for one it doesn't have:

    mods: the host's mod set differs at mod 2: the host has 3f2a91c0d4be, this player has TADR keys 0.1 (9c1e05a7b3f2)

When the mod's digests are equal and a setting differs, the message names the mod once and the first setting that
differs, in declaration order, with each side's value as the `VALUE` text of section 4.1:

    mods: the host's mod set differs at mod 2, TADR keys 0.1 (9c1e05a7b3f2): setting range_bonus: host 25, this player 0

A mod of the host's list missing from the guest's store, which the guest needs to fill in its defaults, makes it leave
naming that mod (section 4.14). When the sets' mods and settings are equal, a resolved digest that differs from the match text's `mod_set` (the base modules differ: another build of
btm) makes it leave with `mods: the host's base modules differ from this player's`. The host's room shows that the
player left. A guest that leaves this way exits with status 2, the match never started. With the base set on both sides
nothing is compared. The client mods each player declares, and the host's check of them, are section 4.16's; apart
from carrying the declared lists, the join protocol doesn't change.

### 4.12 The `mods` feature

Behind the `mods` cargo feature, and absent from a build without it:

- the launch arguments `--mod-set`, `--mod-setting`, `--mod-store`, `--client-mod`, `--mod-unsynced-off` and
  `--client-setting`, the commands of section 4.19, and the match text's keys `mod`, `mod_setting`, `mod_set`, `client_mod` and `client_mod_policy`; a build without the feature refuses the arguments as unknown, and the keys as it refuses any key it
  doesn't know;
- the store, resolving, the data layering of section 4.4 and the module set of section 4.5 beyond the base modules;
- the mod region, a non-zero `g_modRegion` and a `g_hookWords` inside the region, the options record, the sync hash of
  section 5.3, version 2 of the record, and the mod set of a saved game;
- the hook dispatch of `specs/hooks.md`, the Lua runtime of `specs/lua.md` and the client Lua runtime of
  `specs/client-lua.md`.

A build without the feature plays the base set only: it writes `btmrec 1`, names no mod-set digest and writes 0 to
`g_modRegion`. Its traces, sync hashes, match texts and records are those of a build with the feature that plays the
base set. Like a build with the feature playing the base set, it writes 65536, the zero area's address (section 3.1),
to `g_hookWords` in every module whose manifest entry names it. Whatever a module does differently with mods, it does
only when `g_modRegion` is not 0 or a hook-active word is not 0.

### 4.13 The base set

The base set is the base modules of the build, no mod, and every option off. With it the game plays as 3.1c, with
identical traces: there is no mod region, `g_modRegion` is 0, every hook-active word a module reads is 0, and the data
namespace is the game's alone. Its canonical encoding and digest are section 5.1's with no mod; btm computes them only
to compare them with another set's.

### 4.14 Refusals

A set that can't be resolved, or that differs from a set it must equal, is refused before anything of the match is
loaded: the match doesn't start, the program writes one line that begins `mods: ` on the error stream, and exits as it
does for an error before a match (status 1 for `btm-playtest`; 2 for a guest in the battle room, section 4.11). A line
about one mod names it as `<name> <version> (<short digest>)`, or by its short digest when its manifest can't be read.
The causes, in the order of section 4.3:

| Cause | The line names |
| --- | --- |
| a manifest, a part or a module not in the store, or a stored file whose bytes don't match its digest | the mod, and the digest |
| a manifest that section 2 refuses | the mod, and the first key that is wrong |
| a version in `requires` that this btm doesn't support, or a key it doesn't know | the mod, the key, the version needed and the version this btm has: `mods: TADR keys 0.1 (9c1e05a7b3f2) needs hooks version 2; this btm has hooks version 1` |
| two `data` parts of one mod, both synced or both unsynced, with the same folded path | the mod and the path |
| an option this btm doesn't support | the mod and the option |
| a hook not in the catalogue, a handler that names a part or an export the mod doesn't have, or a hook that no module of the set raises (`specs/hooks.md`, section 4.10) | the mod and the hook |
| a setting, of either scope, that section 4.7 refuses | the mod and the setting |
| a handler's `filter` that section 2 or `specs/hooks.md`, section 4.10, refuses | the mod and the hook |
| a `store`, `lua_memory`, `sends`, `fuel_budget` or `imports` that section 2 or 3.4 refuses | the mod and the key |
| the same mod twice in the list | the mod |
| a `replaces` that names no base module, or two parts that replace one module | the module, and the mods |
| a handler module that breaks the rules of `specs/hooks.md`, section 2: not relocatable (no `env.__memory_base` import); an export, a data word or an import its entry doesn't allow (a table import of more than 1024 slots among them); a data or element segment outside its own window or table, or at an offset other than `__memory_base` or `__table_base` plus a constant; `memory.grow`; a table write; a start function; a mutable global it defines other than its fuel counter; fuel metering that isn't rule version 1's; or a trap in `__wasm_apply_data_relocs` or `__wasm_call_ctors` | the mod, the part and the first such item: `mods: TADR keys 0.1 (9c1e05a7b3f2): module filters has export foo, which its entry doesn't allow` |
| a region larger than 1 GiB | the size |
| a synced `lua` part whose name and file together are more than 327664 bytes (section 4.16) | the mod and the part: `mods: TADR keys 0.1 (9c1e05a7b3f2): lua part keys is too large (400000 bytes with its name; at most 327664)` |
| a client mod that is in the mod set's list too, or a mod in a `--client-mod` list that is not a client mod (section 4.16) | the mod |
| a declared client mod that the host's `client_mod_policy` doesn't allow (section 4.16) | the mod: `mods: client mod Megamap 1.2 (5d0c2e91aa47) is not allowed by the host` |
| a `mod_set` key that the resolved digest doesn't equal, two lists that differ (section 4.1), or a saved game of another set | the first mod that differs, or the base modules |

Dependencies and conflicts between mods other than these are not btm's: a mod can't require or exclude another, and
the lobby program decides what goes in a set.

### 4.15 Data keys

In this version `data_keys` decides only whether the set has a custom-key area (section 3.4): btm doesn't compare the
names it lists with the keys the files hold, and gives no warning for a key that no mod lists or a listed key that no
file holds. Those warnings are deferred.

### 4.16 Synced and unsynced code, and client mods

- **Synced parts** run in their mod's arena in the region, at the same calls on every machine: they may answer hooks,
  send effects and write their mod's store (`specs/hooks.md`, `specs/lua.md`), and their state is saved and hashed as
  section 3.5 says. The host hands a synced part's name and file to the Lua runtime's `Load` in its scratch area (the
  manifest's `scratch`, 327680 bytes from 720896, `kit:docs/module-abi.md`, section 2.1; `specs/lua.md`, section 4.2),
  so a synced `lua` part whose name and file together are more than 327664 bytes refuses the set (section 4.14).
- **Unsynced `data` parts** are files only the player's own presentation and window read (section 4.4).
- **Unsynced `lua` parts** run in a Lua state of their own on one client, outside the region (section
  3.5): never hashed, never saved in the match state, answering no hook, with no `Send` and no `StoreWrite`
  (`specs/hooks.md`). They act on the match only through the player's own input, as the player's commands do.
  `specs/client-lua.md` states when they run, what they can read and change, and their limits. Running them changes no
  record, match text, digest or hash.
- **A client mod** is a mod whose `parts` has at least one part and only unsynced parts, whose settings are all of
  scope `client`, and whose manifest has none of `hooks`, `sends`, `store`, `lua_memory`, `options`, `data_keys` and `hides`,
  when a player loads it with `--client-mod`. Its scripts are text, so any player can read what it does. A player's client
  mods are not in the set's list, the canonical encoding or the mod-set digest, so players with different client mods play
  together. The same mod may be in a set's list instead: then every player has it, it is in the encoding as any mod of the
  set, and each player turns it off, or parts of it, for itself (sections 4.7 and 4.17).
- **The player's list.** A player's client mods are the `--client-mod` digests, in order, at most 16, no digest twice.
  Each is read from the store and checked as section 4.3, step 1, checks a mod; a mod that is not a client mod, and a
  client mod in the mod set's list, are refused (section 4.14).
- **Declaring it.** Each player's list is declared, whether or not its client mods run. A guest sends its list to the
  host in the battle room; the host sends every player's list to every peer with the room's state, and the room shows
  each player's client mods with that player, by name, version and short digest, or by short digest for one not in the
  viewer's store. That exchange needs the room protocol of #250, which doesn't carry the lists yet: in this version
  the match text holds only the host's own `client_mod` lines, and each player checks its own list against the
  policy, as below. With it, the match text and the record carry every player's list as `client_mod P D` lines (section 4.8),
  `P` the player's index in the match text (0 to 9) and *D* the mod digest, one line per mod in the order of that
  player's list. A peer may run another player's declared client mods on its own client to see what they do; the
  lists are there for that.
- **The host's policy** is the match text's `client_mod_policy` line: `any`, every client mod is allowed; `none`, no
  client mod is; or `only D1,D2,...`, only the client mods of those digests (at least one, separated by commas). With
  no line it is `any`. Before it loads, each player checks its own declared list against the policy, in the order of
  the list; at the first client mod the policy doesn't allow, the match doesn't start for it: a guest leaves as section
  4.11 says, and any other program refuses as section 4.14 says, with a line naming the mod.
- **What a declaration is.** It is transparency, not a sandbox. Every lockstep peer holds the whole state of the match,
  so a modified btm can show a player what it likes whatever it declares, and even the hashed state tells a mod
  everything there is to know. btm gives unsynced code no read access that synced code lacks and limits none of what it
  reads; what keeps a mod honest is that the others can see that a player uses it and try it themselves.

### 4.17 Switching off a match mod's unsynced parts

A mod of the set may have unsynced parts, which every player has, since the manifest lists them. Each player may switch
off the unsynced parts of a mod of the set for itself, with `--mod-unsynced-off N`; they are on when it doesn't. The
switch covers the unsynced `data` parts and the unsynced `lua` parts. It is the player's own preference: it is not in the canonical encoding, the mod-set digest, the match text or the
record, and it changes nothing of the synced parts, the region or the hash. An unsynced `lua` part
that is switched off is never loaded (`specs/client-lua.md`). During a match the mod menu switches a mod's unsynced `lua` parts, and a
client mod's too (`specs/client-lua.md`, section 4.10). A mod that wants finer switches gives its unsynced parts a `when` (section 2).

### 4.18 The reference mods

Three mods with synced parts live in btm's own repository, in its `mods` folder, as examples of the formats of this spec: **TADR keys**,
in `mods/tadr-keys/`, an example of the COB value sets, in `mods/examples/cob-values/`, and one of a higher unit limit, in
`mods/examples/large-armies/`. They are not part of the
base set and play only when a session's list names them. What the TADR keys mod does is observable, so it is stated
here. A weapon key is **on** when its value reads, by Lua's `tonumber`, as a number other than 0. A weapon or unit type without a
key, or with a value that has no meaning below, gets the engine's rule.

| Key | On the hook | Rule |
| --- | --- | --- |
| `nottoair` (weapon) | `CanTarget` | on: no to every candidate whose `Unit.flying` is `true`. A landed aircraft is not flying, and stays a target |
| `nottounderwater` (weapon) | `CanTarget` | on: no to every candidate whose `Unit.submerged` is `true` |
| `surfacefire` (weapon) | `CanReachOutOfWater`, `ProjectileLeavesWater` | on: yes to both |
| `notoverwater` (weapon) | `CanFire` | on: no while `Unit.overwater` of the weapon's own unit is `true` |
| `notoverland` (weapon) | `CanFire` | on: no while `Unit.overwater` of the weapon's own unit is `false` |
| `veterancythresholds` (unit) | `VeterancyLevel` | a list of numbers, separated by spaces or commas; words that are no number are skipped. For every use but 3, the level is how many of the numbers the unit's kills have reached; with no number, the engine's |
| `veterancyaccuracybuffrate` (unit) | `VeterancyLevel` | a number of 1 or more: for use 3, the level is the kills divided by it, rounded down |
| `transportedexplodeas` (unit) | `DeathWeapon` | a weapon's name: a carried unit that dies without a self-destruction sets off that weapon; a name `Weapon.find` doesn't find leaves the engine's |
| `transportedselfdestructas` (unit) | `DeathWeapon` | the same for a carried unit's self-destruction, and its carrier's |

Blast damage is unchanged by the two `CanTarget` keys, and a player's attack order is obeyed whatever they say, since `CanTarget`
is not raised for it (`specs/hooks.md`, `CanTarget`).

Five client mods, **Megamap**, **Hook**, **Snap**, **Hotkeys** and **Scale**, live there too; `specs/client-lua.md`, section 4.12,
states what they do.

### 4.19 What a program that manages mods asks btm

Two commands of `btm-playtest`, behind the `mods` feature, tell a program such as the lobby which mods this build plays. Each is the first
argument, needs no game directory, starts no match and writes no file of the store. The JSON of both has `schema`, 1, which
changes when a key's meaning does; a reader ignores a key it doesn't know.

**`--mod-interfaces`**, alone, prints an object that is the same for every run of one build:

| Key | Value |
| --- | --- |
| `version` | the line `--version` prints |
| `format` | the manifest's `format` (section 2) |
| `requires` | each key `requires` may have, with the version this btm supports |
| `options` | each option this btm supports, an option inside another as `sizes.max_units`, with the `min` and `max` of its integers |
| `keys` | the top-level keys a manifest may have |
| `hooks` | the names of the hook points that a module of this build raises, in the order of the catalogue |
| `imports` | the names `imports` of a handler module may list |
| `replaces` | the base modules a `module` part may replace: none in this version, whose loader doesn't run a replacement |

An option can be added with no change of the `options` version, so a program compares a mod's options by name and not by that version alone.
A mod that asks for something this object doesn't have is refused by this build. One that asks for nothing else may still be
refused, for another rule of section 2 or for what only its files show: `--check-mods` decides.

A release has this object as a file beside each archive, `<archive's name without its ending>-mods.json`, so that a program knows which mods a
build plays before it downloads the build.

**`--check-mods`**, with the launch arguments of section 4.1 and optionally `--json`, resolves the session as a start with these arguments
does, client mods included, and loads it: the modules, the handler modules and the Lua runtimes. It doesn't run a script, which a match does only after the map is loaded, so it
says nothing of an error in one. It exits with 0 when the set can be played. Otherwise it exits with 1 and writes the line of section 4.14 on the
error stream; an error in the arguments is written there too. Without `--json` it prints the same facts as text for a person. With it, it prints:

- when the set can be played, `ok`: `true`; `mod_set`: the mod-set digest, or null for the base set; `mods`: the set in load order,
  each with `digest`, `name`, `version` and `settings`, the value of every setting of scope `synced` as a boolean, an integer or a string;
  `client_mods`: the player's, each with `digest`, `name` and `version`; `options` and `warnings`, below;
- when it is refused, `ok`: `false` and `error`: the line.

A mod is named in `options` and `warnings` by its place in the set, from 1. `options` has a key only for an option that a mod sets: `max_units` and `search_steps` are each
`{"value": V, "from": N, "overrides": [{"mod": M, "value": W}, ...]}`, with the value the match has, the first mod that asks for it, and every mod that asks for
less; `cob_value_sets` is a list of `{"set": S, "mods": [N, ...]}`, the mods that turn each set on.

A warning doesn't refuse the set. `{"kind": "match_text", "bytes": B, "max": M}` says that the set's lines of the match text (section 4.8) take *B* bytes, more than
the *M* a match between people may have, so the set can only be played alone; just under *M*, the rest of the match text may still not fit. `{"kind": "data_overlap", "path": P, "mods": [N, ...]}` is a path, folded as section 4.4 says, that more than one mod of the set
supplies for this player: the last mod's file is used. An unsynced part that is off (section 4.17, or its `when`) doesn't count.

## 5. Exactness

Every integer is little-endian. A **string** is its byte length as a 32-bit unsigned integer, then its bytes.

### 5.1 The canonical encoding and the mod-set digest

The canonical encoding of a resolved set is these bytes, in order:

1. the 11 ASCII bytes `btm mod set`, then the 32-bit integer 1, the version of this encoding;
2. the module set (section 4.5): its count *M* as a 32-bit integer, then for each module, in the order of their names
   compared byte by byte as unsigned values, its name as a string and its digest (32 bytes);
3. the mods: their count *N* as a 32-bit integer, then for each mod in load order its mod digest (32 bytes), the number
   of its declared settings as a 32-bit integer, and for each setting in declaration order its name as a string, a type
   byte (1 `bool`, 2 `int`, 3 `choice`) and its value: one byte, 0 or 1, for a boolean; a signed 32-bit integer for an
   integer; the choice's text as a string for a choice;
4. the options record: its 64 bytes, as section 3.3 lays them out.

Every setting is encoded with its value, whether the input gave it or it is the default, so giving a default doesn't
change the encoding. The **mod-set digest** is the digest of the canonical encoding. It depends only on the resolved set:
no path, file time, store location, host, or order of the launch arguments enters it. The data namespace, the hook
handler order and the region's layout are not encoded: they follow from the mods' manifests, which the mod digests
cover, by the rules of this spec. A mod digest covers the whole manifest, so the digests of a mod's unsynced parts too;
what is not encoded is anything of the client mods (section 4.16) and each player's switch of a mod's unsynced parts
(section 4.17).

### 5.2 The game data digest

The player's game data isn't in the store, and is not part of the mod-set digest. It is identified by the **game data
digest**: the digest of the 14 ASCII bytes `btm game data ` (the 13 characters `btm game data`, then one space,
0x20), the 32-bit integer 1, the number of
archives the mount sequence mounted as a 32-bit integer, then for each archive in mount order its file name, with `A` to
`Z` turned into `a` to `z`, as a string, and the digest of its file (32 bytes). Loose files are not covered. A record
carries it (section 4.8); the battle room's check of the game data doesn't change.

### 5.3 The sync hash with mods

With a set other than the base set, the sync hash of a tick is the first 8 bytes, read as a 64-bit little-endian integer,
of `H_sync` (section 2, "Digests") of the sync span (section 3.5) as it is at the end of the tick, hashed as one
input: 64 + 1048 × *M* + 32 × *S* + 32 × *A* bytes, from the sync prefix's first byte to the last arena digest. The
prefix puts `btm sync 1`, the mod-set digest and the sync hash the tick has without mods in it. It is computed on the sync ticks
of section 3.5, and on the tick a match ends on, at which the sync hash without mods is computed.

## 6. Quirks

None.

## 7. Examples

1. **The base set's encoding**, with the build's 15 base modules (`ai`, `economy`, `features`, `los_radar`, `map`,
   `mission`, `movement`, `orders`, `pathfinding`, `players`, `scripts`, `targeting`, `units`, `weapons`,
   `wind_meteors`): `62 74 6d 20 6d 6f 64 20 73 65 74` (`btm mod set`), `01 00 00 00`, `0f 00 00 00`, then
   `02 00 00 00 61 69` (`ai`) and its 32-byte digest, and so on up to `wind_meteors`; then `00 00 00 00` (no mod); then
   `01 00 00 00` and 60 bytes of 0 (the options record). The digest depends on the build's module files, so it isn't
   given here. To check a SHA-256 implementation: the digest of no bytes is
   `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.
2. **A setting.** A mod whose one setting is `{"name": "range_bonus", "type": "int", "default": 0, "min": 0, "max": 100}`,
   given `--mod-setting 1:range_bonus=25`, has after its digest `01 00 00 00`, `0b 00 00 00`, the 11 bytes `range_bonus`,
   `02` and `19 00 00 00`. Without the argument the last four bytes are `00 00 00 00`, as they are with `range_bonus=0`
   given, so those two give the same digest.
3. **The region of one mod** with one setting, a `store` of 1000 bytes, no `lua` part and one handler module with one
   handler, on `CanTarget` with no filter, at catalogue version 1.3 (*N* = 19, so *P* = 192): the hook-active words are at
   128, and the directory at 320 has *K* = 9 entries (ids 1, 2, 3, 6, 15, 16, 17, 18 and 19; 144 bytes), ending at
   464. The mod table is at 512 (64 bytes), the settings at 576 (4 bytes), the handler window at 65536 (32768 bytes),
   the store at 98304 (1000 bytes), the sync prefix at 99328, the hook state record at 99392 (1048 bytes) and the store
   digest at 100440, ending at 100472; `CanTarget`'s interest bitset is at 100480 (32 bytes), and the one handler
   filter record at 100544 (112 bytes), ending at 100656. The size is 131072, two pages, so with this btm's manifest the memory has
   10524 pages (6426, then 4096 for the second load region, then 2), the region starts at 689569792, and the handler module's window, and
   so its `__memory_base`, is at 689635328; it has its own table, and the shared table stays at the manifest's `table_size`, 560 slots. Hook-active word 20 is 689670272, the bitset's address. The mod
   table's entry has the settings offset 576 and count 1, the record offset 99392, the store offset 98304 and size 1000,
   and 0 for the arena. With a synced `lua` part as well, the Lua module's window would be at 65536 (its `data_base`
   689635328, its `table_base` 560, the shared table 816 slots), the handler window at 3211264 (`__memory_base`
   692781056), and the
   directory would gain ids 4 and 32, with the later sections moved after them. The sync span is the 1144 bytes from 99328 to 100472: the prefix, the record and the store
   digest. While the store is still 1000 zero bytes, its digest is
   `e8d303b248309a611deca3391a7b07adfca71e98d91e216bd23dab50a4765ee3`. To check a BLAKE3 implementation: `H_sync`
   of no bytes is `af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262`.
4. **Layering.** Mod 1 has `units/ARMX.FBI` and mod 2 has `units/armx.fbi`: a lookup of `UNITS\armx.fbi` gives mod 2's
   file, and a search of `units\*.fbi` gives mod 2's `armx.fbi` first, then the game's files, with neither mod 1's file nor
   an `ARMX.FBI` of the game's archives in it.
5. **A version refusal.** A mod with `"requires": {"hooks": 2}` refuses the set with
   `mods: TADR keys 0.1 (9c1e05a7b3f2) needs hooks version 2; this btm has hooks version 1`.

No kit recording covers this spec: the base set's traces are the kit's, and the rest is judged by btm's own tests.

## 8. Kit version

Kit `interfaces-v239`. This spec cites `kit:layout.json`, whose records the mod region stays outside, the data words of
`kit:docs/module-abi.md`, section 8, and the match text's format, `kit:docs/scenario-format.md`. It changes no file of
the kit: the record layout, the replay format the kit reads and `kit:wasm/modules.json` stay as they are.

## Questions of #249

- **Layering data files:** section 4.4. A mod's file replaces the game's, and an earlier mod's, by folded name; it reads
  as an archived file, so `specs/weapons.md` Q12 doesn't drop it; a mod removes the game's files with `hides`.
- **The player's game data:** the game data digest of section 5.2, over the mounted archives' contents. A record carries
  it; it is not part of the mod-set digest.
- **Dependencies and conflicts:** left to the lobby program, except the conflicts of section 4.14.
- **Versions:** `requires` (section 2) and section 4.14: refused, naming the mod and the version.
- **Settings:** section 4.7 (boolean, integer and choice), encoded as section 5.1 says; those of scope `client` are each
  player's own and in no encoding.
- **Single player and campaigns:** a session plays one set for all its matches, campaigns included (section 4.3); a
  saved campaign game records the set (section 4.9).
- **The build:** section 4.12.
- **The store:** section 4.2.
- **Synced and unsynced code:** section 4.16. Synced Lua runs in the region and is saved; its store's digest, made again
  after each tick that wrote it, and its arena's, made again from the arena's start to its in-use mark once in every
  30 ticks, the mods taking turns, enter the sync hash of each sync tick, which hashes nothing more (sections 3.5 and
  5.3). Unsynced Lua lives outside the region and is never hashed or
  saved.
- **Client mods:** section 4.16. Unsynced Lua and data only, chosen per player and outside the mod set, so players with
  different client mods play together; every player's list is declared to the peers and recorded, and the host's
  `client_mod_policy` can restrict it. A declaration is transparency, not a sandbox.
- **A match mod's unsynced parts:** section 4.17, a local switch outside the digest.
- **Deferred:** the table sizes of #200 other than the units of a player (reserved words of the options record; other keys of `sizes` are refused), behaviour options of
  #1 other than the COB value sets, removing a file, and the bytes of a saved game's file, which wait for btm to write
  saved games.
