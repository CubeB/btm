# Drawing explosions, debris and exploded pieces (for the screen side)
Addresses are absolute wasm addresses; names are `sim::layout`. Game = 0x101000 (`engine.game_addr()`), SimGlobals = 0x150000
(`globals_addr()`), block base 0x100000. Block offsets (a `Ref`) = address - 0x100000. Animations are LINEAR addresses (load data).
Rust helpers (sim_match): `Match::explosions()` -> `ExplosionInfo` (decoded entries), `Match::pool_stats()`, `art_name(addr)`.

## Explosion table (explosion effects AND landing debris pieces share it)
- `Game.count_1491b` (u32, 0x101000+84251): used entries; `Game.debris` (+84255), 300 x `debris::SIZE` 84 bytes; entry i is used when i < count.
- Entry: `obj` (+0, block offset of a `DebrisPiece`, 0 = a plain explosion effect), `ref1` (+4) and `ref2` (+16) animation cursors
  (12 bytes, below), `pos` (+28, x y z i32 16.16), `size` (+40), `vel` (+52), `spin` (+64), `angle_x/y/z` (+76/78/80, u16), `flags` (+82, bit 0 = makes an explosion on landing).
- Screen point as presentation-battle 4.D.6: x = whole(pos.x) - scrollX, y = whole(pos.z) - (whole(pos.y) >> 1) - scrollY (+ the camera offsets).
- Cursor (`Handle`): u16 frame index (+0), u16 ticks left (+2), u8 loop flag (+4, always 0 here), u32 animation (+8, 0 = finished/none).
  An entry shows `ref1` (the weapon's explosion or splash, or fx sequence) and `ref2` (a shadow list, `Game.lists`), each only while its animation is not 0.
  Both 0 and `obj` 0 = the entry is removed on the next UpdateExplosions, so a viewer never sees a dead entry between ticks.
- Frame to draw: `frame = [animation + 40 + 8 * index]` (u32 frame address; the u32 after it is the duration in ticks); `services.GetGafSequenceFrame(cursor)` gives the same.
  Frame record (`gaf_frame`, 24 bytes): width u16 (+0), height u16 (+2), xoffset i16 (+4), yoffset i16 (+6), transparency u8 (+8), pixels address (+16, width*height
  TA palette indices, row major, already decoded). Draw with its offsets as the hot spot. Table: u16 frame count (+0), entries from +40.
- File and entry of an animation: `sim_match::art_name(addr)` -> (gaf file, entry), file = `anims/<file>.gaf`, entry case-insensitive (fx.gaf: H2oBoom2,
  lavasplash, flamestream, Explosion, Explode2..5, Nuke1; weapons: their `explosiongaf`/`explosionart`, `waterexplosiongaf`/`waterexplosionart`).
  `None` for the three shadow lists: `Game.lists[0..3]` (+109455, linear addresses) are made at load (shadow pictures from the load stream; 12, 15, 15 square
  frames, pixel 255 transparent) and only `ref2` points at them. Their pixels are in load data like any frame, so they can be drawn from memory.
- Where animations live: `Game.src1` (+83947, sea splash), `src2` (+83951, lava), `flamestream` (+83955), `sources[0..6]` (+83959, Explosion, Explode2..5, Nuke1);
  per weapon `WeaponDef.explosionSeq` (+120) and `splash` (+124), record `Game.weapons + 277 * index`. 0 = none. `WeaponDef.model` (+116) stays 0: the
  weapons module never reads it, so 3DO projectile models are not loaded (use `model_name` +128 to find the model yourself).

## Debris pieces (entry with obj != 0: a shattered face of a model, a quad box)
- `DebrisPiece` (`debris_piece`, 52 bytes): `Game.slots` (+109471) 300 records; in use when `state` (+0, u8) != 0xff. `verts` (+36) and `faces` (+40) are block
  offsets into `Game.vertices` (+125071, 8 `Vec3` = 96 bytes each) and `Game.frames` (+153871, 6 `piece_frame` = 32 bytes each: fill_color +0, count +4,
  indices +12, tex_kind +20, color +24, flags +28; flags bit 0 = filled with `color`, else textured via `tex`). Rotate by the entry's angles (65536 = 360 degrees).
- Draw each entry whose `obj` is not 0 at `pos`, then (if animations) the sprites above.

## Exploded pieces (pieces that fly off a dying unit)
- `SimGlobals.g_explodedPieces` (+140): 100 `Ref`s (block offsets, 0 = free slot). Each points at a block: `exploded_piece` (48 bytes: unit +0, index +4 the
  model piece, vel_x/y/z +20/24/28, ticks +32 (900 at start, 0 ends it), scale +36, bits +40, rec +44), followed by a copy of the 54-byte `model_piece`
  (its `offset` +22, 3 x i32 16.16, is the live position per the layout name, unchecked; rot_x/y/z +4/8/12 the live angles) and the vertices (`points`, 16-bit components).
  Draw the piece's geometry (the unit type's model piece `index`) at that position and rotation; a free slot (Ref 0) is not drawn.
- Lifetime: ticks 900 -> 0, or it lands and stops earlier. Measured: all pools empty again ~900 ticks after the last death.
