# Snap

A client mod (`specs/client-lua.md`, section 4.12) that moves a metal extractor's build site to the best metal near the
pointer, and a reclaim order to the wreck near it. The preview shows where the building goes. Hold Alt to place it
exactly under the pointer.

| Setting | Default | What it is |
| --- | --- | --- |
| `metal_radius` | 3 | how many cells away the site may move, 0 to 10; 0 switches it off |
| `wreck_radius` | 1 | how many cells from the pointer a wreck may be, 0 to 10; 0 switches it off |

It does nothing over a covered battle view (the megamap). Queued sites aren't known to it: with Shift, a second click
near the same metal gives the same site again until the first building stands.

To play it, put `mod.json` and `main.lua` in a mod store under their digests (`blobs/<first 2 hex digits>/<digest>`) and name
the manifest's digest D in `--client-mod D`. A setting is given as `--client-setting D:metal_radius=5`. A change to the script changes its
digest, which `mod.json` must then name.
