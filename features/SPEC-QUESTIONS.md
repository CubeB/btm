# Spec questions

Open: F-Q1 (the load recording, below). For the record:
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
