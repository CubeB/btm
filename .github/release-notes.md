## Running btm-playtest

You need:

- 64-bit x86 Linux with glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40 or later), on X11 or Wayland
- a Vulkan or OpenGL driver, and ALSA (`libasound2t64` on Debian and Ubuntu, `alsa-lib` on Fedora and Arch)
- your own copy of Total Annihilation 3.1c: no game data is included

Download `@NAME@.tar.gz` below, then unpack it and point it at the game's directory, the one that holds the `.hpi` files:

```sh
tar -xzf @NAME@.tar.gz
cd @NAME@
./btm-playtest --game /path/to/totala
```

Without `--game` it uses `$TA_DIR`, then `~/.ta`. The game pauses while its window has no focus; `--keep-running` stops that.
