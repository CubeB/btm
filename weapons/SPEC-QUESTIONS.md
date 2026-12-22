# Spec questions: weapons

## Q-C: closed
The manifest now types the `SendWeaponFire` points `linear`; the module passes stack `Vec3`s (see the notes).

## Q-D: a moved interceptor whose target died during compaction
Spec "Compacting" re-points a moved entry's target by the target's old compactIndex among entries below the new count.
If the target was dead, nothing matches and the pointer keeps naming the old slot. Should it be cleared to 0? No
recording shows it; the module leaves it. Not blocking.

## Q-H: "the truncated distance cut to 16 bits" for a pitch heading
Spec §"Turning toward a point" and the handlers: the pitch is `heading` of minus *dy*'s whole part and of the truncated
`distance(dx, dz)` cut to 16 bits. The module passes the *whole part* (`>> 16`) of the truncated distance, which is
what the recordings and the in-game runs agree with; read literally the text has no `>> 16`. Not changed.

## Q-I: closed
The `services.SimAlloc 280` after the first `files` call was a defect of the host's replayer (file-layer allocations were attributed to the module); fixed in the gate. The module is unchanged for it.

## Q-J: closed (defect of the host's replayer, fixed in the gate; module unchanged)
Original report: `console-features`, `InitExplosions`: `cache debris`, `no change` (expected `d cache 100000 0`, `d block 0 100000 null`)
Verdict req14 (and req15 with `handle` also set): everything before it is equal (the 198 weapon records, the damage tables, and
`InitExplosions`'s draws and writes up to its `SimAllocTagged "CMemoryCache CCH" 100000`); then call 2 differs at `cache debris`, our
side `no change`. The module does what spec section 4 says: `SimAllocTagged` 100000, `cap` 100000, `base` and `cur` the arena's block
offset, chunk header `owner` 0 and `size` 100000 (layout `DebrisCacheChunk`: size at 4).
My reading: the recording's own header (`cache debris 100000 0`, `block 0 100000 null`, before the first call) shows the state
*after* the load, and "The start state of the debris cache" says the replayer builds that arena before the calls. If so, the arena is
already installed when `InitExplosions` starts, our identical re-installation is `no change`, and the reference's `d` lines (recorded
from a not-installed start) can never be matched. Question: for a load recording, is the cache meant to be installed before
`InitExplosions` (then the expected `d` lines cannot arise for any module), or does the replayer read the arena by another field
(`handle`, `spare`) the spec does not describe? Blocks `InitExplosions` verification only.
