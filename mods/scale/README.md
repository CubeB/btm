# Scale

A client mod (`specs/client-lua.md`, section 4.12) for screens on which the game is too small: it makes the panels and
the text larger, and zooms the battle view.

| Input | What it does | Setting |
| --- | --- | --- |
| wheel over the battle | zooms in and out, towards the pointer | `wheel` |
| middle button over the battle | goes back to the zoom of `view_percent` | `wheel` |
| Ctrl with plus or minus | the panels a quarter larger or smaller | `keys` |

`ui_percent` (100 to 400, 150 by default) is the size of the panels and `view_percent` (25 to 400, 100 by default) that of the
units and the map. The two don't change each other. Both can be changed in the mod menu, F10, while you play. The panels
get no larger than a screen of 640 by 480 allows, and the view shows no more of the map than a screen of 3840 by 2160 does.

With the megamap mod, whichever is loaded first gets the wheel. Switch off `wheel` in one of them to choose.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/scale

A setting is given as `--client-setting D:ui_percent=200`. After a change to the script, run the tool
with `--fix` before STORE, which corrects the digest in `mod.json`.
