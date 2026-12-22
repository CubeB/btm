"""gui_gaf: the GAF files of the in-game panels and dialogs: `anims/commongui.gaf`, the panel archives (`armcom1.gaf`, `armcom2.gaf`,
`armcom3.gaf`, `armlab1.gaf`, `armca1.gaf`, `corfmd1.gaf`, `armopt.gaf`, `talk.gaf`) and the two fonts' glyph frames.

A frame is `(width, height, xoffset, yoffset)`. The size and the offsets of a picture come from the stored `sprite` items: the area is
the picture's rectangle (top left = origin - offset) and, for a gadget's own picture, the origin is the gadget's (x, y) plus the
offsets (4.3.7). What no item determines (frame counts, the frames of a group that no button of the lists uses) is chosen
with the selection rules of 4.3.7 and marked `# choice`; see GUI-NOTES.md. A generic entry (4.3.3: BackTile, LISTBOX, SLIDERS,
stagebuttn*, BUTTONS0) is written with offsets that are not 0, because the module sets them to 0 and the list names such a frame
`...:0,0`.
"""
import os, re, lzma
from _guikit import glyph_frames

CG = 'anims/commongui.gaf'
HAT = 'Haettenschweiler (120)'


def E(ctx, file, entry, frames, transparent=None):
    spec = ctx.gaf_entry(file, entry, frames=len(frames), loop=1, duration=3, sizes=list(frames))
    if transparent is not None:
        for f, _ in spec.frames:
            f.transparent = transparent
    return spec


def real_pixels(scenario, prefix):
    """The pixels of a picture the game made, from the `picture` line of a stored list (None when the kit's list is not there)."""
    p = '/data/reference/displaylists/%s.txt.xz' % scenario
    if not os.path.exists(p):
        return None
    for l in lzma.open(p, 'rt', encoding='latin-1'):
        if l.startswith('picture ' + prefix):
            f = l.rstrip('\n').split(' ')
            return bytes.fromhex(f[-1])
    return None


def times(frame, n):
    return [frame] * n


def group_frames(sizes):
    """BUTTONS0: four frames (released, pressed, grayed, the fourth) of each size, the groups at frames 0, 4, 8, ..."""
    out = []
    for w, h in sizes:
        out += [(w, h, w // 2, h // 2)] * 4
    return out


def build(ctx):
    # --- the panel pictures: one frame of 128 by 352, offsets 0 (the `sprite ... ARMPAN:0 0 0` items) ------------------------------
    for n in ('ARMPAN', 'CORPAN'):
        E(ctx, CG, n, [(128, 352, 0, 0)])
    # the main layout's picture: the layer's `pixels` item is that frame's 128 by 352 pixels (frontend spec 4.A.6.2: offsets 0 0, no pixel of
    # the transparent index 9), and the stored lists give those pixels in the `picture @ARMMAIN2.GUI` line: they are the frame's, so the
    # item's hash is the stored one
    for n, scen in (('ARM', 'ui-click-select'), ('COR', 'ui-antinuke-range')):
        spec = E(ctx, CG, n + 'PAN2', [(128, 352, 0, 0)], transparent=9)
        px = real_pixels(scen, '@%sMAIN2.GUI:128x352:' % n)
        if px:
            spec.frames[0] = (ctx.Frame(128, 352, 0, 0, 9, rows=[list(px[r * 128:(r + 1) * 128]) for r in range(352)]), 3)
    # --- the buttons of the side pages: released, pressed, grayed (4.3.7: grayed `B + min(n - 1, S + 2)`), 3 frames  # choice ---------
    nav = {'PREV': (45, 17, -65, 20), 'NEXT': (45, 17, -88, 18)}
    for p in ('ARM', 'COR'):
        for k, f in nav.items():
            E(ctx, CG, p + k, times(f, 3))
    tab = {'ORDERS': (58, 18, -33, 21), 'BUILD': (58, 18, -32, 16)}
    for p in ('ARM', 'COR'):
        for k, f in tab.items():
            E(ctx, CG, p + k, times(f, 3))
    # (width, height, xoffset, yoffset): offsets from the item origin minus the gadget's (x, y), the same for every frame of an entry
    arm = {'MOVE': (54, 30, 0, 0), 'STOP': (54, 30, 0, 0), 'PATROL': (54, 30, -80, 7), 'ATTACK': (54, 30, -40, 27), 'DEFEND': (54, 30, -57, 17),
           'CAPTURE': (54, 30, 279, 164), 'RECLAIM': (54, 30, 260, 215), 'REPAIR': (54, 30, 245, 185), 'LOAD': (54, 30, -57, -4),
           'BLAST': (54, 30, 237, 141), 'UNLOAD': (54, 30, -48, -4)}
    for k, f in arm.items():
        E(ctx, CG, 'ARM' + k, times(f, 3))
    # the cycle buttons: FIREORD and MOVEORD show frames 0 to 3 for the values and 5 grayed (`ARMFIREORD:5`, `ARMMOVEORD:5`), so 6 frames;
    # ONOFF and CLOAK frame 4 grayed, so 5 frames (4.3.7: a grayed cycle button shows n - 1)
    E(ctx, CG, 'ARMFIREORD', times((113, 21, 253, 148), 6))
    E(ctx, CG, 'ARMMOVEORD', times((113, 21, 231, 143), 6))
    E(ctx, CG, 'ARMONOFF', times((113, 21, 231, 122), 5))
    E(ctx, CG, 'ARMCLOAK', times((113, 21, 225, 115), 5))
    # the Core page's buttons (CORFMD1.GUI: ui-antinuke-range, frame 3612); CORMOVE's frame 2 is 55 wide there (`5 247 60 277`)
    cor = {'MOVE': [(54, 30, -45, 9), (54, 30, -45, 9), (55, 30, -45, 9)], 'STOP': times((54, 30, -38, 15), 3),
           'PATROL': times((54, 30, -15, 18), 3), 'ATTACK': times((54, 30, -18, 6), 3), 'DEFEND': times((54, 30, -16, -12), 3),
           'BLAST': times((54, 30, 221, 167), 3)}
    for k, fr in cor.items():
        E(ctx, CG, 'COR' + k, fr)
    # the empty slot: one grayed frame (`igpatch:0` is the only frame the lists show, grayed: `B + min(n - 1, S + 2)` = 0 needs n = 1)
    E(ctx, CG, 'igpatch', [(64, 64, 171, 142)])
    # --- the dialogs' pictures (a gadget of kind 12: its top left is the gadget's (x, y), the origin 320, 240 above the offset) -----
    E(ctx, CG, 'IGOPT', [(128, 352, 320, 240)])
    # SPEEDSRT and VISUALSRT: the item's area is 128 1 277 354: 149 wide; the height only has to reach the target's bottom  # choice
    E(ctx, CG, 'SPEEDSRT', [(149, 354, 320, 240)])
    E(ctx, CG, 'VISUALSRT', [(149, 354, 320, 240)])
    E(ctx, CG, 'SOUNDSRT', [(149, 354, 320, 240)])
    E(ctx, CG, 'MUSICRT', [(149, 354, 320, 240)])
    for nm, xo, yo in (('CDPREV', 281, 151), ('CDSTOP', 279, 150), ('CDPLAY', 279, 152), ('CDNEXT', 282, 148)):
        E(ctx, 'anims/musicrt.gaf', nm, times((30, 15, xo, yo), 3))
    # --- generic entries (4.3.3): offsets set to 0 by the module -----------------------------------------------------------------
    E(ctx, CG, 'BackTile', times((64, 64, 32, 32), 9))
    E(ctx, CG, 'LISTBOX', times((16, 16, 8, 8), 9))
    # SLIDERS: frames 0 to 9 the vertical bar (s 0), 10 to 19 the horizontal bar (s 10): +0 first tile, +1 middle (repeated), +2 last,
    # +3 knob (the vertical knob is +3 top line, +4 middle rows, +5 bottom line), +6 less end, +7 its pressed frame, +8 more end, +9 pressed
    # (the pressed frame of a button is B + 1: `SLIDERS:19` in the lists). 14 and 15 are the horizontal knob's unused frames  # choice
    sl = [(16, 16), (16, 16), (16, 16), (10, 1), (10, 3), (10, 1), (16, 10), (16, 10), (16, 10), (16, 10),
          (16, 16), (16, 16), (16, 16), (10, 10), (10, 10), (10, 10), (9, 16), (9, 16), (9, 16), (9, 16)]
    E(ctx, CG, 'SLIDERS', [(w, h, w // 2, h // 2) for w, h in sl])
    # stage buttons: pressed frame n - 2 = 3 for 2 stages (`stagebuttn1:3`, `stagebuttn2:3`), so n = 5; the 3 and 4 stage ones n = 6, 7  # choice
    for k, n in ((1, 5), (2, 5), (3, 6), (4, 7)):
        E(ctx, CG, 'stagebuttn%d' % k, times((120, 20, 60, 10), n))
    # BUTTONS0: groups of 4 frames at 0, 4, ..., 24; the stored buttons use B 8 (120 by 20), 12 (96 by 20) and 24 (96 by 31); the others
    # are sizes no button of the lists has  # choice
    E(ctx, CG, 'BUTTONS0', group_frames([(72, 20), (72, 31), (120, 20), (96, 20), (144, 20), (144, 31), (96, 31)]))
    # CHECKBOX: generic entry of a check box (attribs 0x80); no list shows one  # choice
    E(ctx, CG, 'CHECKBOX', group_frames([(20, 20), (16, 16)]))
    # --- the panel archives: a unit's button is 64 by 64 (65 for ARMROCK), released, pressed, grayed  # choice (3 frames) -------------
    def units(file, items):
        for name, w, xo, yo in items:
            E(ctx, file, name, times((w, 64, xo, yo), 3))
    units('anims/armcom1.gaf', [(n, 64, 1, 0) for n in ('ARMSOLAR', 'ARMWIN', 'ARMESTOR', 'ARMMSTOR', 'ARMMEX', 'ARMMAKR')])
    units('anims/armca1.gaf', [(n, 64, 1, 0) for n in ('ARMSOLAR', 'ARMWIN', 'ARMESTOR', 'ARMMSTOR', 'ARMMEX', 'ARMMAKR')])
    units('anims/armcom2.gaf', [('ARMLAB', 64, 1, 0), ('ARMVP', 64, 1, 0), ('ARMAP', 64, 1, 0), ('ARMSY', 64, 281, 171), ('ARMLLT', 64, 1, 0),
                                ('ARMRAD', 64, 2, 0)])
    units('anims/armcom3.gaf', [(n, 64, 281, 171) for n in ('ARMSONAR', 'ARMTIDE', 'ARMUWES', 'ARMUWMS', 'ARMUWMEX', 'ARMFMKR')])
    units('anims/armlab1.gaf', [('ARMCK', 64, 281, 171), ('ARMPW', 64, 1, 0), ('ARMROCK', 65, 1, 0), ('ARMHAM', 64, 281, 171),
                                ('ARMJETH', 64, 281, 171)])
    units('anims/corfmd1.gaf', [('CORMAKEANTI', 64, 1, 0)])
    E(ctx, 'anims/armopt.gaf', 'OPTBG', [(128, 352, 320, 240)])
    E(ctx, 'anims/talk.gaf', 'console', [(508, 32, 319, 240)])
    fonts(ctx)


def fonts(ctx):
    """Both fonts' first entry with the 256 glyph frames: the codes the stored lists draw on the layers (and on screen) as the lists show
    them, the other codes from fake/picsizes.json (the glyphs drawn on `screen`) and else made up."""
    for n in (11, 12):
        file = 'anims/hattfont%d.gaf' % n
        extra = {}
        for key, v in ctx.picsizes.items():
            m = re.match(r'^%s:Haettenschweiler%%20\(120\):(\d+):(-?\d+),(-?\d+)$' % re.escape(file), key)
            if m:
                extra[int(m[1])] = (v[0], v[1], int(m[2]), int(m[3]))
        ctx.gaf_entry(file, HAT, 256, loop=0, sizes=glyph_frames(n, extra))


def finish(ctx):
    # the light bar of the options panel draws frame 2 of LIGHTBAR (4.8.3); a bottom-panel plug-in may define the entry, so only
    # extend it when it has less than 3 frames
    g = ctx.gafs.get(CG, {})
    e = g.get('LIGHTBAR')
    if e is not None and len(e.frames) < 3:
        sizes = []
        for f, _ in e.frames:
            sizes.append((f.width, f.height, f.x, f.y))
        while len(sizes) < 3:
            sizes.append((8, 352, 0, 0))
        ctx.gaf_entry(CG, 'LIGHTBAR', 3, sizes=sizes)
