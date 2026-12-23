# Snap

A client mod (`specs/client-lua.md`, section 4.12) that moves a metal extractor's build site to the best metal near the
pointer, and a reclaim order to the wreck near it. The preview shows where the building goes. Hold Alt to place it
exactly under the pointer.

| Setting | Default | What it is |
| --- | --- | --- |
| `metal_radius` | 3 | how many cells away the site may move, 0 to 10; 0 switches it off |
| `wreck_radius` | 1 | how many cells from the pointer a wreck may be, as it is seen on the screen, 0 to 10; 0 switches it off |

It does nothing over a covered battle view (the megamap). Queued sites aren't known to it: with Shift, a second click
near the same metal gives the same site again until the first building stands.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/snap

A setting is given as `--client-setting D:metal_radius=5`. After a change to the script, run the tool
with `--fix` before STORE, which corrects the digest in `mod.json`.
