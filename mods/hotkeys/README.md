# Hotkeys

A client mod (`specs/client-lua.md`, section 4.12) with selection keys.

| Key | What it does | Setting |
| --- | --- | --- |
| Ctrl+S | selects your armed mobile units on the screen, without aircraft | `select_armed` |
| Ctrl+B | the next idle builder, with the camera on it | `idle_builder` |
| Ctrl+F | the next idle factory, with the camera on it | `idle_factory` |
| double click on your unit | all of its type on the screen; with Shift, adds them | `double_click` |
| W, B or Y while you drag a box | only the armed units, builders or factories in it | `drag_filter` |
| Ctrl on a build button | adds or takes 100 | `hundred` |

Every setting is on by default; with one off, its key does what the game does. Armed units, builders and factories are
those of the categories `CTRL_W`, `CTRL_B` and `CTRL_F`; where the game's units have no such category, the mod goes by what a unit
can do. A drag filter works a frame after the box, so the whole box is selected for one frame.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/hotkeys

A setting is given as `--client-setting D:drag_filter=0`. After a change to the script, run the tool
with `--fix` before STORE, which corrects the digest in `mod.json`.
