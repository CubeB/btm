# Spec questions

No question is open (F-Q1 and F-Q2 below are answered). For the record:
- D20's order of writes among imports is not visible in the recordings (the spec says so); the module follows the spec text.
- Fuel (253430) is judged by the game, not the gate; no local runner exists. By rule 1 the module burns 1 per call and
  per loop iteration; see IMPLEMENTATION-NOTES.md.

## F-Q1. `Feature#0.anims` of `features/mission-build-unit` is judged `Gaf#?` (load slot `LoadFeatureType`, call 3)

**Evidence.** The verdicts of req1, req3 and req4 (kit `interfaces-v213`, `reference-traces-v109`) give, for `features/mission-build-unit` only (the five other
recordings are `equal`; calls 0 to 2, `LoadFeatureFileList`, `NopAfterFeatureEnum` and `InitFeatureAnimPool`, are not reported):
`{"call": 3, "field": "Feature#0.anims", "phase": "LoadFeatureType", "status": "differs", "tick": 0, "value": "Gaf#?"}`.
- req2 was a probe: it wrote the hex of the address `LoadAlloc` returned for the GAF copy and the size `files.LengthByName` gave into `Feature#0.description`; the verdict's
  `value` was `"101b85b00000322c"`: the copy is at 0x101b85b0 (inside the load region) and the size is 12844, the size of the `f` line. So the file is read in full and
  the field holds the address of a `LoadAlloc` allocation, as the spec says (section 4, "A loaded GAF"; E12).
- req3 made the copy in a second `LoadAlloc` buffer (not the buffer `files.ReadAt` filled) and req4 stored the address 8 bytes inside the allocation: the same verdict.
- `docs/replay-format.md`, "A pointer into a table a module built", binds a recorded name to a module's address for a frame table or a damage table, and says that an
  unbound pointer into an allocated part of the load region reads `?load`, which equals any name that is not `null`. `Feature.anims` has the target `Gaf`
  (`data/replay_schema.json`: `{"name": "anims", "kind": "ptr", "target": "Gaf"}`, and the kind `Gaf` is `type char`, no fields, as `alloc` is). The reading `Gaf#?`
  looks like the `alloc#?` that `units` met for `MovementClass.name` (its SPEC-QUESTIONS Q3, answered there by a rebuilt judge).

**Question.** Does the judge at `interfaces-v213` bind a `LoadAlloc` address to the recorded name of a `ptr` field whose target is `Gaf` (`Feature.anims`)? The spec
(section 4, 2 and 7) says it does. If it does not, the module cannot make the field read equal, and no field after it in the call is visible in a verdict (nor the calls 4
to 480 of the recording: `LoadFeatureType`, `PlaceMissionFeatures`, `StampFeatureMetal`, `FindOrLoadFeatureType`, `ResolveFeatureLinks`). The module is written from the
spec for all of them and tested only against a made-up game directory (`features/tools/loadtest.js`).

## F-Q2 (answered, see the end of this entry). A `Feature.object` that holds a module's `LoadAlloc` address crashes the replayer (`features/mission-build-unit`, call 153)

F-Q1 is answered and `Feature.anims` now reads equal: calls 0 to 152 (the file list, the pool, the 17 `LoadFeatureType` calls, the placing, the stamp and the
first `FindOrLoadFeatureType` calls up to the first model type) are `equal`. (Earlier this session req1 was `out_of_fuel`: the index of the 539 feature files, 2.4 MB, burned
more than the provisional 7 797 520; fixed by a word-at-a-time scan.) The first model type is call 153, `armaap_dead`, `Feature#18.object`, expected `Object3do#1`.

**Evidence** (kit interfaces-v215; the module is the same but for the value written to `Feature.object`; the other five recordings `equal` throughout):
- req3 (the module as built, model built in place in a `LoadAlloc` buffer of the file's size, `Feature.object` its address): `failed`, reason `unknown`.
- req7 (`Feature.object` 0): `differs` at call 153, `Feature#18.object`, value `null`. So everything before call 153 is equal.
- req8 (file read, nothing changed, the buffer's address written): `failed`, `unknown`.
- req9 (no file read; the address of a zeroed `LoadAlloc(64)` written): `failed`, `unknown`.
- req10 (0x10100004, an address of the region that no `LoadAlloc` returned, written): `differs`, value `Object3do#?`.

So the judge answers cleanly for 0 and for an address that is in no allocation, and the run ends with no verdict (no stop message, not `module-trap`) for any address inside
a `LoadAlloc` allocation of the module, whatever the bytes there are. `docs/replay-format.md`, "A pointer into a table a module built", lists `Feature.anims`, the weapons'
tables and `GafLists.ptr` "and the like", and does not name `Object3do` among the kinds it binds; "A model in the memory of a WASM module" says a model "made by the replayer from the fields of
an `Object3do` object (`Feature.object`, which no holder names)" is the replayer's own copy.

**Question.** Does the replayer bind a module's allocation to the recorded name of an `Object3do` `ptr` that no holder names (`Feature.object`)? The spec (section 4, "A loaded model"; E15) says the
field is the model's first node, an address of a `LoadAlloc` buffer. If the judge cannot take it, which value does it expect there? The module cannot make call 153 and the
model types after it (145 of the 148 `FindOrLoadFeatureType` calls and the later `ResolveFeatureLinks` links) readable otherwise. The model builder itself (section 4) is written from the text and has run only on made-up files.

**F-Q2 answer (kit interfaces-v218, spec merged):** the replayer binds a module's own `Object3do` copy as it binds a `Gaf` copy; `Feature.object` is judged by the name its field bound (spec section 2/4). No code change on our side; resubmitted.
