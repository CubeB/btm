## Running btm-playtest

You need:

- 64-bit x86 Linux with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 or later), on X11 or Wayland
- a Vulkan or OpenGL driver, and ALSA (`libasound2t64` on Debian and Ubuntu, `alsa-lib` on Fedora and Arch)
- your own copy of Total Annihilation 3.1c: no game data is included

Download `@NAME@.tar.gz` below, then unpack it and point it at the game's directory, the one that holds the `.hpi` files:

```sh
tar -xzf @NAME@.tar.gz
cd @NAME@
./btm-playtest --game /path/to/totala --size native --fullscreen
```

| Flag | What it does |
| --- | --- |
| `--game DIR` | The game's directory. Without it: `$TA_DIR`, then `~/.ta`. |
| `--size WxH` | The size matches run at, from 640x480 (the default) to 3840x2160. A larger size shows more of the map, not a stretched picture. |
| `--size native` | Runs matches at your monitor's size. |
| `--fullscreen` | Starts in full screen. Alt+Enter switches at any time. |
| `--keep-running` | Keeps the game going while its window has no focus; otherwise it pauses. |

The menus are always 640x480, scaled up by whole steps. Matches are scaled to fill the window without changing shape.
