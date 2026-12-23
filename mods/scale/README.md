# Scale

A client mod (`specs/client-lua.md`, section 4.12) for screens on which the game is too small: it makes the panels and
the text larger, and zooms the battle view.

Both sizes are in the mod menu, F10, and change while you play:

| Setting | What it does | Default |
| --- | --- | --- |
| `panel_size` | the size of the panels, the menus and the text, 100% to 400% | 150% |
| `view_size` | the size of the units and the map, 50% to 400%; a smaller one shows more of the map | 100% |
| `wheel_zoom` | the wheel over the battle zooms too, towards the pointer, and the middle button goes back to `view_size` | off |
| `keys` | Ctrl with plus or minus makes the panels a quarter larger or smaller | on |

The two sizes don't change each other. The panels get no larger than a screen of 640 by 480 allows, and the view shows no
more of the map than a screen of 3840 by 2160 does.

With the megamap mod and `wheel_zoom` on, whichever is loaded first gets the wheel.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/scale

A setting is given as `--client-setting D:panel_size=200%`. After a change to the script, run the tool
with `--fix` before STORE, which corrects the digest in `mod.json`.