# Multiplayer for btm: overview plan

Status: approved with changes at review. Milestone 0 found a blocker (section 8.1); the user chose its fix, which is built and checked (section 8.2). Milestone 1 is done but for the windowed loop (section 9.6), and milestones 2 and 3 are done (sections 9.7 and 9.8). The report the plan asks for after milestone 3 is section 9.9. What one machine can build of milestones 4 to 6 is built (sections 9.10 to 9.13), the windowed loop among them, and a Linux build computes the same match as the Windows one (9.13); nothing has yet been run between two machines, and no person has played. Where a statement is something I read, it cites the file;
where it is an inference or a proposal it says so. Section 11 lists every conformance and clean-room concern.

## 0. Summary

- btm has no netcode. What the brief calls "the lockstep that already exists" is the set of things lockstep needs
  and that btm already has: a deterministic tick, commands delivered between ticks as self-contained event
  payloads, a per-tick state hash, capture and restore, canonical NaNs and an interpreter for the modules. The
  `network` import group is a stub that answers 0, and nothing sends or receives a packet.
- The judged modules model a remote player (type 3) as a player whose units another machine simulates: the load
  makes it no commander, it gets no AI and no storage, and the modules announce damage, new units and kills
  through send-only `network.*` imports. That is an event-replication model, not lockstep. There is no receive
  side to plug into.
- The plan therefore runs lockstep **above** the modules: every peer runs the whole match with every human slot
  as an ordinary human slot (type 1), the peers differ only in `local_player`, and the host layer carries the
  players' commands so that every peer delivers the same commands before the same tick. No judged module changes,
  and the `network.*` stub stays a stub.
- The main risk is that the judged state is not the same on two peers: it holds the local and the viewed player
  and things derived from them. A first experiment (section 8) found, for two commanders walking for 900 ticks,
  that every tick hash differs between `local_player 0` and `local_player 1`, while unit positions, health,
  orders and all three random words are equal, and the only unit difference is bits 8 and 9 of `flags`.
  Milestone 0 turns that experiment into a harness and decides the sync hash before any socket is opened.
- Session setup adapts RWE's design (invite code, STUN to learn the outside address, simultaneous punch, a reply
  code as fallback) with three changes: one UDP socket instead of two, a secret in the invite code that
  authenticates every packet, and a star through the host instead of a full mesh.
- With no multiplayer flag nothing changes: the hook is an `Option` that is `None`, and a check in CI compares
  single-player traces before and after.

## 1. What exists in btm today, and what is missing

Paths are relative to the repository root; line numbers are of commit `d4f34fa`.

### 1.1 What the specs say

- `specs/engine-core.md` 11 to 14 and 32 to 34: the core is a deterministic function of the setup, the seeds, the
  data and the commands of each tick, and reads no clock. Lines 179 to 198: a command is delivered between two
  ticks; the presentation's commands of frame *n* come first at the start of tick *n* + 1.
- `specs/engine-play.md` 173 to 175: a slot the scenario marks remote has `type` 3 and the load makes no
  commander for it (180). Line 484: the `net` phase is never run in test mode and no packet is made. Line 821:
  the live loop does not stop for a lost focus in a network game. Lines 848 to 850 give a pacing rule for a
  lagging player and end with "Network play is outside this contract". Lines 901 to 903 leave the network lobby
  to the host. Line 738: `RestoreSpeed` tells nothing "to another machine", which implies `Speed` is told.
- `specs/players.md` 94 to 97 and the import lists of the other module specs: `network.*` is send-only
  (`BroadcastPlayerInfo`, `SendShareMetal`, `SendUnitDamage`, `SendNewUnit`, `SendUnitKilled`, `SendWeaponFire`,
  `SendFeatureKilled`, `SendScriptCall` and others; 22 names across seven modules). No module imports a receive.
- `specs/presentation-frontend.md` 40 and 233 to 240: the multiplayer menus exist as screens of the judged
  presentation module, but their network side "is not in this spec" and "none can run in a module".
- `players.UpdatePlayersOnStream` (`specs/players.md` 653) is the players pass run on the load stream at the
  load. "Stream" there is a random stream, not a network stream. It has nothing to do with netcode.

### 1.2 What the code has

| Thing | Where | State |
| --- | --- | --- |
| `network` import group | `core/src/play/machine.rs` 739, 757; `core/src/play/worlds.rs` 20 | every import resolves to `network_stub`, which returns 0 and does nothing |
| Remote slots | `core/src/play/scenario.rs` 233 (`playerN.remote`), `core/src/play/setup.rs` 134, `core/src/play/eslots_players.rs` 141, 218, `core/src/play/run.rs` 714 | a scenario can mark a slot remote; it becomes type 3; used by recordings of the economy's sharing only |
| Sharing pass | `core/src/play/tick.rs` 192 to 206 | `economy.UpdateResourceSharing` runs only when a type 3 slot exists |
| Network ids | `core/src/play/services.rs` 253 to 277 | `GetSlotDpid` and `FindSlotByDpid` answer from the player record's `id` |
| `Player.ping`, `syncTick`, `lastHeard` | `core/src/statehash/trace_schema.json` 729 to 731 | fields of the hashed record; `units/src/lib.rs` 1879 writes `syncTick`; I found no writer of the other two |
| Local commands | `core/src/play/session.rs` 173 to 207 (`Sess::apply_requests`), `core/src/play/iface_cmds.rs` 29 | after each frame the module's `Send` payloads are published at once to the bus; `Pause`, `Speed` and `Console` are applied in the same place |
| Command payloads | `presentation/src/send.rs` 7 to 19, 46 to 75 | 13 kinds, fixed sizes, units named by a stable ref (`3315584 + 280 * id`), a group order carries the player's first slot and a 512-bit unit set |
| Scripted orders | `core/src/play/cmds.rs` 528 to 568 | an `order` line of any slot is given by setting `localPlayer`, `playerIndex` and the selection bits to that slot's for the call and restoring them after |
| Live loop | `core/src/play/live.rs` 226 to 285 (`play`), 52 to 79 (pacer), 297 to 379 (`run`) | menus, then matches paced by a clock; ticks run in `play` at 246 to 261 |
| Live seeds | `core/src/play/live.rs` 140 to 143, 303, 336 | from the wall clock |
| State hash | `core/src/statehash.rs` 1419 (`compute_tick`), `core/src/play/run.rs` 44 | computed every tick in `core play`; never in a live session |
| Canonical NaNs | `core/src/nan.rs`; applied at `core/src/play/machine.rs` 623 | every module is rewritten before it is loaded |
| Modules | `core/src/play/machine.rs` 14 | built into the binary with `include_bytes!`, run by wasmi 2.0.3 |
| Host program | `playtest/src/main.rs` 346 | runs `live::run` on a thread with a 1 GiB stack |

### 1.3 Where commands enter, and where a remote player's would

Local: the presentation module calls `Send` during `Frame`; `present.rs` 96 to 116 turns each call into a
`Request`; `Sess::apply_requests` (`session.rs` 200 to 202) calls `iface_cmds::deliver`, which translates unit
refs and publishes the payload on the engine bus, between two passes, with the tick counter at the last tick
played. `live.rs` 203 calls it for the live loop and `session.rs` 492 for a test-mode run.

Remote: nowhere today. The proposed place is the same one. In a multiplayer match `apply_requests` hands the
local requests to the lockstep layer instead of delivering them, and before each tick the loop delivers the
commands that every peer agreed for that tick, through `iface_cmds::deliver`, in the fixed order of section 4.
`cmds::order` already shows how a command of a slot that is not the local one is given.

### 1.4 What is missing

A transport, a session, any exchange of commands, a tick gate that waits for input, a hash that two peers can
compare, agreement on the match before tick 0, and a way to start a live match without the menus. Also: nothing
hands a chat line to the host (`specs/engine-play.md` 739 to 741: a line that does not start with `+` "is not
sent"), so in-game chat cannot be carried without an interface change.

### 1.5 What is and is not deterministic today

Read or measured:

- Modules run in an interpreter with a fuel count, and their NaNs are canonical. The native core calls one float
  library function, `sqrt` (`core/src/runtime.rs`), which IEEE 754 defines exactly. The runtime's trigonometry
  and text conversions are written out in the core and judged bit for bit by the `runtime` group.
- A test-mode run reads no clock. On this Windows machine two runs of one scenario gave byte-identical traces.
- The live loop reads the clock for seeds and for the pacer, and the pacer writes `effectiveGameSpeed` into the
  state (`live.rs` 57 to 77).
- `HashMap` is used in the play host (`core/src/play/host.rs` 34, 36, 57; `live.rs` 88). Rust's default hasher
  is seeded per process, so any iteration that reaches state would differ between two processes. Identical
  traces across runs say no such iteration exists on the test-mode path. I did not audit the live-only paths
  (`Fresh::restore`).

Not determined: whether a Windows build and a Linux build give the same trace. Nothing I read suggests they would
differ, and I could not run a Linux build here. Section 8 says how it will be checked.

## 2. What RWE does, and what is taken from it

Read in `C:\RWE-B4` (the list with authors is in section 11.3). I describe design only.

### 2.1 Lockstep

- Peer to peer, full mesh, UDP. Each player's commands for a tick form a command set; a tick runs only when
  every player's set for it has arrived, otherwise every machine stalls.
- Each machine holds its own orders back by an order delay and sends them ahead. The delay is recomputed every
  frame from the worst peer: half the average round trip, plus four times the round-trip deviation, plus two
  fixed allowances, capped, in ticks. Computer players use a constant depth, since every peer computes their
  orders itself.
- One packet type in a game. It carries, for each of three streams (command sets, state hashes, chat), "next I
  will send" and "next I expect", and every item the other end has not acknowledged. So every packet resends
  everything unacknowledged and acknowledges everything received. A packet goes out every 100 ms at least, and
  at most every 10 ms when a set is submitted. Packets are fitted to 1500 bytes, a command set to 1000 bytes; a
  larger order is split over ticks. Framing is protobuf plus an unkeyed CRC.
- Limits: 900 sets or hashes ahead of the game, 32 unacknowledged chat lines.
- Every packet also carries the sender's tick, its speed, whether it is paused or stalled, and the speed its
  machine can sustain. Peers steer towards the average tick with a proportional gate (up to 25% faster or
  slower), and the effective speed is the chosen speed capped by the slowest machine, with hysteresis.
- Pause is a shared state with a revision and the issuing seat, repeated in every packet, because the command
  stream cannot carry an unpause while ticks are stopped. Speed changes travel as commands.
- Desync: hashes are compared tick by tick in order, so every peer names the same first divergent tick. A peer
  writes a dump of the hashed state named by player and tick, tells the player, and reports the game abandoned.
- Drop: a peer silent for the drop timeout (10 s by default, 0 for never) while a tick waits on it is dropped by
  exactly one deterministic peer, with a command naming the first tick its commands are taken as empty, chosen
  past the furthest tick anyone has reached. There is rejoin with a history of 3600 sets and a catch-up; I did
  not study it.
- Chat travels beside the command stream, acknowledged and resent, and never reaches the simulation.

### 2.2 Session setup

- No server of RWE's own for a direct game. The host's `/invite` asks public STUN servers what address its
  socket has from outside and prints `RWE-XXXX-XXXX-XXXXX`: 13 characters of Crockford base32 holding a version
  nibble, an IPv4 address, a port and an 8-bit CRC. It is not secret and not signed.
- The guest pastes the code and probes that address once a second. If the host's router lets the probe through,
  the lobby proceeds. If not, the guest shows a reply code (its own outside address), the person sends it back
  by hand, and the host pastes it so that its packets open its router for the guest.
- Two sockets: a discovery socket for the lobby and the game port. A helper holds the game port open during the
  lobby, punches every seated peer from it every 400 ms, releases it just before the game binds it, and relies
  on the router reusing the mapping. The document says this last step is not verified on real networks.
- STUN is asked again every 4 s from both sockets to keep the mappings alive and to notice a change; a changed
  address prints a new code. Requests are repeated every 250 ms, a probe settles 1 s after the first answer and
  fails after 4 s.
- A router that maps per destination (symmetric) is detected by comparing the ports two servers report, and the
  lobby says direct play cannot work. There is no relay. Two machines behind one router are told to use the LAN
  path. Three or more players need every pair to punch.
- The host must accept a guest that joins by invite, by name; the grant is tied to a token of the claim.
- Every lobby announcement carries the build's commit; both ends refuse a mismatch. A separate map identity and
  an archive check in the launcher cover data. These are stated to be courtesies, not authentication.
- A peer whose packets arrive from another port is followed if the address is the same or in the same /16
  (a carrier was measured giving one machine two outside addresses).
- Loading: every peer sends "loading" or "ready" with its seat ten times a second; the game starts when all are
  ready, and gives up after 120 s naming who is missing.
- The security audit states the limits: peers are known by source address, the checksum is not a MAC, anyone who
  can spoof an address can inject.
- There is also a launcher with a master server and a game server (TypeScript). I read only its README, so I
  cannot describe that protocol.

### 2.3 Adopted, adapted, rejected

"General" means a technique in common use that RWE did not originate; "RWE" means a choice specific to it.

| Idea | Kind | Decision | Reason |
| --- | --- | --- | --- |
| Deterministic lockstep with an input delay | general | adopted | it is what btm's core is built for |
| Resend everything unacknowledged in every packet, cumulative acks | general | adopted | simple and robust for small command volumes |
| Periodic state hash, first divergent tick, dump per peer | general (the dump naming is RWE's) | adopted, own format | the existing state hash and section hashes give the dump for free |
| Chat and pause outside the command stream | general reasoning, RWE's shape | pause adapted; chat out of scope | chat needs an interface the module does not have |
| Delay from round trip and deviation | general (RFC 6298 estimator), RWE's formula | adapted: fixed at start, own formula later | adaptive delay is not needed for a first version |
| Speed capped by the slowest machine, proportional drift gate | RWE | rejected for now | in a star the host is the clock; a guest that falls behind is handled by the catch-up cap |
| Full mesh | general | rejected for the first version | every pair must punch; a star needs only host-to-guest routes |
| Drop decided by one deterministic peer with a cut tick | RWE | replaced | in a star the host sequences, so the host's decision is already ordered |
| Rejoin and catch-up | RWE | out of scope | large, and needs a state transfer |
| Invite code: address in checked base32 | general encoding, RWE's product idea | adapted: own layout, adds a secret | see section 5 |
| Reply code carried by hand | RWE (manual signalling is general) | adopted as fallback | no server of ours exists to carry it |
| STUN Binding only, several servers, compare ports to detect a symmetric router | general (RFC 5389, RFC 5780) | adopted | |
| STUN refresh as keepalive, new code on change | general keepalive, RWE's handling | adopted | |
| Two sockets and a port handover | RWE | rejected | one socket for STUN, lobby, punch and game removes the unverified handover and the two-address case |
| Follow a peer within the same /16 | RWE | replaced | packets carry a MAC, so a peer is followed wherever a valid packet comes from |
| Build and data identity checked by both ends | general | adopted, stronger | hashes of the module binaries and of the archives, section 7 |
| Host approves each guest | RWE | replaced | knowing the secret in the code is the approval; the host still starts the match by hand |
| Unkeyed CRC, peers known by address | RWE | rejected | section 6 |
| Protobuf | general | rejected | a hand-written fixed layout is smaller to audit and adds no dependency |

Nothing is copied or translated. The invite alphabet is Crockford's published base32, the STUN messages are the
RFC's, and every constant in this plan is chosen here; where one coincides with RWE's it is said.

## 3. Architecture

### 3.1 Components

| Component | Where | What it is |
| --- | --- | --- |
| Lockstep hook | `core/src/play/lockstep.rs` (new), small edits in `live.rs` and `session.rs` | a trait and the code that captures local requests, gates ticks and delivers agreed commands; no sockets, no new dependency |
| Sync hash | `core/src/statehash.rs` (an option) | the state hash with the viewer's fields masked (section 8) |
| Command validation | `core/src/play/lockstep.rs` | pure checks of a payload against the state and the issuing slot (section 6) |
| `btm-net` | new crate `net/` | wire format, reliability, host sequencing, lobby, invite code, STUN, punch; depends on `std`, `blake3`, `getrandom`; does not depend on the core |
| `btm-netplay` | new crate `netplay/` | headless peer: the core plus `btm-net`, scripted orders, writes the hashes; used by the tests and usable as a headless host |
| `btm-playtest` | `playtest/src/main.rs` | new flags `--host`, `--join CODE` and the options of section 5; without them it runs as now |

The trait lives in the core because the tick loop is there; the sockets live outside because the core is the
gate's static Linux binary and should gain no dependency and no network code.

```
trait Lockstep {
    fn submit(&mut self, cmd: LocalCommand);              // from apply_requests
    fn gate(&mut self, next_tick: u32) -> Gate;           // Ready(commands) | Wait | Ended(reason)
    fn hash(&mut self, tick: u32, sync: u64);             // every hash interval
    fn status(&self) -> NetStatus;                        // for the title bar and the log
}
```

### 3.2 Threads

- The simulation thread is the existing one (`playtest/src/main.rs` 346). It calls the hook.
- One network thread owns the UDP socket: it receives, verifies, acknowledges, resends on a timer and, on the
  host, sequences and relays at once, so relaying does not wait for a frame. It talks to the simulation thread
  over `std::sync::mpsc` channels. No async runtime.
- The lobby runs on the main thread before the window opens, as text on the terminal.

### 3.3 The loop in multiplayer

`live::run` gains a sibling, `live::run_match`, that takes an agreed scenario and a `Lockstep` and skips the
menus: it does what `session::play` does for a scenario with no `frontend 1` (load the presentation module with
the map and the side, load the match), then runs a loop like `Live::play` with these differences:

1. The seeds are the agreed ones, set in the order of a test-mode run (`specs/engine-core.md` 4.1), so the same
   scenario text plus the command log replays in `core play`.
2. After a frame, `Send` requests go to `Lockstep::submit` instead of `iface_cmds::deliver`. `Pause` and `Speed`
   are submitted as control commands. `Console` lines are dropped in the first version (section 6).
3. The number of ticks of a pass is not the pacer's. Before each tick the loop asks `gate(n + 1)`. `Ready` gives
   the commands of that tick, which are validated and delivered in order, and the tick runs. `Wait` ends the
   pass: the frame is still drawn, with `steps` 0, as a paused pass is.
4. At most 5 ticks run in a pass, the existing cap, so a peer that fell behind catches up without freezing its
   window.
5. Every hash interval the sync hash goes to `Lockstep::hash`.
6. `effectiveGameSpeed` is set equal to `gameSpeed`; the clock-driven pacer does not run.

### 3.4 Single player stays untouched

`Sess` gains `lockstep: Option<Box<dyn Lockstep>>`, `None` unless a multiplayer flag was given. Each edit is of
the form "if some, do the new thing, else the existing line". `core play` without the new flags and
`live::run` do not construct one. The sync hash is a separate entry point; `compute_tick` is not changed.
Verification is in section 9.1.

## 4. The lockstep protocol

### 4.1 Model: host-sequenced lockstep

A star. Each guest has one link, to the host. The host is the clock and the sequencer:

- A peer sends its own commands to the host, reliably and in order, as it makes them.
- The host owns the tick schedule. For each tick *t* it closes a **bundle**: the commands, of every player, that
  it had received when it closed *t*, ordered by slot and then by each player's own order. A command that arrives
  later goes into a later bundle. The host's own commands are held back by the input delay *D* so that it gains
  no advantage over a guest on a fast link.
- The host sends bundles to every guest, reliably and in order. A peer runs tick *t* only after it has bundle
  *t*, and delivers the bundle's commands before the tick, in bundle order.

So nobody waits for a slow guest's input: a guest on a bad link only delays its own orders. A guest waits when
the host's bundles do not arrive. The host waits only by rule 4.5.

Why not RWE's symmetric mesh: it needs a route between every pair, a stall whenever any peer is late, and an
agreement protocol for where a dropped peer's stream is cut. The cost of the star is one more hop for a guest's
own orders (about one round trip plus *D* instead of half a round trip plus a margin) and that the match ends
when the host leaves. For two players the two models need the same routes. This is a decision for the owners
(section 11.2).

### 4.2 Turn structure and delay

- A turn is one tick. At speed 10 that is 30 a second.
- *D* is fixed for the match, chosen by the host at start: `max(2, ceil(worst round trip in ms / 33) / 2 + 1)`
  ticks, measured in the lobby, capped at 15. `--delay N` overrides it. *D* stays fixed in the first version;
  the measured round trip and the chosen *D* are logged at the start and shown in the status line, so that a bad
  choice is visible.
- The host closes bundle *t* when its clock says tick *t* is due (30 thirtieths of a second times
  `gameSpeed` / 10), and never more than 5 in one iteration.
- A guest keeps a small jitter buffer: it runs a tick when the bundle is there and the tick is due by its own
  clock, the clock being slewed so that about 2 bundles wait. With more than 6 waiting it runs up to 5 a pass.

### 4.3 Messages

Every datagram is: `magic` (2 bytes), `version` (1), `type` (1), `link id` (8, random, given at join),
`packet number` (8, increasing per link and direction), the body, and a `tag` (8, section 6). At most 1200 bytes.
All integers little endian. Types:

| Type | Direction | Body |
| --- | --- | --- |
| `Hello` | guest to host | nonce (16), protocol version, name (at most 20 bytes), build digest (32), data digest (32) |
| `Welcome` | host to guest | host nonce (16), link id, slot, or a refusal code and which digest differs |
| `Lobby` | host to guests | revision, the slots (controller, name, side, team, colour, resources, ready), the match settings |
| `Ready` | guest to host | lobby revision, hash of the match configuration |
| `Start` | host to guests | the match configuration (section 7), *D*, the hash interval |
| `Loaded` | both | the sync hash after the load (tick 0) |
| `Input` | guest to host | ack of bundles (the highest tick received in order); first command number; the unacknowledged commands |
| `Bundles` | host to guest | ack of that guest's commands (the next command number expected); first tick; the unacknowledged bundles; the host's tick |
| `State` | both | the sender's tick, pause revision and state, and up to 8 `(tick, sync hash)` pairs not yet acknowledged, with an ack of the other side's |
| `Verdict` | host to guests | a desync (tick and every slot's hash), a drop (slot, tick), or the end of the match (reason) |
| `Ping` / `Pong` | both | a timestamp echoed back; also the keepalive |
| `Punch` | both | nothing (session setup) |
| `Bye` | both | reason |

A **command** on the wire is: kind (1 byte: `Send`, `Pause`, `Speed`, `Leave`), and for `Send` the payload
length (1 byte, exactly the size of its kind; a group order is 112 bytes) and the payload exactly as the presentation module
wrote it, unit refs included. In a bundle each command is prefixed by its slot (1 byte). A bundle with no
commands is 1 byte, and runs of empty bundles are run-length coded.

### 4.4 Reliability and ordering

- `Input` and `Bundles` each carry every item the other side has not acknowledged, oldest first, as many as fit
  in 1200 bytes, and a cumulative ack. Loss, duplication and reordering of datagrams therefore need no other
  mechanism: an item is taken once, in order, by its number.
- A packet is sent when there is something new, at most once per 10 ms per link, and at least every 100 ms.
  (RWE uses the same two periods; they are ordinary values for a 30 Hz game and I keep them.)
- Bounds: a peer may have at most 256 unacknowledged commands (more are refused locally: the order is dropped
  with a message), at most 64 commands of one slot in one bundle (the rest go to the next tick), and a guest
  holds at most 900 bundles ahead of its tick (30 s; more means it is hopelessly behind and it leaves).
- A group order is one command of 112 bytes whatever the number of units, so the problem RWE had with an order
  to fifty units exceeding a datagram does not arise.

### 4.5 Stall, timeout and drop

- Guest: no bundle for 300 ms shows "waiting for host" (title bar and log). No valid packet from the host for
  the drop timeout (15 s) ends the match on that guest with "connection to host lost".
- Host: if a guest's acknowledged tick is more than 90 ticks (3 s) behind, the host stops closing bundles and
  shows "waiting for NAME". When the guest has been silent for the drop timeout, or stays behind for 30 s, the
  host drops it: it puts a `Leave` for that slot in the next bundle and stops sending to it. `--drop-timeout 0`
  waits for ever.
- The host leaving ends the match for everyone. No migration in the first version.

### 4.6 What `Leave` does

`Leave` for slot *p* in the bundle of tick *t* is delivered on every peer before tick *t*. Proposed effect: the
core publishes the event the console's `kill` family publishes for a player's units, `PLAYERS_KILL_UNITS` for
*p*, so that the ordinary defeat rules of the players module run on every peer in the same tick. The peer that
left stops at once. The presentation module's own `PLAYERS_LEAVE_GAME` is **not** relayed as a `Send`: it carries
no player and ends the match of the machine that applies it. The local peer translates it into `Leave`.
Alternative: the units stay and stand idle. This is an open question (11.2).

### 4.7 Desync detection

- Every 30 ticks, and at tick 0 and tick 1, each peer computes the sync hash and sends it in `State`.
- The host compares each guest's hash with its own for the same tick, in tick order. On the first mismatch it
  sends `Verdict` with the tick and every slot's hash, so every peer names the same tick.
- Each peer then writes `desync-<tick>-slot<p>/`: the per-section hashes (`statehash::sections_standalone`), the
  state block, the command log to that point and the match configuration. Two peers' section lists show which
  section diverged; the command log and the configuration replay the match in `core play`.
- Then the match is paused and the players are told; quitting is the only way on. Playing on is meaningless.
  `--desync continue` keeps going, for debugging.
- The dump is of the peer's current tick, not the divergent one, as in RWE; with a 30-tick interval and a round
  trip of delay that is up to about 2 s later. A debug option, `--hash-every 1`, narrows it.

### 4.8 The replay record

Every multiplayer match writes, by default, a record that replays it offline: the match configuration (the
scenario text of section 7, the peer's own slot, *D* and the hash interval), then every bundle as it was
delivered, then the sync hashes the peer computed. It is the same data a desync dump needs, so the dump copies
it. `--no-record` turns it off.

- **Where:** `<output directory>/replays/match-<UTC date and time>-slot<p>.btmrec`, the output directory being
  `--out DIR` for `btm-netplay` and the program's data directory for `btm-playtest` (`--record-dir DIR`
  overrides). The name is made from the local clock and the local slot number only. No name, map name or other
  text that a peer supplied reaches the path.
- **Replay:** `btm-netplay --replay FILE` plays the record with no network and checks every recorded sync hash.
- The record is written as the match goes, a bundle at a time, so a crash leaves a usable prefix.
- Milestone 1 builds the format and the replay; milestone 3 writes it from `btm-netplay` by default; milestone
  4 does the same in `btm-playtest`.

### 4.9 Pause and speed

- `Pause` from the presentation module is submitted, not applied. The host keeps a pause state with a revision;
  a request toggles it and takes effect at the next bundle: the host stops closing bundles. The state travels in
  every `State` packet, so an unpause arrives though no bundle flows. Any player may unpause.
- `Speed` is a command in a bundle: every peer writes both game speeds before the same tick, and the host's
  clock follows. `RestoreSpeed` stays local, as its spec says.
- A dialog of the presentation module that stops ticks sends `Pause` and therefore pauses everyone. That matches
  the single-player rule but may be unwelcome; noted as an open question.

## 5. Session setup

### 5.1 Entering multiplayer

Command-line flags of `btm-playtest` (and `btm-netplay`), so the judged menus are not involved:

```
--host [--map NAME] [--players N] [--side ARM|CORE] [--name NAME] [--port P]
       [--lan | --advertise IP] [--stun HOST:PORT]... [--no-stun] [--ai SLOT:SIDE]...
--join [CODE] [--side ARM|CORE] [--name NAME] [--stun HOST:PORT]... [--no-stun]
```

`--join` with no value asks for the code at a prompt on the terminal, so that the secret sits neither in the
shell's history nor in the process list. `--join CODE` still works, and the help text says which to prefer.

The lobby is text on the terminal the program was started from: the host sees the code, who joined, and types
`start` (or `kick NAME`, `map NAME`, or pastes a reply code); a guest sees the roster and waits. The window opens
when the match loads. A drawn lobby is left out of the first version.

### 5.2 The invite code

`BTM-XXXX-XXXX-XXXX-XXXX-XXXX`: 20 characters of Crockford base32 (100 bits; 32 characters, 20 bytes, before
9.19), read ignoring case, spaces and dashes, with `O` read as 0 and `I` and `L` as 1. A code of the earlier length
is refused as "from another version of the program".

| Bits | Content |
| --- | --- |
| 2 | the format, 1 |
| 1 | the host's router forwards its port (9.19): no reply code is needed |
| 1 | the host's router maps per destination |
| 32 | the host's IPv4 address |
| 16 | the host's UDP port |
| 40 | the session secret, random, made when the host starts; `mac::stretch` makes the keys of it (section 6) |
| 8 | a check: the CRC-8 (polynomial 0x07) of the 92 bits before, which refuses every slip of one character before anything is sent (and about 255 in 256 of other slips) |

- **What it leaks:** the host's public IPv4 address and port (or its LAN address with `--lan`), in the clear to
  anyone who sees the code. Base32 is an encoding, not encryption. The program says so when it prints the code.
  The secret is in it too, so the code must go only to the people invited.
- **Expiry:** the secret lives as long as the host's lobby. The lobby closes when the match starts or the host
  quits, and no join is accepted after. If the outside address changes while the lobby is open a new code is
  printed with the same secret.
- **IPv6:** not carried. Out of scope for the first version.

### 5.3 STUN

- Used only by `--host` without `--lan`, `--advertise` or `--no-stun`, and by `--join` when the first probes get
  no answer (5.4), unless `--no-stun`.
- Servers: `--stun` may be repeated and replaces the defaults; `BTM_STUN` in the environment does the same. The
  proposed defaults are two public servers of different operators, `stun.l.google.com:19302` and
  `stun.cloudflare.com:3478`. Both are also in RWE's list, they are simply the best-known public ones. The
  owners may prefer others or none (11.2).
- Before the first request the program prints, once, which servers it is about to ask, that they will see this
  machine's public IP address, and that `--stun HOST:PORT` names other servers and `--no-stun` asks none.
- What is sent: an RFC 5389 Binding request, 20 bytes: the fixed header and a random 96-bit transaction id.
  Nothing else: no name, no game data, no attribute. The operator necessarily sees the public IP address and
  the time. The answer's XOR-MAPPED-ADDRESS is read; MAPPED-ADDRESS only when the other is absent.
- From the game socket itself, to every server at once; repeated at 0.5 s, 1.5 s and 3.5 s; failed at 7.5 s
  with no answer. Asked again every 5 s while the lobby is open, as keepalive and to notice a change.
- Two servers reporting different ports means a router that maps per destination. The host is told direct play
  through this router will only work for guests it can reach by a forwarded port, and the flag is set in the
  code.
- Responses are parsed with every length checked, accepted only from an address that was asked and only with a
  transaction id that is pending.

### 5.4 Hole punching

One socket per peer for everything, bound once.

1. Host: binds, learns its outside address (5.3), prints the code, and listens.
2. Guest: decodes the code and sends `Hello` to the address every 250 ms, for 20 s.
3. If the host's router passes unsolicited packets from the guest (a forwarded port, a full-cone router, a public
   address, a LAN), the host receives a `Hello` with a valid tag, answers `Welcome` to the address it came from,
   and the link is up. No reply code is needed.
4. If nothing came back after 5 s, the guest asks STUN for its own outside address and prints a **reply code**,
   in the same format as the invite code with the guest's address and the same secret, while it goes on sending
   `Hello`. The person sends it to the host by whatever carried the invite.
5. The host pastes it. The host sends `Punch` to that address every 250 ms for 20 s. The host's router now has
   a mapping towards the guest and the guest's next `Hello` gets in; the guest's router already has one towards
   the host. Step 3 follows.
6. Once the link is up both sides send at least every 100 ms, which keeps both mappings alive through the lobby,
   the load and the match. The same socket and port are used throughout, so there is no handover.
7. If the newest valid packet of a known link arrives from a new address, the link moves to it (9.7 says why
   not any valid packet).

Timeouts: a join that has no `Welcome` after 20 s (or 60 s once a reply code was shown) fails with the stage it
reached: "no answer from the host's address", "host answered but refused: REASON".

### 5.5 What works and what does not

| Host | Guest | Result |
| --- | --- | --- |
| public address or forwarded port | anything, a symmetric router included | works at step 3 |
| full-cone router | anything | works at step 3 |
| address- or port-restricted router | any router that maps independently of destination | works with the reply code |
| restricted router | symmetric router | fails: the port the guest uses towards the host cannot be known in advance |
| symmetric router, no forwarded port | anything | fails; the host is told when it makes the code |
| same router as the guest | | use `--lan`; most routers do not send a machine's packets back to it |
| UDP blocked | | fails; reported as "no STUN server answered" on the host |

In a star only host-to-guest routes are needed, so a guest behind a symmetric router can play when the host is
reachable, which a mesh cannot offer.

**Relay fallback:** out of scope. It needs a server somebody runs. The star already makes the host a relay for
the guests. A relay through a third party is listed as future work.

### 5.6 LAN, localhost and direct address

- `--host --lan` picks the machine's private address (found with a UDP socket's `connect` and `local_addr`,
  which sends nothing) and makes the code from it. No STUN, no packet leaves the LAN.
- `--host --advertise 127.0.0.1` is the localhost path the tests use.
- `--host --port 4711 --advertise 203.0.113.5` is the direct path for a forwarded port or a public address.
- In every case the guest uses `--join CODE`. There is no bare `IP:port` form, because the secret is needed.

## 6. Security and privacy

Threats considered: a stranger who can send UDP to a peer, an observer on the path, and a hostile invited peer.

- **Authentication of the invite.** The code holds a 40-bit secret (80 bits before 9.19). It is never a key: once a
  session (the host at its start, a guest at its join) `mac::stretch` makes the session's key material of it, 400,000
  rounds of keyed BLAKE3 over the secret, its round number and the code's format (about 30 ms in a release build),
  domain-separated and the same on every machine. A link key is derived from that, both nonces of `Hello` and
  `Welcome`, and the direction. Every datagram ends with an 8-byte tag, a keyed BLAKE3 over the whole datagram.
  `Hello` is tagged with a key from the stretched secret alone. A datagram with a wrong tag is dropped silently
  and counted; a source (address and port) that sends 20 hellos with a wrong tag within 10 s is not heard for 60 s.
- **Spoofing and injection.** Without the secret a packet cannot be forged, whatever source address it claims.
  A forgery of one tag has a chance of 2^-64 per packet.
- **What the shorter secret costs (9.19).** Someone who captures one packet of a session (on the path, or on the
  same network) can try secrets offline until one gives that packet's tag. There are 2^40 secrets; each try costs
  one `stretch`, about 30 ms of one core, so all of them cost about 1,000 core-years, half of that on average.
  With many machines or special hardware this is no longer out of reach for a determined attacker, where 80 bits
  were. What an attacker who finds the secret can then do: forge packets of that session (join it in a free seat,
  or as a guest's link send what that guest could send), for as long as the session lasts; a session's secret is
  random and dies with the host's lobby and match, so the work buys one session, never the next. What they cannot
  do: read anything the code did not already show (nothing is encrypted in any case, see below), learn anything of
  another session, or make a peer apply an invalid command (every command is checked by every peer). A stranger
  guessing online gets no answer to a wrong hello, at most 20 tries per source address and port in 10 s before a minute of silence (a new port is a new socket),
  and each try costs them a `stretch`: about 2^39 tries on average is far out of reach. Someone who has the code
  needs no attack: the code is the key, as before.
- **The reply code holds the secret too.** It is the invite's secret with the guest's address, so it must travel
  only by the channel that carried the invite. The program says so on the line where it prints the reply code.
- **Replay.** The packet number is under the tag and must be above the last accepted for the link, within a
  window of 64 for reordering. `Hello` replays are harmless: the nonce pair makes the link key, and an attacker
  without the secret cannot use the `Welcome`.
- **Amplification.** A peer answers only packets with a valid tag. A stranger gets no reply at all, so a spoofed
  source cannot make a peer send anything anywhere. STUN requests go only to the configured servers.
- **Flooding.** Per source address, at most 50 datagrams a second reach the MAC check; the check itself is one
  hash of at most 1200 bytes. Datagrams above 1200 bytes or below the header size are dropped unread. The lobby
  holds at most 9 guests and at most 16 half-open joins.
- **Malformed packets.** One parser, with every length and count checked against the datagram before use, every
  enum checked, no allocation sized by a field beyond the fixed bounds of 4.4, and no panic: a parse error drops
  the packet. It is fuzzed (section 9).
- **A hostile invited peer.** It has the secret, so it is checked as a player:
  - a command's kind must be one of the 13, its size the kind's size;
  - its issuing slot is the link's slot, set by the host, never read from the peer;
  - a group order's `first` must be the first unit of the issuing player, and the unit set is taken relative to
    it, so it cannot name another player's units; a single-unit command's unit must be in the issuing player's
    range; a `player` or `from` field must be the issuing slot; amounts must be finite and within the field's
    range;
  - the check is a pure function of the payload, the slot and the state, run by **every** peer before delivery,
    so a hostile host cannot make guests apply what they would refuse, and the result is the same everywhere. A
    refused command is skipped on every peer alike.
  - Console lines (`+` commands, cheats included) are not carried at all in the first version.
  - What cannot be prevented: lockstep gives every peer the whole state, so a modified client can see everything
    (the whole map, the others' orders as they are applied). It cannot change another player's units. It can
    desync itself, which is detected.
- **A hostile host** can refuse, drop, delay or reorder commands, and sees every guest's address. It cannot make
  a guest apply an invalid command. Guests must trust the host as much as they trust the person who invited them.
- **What a peer learns.** The host learns each guest's public address and port, name, and the two digests. A
  guest learns the host's address (it is in the code) and the names, sides and digests in the lobby. Guests do
  not learn each other's addresses, since nothing travels between them. An observer on the path sees the
  addresses and, because the first version does not encrypt, the commands and names in the clear.
- **Encryption:** not in the first version. Authenticity is what protects the game; confidentiality of orders
  from an on-path observer was judged not worth a larger dependency. It can be added under the same key
  derivation (11.2).
- **Local files.** A desync dump is written under the program's own output directory, with a fixed name pattern;
  no name or path comes from a peer. Names from peers are length-limited and stripped of control characters
  before they are printed.

## 7. Match configuration

The match is described by a **scenario text** in the existing format (`core/src/play/scenario.rs`), because the
core already turns one into a match and a headless run can replay it. The host builds it from its flags and the
lobby: `game_type`, `map`, `game_seed`, `crt_seed`, `view_seed`, the options (`commander_death`, `mapping`,
`line_of_sight`, `los_type`, `start_positions`), `player_slots`, and for each slot `controller` (human or ai),
`side`, `team`, `color`, `metal`, `energy`. It is at most 4 KiB. `local_player` is **not** in it: each peer adds
its own slot, the one thing that differs.

- **Seeds** are drawn by the host from the operating system's random source and are part of the text.
- **Seats:** the host assigns slots in join order; a guest chooses its side. `--ai SLOT:SIDE` adds computer
  players, which every peer runs itself.
- **Game type:** 2, with every human slot of type 1 and none remote (11.1). Type 3 was the first proposal;
  8.2 says why it cannot be used.
- **Build digest:** a hash over the protocol version, the core crate's version, the commit when the build knows
  it, and the hash of each built-in module binary in a fixed order. Checked at `Hello`.
- **Data digest:** a hash over the sorted list of the archives the files service mounts (name in lower case,
  size, content hash). Computed once at start, in the background while the lobby is open. Checked at `Hello`.
- **Computer-player mod.** Work that is not yet on `main` adds an opt-in mod for the computer player: a wasm
  file loaded at start (`--ai FILE`, `--ai-players N,N`). It runs inside the simulation, so every peer must load
  the same file for the same slots. The match configuration therefore carries two optional keys, `ai_mod` (the
  hash of the file) and `ai_mod_players` (the slots it plays). A peer that has no file with that hash refuses at
  `Ready` with a sentence that says so, and the hash is part of the configuration hash that `Ready` and `Loaded`
  verify. This plan builds the keys and the check and not the loading: the integration point is where
  `run_match` builds the machine, which is where the mod's own loader will be called once it is on the base.
- A mismatch refuses the join on both ends with a sentence that names which digest differs.
  `BTM_NET_ALLOW_MISMATCH=1` on both ends overrides it, for development.
- **Before tick 0:** `Start` carries the text; each guest checks that it parses, that the map exists and has
  enough start positions, and answers `Ready` with the text's hash. Every peer loads, then sends `Loaded` with
  the sync hash of the loaded state. The host starts the clock only when every hash equals its own; a difference
  is reported as a desync at tick 0, with dumps, before anyone has played. A peer that has not loaded after
  120 s is dropped from the start.
- The hash at tick 0 is the real check. The digests are there to give a readable reason early.

## 8. Determinism risks specific to btm

| Risk | Why | Verification |
| --- | --- | --- |
| The judged state differs by viewer | it holds `localPlayer`, `playerIndex`, the viewed player's `displayTimer` write (`tick.rs` 179 to 189), bits 8 and 9 of each unit's `flags`, and whatever else the modules derive from the viewer (`los_radar/src/lib.rs` has 10 uses of the viewed player, `weapons` and `units` credit and flash by the local player) | milestone 0: run each scenario of a set once per `local_player`, compare section hashes and a field-level diff, and list every field that differs. The sync hash masks exactly that list |
| A viewer-dependent field feeds back into shared state | for example `specs/units.md` 669: a loss is counted depending on the local player's shared vision; `specs/players.md` 465: a defeated local player's watch mode clears map flags | the same harness, on scenarios with combat, kills, sharing and a defeat with three players. A field that diverges and is read by the logic is a blocker reported to the owners, not masked |
| Commands given under another slot | delivery may have to set `localPlayer` and the selection bits as `cmds::order` does, and the modules may record sim events meant for the local player (acknowledgement sounds) | milestone 1: for each of the 13 kinds, apply the same command on two peers with different `local_player`; the sync hashes must be equal, and the events recorded on the non-issuing peer are listed and filtered from its view |
| Windows against Linux | native float code in the core, `usize`, library differences | a CI job that plays the same scenario on both and compares `trace.txt`. Needs the Windows build of `core`, see 11.4 |
| `HashMap` iteration in live-only paths | per-process hasher | audit `live.rs` and `host.rs`; the two-process localhost test catches what the audit misses |
| The live pacer writes `effectiveGameSpeed` from the clock | `live.rs` 57 to 77 | not run in multiplayer (3.3, item 6) |
| The presentation module shares memory with the logic | a presentation write into logic state would be per peer | the two-instance test with the presentation module loaded on both and scripted input |
| Fuel | a module that runs out ends the run | deterministic: it is a count of instructions |
| Event queue overflow | a playing run counts and drops, `specs/engine-core.md` 315 | the drop is of sim events, not state; confirm in the harness that `dropped` is not hashed |
| Different module builds | each player may have built their own | the build digest and the tick-0 hash |

**The experiment already run.** With the `core.exe` built in `C:\btm` and the retail data: Painted Desert, two
human slots, move orders for both, 900 ticks, once with `local_player 0` and once with 1, for game types 2 and 3.
Result: all 900 `tick` hashes differ between the two runs; a repeat of one run is byte-identical; the unit dump at
ticks 1, 300, 600 and 900 (positions, health, orders, weapon state) is equal but for bits 8 and 9 of `flags`,
which are set on the local player's unit; the three random words are equal at every phase of every tick. That is
encouraging and small: no shot was fired. It does not cover the feedback risks of the second row.

**The scenario set of milestone 0** must hold more than a walk: two human slots beside the stock computer
player (`controller ai` slots), combat with kills, and at least one match of three players with a defeat. A
viewer-dependent field that feeds the logic is reported and work stops; it is not masked.

**Coverage with the computer-player mod.** When the mod of section 7 is loaded, its memory window (base 65536,
131072 bytes) is state as well and is added to the sync hash.

**Fallback** if the mask proves unmanageable: a hash over a whitelist (the random words, each unit's type, owner,
position, health and order kinds, each player's resources, the projectiles and the features). It detects less,
later.

### 8.1 Milestone 0: what was found

**The logic reads the viewed player's state, so two peers that view different players do not stay in sync.**
This is the stop condition of the review. Nothing after milestone 0 has been built.

How it was measured. `netplay/tools/viewer_study.py` plays one scenario once for each `local_player`, with the
core's new debug aids on (`core/src/play/syncdiag.rs`: raw state dumps, per-section hashes and a file of sync
hashes, all off unless their environment variables are set), and compares. The scenarios are in
`netplay/scenarios/`; all use Painted Desert, game type 3, fixed starts and the core without the presentation
module.

Fields that differ by viewer:

| Field | In the judged hash | Seen in | What it is |
| --- | --- | --- | --- |
| `Game.localPlayer`, `Game.playerIndex` | yes | every run | who plays, who is viewed |
| `Player.displayTimer` of the viewed player | yes | every run | the engine's write of `specs/engine-play.md` 4.4 |
| `Unit.flags` bits 0x100 and 0x200 | yes | every run | on the viewed player's radar, on its sonar (`specs/los_radar.md` 390, 663 to 680) |
| `Unit.flags` bit 0x400 | yes | not seen; from the spec | jammed, for the viewed player (the same pass) |
| the lists of `SimGlobals.g_losUnitIndex` (section `los_radar_index`) | yes | every run, from tick 30 | each player's `visible` and `known` units; **read by the logic**, below |
| `PlayerInfo.flags_97` bit 0 | no | every run | the host flag of game type 3, set for the local slot |
| the top of the block and the addresses of later allocations | no (pointers hash as ids) | runs where the lists differ in length | the lists' storage |
| memory the hash does not walk: about 450 bytes at tick 1 and 1350 at tick 900 in the block, 20 to 36 bytes of module data | no | every run | not identified; the positions suggest the visibility map and the radar snapshot |

The diagnostic mask in `core/src/play/lockstep.rs` covers the first four rows. Under it:

| Scenario | Ticks | Viewers | Hashed sections that still differ | State of the units |
| --- | --- | --- | --- | --- |
| `walk` | 900 | 0, 1 | `los_radar_index` | equal |
| `combat` (tanks beside each commander, kills) | 3000 | 0, 1 | `los_radar_index` | equal |
| `ai` (two humans and the stock computer player) | 6000 | 0, 1 | `los_radar_index` | equal |
| `defeat3` (three humans, one defeated at tick 600) | 3000 | 0, 1, 2 | `los_radar_index` | equal; the defeated viewer's run ends at tick 600 |
| `combat` with `mapping 0`, `line_of_sight 0`, `los_type 0` or `2` | 3000 | 0, 1 | `los_radar_index`, or none with `mapping 0` and `line_of_sight 0` together | equal |
| `targ` (player 0 has a targeting facility and a long-range battery, enemy tanks in its range and out of its sight) | 1500 | 0, 1 | `units`, `players`, `features`, `orders`, `scripts`, the pass maps and others | **different** |
| `sight` (the same without the facility, `line_of_sight 0`) | 1500 | 0, 1 | `units`, `projectiles`, `orders`, `scripts` and others | **different** |

`targ` in plain terms: with player 0 as the viewer the three enemy tanks stand untouched at 1058 health at tick
1500. With player 1 as the viewer, player 0's battery has destroyed all three. Same match, same seeds, same
commands.

Why, from the specs (no module was changed or needs to be to see it):

1. **The `known` list.** `los_radar.UpdateSensorRadarAndCloak` sets the radar bit 0x100 of each unit for the
   viewed player only (`specs/los_radar.md` 663 to 680). `RefreshUnitIndex(p)` then puts on player *p*'s `known`
   list every enemy of *p* that has 0x100 (725 to 726), whoever the viewer is. `GetVisibleEnemiesInRadius` falls
   back on `known` when *p* has a finished, switched-on unit of a type with `flags1` bit 10 (394 to 395, 733 to
   735), and `targeting` and `orders` call it. So on the machine of another viewer, *p*'s units aim at what that
   viewer's radar shows. The viewer's own units always have 0x300 (pass 1), which is why player 0's battery
   fired on every tank when player 1 was the viewer.
2. **`seen`.** The visibility test *seen*(*L*, *P*) reads "the viewing player's bit, whoever *L* is" (426 to 427,
   the spec's Q8), and *visible* is *seen* whenever `Game.mapFlags` bit 1 is clear. `IsUnitVisibleToPlayer` and
   the `visible` list of every player are built on it. With `line_of_sight 0` that makes every player's units
   see with the viewer's eyes. With the default settings the test is *explored*, which is per player, and the
   runs above stayed equal.

Both are what one machine with one viewer does, and consistent there. They are not consistent between two
machines that view different players, which is what lockstep with a seat per machine is.

What I did not find, and cannot rule out: further reads of the viewed player's state. The scenarios are few and
short. `ai` imports `GetSeenUnitsInRadius`; a defeated local player's watch mode changes map flags
(`specs/players.md` 465); the block's addresses differ between peers, which is harmless only if no logic orders
anything by address.

**Rerun by the session that took the work over** (same day, a core rebuilt from `93415ea`, the base rebuilt
from `d4f34fa`). The single-player check passes on all six scenarios, with and without the presentation module,
and the table above is reproduced, with two additions from `defeat3` dumped at more ticks. Neither is explained:

- **The peer of the player being defeated diverges before its run ends.** Viewer 0 against viewer 2: from a tick
  between 460 and 480 the hashed section `players` differs. The fields are the running totals of players 0 and 1
  (`totalEnergyProduced`, `totalEnergyConsumed`, `totalMetalProduced`, `energyWasted`, `metalWasted`), and on
  viewer 2's run their values stop changing from then on. Viewer 2's run ends at tick 600. Viewer 0 against
  viewer 1 does not show it. So the local player's defeat changes shared state about 120 ticks before the run
  ends, and this is a read of the local player, not of the viewed player's radar or sight: option A as written
  does not cover it.
- **`explored` differs for a while.** At ticks 440 to 460 the hashed section `explored` differs, for viewer 0
  against 1 and against 2 alike, and is equal again by tick 540 (0 against 1: by 599). The table's "only
  `los_radar_index`" for `defeat3` holds at ticks 1, 599 and 3000, not throughout.

**Options**, none of which changes a judged module, and each of which is the owners' to choose:

- **A. The viewer follows the player whose logic runs.** In a multiplayer match the core makes *p* the viewed
  player around the calls that compute for *p*: it runs the sensor pass for *p* before `RefreshUnitIndex(p)`,
  and sets `Game.playerIndex` to the player argument around `IsUnitVisibleToPlayer` and the other los_radar
  slots that take a player, then puts the viewer's own state back. Every peer then computes each player's lists
  from that player's own radar and sight, which is also what that player's own machine would compute alone.
  Cost: the core must know every slot that reads the viewer (found so far: the sensor pass, `seen`); an extra
  sensor pass per player each 30 ticks; and it is host behaviour that no spec describes. Whether
  `Game.visibilityMask` holds every player's bit at all times I have not checked; A depends on it.
- **B. One canonical viewer in the logic, the display switched per peer.** Every peer runs the logic with the
  same viewed player, so the state is equal with no mask at all. For the frame, a peer captures the state,
  makes itself the viewer through the players module's own control and view events, fills the view, and
  restores the capture (`specs/engine-core.md` 4.6 guarantees a capture restores). Cost: a capture and restore
  of about 38 MB a frame unless narrowed, and an unfair match: every player's units would aim by the canonical
  viewer's radar and sight.
- **C. The model the modules were written for:** remote slots (type 3), each machine simulating its own units
  and the `network.*` events carried between machines. It needs the receiving side specified (which event each
  send becomes on the other machine), which is spec work from the original that this project's implementers
  must not do, and it is not lockstep.
- **D. Restrict the first version** to the default visibility settings and refuse the targeting facility. It
  leaves unknown reads in play and I do not recommend it.

My recommendation is A, tried first on `targ` and `sight` with the harness that now exists, and B only if A
cannot be closed. Either changes what milestone 1 delivers, so the decision comes before it.

The single-player check of 9.1 passes with these diagnostics in the core: for the six scenarios, with and
without the presentation module, `trace.txt` and `events.txt` are byte-identical to those of the core built from
`d4f34fa` (`netplay/tools/check_single_player.sh`).

### 8.2 The fix: the viewer follows the player, with nobody viewing in between

The user chose option A on 2026-12-17. It is built in `core/src/play/viewer.rs` and is off unless it is turned
on (a multiplayer match will turn it on; the study turns it on with `CORE_VIEWER=follow`). No module is
changed. The hooks in the existing core are the start and the end of `tick::logic`, the one place every slot
call passes (`machine::invoke`) and the one place every effect is published (`machine::publish`).

**What it does.** While it is on, the logic of a tick never runs under the machine's own player:

1. **Between turns nobody views and nobody is local.** At the start of the tick's logic `Game.playerIndex` and
   `Game.localPlayer` become 10. `Game` holds an eleventh player record after the ten, which the load sets up
   as a neutral player: index 10, a name, its own `PlayerInfo`, allied with itself alone, not active, no units.
   It is the same in a single-player run, on every machine and through a match (compared in the study's
   dumps), and the modules already treat index 10 as "no player" (`lastAttackerSlot` 10, the tests "index not
   10"). So a read of the viewed or the local player's record reads a real record, the same everywhere. No
   sight sets bit 10 of the visibility mask, no unit belongs to player 10, and no player's turn is the local
   player's turn.
2. **In the players pass each player is viewed in its own turn.** From `ai.UpdateSquads(p)`, the first call of
   player *p*'s turn that names *p*, to the end of that turn, `Game.playerIndex` is *p*. The module's own pass
   then does for every player what it does for the viewed one: `RefreshUnitIndex(p)` builds *p*'s lists from
   *p*'s bits, the line of sight of *p*'s units marks the map for *p*, and the 30-tick update runs
   `UpdateSensorRadarAndCloak` for *p*. The two radar snapshots (`RecordRadarUnits`, `RecordRadarMapped`) are
   for the display, so they are made only in the turn of the machine's own player; for another player the
   core makes the one state write `RecordRadarMapped` would make (it clears the map-changed flag).
3. **A call that names a player is answered for that player.** Around `los_radar.IsUnitVisibleToPlayer`,
   `los_radar.IsPointVisible` and `map.CanBuildAt` the viewed player is the player passed, and around
   `orders.GetOrderType` the player of the unit asked about. These are the reads of `specs/los_radar.md` Q8,
   `specs/map.md` Q7 and `specs/orders.md` Q13.
4. **Each player has its own radar, sonar and jammed bits.** The core keeps bits 8 to 10 of `Unit.flags` for
   every viewer and unit, and puts a viewer's bits into the units while that viewer is viewed. A unit that is
   made gets, for every viewer, what its making gives the viewed player (bit 9 for its owner). What the load
   left in the units is dropped at the first tick, because it was computed for the machine's own player.
5. **A unit that dies leaves its own player an eyeball.** units publishes one only for the viewed player's
   unit (`specs/units.md`, Death, step 1), and los_radar gives it to the viewed player (Q4). When a unit of
   another player dies the core publishes the same event with the owner viewed.
6. **A script's effect is made whoever looks.** scripts asks whether the viewed player sees the unit before it
   poses the model and records an effect (`specs/scripts.md` 708). The core answers yes, so the model state is
   the same on every machine. The display gets effects of units it would not have been given.
7. **After the tick the machine's own player is put back,** with its bits, for the display and for whatever
   runs between two ticks. The core then makes the `displayTimer` write of `specs/engine-play.md` 4.4 for it,
   which the tick made for nobody.

**How this differs from option A as 8.1 words it.** 8.1 said the real viewer is restored after each call. It
cannot be: units, weapons, features and players read the viewed and the local player in the middle of their own
passes, where the core has no call to hang a switch on (the list is below). Whatever is in memory there must be
the same on every machine, so it is nobody. The effect on each of those reads:

| Read, in the middle of a module's pass | With nobody viewing or local |
| --- | --- |
| units, Death: an eyeball when the owner is viewed | never from the module; the core's rule 5 gives every owner one |
| units, a unit's making: bit 9 when the owner is viewed | never; rule 4 keeps the bit per viewer |
| units, the credit of a kill of type 3: `players[localPlayer].shareVision` | player 10 shares vision with nobody: the loss is always counted |
| units and weapons: `SIM_EVENT_CD_ACTIVITY` when the killer, attacker or victim is local | never recorded (a display event) |
| players, `UpdatePlayerBody`: victory, defeat, the respawn and watch mode of the local player | never run. **Nothing in the logic ends the match or puts a defeated player in watch mode**; the lockstep layer must (below) |
| players, the pass: the radar passes "when *p* is the viewed player" | every player, by rule 2 |
| features, a hit in game type 3: refused unless the viewed player's `PlayerInfo.host` is set | player 10 has no host bit, so **in game type 3 no weapon would damage a feature**. A multiplayer match therefore uses game type 2 |
| the engine's `displayTimer` write | made for the seat after the tick (rule 7) |

**Game type.** Question 2 of 11.2 is settled by the row above: 2. It is also the type every recording of the
modules has. The check runs four scenarios with type 3 as well, and they stay in sync, but features are not
damaged there.

**What the later milestones must now do.**

- **End of the match and defeat** (milestones 1 and 4). The logic no longer sets `endGameFlags` or
  `endGameVictory` for anyone, and a defeated player's machine keeps computing the match (in 8.1 it ended at
  tick 600; now all three peers of `defeat3` run to tick 3000 in sync). The lockstep layer decides from the
  shared state who is out and when the match is over, on every peer alike, and tells the display.
- **Commands** (milestone 1). A command is delivered inside the same regime, with its issuer as the viewed and
  the local player for the delivery, as `cmds::order` does for a scripted order. Then a handler that reads
  either sees what it would see on the issuer's own machine. In the study the scripted spawns and orders still
  run between two ticks under the seat; no difference came of it, but milestone 1 moves them.
- **The display** (milestone 4). It runs with the seat put back, so it draws the seat's fog, radar and
  resources. It loses the events of the fourth row and the end-of-match events, and it gets every script
  effect. Whether the presentation module needs more of the seat's state than rule 7 restores is to be seen
  with a window.
- **The sync hash** is computed after the seat is back, so it still masks the three things that are the
  seat's: `localPlayer`, `playerIndex`, each player's `displayTimer`, and bits 8 to 10 of each unit's `flags`.
  Nothing else differed. `los_radar_index` is in the hash and is now equal.

**The audit of the 13 command kinds** (from their payload layouts in `core/src/play/routes_gen.rs` and the
module specs; not yet a test, which is milestone 1's): eleven name their units or players in the payload and
need nothing of the machine: the two group orders (the issuer's first unit and a unit set), `ORDERS_CANCEL`,
`ORDERS_QUEUE_BUILD`, `AI_SET_SQUAD`, `UNITS_FORGET_ATTACKER` (a unit each), `LOS_RADAR_SHARE_MAP` and
`PLAYERS_TRANSFER` (from, to), `PLAYERS_GIVE_UNIT`, `PLAYERS_SET_STORE` and `PLAYERS_SET_WATCHING` (a player).
`PLAYERS_LEAVE_GAME` and `PLAYERS_COMPACT_RANKS` name nobody: the first is translated to `Leave` (4.6), the
second acts on every player. `PLAYERS_SET_STORE` sets a player's resources and `PLAYERS_GIVE_UNIT` moves a
unit to a player: command validation (section 6) must hold both to what a player may do to itself. The study's
scripted orders exercise the group order (move, attack, cloak) and the group build for a player who is not
local.

**The check.** `netplay/tools/viewer_check.py` plays each scenario of `netplay/scenarios` once for each human
player as the local one and requires the sync hash to be equal at every tick. The scenarios: `walk`, `combat`,
`targ`, `sight`, `radar` (radar towers, targeting facilities and batteries on both sides), `jam` (jammers),
`cloak` (cloaked commanders, decloaked by enemy tanks), `build` (a group build, the build test for a player,
new units), `sea` (the sea raised over the land, for the sonar bit and the test of a unit under water), `ai`,
`allies` (two allied humans and a computer player), `defeat3`, `ai4` (two idle humans and two computer
players, 18000 ticks), `aiduel` (27000 ticks). The variants: every setting of `mapping`, `line_of_sight` and
`los_type` on six scenarios (48 cases), `commander_death` 0 to 2, game type 3, three other seed pairs, and five
scenarios with the presentation module loaded.

**Result** (2026-12-17, the core of this commit, Windows): all 86 cases pass. In every case the sync hash is
equal at every tick for every pair of local players, and every run reaches its last tick, the three peers of
`defeat3` included. The single-player check of 9.1 passes with the viewer handling in the core and off: for
the 14 scenarios, with and without the presentation module, `trace.txt` and `events.txt` are byte-identical to
those of a core built from `d4f34fa` (56 comparisons).

Two things the check found on the way, both fixed: with `mapping` and `line_of_sight` both off the peers
differed from tick 30 to tick 59, because the bits the load leaves in the units are the machine's own (rule 4
now drops them); and a scripted order that names a unit which has died ends a run with no trace, which the
single-player check used to report as a difference and now reports as a run that did not happen.

One comparison with a single machine: `combat` under this handling against the same scenario played plainly
with player 0 local. Over 3000 ticks, dumped every 20, the only hashed sections that differ are
`los_radar_index` (player 1's `known` list is now built from player 1's radar) and, from the first death,
`explored` (rule 5's eyeballs). The units are equal throughout. So for that match the handling changes
nothing a player on its own machine would have had.

Not measured: what the handling costs in time.

**What the check does not cover.** A map with real water (the sea is raised instead); more than three human
players; shared mapping and shared radar switched during a match; a saved game; the presentation module with
input (the headless runs give it none); a match of hours. The check finds a difference only where a scenario
reaches it, as 8.1 said of the study. What is different now is that the logic has no access to the machine's
own player while a tick runs, so a read the scenarios never reach still gets the same answer on every machine;
what remains per machine is what runs between two ticks, and the display.

## 9. Testing

### 9.1 Single player is unchanged

For a fixed list of scenarios, `trace.txt` and `events.txt` of `core play` built from the branch are compared
byte for byte with those of `main`. Run before every commit that touches `core/`. The core gate's groups are run
as before.

### 9.2 Unit tests (`btm-net`, no sockets)

- Invite code: round trip, every single-character slip refused, look-alikes, wrong version, private and
  unsendable addresses.
- STUN codec against hand-made messages and the published test vector of RFC 5769; every prefix and every
  flipped bit of a response parsed without a panic.
- Packet codec: round trip of every type; truncated, oversized and random input; wrong tag; replayed number.
- Reliability over a simulated link with a seeded generator: loss up to 30%, delay, jitter, duplication and
  reordering. The assertion: every command and bundle is delivered exactly once, in order.
- Sequencer: with three simulated peers, every peer gets the same bundles; a late command lands in a later
  bundle on all; the bounds of 4.4 hold; a drop appears at one tick on all.
- Command validation: for each kind, a valid payload passes and each forged field is refused.
- A fuzz target for the datagram parser (`cargo fuzz`, not in CI).

### 9.3 Core tests (no sockets)

- Two `Machine`s in one process, `local_player` 0 and 1, fed the same bundles through an in-memory `Lockstep`:
  equal sync hashes at every tick, over the scenarios of milestone 0.
- Record and replay: a command log recorded from one run replays in `core play` to the same sync hashes.
- A deliberately injected difference (one byte of state poked on one peer) is detected at the next hash tick
  and names that tick.

### 9.4 Processes on localhost

`btm-netplay` instances on 127.0.0.1, headless, each given the same scenario and originating only the `order`
lines of its own slot:

- two and three instances, 3000 ticks, with moves, builds and combat: the sync hash files are identical, and
  equal to an offline replay of the host's command log;
- the same through a small UDP proxy in the test that adds loss, delay and reordering;
- kill one guest mid-match: the host drops it at one tick and the other two stay in sync;
- start one guest with a different module binary: refused at `Hello`; with the override, caught at tick 0;
- a third process sending garbage and replayed packets to the host's port: no effect on the match;
- a fake STUN server on loopback: the host makes a code from its answer, two servers that disagree set the flag.

No test contacts a real STUN server or any host that is not loopback.

### 9.5 Real networks (manual)

Needs two connections and two people; a checklist in the repository, results recorded by hand:

1. same LAN, `--lan`;
2. home router to home router (different providers), reply code not needed and needed;
3. host with a forwarded port, guest on a mobile carrier;
4. host on a mobile carrier (expected to fail or need the reply code; record which);
5. three players, one of them on mobile;
6. a 30-minute match, watching for stalls and a mapping that expires;
7. Windows against Linux.

For each: the stage reached, the log lines of both ends, and whether the two-server comparison called the router
right.

### 9.6 Milestone 1: what was built and what it shows

In `core/src/play/lockstep_hook.rs`, with one hook in `cmds.rs` (a scripted order can be captured and not
published), one in `run.rs` (the headless modes below) and `viewer::as_player`:

- **The hook.** `Lockstep` as in 3.1, with `submit` taking the command with its slot. `Cmd` is a `Send`
  payload, `Pause`, `Speed` or `Leave`, with the wire form of 4.3.
- **Validation** (`validate`), as section 6 lists it, a pure function of the payload, the slot and the players'
  unit ranges. Two kinds are refused outright: `PLAYERS_SET_STORE`, which sets a player's resources to any
  amount and which the interface sends only for a debug key, and `PLAYERS_LEAVE_GAME`, which the peer that
  gives it turns into `Leave`.
- **Delivery** (`apply`). A payload that passes is delivered through `iface_cmds::deliver`, between two ticks,
  with its issuer as the viewed and the local player (8.2). `Leave` publishes `PLAYERS_KILL_UNITS` for the
  slot. `Speed` writes both game speeds. `Pause` changes nothing in the match: the loop that owns the clock
  acts on it (milestone 4).
- **The record** (4.8): a file of lines (`btmrec 1`), the scenario text without its `local_player` line, each
  delivered command and each sync hash, written as the match goes.
- **Two hooks with no network:** `Local` delivers a command a fixed number of ticks after it was given, in the
  order of slots, and writes the record; `Replay` plays a record and compares every sync hash.
- **A headless match under a hook** (`play_headless`): the test-mode loop, with the scripted `order` lines of
  the players it speaks for given to the hook as commands. `spawn` and `console` lines are the scenario's
  fixtures and are applied on every peer. An order that cannot be given when its tick comes (its unit has
  died) is not given, instead of ending the run. `core play` reaches it with `CORE_LOCKSTEP=record:FILE` or
  `replay:FILE` (an environment variable and not a flag, to leave `parse_args` alone for the other line of
  work). Milestone 3's `btm-netplay` calls the same function with a hook that speaks to the network.

**What `netplay/tools/lockstep_check.py` shows** (2026-12-17, 58 checks over the 14 scenarios, all pass):

- A match recorded as player 0 with a delay of 2 replays as every human player with every sync hash equal to
  the record's (101 hashes for a 3000-tick match; three players in `defeat3`). Two peers that are fed the
  same commands stay in sync, and a recorded match replays.
- With a delay of 0, the sync hash of **every tick** equals that of the same scenario with its orders applied
  as scripted lines. So a command that travels as a payload and is validated and delivered for its issuer does
  what the order did. This covers the group order (move, attack, cloak) and the group build; the other kinds
  have unit tests of their validation and no match that uses them yet.
- One byte of the state changed after tick 1000 of a replay is reported as a desync at tick 1020, the next
  hash tick.

Seven unit tests cover validation (each kind accepted, each forged field refused), the wire form (round trip,
every truncation refused), the record's parser and the delay and ordering of `Local`. The single-player check
of 9.1 and the viewer check of 8.2 pass on the same binary.

**Not done in milestone 1:**

- **`live::run_match`,** the windowed loop of 3.3. It cannot be exercised without a window and a second
  player, and nothing before milestone 4 needs it. It moves there, with pause and the end of the match (8.2).
- **A test of each of the 13 kinds in a match.** The scripted orders produce two of them, the group order and
  the group build.
- **Scripted orders are captured under the machine's own player** (the capture builds the payload from the
  current state, as an interface would). Their delivery is under the issuer.

### 9.7 Milestone 2: the transport crate

`net/` is the crate `btm-net`. It depends on `blake3` and on nothing of the core, opens no socket and reads no
clock: a session is given the datagrams that arrived and the time, and says which to send.

| File | What |
| --- | --- |
| `mac.rs` | the key of a `Hello` (from the secret), the key of each direction of a link (the secret, both nonces, the direction), the 8-byte tag |
| `packet.rs` | the frame of 4.3, and the window that takes a packet number once |
| `msg.rs` | the bodies of `Input`, `Bundles`, `State`, `Verdict`, `Ping` and `Pong`, each decoder with its bounds |
| `reliable.rs` | items numbered, resent until acknowledged, taken once and in order |
| `sequencer.rs` | the host's bundle of each tick |
| `session.rs` | `Host` and `Guest`: links, acknowledgements, the stall and the drop of 4.5, the comparison of sync hashes of 4.7 |

`Hello`, `Welcome`, `Lobby`, `Ready`, `Start` and `Loaded` have their type numbers and no bodies yet: the join
is milestone 3's and the lobby milestone 4's. The invite code and STUN are milestone 5's.

**Three things that differ from sections 4 and 6, each found while building it:**

- **A bundle is held to 1000 bytes** as well as to 64 commands of a slot, so that any bundle fits one
  datagram (ten players with 64 group orders each would be 74 KB, which no packet could carry). The room is
  given a command at a time in turn, so a player who floods delays its own commands and not the others'. What
  does not fit goes to the next tick.
- **A link follows a peer to a new address only on the newest packet of the link,** not on any valid one as
  5.4 item 7 said. A packet that was captured and never arrived is still valid when a stranger sends it; with
  the first rule that turned the link towards the stranger. A test now holds this.
- **A packet sent again by a stranger can be taken, once,** when the original never arrived: it is the peer's
  own packet, late. It carries only what the peer's next packet carries anyway, so a command can arrive sooner
  through it and nothing else changes. Section 6 said a replay does nothing; this is the exact statement.

**The 18 tests** (`cargo test` in `net/`, all pass; none opens a socket):

- keys differ by secret, nonce and direction; a tag is refused when the data, the key or its length is wrong;
- a packet of every type round trips; every single flipped bit, every prefix and one byte more are refused,
  as are a wrong key, magic, version and type and an oversized datagram;
- a packet number is taken once, out of order within 64, and not below that;
- 20000 random inputs are no packet and make no decoder fail;
- every body round trips, no cut body is taken, a run of 900 empty bundles costs four bytes, and each bound of
  a decoder holds;
- the sequencer: order by slot and then by each player's own order, a late command in a later bundle, the
  host's own commands held back, the bounds, the shared room, a leave once and after what the player gave;
- **a match of three peers over a simulated link,** with a seeded generator: 5% to 30% of datagrams lost, 10%
  doubled, 20 to 140 ms on the way (so they reorder), six seeds, 20 seconds each. Every peer plays the same
  bundles tick for tick, and every command given is delivered exactly once, each player's in its own order;
- a guest that stops is dropped once, and its leave is in one bundle on the host and on the guest that stayed;
- a guest whose sync hash is wrong from tick 100 is named at tick 120, the next hash tick, and both guests
  are told that tick;
- a stranger who sends noise, forged packets with a known link id, and captured packets, 36000 in all: the
  peers still play the same bundles and every command is delivered once;
- a guest's limit of 256 waiting commands, and the host stalling at 90 ticks.

### 9.8 Milestone 3: peers on localhost

`netplay/` is the crate `btm-netplay`, a headless peer: the core's headless match (9.6) under a hook that
speaks `btm-net` over one UDP socket. A network thread owns the socket, hands each datagram to the session and
sends what the session says; the match's thread talks to the session through the hook. Each peer is given the
same scenario and gives only the scripted orders of its own slot.

```
btm-netplay --game DIR --out DIR --slot N --secret HEX --host --players N [--port P] scenario.txt
btm-netplay --game DIR --out DIR --slot N --secret HEX --join 127.0.0.1:PORT scenario.txt
btm-netplay --game DIR --out DIR --replay FILE [--slot N]
```

- **This milestone speaks to this machine only.** The socket is bound to 127.0.0.1 and `--join` refuses an
  address that is not loopback. The secret is given as hex in the place of the invite code, which is
  milestone 5's, as are STUN and other machines' addresses.
- **The join** (`net/src/join.rs`): a guest sends `Hello` (its nonce, the slot it asks for, the hash of the
  scenario text it was given, a name) every 250 ms for 20 s, tagged with the secret's key. The host answers
  `Welcome` with its nonce, the link id, the delay and the hash interval, or a refusal with its reason; a
  datagram not tagged with the secret gets no answer. The clock starts when every player has joined. The
  lobby, the digests of the build and the data, `Start`, `Ready` and `Loaded` are milestone 4's; until then
  the hash of the scenario text stands for the match configuration, and the sync hash of tick 1 is the first
  comparison.
- **The record** is written by default, to `<out>/replays/match-<UTC date and time>-slot<p>.btmrec`.
  `--replay FILE` plays one with no network.
- **A desync** stops the peer and writes `<out>/desync-<tick>-slot<p>/`: the hash of each section, the state
  block, and the tick the dump is of. The record is beside it.
- In the core, a program can install its hook for the next headless match
  (`lockstep_hook::install`), and the hook can report a desync.

**What `netplay/tools/netplay_check.py` shows** (2026-12-17, 41 checks, all pass; every socket on loopback):

| Case | What happened |
| --- | --- |
| two peers, `combat`, `build`, `radar` | both reach the last tick; the guest's record (every delivered command, every sync hash) is the host's; the host's record replays offline as the other player with every hash equal |
| three peers, `defeat3` | the same, with three records equal |
| through a proxy that loses 20% of datagrams, doubles 5% and delays each by up to 60 ms | the same; 1072 datagrams were lost on the way |
| a stranger sending noise to the host's port, 10302 datagrams | the same match; the host counted 9525 refused. The count leaves out noise that has the type byte of a `Hello` or a `Ready`, which the join refuses without counting, and what arrives after the match has ended |
| one of three peers killed two seconds in | the host drops it after its 1.5 s of silence; the two that stay reach the last tick with one record, in which the killed peer leaves at one tick |
| one byte of a guest's state changed after tick 500 | both peers stop, both name tick 510, both write a dump |
| a guest given another scenario; a guest with another secret | the first is refused with the reason; the second gets no answer and gives up after 20 s; the host goes on waiting |

Left of 9.4 for later milestones: a guest with a different module binary (needs the build digest, milestone 4)
and the fake STUN server (milestone 5).

**Seen while testing, not a fault:** at 5 ms a tick, the pace the check uses, the host's clock runs ahead of
its own match, so a scripted order of tick 40 is delivered some hundreds of ticks later. At the real 33 ms a
tick the match keeps up with the clock. And the two dumps of a desync are of different ticks (each peer dumps
where it is when it learns), so their section lists differ in more than the byte that was changed; 4.7 says
so already.

### 9.9 Report after milestone 3

**What exists.** Commands travel between processes and every process computes the same match. In order:

| Milestone | What | Shown by |
| --- | --- | --- |
| 0 | the viewer handling (8.2), the sync hash | `viewer_check.py`: 86 cases |
| 1 | the lockstep hook, validation, delivery, the record and its replay (9.6) | `lockstep_check.py`: 58 checks; 7 unit tests |
| 2 | the transport crate (9.7) | 19 unit tests, with a simulated lossy link |
| 3 | headless peers over UDP on localhost (9.8) | `netplay_check.py`: 41 checks |

Single-player runs are byte-identical to `main`'s on 14 scenarios, with and without the presentation module
(`check_single_player.sh`, 56 comparisons), checked again at each of these milestones.

**What differs from the plan as it was approved,** each recorded where it is described: nobody is viewed or
local while a tick runs, and game type 2 (8.2); the logic no longer ends a match (8.2); a bundle is held to
1000 bytes, a link follows only the newest packet, and what a replayed packet can do (9.7); `live::run_match`
moved to milestone 4 (9.6); the headless modes of `core play` are chosen by an environment variable (9.6).

**What milestone 4 needs** (two people playing on a LAN in the window):

1. `live::run_match`: the windowed loop of 3.3 under the hook, with the seat put back for each frame (8.2).
   This is the first time the presentation module runs with input in a match between people, so it is where
   8.2's open point about the display is settled.
2. The end of the match and a player's defeat, decided by the lockstep layer from the shared state (8.2), and
   what a defeated player sees.
3. Pause and speed through the hook (4.9); `PLAYERS_LEAVE_GAME` translated to `Leave` (4.6).
4. The lobby on the terminal, the match configuration built by the host and sent in `Start`, `Ready` and
   `Loaded` with the sync hash of tick 0, and the digests of the build and the data (section 7).
5. `--host --lan` and `--join` in `btm-playtest`, bound to a LAN address. It is the first code that speaks to
   another machine, so the privacy rules of the handoff apply from here.
6. A test of each of the 13 command kinds in a match (9.6).

It needs a window and, for its last step, two people on one network; the rest can be built and tested headless.

**What milestone 5 needs:** the invite code, STUN, the punch and the reply code. Its codecs can be built and
tested here against a fake STUN server on loopback. Whether a real router lets the packets through can only be
found by people on real networks, with the checklist of 9.5.

### 9.10 Milestones 4 and 5: what one machine could build (2026-12-17)

Built and checked on this machine, with every socket on loopback or on this machine's own address:

- **The end of a match and a player's defeat** (8.2's first open point), in `lockstep_hook::standing`. By the
  players module's own rule for a skirmish (`specs/players.md`, "Checks", game type 2): a player is out when it
  has no unit left after having had one, and the match is over when no two players still in are enemies. A
  commander's death takes its player's units with it when `commander_death` says so; that is the units
  module's, and shows here as a player with no unit. `commander_death` 2, the respawn, is the local player's
  logic in the players module and does not run (8.2): a match between people cannot use it yet. With
  `--to-end` (`CORE_LOCKSTEP_END=1`) the match stops at the tick it is decided, the same on every peer, after
  comparing that tick's hash. Scenario `duel`: the record and its replay as either player stop after tick 639
  with slot 0 still in; two processes over UDP stop after one tick with one record.
- **Every kind a player can send, in a match** (9.6's open point). `lockstep_check.py` `kinds`: a hand-made
  record gives each of the 13 kinds, a speed and a leave, for both players of `combat`. Replayed as either
  player, the sync hash is equal at every one of 1260 ticks; the three payloads no player may send (a store
  set, a leave as a payload, a cancel of the other player's unit) are refused on both, and nothing else is.
  A refused command is now said on stderr with its reason.
- **The sync hash of tick 0** is sent before the first tick. The host starts its clock when every guest has
  joined and has sent that hash, so a match that loaded differently is reported before anyone plays (section 7).
- **The invite code** (`net/src/invite.rs`, 5.2): 20 bytes in Crockford's base32 behind `BTM-`. Tests: it round
  trips in the forms a person types (case, dashes, spaces, `O`, `I`, `L`, no prefix); every one of the 992
  single-character slips and every swap of two neighbours is refused; another version, an unsendable address
  and a private flag that does not match the address are refused.
- **The STUN client's codec** (`net/src/stun.rs`, 5.3): the 20-byte Binding request and the reading of a
  response, checked against the response RFC 5769 publishes (section 2.2: 192.0.2.1, port 32853). Every
  prefix, every flipped bit and 20000 random bodies are read without a failure.
- **`btm-netplay` by invite code.** The host prints a code and needs one of `--lan` (this machine's address
  on its network, found without sending anything), `--advertise IP`, or STUN servers. Before the first STUN
  request it prints which servers it will ask and that they will see the machine's public address; `--stun`
  names others and `--no-stun` asks none. A guest needs only `--join CODE`: the host gives it its slot and
  sends it the match's text, which the guest checks against the hash the welcome named. `--join` with no
  value asks for the code on the terminal.
- **`netplay_check.py`, 61 checks, all pass.** New cases: a guest given only the code; a host with `--lan`
  and a guest that joins by that code (both on this machine, so nothing leaves it); a host that learns its
  address from two fake STUN servers on loopback, says so first, and makes its code of what they report; two
  servers that report different ports ("this router maps per destination"); a server that does not answer
  (four requests, then "no STUN server answered"); `--no-stun` with no address to give.

**I have never run `btm-netplay` against a real STUN server,** and no test does. The two default servers of
5.3 are in the program and are asked only when a host is started with none of `--lan`, `--advertise`,
`--stun` and `--no-stun`.

**Not built yet,** in the order I would take them:

1. ~~The reply code and the punch (5.4, steps 4 and 5)~~: built, 9.11. ~~The STUN keepalive~~: 9.13.
2. ~~Pause and speed (4.9)~~: built, 9.11.
3. ~~The digests of the build and the data in the join (section 7)~~: built, 9.11.
4. ~~`live::run_match` and `--host`, `--join` in `btm-playtest`~~: built the same evening, 9.11.
5. A lobby on the terminal (5.1): today the host starts when `--players` peers have joined and loaded.

**For two machines on one network,** what can be run as it stands: `btm-netplay --host --lan scenario.txt` on
one, `btm-netplay --join` with the code on the other. Both need the game's data and the same build. Windows
may ask whether the program may receive on the network when the host starts; it must be allowed on private
networks.

### 9.11 The windowed loop (2026-12-17, evening)

Taken before the reply code and the pause, out of the order 9.10 gave, because it is what two machines need
to be worth trying.

- **`live::run_match`** (`core/src/play/live.rs`), the loop of 3.3: no menus; the machine, the setup and the
  load in the order of a test-mode run of a scenario with no menus, then frames at 30 a second. Each frame it
  asks the hook for the next ticks' commands, at most five, delivers them and runs the ticks; what the player
  asks in the frame (`Sess::apply_requests`, which a session now hands to the hook when it is a match between
  people) is submitted and comes back in a later tick. The tick's logic runs with nobody viewed and the frame
  with the machine's own player (8.2). It does not stop while the window has no focus. While the others join
  and load it draws frames with no view, so the window lives and can be closed.
- **The end:** when the lockstep layer finds the match decided (9.10) the core sets the end flags for this
  machine's player, after the last hash, and gives the display the end as a single-player match does. Closing
  the window ends that peer; the host then waits its 15 seconds and drops it.
- **A console line is not carried.** `PLAYERS_LEAVE_GAME` becomes `Leave`.
- **Pause** (4.9, simpler than planned). A player's pause request is not put in a bundle: the host acts on it
  when it arrives, its own or a guest's, and each request turns the pause over, so any player may pause and
  any player may let the match go on. While it is paused the host closes no tick; the guests simply get no
  bundle. No pause state travels in `State` packets, and a guest's display is not told the match is paused: it
  sees the match stand still. A test of the transport holds that a pause is in no bundle.
- **Speed.** A speed command is delivered in a bundle (both speeds are written, 9.6) and the host's clock
  follows it: a tick every 33 ms at speed 10, in proportion otherwise. The clock following is not tested: I
  did not find the key that makes the presentation module ask for a speed.
- **`btm-netplay` is a library and a program.** The network side (the socket, the join, the hook) is the
  library; `btm-playtest` uses it.
- **`btm-playtest --host` and `--join`:**

```
btm-playtest --game DIR --host --map "Painted Desert" [--players N] [--sides ARM,CORE] [--commander-death 0|1] --lan
btm-playtest --game DIR --join            (asks for the code)
```

  `--host --scenario FILE` takes a scenario file in the place of `--map`. The host needs one of `--lan`,
  `--advertise IP`, `--stun HOST:PORT` or `--no-stun`, as `btm-netplay` does. The record and a desync's dump go
  to `--net-out DIR` (default `./btm-net`).

**`netplay/tools/playtest_check.py`** runs it with no window: two `btm-playtest --headless` processes on
loopback, host and guest by invite code, the presentation module loaded on both, a computer player in the
match, and a script of mouse input in which each player selects its commander and orders it to move. All seven
checks pass: both run their frames; a command of each slot is in the record, so each player's click became an
order that reached both machines; the two records are equal as far as both go (25 sync hashes); each drew its
match (a screenshot shows the guest's commander selected, its build menu, and the ground it uncovered on the
way); the guest's pause key pauses the host's clock and a second press lets it go on; and the host's record replays in the headless core, with no presentation module, as the other player,
with every sync hash equal. So the windowed loop computes the match the headless loop computes, and the
presentation module with input does not disturb the shared state (8's row on the module's shared memory).

- **The reply code and the punch** (5.4, steps 4 and 5). A guest that has no welcome after 5 seconds, and
  whose host is not on a private address, says which STUN servers it is about to ask, asks them for its own
  address from outside, and shows a reply code: that address with the session's secret, and a line that says
  so. It goes on sending its hello, for 60 seconds in all. The host reads its terminal: a reply code of its
  session makes it send a `Punch` towards that address every 250 ms for 20 seconds; a line that is no code,
  or a code of another session, is said to be so. `netplay_check.py` `punch`, on loopback: a host that hears
  no hello (a test knob, in the place of a router that lets nothing in) welcomes nobody; the guest asks a fake
  STUN server and shows its reply code; typed into the host, the host punches, the guest sees the punch, and
  the match is played with one record. **Whether this opens a real router is not known:** the test shows the
  two programs do their parts, not what a router does. That is the manual checklist of 9.5.

- **The digests** (section 7). A guest's hello carries the digest of its build (the join's protocol and the
  hash of each built-in module binary) and of its game data. A host whose data digest differs refuses with
  the reason; `BTM_NET_ALLOW_MISMATCH=1` on the host takes the guest all the same. Another build is a warning,
  not a refusal: the host takes the guest and says so in its terminal and its room, and the sync hash of tick 0
  still stops a match that loaded differently. **The data digest is weaker than section 7 planned:** it is the names and sizes of the archives in the
  game directory, not their contents, which are gigabytes to hash. It is there to give a reason early; what
  proves two machines loaded one match is the sync hash of tick 0, compared before the first tick. The check
  makes a guest's digest another with a test knob, since two different builds are not at hand: both refusals
  are given with their reason, and with the override the match is played.
- **The real window.** Two `btm-playtest` windows on this machine, host and guest on loopback, ran a match of
  two people for 25 seconds at the real pace of 33 ms a tick: 450 ticks, 17 sync hashes, equal on both. Nobody
  sat at them.

**`netplay_check.py` now has 70 checks and `playtest_check.py` 7.**

**Not yet seen by a person.** Nobody has played this in a window. What a person will find that a script cannot:
whether the display is right in every panel when the tick ran with nobody viewed (8.2), how an input delay of
two ticks and more feels, and what the end of a match looks like.

### 9.12 Trying it on two machines of one network

Each machine needs the game's data and `btm-playtest` of the same commit (the module binaries are inside the
program; a different build is refused at the join with that reason).

```
host:   btm-playtest --game "<game data>" --host --map "Painted Desert" --lan
guest:  btm-playtest --game "<game data>" --join
```

The host prints an invite code of 43 characters; the guest is asked for it. The match starts when the guest
has joined and loaded: each window then shows its own commander. Windows may ask, when the host starts,
whether the program may receive on the network: it must be allowed for private networks, or the guest's
hello never arrives and the guest gives up after 20 seconds with "no answer from the host's address".

What to look at, and what each machine leaves in `./btm-net`:

- `replays/match-<date>-slot<p>.btmrec`, the record. If both players close their windows, the two records
  should be equal as far as both go; `btm-netplay --game DIR --out DIR --replay FILE` plays one headless and
  checks every sync hash.
- A desync stops both machines and leaves `desync-<tick>-slot<p>/` on each. Keep both directories and both
  records: they are what finds the cause.
- The terminal of the host says who joined, when the match starts, a pause, a dropped guest.

Known before anyone has tried: the pause key pauses for everyone and the other player is not told why the
match stands still; a console line and chat are not carried; closing a window does not tell the other machine
at once (the host waits 15 seconds); the match's end is decided by the lockstep layer and what the display
shows of it has not been seen; `--commander-death` is 0 or 1.

### 9.13 A second round on one machine (2026-12-17, night)

**Windows against Linux** (8's row, 11.5). The core of this branch built for Linux (in WSL, Ubuntu, the same
Rust 1.100.1) against the core built on Windows, 42 comparisons, all equal:

- 14 records of matches made by the Windows core (`lockstep_check.py`'s, with every player's orders as
  commands) replayed by the Linux core as the other player: every sync hash is the record's. The longest is
  27000 ticks, 902 hashes.
- The same 14 scenarios played plainly: `trace.txt` and `events.txt` of the Linux core are byte for byte those
  of the Windows core (the line that names the scenario's path aside).

So a Windows machine and a Linux machine compute the same match. Not done: a match between the two over a
network, and a CI job that repeats this.

**The crash of 11.4 did not come back.** 48 "killed peer" matches of three processes each, six at a time, beside
the full viewer check and the lockstep check: no process died of a fault. The network programs now say, if one
does, the fault, its address, the address touched and the thread (`install_crash_report`). The run did find
two things:

- **A host waited for ever for a guest that was dropped before the match began.** Under that load a guest was
  silent for the test's 1.5 seconds while it loaded, was dropped, and the host went on waiting for its "loaded".
  Now a guest that goes before the first tick frees its slot: the host says so and waits for another, and no
  `Leave` is put in a bundle for it.
- The machine ran out of memory at that load, I believe (some thirty processes at once, each of several hundred megabytes):
  processes stood still for seconds. That fits the one crash, and is still a guess.

**What a person meets, added or fixed:**

- **A player who leaves is known at once.** Closing the window sends a `Bye`: a guest's makes the host drop it
  then and there (its units are destroyed in the next bundle), the host's ends the match for every guest once
  it has what the host sent. Before, the other side waited 15 seconds.
- **The guest's terminal says** when the match is paused by a player and when it goes on, and "waiting for the
  host" when no bundle has come for 300 ms.
- **`start`** on the host's terminal begins the match with the players who have joined.
- **The speed keys** (`+` and `-`) were found and measured: pressed on the guest, both machines change speed
  and the host's clock follows. Ticks per frame at 30 frames a second: 1.01 at speed 10, 1.51 at 15, 0.71 at 7.
- **The end of a match in the window.** The window now stays up when the match is decided, with what the
  module shows after a match. Scenario `decided` (every unit of player 1 destroyed at tick 900): both
  windowless playtests end after tick 900 with the same hash; the winner's screen says "VICTORY!" and the
  loser's "DEFEAT", over the same table of scores. The first try showed "DEFEAT" to the winner: the end flags
  were set wrongly (bit 5 is "won", bit 6 "lost"), which only a look at the screen could find. Both players
  are named "Player" in the table, and the winner's kills are 0: names are not carried into the match, and
  the kill was a console line's.
- **A windowed match plays a scenario's fixtures.** `run_match` did not apply `spawn` and `console` lines, so
  a match from a scenario file that has them did not replay in the headless core (a desync at tick 30). It
  does now. A match made by `--map` has none and was never affected.
- **The STUN keepalive** (5.3): while its lobby is open the host asks its servers again every 5 seconds, and
  prints a new code when the answer names another address. The check sees the second round of requests; an
  address that changes is not tested.
- **The computer-player mod's digest** (section 7): a match's text may hold `ai_mod <digest>` and
  `ai_mod_players <slots>`. A host with no file of that digest (`--ai-mod FILE`) does not start; a guest with
  none, or with another file, is told so and leaves, and the host frees its slot; a guest with the file plays.
  **The mod is not loaded:** that is the other branch's work. `btm-netplay --digest FILE` gives a file's digest.

**A mistake of mine in 8.2, corrected.** The scenario `sea` did not raise the sea: its console line is a cheat
and needs `debug_keys 1`, which the scenario lacked, so the line did nothing and the sonar bit was not
exercised as 8.2 says. The scenario has the key now and its nine cases pass again. The same key is why the
first try of `decided` did not end.

**The cost of the viewer handling** (8.2 left it unmeasured). Whole runs with no presentation module, three
each, the load (4.9 s) included: `ai4` (18000 ticks, two computer players) 33.9 s plain and 35.3 s with the
handling, 4% more, about 0.07 ms a tick; `radar` (3000 ticks) 10.4 s either way.

**A fuzz target** for everything that reads a stranger's bytes is in `net/fuzz`. It was not run: it needs a
nightly toolchain and cargo-fuzz, which this machine does not have. A test with a seeded generator does the
same in the test suite: 60000 packets tagged rightly, of every type, with bodies random or nearly right, into
a host and a guest.

**For players and for the pull request:** `docs/multiplayer.md` and `docs/multiplayer-pr-draft.md`.

**A long match.** Two peers of `btm-netplay` over UDP on loopback, two people who do nothing and two computer
players, 216000 ticks: two hours of the game's time, 26 minutes on the clock at 3 ms a tick. Both reach the
last tick and their records are equal: 7202 sync hashes. The longest match before was 27000 ticks.

**`main` is merged** (24 commits, to `619f500`, no conflict; no module's source changed there). On the merged
build, with the base of the single-player check rebuilt from the new `main`: the single-player check, 64
comparisons over 16 scenarios, all byte-identical; `viewer_check.py` 86 of 86; `lockstep_check.py` 65 of 65;
`netplay_check.py` 77 of 77; `playtest_check.py` 10 of 10; 30 tests in `net/` and 8 in the core's lockstep
module.

### 9.14 The terminal lobby, names, the pause's notice, the commit (2026-12-18)

Written by a second agent to this session's design, reviewed here, and the whole suite rerun here on its
changes: the single-player check 64 of 64, `viewer_check.py --quick` 12 of 12, `lockstep_check.py` 65 of 65,
`netplay_check.py` 97 of 97 (20 new), `playtest_check.py` 13 of 13 (3 new), 32 tests in `net/`, 3 in `netplay/`.

- **A lobby before the match.** A guest that is welcomed waits and does not load. The host's terminal takes
  `start`, `map NAME` (checked against the game's maps), `kick SLOT` or `kick NAME`, and `players`. The match
  is fixed at `start`: for a match made from `--map` it is built for the people present, and a guest learns its
  final slot then; a match from a scenario file keeps its slots, and a seat nobody took stays idle. A guest who
  is removed is told at once and its slot is free again. `btm-netplay` starts by itself when its `--players`
  have joined unless `--lobby` is given; `btm-playtest --host` waits for `start` unless `--auto-start` is.
  The join's protocol number is now 2.
- **Names.** The match's text names its players (`playerN.name`, a new key of the scenario format, at most 20
  bytes); the setup writes a name only where the key is. The score screen of two windowless playtests shows
  "Alice" and "Bob" (looked at, both screenshots).
- **The session's state for the player.** `Lockstep::notice` and `Front::status`: "paused by a player",
  "waiting for the host", "waiting for players". `btm-playtest` shows it in the window's title, and prints it
  when it has no window; the check sees it on both machines. The title itself has been seen by no test.
- **The commit** (`git rev-parse HEAD`, and whether the tree had changes) is in the build digest and is printed
  when hosting and joining, so a host warns of a guest built from another commit. The
  mark of a changed tree can be stale: it is taken when the commit last moved.

Known and left: the host's window opens only after `start`; a lobby or text request can be answered to
whoever resends a captured one (the roster's names and the map, as the match's text already could be); `map`
knows a map by its file's name only.

**The next step is `docs/multiplayer-screens.md`:** the same lobby behind the game's own menus, in a
multiplayer build of the presentation module. The user decided on 2026-12-18 that multiplayer is a mod, not
meant to conform to the specs or to be 1:1, and that the mod may change the presentation module.

### 9.15 The in-game screens (2026-12-18)

Built to `docs/multiplayer-screens.md`. `btm-playtest` with no option: MULTI, Select Connection with the three
lines, the name box, the join box with paste, the battle room, the match, the score screen, the main menu
again, and a second match in the same process.

- **Two builds of the presentation module.** The feature `mp` gives `core/modules/presentation_mp.wasm`;
  `btm-playtest` loads it, `core play` and every judged path load the plain one. The plain binary is unchanged
  byte for byte (SHA-256 `f3fb45c2...`, before and after; the build is reproducible). It holds panic locations
  by line number, so every hook in an existing file of the module is written on the end of an existing line,
  behind `#[cfg(feature = "mp")]`: **an added line in those files changes the judged binary.** The screens
  themselves are in `presentation/src/fe_net.rs`, which only the `mp` build compiles.
- **The channel** is the import group `netlobby` (`core/src/play/netlobby.rs`): `State`, `Act`, `ClipboardGet`,
  `ClipboardSet`. The backend is `netplay/src/menu.rs`; the lobby of 9.14 runs on a thread of its own and is
  driven by the same lines the terminal gives it. The clipboard is in `host-window/src/clipboard.rs` (Win32 on
  Windows, elsewhere `wl-paste`/`wl-copy`, `xclip`, `xsel` or `pbpaste`/`pbcopy`; `BTM_CLIPBOARD_FILE` makes a file stand for it in tests).
- **The match runs on a machine of its own,** built as `run_match` builds one, so that it is the match the
  record replays; the menus' machine waits and is used again after it. Two instances of the presentation module
  are alive during such a match.
- **The room** is new code on `LOUNGE2.GUI`'s layout, not the room of `fe_save.rs`. Four seats; the host
  chooses the map, the four options and every seat's side; a guest's room is read-only; the message box takes a
  reply code and nothing else. The lobby message gained an optional tail of at most 32 bytes for the options
  and the sides (`net/src/join.rs`); the protocol number did not change.

Checked on one machine, on loopback, with no window (`netplay/tools/screens_check.py`, 32 checks): the path
above with two matches, equal records that replay headless, the pause notice on both, the options, the sides,
the map selector, a reply code, a mistyped code, a host that is gone, a removed guest, another build, and
hosting over the internet against a fake STUN server on loopback. The suite after it: single player 64 same,
viewer 12 (quick), lockstep 65, netplay 97, playtest 13, screens 32.

**Not checked:** the Win32 clipboard code has never run (the tests use the file); a real window; the notices
"waiting for the host" and "waiting for NAME" drawn; the box after a connection lost in a match; a reply code
that makes a real host punch through.

**Known to be clumsy:** the room keeps the columns of its background picture that mean nothing here (Ally,
Team, Resolution, Mem., Ping, Go?); the invite code's lines are cut at the right edge of the message area;
there is no picture of the map; a guest learns that the host left its room only after 15 seconds; the notice
before hosting over the internet always names the two default servers.

### 9.16 The room: leaving at once, computer players, colours, sides and teams (2026-12-18)

- **Leaving is told at once.** A host that leaves its room (Previous Menu, or closing `btm-playtest`) sends each guest
  a `Bye` of its link every 30 ms for 150 ms before its socket closes; a guest in the lobby (or fetching the match's
  text) takes it and shows "The host closed the game.". A guest that leaves already sent its `Bye`; the host frees the
  seat and says "NAME left.". `btm-playtest` leaves the session when its window closes in a room, and waits 300 ms for
  the goodbyes. The 15 seconds of silence stay as the fallback. Measured on loopback: 0.03 s both ways.
- **Computer players.** In a match of the room (`Generated`), a seat may be a computer player's (`computer SLOT`,
  `open SLOT` on the lobby; a click on "Open" or "Computer" in the room). Guests take only open seats (a guest that
  finds none is refused as "full"). Start needs two seats taken in all. At the start the players present, people and
  computer players, are numbered again in the order of their lobby slots (`fix_match`); the text names each
  (`playerN.controller ai`), so every machine numbers them alike.
- **Colours, sides and teams.** Each seat has a colour (0 to 9, distinct among the seats taken; a seat that is taken
  keeps its colour or gets the lowest free one), a side and a team (none, 1 to 4: `playerN.team`, same team = allies).
  A player sets its own seat; the host also sets the computer players'. A colour is written to the match only where
  it is not the slot's default, a team only where there is one, so a match of the command line is as it was. With
  everybody on one team, Start is refused with a line in the messages.
- **A guest's request.** A new packet type `Seat` (15), tagged with the key of the guest's link and numbered from
  2^32 up; the host takes only one newer than the last, and only for the guest's own seat. The host validates (range,
  colour free) and its next `Lobby` carries the result. The guest sends each change three times (the same value
  again is nothing). The terminal lobby has `side`, `color`, `team`, `computer`, `open`.
- **Protocol 3.** `Lobby::extra` is now the options, then for each seat its side, colour, team and computer flag (at
  most 64 bytes, was 32). A build of protocol 2 is refused at its hello with "the host speaks another version" (the
  build digest refuses another commit anyway).
- **The menus' record is version 2**: a seat has a kind (open, a person, a computer player), a colour and a team, and
  the record holds the notice before hosting over the internet, which names the servers that will be asked (the
  default ones, or those of `BTM_NET_STUN`).
- **The room.** The team is a button in the Team column with "-" or a number (the game's own team icons are symbols
  that do not say "1, 2, 3"); the colour square is a click target. The invite's lines are each at most 48
  characters, the code on a line of its own.
- **Alliances during a match: not carried.** None of the 13 kinds the lockstep carries (`lockstep_hook.rs`,
  `SEND_KINDS`) is an alliance, nor is there an alliance kind among the routes; the presentation's allies dialog
  (`fe_save.rs`, 4.G.5.3) only turns a flag of its own copy of the slot. Allies are fixed at the setup from
  `playerN.team`.

Checked: `screens_check.py` gained the cases `hostleave`, `guestleave`, `computer` and `seats` (21 checks); 2 unit
tests in `netplay/`. Not checked: a real window; closing the window (the leave on exit runs in every headless test's
end, but no test closes a window); the team's button is wider than the Team column (the narrowest text button of
the art), so it reaches into the empty Resolution column.

### 9.17 The merge of the module manifests (2026-12-18)

`origin/main` at `940ffcc` was merged in. It gives each module a manifest of its own, embedded in the binary,
and the core checks every binary against its manifest and the core's at load (`core/src/linkcheck.rs`). The
multiplayer build of the presentation module imports the group `netlobby`, which no manifest declared, so the
check refused it. What was done, with no upstream file changed:

- `presentation/manifest_mp.json` holds only what the multiplayer build adds (the group's major and its four
  imports). `playtest/build-modules.sh` merges it into the plain manifest and embeds the result in
  `presentation_mp.wasm` in the place of the one `build.sh` embedded; an addition that names something the
  plain manifest has fails the build.
- The core declares the group in memory (`netlobby::declare`), only for a machine that loads the multiplayer
  build. `core/manifest.json` does not know it, and a test says so.
- The plain `presentation.wasm` built from this branch is the one `origin/main` builds, byte for byte
  (SHA-256 `335657e7...`). The baseline of the single-player check is now a build of `940ffcc`.

Two unit tests of the core fail (`eslots_mission`: `campaign_mission_load_and_queries`,
`size_tier_checksum_and_translation`). They fail the same way on `origin/main` alone on this machine, and the
file is the same in both: not this branch's.

### 9.18 The first try between two machines (2026-12-18)

The user hosted from the menus on one network with the release `btm-playtest-0d7a4c0`. The other machine could
not join: the host's Windows Firewall had no rule for `btm-playtest.exe` (no prompt was answered, and the
network was marked Public), so the guest's packets were dropped. The host was listening and its code held the
right address. With an inbound rule for the program (UDP, the local subnet) the user reported that it works.
What it shows: the room should say what to do when nobody can get through, in the room itself; the reply code
was the way round it with no administrator, and was not tried.

### 9.19 Games on the local network, the router's port, the size, the name box, the team box (2026-12-18)

- **Finding games on the local network** (`net/src/discover.rs`, `netplay/src/discover.rs`). Query and answer, not announcements:
  Select Connection sends a query every second while it is open, to 255.255.255.255 and to the /24 broadcast address of this
  machine's private address, on **UDP port 40917**. A host that chose "on the local network" listens on that port (bound with
  `SO_REUSEADDR`, so several hosts on one machine all hear a broadcast; Windows and Linux, elsewhere a plain bind) and answers the
  asker directly from that port. A host over the internet does not listen. When the port cannot be bound the game still hosts and
  its room says the others cannot see it. The query is exactly 160 bytes (`BTMD`, version 1, kind 1, an 8-byte number, zeros), as
  long as the longest answer, so an answer is never bigger than what asked for it; the answer (`BTMD`, version 1, kind 2, the
  number back, seats taken and in all, the host's name, the map, the invite code; at most 160 bytes) is read with every field
  bounded and must be exactly one well-formed record with a code whose check holds. A host answers at most 10 a second (bursts of
  20) and one asker at most every 250 ms. A match that began is answered as full; a host that leaves sends those who asked in the
  last 4 seconds a full answer, which takes it off their lists at once; a host not heard for 3.5 s goes. The guest joins at the
  address the answer came from, with the port and secret of the code. Test knob `BTM_NET_TEST_DISCOVER=127.0.0.1:P[,...]`
  (loopback only, never the real port): a host listens on the first address, a guest asks every one. A run with any of the
  tests' knobs (`BTM_CLIPBOARD_FILE`, `BTM_NET_STUN`, `BTM_NET_TEST_...`) and no discovery knob neither asks nor answers, and
  asks no router.
- **Select Connection** lists found games under its three lines (`Join Alice's game  (Painted Desert, 1/4)`), in the order they were
  found; a row stays put while its game is there and the selection stays on its game. Three fit (the box has six rows). The record of
  `State` is version 3 (a count and the games at its end); `Act` 18 (the screen is open or closed), 19 (join a game of the list), 20
  (check a code without sending anything).
- **The router's port** (`net/src/portmap.rs`, `netplay/src/portmap.rs`). A host over the internet asks its own router to forward its
  UDP port, beside the STUN probe and within about 2 s: NAT-PMP (RFC 6886) to the default gateway on UDP 5351 (found by `GetBestRoute`
  on Windows, `/proc/net/route` on Linux; not on other systems), and UPnP IGD (an SSDP search to 239.255.255.250:1900, the
  description of the device that answered, which must be at a private address and the address it answered from, then
  `GetExternalIPAddress` and `AddPortMapping` of the same port; a router that takes only permanent leases is asked again with lease
  0). PCP (RFC 6887) is not written. The outside address the router gives must be the one STUN saw (else another router is in the
  way and the mapping is not used). With a mapping the code holds the forwarded address and a new flag (invite byte 0, bit 2);
  a guest of such a code, or of a host on the local network, is never given a reply code: it tries for the usual 20 s and then says
  the host does not answer, with the firewall hint. The mapping is renewed at half its lease and deleted when the session ends.
  The room says "Your router opened the port: the code is all a player needs." or "Your router did not open the port. A player who
  cannot join gets a reply code: paste it below." No crate: written from the RFC and the UPnP IGD specification. Test knobs
  `BTM_NET_TEST_GATEWAY` and `BTM_NET_TEST_UPNP` (loopback only); a host whose STUN servers are all on loopback asks no router unless
  one is set; `--no-portmap` asks none.
- **The size of a match between people.** The module draws a match it was loaded into at the load's size and tells the host of a
  size only when it changes; the machine a network match runs on starts at 640 by 480, so the match was drawn at 640 by 480 with the
  camera placed for the size asked (black, the terrain in a corner). `net_match_on` now makes the host's screen the match's size
  after the load, and the menus' machine puts its own size back after the match. Both the command line and the menus go through it.
  The sync hash does not see the size: players at 1280x960 and 800x600 have equal records.
- **The name box comes after the code box** when joining with a code the first time (a code was once pasted into the name box and
  became a player's name). The name box refuses a text that is or begins as a code (`BTM-`), says why and empties itself; a name is
  at most 12 characters there, so that it fits the seat's button with " (you)".
- **The room's lines** are six, the number the message area shows: the code's two, then on the local network that the game is in
  the others' lists and the firewall hint, over the internet the warning to keep the code private and what the router did. A click
  on the lines copies the code again and writes it again at their foot.
- **The team box** is a hot spot showing a picture this file makes when the room opens: the name's button picture (78 pixels) cut to
  36 (its two ends kept), with the number in the buttons' font, grayed for a seat the player may not change. The pictures are drawn
  on a target and taken from it in the next frame (`PictureFromTarget` in the frame of the draws took nothing), under names of the
  form `@NAME:WxH:HASH`.

Checked on loopback: `screens_check.py` gained `found`, `unfound`, `gone`, `full`, `two`, `size`, `portmap`, `upnp`,
`portmap-refused`, `portmap-gone`; `playtest_check.py` gained the two sizes; unit tests in `net/` for both encodings and for
malformed input. **Not checked:** a real broadcast (the tests may send none), real firewalls (Windows' "unicast response to a
broadcast" rule is what lets the answer in), every real router (NAT-PMP and UPnP were tried only against fakes on loopback), PCP-only
routers, routers that refuse the same outside port (UPnP error 718), `SO_REUSEADDR` sharing between two real hosts on one machine, the
gateway lookup on Linux, macOS (no gateway lookup: UPnP only).

- **Shorter codes.** `BTM-` and 20 characters (above, 5.2): the secret is 40 bits and is stretched into the keys
  (section 6 says what that costs); the check is a CRC-8 that refuses every one-character slip; the join protocol is 4.
  The room's code line is 28 characters. `--secret` is 10 hex digits.
- **The wait box after the code box** opened with no text when the name was already set: the code box asked for it directly, and
  only `wait_box` writes its text. The box held only Cancel and sat against Select Connection's list, as if under it. On loopback the room
  opened a frame later; over the internet the box stays for seconds. The notice's OK (hosting over the internet) had the same fault.
  `screens_check.py` gained `named`, which joins with the name set first and checks the box's text in its shot (no Pillow needed).

**Still a second step:** a host behind two routers (the outer one is not asked), behind a router with neither NAT-PMP nor UPnP (or
with them turned off), or behind a router that maps per destination: the guest's reply code remains the fallback there.

## 10. Milestones

In dependency order. Sizes are rough and of new code, tests included.

| # | Milestone | Shows | Size |
| --- | --- | --- | --- |
| 0 | **Done (8.1, 8.2).** Viewer invariance and the sync hash. Build `core` on Windows in the worktree; the harness of section 8; the masked hash; the audit of the 13 command kinds; the single-player trace check of 9.1 | a table of every field that differs by viewer, a sync hash equal across `local_player` on the scenario set, or a list of blockers | 500 lines, plus the study |
| 1 | **Done but for `live::run_match`, which moves to milestone 4 (9.6).** The lockstep hook with no network: `Lockstep`, capture and delivery, command log and replay, command validation, `live::run_match` | two in-process peers stay in sync; a recorded match replays; single-player traces unchanged | 700 lines |
| 2 | **Done (9.7).** `btm-net` transport: codec, MAC, reliability, sequencer, over the simulated link | the unit tests of 9.2 | 1300 lines |
| 3 | **Done (9.8).** `btm-netplay` on localhost: `--advertise 127.0.0.1`, minimal join, scripted orders, hash files, desync verdict and dumps | two and three processes in sync through loss; an injected desync caught | 500 lines |
| 4 | Session and configuration: lobby on the terminal, digests, `Start`/`Ready`/`Loaded`, drop and leave, pause and speed, `--host --lan` and `--join` in `btm-playtest` | two people play on a LAN in the window | 700 lines |
| 5 | Invite over the internet: STUN, the code with an outside address, punch, reply code, keepalive, the symmetric-router warning, a fake STUN server in tests | the manual checklist of 9.5 | 600 lines |
| 6 | Finish: status in the title bar and log, messages, `docs/multiplayer.md` for players, the fuzz target, the CI job for Windows against Linux | a release note | 300 lines |

Milestone 0 was a gate: a viewer-dependent field did turn out to drive the logic (8.1). The user chose the
fix, 8.2 records it, and it changes what milestones 1 and 4 deliver (8.2, "What the later milestones must now
do").

**Deliberately left out of the first version:** the judged multiplayer menus and any drawn lobby; in-game chat;
console lines and cheats; reconnect and rejoin; host migration; a relay server; a full mesh; IPv6; spectators;
saving a multiplayer game; adaptive input delay and speed matching to the slowest machine; encryption; a server
list or matchmaking; more than four players tested; compatibility with the original game's network play, which
is not attempted at all.

## 11. Risks and open questions

### 11.1 Conformance concerns to flag

None of these changes a judged module or a judged output; each is a way the host uses the modules that no
recording covers, or a rule of the specs that multiplayer does not follow.

1. **Lockstep instead of remote slots.** The modules treat a type 3 player as simulated elsewhere. This plan
   never creates a type 3 slot: every human is type 1 on every peer and the `network.*` imports stay stubs. It
   is a different multiplayer model from the one the module interfaces were written for.
2. **Game type 3 with no remote slot** is a combination no recording has. The alternative is game type 2.
   Milestone 0 tries both.
3. **Delivery under another slot.** If a command only works with `localPlayer` set to its issuer, the core will
   set and restore it as `cmds::order` does, and will keep the sim events of a foreign command from the local
   view. Both are host behaviour the specs do not describe for a live session.
4. **Timing of the local player's commands.** In a single-player session a command is applied right after its
   frame (`specs/engine-play.md` 742 to 745). In multiplayer it is applied *D* or more ticks later.
5. **Pause and speed** are shared and take effect at a bundle, not in the next pass. The pacing rule for a
   lagging player in `specs/engine-play.md` 848 to 850 is not implemented; the host clock and the catch-up cap
   replace it.
6. **`PLAYERS_LEAVE_GAME`** is translated, and a dropped player's units are killed by an event the host
   publishes (4.6).
7. **Console lines are not applied** in a multiplayer match, and there is no chat.
8. **The sync hash is not the judged hash.** It is the judged hash with viewer fields masked, used only between
   peers; `trace.txt` of a single-player run is not affected.
9. **The match is started without the menus**, by the path a scenario with no `frontend 1` takes, in a live
   session, which `specs/engine-play.md` 894 to 899 does not describe for `CORE live`.
10. **The viewed and the local player are changed by the host while a tick runs** (8.2): nobody (index 10)
    between turns, each player in its own turn of the players pass and around the calls that name it. No spec
    describes a host that does this, and the modules were written for one viewer per machine.
11. **The host keeps part of a unit's state for the modules:** bits 8 to 10 of `Unit.flags` per viewer, written
    into the units as the viewer changes (8.2, rule 4).
12. **The host publishes an event a module did not,** the eyeball of a dying unit for its owner, and **answers
    one slot call itself,** scripts' visibility question before an effect (8.2, rules 5 and 6). It also skips
    the two radar snapshots for players other than the machine's own.
13. **The match's end and a player's defeat are not decided by the players module** in a multiplayer match
    (8.2): its local-player logic never runs. The lockstep layer decides them.
14. **Game type 2 for a match between people,** because under rule 10 type 3 would stop weapons from damaging
    features (8.2).

### 11.2 Questions for the owners

Each has a working decision, taken at the plan's review so that the work is not blocked. They remain the
owners' to change.

1. Star with the host as sequencer, or a symmetric mesh as RWE has? **Chosen: the star**, for the fewer routes
   and the simpler stall and drop rules.
2. Game type 3 or 2 for a multiplayer match? **Chosen: 2** (8.2). Both stay in sync; with 3 and nobody viewing,
   features take no damage.
3. What a dropped or leaving player's units do: destroyed, left idle, or given to an ally? **Chosen:
   destroyed**, so that the ordinary defeat rules run.
4. On a desync: pause and end, or play on? **Chosen: pause and end**, with `--desync continue` for debugging.
5. Default STUN servers: the two named, others, or none so that the player must name one? **Chosen: the two
   named**, with the notice of 5.3 printed before the first request.
6. Is authentication without encryption acceptable for a first version? **Chosen: yes.**
7. Should the code also carry the host's LAN address, so that a guest behind the same router works without
   `--lan`? It would leak a private address to everyone who sees the code. **Chosen: no.**
8. Is `blake3` acceptable as a dependency, or is a dependency-free MAC preferred (section 12)? **Chosen:
   `blake3` and `getrandom`.**
9. Should a dialog that stops ticks pause every player? **Chosen: yes.**
10. Is a later version expected to drive the judged multiplayer menus? That needs an interface between the
    presentation module and the host's lobby, which is spec work this plan cannot do. **Chosen: not attempted.**
11. Should the modules hold sensor state for every player (a unit's radar, sonar and jammed bits per player,
    and visibility tests that read the asking player's bit), in a mode for matches between people? That would
    replace the host's handling of 8.2 with state the modules own, and no logic would ask who is watching. It
    changes judged modules and, unless it is a separate mode, single-player results: today a computer player
    with a targeting facility aims by the human's radar. Only the owners can specify it. **Chosen: the host's
    handling (8.2),** which computes for each player what such a mode would, so nothing built on it would need
    redoing.

### 11.3 Clean-room and licence record

RWE files read, with the commit authors `git log` gives for each:

| File | Authors (commits) |
| --- | --- |
| `docs/NAT-PUNCH.md` | CubeB 9 |
| `docs/NETWORK-OVERLAY.md` | CubeB 1, Oscar Bailey 1 |
| `docs/SECURITY-AUDIT.md` (lines matching network terms only) | Hector Bailey 3 |
| `docs/SYNC-2026-10-22-VALIDATION.md` | Cy Bailey 1 |
| `launcher/README.md` (first 60 lines) | CubeB 3, Cyrus Bailey 1, Michael Heasell 1 |
| `proto/network.proto` | CubeB 25, Michael Heasell 15, Oscar Bailey 2, Taylor Gunnoe 2 |
| `src/rwe/game/GameNetworkService.h` | Oscar Bailey 9, CubeB 8, Kevin Hake 2, Hector Bailey 1, Michael Heasell 1 |
| `src/rwe/game/PeerLink.h` | Oscar Bailey 7, CubeB 2 |
| `src/rwe/network_util.h` | Michael Heasell 5, Oscar Bailey 3, CubeB 2, Hector Bailey 1 |
| `src/rwe/LoadingNetworkService.h` | Michael Heasell 6, Kevin Hake 2, CubeB 1, Cyrus Bailey 1 |
| `src/rwe/game/DesyncReport.h` | CubeB 1 |
| `src/rwe/game/GameScene_peers.cpp` (lines 1 to 330) | CubeB 14, Oscar Bailey 11 |
| `src/rwe/game/PlayerCommandService.h` (lines 49 to 74) | CubeB 5, Oscar Bailey 4, Hector Bailey 2, Cy 1, Michael Heasell 1 |
| `src/rwe/net/NatTraversal.h` | CubeB 2 |
| `src/rwe/net/InviteCode.h`, `InviteCode.cpp` (lines 1 to 120) | CubeB 1 each |
| `src/rwe/net/Stun.h` | CubeB 2 |
| `src/rwe/net/LanDiscovery.h` (lines 1 to 110) | CubeB 9, Cyrus Bailey 1 |
| single lines found by search in `GameScene.h`, `GameScene.cpp`, `GameScene_replay.cpp`, `GlobalConfig.h`, `Stun.cpp`, `NatTraversal.cpp` | mostly CubeB and Oscar Bailey; Michael Heasell has 10, 18, 0, 1, 0, 0 commits in them |

So the upstream author's work is in the command schema, the loading service and the scheduling helpers; the
invite code, STUN, punching and the drop handling are the fork's. The plan takes design from both and code from
neither.

Things I must report:

- `proto/network.proto` has one comment, on the message for landing on an air repair pad, that describes the
  original program's order dispatch and cites three binary addresses. I read it before I knew it was there. It
  concerns one order's meaning, not networking; nothing in this plan uses it, and btm's orders come from its own
  specs.
- `src/rwe/game/GameScene_peers.cpp` cites an identifier `BT-232` in two comments, one saying that the
  simulation removes a dropped player's units at the cut tick. I do not know what `BT-232` documents. The
  proposal of 4.6 is made independently, from btm's own `PLAYERS_KILL_UNITS` event, and is an open question.
- `docs/SYNC-2026-10-22-VALIDATION.md` turned out not to be about network sync. It is about a repository
  reconciliation, a map description dialog and a shadow shader, and it refers to `TOTALA-EXE.md` and to findings
  documents by name. I read all 72 lines before that was clear. It contains nothing about simulation or network
  behaviour and nothing from it is used.
- Before opening a source file I counted its references to the original program. `MultiplayerSetup.h`,
  `MainMenuScene_multiplayer.h` and `.cpp` and `GlobalConfig.h` have such references; I did not open the first
  three, and of `GlobalConfig.h` I saw only the one line with the drop timeout. I did not open `src/rwe/net/ta/`,
  `src/rwe/ai/classic/`, any `BT-`, `TA-`, `TOTALA-`, `PARITY` or `FINDINGS` document, or `docs/adr/`.
- I did not search the web for anything, and contacted no network host.
- btm's own specs show that the original's network model replicates events between machines (the `network.*`
  names). This plan does not try to reproduce that model or to interoperate with the original game.

### 11.4 Technical risks

- **Viewer-dependent logic** (section 8). The largest. Milestone 0 found it (8.1) and 8.2 handles it. What is
  left of the risk: a read the check's scenarios do not reach is still answered alike on every machine, but
  for nobody rather than for the player it concerns, which may be unfair in a way nobody has seen yet; and
  the display may want state of the machine's own player that the tick no longer computes.
- **Building `core` on Windows.** It builds in this worktree from `d4f34fa` with no change (built for 8.1 and
  again for 8.2).
- **Hash cost.** In test mode `compute_tick` runs every tick, and the 900-tick experiment took 5 s in all, the
  load included, so one hash every 30 ticks should be negligible. That was a match of two units; to be measured
  on a large one.
- **Router behaviour** cannot be tested here. The reply-code path depends on mappings that are independent of
  the destination. RWE's document reports one carrier measured so, and nothing else.
- **The presentation module under delay.** It may assume its command took effect in the next frame. To be
  watched in milestone 4; any fix there would be in a judged module and so a question for its owners.
- **Three or more players and defeat.** Watch mode no longer runs (8.2), and three peers stay in sync through
  a defeat. What a defeated player sees and when the match ends is now the lockstep layer's to decide; until
  milestone 4 has done that, a match of three is not playable to its end.
- **One crash I could not explain.** Once, in the "killed peer" case of `netplay_check.py`, the host process
  ended with an access violation (exit 0xC0000005) some 800 ticks after it had dropped the guest. It happened
  while four check suites ran at once, about a dozen core processes together. The same case passed in four
  runs alone before and after, and the crashed host's own record, replayed to tick 3000, plays without a fault
  and with every hash equal, so the match itself did not cause it. Windows logged nothing I could read. My
  guess, not verified, is memory: each core process reserves a 1 GiB stack and maps the modules' memory. If it
  shows again, the first thing to capture is the faulting address.
- **The other agent's work** in `C:\btm` touches `core/src/play` (`aimod.rs`). The hook is kept to small edits
  in `live.rs` and `session.rs` to limit conflicts.

### 11.5 What I could not determine

- Whether each of the 13 command kinds behaves alike when delivered for a player who is not local: 8.2 has
  the audit from the payloads, and milestone 1 has the test.
- Whether the presentation module draws a match correctly when the tick ran with nobody viewing (8.2).
- Whether Windows and Linux builds give equal traces.
- How RWE's launcher lobby and rejoin work in detail (not read).
- Whether the presentation module tolerates delayed commands.

## 12. Dependencies

Proposed, for the new crates only. The core gains none.

| Crate | Licence | Use | Alternative |
| --- | --- | --- | --- |
| `blake3` | CC0-1.0 or Apache-2.0 (dual; compatible with MIT) | the keyed MAC, key derivation, the digests of modules and archives, the check of the code | `hmac` + `sha2` (MIT or Apache-2.0): two crates, slower on the archives; or a hand-written SipHash-2-4 MAC with no dependency and a 64-bit key, weaker against an observer on the path |
| `getrandom` | MIT or Apache-2.0 | the secret, nonces, link ids, seeds, STUN transaction ids | reading `/dev/urandom` and calling `BCryptGenRandom` by hand |

Not proposed, with reasons: an async runtime (`tokio`), since one blocking socket and one thread suffice; a
serialisation crate (`serde`, `bincode`, `prost`), since the format is small and fixed; a STUN crate, since the
client side of a Binding request is about 100 lines; `chacha20poly1305` or a Noise or DTLS crate, unless the
owners want encryption (11.2, question 6); `socket2`, since `std::net::UdpSocket` does what is needed.

Development only: `cargo-fuzz` for the parser's fuzz target, not a dependency of any crate.
