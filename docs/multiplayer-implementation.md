# Multiplayer for btm: implementation

This is the reference for how a match between people is built. It describes what the code does. How to host and
join is in `docs/multiplayer.md`. Sections are numbered so that code comments can cite them.

Multiplayer is a mod on top of btm: it is not meant to reproduce the original game's network model or to
interoperate with it. A run with no multiplayer option computes what it computes without this code (3.4).

## 1. Summary

- **Model.** Deterministic lockstep in a star. Every machine runs the whole simulation; only the players'
  commands travel. One player hosts; each guest has one link, to the host. The host orders every player's
  commands into one bundle per tick and every machine delivers the same bundles before the same ticks (4).
- **Transport.** One UDP socket per peer, IPv4. Every datagram is authenticated with a key made from the secret
  in the invite code. Nothing is encrypted (6).
- **Session setup.** The host gives the others an invite code that holds its address and the session's secret.
  STUN, a router port mapping (NAT-PMP, UPnP), a reply code with a hole punch, and discovery on the local network
  are the ways two machines find a route (5).
- **Determinism.** While a tick's logic runs no machine's own player is the viewed or the local player, so every
  machine computes the same state (8). A hash of that state is compared every 30 ticks; a difference ends the
  match with a dump (4.7).
- **Two ways in.** The game's own menus in `btm-playtest` (10), and the command line of `btm-playtest` and
  `btm-netplay` (5.1).

## 2. Terms

| Term | Meaning |
| --- | --- |
| peer | a machine in a match: the host or a guest |
| slot | a player's index in the match, 0 to 9 |
| seat | this machine's own slot; also a place in the lobby (a lobby slot) |
| tick | one step of the simulation; 30 a second at game speed 10 |
| bundle | the commands of every player that are delivered before one tick |
| input delay | the number of ticks the host holds back its own commands |
| sync hash | the state hash with the seat's fields masked (8.4) |
| match text | the scenario text every peer loads (7) |
| record | the file that replays a match (4.8) |

## 3. Architecture

### 3.1 Components

| Component | Where | What it is |
| --- | --- | --- |
| Lockstep hook | `core/src/play/lockstep_hook.rs` | the `Lockstep` trait, the commands and their wire form, validation and delivery, the record, the hooks `Local` and `Replay` that need no network, the headless match loop, who is still in a match |
| Sync hash | `core/src/play/lockstep.rs` | the state hash with the seat's fields masked |
| Viewer | `core/src/play/viewer.rs` | which player the logic takes as viewed and local during a tick (8) |
| Match loop | `core/src/play/live.rs` (`run_match`, `net_match`, `play_net`) | the windowed loop of a match under a hook |
| Menu channel | `core/src/play/netlobby.rs` | the import group `netlobby` and the `NetLobby` trait (10.3) |
| `btm-net` | `net/` | wire format, keys and tags, reliable delivery, the host's sequencing, the join and the lobby messages, the invite code, and the codecs of STUN, discovery, NAT-PMP and UPnP |
| `btm-netplay` | `netplay/` | a library and a program. The library owns the sockets: the join, the lobby, the hook that speaks `btm-net`, the menus' backend, discovery and port mapping. The program is a headless peer |
| `btm-playtest` | `playtest/src/main.rs` | the windowed game: installs the menus' backend, or plays one match with `--host` / `--join` |
| Screens | `presentation/src/fe_net.rs` | the multiplayer screens, only in the `mp` build of the presentation module (10) |
| Clipboard | `host-window/src/clipboard.rs` | the system clipboard as text (10.6) |

`btm-net` opens no socket, reads no clock and does not depend on the core: a session is given the datagrams that
arrived and the time in milliseconds, and says which datagrams to send. A command is, to it, the bytes the core's
hook made. The core has no socket and no network dependency: it only knows the trait.

```
trait Lockstep {
    fn submit(&mut self, cmd: Command);            // a command the local player gave
    fn gate(&mut self, next_tick: u32) -> Gate;    // Ready(commands) | Wait | Ended(reason)
    fn hash(&mut self, tick: u32, sync: u64);      // the sync hash after a tick
    fn status(&self) -> String;                    // a line for the log
    fn desync(&mut self) -> Option<u32>;           // the tick the peers first differ at
    fn notice(&mut self) -> Option<String>;        // a line for the player ("paused by a player")
}
```

### 3.2 Threads

- The simulation thread runs the match and calls the hook.
- One network thread per session owns the UDP socket (`connect` in `netplay/src/lib.rs`). It waits up to
  2 ms for a datagram (`recv_within`, which never uses the socket's own read timeout: on Windows that can write to the
  stack after the call), hands each datagram to the session, and after each receive runs the clock, the timeouts and the
  sends. On the host it closes ticks, so sequencing and relaying do not wait for a frame. The hook and the
  network thread share the session behind a mutex. There is no async runtime.
- The host's terminal is read on a thread of its own and its lines reach the network thread over a channel.
- From the menus, `connect` itself runs on a further thread so that no call of the menus blocks (10.3).

### 3.3 The match loop

`live::run_match` plays one match with no menus: a scenario every machine agreed on and a `Lockstep`. The match
runs on a machine of its own, made, set up and loaded in the order of a test-mode run of a scenario with no menus,
so that its record replays in the headless core. Then `play_net` runs frames at 30 a second:

1. The seeds are the match text's. The sync hash of the loaded state is given to the hook as tick 0.
2. Before each tick the loop asks `gate(n + 1)`. `Ready` gives that tick's commands; they are delivered in order
   (4.10) and the tick runs. `Wait` ends the pass and the frame is drawn with no step. `Ended` ends the match.
3. At most 5 ticks run in a frame, so a peer that fell behind catches up without freezing its window.
4. The scenario's `spawn` and `console` lines are fixtures: every machine applies them at their tick with nobody
   viewed. Its `order` lines are not applied; the people give the orders.
5. A tick's logic runs with nobody viewed and nobody local; the frame is drawn with the seat put back (8.2).
6. After ticks 0 and 1, every hash interval, and the tick the match ends at (8.5), the sync hash goes to
   `Lockstep::hash`.
7. What the player asks in a frame goes to `Lockstep::submit` instead of being applied: a `Send` payload as it
   is, `Pause`, `Speed` (also for `RestoreSpeed`), and `Leave` in the place of `PLAYERS_LEAVE_GAME`. A
   console line is dropped.
8. The clock-driven pacer of a single-player match does not run. The loop does not stop while the window has
   no focus.
9. While the other players join and load, frames are drawn with no view, so the window lives and can be closed.
10. `Lockstep::notice` is passed to the front when it changes. `btm-playtest` shows it in the window's title
    and prints `status: ...` when it has no window; the `mp` module draws it in the match (10.5),
    however the match was started.

The match is drawn at the size of the machine's own screen (`--size`); the size is not part of the state, so
players at different sizes stay in sync.

### 3.4 Single player stays untouched

Nothing of this runs unless it is asked for. The viewer handling is off unless a match between people (or
`CORE_VIEWER=follow`) turns it on, and is turned off again when the match ends. The sync hash is a separate
entry point that masks, hashes with the unchanged judged walk, and unmasks. `core play` without
`CORE_LOCKSTEP` and with no hook installed takes no lockstep path. `core play` and every judged path load the
plain presentation module, which imports nothing of `netlobby` (10.2). The check is 9.1.

### 3.5 Headless matches

`lockstep_hook::play_headless` is the test-mode loop under a hook, with no presentation module: the scripted
`order` lines of the players a peer speaks for (`Originate::All`, `Own` or `Nobody`) are captured as
commands and given to the hook; `spawn` and `console` lines are applied on every peer. An order that cannot be
given when its tick comes (its unit has died) is not given.

- `core play` reaches it with `CORE_LOCKSTEP=record:FILE` (the hook `Local`: every player's orders, delayed
  `CORE_LOCKSTEP_DELAY` ticks, default 2, hashed every `CORE_LOCKSTEP_HASH` ticks, default 30) or
  `replay:FILE` (the hook `Replay`, which compares every sync hash with the record's).
  `CORE_LOCKSTEP_END=1` stops the match at the tick it ends at (8.5); `CORE_LOCKSTEP_POKE=TICK` changes one
  byte of the state after that tick.
- `btm-netplay` installs its network hook with `lockstep_hook::install` and runs the same loop.

### 3.6 Files a peer writes

Under the output directory (`--out DIR` for `btm-netplay`; `--net-out DIR`, default `./btm-net`, for
`btm-playtest`):

| File | Content |
| --- | --- |
| `replays/match-<UTC date and time>-slot<p>.btmrec` | the record (4.8) |
| `record.txt` | the path of that record |
| `desync-<tick>-slot<p>/` | the dump of a desync (4.7) |
| `lockstep.txt` | why the match ended |
| `invite.txt`, `port.txt` | the host's code and UDP port |
| `player-name.txt` | the name given in the menus |

No name, map name or other text a peer supplied reaches a path.

`install_crash_report` (both programs, Windows) prints the fault, its address, the program's base, the address
touched and the thread when the program dies of a fault the system raises.

## 4. The lockstep protocol

### 4.1 Model: host-sequenced lockstep

A star. Each guest has one link, to the host. The host is the clock and the sequencer:

- A guest sends its own commands to the host, reliably and in order, as it makes them.
- The host owns the tick schedule. For each tick it closes a **bundle**: the commands of every player that it
  had when it closed the tick, ordered by slot and then by each player's own order. A command that arrives later
  goes into a later bundle. The host's own commands are held back by the input delay so that it has no
  advantage over a guest.
- The host sends every bundle to every guest, reliably and in order. A peer runs tick *t* only after it has
  bundle *t*, and delivers the bundle's commands before the tick, in bundle order.

Nobody waits for a slow guest's input: a guest on a bad link delays only its own orders. A guest waits when the
host's bundles do not arrive. The host waits only by 4.5. Only host-to-guest routes are needed. The match ends
when the host leaves; there is no host migration and no rejoin of a match that has begun.

### 4.2 Turn structure and delay

- A turn is one tick. The host closes a tick every `tick_ms * 10 / gameSpeed` milliseconds; `tick_ms` is 33
  (`--tick-ms` on `btm-netplay`), so speed 10 is about 30 ticks a second.
- The input delay is fixed for the match: 2 ticks, or `--delay N` (at most 60). The host sends it to each
  guest in `Welcome`. Nothing measures the round trip to choose it and nothing adapts it during a match.
- The host closes at most 5 ticks in one pass of its network thread, none while it stalls for a guest (4.5),
  and none while 300 closed bundles wait to be played by its own match. A clock more than 30 ticks late is set
  to now instead of running to catch up.
- A guest has no jitter buffer: it plays each bundle as soon as it has it, at most 5 a frame.
- The first tick is 1.

### 4.3 Messages

Every datagram is: `magic` (2 bytes, `bT`), `version` (1 byte, 1), `type` (1), `link id` (8, random, given
by the host at the join), `packet number` (8, increasing per link and direction), the body, and a `tag` (8,
section 6). At most 1200 bytes; the header is 20. All integers are little endian.

| Type | No. | Direction | Body |
| --- | --- | --- | --- |
| `Hello` | 1 | guest to host | nonce (16), join protocol (1), slot asked for (255: any), hash of a match text the guest was given (32, zeros for none), build digest (32), data digest (32), the guest's X25519 public key (32), name (at most 20 bytes) |
| `Welcome` | 2 | host to guest | the guest's nonce, then either: host nonce (16), the host's X25519 public key (32), link id, lobby slot, match hash and length (zeros: the text is not fixed yet), first tick, input delay, hash interval; or a refusal code |
| `Lobby` | 3 | host to guest | the guest's nonce, revision, state (waiting; removed; started with the match text's hash, length and the guest's slot in it), the seats (slot, taken, name), the map, and up to 64 extra bytes (5.7) |
| `Ready` | 4 | guest to host | the guest's nonce alone ("still in the lobby"), or the nonce and the index of the part of the match text it wants |
| `Start` | 5 | host to guest | the guest's nonce, a part index, and up to 1000 bytes of the match text |
| `Loaded` | 6 | | reserved; the sync hash of tick 0 travels in `State` |
| `Input` | 7 | guest to host | the highest tick whose bundle the guest has in order; the number of the first command here; the unacknowledged commands |
| `Bundles` | 8 | host to guest | the number of the next command expected of that guest; the host's tick; the tick of the first bundle here; the unacknowledged bundles |
| `State` | 9 | both | the sender's tick, a pause revision (unused, 0), whether the match is paused (host), an ack of the other side's hashes, and up to 8 `(tick, sync hash)` pairs not yet acknowledged (guest) |
| `Verdict` | 10 | host to guests | a desync (tick and each slot's hash). The codec also has a drop (slot, tick) and an end (reason), which the host does not send |
| `Ping` / `Pong` | 11, 12 | guest / host | a timestamp, echoed. The session answers a `Ping`; `btm-netplay` sends none |
| `Punch` | 13 | host to guest | nothing (5.4) |
| `Bye` | 14 | both | the sender leaves; a guest's in a match: its next command and sync hash numbers, u32 each; the host's: the last tick of its match, u32 (4.6) |
| `Seat` | 15 | guest to host | what to change of the guest's own seat (1 side, 2 colour, 3 team) and the value (5.7) |

`Hello`, `Welcome`, `Lobby`, `Ready`, `Start` and `Punch` have link id 0 and packet number 0 and are tagged
with the hello key; every other type is tagged with the key of its link and direction (6).

Refusal codes of `Welcome`: 1 another protocol, 2 the guest was given another match, 3 the slot is not a free
slot of a person, 4 the match has begun or is full, 5 another build (defined; the host warns instead, 7), 6 other
game data. The join protocol number is 4; a `Hello` of another number is refused with code 1.

A **command** on the wire is a kind byte: 0 `Send`, followed by the payload's length (1 byte, 4 to 112) and the
payload exactly as the presentation module wrote it, unit refs included; 1 `Pause`; 2 `Speed` and the speed (1
byte); 3 `Leave`. The longest command is 114 bytes (a group order is 112 whatever the number of units). In a
packet each command is prefixed by its length, and in a bundle also by its slot (1 byte). A run of empty bundles
is written as its length (4 bytes for any run); one `Bundles` packet stands for at most 1024 bundles.

### 4.4 Reliability and ordering

- `Input` and `Bundles` each carry every item the other side has not acknowledged, oldest first, as many as
  fit, with a cumulative acknowledgement. An item is taken once, in order, by its number, so loss, duplication
  and reordering of datagrams need no other mechanism (`reliable.rs`). Sync hashes travel the same way in
  `State`.
- A peer sends when there is something new, at most once per 10 ms per link, and at least every 100 ms. The
  100 ms packets are the keepalive that holds router mappings open through the match.
- Bounds:

| Bound | Value |
| --- | --- |
| commands a guest may have unacknowledged | 256; a further order is dropped locally with a message. With a mod that raises the unit limit (`specs/engine-play.md`, 4.14), up to 8192 more first wait on the guest until there is room |
| commands of a guest waiting at the host for a bundle | 512; more are discarded. With such a mod 16384, since a control group of 3,200 units is 3,200 commands. When the guest leaves, the oldest 512 go out before its `Leave` and the rest are discarded |
| commands of one slot in one bundle | 64; the rest go to the next tick |
| bytes of commands in one bundle | 1000, so that any bundle fits one datagram |
| bundles a guest holds ahead of its tick | 900 (30 s); more ends the match for that guest |
| sync hashes waiting for an acknowledgement | 64 |

- The room of a bundle is given out a command at a time, slot by slot in turn, so a player who floods delays its
  own commands and not the others'. The bundle is then written in slot order.

### 4.5 Stall, timeout and drop

- Guest: no new bundle for 300 ms while not paused gives the notice "waiting for the host". No valid packet
  from the host for 15 s ends the match on that guest with "connection to host lost".
- Host: while a guest's acknowledged tick is 90 ticks (3 s) behind the last tick closed, the host closes no
  tick and its notice names that guest. A guest silent for the drop timeout (15 s; `--drop-ms N` on
  `btm-netplay`, 0 waits for ever), or behind for 30 s, is dropped: its link is closed and a `Leave` for its slot
  goes into the next bundle with room, after any command of it still queued.
- A guest dropped before the first tick was closed frees its slot and no `Leave` is made.
- Nothing else adapts to a lagging player.

### 4.6 Leaving

- `Leave` for slot *p* in the bundle of tick *t* is delivered on every peer before tick *t*: the core publishes
  `PLAYERS_KILL_UNITS` for *p*, so the player's units are destroyed on every peer in the same tick and the
  rule of 8.5 finds the player out.
- The presentation module's own `PLAYERS_LEAVE_GAME` is not carried as a payload: it names no player and ends
  the match of the machine that applies it. The peer that gives it submits `Leave`. So does a peer whose module
  calls `LeaveMatch` (the exit question's Yes to the main menu). After that one the menus open the main menu; after
  the other, which asks for the desktop, the session ends.
- A peer that stops (the exit dialog, a closed window, the end of the program) sends `Bye` before its socket
  closes. A guest sends it 3 times; the host takes it as a drop "it left" at once (or when what the guest sent before
  it has arrived, below). The host sends a `Bye` to each
  guest that has acknowledged every bundle, and after a moment to every guest, so that a guest plays what it was
  sent before it learns the match is over; the guest's match then ends with "the host ended the match".
- Nothing of a link follows its first `Bye` but more `Bye`s. With its first `Bye` a guest first sends what it
  would send in a pass, whatever the time since its last send: its `Input` (its commands not acknowledged and its
  acknowledgement of the bundles) and its `State` with every sync hash not acknowledged, the hash of its last tick
  among them.
- A guest's `Bye` in a match carries two u32: the number of its next command and of its next sync hash (the lobby's
  `Bye` is empty and awaits nothing). The host drops the guest at once when it has every command and hash below those
  numbers. Otherwise, as when the network delivers the `Bye` before the `Input` or `State` sent ahead of it, the
  host goes on taking the link's `Input` and `State`, sends the guest nothing and does not wait for it, and drops
  it when the last of them arrives or 500 ms after the `Bye`, whichever is first. So the last commands come before
  the `Leave` and the last hash is compared, even when the host plays that tick after the guest has gone.
- With its first `Bye` to a guest the host first sends what it would send in a pass: its `Bundles`, `State` and
  any `Verdict`. A host that leaves closes no more ticks, and every `Bye` it sends names the last tick its own match
  played (its record's last). A guest told `Bye` once it had acknowledged every bundle is then sent nothing but
  `Bye`, in every pass. A guest the host told before that (the `Bye` sent to every guest after a moment) goes on being sent
  the host's passes until it has acknowledged every bundle, so that a bundle lost on the way still reaches it, and
  only `Bye` after.
- A `Bye` with a valid tag of a link the host has closed (a guest's second and third) changes nothing and is not
  counted among the refused datagrams.
- A guest told `Bye` does not end its match at once: it goes on taking bundles and sending its passes until it
  holds every bundle up to the tick the first `Bye` names (for an empty `Bye`, the last tick the host said it
  closed), or until 500 ms after that `Bye`, and only then ends with "the host ended the match", after playing the
  bundles it holds up to that tick and none after it. Later `Bye`s do not move that tick. So a `Bye` that overtakes
  the last bundles, or a forced `Bye` to a guest whose last bundles were lost and are sent again, still lets it play
  exactly to the host's last tick. One limit: a host whose player quits mid-match may have closed ticks ahead of
  what it played, and a guest may have played some of them. Such a guest ends as soon as it takes the `Bye` and
  keeps what it played: its record runs past the host's, and the hashes of those ticks are compared with nothing.
- A peer lost without a `Bye` is found by the timeouts of 4.5.
- In the lobby, a host that leaves sends each guest a `Bye` of its link every 30 ms for 150 ms; a guest shows
  "The host closed the game.". A guest that leaves the lobby sends 3 `Bye` packets and the host frees its seat.

### 4.7 Desync detection

- Each peer computes the sync hash after the load (tick 0), after tick 1, every hash interval (30 ticks;
  `--hash-every N` on the host, sent in `Welcome`) and after the tick the match ends at.
- A guest sends its hashes in `State`. The host compares each with its own for the same tick. On the first
  mismatch it sends `Verdict` with the tick and each slot's hash in every packet to every guest, so every peer
  names the same tick.
- Each peer then writes `desync-<tick>-slot<p>/`: `sections.txt` (the standalone hash of each section of the
  state under the viewer mask), `state.bin` (the state block) and `tick.txt` (the tick named, the tick the dump
  is of, the slot). Two peers' section lists show which section differs. The record is beside it.
- The dump is of the peer's current tick, which is later than the tick named, and the peers' dumps are of
  different ticks.
- The match then ends on that peer ("desync at tick T"). There is no resynchronisation.

### 4.8 The record

Every match over the network writes a record that replays it offline: a text file of lines (`btmrec 1`), written
as the match goes so that a crash leaves a usable part. It holds the peer's own slot, the input delay, the hash
interval, the match text without its `local_player` line (as hex), each command delivered before each tick in
order (in its wire form), each sync hash the peer computed, and the last tick played. The layout is on `Record`
in `lockstep_hook.rs`.

`btm-netplay --game DIR --out DIR --replay FILE [--slot N]` plays a record with no network, as any player of the
match, and compares every recorded sync hash. It exits 0 when the whole record was played and every hash is equal, and 3
when one differs. A record cut off by a crash has no `end` line and is played to the last tick it names. Two peers' records of one match are equal as far as both go.

### 4.9 Pause and speed

- A `Pause` command is never put in a bundle: while the match is paused no bundle is closed, so a bundle could
  not carry the request to go on. The host acts on a pause request when it arrives, its own or a guest's, and
  each request turns the pause over. Any player may pause and any player may let the match go on.
- When a guest leaves or is dropped, the pause it made ends: the exit menu pauses the match, and the one who opened
  it is no longer there to let it go on. A pause is of the player whose request
  made it. Another player's menu, opened and closed, does not take it over.
- While paused the host closes no tick. Its `State` packets say that the match is paused, and each peer's
  notice is "paused by a player".
- A dialog of the presentation module that pauses a single-player match sends `Pause` and so pauses everyone.
- `Speed` is a command in a bundle: every peer writes `gameSpeed` and `effectiveGameSpeed` before the same
  tick (1 to 20; another value is skipped), and the host's clock follows it.

### 4.10 Delivery

`lockstep_hook::apply` delivers one agreed command between two ticks. A `Send` payload is validated (6) and,
when it passes, delivered through `iface_cmds::deliver` with its issuer as the viewed and the local player
(`viewer::as_player`), so a handler that reads either sees what it would see on the issuer's own machine. A
payload that does not pass is skipped on every peer alike and the reason is printed on stderr. `Leave` and
`Speed` act as in 4.6 and 4.9. `Pause` changes nothing in the match.

The kinds a player's `Send` may be are the 13 the presentation module sends (`SEND_KINDS`). None is a chat
line or a change of alliance: chat, console lines and alliance changes during a match are not carried. Allies
are fixed at the setup from the teams (7).

## 5. Session setup

### 5.1 Entering multiplayer

From the menus: section 10. From the command line:

```
btm-playtest --game DIR --host --map NAME [--players N] [--sides ARM,CORE,...] [--teams 1,2,...] [--colors 0,1,...]
             [--ai SLOTS] [--commander-death 0|1]
             (--lan | --advertise IP | --stun HOST:PORT ... | --no-stun) [--port P] [--secret HEX | --secret -]
             [--name S] [--auto-start]
btm-playtest --game DIR --host --scenario FILE ...
btm-playtest --game DIR --join [CODE] [--port P] [--no-stun] [--slot S] [--name S]
             [--net-out DIR]
btm-playtest --version

btm-netplay --game DIR --out DIR --host scenario.txt [--players N] (--lan | --advertise IP | --stun ...) [--lobby]
btm-netplay --game DIR --out DIR --host --map NAME [--players N] [--sides ...] [--teams ...] [--colors ...] [--ai SLOTS]
            [--commander-death 0|1] [--ticks N]
btm-netplay --game DIR --out DIR --join [CODE] [--port P]
btm-netplay --game DIR --out DIR --replay FILE [--slot N]
            [--slot N] [--name S] [--tick-ms N] [--delay N] [--hash-every N] [--drop-ms N] [--to-end] [--ai-mod FILE] [--no-portmap]
btm-netplay --digest FILE
btm-netplay --version
```

- `--join` with no value asks for the code at a prompt, so that the secret is in no shell history or process
  list.
- The join happens before a window is opened, so a code that fails says so at once.
- The host's terminal is the lobby (5.7). `btm-playtest --host` waits for `start` unless `--auto-start` is given;
  `btm-netplay --host` starts by itself when `--players` people are in unless `--lobby` is given.
- With `--map` the host is slot 0 and the match is made from the flags; with a scenario the match is the file's.
  `--players N` counts every seat, people and computer players (2 to 10). `--sides`, `--teams` (0 no team, 1 to 4)
  and `--colors` (0 to 9, all different) give one value per seat, in slot order; `--ai SLOTS` names the seats of
  computer players (not slot 0). The host's terminal can still change all of them before the start.
- `--port P` on a guest binds that port in the place of any free one.
- `--secret -` reads the host's secret, 10 hex digits, from the first line of stdin; the lines after it are the
  host's terminal. `--secret HEX` is seen by other users of the machine in its process list.
- `--to-end` stops a headless match at the tick it ends at (8.5).

**Launched by a lobby.** A program outside btm, such as [btm-lobby](https://github.com/ozgb/btm-lobby), may set a match up and start
`btm-playtest` with it. btm only takes input: the lobby picks the UDP ports and the secret, does STUN, the router's
port mapping and the hole punch (5.3, 5.4, 5.9), builds the invite code with `btm-net` and hands everything over as
arguments and on stdin. `--no-stun` on both sides says the lobby has done this: the host asks no server and its
code holds the `--advertise` address, and a guest makes no reply code. The router's mapping and the punched hole
belong to the port, so btm binding the same port within a second keeps them. btm owns this interface.

```
btm-playtest --game DIR --host --port P --advertise IP --no-stun --secret - \
    --map NAME --players N --sides ARM,CORE,... --teams 1,2,... --colors 0,1,... [--ai 2,3] \
    --commander-death 0|1 --auto-start --name NAME --net-out DIR
btm-playtest --game DIR --join --port Q --no-stun --slot S --name NAME --net-out DIR
```

- Host: stdin's first line is the secret; stdin then stays its terminal (5.7). `--auto-start` begins the match
  when every seat that is not a computer player's has a person.
- Guest: stdin's first line is the invite code (`--join` with no value).

The program prints nothing for the lobby to parse. It gives back its exit status, and `<net-out>/lockstep.txt` holds
a line saying why, to be shown as it is:

| Status | Meaning |
| --- | --- |
| 0 | the match ended normally: decided, or a player or the host left |
| 1 | an error before or outside a match (arguments, game directory, ...) |
| 2 | the match never started: the join was refused or got no answer, or the players never all arrived |
| 3 | the connection was lost during the match |
| 4 | desync (4.7) |

A match has started for a machine once it has played tick 1. A host never reports 3: a guest that goes is a player
who left (4.6). A guest the host removes during the match ends with 0.

A run with `--host` or `--join` first makes the `--net-out` folder and removes the `lockstep.txt` an earlier run left
there, so the file is always this run's. Whatever the status, the run leaves the file with one line: how the match
ended, why it never started, or with status 1 `lockstep: error: <message>`, for an argument error too. A program
that dies of a fault leaves none.

`btm-playtest --version` needs no game directory, prints exactly one line with the version and the short commit, and
exits 0:

```
btm-playtest <version> (<7 hex digits of the commit>[+dirty])
```

for example `btm-playtest 0.1.3 (a7e3c43)`. The version comes from the release tag (`netplay/build.rs`): the
variable `BTM_VERSION` at build time when it is set (the release workflow sets it from the pushed tag), else the tag
`vX.Y.Z` at the commit, else the latest such tag before it followed by `-dev`, else the crate's version followed by
`-dev`; the leading `v` is dropped. `+dirty` says tracked files had changes, and `(unknown)` stands for a build
with no git. The build digest (7) is not printed.

`btm-netplay` takes the same flags and `--version` (its first line `btm-netplay ...`). Its exit status is its own,
for the checks of section 9: 0 the match ended, 2 an error, 3 a desync (or a replay that differs from its record), 4 a
join that failed or any other end. It reads that status back from `lockstep.txt`, which it clears and leaves as
`btm-playtest` does, except after an error in its arguments, where it has no folder to write to.

### 5.2 The invite code

`BTM-XXXX-XXXX-XXXX-XXXX-XXXX`: 20 characters of Crockford base32 (alphabet `0123456789ABCDEFGHJKMNPQRSTVWXYZ`),
100 bits (`net/src/invite.rs`). It is read ignoring case, spaces and dashes, with `O` read as 0 and `I` and `L`
as 1, with or without the prefix.

| Bits | Content |
| --- | --- |
| 2 | the format, 1 |
| 1 | the host's router forwards its port (5.9): no reply code is needed |
| 1 | the host's router maps per destination (5.3) |
| 32 | the host's IPv4 address |
| 16 | the host's UDP port |
| 40 | the session secret, random, made when the host starts |
| 8 | a check: the CRC-8 (polynomial 0x07) of the 92 bits before it |

- The check refuses every slip of one character before anything is sent. The other refusals: not 20 characters, a
  character no code has, another format, an address nothing can be sent to. A code of 32 characters (an
  earlier form) is refused as from another version of the program.
- **What it holds in the clear:** the host's address and port and the secret. Base32 is an encoding, not
  encryption. The program says so when it prints the code.
- The secret is never a key itself: `mac::stretch` makes the session's keys from it (6).
- **Lifetime:** the secret lives as long as the host's session. No join is accepted once the match's clock has
  started.
- **IPv6** is not carried.
- A **reply code** (5.4) has the same form, with the guest's address and the same secret.

### 5.3 STUN

- Used by a host that gives none of `--lan`, `--advertise` and `--no-stun` (from the menus: "over the
  internet"), and by a guest that makes a reply code (5.4).
- Servers: `--stun HOST:PORT` may be repeated and replaces the defaults, `stun.l.google.com:19302` and
  `stun.cloudflare.com:3478`. From the menus the environment variable `BTM_NET_STUN` names others (a test knob).
- Before the first request the program says which servers it is about to ask and that they will see this
  machine's public IP address and nothing else. From the menus this is a box with OK and Cancel.
- What is sent: an RFC 5389 Binding request of 20 bytes, the fixed header and a random 96-bit transaction id. No
  name, no attribute, nothing of the game. The answer's XOR-MAPPED-ADDRESS is read, MAPPED-ADDRESS only when the
  other is absent. Message integrity and the fingerprint are not checked.
- The requests go from the game socket itself to every server at once, and again after 0.5, 1.5 and 3.5 s. The
  wait ends 1 s after the first answer, when every server has answered, or after 7.5 s. With no answer and no
  port mapping the host fails with "no STUN server answered".
- Two servers that report different addresses mean a router that maps per destination. The host is told, and
  the flag is set in the code; a guest that reads the flag is told that joining works only if the host
  forwarded its port.
- While the lobby is open the host asks the servers that answered again every 5 s, which keeps the router's
  mapping alive. If the answer names another address, a new code is printed with the same secret.
- A response is read with every length checked, and is taken only from a server that was asked and only with the
  pending transaction id.

### 5.4 Hole punching

One socket per peer for everything, bound once. The same socket and port are used for the join, the lobby and
the match.

1. Host: binds, learns its outside address (5.3, 5.9, or the flags of 5.6), prints the code, and listens.
2. Guest: decodes the code and sends `Hello` to that address every 250 ms, for 20 s.
3. If the host's firewall and router let the `Hello` in (a forwarded or mapped port, a full-cone router, a
   public address, the same network), the host answers `Welcome` to the address it came from and the link is up.
4. If no `Welcome` came after 5 s, the guest asks STUN for its own outside address and shows a **reply code**:
   that address with the session's secret. It goes on sending `Hello`, for 60 s in all. The person sends the
   reply code to the host by the channel that carried the invite. No reply code is made when the invite's
   address is private (the same network) or the invite says the host's router forwards the port, or with
   `--no-stun`: there the guest gives up after 20 s.
5. The host is given the reply code (a line on its terminal, or the room's message box). When it is a code of
   its own session it sends `Punch` to that address every 250 ms for 20 s. The host's router then has a mapping
   towards the guest and the guest's next `Hello` gets in; step 3 follows. A code of another session, or a line
   that is no code, is said to be so.
6. Once the link is up both sides send at least every 100 ms (4.4), which keeps both mappings alive.
7. A link follows a peer to a new address only on the **newest** valid packet of the link. A captured packet
   that never arrived is still valid when a stranger sends it, and must not turn the link towards the stranger.

A join that ends without a `Welcome` says "no answer from the host's address", or "the host's address answers,
but not with a welcome", or "the host answered but refused: REASON".

### 5.5 What works and what does not

| Host | Guest | Result |
| --- | --- | --- |
| public address, forwarded port, or a port its router mapped (5.9) | anything, a router that maps per destination included | works at step 3 |
| full-cone router | anything | works at step 3 |
| address- or port-restricted router | a router that maps independently of destination | works with the reply code |
| restricted router | router that maps per destination | fails: the port the guest uses towards the host cannot be known in advance |
| router that maps per destination, no forwarded port | anything | fails; the host is told when it makes the code |
| same network as the guest | | host with `--lan` or "on the local network"; the host's firewall must let the program in |
| UDP blocked | | fails: "no STUN server answered" on the host |

There is no relay through a third party. The star makes the host the relay for the guests.

### 5.6 LAN, localhost and direct address

- `--host --lan` makes the code from this machine's address on its network, found with a UDP socket's
  `connect` and `local_addr`, which sends nothing. No STUN server and no router is asked.
- `--host --advertise IP` makes the code from the address given: a public address, a port forwarded by hand
  (with `--port P`), or 127.0.0.1, which also binds the socket to loopback.
- A guest always joins with a code. `btm-netplay --join 127.0.0.1:PORT --secret HEX` is a test knob and refuses
  an address that is not loopback.

### 5.7 The lobby

A guest that is welcomed waits in the lobby and loads nothing. It sends `Ready` with its nonce every 250 ms; the
host answers each with a `Lobby`. A guest that hears nothing for 15 s leaves with "the host stopped answering in
the lobby".

The match is one of two kinds: **generated** from the host's flags or the menus' room (a map, sides, options),
or a **scenario file**'s. Seats, sides, colours, teams, computer players, the map and the options can be changed
only for a generated match and only until the start.

The host's commands, typed on its terminal or sent as the same lines by the menus' backend:

| Line | Effect |
| --- | --- |
| `players` or an empty line | lists the lobby |
| `start` | fixes the match and starts it when everyone has loaded |
| `map NAME` | changes the map, checked against the `.ota` files of the game data's `maps` |
| `kick SLOT` or `kick NAME` | removes a guest: it is sent a `Lobby` that says so 3 times and again whenever it asks, and its seat is free |
| `computer SLOT`, `open SLOT` | puts a computer player in an open seat, and takes it out |
| `side SLOT ARM\|CORE`, `color SLOT 0-9`, `team SLOT 0-4` | a seat's side, colour and team (0: no team) |
| `option commander_death 0\|1`, `option start_positions fixed\|random`, `option mapping 0\|1`, `option los 0\|1\|2` | the match's options |
| a reply code | starts the punch of 5.4, step 5 |

- **Seats.** A guest takes the slot it asks for or the lowest free one; a seat given to a computer player is not
  a guest's to take, and a guest that finds no seat is refused as full. The same `Hello` again gets the same
  `Welcome`.
- **Colours** are 0 to 9 and distinct among the seats taken: a seat that is taken keeps its colour when no other
  taken seat has it, otherwise it gets the lowest free one. **Teams** are none or 1 to 4; the same team is
  allies.
- **A guest's own seat.** A guest asks for a change of its side, colour or team with a `Seat` packet, tagged
  with the key of its link and numbered from 2^32 up. The host takes only one newer than the last and only for
  that guest's seat, validates it (range, colour free), and its next `Lobby` shows the result. The guest sends
  each change 3 times.
- **The extra bytes of `Lobby`** (generated matches; at most 64): commander death, fixed start positions,
  mapping, line of sight, the number of seats, then for each lobby slot its side (0 ARM, 1 CORE), colour, team
  and whether it is a computer player's.
- **Start.** A generated match needs two seats taken, by people or computer players, and is refused when
  everybody is on one team. At the start the players present are numbered again in the order of their lobby
  slots (`fix_match`), so no slot of somebody absent is in the match and a guest's slot may change. A scenario
  file's match keeps its slots; a seat nobody took stays idle. Every match text gets the players' names (7).
- **After the start** the host's `Lobby` names the match text's hash, its length and the guest's slot. The guest
  fetches the text in parts of 1000 bytes (`Ready` with a part index every 100 ms, answered by `Start`; 20 s
  at most) and checks it against the hash. Then every peer loads (7, "Before tick 1").
- The host's window opens only after the start when hosting from the command line.

### 5.8 Finding games on the local network

`net/src/discover.rs` (the messages) and `netplay/src/discover.rs` (the sockets). Query and answer, not
announcements. Only the menus use it.

- While Select Connection is open the guest sends a query every second to 255.255.255.255 and to the /24
  broadcast address of this machine's private address, on **UDP port 40917**.
- A host "on the local network" listens on that port, bound with `SO_REUSEADDR` on Windows and Linux so that
  several hosts on one machine all hear a broadcast (elsewhere a plain bind), and answers the asker directly
  from that port. A host over the internet does not listen. When the port cannot be bound the game still hosts
  and its room says the others cannot see it.
- The query is exactly 160 bytes: `BTMD`, version 1, kind 1, an 8-byte number the guest chose, zeros. It is as
  long as the longest answer, so an answer is never a bigger datagram than what asked for it.
- The answer is at most 160 bytes: `BTMD`, version 1, kind 2, the query's number, the seats taken and in all,
  the host's name (at most 20 bytes), the map (at most 32 bytes), the invite code (28 characters). It must be
  exactly one well-formed record with a code whose check holds, and must carry the number of one of the guest's
  last three queries.
- A host answers at most 10 a second (bursts of 20) and one asker at most every 250 ms.
- A match that has begun is answered as full. A host that leaves sends everyone who asked in the last 4 s a
  full answer, which takes it off their lists at once. A game not heard of for 3.5 s is taken off the list.
- The backend keeps at most 8 games, in the order they were found; the screen shows 3.
- The guest joins at the address the answer came from, with the port and the secret of the code.

### 5.9 The router's port

`net/src/portmap.rs` (the messages) and `netplay/src/portmap.rs` (the sockets). A host over the internet asks its
own router to forward its UDP port, beside the STUN probe and within about 2 s. `--no-portmap` asks no router.

- **NAT-PMP** (RFC 6886) to the default gateway on UDP 5351. The gateway is found with `GetBestRoute` on Windows
  and `/proc/net/route` on Linux; on other systems NAT-PMP is not tried.
- **UPnP IGD**: an SSDP search to 239.255.255.250:1900, then HTTP to the device that answered, which must be at a
  private address: its description, then the SOAP actions `GetExternalIPAddress` and `AddPortMapping`.
- PCP (RFC 6887) is not implemented.
- Both are tried at once and the first that maps the port is kept. The lease asked for is 3600 s; the mapping is
  renewed at half of what was given and deleted when the session ends.
- The mapping is used only when the outside address the router gives is the one STUN saw; otherwise another
  router is in the way. When no STUN server answered, the mapping's address is used.
- With a mapping the code holds the forwarded address and the "forwards" flag, and a guest of that code is never
  given a reply code. The STUN keepalive then makes a new code only when the IP address changes.
- Not covered: a host behind two routers, or behind a router with neither protocol (or with them turned off), or
  one that maps per destination. There the guest's reply code is the way.

## 6. Security and privacy

Threats considered: a stranger who can send UDP to a peer, an observer on the path, and a hostile invited peer.

- **Keys.** The code holds a 40-bit secret. Once a session (the host at its start, a guest at its join)
  `mac::stretch` makes the session's key material from it: 400,000 rounds of keyed BLAKE3 over the secret and
  the round number, from a key derived from the code's format and the secret; about 30 ms in a release build,
  the same on every machine. The hello key is derived from that alone. The key of each direction of a link is
  derived from it, both nonces of `Hello` and `Welcome`, an X25519 exchange, and the direction: each end makes
  a new X25519 key for the link, sends its public half in `Hello` or `Welcome`, and mixes the shared value into
  the link's keys. Every member has the secret and the nonces travel in the clear, so without the exchange a
  member who saw another's join could make that link's keys and send as that player. A public key of small order
  (a shared value of zeros) is refused. The exchange is not authenticated beyond the hello key: a member who can
  stand between a guest and the host, and change their packets, can still take the link; one who only sees them
  cannot.
- **Tags.** Every datagram ends with an 8-byte tag, the first 8 bytes of a keyed BLAKE3 hash of the datagram
  before it. A datagram with a wrong tag is dropped and counted. Without the secret a packet cannot be forged,
  whatever source address it claims.
- **Online guessing.** A wrong `Hello` gets no answer. A source (address and port) that sends 20 hellos with a
  wrong tag within 10 s is not heard for 60 s. Each try costs the guesser one `stretch`.
- **Offline guessing.** Someone who captures one packet of a session can try the 2^40 secrets offline, each try
  costing one `stretch`. Finding the secret lets them forge packets of that one session (join a free seat, or
  send as a guest's link what that guest could send) while it lasts. It does not let them read anything the
  code did not already show, reach another session, or make a peer apply an invalid command.
- **The reply code holds the secret too**, so it must travel only by the channel that carried the invite. The
  program says so where it shows the reply code.
- **Replay.** The packet number is under the tag. A number is taken once; one 64 or more below the highest taken
  is refused. A captured packet whose original never arrived can be taken once: it is the peer's own packet,
  late, and carries only what the peer's next packet carries anyway. The lobby's `Ready`, `Lobby` and `Start`
  have no packet number, so a captured `Ready` can be sent again by anyone. The host answers a `Ready` only at
  the address the guest's `Hello` came from or where its link's packets come from now, never at an address the
  sender claims, so it cannot be turned on a third party. A `Seat` must be newer than the last one taken.
- **Amplification.** A peer answers only datagrams with a valid tag. STUN requests go only to the configured
  servers; a discovery answer is never larger than its query and is rate limited (5.8).
- **Malformed input.** Datagrams above 1200 bytes or below the header size are dropped unread. Every decoder
  checks each length, count and enum against the body before use, allocates nothing a field sizes beyond the
  bounds of 4.4, takes a body only when it ends exactly, and does not panic: a parse error drops the packet.
- **A hostile invited peer** has the secret, so it is checked as a player (`lockstep_hook::validate`):
  - the slot of a command is the link's slot, set by the host, never read from the peer;
  - the payload's kind must be one of the 13 and its size the kind's size;
  - a group order's first unit must be the issuing player's first unit, its unit set may not leave the player's
    range, and its target must be a unit or none;
  - a single-unit command's unit must be in the issuing player's range; a build count must be within -1000 to
    1000 and its name must end;
  - a `from` or `player` field must be the issuing slot and a `to` field a player who plays; a transferred
    amount must be finite and not negative;
  - `PLAYERS_SET_STORE` (sets a store to any amount; the interface sends it for a debug key only) and
    `PLAYERS_LEAVE_GAME` (4.6) are refused outright.

  The check is a pure function of the payload, the slot and the state, run by **every** peer before delivery, so
  the result is the same everywhere, a refused command is skipped on every peer alike, and a hostile host
  cannot make a guest apply what it would refuse.
- **What cannot be prevented.** Lockstep gives every peer the whole state, so a modified client can see the
  whole map and the others' orders as they are applied. It cannot change another player's units. It can desync
  itself, which is detected.
- **A hostile host** can refuse, drop, delay or reorder commands and sees every guest's address. Guests must
  trust the host as much as they trust the person who invited them.
- **What a peer learns.** The host learns each guest's address and port, name and the two digests. A guest
  learns the host's address (it is in the code) and the names and seats in the lobby. Guests do not learn each
  other's addresses: nothing travels between them. A STUN server sees the public address of whoever asks it.
  Anyone on the local network can ask a host "on the local network" for its name, map and invite code (5.8).
- **No encryption.** An observer on the path sees addresses, names and commands in the clear.
- **Text from peers.** Names are cut to 20 bytes and control characters are replaced before they are shown or
  written into the match text; map names and reasons are cut and cleaned likewise. No path is made from a
  peer's text (3.6).

## 7. Match configuration

The match is described by a **match text** in the scenario format (`core/src/play/scenario.rs`), because the
core turns one into a match and a headless run can replay it. It is at most 4096 bytes. `local_player` is not in
it: each peer adds its own slot, the one thing that differs.

- **Generated matches** (`Generated` in `netplay/src/lib.rs`): the map, three seeds (game, computer draws and
  view) drawn by the host from the system's random source, the options (commander death 0 or 1, start
  positions fixed or random, mapping, line of sight), and for each player its controller (human or ai), side,
  colour and team. A colour is written only where it is not the slot's default and a team only where there is
  one.
- **Names.** `playerN.name NAME` for each player that has one (at most 20 bytes, no control characters). A
  player with no name keeps the default.
- **Teams.** `playerN.team`; players of one team are allies for the whole match.
- **Computer players** are slots with `playerN.controller ai`; every peer runs them itself.
- **Game type** 2, the skirmish. In game type 3 the features module refuses weapon damage unless the viewed
  player is the host, and nobody is viewed during a tick (8.3).
- `commander_death 2` (the respawn) is the local player's logic in the players module and does not run (8.3).
- **Build digest:** a hash over the join protocol number, the commit the program was built from with whether
  the tree had changes (`netplay/build.rs`), and the hash of each built-in module binary in a fixed order, the
  `mp` build of the presentation module included. The `mods` builds of the presentation module and the client
  Lua module are left out: they are each player's own choice and reach the match only as commands, which every
  peer applies alike. A guest's differing build is a warning, not a refusal: the
  host takes the guest and says so on its terminal and in its room. The short commit is printed when hosting
  and joining.
- **Data digest:** a hash over the sorted names (lower case) and sizes of the archives in the game directory
  (`.hpi`, `.ufo`, `.ccx`, `.gp3`, `.gpf`). Contents are not hashed. A guest whose data digest differs is
  refused at `Hello` with that reason; `BTM_NET_ALLOW_MISMATCH` set on the host takes the guest all the same.
- **Computer-player mod.** A match text may hold `ai_mod <hex digest>` and `ai_mod_players <slots>`. A host
  with no file of that digest (`--ai-mod FILE`) does not start; a guest with none, or with another file, is told
  so, leaves, and tells the host with a `Bye`. Only the check exists here: the mod is not loaded.
  `btm-netplay --digest FILE` prints a file's digest. The scenario parser accepts and ignores the two keys.
- **A guest given a scenario of its own** (a test path) sends its hash in `Hello` and is refused when it is not
  the host's.
- **Before tick 1.** Every peer loads the match and gives its hook the sync hash of the loaded state as tick 0;
  a guest sends it to the host. The host starts its clock only when the match is fixed, every player of it has
  joined, and its own and every guest's tick-0 hash has arrived. A guest's hash that is not the host's is a
  desync at tick 0 (4.7), before anyone has played. The digests give a readable reason early; the hash at tick
  0 is the check.

## 8. The viewer

### 8.1 Why

The modules keep one viewed player (`Game.playerIndex`) and one local player (`Game.localPlayer`), and part of
the logic reads them: a unit's radar, sonar and jammed bits are the viewed player's, the visibility tests read
the viewed player's bit of the mask, and a defeat is acted on for the local player. Two machines that each view
their own player would compute different matches.

### 8.2 The rules

`core/src/play/viewer.rs`. Off unless a match between people turns it on (or `CORE_VIEWER=follow`, for the
checks). No module is changed: the hooks are the start and the end of a tick's logic, the place every slot
call passes and the place every effect is published. While it is on:

1. **Between turns nobody views and nobody is local.** At the start of the tick's logic `Game.playerIndex` and
   `Game.localPlayer` become 10 (`NOBODY`). Index 10 is the neutral player record after the ten, which the
   modules treat as "no player": no unit belongs to it and no sight sets its bit.
2. **In the players pass each player is viewed in its own turn.** From `ai.UpdateSquads(p)` to the end of player
   *p*'s turn the viewed player is *p*, so the module's own pass computes *p*'s sensors, unit index and radar
   for *p*. The two radar snapshots are the display's and are made only in the turn of the seat; for another
   player the core makes the one state write the slot makes whether or not it takes a snapshot. Before the
   seat's `RecordRadarMapped` the core sets the map changed flag (`viewDirtyFlags_142f1` bit 2), so the seat
   gets a mapped snapshot at every 30-tick update: the flag is set only by sights of the viewed player, most
   sights move while another player or nobody is viewed, and the other players' turns clear it, so left alone
   it misses the seat's exploring and the minimap's fog stops following the battle view.
3. **A call that names a player is answered for that player.** Around `los_radar.IsUnitVisibleToPlayer`,
   `los_radar.IsPointVisible` and `map.CanBuildAt` the viewed player is the player passed, and around
   `orders.GetOrderType` the player of the unit asked about.
4. **Each player has its own radar, sonar and jammed bits.** The core keeps bits 8 to 10 of `Unit.flags` for
   every viewer and unit and puts a viewer's bits into the units while that viewer is viewed. A unit that is
   made gets, for every viewer, what its making gives the viewed player (bit 9 for its owner). What the load
   left in the units is dropped at first use, because it was computed for the seat.
5. **A unit that dies leaves its own player an eyeball.** The units module publishes one only for the viewed
   player's unit; for another player's unit the core publishes the same event with the owner viewed.
6. **A script's effect is made whoever looks**, so the model a script poses is the same on every machine.
7. **After the tick the seat is put back**, with its bits, for the display and for whatever runs between two
   ticks. The core then makes the `displayTimer` write of `specs/engine-play.md` 4.4 for the seat, which the tick
   made for nobody.

A command is delivered inside the same regime with its issuer as the viewed and the local player
(`viewer::as_player`, 4.10); fixtures and `Leave` are applied with nobody.

### 8.3 What the modules read with nobody viewing

| Read, in the middle of a module's pass | With nobody viewing or local |
| --- | --- |
| units, death: an eyeball when the owner is viewed | never from the module; rule 5 gives every owner one |
| units, a unit's making: bit 9 when the owner is viewed | never; rule 4 keeps the bit per viewer |
| units, the credit of a kill in game type 3: the local player's shared vision | player 10 shares vision with nobody: the loss is always counted |
| units and weapons: the activity event when the killer, attacker or victim is local | never recorded (a display event) |
| players: victory, defeat, the respawn and watch mode of the local player | never run; the lockstep layer decides the end (8.5) |
| players, the pass: the radar passes for the viewed player | every player, by rule 2 |
| features, a hit in game type 3: refused unless the viewed player is the host | player 10 is no host, so a match uses game type 2 (7) |
| the engine's `displayTimer` write | made for the seat after the tick (rule 7) |

The display runs with the seat put back, so it draws the seat's fog, radar and resources. It does not get the
events of the fourth row, and it gets every script effect.

### 8.4 The sync hash

`lockstep::sync_hash` is the judged state hash computed with the seat's fields put to fixed values in place and
put back after, so no judged output is affected. Masked: `Game.localPlayer`, `Game.playerIndex`, each player's
`displayTimer`, and bits 8 to 10 of each unit's `flags`. Everything else is hashed, the unit index of los_radar
included. `sync_sections` gives the standalone hash of each section under the same mask (for the dump of 4.7).
`CORE_SYNC_NOMASK=1` masks nothing, and `core/src/play/syncdiag.rs` writes raw state dumps and a file of sync
hashes (`CORE_STATEDUMP_DIR`, `CORE_STATEDUMP_TICKS`, `CORE_SYNC`); both are debug aids.

### 8.5 Defeat and the end of the match

The players module decides a defeat and the end of a match for the local player only, so the lockstep layer
decides both from the state every peer shares (`lockstep_hook::standing`), by the module's own rule for a
skirmish: a player is out when it has no unit left after having had one, and the match is over when no two
players still in are enemies. A commander's death takes its player's units with it when the match's option says
so; that is the units module's and shows here as a player with no unit. A match in which no unit has been made
is not over.

A decided match does not end at once: as in a single-player match, the module's countdown runs first
(`lockstep_hook::Ending`; the rule is in `specs/engine-play.md`, 4.8). It is counted after tick 1 and every 30th tick,
so the match ends 150 to 179 ticks after the one it was decided at, or at the scenario's last tick when that comes
first, as the host closes no tick after it. Those ticks are played like any other. If the host leaves during them or
its connection is lost (`Lockstep::host_gone`), the match ends at the last tick played with the result it had: a loser
who leaves does not take the win away. Any other break-off gives no result.

The sync hash of the tick the match ends at is compared like any other, so the peers agree on the tick.
Then, in the windowed loop, the core sets `endGameFlags` (ended, and won or lost) and `endGameVictory` for the
seat and gives the display the end as a single-player match does; the window stays with what the module shows
after a match. A defeated player's machine keeps computing the match until it ends. A headless match
stops at the end only with `--to-end` (`CORE_LOCKSTEP_END`).

## 9. Checks

The tools are in `netplay/tools/`; their scenarios in `netplay/scenarios/`. Every socket a check opens is on
loopback; none contacts a real STUN server, router or other machine.

### 9.1 Single player is unchanged

`check_single_player.sh BASE_CORE NEW_CORE GAME_DIR OUT_DIR [scenario ...]` plays each scenario with a `core`
built from `main` and one built from the branch and requires `trace.txt` and `events.txt` to be byte-identical.

### 9.2 Unit tests of `btm-net` (no sockets)

`cargo test` in `net/` (`tests.rs`, `tests_join.rs` and the modules' own):

- keys and tags; the packet codec (a round trip of every type; flipped bits, prefixes, oversized and random
  input refused; a packet number taken once and within the window); the bodies and each decoder's bounds;
- the sequencer: the order, a late command in a later bundle, the host's commands held back, the bounds, the
  shared room, a leave once and after what the player gave, a pause in no bundle;
- a match of three peers over a simulated link with a seeded generator (loss, duplication, delay, reordering):
  every peer plays the same bundles and every command is delivered exactly once, in order;
- a drop at one tick on all peers; a wrong sync hash named at the next hash tick; a stranger's noise, forged and
  captured packets changing nothing; the limit of waiting commands and the stall;
- the join and lobby messages; the invite code (the forms a person types, every single-character slip, another
  version, bad addresses); the STUN codec against the sample response of RFC 5769; the discovery and
  port-mapping codecs with malformed input.

`net/fuzz` holds a `cargo fuzz` target (`datagram`) for everything that reads a stranger's bytes. It is part of no
build and needs a nightly toolchain.

### 9.3 The lockstep check (no network)

`lockstep_check.py`, on the headless core with `CORE_LOCKSTEP`, for each scenario:

- **record / replay:** a match recorded as player 0 with a delay of 2 replays as every human player with every
  sync hash equal to the record's;
- **equal:** with a delay of 0 the sync hash of every tick equals that of the same scenario with its orders
  applied as scripted lines, so a command delivered through the hook does what the order did;
- **poke:** one byte of state changed during a replay is reported as a desync at the next hash tick;
- **over:** with the match set to stop at its end, the recording and its replays stop after the same tick,
  name the same player as still in, and agree on the last hash;
- **kinds:** a hand-made record gives each of the 13 kinds, a speed and a leave; the payloads no player may send
  are refused on every replay and nothing else is.

Unit tests in `lockstep_hook.rs` cover validation, the wire form, the record's parser and the hook `Local`.

### 9.4 Processes on localhost

`netplay_check.py`: processes of `btm-netplay` on 127.0.0.1, each giving only the orders of its own slot.

- two and three peers: every peer reaches the last tick, the records are equal, and the host's record replays
  offline as another player;
- the same through a proxy that loses, doubles and delays datagrams;
- one of three peers killed mid-match: the host drops it and the two that stay end in sync;
- a stranger sending noise and copies of real packets to the host's port: the same match;
- one byte of a guest's state changed: both peers stop, name the same tick and write a dump;
- joins: by invite code, with `--lan`, with another scenario or another secret, another build and other data
  (test knobs `BTM_NET_TEST_BUILD_SALT`, `BTM_NET_TEST_DATA_SALT`), the lobby's commands, the computer-player
  mod's digest;
- fake STUN servers on loopback: a code made from their answer, two that disagree, one that does not answer,
  the keepalive; the reply code and the punch against a host that hears no hello (`--deaf`).

### 9.5 Real networks (manual)

Not automated. What only people on real networks can show: the same network with `--lan` and with the menus' list
(a real broadcast, real firewalls); home router to home router, with the router's port mapped and with the reply
code; a host with a forwarded port and a guest on a mobile carrier; a host on a mobile carrier; three players; a
match of 30 minutes (stalls, a mapping that expires); Windows against Linux.

### 9.6 The viewer check

`viewer_check.py` plays every scenario and variants of them (the settings of mapping and line of sight,
commander death, game type 3, other seeds, the presentation module loaded) once for each human player as the
local one with `CORE_VIEWER=follow`, and requires the sync hash to be equal at every tick and every run to reach
the same last tick. `viewer_study.py` plays one scenario once per local player with the state dumps of 8.4 on
and reports which bytes of the state differ, named by record and field.

### 9.7 The windowed loop

`playtest_check.py`: two `btm-playtest --headless` processes, host and guest by invite code, the presentation
module loaded and a script of mouse and key input. Each player's order is in the record; the records are equal
as far as both go; the pause key pauses and releases both, with the notice on both; players at different sizes
have equal records; and the host's record replays in the headless core with no presentation module, so the
windowed loop computes the match the headless loop computes.

### 9.8 The screens

`screens_check.py`: two `btm-playtest --headless --realtime` processes go through the game's own menus by
scripted input (10). A file stands for the clipboard and the host's code holds 127.0.0.1. Cases: hosting,
joining with a pasted code, the room, two matches in the same processes with the score screen between, the
pause notice, the options, sides, colours, teams and computer players, the map selector, a reply code, a
mistyped code, a host that is gone, a removed guest, the host or a guest leaving the room, another build,
hosting over the internet against a fake STUN server, the found games' list, and the router's port against
fake NAT-PMP and UPnP devices. Screenshots of each screen are written for a person to look at.

### 9.9 Test knobs

| Variable | Effect |
| --- | --- |
| `BTM_CLIPBOARD_FILE` | a file stands for the clipboard |
| `BTM_NET_STUN` | the servers the menus ask |
| `BTM_NET_TEST_ADVERTISE` | the menus' host puts this address in its code |
| `BTM_NET_TEST_SCENARIO`, `BTM_NET_TEST_TICKS` | the menus' host plays this scenario; the room's match ends at this tick |
| `BTM_NET_TEST_DISCOVER` | loopback addresses stand for the broadcast (never the real port): a host listens on the first, a guest asks every one |
| `BTM_NET_TEST_GATEWAY`, `BTM_NET_TEST_UPNP` | a fake NAT-PMP gateway; a fake SSDP responder |
| `BTM_NET_TEST_BUILD_SALT`, `BTM_NET_TEST_DATA_SALT` | make a digest differ |

A run with any of the clipboard, STUN or `BTM_NET_TEST_` knobs and no discovery knob neither asks nor answers
discovery queries. A host whose STUN servers are all on loopback asks no router unless a port-mapping knob is
set.

## 10. The in-game screens

### 10.1 What the player sees

`btm-playtest` with no network option: the main menu's MULTI opens Select Connection, which lists "Host a game
on the local network", "Host a game over the internet", "Join a game with an invite code", and under them the
games found on the local network (5.8). The name box, the invite code box (with paste), the battle room with
four seats, the match, the score screen with the players' names and the main menu again follow; another match
can be hosted or joined in the same process. A failure is a message box whose button returns to Select
Connection. The players' guide has the detail.

In the match the notice of the session ("paused by a player", "waiting for the host", "waiting for NAME",
"waiting for the others to load") is drawn where the pause banner is: the game's own picture for a pause, a
line of text for a wait. The module's own pause request draws nothing then: any player's request turns the one pause over
(4.9), so a player's own says nothing of whether the match stands.

### 10.2 Two builds of the presentation module

- The cargo feature `mp` in `presentation/Cargo.toml`. Everything multiplayer adds to the module is behind it.
- `playtest/build-modules.sh` builds the module twice: to `core/modules/presentation.wasm`, and with
  `CARGO_FLAGS="--features mp"` to `core/modules/presentation_mp.wasm`.
- The plain binary holds panic locations by line number. So that it stays byte-identical, every hook in an
  existing file of the module is written on the end of an existing line, behind `#[cfg(feature = "mp")]`: an
  added or removed line in those files changes the plain binary. The screens are in
  `presentation/src/fe_net.rs`, which only the `mp` build compiles.
- `presentation/manifest_mp.json` holds only what the `mp` build adds to the module's manifest (the group
  `netlobby`'s major and its four imports). `build-modules.sh` merges it into the plain manifest and embeds
  the result in `presentation_mp.wasm`; an addition that overlaps the plain manifest fails the build.
- With the core's feature `mods` there are two more, `presentation_mods.wasm` and `presentation_mp_mods.wasm`, made the same way with
  the feature `mods` and `presentation/manifest_mods.json`. A machine loads them when client mods run (`specs/client-lua.md`).
- The core embeds both binaries (`core/src/play/machine.rs`). `machine::use_presentation_mp(true)`, which
  `btm-playtest` calls, makes later machines load the `mp` one; `core play` and every judged path load the plain
  one. The core declares the group `netlobby` in memory (`netlobby::declare`) only for a machine that loads
  the `mp` build; `core/manifest.json` does not know it. The build digest covers both binaries (7).

### 10.3 The channel: the import group `netlobby`

The module cannot open a socket. `core/src/play/netlobby.rs` resolves the group to a backend the host program
installs (`netlobby::install`, the trait `NetLobby`). With none installed `State` gives no record, `Act`
refuses and the clipboard is empty. A match with no menus (`--host`, `--join`) has `MatchNotice` of `menu.rs`, which
gives a record of phase 4 with the session's notice alone and refuses the rest; Select Connection takes that phase for no
backend. The calls are pull style, so that text of any length passes:

| Call | What |
| --- | --- |
| `State(buf, cap) -> len` | the session as the module must show it, as one record. The whole record's length; it is written only when it fits `cap` |
| `Act(kind, a, b, ptr, len) -> ok` | asks the backend to do something; the text is at most 4096 bytes |
| `ClipboardGet(buf, cap) -> len` | the clipboard's text |
| `ClipboardSet(ptr, len) -> ok` | puts text on the clipboard |

The backend is `MenuLobby` in `netplay/src/menu.rs`. It is the lobby of `connect` (5.7) driven by calls:
`connect` runs on a thread of its own, the host's lobby commands and a guest's seat changes are sent to it as
the lines of 5.7, and what the lobby has to show comes back in a `Panel` both sides share. It keeps the
player's name in `player-name.txt` and at most 24 message lines of at most 48 characters.

The record of `State` is version 3, little endian, and the module reads it with bounds checks. Its layout is in
the header of `menu.rs`: the phase (idle, being set up, the battle room, starting, in the match, failed, over),
the role, this machine's lobby slot, a revision, flags (Start may be pressed, the player has a name), the four
options, seven strings (the player's name, the invite code, the reply code, the map, the match's notice, the
failure, the notice before hosting over the internet), the seats (slot, whose it is, side, colour, team, name),
the room's message lines, and the games found on the local network.

The kinds of `Act`: 1 host on the local network, 2 host over the internet (after the notice was accepted), 3 join
with a code, 4 set the name, 5 set the map, 6 set an option, 7 set a seat's side, 8 remove a guest, 9 start, 10
give a reply code, 11 leave, 12 the score screen was left, 13 a failure was acknowledged, 14 copy the code again,
15 set a seat's colour, 16 set a seat's team, 17 put a computer player in a seat or take it out, 18 Select
Connection is open or closed, 19 join a game of the found list, 20 check a code without sending anything.

### 10.4 The core's loop

`live::run` runs the menus as for a single-player session. Each frame of the menus it asks the backend for a
match (`NetLobby::take_match`); when one is fixed it gets a `NetStart`: the match text with this machine's
`local_player`, the hash interval, the dump directory and the hook. The match is played by `net_match` on a
machine of its own (3.3) while the menus' machine waits, so two instances of the presentation module are alive
during the match. The match's machine takes the host screen's size and the menus' machine puts its own back
after.

When the match is decided the end screens run; the player leaving the score screen (`NetLobby::left_score`)
ends the loop. The hook is dropped, which says goodbye and ends the network thread, and the backend is told
with `NetLobby::match_over(why, failed)`; `failed` is set for a lost connection or a desync, which the menus show
as a message box. The menus then run again. When `btm-playtest` ends while a room is open it asks the backend
to leave and waits 300 ms for the goodbyes.

### 10.5 The screens in the module

`presentation/src/fe_net.rs` draws what the record says and asks for what the player clicks. It uses the game's
own GUI files:

| Screen | File | Notes |
| --- | --- | --- |
| Select Connection | `SELPROV.GUI` | the three ways in, then the found games, in the order they were found; a row stays put while its game is there. The box has six rows, so three games show |
| the name box, the invite code box | `TCP.GUI` | the code box comes first when joining with a code for the first time; the name box refuses a text that is or begins as a code; a name is at most 12 characters |
| the battle room | `LOUNGE2.GUI` | new code on that layout, not the room of `fe_save.rs`: four seats (name, side, colour, team), the map with the skirmish's map selector, four options, six message lines, Start, and a message box that takes a reply code and nothing else |
| messages | `MSGBOX.GUI` | a failure (OK), a message (OK), the notice before hosting over the internet (OK, Cancel), the wait while a session is set up (Cancel) |
| remove a player? | `YESORNO.GUI` | |

- A player changes its own seat; the host also a computer player's. A guest's room is otherwise read-only.
- The team button is a hot spot showing a picture the module makes when the room opens: the name's button
  picture cut to 36 pixels with "-" or the team's number, grayed for a seat the player may not change. The
  pictures are drawn on a target in one frame and taken from it in the next.
- The room's first lines are the invite code and what to do with it: on the local network that the game is in
  the others' lists and the firewall hint; over the internet the warning to keep the code private and whether
  the router opened the port. A click on the lines copies the code again.
- Ctrl+V in a text input inserts the clipboard's text at the caret by the input's own rules; line ends and
  control characters are left out.
- The match's notice is drawn by `draw_notice` (10.1).

### 10.6 The clipboard

`host-window/src/clipboard.rs`: on Windows the Win32 clipboard (`CF_UNICODETEXT`); elsewhere the system's
clipboard programs (`wl-paste`/`wl-copy`, `xclip`, `xsel`, `pbpaste`/`pbcopy`). With none of them the code is
shown and typed. With `BTM_CLIPBOARD_FILE` set a file stands for the clipboard and the system's is not touched.

## 11. Clean-room and licence record

The design took ideas from the RWE project's network code and documents; no code was copied from it. The RWE
files that were read, with the commit authors `git log` gives for each:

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

The upstream author's work is in the command schema, the loading service and the scheduling helpers; the invite
code, STUN, punching and the drop handling are the fork's.

Facts on record:

- `proto/network.proto` has one comment, on the message for landing on an air repair pad, that describes the
  original program's order dispatch and cites three binary addresses. It was read. It concerns one order's
  meaning, not networking; nothing here uses it, and btm's orders come from its own specs.
- `src/rwe/game/GameScene_peers.cpp` cites an identifier `BT-232` in two comments, one saying that the
  simulation removes a dropped player's units at the cut tick. What `BT-232` documents is not known. The effect
  of `Leave` (4.6) is built from btm's own `PLAYERS_KILL_UNITS` event.
- `docs/SYNC-2026-10-22-VALIDATION.md` is not about network sync: it is about a repository reconciliation, a
  map description dialog and a shadow shader, and it refers to `TOTALA-EXE.md` and to findings documents by
  name. All 72 lines were read. It contains nothing about simulation or network behaviour and nothing from it
  is used.
- References to the original program were counted in each source file before it was opened.
  `MultiplayerSetup.h`, `MainMenuScene_multiplayer.h` and `.cpp` and `GlobalConfig.h` have such references;
  the first three were not opened, and of `GlobalConfig.h` only the one line with the drop timeout was seen.
  Not opened: `src/rwe/net/ta/`, `src/rwe/ai/classic/`, any `BT-`, `TA-`, `TOTALA-`, `PARITY` or `FINDINGS`
  document, and `docs/adr/`.
- NAT-PMP and UPnP are written from RFC 6886 and the UPnP IGD specification, STUN from RFC 5389, with no crate.
- btm's own specs show that the original's network model replicates events between machines (the `network.*`
  names). This code does not reproduce that model.

## 12. Dependencies

For `btm-net` and `btm-netplay` only. The core gains none.

| Crate | Licence | Used by | Use |
| --- | --- | --- | --- |
| `blake3` (feature `pure`: no C or assembly is built) | CC0-1.0 or Apache-2.0 | `btm-net`, `btm-netplay` | the tag, key derivation and stretching, the digests, the hash of the match text |
| `getrandom` | MIT or Apache-2.0 | `btm-netplay` | the secret, nonces, link ids, seeds, STUN transaction ids, the X25519 secrets of the links |
| `x25519-dalek` (no default features; pure Rust) | BSD-3-Clause | `btm-net` | the key exchange of a link (section 6) |

Not used: an async runtime (one blocking socket and one thread suffice), a serialisation crate (the format is
small and fixed), a STUN, NAT-PMP or UPnP crate, an encryption crate, `socket2` (`std::net::UdpSocket` does what
is needed; the one shared-address bind of 5.8 calls the system directly).

Development only: `cargo-fuzz` for the fuzz target of 9.2, not a dependency of any crate.
