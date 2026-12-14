# units spec questions

None blocking.

Q1 (non-blocking). Section 4, "Apply": "any kind whose unit is not alive where the table below reads its `state` or its script" names only FINISH_CONSTRUCTION. Which other kinds read `state` or `script`, and what is refused for them? The module refuses only FINISH_CONSTRUCTION with `state` 0.

Q2 (non-blocking). Section 4 gives no result for a `SimAlloc` that returns 0, nor for `Apply`/`GetFactoriesInRadius` arguments outside the module's memory. The module answers 0 / does nothing (ABI 9.3 no-trap rule).

## Load slots

Q3 (blocking). `MovementClass#N.name` in `LoadUnitTypes` is judged `differs` with the value `alloc#?`. Section 4, "LoadUnitTypes" (step 1 and "What
the recording judges of the call") says the field is "the address of the copy in the load region, which the replayer names `alloc#N`; only that the
field is written is judged", and section 4 says to make the copy with `services.LoadAlloc`. The module does that: for each class section it calls
`services.LoadAlloc(n)`, copies the NUL-ended text into it and stores the returned address in `name` (req1 with `LoadAlloc(len + 1)`, req2 with
`LoadAlloc(104)`: the same verdict). Evidence:

- verdict req1 and req2, `units/orders-guard-reclaim`: `{"call": 1, "field": "MovementClass#0.name", "phase": "LoadUnitTypes", "status": "differs", "tick": 0, "value": "alloc#?"}`;
  the other eight recordings of `units` are `equal`;
- `data/replay_schema.json` annotates `MovementClass.name` as `{"name": "name", "kind": "ptr", "target": "alloc"}`, and `docs/replay-format.md` ("Services",
  `allocated`) names a `ptr` of target `alloc` by the block an earlier `SimAlloc` returned, `alloc#?` when none did; the recording's `alloc#238` to `alloc#252`
  are numbered by first appearance after the 237 `SimAllocTagged` results of the call (`DOWNLOADMENU` is `alloc#253`), so they are no import's result;
- `docs/replay-format.md`, "A pointer into a table a module built", binds a recorded name to a module's address only for a field of a load kind, and reads a
  pointer into an allocated part of the load region as `?load`; the field here is not one of those.

What the module may do is not stated: a `SimAlloc` for the copy would add an import the recording does not hold, and a null `name` would differ from
`alloc#238`. Is the replayer to bind a `LoadAlloc` address to the recorded name of a `ptr`/`alloc` field of a load slot (as it does for a load-kind field),
or is this field to be judged in another way? Until then no field that the replayer compares after `MovementClass#0.name` is visible in a verdict (the
call's first difference is the only one reported), so `LoadUnitTypes`' other writes, `LoadDownloadMenus` and `AllocateUnitMemory` are unjudged.

Q4 (non-blocking). Section 4, "LoadDownloadMenus", steps 2 to 4 read "for each type *t* from 0 up". The module does the three in one pass over the entries of
each list as it reads them (the same result: a page count is a maximum, the flag is a set, and the ids of one type come in the order of the lists and of the
entries). A `UNITMENU` that names the type `None` (index 0) and an `entries[0].name` equal to `None` are taken as naming no type; the game's data has neither.

Q5 (non-blocking, K15). Section 5, "The load's readings", says *dbl* is the C runtime's `atof` of `runtime/vectors/README.md` ("Text to a number", the 80-bit
scanner, its truncated multiplication and rule R), "whatever the digits' correct rounding". The module reads the plain decimal (a mantissa of up to 17 digits
scaled by an exact power of ten, one rounding): it differs from the kit's scanner only where the 80-bit result is a tie of the double rounding, and no value
of the recording (a float of a double, or a double times 65536 cut to an integer) is within a unit of such a boundary. The kit's own reader, the one the weapons module has
(`weapons/src/atof`, with its power table), makes this module 44,270 bytes (+3.7 KB) against the entry's 41,000 `size_budget`; the module without it is 40,527. Which is
to give: the exact reader (and a larger budget), or the plain one?
