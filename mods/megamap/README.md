# Megamap

A client mod that shows the whole map in place of the battle view, as the community patch TADR's megamap does. It is unsynced
Lua (`specs/client-lua.md`; section 4.12 states what the mod does), so it only shows what the player may see and only gives orders
the player could give, and players with and without it play together. It was written from descriptions of the feature, not from
TADR's source.

| File | What it is |
| --- | --- |
| `mod.json` | the mod manifest (`specs/mods.md`, section 2), naming each script by its SHA-256 digest |
| `fit.lua` | where the picture lies, and the way between screen and ground |
| `icons.lua` | `iconcfg.ini` and the icons |
| `picture.lua` | reading the view and drawing it |
| `main.lua` | opening, closing and the mouse |

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/megamap

After a change to a script, run the tool with `--fix` before STORE, which corrects the digest in `mod.json`;
`core/tests/client_mods.rs` checks it.

## Controls

| Input | What it does |
| --- | --- |
| Tab | opens and closes it. In a match between people, the share menu is on Shift+Tab |
| wheel towards you, away | opens it; closes it with the camera at the pointer |
| Escape | closes it. With an order or a building picked, Escape gives that up first |
| left click, drag | selects; Shift adds and takes out |
| double left click | on an own unit, selects all of its type; on ground, closes it with the camera there |
| the click of your interface's default order | the default order, on the unit under the pointer or at that place |
| a click with an order or a building picked | gives it there |
| Shift | the selected units' order lines, and the weapon ranges of the own or allied unit under the pointer |

With the left-click interface, the first click of a double click on ground is a default order too.

## Settings

| Setting | Values | Default |
| --- | --- | --- |
| `key` | tab, backquote, m | tab |
| `wheel` | true, false: whether the wheel opens and closes it | true |
| `fog` | true, false: whether the ground shows what is explored and in sight | true |
| `rings` | true, false: radar, sonar, jammer and weapon rings | true |

## Icons

The mod ships no icons and draws dots without them. Another mod gives them as `data` parts: `Icon/iconcfg.ini`, or `iconcfg.ini`,
and PCX files in the same folder.

```ini
[Option]
FillColor=0          ; becomes the owner's colour
TransparentColor=9
SelectedColor=89     ; shown only on a selected unit
HoverColor=84        ; shown only under the pointer
UseCircleHover=false ; a circle round the unit under the pointer
UseDefaultIcon=false ; true: the fixed names, even with an [Icon] section

[Icon]
CTRL_C=commander.pcx ; the first category that a type has decides
VTOL=aircraft.pcx
nothing=blip.pcx     ; a radar or sonar contact
unknow=other.pcx     ; a type with none of the categories
nukeicon=nuke.pcx
```

Without an `[Icon]` section the files have fixed names, each optional: `<side>` or `COMMANDER`, `AIRCRAFTCOMBAT`, `AIRCONS`, `CONS`,
`MOBILECOMBAT`, `FACTORY`, `BUILDING`, `NONE` (a contact), `UNKNOWN` and `NUKEICON`, all `.PCX`.

## Limits

- Features are dots, and only the indestructible ones are shown. A click on ground moves the units and never reclaims a tree or a
  wreck; pick the reclaim order for that, and click the exact place.
- The picture of an icon should have an even width: one with an odd width is drawn slanted.
- Order lines stop after 4000 orders in a frame.
- An order whose target is out of view, a radar contact included, has no line.
