# The in-game multiplayer screens: design

Status: built on 2026-12-18; what was built, where it differs from this design and what is not checked is in
`docs/multiplayer-plan.md`, section 9.15; computer players, each player's colour, side and team, and leaving at once
in section 9.16. Decided by the user on 2026-12-18: multiplayer is a mod, not meant to conform to the
specs or to be 1:1 with the original; the mod may change the presentation module; and hosting and joining must be
easy, straightforward and intuitive, from the game's own menus, with no command line and no terminal.

What exists before this (see `docs/multiplayer-plan.md`, sections 9.8 to 9.13 and the lobby work after them):
matches between people work through `btm-playtest --host` / `--join` on the command line, with a lobby on the
host's terminal (`start`, `map`, `kick`). This design puts all of that behind the game's menus.

## 1. What the player does

Start `btm-playtest` with no options, as for a single-player game.

**Main menu → MULTI.** The game's "Select Connection" screen opens. Its list holds three lines:

1. Host a game on the local network
2. Host a game over the internet
3. Join a game with an invite code

Pick one and press Select (a double click on a line does the same).

**The first time,** a box asks for the player's name. It is remembered.

**Host.** The battle room opens at once, with the host in the first seat. The room shows:

- the seats, which fill with the names of the people who join; a click on a guest's seat offers to remove them;
- the map, with the game's map selector behind the map button, and the match's options (commander death, start
  positions, mapping, line of sight), which may be changed while people wait;
- the message area, whose first lines are the invite code, a line that says it was copied to the clipboard, and
  who it must be given to ("only the people you invite: it holds your address"). Later lines say who joined
  and who left;
- **Start**, which works as soon as one person has joined.

For "over the internet" a message box first says which servers will be asked and what they will see (the
notice of section 5.3 of the plan), with OK and Cancel. If no server answers, or the router maps per
destination, the box that follows says so in plain words and what to do.

**Join.** One screen with one text box, labelled "Invite code", and OK. Ctrl+V pastes. A code that is mistyped
is refused on the spot with the reason ("the code was mistyped somewhere"). Then the same battle room, with
everything but the player's own side read-only, until the host starts.

If the host does not answer, the screen says so after a few seconds and, when it applies, shows the reply code
with "copied to the clipboard: send it to the host". The host's room shows "A player cannot get through: paste
their reply code here" above its message box only while that can help; pasting a reply code into the message box
is all the host does.

**In the match.** "Paused by a player", "waiting for the host" and "waiting for NAME" are shown by the game, in
the place its own pause banner is. Leaving through the game's exit dialog leaves the match.

**After the match** the score screen shows, with the players' names; its button returns to the main menu, and
another match can be hosted or joined without restarting.

**When something fails** (the builds differ, the game data differs, the match has begun, the host removed the
player, the connection was lost), a message box says what happened in a sentence, and its button returns to the
Select Connection screen.

## 2. How it is built

### 2.1 A multiplayer build of the presentation module

- A cargo feature `mp` in `presentation/Cargo.toml`. Everything this design adds to the module is behind it.
- `playtest/build-modules.sh` builds the module twice: as now to `core/modules/presentation.wasm`, and with
  `CARGO_FLAGS="--features mp"` to `core/modules/presentation_mp.wasm`.
- **The plain build must not change by one byte.** Before the first change, record the SHA-256 of
  `presentation.wasm` built from the untouched source; after the last change, build again without the feature
  and compare. If the build is not reproducible even with no change, say so, and compare the two builds'
  disassembly or section sizes instead; do not skip the comparison.
- The core embeds both (`machine.rs`) and a session chooses: `core play` and every judged path load the plain
  one; `btm-playtest` loads the `mp` one. The build digest (`netplay::build_digest`) covers both.

### 2.2 The channel between the module and the host program

The module cannot open a socket. A new import group, `netlobby`, exists only in the `mp` build; the core
resolves it to a backend the host program installs (a trait in the core, implemented in `netplay`). With no
backend installed every call answers "multiplayer is not available". The calls, pull style, so that text of any
length passes:

| Call | What |
| --- | --- |
| `State(buf, cap) -> len` | the session as the module must show it, as one record: a revision; the phase (idle, asking the servers, hosting, joining, in the room, starting, in the match, failed); the role; the player's name; the invite code and the reply code when there is one; the seats (slot, taken, name, side); the map and the options; whether Start may be pressed; a notice for the match ("paused by a player"); the text and the kind of a failure |
| `Act(kind, a, b, ptr, len) -> ok` | host on the local network; host over the internet (after the notice was accepted); join with a code; set the name; set the map; set an option; set a side; remove a seat; start; give a reply code; leave |
| `ClipboardGet(buf, cap) -> len`, `ClipboardSet(ptr, len)` | the system clipboard as text |

The record's layout is fixed and versioned; the module reads it with bounds checks.

The backend is the lobby that exists (`netplay/src/lib.rs`), made to be driven by calls instead of by the
terminal and the command line: it must not block (today a host's `connect` blocks until `start`), and its
terminal commands stay as a second way in for the tests.

The clipboard lives in `host-window` (Windows: the Win32 clipboard; elsewhere whatever winit's platform offers,
or nothing, in which case the code is shown and typed). A test knob makes a file stand for the clipboard, so that
tests do not touch the user's.

### 2.3 The core's loop

`live::run` gains the path a network match needs: menus, as now; when the backend says the match is fixed, the
module is told to start loading as it is for a skirmish, the match is played by the loop of `play_net` under
the backend's hook with the backend's match text and slot, the end screens run as after a skirmish, and the
menus return. The backend is told when the match is over and goes back to idle. A lost connection or a desync
ends the match with a message box, not with the window closing.

### 2.4 The screens, in the module

The game already has the screens (`presentation/src/fe_mp.rs`, `fe_save.rs`); their network side is stubs that
answer "nothing". In the `mp` build:

- **Select Connection** (`SELPROV.GUI`): the list is the three lines of section 1.
- **The name:** the nickname input the game has (`NEWMULTI.GUI` or the game list's), asked once.
- **Join:** the address screen (`TCP.GUI`, its `ADDRESS` input), with its label reading "Invite code". The
  input must take 43 characters (the pixel-width limit of the widget is the thing to check) and the dash.
- **The battle room** (`LOUNGE2.GUI`, `fe_save.rs`): seats, map selector, options and Start driven by `State`
  and `Act` in the place of the stubs. Its message list shows the lines of section 1; its message box takes a
  reply code.
- **Paste:** Ctrl+V in a text input inserts the clipboard's text (today the key is ignored).
- **The match's notices:** drawn where the pause banner is, from `State`.

Before building on a screen, confirm its GUI file is in this game data. A screen whose file is missing is
drawn from a definition embedded in the module, with the art of a screen that exists.

### 2.5 What stays as it is

The command-line way (`--host`, `--join`, the terminal lobby) stays, for the tests and for a headless host. The
lockstep, the transport, the invite code and the checks do not change.

## 3. How it is checked

Windowless playtests with scripted mouse and key input, as `netplay/tools/playtest_check.py` does, on loopback:

- the host clicks MULTI, the first line, Select; the room opens; the invite code is in the file that stands for
  the clipboard;
- the guest clicks MULTI, the third line, Select, pastes with Ctrl+V, OK; its room shows both names;
- the host presses Start; both play; each gives an order; the records are equal and replay headless;
- a pause from one shows the notice on both; the match is decided; both see the score screen with the names;
  both press its button and are at the main menu again; a second match is hosted and joined in the same two
  processes;
- the failures: a mistyped code, a host that is not there, a guest removed by the host, another build.

A screenshot of each screen is looked at by a person (or by the model that built it) and named in the report:
the picture is the thing being built.

The regression suite of the plan must still pass, the single-player check first of all.
