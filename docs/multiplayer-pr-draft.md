# Draft of the pull request's description

Kept here so that it can be read before a pull request exists. It is to be deleted when the pull request is
opened and its text moved there. `docs/multiplayer-plan.md` has the detail behind every line.

---

## Add: Multiplayer over lockstep, with invite codes

Two or more people can play a match together. Every machine runs the whole match; only the players' commands
travel. A host gives the others an invite code; the route is opened with public STUN servers and UDP hole
punching, with no server of the project's own.

With no multiplayer option given, a run is what it was: `trace.txt` and `events.txt` of `core play` are
byte-identical to `main`'s on 15 scenarios, with and without the presentation module
(`netplay/tools/check_single_player.sh`).

**No judged module is changed.** The changes to the core are host behaviour, all off unless a match between
people turns them on.

### What is added

| Where | What |
| --- | --- |
| `core/src/play/viewer.rs` | which player the logic takes as viewed and local in a match between people |
| `core/src/play/lockstep.rs`, `lockstep_hook.rs` | the sync hash; commands, their validation and delivery; the record of a match and its replay; who is out and when a match is over |
| `core/src/play/live.rs` (`run_match`) | the windowed loop of a match between people |
| `net/` (`btm-net`) | packets and their tag, reliable delivery, the host's sequencing, the join, the invite code, the STUN client |
| `netplay/` (`btm-netplay`) | the socket and the hook, as a library, and a headless peer |
| `playtest/` | `--host` and `--join` |
| `netplay/tools/`, `netplay/scenarios/` | the checks and their scenarios |
| `docs/multiplayer.md`, `docs/multiplayer-plan.md` | the players' guide; the plan, with what was found and measured |

New dependencies, in the new crates only (the core gains none): `blake3`, `getrandom`.

### Decisions that may be non-conformant

Each is a way the host uses the modules that no recording covers, or a rule of the specs a match between people
does not follow. The plan's section 11.1 has them in full.

1. **Lockstep, not remote slots.** Every person is an ordinary player (type 1) on every machine; no type 3 slot
   is made and the `network.*` imports stay stubs. This is another model than the one the module interfaces
   were written for.
2. **The host changes the viewed and the local player while a tick runs.** The logic reads both (the radar,
   sonar and jammed bits of a unit are the viewed player's; `specs/los_radar.md` Q8, `specs/map.md` Q7,
   `specs/orders.md` Q13 read the viewed player's bit), so two machines that each view their own player compute
   different matches. In a match between people nobody is viewed or local between turns (index 10, the neutral
   player record the load sets up); each player is viewed in its own turn of the players pass and around the
   calls that name it; the machine's own player is put back after the tick for the display.
3. **The host keeps part of a unit's state for the modules:** bits 8 to 10 of `Unit.flags` for every viewer.
4. **The host publishes an event a module did not** (the eyeball of a dying unit, for its owner), **answers one
   slot call itself** (scripts' visibility question before an effect: always yes), and skips the two radar
   snapshots for players other than the machine's own.
5. **The match's end and a player's defeat are not decided by the players module:** its local-player logic never
   runs. The lockstep layer decides them by the module's own rule for a skirmish. The respawn
   (`commander_death` 2) is not played between people.
6. **Game type 2,** because with nobody viewed, type 3 would stop weapons from damaging features
   (`specs/features.md`, the hit's third case).
7. **A command is delivered for its issuer, some ticks after it was given,** not right after its frame
   (`specs/engine-play.md` 742 to 745). Two payloads are refused in a match: `PLAYERS_SET_STORE` and
   `PLAYERS_LEAVE_GAME` (the second becomes a leave that destroys the player's units).
8. **Pause and speed are shared.** The pause is the host's clock stopping; the pacing rule for a lagging player
   (`specs/engine-play.md` 848 to 850) is not implemented.
9. **Console lines and chat are not carried.**
10. **The sync hash is not the judged hash:** it is the judged hash with the machine's own fields masked, used
    only between peers.
11. **The match starts without the menus,** in a live session, by the path of a scenario with no `frontend 1`.

### Questions for the owners

The plan's section 11.2 lists eleven, each with the working choice made so that the work was not blocked. The
ones that most need an owner's word:

- **Should the modules hold sensor state for every player,** in a mode for matches between people? It would
  replace decisions 2 to 4 with state the modules own. It changes judged modules.
- **The default STUN servers** (`stun.l.google.com:19302`, `stun.cloudflare.com:3478`), asked only by a host
  that names no address, after a notice.
- **A star through the host,** not a mesh: the match ends when the host leaves.
- **Authentication without encryption:** every packet is tagged with a key from the invite's secret; orders and
  names travel in the clear.

### Clean room and licence

The plan's section 11.3 records every file of the sister project RWE (GPL-3) that was read, with its authors,
and three files that turned out to refer to the original program, with what was seen. Design was learnt there;
no code was copied or translated. The original game's network protocol was not looked up and is not
reproduced.

### Oracle kit

`oracle-kit-check-requested`: the core is changed (`machine.rs`, `tick.rs`, `session.rs`, `run.rs`, `cmds.rs`,
`scenario.rs`, `mod.rs`, and new files). The local check above compares traces with `main`'s on scenarios of
this branch; the gate's own groups were not run here. What to check: that the gate passes as on `main`.

### What was checked, and what was not

Checked on one Windows machine, every socket on loopback (the plan's sections 8.2 and 9.6 to 9.12 have the
numbers): the same match whichever player is local; a recorded match replays; three peers through loss,
doubling and reordering; a killed peer; a desync named at its first tick by every peer; the join's refusals;
the invite code; a reply code and the punch against a host that hears nothing; two windowless playtests with
scripted input; a Linux build replaying records made on Windows.

Not checked: **anything between two machines; any real router; a person playing.** The manual checklist is the
plan's section 9.5.

### Left out of this version

A drawn lobby and the judged multiplayer menus, chat, console lines, rejoin, host migration, a relay, IPv6,
spectators, saving, an input delay that adapts, encryption, the respawn.
