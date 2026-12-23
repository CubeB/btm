# engine implementation notes

## What was built

`src/lib.rs`: a `no_std` Rust module following `specs/engine.md`: the 32 slots of `EngineEntries` (`GameRand`, `RandomInt`, `SimAlloc`,
`SimFree`, `SimRealloc`, `LoadAlloc`, `RecordSimEvent`, `SimCaptureAlloc`, the 22 network stubs, `LoadBegin`, `LoadEnd`), the data words
`g_game`, `g_simGlobals`, `g_blockBase`, and the three `engine_host` imports (`Fail`, `Log`, `TestMode`). `build.sh` links at data base
163840 and table base 16 with the stack after the data, wraps the NaNs (`tools/wasm_nan.py`), meters (`tools/wasm_fuel.py`), embeds
`manifest.json` (the kit's entry named `engine` less its placement: `data_base`, `table_base`, `blocked`, which `core/manifest.json` holds
as for every module) and ends with the `--check` of the canonical-NaN pass. The module does no float arithmetic.

The module keeps everything in the block: the streams at 0x10 and 0x14 (stepped by `GameRand` only), the generator's word in
`SimGlobals.g_randomSeed`, the load words at 0x20 to 0x28, the queue and the arena at the offsets the host wrote at 0x2c and 0x30.
The sizes of the queue and the arena are the head's words 0x34 and 0x38 when they are not 0 (btm's own: `specs/engine.md`, section 3, "Larger sizes").
The allocator uses the head's own words 0x00 (the bump offset, 0 until the first call) and 0x04 (the head of the list of large free
chunks), 128 lists of free chunks of one size each (from 24 to 1040 bytes) in the 512 bytes at block offset 64, and a header of 16
bytes before each allocation: the chunk's size, the size last asked for, a tag that holds the chunk's address while the chunk is live,
and the next free chunk. An address is live when its chunk's tag says so: the module checks that the address is 8-byte aligned, above
the lists and below the bump offset, that the tag matches and that the chunk's size is sane. The chunk before the bump offset goes back
to it when freed; other free chunks stay on their lists; when a request finds no room, one pass merges every run of neighbouring free chunks (and returns the last to the bump offset) and the request is tried again; when it still finds none, it takes the smallest chunk of the 128 lists that is larger than it asks for. A realloc grows a chunk in place when it is the last one.

## Build

`sh build.sh` in /work/engine on the last commit: exit status 0, last line `wrapped target/wasm32-unknown-unknown/release/engine.wasm: 7480 -> 7480 bytes`
(the `--check` that follows it prints nothing when the file keeps the rule).

## Unclear in specs/engine.md

- Where the game record lies. The spec gives the globals record, the queue and the arena to the host's `SimAlloc` calls, and says the
  module's allocator owns every address of the block above the head, so the game record (which `g_game` names and which is in the
  block) can only be one more `SimAlloc` of the host. The core allocates it first.
- The 128 lists of free chunks and the block's first 576 bytes: the spec says the space above the head is the allocator's, and the
  words 0x00 to 0x0c are its own. The module takes the first 512 bytes above the head for its lists, which costs 576 bytes of
  capacity that "a size from 0 to the block's size" does not count; no size is given as the largest that must fit.
- Liveness is "a fact about the calls the module has answered, not about the bytes at the address": the module keeps it in a tag in
  the chunk's header, so an address inside a live allocation (not its start) whose preceding bytes happen to read as a tag is taken for
  live; no vector can do that unless it writes the tag.
- `RecordSimEvent` with `kind` 0: the spec calls it outside the contract; the module ignores it as it ignores 24 and above 35.
- A `Fail` message of the load region: `load_data: the region is full` and `load_data: LoadAlloc outside a load`, from the text of
  section 13; the spec says the kit's `host` vectors judge them.

## After the review of the first session

- Fragmentation (review 4): `alloc` runs `defrag` once when no free chunk and no bump space holds a request; a block with room in pieces now holds what it has room for. Other calls are as before. The large list is still scanned linearly per miss (first fit); that cost is the module's own and not judged.
- `LoadBegin`'s volatile read of `KEEP` (review 11) is kept: it keeps the table import and the element segment that ABI 9.1 requires, and a change of the module for no behaviour has its own risk with the fuel pass.
