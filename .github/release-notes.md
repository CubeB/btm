## Running btm-playtest

You need your own copy of Total Annihilation 3.1c: no game data is included. `--game` takes the game's directory, the one that holds the `.hpi` files.

Each `-mods.json` file lists what a mod may ask of the build beside it. It is for programs that manage mods; you don't need it to play.

To play with other people and to manage mods, we recommend [btm-lobby](https://github.com/ozgb/btm-lobby/releases). It downloads btm-playtest and starts it for you. Mods need a version of btm-lobby later than 0.1.0.

The [user guide](https://github.com/ozgb/btm/blob/@COMMIT@/USER_GUIDE.md) has the settings file, every flag, the keys and how to play with mods.

### Linux

64-bit x86 with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 or later), on X11 or Wayland, with a Vulkan or OpenGL driver and ALSA (`libasound2t64` on Debian and Ubuntu, `alsa-lib` on Fedora and Arch).

```sh
tar -xzf @NAME@-linux-x86_64.tar.gz
cd @NAME@-linux-x86_64
./btm-playtest --game /path/to/totala --size native --fullscreen
```

### Windows

64-bit x86, Windows 10 or later. Unpack `@NAME@-windows-x86_64.zip`, then in PowerShell, in the unpacked folder:

```powershell
.\btm-playtest.exe --game "C:\path\to\totala" --size native --fullscreen
```

The program is not signed: if SmartScreen stops it, choose "More info", then "Run anyway".

### macOS

macOS 11 or later, on Apple silicon or Intel. The program is not notarised, so macOS blocks a downloaded copy until the `xattr` line below clears it:

```sh
tar -xzf @NAME@-macos-universal.tar.gz
cd @NAME@-macos-universal
xattr -d com.apple.quarantine btm-playtest 2>/dev/null
./btm-playtest --game /path/to/totala --size native --fullscreen
```

### Flags

| Flag | What it does |
| --- | --- |
| `--game DIR` | The game's directory. Without it: `$TA_DIR`, then `game_dir` in the settings file. |
| `--size WxH` | The size matches run at, from 640x480 (the default) to 3840x2160. A larger size shows more of the map, not a stretched picture. |
| `--size native` | Runs matches at your monitor's size. |
| `--fullscreen` | Starts in full screen. Alt+Enter (Option+Return on a Mac) switches at any time. |
| `--hd-units` | Draws units and buildings with your monitor's detail, where the window shows the match at twice its size or more. |
| `--keep-running` | Keeps the game going while its window has no focus; otherwise it pauses. |

The menus are always 640x480, scaled up by whole steps. Matches are scaled to fill the window without changing shape.
