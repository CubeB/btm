# engine-core

This is the contract of the engine core: what a core takes in, what it is judged on, and what it is free to do
in between. It is meant to stay as it is once the port is done. What a core must also do while it runs the kit's
modules beside its own (the module ABI, the services, the scheduler's order, the state block's layout and the
replay of a recording) is in `specs/engine-core-transition.md`. That document is scaffolding, and nothing in it
is part of this contract.

## 1. Role

The engine core plays a match. It is a deterministic function: given the match setup and seeds, the game data
and the commands of each tick, it plays the ticks one after another, and after each tick it gives two things,
the judged state of the tick and the tick's sim events. Two cores conform when, for the same inputs, they give
the same judged state and the same sim events, up to the order the contract leaves free, at every tick.

Under the current architecture the engine core is native, and the subsystem modules and presentation are
WebAssembly that the core loads and calls (ozgb/byte-tactics-moddable#1047). Modules are the architecture, and
the surface a mod extends, so a conforming core runs the logic in them. What the contract leaves to the core is
how it gets there: it may run the logic in any order inside a tick, keep its state in any form and meet its
modules through any ABI (section 4.9), as long as both outputs come out the same.

## 2. Interface

### Inputs

| Input | Where the kit states it |
| --- | --- |
| The match setup and the seeds | a scenario file, `kit:docs/scenario-format.md`, sections 1 to 3; the seeds are `game_seed` and `crt_seed` (section 3.1); `view_seed` seeds presentation only and is not an input of the logic |
| The game data | the files service, `kit:interfaces/files.h`, version 3.0, whose behaviour `kit:docs/files-gate.md` judges; the data is the install of `kit:docs/reference-traces.md` |
| The commands of each tick | the scripted `spawn`, `order` and `console` lines of a scenario (`kit:docs/scenario-format.md`, section 4), as events of the interfaces (`kit:docs/commands.md`) |

A core reads nothing else. It reads no clock (the time of the logic is the tick counter), no host random
source, and no input but the commands. `input` lines (the presentation's mouse and keys) are not an input of
the core.

### Outputs

| Output | What it is | Where the kit states it |
| --- | --- | --- |
| The state of each tick | the `tick` row of `trace.txt`: one 64-bit hash of the judged state at the end of the tick (section 3) | `kit:docs/trace-format.md`, sections 2, 3, 6 and 9 (the `state` column of a stored trace) |
| The sim events of each tick | the records the logic recorded in the tick, judged by the `tick` line of the event digest; the records the match load makes carry tick 0 and are judged as the line of tick 0 | `kit:docs/sim-events.md`, `kit:docs/events-log.md` ("The line of a tick") |

A core writes the other rows of `trace.txt` (the phase rows and `world`) and the lines of the runs of
`events.txt` if it keeps 3.1c's phases. In a played run they are diagnostics: the scenario mode judges only the
`tick` rows and the `tick` lines. The core gate's `hash` group is the exception: it recomputes every row of a dump,
the phase rows and `world` included, and judges each of them (section 5, "The hash").

The `view` row of `trace.txt`, right after the `tick` row, is the hash of the player view of
`kit:interfaces/view.h`, version 3.2, filled at the end of the tick (`kit:docs/trace-format.md`, section 6; `kit:docs/view.md`,
"The recorded view"). It is what a presentation is given, not part of the `tick` row, and neither this contract
nor the core gate judges it; a core that fills the view is judged on it as `kit:docs/view.md` says.

### The interfaces it names

The files `kit:interfaces/*.h` are the kit's interface export: C declarations used as a language-neutral contract
for layouts, kinds and signatures, which a core reads and does not compile.

The random streams and the generator of section 4.4 are reached through `kit:interfaces/rand_stream.h`, version
1.0, and `kit:interfaces/services.h`, version 4.8 (`GameRand`, `RandomInt`). The sim event kinds and their
arguments are `kit:interfaces/sim_events.h`, version 1.0. Module-private state enters the judged state through
`kit:interfaces/state_writer.h`, version 1.0, as `kit:docs/trace-format.md` says for each section that a module writes;
how a core gives a module its `StateWriter` is scaffolding (`specs/engine-core-transition.md`, section 3).

The payloads of the events a console line publishes (section 4.3) are laid out by `kit:interfaces/players.h`,
version 5.5, `kit:interfaces/wind_meteors.h`, version 3.1, `kit:interfaces/map.h`, version 9.2, `kit:interfaces/units.h`,
version 7.2, and `kit:interfaces/features.h`, version 5.2.

### Events

None. The core records no sim event kind of its own. It owns the queue the logic records into and hands each tick's
records over (section 4.5); the kinds, their arguments and the order that counts are those of
`kit:docs/sim-events.md`.

### How it is judged

- **Now, the core gate:** `kit:docs/core-gate.md`. A core is one program, run once for each vector of a group, as
  that page states ("Running a core"), and the gate compares what it writes with the vectors of
  `kit:reference/core/` and `kit:reference/files/`. The groups and what each covers:

  | Group | This spec |
  | --- | --- |
  | `hash` | section 3 and section 5, "The hash" |
  | `rand` | section 4.4 and section 5, "The random streams" |
  | `events` | section 4.5 and section 5, "The sim event queue" |
  | `commands` | section 4.3: the delivery only, its order and the tick each command precedes |
  | `console` | section 4.3, "Console lines" |
  | `runtime` | section 4.7 |
  | `loader`, `fuel` | section 4.8 for how the run ends, and `specs/engine-core-transition.md`, section 2, for the checks |
  | `host` | `specs/engine-core-transition.md`, section 4.4 |
  | `files` | the files service, `kit:docs/files-gate.md` |

  The gate's verdict covers every group, `loader`, `fuel` and `host` included: a core fails the gate when any
  group differs or fails (`kit:docs/core-gate.md`, "The verdict"). That what those three check is scaffolding of the
  port (section 4.9) does not take them out of the gate.

  The form of a core the gate runs (a static x86_64 Linux executable), the sandbox it runs in, the 120 s limit
  of each run and the result are `kit:docs/core-gate.md`, "Running a core the gate doesn't trust" and "The verdict".
- **Later, the scenario mode:** `CORE play SCENARIO --out DIR` (`kit:docs/core-gate.md`, "The scenario mode") plays
  a scenario that `kit:docs/commands.md`, section 7, marks `judged`, and is judged on the `tick` rows of the trace
  against the `state` column of `kit:reference/traces/` and on the `tick` lines of the event digest against
  `kit:reference/events/`. It is the verdict on the whole contract, and it is `not_judged` until a core has the
  modules to play a scenario.

## 3. State

**The judged state** of a tick is what the `tick` row hashes (`kit:docs/trace-format.md`, section 6): the tick
counter, the state of the generator of `RandomInt` and the word of the main stream (section 4.4), then the
sections of the phase rows and of the world row, read once at the end of the tick, and sections 29 to 31 at
tick 1 only. The trace format, its schema (`kit:data/trace_schema.json`) and the rules of its section 11 decide
every hashed byte:

- **Zero fill.** Every byte of the state is zero until the logic writes it, padding and unused tails included.
  A field never written hashes as zero.
- **Pointers are IDs.** A pointer is hashed as a tag and an index (section 5 of the trace format), never as an
  address. So which element of a table an object takes (the unit slot, the projectile slot, the piece, the
  spatial grid record, the pathfinder node, the moving class) is judged; where in memory it lives is not. An
  order, an order effect and a link are numbered by the order of a walk of the units' chains, so their
  addresses are not judged either. A pointer to anything that is no element of its target table hashes as
  `heap`, whatever it points at, but for the exceptions of section 5 of the trace format.
- **Skips and clamps** are part of the format: a field the format leaves out is free, and a state past a limit
  of the format hashes as the format says.

The core's own structures are free. The state may be kept in any layout and any number of blocks, as long as
the hash is computed as if over the layout of `kit:data/trace_schema.json` and the appendix of the trace format:
"an engine that lays its memory out differently implements the same test on its own positions"
(`kit:docs/trace-format.md`, section 1).

**What is not judged state:** the load stream's word (in no row; its draws are judged through what they
change), the sim event queue and its radar arena (in no row; their records are the second output), the
presentation's state and its random generator, and every dumped-only section and record of the trace format.
The view bits that sit in hashed fields are masked out of the hash: the selection bit of a unit's `flags` and its
visit mark (bits 6 and 7), and the debug bits of `endGameFlags` (`kit:docs/trace-format.md`, sections 7.1 and
8.1).

**Between ticks** a core carries the judged state, the load stream's word, the sim event queue's counters and
any state a module keeps of its own, and nothing else (section 4.6). The radar arena is empty between ticks
(section 4.5).

## 4. Behaviour

Within a tick only the two outputs are observable. The order in which the logic makes its writes is free except
where it changes a hashed byte, a draw of a random stream, or the order of two sim events whose order counts.

### 4.1 The start of a run

A test-mode run (`kit:docs/scenario-format.md`, section 2) seeds, with the values of the scenario:

| When | What is seeded | With |
| --- | --- | --- |
| when the run starts | the main stream | `crt_seed` |
| when the match loads | the generator of `RandomInt` | `game_seed` |
| when the match loads | the load stream | `crt_seed` |

The main stream is not seeded again when the match loads: only the generator of `RandomInt` and the load stream
are (`kit:docs/scenario-format.md`, section 2, "Seeds"). Seeding is section 5, "The random streams". The draws the
match load makes from these, and every other effect of the load, are the match's behaviour (the modules' specs),
not the core's. The tick counter is 0 while the match loads, so the sim events the load records carry tick 0 and
are judged as the line of tick 0 (section 2, "Outputs"). Every allocation of state is zero filled (section 3).

### 4.2 The tick

A tick is these, in this order:

1. The tick counter is incremented by 1. Tick *n* of the trace is the tick whose counter is *n*.
2. The scenario's settings that take effect before a step are applied: the `player<N>.metal_storage`,
   `energy_storage` and `share_*` keys before the step of tick 1 (`kit:docs/scenario-format.md`, section 3.2), and,
   when the scenario's `game_type` is 3, every player's load progress set to 100 before every step (section 3.3),
   and, with `debug_keys` 1, bit 1 (0x2) of `uiOptionFlags` set before the step of tick 1 (section 3.1).
3. The commands of the tick are delivered (section 4.3), each to the end of its effects, before any logic of the
   tick runs. Their effects carry the new counter: a sim event a command's effect records has tick *n*.
4. The logic of the tick runs. Which logic runs is the modules' (their specs, and 3.1c's order in
   `kit:docs/schedule.md`); the core is judged only on what results.
5. The judged state is projected: the `tick` row is the hash of section 3 over the state as it is now.
6. The sim events of the tick are handed over: every record whose tick is *n* is in the tick's output.

A test-mode run ends after the tick `ticks`, or at the end of the tick in which the match is declared over,
whichever is first (`kit:docs/scenario-format.md`, section 2); that tick is played and hashed in full.

### 4.3 The commands of a tick

`kit:docs/commands.md`, sections 1 and 2, is the rule; in short:

- A scripted command is delivered between two ticks: after the counter of the tick it precedes is incremented,
  before the logic of that tick runs. The tick a scenario line names is the tick the command precedes.
- Within one tick: every `spawn` line, then every `order` line, then every `console` line, each kind in the
  order of its scenario line numbers (the order of the file).
- A command reads the state as every earlier command of the tick left it, and its events reach the modules that
  handle their kinds at once, in the order published; nothing a command publishes waits for a phase.
- Only the events a command publishes itself are its own (the `count` of `commands.txt`); an event that a
  handler publishes while it handles one is not.
- The interface's records (`kit:docs/commands.md`, section 8) are the presentation's commands, not an input of the
  core: a core without the presentation has none, the core gate's scripts hold scripted lines alone, and every
  scenario with `input` lines is left out of the judged ones (`kit:docs/commands.md`, section 7), so no verdict judges
  them. Where they are delivered, `kit:docs/commands.md` states how: those published after tick *n* is played come
  first at the start of tick *n* + 1, before its `spawn` lines, in the order published, while the tick counter
  still reads *n*, so an order one of them creates has `created` *n* (section 1); and a run that the interface
  ends after tick *n* delivers its last records at the start of tick *n* + 1 and ends without playing that tick
  (sections 1 and 2.2, which also give what such a run writes and its exit status).

What events a `spawn` or `order` line becomes needs the modules (the map and the orders, `kit:docs/commands.md`,
sections 5 and 6). The core gate's `commands` group judges the delivery only.

**Console lines.** A console line is read as `kit:docs/commands.md`, section 3, states: its words, its number
arguments, which command it is, the classes it is run with, the cheat code, the local player and a player that
exists. Its events are the ones section 4.2 of that page gives for its command, in publication order. Each event
is its payload as the interface header of its kind lays it out (`kit:interfaces/players.h` and the others of
"The interfaces it names"), from the `kind` field on.

- A number argument is what the runtime's `atoi` (section 4.7) gives for the word, so it wraps modulo 2^32
  rather than stopping at the limits of an `int`: `give 4294967297 5 metal` gives to player 1.
- A line with no word (empty, all blanks, or a `#` before its first word) publishes nothing, and does not change
  the cheat code.
- The commands `give`, `meteor`, `atm`, `nometal`, `noenergy`, `sealevel`, `iwin`, `ilose`, `ai`, `kill`,
  `burnall` and `now` need nothing but the match setup: the game type, `localPlayer`, `playerIndex`, bit 0x2 of
  `uiOptionFlags`, and for each of the ten slots whether its record is active, its type, the side of its player
  info and its index. The core gate's `console` group states that setup and nothing else, runs lines of those
  commands one after another, and delivers their events to no module, so no state but bit 0x2 of
  `uiOptionFlags` changes between two lines (`kit:docs/core-gate.md`, "console").
- **The classes.** A line is run with the class `always`, with `skirmish` as well when the match's game type is 2, and
  with all three classes (`always`, `skirmish` and `cheat`) when bit 0x2 of `uiOptionFlags` is set at the moment the
  line is delivered (`kit:docs/commands.md`, section 3). The game type is the `type` of the mission record that every match
  holds from its load on (the `Mission` record that `Game.net` names in `kit:layout.json`, the value `mission.GetGameType`
  answers; in the `console` group, the game type its `match` call sets). In a scenario, a campaign mission (1) and a multiplayer match (3) therefore run the
  commands of the class `skirmish` (`meteor`, `atm`, `view`, `doubleshot`, `halfshot`, `radar`, `los`, `mapping` and
  `nowisee`, `kit:docs/commands.md`, section 4.1) only after the cheat code, exactly as they run no command of the class
  `cheat` without it: in a campaign mission `+los` or `+mapping` typed with no code first does nothing, publishes no
  event and leaves every hashed byte as a run without the line has it (example 10).
- `control` (class `cheat`) and `view` (class `skirmish`), `kit:docs/commands.md`, section 4.2, also need nothing but
  that setup, class included, but no vector of the `console` group runs them. The commands of the group `inert`
  publish nothing in any scenario (`kit:docs/commands.md`, section 4.3). The other commands need the cursor, the
  units, or the unit and feature types, and only the scenario mode judges them.

### 4.4 The random streams

The logic draws from three generators, and from nothing else:

| Generator | Reached by | In the judged state |
| --- | --- | --- |
| the main stream | `GameRand(RAND_STREAM_MAIN)` | yes, as `rng.crtHoldrand` (the second random word of a row) |
| the load stream | `GameRand(RAND_STREAM_LOAD)` | no |
| the generator of `RandomInt` | `RandomInt(range)` | yes, as the first random word of a row |

Each is one 32-bit word, and section 5 gives each step. When the core loads the engine module (`specs/engine.md`), the
module holds the three words in the block and takes each step; the core seeds them and reads the main word and the
generator's word for the hash. The main word and the generator's word are hashed at
the end of every tick, and every value drawn lands in state or in a sim event, so the number of draws a tick
makes from each generator, and their order within one generator, are fixed in effect. The order of draws from
two different generators against each other is free.

### 4.5 The sim events of a tick

The logic records sim events into a queue that the core owns (when the core loads the engine module, the queue lives in
the block and the module appends to it, `specs/engine.md`, section 3; the core reads the records and empties it), laid out and behaving as `kit:docs/sim-events.md`,
"The record" and "The queue", say. A record carries the tick counter at the moment it is recorded. The records
of a tick are the ones that carry its counter, whichever part of the tick recorded them: the commands, the logic,
or the end of the tick.

What is judged of them is the `tick` line of `kit:docs/events-log.md`: every field of every record but the phase,
as a multiset, and the order of the records only between kinds whose `Order:` lines in `kit:docs/sim-events.md` name
each other. A core may record the events of unrelated kinds in any order.

The queue's bookkeeping is in section 5, "The sim event queue". A core that drains the queue does so at points
of its own choosing, as long as no record is lost and none is drained twice.

**The radar arena.** The two radar kinds carry the offset of a snapshot that the logic writes into a second
block beside the queue, the radar arena of 2 MiB (`kit:docs/sim-events.md`, "Radar events"). The snapshot's bytes
are part of the record as the event log writes it, so they are judged with it. Every drain empties the arena
once it has handed over the records, whether or not the queue held a radar event, and so does the start of a
match: a snapshot lives from its recording to the next drain, and the arena is empty between ticks
(`kit:docs/sim-events.md`, "Radar events").

### 4.6 Capture

All the state that affects a later tick can be captured between two ticks: the judged state, the load stream's
word, the sim event queue's counters and any state a module keeps of its own (section 3, "Between ticks"). A run that captures its state after a tick,
replaces it with anything, restores the capture and plays on gives the same later ticks as a run that did not.
`kit:docs/scenario-format.md` states this as the `roundtrip` key, which copies the state block, fills it and copies
it back after the step of a tick. How a core captures (a copy of one block, a serialisation) is its own; what
is judged is that the later ticks are equal.

Saving and loading a game are not part of the contract (section 4.9).

### 4.7 The runtime

The logic calls a C runtime, among it the fixed-point sine and cosine, the products, quotients and roots, the
rotations and angles, `acos` and `hypot`, the conversions between text and numbers (`atoi`, `atof`, `%f`,
`sprintf`, `sscanf`, `_itoa`, `_ftol`), `rand` and the shuffle of a range, and the string, memory and character
functions. The kit's `kit:runtime/vectors/` holds one entry for each function the logic calls:
`kit:runtime/vectors/README.md` states what each entry computes and the format of its records, `kit:runtime/vectors/vectors.json` the order of each
entry's inputs and outputs (the README spells out that of `apply_rotation`), and `layouts.txt` the type of each
field (`kit:docs/core-gate.md`, "runtime"). Each record is the inputs of one call and the results the original program gave for them, and a core
gives exactly those results: every bit of a double or of a float, the bytes it writes, the bytes of a buffer
after the call, the value it returns for an input out of range or NaN, and its treatment of bytes from 0x80 to
0xff. The core gate's `runtime` group runs each entry as one vector and each record as one call, as
`kit:docs/core-gate.md`, "runtime", states.

The entry `rand` is the step of the main stream (section 5). The entries `shuffle` and `load_sequence` are the
shuffle of a range (section 5, "The shuffle of a range"), drawing from a generator stepped as the main stream
is: `shuffle` from a freshly seeded one, and `load_sequence` after the 391606 draws of the match load's explosion
setup (`kit:runtime/vectors/README.md`, `load_sequence`).

The README's "Rules" states what every record follows: the sine table, the scaled sine and cosine, the rotation
matrix and its application, the rotation of a point, the angle of a vector, `hypot`, `acos`, the one scanner,
multiplication and rounding that `float_text` and `double_text` share ("Text to a number"), the conversions of
`sprintf` (`%f` of an infinity or a NaN included) and those of `sscanf`, the digits of `_itoa`, and how every
string and character entry reads a byte from 0x80 to 0xff ("Bytes above 127"). A `sprintf` width or precision
above 4096 and a `shuffle` of more than 2^24 elements are in no record, and a core may refuse them (the README,
"Left out").

### 4.8 Failure

The run ends with an error, the same way on every machine, when:

| Cause | When | How it ends |
| --- | --- | --- |
| a full sim event queue | an event of a test-mode run does not fit (section 5) | a fatal error that says the queue is full; in the core gate, the value `"full"` |
| a full radar arena | a snapshot of a test-mode run does not fit (`kit:docs/sim-events.md`, "Radar events") | a fatal error that says the arena is full; no core gate group calls the arena, and a core may leave it out until los_radar is a module (`kit:docs/core-gate.md`, "Known limits") |
| a trap | a module traps, or an import refuses a call (`kit:docs/module-abi.md`, section 13) | a fatal error naming the module and the tick; in the core gate, an error of the classes of `kit:docs/core-gate.md`, "loader and fuel", and in the `host` group an import's refusal or a full handle table as an `import` or `glue` error with section 13's text (`specs/engine-core-transition.md`, section 4.4) |
| fuel run out | a module burns more than its budget in one tick (`kit:docs/module-abi.md`, section 11) | a fatal error naming the module, the tick and the budget; in the core gate, `out_of_fuel` |
| a start-up refusal | the loader refuses the manifest or a module (`kit:docs/module-abi.md`, section 5.2), a module among them whose float operations break the canonical-NaN rule (`kit:docs/module-abi.md`, section 3.3) | a fatal error before the match; for a module that breaks the canonical-NaN rule it names the module and the first operation that breaks it (section 4.9, "The canonical-NaN refusal"); in the core gate, the refusal's class (`nan_unwrapped` for that module) |

A fatal error of a test-mode run ends it with exit status 2 and the message on the error stream. The core gate is
the exception: there the core writes the line of the call that ended the run, with the value the group states,
answers no further call and exits with status 0 (`kit:docs/core-gate.md`, "An error that ends the run"). The error
happens at the same tick and the same call on every machine, so the trace up to it is the same; a core that
recovers from one of these and plays on does not conform. A run that is playing (not in test mode) counts an
event that does not fit instead of ending (section 5), and drops a snapshot that does not fit with its event.

Which modules an error names, by its class, and the class `table` of a call through an index at or past
`table_size`, are `kit:docs/core-gate.md`, "loader and fuel".

A module makes the NaNs of its float arithmetic canonical in its own code when it is built, and the loader refuses
one that breaks the rule before it is instantiated (section 4.9, "The canonical-NaN refusal").

### 4.9 Not part of the contract

These are free once the port is done. While it lasts they are scaffolding, in
`specs/engine-core-transition.md`. The scenario mode judges none of them, but while the port lasts the core
gate's `loader`, `fuel` and `host` groups judge parts of them, and a core must pass those groups as it must pass the
others (section 2, "How it is judged"). That the subsystems and
presentation are WebAssembly modules the core loads and calls is not among them (section 1): what is free is the
details of how the core and its modules meet.

- **The phases:** the ten rows of a test-mode tick, the order of the logic inside a tick, and the drains of the
  sim event queue between phases;
- **the route table:** which module receives which effect, and which deliveries are synchronous;
- **inboxes and `Apply`:** how an effect reaches a module;
- **the details of the module ABI:** the shared memory, the manifest, the loader's checks and refusals, the data
  words, the imports and fuel, all but the canonical-NaN refusal and its place in the order of a module's refusals
  (below);
- **the layout of the state block:** `kit:layout.json` and where in memory each record is;
- **owner-only state:** what a module keeps that no other module reads, beyond what the trace hashes;
- **the recordings:** `kit:tests/replay/` and replaying them;
- **saving and loading a game:** the save file, and the reseeding of the streams at a load.

**The canonical-NaN refusal** is part of the contract, and stays when the port is done. The loader refuses a module
whose code, as the module's file holds it, breaks the canonical-NaN rule of `kit:docs/module-abi.md`, section 3.3:

- one of the 24 float operations of that section's list is not followed at once by its wrap, in any function the
  module defines, the start function and code that never runs included;
- or the module has a vector float operation. These are `f32x4` and `f64x2` `add`, `sub`, `mul`, `div`, `sqrt`,
  `min`, `max`, `ceil`, `floor`, `trunc` and `nearest`, `f32x4.demote_f64x2_zero`, `f64x2.promote_low_f32x4`, and
  `relaxed_madd`, `relaxed_nmadd`, `relaxed_min` and `relaxed_max` of both shapes. The rule says nothing of any other
  vector instruction, and the loader refuses none (vector `nan_refused_vector`: its `i32x4.add` is allowed, and only
  its `f32x4.add` refuses the module).

The reason is `nan_unwrapped`, naming the module: a start-up refusal (section 4.8). Outside the core gate the error
also names the first operation that breaks the rule: the lowest function index, the module's imported functions
numbered first, and within that function the first such operation in its body. The kit words it as
`function <n>: <instruction> is not wrapped` or `function <n>: <instruction> is a vector float operation`, with the
instruction named as section 3.3 names it (`f32.add`). No vector judges the message: its exact line, and the stream and
exit status of a run that is not in test mode, are free. Outside the core gate, a test-mode run ends as section 4.8
says, with exit status 2 and the message on the error stream; in the core gate the run ends as 4.8 says for the gate,
with the refusal's class as the value of the `load` call.

At `load` the loader refuses a module for the first of these that applies, in this order (`kit:docs/core-gate.md`,
"loader and fuel", "Which error comes first", step 8):

1. it is not in the manifest (`not_in_manifest`);
2. there is no memory (`no_memory`);
3. a module is already loaded under its name (`loaded_twice`);
4. the loader refuses an interface major of its entry (`manifest`, `kit:docs/module-abi.md`, section 10);
5. it does not compile (`compile`);
6. it breaks the canonical-NaN rule (`nan_unwrapped`);
7. it does not instantiate (`instantiate`): an import the host did not define or of another type, a memory or table
   import whose limits do not fit, or a trap in its start function;
8. a name of its entry's `exports` is not a function export, or a function export does not have the type its entry
   states (vectors `export_type_*`, `kit:docs/core-gate.md`, "Export types"), or a name of its `data` is not an i32
   global export (`export`).

The canonical-NaN refusal and its place in this order are the contract. The other seven refusals are among the ABI's
details, which are free once the port is done (the bullet above): a core that keeps one of them keeps it in its place
relative to `nan_unwrapped`. So the refusal comes before the module's imports are linked and before its start function
runs. The `nan_order_*` vectors judge the steps beside it (`kit:docs/core-gate.md`, "Canonical NaNs at build time"):

- a module that does not compile is `compile`, even with an operation that is not wrapped;
- a second module under a loaded name is `loaded_twice`, even when it is not wrapped;
- a module that is not wrapped is `nan_unwrapped`, even with an import the host does not define, a start function that
  traps, or an export of its entry missing.

The loader ignores the manifest's `nan` entry: the kit lists the loader among the readers of other fields but not of
this one (`kit:docs/module-abi.md`, section 4.1). It refuses by rule version 1 whether the entry is there or not, and
whatever it holds. The fixture manifests of the `loader` group, `kit:reference/core/loader/nan_any.json` and
`kit:reference/core/loader/base.json`, have none, and no vector gives a `nan` entry of another version or form. Rewriting a module at load to make its NaNs canonical is scaffolding:
a core drops it once every module it loads is built with the pass.

## 5. Exactness

### The hash

The hash, the pointer IDs, the walk of each section and the rules of the hashed bytes are
`kit:docs/trace-format.md`, sections 3 to 8 and 11; `kit:tools/tracerehash.py` is a second implementation of every hash
from a dump. The core gate's `hash` group recomputes every row of a dump, the phase rows and `world` as well as
`tick`, so it judges the hash apart from the logic. Its `rows` call gives the rows by tick and then in the row
order of `kit:docs/trace-format.md`, section 2 (`units` to `meteors`, `world` and `tick`), whatever the order of the
dump's blocks (`kit:docs/core-gate.md`, "hash").
A goal of none of the known kinds is class 6, with no fields (section 8.10); a dump that holds an order effect of
a class above 5 or a mission condition of class 0 fails the run and has no hash (section 11); no vector of
the `hash` group gives such a dump.

**The word of `endGameFlags`.** The `game` section hashes `Game.endGameFlags` (two bytes, mask 0xfffc in
`kit:data/trace_schema.json`) as a word made from the state, not as the field holds it: the field's value with bit 4
(0x10) set when `Game.endGameVictory` is not 0, then the mask, then hashed zero-extended as the four bytes of any
masked field (`kit:docs/trace-format.md`, section 8.1; `kit:docs/reference-traces.md`). The `game.endGameFlags` line of a dump holds the same word, four hex digits,
which is why the `hash` group, which reads dumps, never shows the rule and only a scenario that ends in a victory
does. A match won (`PLAYERS_END_GAME` with `victory` 1: the field gets bits 2 and 5 and `endGameVictory` 1,
`specs/players.md`) is hashed as 0x34 where the field holds 0x24; a match lost (`victory` 0: bits 2 and 6,
`endGameVictory` 0) is hashed as the field holds it, 0x44; a bit 4 that the field itself held would stay set.

The `game` section is section 10: only the `world` and `tick` rows hash it, and no phase row does, so in the tick of
the victory the rows of the phases (`players` included, where the victory is set) are unchanged and the `world` and
`tick` rows carry the word. `endGameVictory` stays 1 in every stored run, and none plays a tick after it:
a test-mode run ends in the tick the match is over (section 4.5 of `specs/engine-play.md`), and the frames of
`after_end` play no tick, so the row of the ending tick is the last that hashes the word.

A dump can't carry a string that holds the byte 0x0a (`kit:docs/trace-format.md`, section 8.19), and no vector of the
`hash` group holds one, so the gate never judges one (`kit:docs/core-gate.md`, "hash"). Which lines of a dump a reader
skips, and at which places, is `kit:docs/trace-format.md`, section 10, "To recompute a hash from the dump", step 1: none
of the phase-row lines, and in the world part only the names it lists at four places. The `scriptsState.*` lines a
reader skips still give the presence byte of each unit's script (the same step, and section 8.12).

### The random streams

Every value is an unsigned 32-bit word, and every sum and product wraps modulo 2^32.

- **A stream** (main or load) is one word *w*. Seeding it with *s* sets *w* = *s*. A draw sets
  *w* = *w* × 214013 + 2531011 and returns bits 16 to 30 of the new *w*, that is (*w* >> 16) AND 0x7fff, a
  value from 0 to 0x7fff. This is the kit's `kit:runtime/rand.c`.
- **The generator of `RandomInt`** is one word *g*. Seeding it with *s* sets *g* = (*s* XOR 0x66e29572) OR 1.
  `RandomInt(range)` with *range* below 2 (0, 1 or negative) returns 0 and leaves *g* as it was. Otherwise:
  let *q* = *g* div 127773 (unsigned), and *t* = *g* × 16807 − *q* × 2147483647, modulo 2^32. If *t*, read as a
  signed 32-bit integer, is 0 or below, *t* becomes *t* + 2147483647, modulo 2^32. Then *g* = *t*, and the value
  is *t* mod *range*, both unsigned.

  For a word from 1 to 2147483646 this is the minimal standard generator, *g* × 16807 mod 2147483647; a word
  that seeding left above that range is brought into it by its first step.
- **The shuffle draw** for a range *d* (the core gate's `shuffle`) makes one draw *r* from the stream, then
  widens: with *m* = 0x7fff, while *m* < *d* and *m* is not 0xffffffff, *m* becomes (*m* << 15) OR 0x7fff and
  *r* becomes (*r* << 15) OR 0x7fff, each modulo 2^32. The value is *r* mod *d*, unsigned. It is one draw from
  the stream whatever *d* is (Q1).
- **The shuffle of a range** of *n* elements *a*[0] to *a*[*n* − 1] does, for *i* from 1 to *n* − 1 in that
  order, one shuffle draw with *d* = *i*, giving *j*, and swaps *a*[*i*] and *a*[*j*]. It makes *n* − 1 draws
  (none for *n* of 0 or 1), and the first draw, with *d* = 1, is always 0 (Q3).

### The runtime

Bit for bit, as section 4.7 says: a result that is the correctly rounded value but not the original's is wrong.
The entries the README marks dropped (some `acos` inputs, and the character classes of -128 to -2) are free.

### The sim event queue

- **Records of an event.** An event of up to six arguments is one record; one of seven to twelve is two. The
  second record has the same `kind` and `tick` as the first, `flags` equal to the event's flags with bit 15
  (0x8000) set, and the arguments seven to twelve, with 0 in the arguments it lacks. Every argument a record
  doesn't carry is 0. `kind` and `flags` are the low 16 bits of what the logic gives.
- **Recording.** The queue is full for an event when `tail` − `head` + its records is above 4096. When it is not,
  its records go to the ring at index `tail` mod 4096 and the one after, and `tail` grows by the number of
  records. When it is full, nothing of the event is recorded: a test-mode run ends (section 4.8), and a run that
  is playing adds 1 to `dropped` and goes on.
- **Draining** hands over the records from `head` up to `tail`, oldest first, then sets `head` to `tail`. It
  does not clear the ring and does not change `dropped`. `reserved` is always 0.
- The ring, its indices and `reserved` are part of the contract because the core gate's `events` group reads them
  (`counters` and `ring`, `kit:docs/core-gate.md`, "events"); the points at which a core drains stay its own (section
  4.5).
- `head`, `tail` and `dropped` are 32-bit counts that only grow during a match; the queue is empty (all three 0)
  at the start of a match.

## 6. Quirks

- **Q1.** The shuffle draw makes one draw however wide the range is, and widens it by shifting in 1 bits, not
  further draws. For a range above 0x7fff the widened value therefore always has its low 15 bits all 1 before the
  modulo: for *d* = 32768 the value is always 32767.
- **Q2.** Seeding the generator of `RandomInt` always sets the lowest bit of the word, so two seeds that differ
  only in their lowest bit give the same generator.
- **Q3.** The shuffle of a range draws each *j* from 0 to *i* − 1, never *i* itself, so at its step an element
  always moves: a range of two elements always comes out swapped, and not every order of the range can come out.

## 7. Examples

All from the kit's `kit:reference/core/`.

1. **A stream draw.** `kit:reference/core/rand.json`, vector `main-seed-1`: `srand main 1` sets the main word to 1. The first
   `rand main` gives *w* = 1 × 214013 + 2531011 = 2745024, and 2745024 >> 16 = 41, so the line is
   `[41, 2745024]`. `state` at the end is `[1924036713, 0, 0]`: the load stream and the generator were never
   seeded in this vector. The vector `load-seed-1` gives the same values from the load stream, and its `state`
   is `[0, 1924036713, 0]`.
2. **Seeding and stepping the generator.** `kit:reference/core/rand.json`, vector `int-seed-1`: `seed 1` gives (1 XOR 0x66e29572)
   OR 1 = 0x66e29573 = 1726125427. `int 0` and `int 1` give `[0, 1726125427]`, the word unchanged. The first
   `int 2`: *q* = 1726125427 div 127773 = 13509, *t* = 1726125427 × 16807 − 13509 × 2147483647 modulo 2^32 =
   633464266, positive as a signed integer, so the value is 633464266 mod 2 = 0 and the line is
   `[0, 633464266]`. The next `int 2` gives `[1, 1557480483]`.
3. **The shuffle draw.** `kit:reference/core/rand.json`, vector `shuffle-main`: after the call that leaves the main word at
   1850286559, `shuffle main 32769` draws *w* = 2280092966 and *r* = 2023. 0x7fff < 32769, so *m* becomes
   0x3fffffff and *r* becomes 2023 × 32768 + 32767 = 66322431, and 66322431 mod 32769 = 30744: the line is
   `[30744, 2280092966]`. Every `shuffle main 32768` of the vector gives 32767 (Q1).
4. **A two-record event.** `kit:reference/core/events.json`, vector `two-record`: at tick 9, `record 3 1` with seven arguments
   gives `[0, 2, 0]`; `pending` shows `[3, 1, 9, [18953, 69710, 3807, 11756, 52645, 59354]]` then
   `[3, 32769, 9, [68075, 0, 0, 0, 0, 0]]`: the second record has flags 1 with bit 15 set, and the seventh
   argument first. After `drain`, `counters` is `[6, 6, 0, 0]`.
5. **A full queue.** `kit:reference/core/events.json`, vector `test-overflow`: at tick 11, 4095 one-record events and one more fill
   the ring (`counters` `[0, 4096, 0, 0]`); the next `record` is `"full"`, the last line of the vector. In
   `play-overflow`, the same event in play mode gives `[0, 4096, 1]`: nothing recorded, `dropped` 1; after the
   `drain`, `counters` is `[4096, 4096, 2, 0]`: the drain leaves `dropped` as it was.
6. **Delivery.** `kit:reference/core/commands.json`, vector `console-iwin`: the script's lines are `12 console 1 0` (line 12 of the
   scenario, at tick 1) and `13 console 30 2 PLAYERS_KILL_UNITS ... PLAYERS_END_GAME ...` (line 13, at tick 30);
   the delivery is `1 console 12 0`, then `30 console 13 2 ...`. The `-reversed` vectors list the same commands with
   their scenario line numbers in the opposite order, and give the same order of delivery (`1 console 13 0`, then
   `30 console 12 2 ...`): the tick and the kind decide it before the line number.

7. **The cheat code.** `kit:reference/core/console.json`, vector `now-code`: a skirmish (`game_type` 2) with the code clear, the
   local and viewing player 0, and slot 0 active, of type 1, side 0 (Arm). The line
   `now Film Chris Include Reload Assert` gives `{"events": [], "code": 1}`, and the next line, `iwin`, gives
   `PLAYERS_KILL_UNITS` with payload `c10000000000000001000000` (kind 193, unit 0, player 1: the local player's
   side is 0) and then `PLAYERS_END_GAME` with `c70000000000000001000000` (victory 1). The same code in lower
   case, with five words or with seven clears the bit, and `iwin` then publishes nothing: it is of the class
   `cheat`, and a skirmish runs only `always` and `skirmish`. Blanks before `now`, a `#` comment after the sixth
   word and the command word `NOW` all still set it.
8. **A runtime record.** The runtime entry `atoi`: the record whose input is the text ` -12` (`202d3132`) gives
   `[-12]`. In the `console` group the same reading makes `give 4294967297 5 metal` a gift to player 1
   (vector `give-numbers`).

9. **The shuffle of a range.** The runtime entry `shuffle`, seed 1, size 4: the range is 1, 4, 7, 10 and the
   main word starts at 1. Step 1 draws 41 with *d* = 1, so *j* = 0: 4, 1, 7, 10. Step 2 draws 18467 with *d* =
   2, so *j* = 1: 4, 7, 1, 10. Step 3 draws 6334 with *d* = 3, so *j* = 1: 4, 10, 1, 7, the record's result. The
   next four values of rand, 26500, 19169, 15724 and 11478, are the record's last field. With size 2 the result
   is 4, 1 (Q3).

**Not covered by a vector:** the hash of a tick other than the five the `hash` group dumps (the scenario mode
judges every tick), a `link:` value of 2^31 or more and the pathfinder's `node:` pointers (`kit:docs/core-gate.md`,
"hash" and "Known limits"), a shuffle draw of a range of 0 or of a negative range (the logic asks for
neither), and a `kind` or `flags` above 0xffff. The seeding of section 4.1, the tick of section 4.2, the end of
a run and capture are judged only by the scenario mode.

10. **A cheat that a campaign mission locks.** A scenario of a campaign mission (game type 1, `kit:docs/sim-events.md`, Terms; the campaign
    `Battle Tactics - Arm Very Short`, map `Sub Hunting`, difficulty 0, `ticks` 300, player 0 human and player 1 an AI)
    with the lines `console 5 +los` and `console 6 +mapping` and no `now` line: the commands are of the class
    `skirmish` and the match is of type 1, so neither runs. The reference's `tick` rows of ticks 4 to 7 are
    4ba49d7bff198f1d, 4de01a7c84514df7, 03f15d7e65be9c01 and 2a4f27b051fefcef, and the same four rows are those of the
    scenario without the two lines. The commands log has `5 console 12 0` and `6 console 13 0`, no event each. (Both
    rows and logs are the reference's, played for issue ozgb/byte-tactics-moddable#1818; the scenario is not in a
    kit before the one that follows `interfaces-v223`.)
11. **The word of a won match.** `kit:reference/traces/mission-passes-x.txt` (a campaign mission, `Battle Tactics - Arm Very Short`,
    map `Force the Strait`): a second transport ship is spawned and ordered across the line at tick 5, the victory
    condition `UnitTypePassesX` is met, and five ticks later (the players module counts a countdown of 4, 3, 2, 1, 0 and
    ends the match when it passes below 0) `endGameVictory` becomes 1 in tick 510 and the run ends there. The dump of tick 510 has `game.endGameFlags 0x0034`. The `tick` row of tick 510 is
    7b35a46f89e0f5aa. A core that hashes the field as it holds it (0x0024) gets 0d02171fa68d527a, and one that folds
    the bit gets 7b35a46f89e0f5aa; tick 509 is e63587a96caf0981 either way. In `console-iwin`, which ends in tick 30,
    the rows are 9e1deb6d54bc9b6f folded and b7efd3179dd9fcbf unfolded; in `mission-passes-z` (tick 240) the folded row
    is 10ff6d093dd6768a.

## 8. Kit version

Kit `interfaces-v240` and `reference-traces-v117`. Interfaces `services` 4.8, `rand_stream` 1.0, `state_writer`
1.0, `sim_events` 1.0, `files` 3.0, `players` 5.5, `wind_meteors` 3.1, `map` 9.2, `units` 7.2,
`features` 5.2 and `view` 3.2. Two parts of this spec are stated at this pair: the interface versions of section 2 and
of this section, and the canonical-NaN refusal of sections 4.8 and 4.9. Every other statement was written against
`interfaces-v64` and `reference-traces-v54`, and has not been checked again at this pair.

The majors of `services`, `rand_stream`, `state_writer`, `sim_events` and `files`, and what those headers mean (the
order of sim events and of random draws, what `WriteState` hashes, how `Emit` picks an outbox), are frozen until a
clean-room core passes the core gate; their minors may still add to them (`kit:docs/core-gate.md`, "The freeze";
ozgb/byte-tactics-moddable#1042).

The services that the engine module answers (`specs/engine.md`: the random words, the allocators, the sim event queue and
radar arena, the `network` group, the world views `econworld` and `pathworld` but three of their calls, and the parsers) are stated for the module
at `interfaces-v267` and `reference-traces-v128`, in the passages of sections 4.4 and 4.5 that say so and in `specs/engine.md`, sections 4.9 and 4.10.
When it loads that module the core answers only `econworld.Emit`, `pathworld.BeginSearch` and `pathworld.EndSearch` of the world views itself (`specs/engine-core-transition.md`, section 2). This contract's statements of what is judged are unchanged: the draws of section 5 and
the records of the queue are what the module does, and the core judged on them is the one that embeds it.
