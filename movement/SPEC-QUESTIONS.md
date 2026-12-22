# Spec questions: movement

None of these blocks the module. Question 1 is now answered by the spec (section 7, "A freed target's bytes"), pending ozgb/byte-tactics-moddable#1380.

1. **A freed target's bytes (spec 4, DESTROY_TARGET; 3, "Between ticks").** The spec says only
   `UnitRefUnlink`, then `SimFree`. With exactly that (req1, req2) the gate said `differs` in
   `orders-air` (tick 4095, call 35, `PathOrder#5.approachRadius`) and `orders-air-repair` (tick 670, call 10,
   `PathOrder#3.approachRadius`): the freed block still held the old record, and the replayer expects the bytes
   of the freed address to read 0 at the end of the call. Zeroing the target's record before `SimFree` made
   all 12 recordings `equal` (req3). Should the spec say that DESTROY_TARGET leaves the freed record zeroed, or is
   this an artefact of the replayer that the spec should name?
2. **`SimAlloc` zeroing (spec 3, "Owned").** The spec says `SimAlloc` returns a zeroed record. The module relies on that and does not zero records itself. No verdict separates
   the two, since req1 (no zeroing) and req2 differed only in the failure of question 1.
3. **Recordings that never reach a path** (patrol and packed goals, `ApplyPathEvent`, `HasNetState`, SET_SPEED,
   SET_HEADING, an air maneuver target, the follow offset, a refused `Apply`): the module follows the spec text
   and nothing judges it. Scenarios and the view are `not_judged` for this blocked entry.
