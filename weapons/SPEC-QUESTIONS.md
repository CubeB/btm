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

## Q-I: the first call of a `files` import shows up as an import of the module (`services.SimAlloc 280`)
Kit interfaces-v206 / reference-traces-v106 (the verdict's kit; `/data` is v205). Spec section 4 has the load read files with
`files.LengthByName`, `files.ReadAt` and `files.FindFirst`, and `docs/replay-format.md` ("The imports of a load") says
these are answered by the replayer and are no line of the recording. The load recording `console-features` records, for
`LoadWeaponTypes`, `mission.GetMissionParams` as its first import (line 1289) and no `services.SimAlloc 280`.

Every build of the module that reaches a first `files` call stops there with
`weapons/console-features: call 1, field "import 0 services.SimAlloc", value "services.SimAlloc 280", phase LoadWeaponTypes`
(the other 9 recordings are `equal`). Probes (req5 to req11 of this session; each is a module that returns early, so only the
named call is made):

| What the module did in `LoadWeaponTypes` | First difference |
| --- | --- |
| nothing but `LoadAlloc` (32768, 32768, 17340, 768, 512, 124 bytes), then returned | `import 0 mission.GetMissionParams`, `no call (missing)` (the expected one) |
| as above, then `files.LengthByName("gamedata\allsound.TDF")` | `import 0 services.SimAlloc`, `services.SimAlloc 280` |
| as above, then `files.ReadAt("gamedata\allsound.TDF", buf, 0, 4096)` | the same, 280 |
| as above, then `files.LengthByName("zz\nofile.TXT")` (no such file) | the same, 280 |
| `files.FindFirst("Weapons\*.tdf", fd, -1, 1)` first of all | `services.SimAlloc 525` |
| the full load with the find record in the stack, or with `FindFirst` never called (req2, req4) | 280 again |

The module itself makes no `SimAlloc` call but the damage tables' (17 and the buffer sizes), none of 280 or 525; the sizes
differ by the first file call, so I read them as allocations of the host's own file layer, which the replayer's recorder
attributes to the module. Nothing in the module's own interface changes it (a missing file does it as well), so I cannot
avoid it, and I cannot see the verdict of anything after the first file call (the damage tables, the explosion pictures'
pointers, the sound numbers). The two other load slots are not judged separately: the verdict names the first difference only.
Question: should the replayer treat those allocations as quiet while a `files` import runs, or is there a call order or
form (a listing before any read, a path form) that the host expects? Blocking `LoadWeaponTypes` verification only; `InitExplosions`
and `AllocWeaponArray` are checked by the local harness (391606 draws, `SimAllocTagged` tags and sizes).
