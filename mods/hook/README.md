# Hook

A client mod that builds lines, rows and rings of buildings with one drag, as the community patch TADR's TAHook does. It is
unsynced Lua (`specs/client-lua.md`; section 4.12 states what the mod does), so it only gives orders the player could
give, and players with and without it play together. It was written from descriptions of the feature, not from TADR's source.

| File | What it is |
| --- | --- |
| `mod.json` | the mod manifest (`specs/mods.md`, section 2), naming the script by its SHA-256 digest |
| `main.lua` | the script |

To play it, put `mod.json` and `main.lua` in a mod store under their digests (`blobs/<first 2 hex digits>/<digest>`) and
name the manifest's digest in `--client-mod`. A change to the script changes its digest, which `mod.json` must then name:
`python3 -I tools/mod_store.py --fix` corrects it, and `core/tests/client_mods.rs` checks it.

## Keys

Pick a building in the build menu, then:

| Input | What it does |
| --- | --- |
| X held, left drag | a line, along the longer axis of the drag |
| the same with Ctrl | rows that fill the rectangle |
| X held, left press on a building | a ring round it |
| Page Up, Page Down, with X held or during the drag | more or less space between the buildings, or between the building and its ring |
| Shift at the release | adds to the builders' orders and keeps the building picked |
| right click or Escape during the drag | gives the figure up |

## Settings

| Setting | Values | Default |
| --- | --- | --- |
| `key` | x, c, v | x |
| `spacing` | 0 to 16 cells, at the start of a match | 0 |

## Limits

- One figure gives at most 200 orders, and looks at no more than its first 2048 sites.
- Sites are tested as the game tests its own, against what stands on the map now, not against orders that wait in a queue.
- A ring of a building type whose size doesn't divide the ring's side has gaps.
- Only the first building of a line goes to the metal with the snap mod.
- A site that overlaps a building already waiting in the queue is as a Shift click there: that building is taken out, and none is added.
- When Shift was held for an ordinary click before, letting it go during a drag ends the build mode, and the figure with it.
- Placing a figure makes no sound: client Lua has none.
