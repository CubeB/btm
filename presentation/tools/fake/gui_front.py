"""gui_front: made-up data of the frontend (frontend spec 4.A to 4.F): the `.GUI` files of the main menu, the single player menu,
the skirmish screen, the map selector and the end mission screen (gadgets as the spec's tables give them), their GAF entries, the PCX
backdrops, three maps with their OTA and TNT files, the version file.

The files are made up: every position, size and text is the spec's; the pictures' pixels, the maps' headers and the glyphs the lists
never show are not.
"""
import struct, random
from _guikit import (gadget, panel, button, label, picture, gui_text, slider, BUTTON, LIST, SLIDER, HOTSPOT, PROGRESS, LABEL,
                     CENTRE, LEFT)

CG = 'anims/commongui.gaf'


def gui(ctx, name, gadgets):
    ctx.write('guis/%s.GUI' % name, gui_text(ctx, gadgets), overwrite=True)


def pcx(w, h, pixels, pal):
    """A PCX of 8-bit indices with its palette (4.A.5.3)."""
    hdr = bytearray(128)
    hdr[0] = 10
    hdr[1] = 5
    hdr[2] = 1
    hdr[3] = 8
    struct.pack_into('<HHHH', hdr, 4, 0, 0, w - 1, h - 1)
    out = bytearray(hdr)
    for y in range(h):
        row = pixels[y * w:(y + 1) * w]
        x = 0
        while x < w:
            v = row[x]
            n = 1
            while x + n < w and row[x + n] == v and n < 63:
                n += 1
            if n > 1 or v >= 0xC0:
                out.append(0xC0 | n)
                out.append(v)
            else:
                out.append(v)
            x += n
    out.append(12)
    for i in range(256):
        out += bytes(pal[i * 4:i * 4 + 3])
    return bytes(out)


def build(ctx):
    rnd = random.Random(7)
    # --- the layers ---------------------------------------------------------------------------------------------------------
    gui(ctx, 'MAINMENU', [
        panel('Mainmenu.GUI', 640, 480, 0, 0, defaultfocus='SINGLE'),
        button('SINGLE', 139, 393, 96, 20, 'SINGLE', 'S', attribs=2),
        button('MULTI', 139, 430, 96, 20, 'MULTI', 'M', attribs=2),
        button('INTRO', 409, 393, 96, 20, 'INTRO', 'I', attribs=2),
        button('EXIT', 409, 430, 96, 20, 'EXIT', 'E', attribs=2),
        button('Credits', 280, 440, 80, 40, '', '', attribs=0x402),
        label('DebugString', 320, 300, 300, 0, 'Debug Build', attribs=0x50, colorf=15, active=0),
    ])
    gui(ctx, 'SINGLE', [
        panel('Single.GUI', 640, 480, 0, 0, defaultfocus='NewCamp'),
        button('NewCamp', 447, 136, 118, 18, 'New Campaign', attribs=2),
        button('LoadGame', 447, 262, 118, 18, 'Load Game', attribs=2),
        button('Skirmish', 447, 178, 118, 18, 'Skirmish', attribs=2),
        button('PrevMenu', 447, 346, 118, 18, 'Previous Menu', attribs=2),
        button('AnyMsn', 483, 292, 47, 42, '', '', attribs=1026, active=0),
        button('Options', 447, 220, 118, 18, 'Options', attribs=2),
    ])
    g = [panel('Skirmish.GUI', 640, 480, 0, 0, crdefault='Start', escdefault='PrevMenu'),
         button('Start', 502, 430, 96, 31, 'Start', attribs=2),
         button('PrevMenu', 476, 379, 120, 20, 'Previous Menu', attribs=2),
         label('TEXT', 476, 132, 117, 13, 'Location', link='StartLocation'),
         label('TEXT', 476, 76, 119, 12, 'Commander', link='CommanderDeath'),
         button('SelectMap', 263, 379, 120, 20, 'Select Map', attribs=2),
         button('StartLocation', 476, 153, 120, 20, 'Fixed|Random', stages=2),
         button('CommanderDeath', 476, 96, 120, 20, 'Game ends|Continues', stages=2),
         button('Mapping', 476, 210, 120, 20, 'Unmapped|Mapped', stages=2),
         label('TEXT', 476, 189, 117, 14, 'Mapping', link='Mapping'),
         label('MapName', 47, 382, 195, 15, ''),
         label('TEXT', 476, 246, 119, 12, 'Line of Sight', link='LineOfSight'),
         button('LineOfSight', 476, 267, 120, 20, 'Permanent|True|Circular', stages=3),
         label('HELPTEXT', 42, 330, 447, 20, ''),
         button('Difficulty', 476, 324, 120, 20, 'Easy|Medium|Hard', stages=3),
         label('TEXT', 476, 303, 118, 12, 'Difficulty', link='Difficulty')]
    # the difficulty button's help text is a key of the gadget
    c, own = g[14]
    c.append(('help', 'Adjust skirmish difficulty.'))
    gui(ctx, 'SKIRMISH', g)
    sel = [panel('SelMap.GUI', 494, 420, 84, 12, bg='NULL', crdefault='MAPNAMES', escdefault='PREVMENU', defaultfocus='MAPNAMES'),
           gadget(LIST, 'MAPNAMES', 60, 86, 230, 193, [], attribs=1, assoc=1),
           button('PREVMENU', 356, 360, 96, 20, 'Cancel', attribs=2),
           button('LOAD', 357, 325, 96, 20, 'Select Map', attribs=2),
           gadget(SLIDER, 'SLIDER', 305, 75, 16, 203, [('range', 197), ('knobpos', 0), ('knobsize', 175), ('thick', 0)], assoc=1),
           gadget(HOTSPOT, 'MAPPIC', 347, 147, 125, 125),
           label('DESCRIPTION', 60, 300, 235, 31, 'Description'),
           label('SIZE', 60, 330, 235, 18, 'Size')]
    gui(ctx, 'SELMAP', sel)
    end = [panel('EndMsn.GUI', 640, 480, 0, 0, crdefault='Start'),
           button('Start', 460, 315, 120, 20, 'Start', attribs=2, active=0),
           button('LoadGame', 460, 341, 120, 20, 'Load Game', attribs=2, active=0),
           button('SaveGame', 460, 368, 120, 20, 'Save Game', attribs=2, active=0),
           button('MainMenu', 460, 395, 120, 20, 'Main Menu', attribs=2, active=0),
           gadget(SLIDER, 'KNOB', 347, 384, 16, 76, [('range', 60), ('knobpos', 0), ('knobsize', 10), ('thick', 0)], assoc=17, active=0),
           gadget(LIST, 'Missions', 16, 385, 315, 73, [], attribs=513, assoc=17, active=0),
           button('Difficulty', 460, 442, 120, 20, 'Easy|Medium|Hard', attribs=1, stages=3, active=0),
           label('AdjustDiff', 460, 423, 120, 15, 'Adjust Difficulty', attribs=2, active=0)]
    gui(ctx, 'ENDMSN', end)
    # the message box (frontend spec 4.F.9): the panel 372 by 272 at (116, 82), `OK` at (264, 208), 80 by 42
    gui(ctx, 'MSGBOX', [panel('MsgBox.GUI', 372, 272, 116, 82), button('OK', 264, 208, 80, 42, 'OK', attribs=2)])
    # --- the pictures ----------------------------------------------------------------------------------------------------------
    ctx.gaf_entry('anims/mainmenu.gaf', 'Credits', 5, sizes=[(80, 40, 290, 219)] * 5)
    ctx.gaf_entry('anims/single.gaf', 'AnyMsn', 5, sizes=[(48, 44, 0, 0)] * 5)
    sk = 'anims/skirmish.gaf'
    ctx.gaf_entry(sk, 'skirmname', 1, sizes=[(112, 20, 265, 172)])
    ctx.gaf_entry(sk, 'SIDEx', 2, sizes=[(44, 20, 230, 200)] * 2)
    ctx.gaf_entry(sk, 'skirmmet', 1, sizes=[(46, 20, 37, 209)])
    # the team icons are stored compressed (the kit draws a hot spot's compressed picture as a sprite, 4.3.9)
    for fr, _ in ctx.gaf_entry(sk, 'TEAMICONSx', 12, sizes=[(38, 20, 244, 173)] * 12).frames:
        fr.compressed = 1
    ctx.gaf_entry('textures/logos.gaf', '32xlogos', 10, sizes=[(32, 32, 0, 0)] * 10)
    ctx.gaf_entry('anims/igtitles.gaf', 'igvictory', 1, sizes=[(129, 29, 59, 15)])
    ctx.gaf_entry('anims/igtitles.gaf', 'igdefeat', 1, sizes=[(101, 29, 48, 13)])
    # --- the backdrops -----------------------------------------------------------------------------------------------------------
    pal = ctx.palette()
    for name in ('FrontendX', 'singlebg', 'loadgame2bg', 'Skirmsetup4x', 'DSELECTMAP2', 'Outcome0', 'outcome0', 'Outcome1', 'outcome1'):
        px = bytearray(640 * 480)
        for y in range(480):
            for x in range(640):
                px[y * 640 + x] = (rnd.randrange(256) if (x * 7 + y * 13) % 5 == 0 else (x // 40 + y // 30) & 15)
        ctx.write('bitmaps/%s.PCX' % name, pcx(640, 480, px, pal), overwrite=True)
    # --- the data files --------------------------------------------------------------------------------------------------------
    ctx.write('gamedata/version.tdf', '[Version]\n{\n\tGPFVersion=v3.0;\n}\n')
    ctx.write('maps/multiplay.tdf', '[x]\n{\n}\n')
    maps = [('Canal Crossing', 514, 552, '16 mb', '2, 4, 8', '16 X 17  Four land masses separated by canals.'),
            ('Coast To Coast', 210, 126, '16 mb', '2', '7 X 4  Water between two coasts. Weak tides.'),
            ('Cavedog Links CC', 300, 300, '8 mb', '2, 4', 'Links.'), ('Checker Ponds', 300, 300, '8 mb', '2, 4', 'Ponds.'),
            ('Cluster Freak', 300, 300, '8 mb', '2, 4', 'Freak.'), ('Comet Catcher', 300, 300, '8 mb', '2, 4', 'Comet.'),
            ('Core Prime Industrial Area', 300, 300, '8 mb', '2, 4', 'Core.'), ('Coremageddon', 300, 300, '8 mb', '2, 4', 'Core wars.'),
            ('Crater Islands', 300, 200, '8 mb', '2', 'Craters.'), ('Crystal Cracked', 300, 300, '8 mb', '2, 4', 'Crystal.'),
            ('Crystal Isles', 300, 300, '8 mb', '2, 4', 'Crystal.'), ('Crystal Maze', 300, 300, '8 mb', '2, 4', 'Crystal.')]
    maps += [('A%02d map' % i, 300, 300, '8 mb', '2', 'Fill.') for i in range(12)]
    maps += [('Z%02d map' % i, 300, 300, '8 mb', '2', 'Fill.') for i in range(75)]
    for name, cw, ch, mem, npl, desc in maps:
        starts = ''.join('\t\t\t[spot%d]\n\t\t\t{\n\t\t\t\tspecialwhat=StartPos%d;\n\t\t\t\tXPos=100;\n\t\t\t\tZPos=100;\n\t\t\t}\n' % (i, i + 1) for i in range(10))
        ota = ('[GlobalHeader]\n{\n\tmissiondescription=%s;\n\tmemory=%s;\n\tnumplayers=%s;\n\tkillmul=10;\n\ttimemul=5;\n'
               '\t[SCHEMA 0]\n\t{\n\t\ttype=Network 1;\n\t\t[specials]\n\t\t{\n%s\t\t}\n\t}\n}\n') % (desc, mem, npl, starts)
        ctx.write('maps/%s.ota' % name, ota, overwrite=True)
        # the TNT: the header with the minimap's offset and its block, 252 by 252
        t = bytearray(64)
        struct.pack_into('<I', t, 4, cw)
        struct.pack_into('<I', t, 8, ch)
        struct.pack_into('<I', t, 0x28, 64)
        struct.pack_into('<I', t, 0x2c, 1)
        mini = bytearray(rnd.randrange(256) for _ in range(252 * 252))
        ctx.write('maps/%s.tnt' % name, bytes(t) + struct.pack('<II', 252, 252) + bytes(mini), overwrite=True)
    # a map that is not listed (no network schema) and a file with no header
    ctx.write('maps/Solo.ota', '[GlobalHeader]\n{\n\tmissiondescription=x;\n\t[SCHEMA 0]\n\t{\n\t\ttype=Campaign;\n\t}\n}\n', overwrite=True)


def finish(ctx):
    # BUTTONS0: the group at frame 20 is the message box's 80 by 20 button (frontend spec 4.F.9); the others as gui_gaf made them
    spec = ctx.gafs[CG]['BUTTONS0']
    from common import solid_frame
    for k in range(20, 24):
        spec.frames[k] = (solid_frame(80, 20, 40, 10, colour=1 + k), 3)
