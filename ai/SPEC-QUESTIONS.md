# Spec questions: ai

## Status: all questions answered by verdict `equal` (kit v86). Q-C remains as readings no recording checks.

## Q-A. The gate returns no result for the `ai` module

Submissions req1 to req3, then req5 to req8 (the same valid module apart from the import fixes below: `wasm-tools
validate` passes, the exports are exactly the entry's `exports` + `data` + `__fuel_set`/`__fuel_get`, the imports are
exactly the manifest's list, data/bss/stack (top 314464) lie inside the window 294912..327680, the element segment
is at table base 144, `tools/wasm_fuel.py --check` passes) were answered within a second by

    {"error": "the gate wrote no usable result (exit 2): [Errno 2] No such file or directory: '.../gate/reqN/out/result.json'", "gate": "oraclegate"}

Only req4 got a real answer: `refused`, "the manifest lists services.RecordSimEvent, which the module does not
import" (the gate's manifest is newer than the kit's `wasm/modules.json`, which still lacks that import; req1 to
req3 were answered with the exit 2 message before that manifest was in place). After I added the import (req5
onwards) the answer is the exit 2 message again.

`docs/module-abi.md` section 15 says `oraclegate` stops with an error and writes no result when `check-module` could
not run (exit 2). The spec (sections 2 and 8) says the kit's entry for `ai` sets neither `fuel_budget` nor
`size_budget`; ABI 4.2 makes both required unless the entry is `blocked`, and 11.2 has the host call
`__fuel_set(fuel_budget)`. I think the budgets are why the run stops after the import check, but I cannot see the
gate's log.

Update: req11 was answered (verdict `refused`, 2 seconds): "ai before the match: the manifest and the glue tables disagree on whether the module builds". The engine's glue tables and the manifest entry for `ai` disagree about whether it is built, so the host refuses any `ai` module at load; nothing in the module can change that. The earlier exit 2 answers were probably the same fault.

Question: are `fuel_budget` and `size_budget` set for `ai` in the gate's manifest? Until a run gets past that stage I
have no verdict on the scenarios; I know only that the recordings replay clean in my own replayer
(`ai/tools/replay.js`: 814 and 1804 calls, no mismatches, 49592 fuel in the busiest tick). The module is 25826
bytes; I do not know the size it has to stay under.

## Q-B. `services.RecordSimEvent` is not in the entry's imports

Spec section 2 ("Events") says BuildTimer records `SIM_EVENT_BUILD_QUEUE_SOUND` through `services.RecordSimEvent`
and in the same sentence that the kit's entry does not list it; section 8 repeats the gap and says the spec "works
around" it, but no workaround is given. ABI 9.1 requires the imports to be exactly the entry's list. The gate's own
manifest does list it (req4's refusal), so the module imports it now and records kind 23, flags 0, the arguments
(`playerIndex`, 1), right after the QUEUE_BUILD publish. The kit's `wasm/modules.json` and section 2's import table
should list it too. The spec also never says the call comes after the publish; I took the order the sentence gives.

## Q-C. Smaller ambiguities I resolved by reading the text (no recording covers them)

- `BlockVector`'s field offsets inside a 16-byte vector: I took the pad as the first four bytes (begin at +4, end at
  +8, capacity at +12), so `Group.units` at 16 ends at 32 (the record's size). The spec says "a pad byte and three block offsets".
- ScoutTimer pass 1, the length limit and the base y apply to `capture` units only (the sentence reads "for a
  `capture` unit, base's y becomes ..., and the position is rejected when ...").
- AssaultTimer, small squad branch: when none of timers 5, 1 and 4 has a position, the timer ends without attacking.
- `weight`/`limit` profile lines, `LoadProfiles` and `ResetAIPlayers` are engine slots, so the module has no profile parser.
- The squad scout's "0 or `(base - 1) << 16` by `RandomInt(2)`": a non-zero draw picks the far edge.
