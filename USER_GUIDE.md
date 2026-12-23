# btm user guide

This guide is for players: how to start btm-playtest, its settings, its keys, and how to play with mods. Installing it is in the notes of each [release](https://github.com/ozgb/btm/releases), and the details of multiplayer are in [docs/multiplayer.md](docs/multiplayer.md).

The guide describes the version it is stored with. The notes of a release link to that release's own copy.

- [Starting](#starting)
- [Playing with other people](#playing-with-other-people)
- [Settings file](#settings-file)
- [Command line](#command-line)
- [Keys](#keys)
- [Mods](#mods)
- [Making a mod](#making-a-mod)
- [If something goes wrong](#if-something-goes-wrong)

## Starting

You need your own copy of Total Annihilation 3.1c.

```sh
./btm-playtest --game /path/to/totala --size native --fullscreen
```

On Windows the program is `.\btm-playtest.exe`. The examples below use the Linux and macOS form.

`--game` is the directory that holds the `.hpi` files. To leave it out, set `TA_DIR` in the environment or `game_dir` in the settings file. The first of these that is given is used: `--game`, `TA_DIR`, `game_dir`.

## Playing with other people

The recommended way is [btm-lobby](https://github.com/ozgb/btm-lobby/releases), a separate program. It sets up matches over the internet, with rooms, friends and chat, then downloads the room's version of btm-playtest and starts it for you. You still need your own copy of the game.

You can also play without it. On a local network, use **MULTI** in the game's main menu: games hosted on the network are listed there. The same menu and the [command line](#matches-between-people) can host and join over the internet with an invite code.

## Settings file

btm-playtest reads your settings from `btm-config.toml` when it exists:

| System | Path |
| --- | --- |
| Linux | `~/.config/btm/btm-config.toml` |
| Windows | `%APPDATA%\btm\btm-config.toml` |
| macOS | `~/Library/Application Support/btm/btm-config.toml` |

Write one with the defaults, then edit it. An existing file is never overwritten.

```sh
./btm-playtest --default-config ~/.config/btm/btm-config.toml
```

This is the Linux path. On macOS use `~/Library/Application\ Support/btm/btm-config.toml`, and in PowerShell `"$env:APPDATA\btm\btm-config.toml"`.

The file is [TOML](https://toml.io):

```toml
game_dir = '/home/me/totala'
size = "native"
fullscreen = true
whole_steps = false
keep_running = false
fps = false
hd_units = false
```

| Key | Value | Default | What it does |
| --- | --- | --- | --- |
| `game_dir` | a full path | none | The game's directory. Put a Windows path in single quotes, which keep its backslashes: `game_dir = 'C:\Games\Total Annihilation'` |
| `size` | `"WIDTHxHEIGHT"` or `"native"` | `"640x480"` | The size matches run at, from 640x480 to 3840x2160. A larger size shows more of the map. The menus are always 640x480, scaled up |
| `fullscreen` | `true` or `false` | `false` | Starts in full screen |
| `whole_steps` | `true` or `false` | `false` | Scales the menus and 640x480 matches only by whole steps, unfiltered, with a border |
| `keep_running` | `true` or `false` | `false` | Keeps the game going while its window has no focus |
| `fps` | `true` or `false` | `false` | Starts with the frame-rate counter shown |
| `hd_units` | `true` or `false` | `false` | Draws units and buildings with [your screen's detail](#finer-units) |

A flag on the command line overrides its setting. A setting that btm doesn't know, or a bad value, gives a warning at the start and is left out. `--check-config` lists these problems with their line numbers.

Mods and matches aren't settings: they are given on the command line each time.

### Finer units

With `hd_units` or `--hd-units`, btm draws units, buildings, wrecks and shots with more of your screen's pixels. It works where the window shows the match at twice its size or more, so choose half your screen's size for the match:

```sh
./btm-playtest --game /path/to/totala --size 960x540 --fullscreen --hd-units
```

This is for a 1920x1080 screen. When the size leaves nothing to gain, btm names one that does in the terminal. The ground and the panels look as before, and it takes more of the processor.

## Command line

### General

| Flag | What it does |
| --- | --- |
| `--game DIR` | The game's directory |
| `--size WxH`, `--size native` | The size matches run at; `native` is your monitor's |
| `--fullscreen`, `--whole-steps`, `--keep-running`, `--fps`, `--hd-units` | Turn on the setting of that name |
| `--no-fullscreen`, `--no-whole-steps`, `--no-keep-running`, `--no-fps`, `--no-hd-units` | Turn it off when the settings file has it on |
| `--config FILE`, `-c FILE` | Reads this settings file in place of the usual one |
| `--version` | Prints the version and the commit |

These do one thing and exit. Each stands alone on the command line:

| Flag | What it does |
| --- | --- |
| `--default-config FILE` | Writes a settings file with the defaults; `-` in place of a file prints it |
| `--check-config [FILE]` | Says what is wrong with a settings file, by default your own |
| `--config-schema` | Prints the settings as JSON, for other programs |

### Matches between people

[btm-lobby](#playing-with-other-people) gives these flags for you, and the game's **MULTI** menu needs none of them. Use them to start a match by hand.

| Flag | What it does |
| --- | --- |
| `--host --map NAME` | Hosts a match on this map. `--host --scenario FILE` takes the match from a scenario file |
| `--join [CODE]` | Joins a match. With no code the program asks for it, which keeps it out of your shell's history |
| `--name NAME` | Your name |
| `--port P` | The UDP port to use (default: any free one) |
| `--players N` | Host: the number of seats, people and computer players together, 2 to 10 (default 2) |
| `--sides ARM,CORE` | Host: the side of each seat |
| `--teams 1,2` | Host: the team of each seat, 1 to 4, or 0 for none |
| `--colors 0,1` | Host: the colour of each seat, 0 to 9, all different |
| `--ai 2,3` | Host: the seats of computer players, counted from 0 |
| `--commander-death 0` or `1` | Host: whether a player whose commander dies is out (1, the default) |
| `--auto-start` | Host: starts as soon as every person has joined, without typing `start` |
| `--lan` | Host: everyone is on your local network |
| `--advertise IP` | Host: puts this address in the invite code |
| `--stun HOST:PORT` | Host: asks this server for your public address. It can be repeated |
| `--no-stun` | Host: asks no server; needs `--lan` or `--advertise` |
| `--secret HEX`, `--secret -` | Host: the session's secret, 10 hex digits; `-` reads it from the first line of the input |
| `--slot N` | Asks for this seat, counted from 0 |
| `--delay N` | Host: the input delay in ticks, up to 60 (default 2) |
| `--net-out DIR` | Where the match's record and other files go (default `./btm-net`) |

[docs/multiplayer.md](docs/multiplayer.md) explains hosting, invite codes and firewalls.

### Mod flags

| Flag | What it does |
| --- | --- |
| `--mod-store DIR` | The folder mods are read from |
| `--mod-set D1,D2,...` | The match's mods by digest, in load order, at most 64 |
| `--mod-setting N:NAME=VALUE` | A setting of the `N`th mod of `--mod-set`, counted from 1. It can be repeated |
| `--client-mod D` | A client mod of your own, by digest. It can be repeated, up to 16 mods |
| `--client-setting D:NAME=VALUE` | Your value of a client setting of the mod with digest `D`. It can be repeated |
| `--mod-unsynced-off N` | Turns off, for you only, the client parts of the `N`th mod of `--mod-set`. It can be repeated |
| `--check-mods` | Checks the mod flags that follow it, says what they load, and exits. `--json` prints it as JSON |
| `--mod-interfaces` | Prints what a mod may ask of this build, as JSON, and exits |

`--check-mods` and `--mod-interfaces` must come first on the command line.

The flags for scripted runs with no window, such as `--headless`, are in [playtest/README.md](playtest/README.md).

## Keys

### The program's own keys

| Key | What it does |
| --- | --- |
| Alt+Enter (Option+Return on a Mac) | Switches between full screen and a window |
| F9 | Shows or hides the frame-rate counter |
| F10 | In a match with client mods, opens and closes the [mod menu](#the-mod-menu) |

### In a match

These are the game's own keys. A client mod can take some of them over.

**View and game**

| Key | What it does |
| --- | --- |
| Arrow keys, or the pointer at the window's edge | Scroll the map |
| Ctrl+F5 to Ctrl+F8 | Keep the camera's place in one of four slots |
| F5 to F8 | Go back to the place in that slot |
| N | Go to your next unit |
| T, Shift+T | Follow the next or previous selected unit |
| F3 | Go to the unit of a message |
| F12 | Clear the messages |
| `` ` `` | Show or hide the health bars |
| F1 | Information on the unit or build button under the pointer |
| F2 | Options menu |
| F4 | Show or hide the scores |
| `+`, `-` | Faster or slower game |
| Pause | Pause |
| Enter | Write a chat line or a `+` command. A match between people doesn't carry them |
| Tab | The options menu; in a match between people, the menu with sharing and allies |
| H | In a match between people, share resources |

**Selection**

| Key | What it does |
| --- | --- |
| Ctrl+1 to Ctrl+9 | Make a group of the selected units |
| Alt+1 to Alt+9 | Select that group |
| Ctrl+A | Select all your units |
| Ctrl+S | Select your units on the screen |
| Ctrl+Z | Select all units of the selected types |
| Ctrl+C | Select your commander and follow it |
| Ctrl with another letter, such as Ctrl+B or Ctrl+F | Select the units of that letter's category, as the game's unit files define it. Shift adds them |
| Escape | Give up the picked order, or clear the selection |

**Orders**, for the selected units:

| Key | Order | Key | Order |
| --- | --- | --- | --- |
| M | Move | R | Repair |
| A | Attack | E | Reclaim |
| P | Patrol | C | Capture |
| G | Guard | L, U | Load, unload |
| S | Stop | K | Cloak on or off |
| D | D-gun | X | Unit on or off |
| F | Fire order | V | Move order |
| B, O | Build menu, orders menu | 1 to 9, `,` `.` | Build menu page, previous, next |

Hold Shift while you give an order to queue it. Ctrl+D starts the selected units' self-destruction, and stops it when it is running.

## Mods

A mod changes the game's data, its rules, or what you see and can do. There are two ways to load one:

| | Match mods | Client mods |
| --- | --- | --- |
| Flag | `--mod-set` | `--client-mod` |
| What they change | The match itself: units, weapons, rules | Only your own game: extra views and keys, pictures, sounds |
| Between people | Everyone needs the same mods, order and settings. A guest whose list differs leaves the room, and is told which mod differs | Each player chooses their own |

A client mod can only give orders that you could give yourself. A match mod may have client parts too, which each player can switch off.

Without mod flags the game plays as Total Annihilation 3.1c does.

### Visual effects

A client mod can add effects to the battle: lights, glow, shadows, smoke, moving water, shockwaves and a shaken view. They are drawn by the graphics card, and the match stays the same: nobody else sees them, and they change no result.

- On a computer with two graphics cards btm changes to the faster one for them. To choose one yourself, set `WGPU_POWER_PREF` to `low` or `high` in the environment.
- When the effects take too long, btm draws the water and the shadows less finely.
- While a client mod sets a panel size or a battle zoom other than 100%, there are no effects, and `--hd-units` draws no finer models.
- A mod's own sounds follow the game's effects volume.
- What a mod keeps between matches is in the folder `client-saves`, beside the [mod store](#the-mod-store). You can delete it.

### Managing mods with btm-lobby

The recommended way to manage match mods is [btm-lobby](https://github.com/ozgb/btm-lobby/releases) too. It finds and downloads mods into the mod store, and checks before a match that everyone in the room has the same ones. This needs a version of btm-lobby later than 0.1.0, which has no mods.

The rest of this section is for loading mods by hand, which client mods need.

### The mod store

btm reads mods only from a **mod store**, a folder on your disk, and never downloads one itself. In the store each file is named by its digest, the SHA-256 hash of its content, and a mod is named by the digest of its manifest. So a digest always means exactly the same mod.

btm looks for the store in this order: `--mod-store`, then `BTM_MOD_STORE` in the environment, then:

| System | Path |
| --- | --- |
| Linux | `~/.local/share/btm/store` (or `btm/store` under `XDG_DATA_HOME`) |
| Windows | `%LOCALAPPDATA%\btm\store` |
| macOS | `~/Library/Application Support/btm/store` |

### Loading a mod

You need the mod's folder, the one with `mod.json` in it, and the tool that fills the store. The tool is in btm's source, not in the program's archive: download "Source code" from the same release, and run it with Python 3 in that folder:

```sh
python3 -I tools/mod_store.py ~/.local/share/btm/store path/to/mod
```

This is the Linux path of the store. On macOS use `~/Library/Application\ Support/btm/store`, and in PowerShell `"$env:LOCALAPPDATA\btm\store"`, here and below.

The tool takes one or more mod folders and prints the digest of each, in order. Give a digest to btm:

```sh
./btm-playtest --game /path/to/totala --client-mod DIGEST
```

To see whether the mods load, without starting the game:

```sh
./btm-playtest --check-mods --client-mod DIGEST
```

The mods are chosen when the program starts, and every match you play until you close it has them.

### Example mods

No mods ship with btm. Its source has a few as examples, to try or to start your own from. They aren't part of the game, and may move out of btm's repository.

| Mod | Flag | What it does |
| --- | --- | --- |
| [Megamap](mods/megamap/README.md) | `--client-mod` | Tab or the mouse wheel shows the whole map, to select and give orders on. In a match between people, the game's own Tab menu moves to Shift+Tab; in other matches, use F2 for the options menu |
| [Hook](mods/hook/README.md) | `--client-mod` | With a building picked, hold X and drag to build a line, with Ctrl for rows. Hold X and press on a building to ring it |
| [Snap](mods/snap/README.md) | `--client-mod` | Metal extractors go to the best metal near the pointer, and reclaim orders to the wreck near it. Hold Alt to place exactly |
| [Hotkeys](mods/hotkeys/README.md) | `--client-mod` | Ctrl+B and Ctrl+F go to the next idle builder and factory, Ctrl+S selects armed units on the screen, and more |
| [Scale](mods/scale/README.md) | `--client-mod` | Makes the panels and the text larger on a dense screen, and the battle view larger or smaller. Both sizes are in the [mod menu](#the-mod-menu). The mouse wheel can zoom too, with `wheel_zoom` on |
| [TADR keys](mods/tadr-keys/README.md) | `--mod-set` | Gives unit and weapon keys of the TADR community patch their effect, for the mods that use them. Load it after those mods |

Each example's page has all of its keys and settings.

### The mod menu

**F10** in a match opens the mod menu, when at least one mod with client scripts is loaded. The match goes on behind it.

- Click a mod to switch its scripts on or off.
- Click an on/off setting to change it. Click `<` and `>` to change a number or a choice; Shift changes a number by 10, and Ctrl by 100.
- Turn the wheel when the list is longer than the panel.
- F10, Escape or the cross closes it.

A change starts that mod's scripts again at once. A setting marked "set before a match" can only be given with `--client-setting`. The settings of the match itself aren't shown.

What you change holds until you close the program. To keep it, give it at the start:

```sh
./btm-playtest --client-mod DIGEST --client-setting DIGEST:metal_radius=5
```

An on/off setting is `1` or `0` on the command line.

## Making a mod

A mod is a folder with a manifest, `mod.json`, and the files it names. This one is a client mod with one script and one setting:

```json
{
  "format": 1,
  "name": "My mod",
  "version": "0.1",
  "requires": {"client_lua": 1},
  "parts": [
    {"kind": "lua", "name": "main.lua", "digest": "", "synced": false}
  ],
  "settings": [
    {"name": "radius", "type": "int", "scope": "client", "default": 3, "min": 0, "max": 10}
  ]
}
```

`mod_store.py --fix` fills in the digests, then puts the mod in the store. Run it again after each change; the mod's digest changes too. Use your system's store path, as in [Loading a mod](#loading-a-mod).

```sh
python3 -I tools/mod_store.py --fix ~/.local/share/btm/store my-mod
```

The main keys of the manifest are:

| Key | Required | What it is |
| --- | --- | --- |
| `format` | yes | `1` |
| `name`, `version` | yes | What people see. The digest, not these, identifies the mod |
| `parts` | yes | The mod's files (below). It may be empty |
| `requires` | no | The versions of btm's interfaces the mod needs, such as `client_lua`, or `fx` for visual effects |
| `settings` | no | What players can set (below) |
| `options` | no | Built-in options of the match, such as `{"sizes": {"max_units": 1500}}` for the unit limit |
| `hides` | no | Files and directories of the game's own data to leave out |
| `hooks` | no | The game rules that the mod's scripts answer |

btm refuses a manifest with a key it doesn't know.

**A part** has a `kind` and its file's `digest`:

- `data` is a game file. Its `path` is where the game looks for it, such as `units/ARMCOM.FBI`, and it replaces the game's file there. In the mod's folder the file is at the same path.
- `lua` is a script, with a `name`.
- `module` is a WebAssembly module that answers hooks, with a `name`, a `fuel_budget` and its `imports` ([mods.md](specs/mods.md), section 2).

`"synced": false` makes a `data` or `lua` part a client part, which only affects the player who has it. A mod for `--client-mod` has only such parts, and only settings of scope `client`. Files that decide the match, such as units, weapons and maps, can't be client parts.

**A setting** has a `name`, a `type` and a `default`. The type is `bool`, `int` (with `min` and `max`) or `choice` (with `choices`, a list of texts). With `"scope": "client"` each player sets it for themselves, and it is in the mod menu. Without it, it belongs to the match and is given with `--mod-setting`.

The full rules are in the specs: [mods.md](specs/mods.md) for the manifest, [client-lua.md](specs/client-lua.md) for client scripts, and [hooks.md](specs/hooks.md) and [lua.md](specs/lua.md) for scripts that change the match. The [example mods](#example-mods) show both kinds.

## If something goes wrong

- **"no game directory"**: check `--game`, `TA_DIR` or `game_dir`. The directory must exist.
- **A setting has no effect**: run `--check-config`, and look for a flag that overrides it.
- **A mod doesn't load**: run `--check-mods` with the same mod flags. It names the mod and what is wrong.
- **"needs fx version 1; this btm has no fx"**: the mod has visual effects, which need a newer btm.
- **A mod shows no effects**: look for "no visual effects" in the terminal. The graphics card or its driver can't draw them.
- **F10 does nothing**: no mod with client scripts is loaded, or a dialog or the chat line is open.
- **A mod is "Stopped by an error"** in the mod menu: its errors are in the terminal that btm was started from. Switch it off and on to start it again.
- **A match between people fails**: see [docs/multiplayer.md](docs/multiplayer.md#if-something-goes-wrong).

When you report a problem, include the line that `--version` prints.
