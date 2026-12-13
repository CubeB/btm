# wind_meteors implementation notes

## What was built
`wind_meteors/` is a `no_std` Rust cdylib (`src/lib.rs`) built by `wind_meteors/build.sh`:
- `ld-wrap.sh` is the linker wrapper. rustc passes `--stack-first` and `--allow-undefined`, which the ABI forbids, so the wrapper removes them. The `__heap_base` and `__data_end` exports are removed the same way.
- `fuel.py` is the fuel pass (ABI 11, rule v1). It works on the `wasm-tools print` text: it inserts the decrement at every function entry and loop top, then adds the counter global, `__fuel_set` and `__fuel_get`.
- Link options: data base 196608, table base 48, stack 4096.
- Flags: `target-cpu=mvp` plus sign-ext and bulk-memory, so no non-trapping float conversions. `d2i` does the guarded double-to-int conversion by hand.
- Every helper is `#[inline(always)]`, to keep the fuel use of a tick small against the 250 budget.
- Block fields are packed (unaligned), so all accesses are unaligned loads and stores at the offsets in `layout.json`.
- The sine table is a 512-entry `static` generated from the spec formula.
- `EmptyShutdownPreCleanup` volatile-reads a static function-pointer table. That keeps the `env.__indirect_function_table` import, which ABI 9.1 requires, and it is the element segment at table base 48.
- The module is 6850 bytes against a 13100 budget.

## Update to spec v59 / kit interfaces-v59 (wind_meteors 3.1)
- `UpdateWind(stream)` is one slot now; `Apply(event, size)` replaces the Enable/Disable/SetMeteorParams/CmdMeteor entry points (kinds 64-69, size checks per the spec).
- A meteor is published with `services.Emit` (a 36-byte SPAWN effect, weapon as a slot in `Game.weapons`, -1 for none) instead of `weapons.SpawnProjectile`. The `CommandArgs_GetIntArg` import is gone.
- `SimGlobals` meteor offsets moved down by 4 bytes (checked in `layout.json`); `Game` offsets are unchanged.
- `d2i` now follows the spec: truncate to 64 bits and keep the low 32; NaN, infinity or 2^63 and above gives 0 (the old one gave 0x80000000 on overflow).

## Verdicts, in order
1. req1: `equal` (3 recordings, every scenario, digest and view).

2. req2, req3: no verdict. The gate answered at once with `the gate wrote no usable result (exit 2): No such file or directory: .../gate/reqN/out/result.json`. The module submitted is byte-identical to req1's (6850 bytes), so this is a gate fault, not a difference.
3. req4 (after the review answers, same 6850-byte module): `equal` (3 recordings, every scenario).

## Answers to /srv/inbox/review.md
- 1 (`--no-stack-first`): `ld-wrap.sh` now appends `--no-stack-first` when the linker's help lists it. The local LLD 20.1.8 doesn't, and rejects it, so it's left off there and the stack falls after the data (top 202176, in the window). Not verifiable against 22.1.8 here.
- 2 (`EmptyShutdownPreCleanup`): kept. The volatile read keeps the table import and element segment ABI 9.1 requires; commented in the source. Unobservable.
- 3 (unterminated name): the spec calls it undefined; the copy is bounded at 32 bytes. Kept.
- 4 (weapon slot range): the spec says it never happens in a match. No guard.
- 5-8: nits, left. The dead `return` and spare NUL in `BAD` are harmless; `d2i` guards follow spec 5; the size-guarded arms are correct.
- 9: `fuel.py` and `build.sh` now use temporary directories and the unused `ng` is gone.

## Unclear points in the spec or kit
- ABI 3.1 says `--no-stack-first`; this toolchain's linker default already puts the stack after the data, so the option is not passed. rustc's `--stack-first` is removed by the linker wrapper. The stack top (202176) lies inside the window.
- `fuel.py` is my own pass (the kit now has `tools/wasm_fuel.py`; its `--check` accepts the module).
- `SaveMeteors`, `LoadMeteors`, `FatalError` and the Q3 outcomes follow the spec text only; no recording has them.
- The header's DISABLE comment ("drops no meteor") reads differently from spec Q4 (a due shower starts and is then made inactive); the module follows the spec and was equal.

# btm-files: the files gate loader (second session)

## What was built
- **The merge.** `main` is merged into `impl/files-port` with a merge commit (`.gitignore` kept every line of both sides). The earlier commits are untouched.
- **The namespace of the game** (`files/src/vfs/game.rs`, not ported; written from `specs/files.md` and `docs/files-gate.md`): `GameFiles` holds the game directory, the mounted archives in search order and the open files, and has the calls of the gate's table. It reads each archive with the ported `Archive`, which now also keeps the stored directories (`TreeDir`, in stored order, names as stored) because the game splits an archive path at `\` only, takes the last stored entry of a name and lists in stored order; the overlay `Fs` (`/`-separated, sorted, last mount wins) stays as it was and the gate does not use it. `vfs/wildcard.rs` is `MatchWildcard`, with the 100-position limit and the `*`-meets-`*` rule (Q6).
- **The loader** (`files/src/loader.rs`, `loader/json.rs`, `loader/readings.rs`, and the binary `files/src/bin/loader.rs`): `btm-files-loader files --game DIR CALLS OUT`, built with `cargo build --locked --release -p btm-files --bin btm-files-loader` (the binary needs the default feature `vfs`). It answers every call of the gate's table, writes the `fatal<TAB>null` line and stops at a chunk that cannot be unpacked, at a TDF file that cannot be parsed, and (my choice, no vector) at a COB, GAF or 3DO file the readers refuse. A name or a value is written with bytes outside 0x20 to 0x7e as `\u00XX`; integers are integers and `null` is `null`.
- **Changes to the crate where a vector or the gate's page differs from the port:**
  - GAF: a frame whose `compressed` byte is not 0 or 1 was refused (`BadCompression`); the game tests it against 0, the fixture's `Cuts` entry has 2. The check and the error variant are gone.
  - 3DO: `ThreeDo::parse_game` reads a model as the game does (a negative count is none, no version check, a name offset of 0 is no name); `parse` and `parse_with_limits` keep their strict reading and their tests. `ThreeDoObject::game_order` gives the selection and the primitives in the order of the gate's page (Q5).
  - COB: `cob::read_file` (`cob/file.rs`) is the gate's reading (signed counts, a negative one an empty list, the pair table, a version of any value); `Program::load` is unchanged.
  - Archives: a chunk that runs past the end of the archive is now `Error::OutsideArchive` (it is still a malformed archive for `is_malformed_archive`), which is what tells `-1` / `null` (the `truncated` vector) from a fatal error.
  - The `digest` helpers that only the namespace uses sit behind the feature `vfs`.
- **3b.** The archive-rejection note starts `btm-files: archive rejected: ...` (it said another project's name).
- **3a.** `fixed_from_authored` is `ftol_low32(value * 65536.0)`; `ftol_low32` has no PROVISIONAL mark and cites the rule (truncate toward zero to 64 bits and keep the low 32 bits; 0 for a NaN, an infinity and a magnitude of 2^63 or more). Its test holds the 134 edge records of `runtime/vectors/ftol.bin` (bits and result) as a table, so CI needs nothing of `/data`. I also ran all 6800 records of `ftol.bin` against the rule (they agree), and `atoi.bin` against `parse_tdf_integer` (6703 records, 0 differ). `parse_tdf_float` stays PROVISIONAL, and its comment says what the check showed: `double_text.bin` has 3203 records, 11 differ (a mantissa of 16 or more digits, and the denormal range, one unit in the last place).

## Results of my own run of every vector
`python3` runner (a throwaway script outside the repository): builds the fixtures with `tools/filesfixtures.py build` (`check` says every file matches), writes each vector's calls as the tab-separated file, runs `btm-files-loader files --game DIR CALLS OUT`, parses each line, and compares the call name and the value with the stored `[call, value]`, with the types (an integer is not a float or a boolean, `null` is not 0) and strings as the parsed characters.

| Group | Vectors equal | Differ |
| --- | ---: | ---: |
| mounting | 7 | 0 |
| lookup | 6 | 0 |
| listing | 8 | 0 |
| reading | 13 | 0 |
| malformed | 6 | 0 |
| formats | 3 | 0 |
| cob | 3 | 0 |
| gaf | 3 | 0 |
| 3do | 3 | 0 |

## The checks, and what this VM could not do
The VM has Rust 1.87.0, no `rustup`, **no `rustfmt` and no `clippy`**, and no way to fetch them (only crates.io is reachable). So:
- `cargo fmt --all --check` and `cargo clippy --locked --workspace --all-targets -- -D warnings` **were not run**. I wrote the new code to the usual `rustfmt` shape by hand (lines of at most 100 columns, no indexing in non-test code, no unwrap, expect or panic outside tests); the host must run both with 1.99.1.
- **The crate needs Rust 1.88**: `files/src/cob.rs` (`slice::as_chunks`) and `files/src/three_do.rs` (twice) use it, and 1.87 rejects it (`E0658`), so `cargo test` and the wasm32 check fail on this VM's toolchain at those three lines, in the committed tree too. I did not work around it in the sources (see `SPEC-QUESTIONS.md`, L-Q1). I ran everything else on a scratch copy outside the repository in which only those three calls were replaced by `chunks_exact` (a script copies `/work`, patches the copy and builds it): there `cargo test --locked --workspace` passes (181 tests, 0 failed, the earlier tests included), `cargo build --locked --workspace --all-targets` has no warning, and the vectors above were run on that build. `Cargo.lock` is unchanged (`--locked` passes; the only new dependency flag is `optional = true` on `miniz_oxide`).

## 3c. The parsers build for wasm32
The parsers (`tdf`, `cob`, `gaf`, `three_do`) need only `sha2`; the namespace and the loader are behind the feature `vfs` (default on), so no split of the crate was needed. The command:

```sh
cargo check --locked --target wasm32-unknown-unknown -p btm-files --no-default-features
```

(`rustup target add wasm32-unknown-unknown` first.) It passes on the scratch copy of this session without a warning; on the committed tree with 1.87 it stops at the three `as_chunks` calls above, and should pass with 1.99.1. With the default features the crate also checks for wasm32 (the namespace compiles; its file calls fail at run time), but the line above is the one that states what a module links. I did not touch `.github/`; the host adds the step.

## 3d. The GAF decode limits
`Gaf::parse` and `GafMetadata::parse` use `GafLimits::default()`:

| Limit | Default | What it counts |
| --- | ---: | --- |
| `max_frame_refs` | 1 048 576 (1 << 20) | the frame and subframe references of the whole file |
| `max_decoded_pixels` | 134 217 728 (128 << 20) | width x height summed over the distinct frames |
| `max_composite_depth` | 64 | the depth of subframes inside subframes |
| `max_expanded_frames` | 65 536 (1 << 16) | the frames reached below each root frame, a shared subframe counted every time |
| `max_expanded_pixels` | 134 217 728 (128 << 20) | the same for pixels |
| `max_rle_commands` | 134 217 728 (128 << 20) | the commands decoded across the distinct compressed frames, zero-length skips and re-read short rows included |

Two ceilings are fixed and not in `GafLimits`: one frame of more than 16 777 216 pixels (`MAX_GAF_FRAME_PIXELS`, 16 << 20) is refused, and `max_composite_depth` cannot be set above 1024. There is no cap relative to the size of the input and none was added. A file that exceeds a limit gets no partial reading: `Gaf::parse` returns `Err(GafError::...)` (`AggregateFrameRefsExceed`, `AggregateDecodedPixelsExceed`, `AggregateExpandedFramesExceed`, `AggregateExpandedPixelsExceed`, `AggregateRleCommandsExceed`, `CompositeDepthExceeded`, `ExpandedFramesExceed`, `ExpandedPixelsExceed` or `FrameTooLarge`, inside `InEntry`, `InEntryFrame` or `InFrame`), and the loader answers the `gaf` call with the `fatal` line. A caller that wants other bounds uses `Gaf::parse_with_limits`. None of the fixtures comes near a limit; the host checks a retail install.

## Where the spec or the kit was unclear
- The gate's page does not say what a COB, GAF or 3DO file that the reader refuses gives (no vector calls one): the loader writes `fatal`. It also leaves open `readat` past the end of a file (the loader gives the zero buffer, with the bytes there are), `seek` below -1 or past the end of an archived file (the position is kept as asked; -1 for a loose file below -1), and a `read` with a negative size (0 bytes).
- `docs/files-gate.md` says a disk listing has `.` and `..` "where the pattern matches them"; the loader gives them for every directory that exists, including the game directory (the `listing` `root` vector shows it).
- The spec's `MatchWildcard` rule says which positions the matcher drops at its limit is not judged; mine (a list of positions, closure of a `*` added with it, no deduplication, the first 100 kept) gives the two judged calls 0, and is a guess for any other.
- An archive whose directory the port refuses (a cycle, a name with `..`, a size past the limits) is skipped by the mount as one that cannot be opened; the gate names only the header and footer.
- `interfaces/files.h` words `ResolveShadowedFiles` the other way round from the vectors (as the spec already says); the vectors were followed.
- The kit's `vectors.json` entries for `float_text` and `double_text` give a rule ("Text to a number") that is not what `parse_tdf_float` computes; it is the reason for the PROVISIONAL mark and no vector of the gate needs more.

## Round 2: the host's fmt and clippy findings (Rust 1.99.1)
Applied by hand from `findings-fmt.txt` (18 hunks, 8 files) and `findings-clippy.txt`; no behaviour changed.
- **fmt**: `cob/file.rs` (the `start` binding split over two lines), `lib.rs` (`loader` module before `tdf`), `loader.rs` (the `vfs` import on one line, `open` and `find` calls on one line), `tdf.rs` (the 134 `ftol` test cases indented by four more spaces), `three_do/order.rs` (`vertices` chain broken over lines), `vfs/game.rs` (`pattern` if-else on lines), `vfs/game_test.rs` (six long `assert_eq!`/`assert!`/`write_file` calls broken over lines), `vfs.rs` (the `mod game_test` and the `pub use` lines moved to the sorted places).
- **clippy `collapsible_match`** (`vfs/wildcard.rs`): the inner `if` is now a guard, `Some(&q) if q.eq_ignore_ascii_case(&c) => ...`, as clippy suggests. A guard that fails would leave the match non-exhaustive, so I added `Some(_) => {}`, which does what the old fall-out of the `if` did (nothing).
- **fmt, last hunk** (`vfs/wildcard.rs`): the `Some(&q) if q.eq_ignore_ascii_case(&c) => { ... }` arm is now laid out as rustfmt 1.99.1 wants (guard on the pattern line, body indented one level less), applied by hand.
  Layout only; no behaviour changed. The 1.87 `cargo test` result below was re-run after it.
- **Own run**: as in round 1 (L-Q1), 1.87.0 rejects `as_chunks` (committed tree, before and after this round). On a scratch copy outside the repository with only those three calls replaced by `chunks_exact`: `cargo test --locked --workspace` 181 passed, 0 failed; `cargo check --locked --target wasm32-unknown-unknown -p btm-files --no-default-features` passes. I could not run 1.99.1's rustfmt or clippy.
- **Vectors**: fixtures rebuilt (`check`: every file matches), loader built from the scratch copy, all nine groups equal (mounting 7, lookup 6, listing 8, reading 13, malformed 6, formats 3, cob 3, gaf 3, 3do 3; 0 differ).

## scripts 4.0 update (branch impl/scripts-load)
- `LoadScript(type, name)`: `files.LengthByName`, one `files.ReadAt` of the whole file into a `LoadAlloc` buffer, a second
  `LoadAlloc` of a 48-byte header (version, count, pieceCount, checksum, staticCount, 0, entries, names, piece names, code;
  absolute addresses into the buffer; the name tables are rewritten in place from file offsets to addresses). The checksum
  is computed by the module (section 5). A missing/empty file or failed read writes `UnitDef.data` 0 and returns 0.
  `UnitDef.data` is at offset 398 (`layout.json`).
- `SetCob(script, type)` and `CreatePlayerObjectState(model, type, owner)` read `type.data`; `SetCob` stores the checksum
  kept in the header. `services.GetCobChecksum` is no longer imported; `files.*` and `services.LoadAlloc` are.
- `RANDOM` calls `services.RandomInt(range)` every time (the replayer advances `rng.seed`); the module no longer touches the seed.
- Pose: ancestors are found from the `child`/`sibling` links, not `parent` (the pose recordings hold no read of `parent`;
  `mission-build-unit` call 21 differed until this). The piece-position slots still use `parent`.
- Other spec 4.0 behaviour changes (parent rule of the state build, START_WAIT's channel number, INIT_STATE's zeroed extent,
  rounding) were already as the old code had them.
- build.sh: exit 0, last line `metered /tmp/tmp.hABoHD/raw.wasm: 29792 -> 30586 bytes` (module 30586 bytes).
- Verdicts: req1 `differs` (mission-build-unit call 21, `RecordSimEvent 29` y coordinate; 8 recordings equal);
  req2 `equal` on all nine recordings (console-iwin included).
- Unclear: the kit gap the spec names (no read of `parent` in pose calls) is what caused req1; the spec's ancestor definition
  by child/sibling links resolves it. No open question.

## units (not gated, not submittable this session)
Only `units/src/lib.rs` changed: the two calls `scripts.SetCob` and `scripts.CreatePlayerObjectState` now pass the unit
type's `UnitDef` address (`d`) instead of the script data address (`d.data`); the import declarations' parameter names
changed, their signatures `[block, block]` and `[linear, block, block]` are the same wasm types. Nothing else of units
changed. `units/build.sh`: exit 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 31587 -> 31478 bytes`.
The units module was not submitted or gated.

## scripts 4.0 review round
- 1 (risk, `par` O(n²·depth)): not changed. The rule is as the spec defines it; the change would alter the fuel use of a module already `equal`, and the budget is provisional (spec section 8). A one-pass `parent[]` per call is the fix if the fuel budget proves too tight.
- 2 (nit): the dead `buf == 0` test is dropped (`LoadAlloc` never returns 0).
- 3 (nit): `LoadScript` now reads `type.data` first, as the spec's sequence. The value is unused; the compiler may drop the read, and only the write and the result are judged.
- 4, 5 (nits): the pose comment is back on `pose_model`; `UD_DATA` is in its own UnitDef constants group.
- Units: the review found no defect; unchanged this round (not gated).
- Verdict req3: `equal` on all nine recordings (console-iwin included).
- build.sh: scripts exit 0, last line `metered /tmp/tmp.DeLkmL/raw.wasm: 29779 -> 30573 bytes`; units exit 0, last line `metered target/wasm32-unknown-unknown/release/units.wasm: 31587 -> 31478 bytes`.
