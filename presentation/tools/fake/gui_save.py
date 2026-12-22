"""gui_save: made-up data of the multiplayer battle room, its dialogs, the unit restrictions and the saved-game screens (frontend spec 4.G):
the `.GUI` files `LOUNGE2 VIEWMAP CONTROL ALLIES RESTRICT2 SAVELIST LOADLIST LOADGAME` (gadgets as the spec's tables of 4.G.2.3, 4.G.3.3,
4.G.4.2, 4.G.5.1, 4.G.6, 4.G.7 and 4.G.8 give them), their GAF entries, the backing pictures, the keys of the unit definitions the
restrictions read, a few portraits, two lists of limits, and the sounds `MULTI` and `ALLY`.

Every position, size, text and group is the spec's; the pictures' pixels, the frame counts the spec does not give, the unit costs, the
`norestrict` and `wacky` marks and the contents of the lists are made up (`# choice`). `SELMAP.GUI` is the skirmish chapter's (gui_front.py)
and `YESORNO.GUI` the in-game dialogs' (gui_layers.py): the same layers (4.G.1).
"""
import struct, random
from _guikit import (gadget, panel, button, label, picture, gui_text, slider, BUTTON, LIST, INPUT, SLIDER, HOTSPOT, LABEL)


def gui(ctx, name, gadgets):
    ctx.write('guis/%s.GUI' % name, gui_text(ctx, gadgets), overwrite=True)


def pcx(w, h, pixels, pal):
    """A PCX of 8-bit indices with its palette (frontend spec 4.A.5.3)."""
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


def lbl(name, x, y, w, h, text, attribs, link='', active=1):
    return label(name, x, y, w, h, text, attribs=attribs, link=link, active=active)


def lounge2():
    g = [panel('lounge2.GUI', 640, 480, 0, 0)]
    g.append(gadget(INPUT, 'MESSAGE', 21, 441, 294, 20, [('maxchars', 63)], attribs=0))                              # 1
    g.append(lbl('MEMx', 397, 69, 34, 17, '0M', 0x12, active=0))                                                       # 2
    g.append(button('READYx', 479, 71, 16, 16, '', attribs=0x8a, active=0))                                            # 3
    g.append(gadget(LIST, 'OUTPUT', 21, 342, 414, 96, [], attribs=1, assoc=1))                                         # 4
    g.append(button('PREVMENU', 510, 416, 120, 20, 'Previous Menu', attribs=0x10002))                                  # 5
    g.append(button('START', 522, 437, 96, 31, 'Start Game', attribs=0x10002))                                         # 6
    g.append(lbl('PINGx', 435, 69, 34, 18, '0', 0x12, active=0))                                                       # 7
    g.append(button('MAP', 327, 306, 120, 20, 'Select Map', attribs=2))                                                # 8
    g.append(gadget(HOTSPOT, 'LOGOx', 179, 71, 16, 16, [], attribs=0x82c2))                                            # 9
    g.append(button('RESx', 293, 69, 90, 20, '1600 X 1200', attribs=2, active=0))                                      # 10
    g.append(button('SIDEx', 127, 69, 44, 20, '', attribs=1, active=0, stages=3))                                      # 11
    g.append(button('ALLYx', 202, 69, 38, 20, '', attribs=1, active=0, stages=4))                                      # 12
    g.append(slider('METAL', 510, 24, 120, 16, attribs=1, assoc=30, rng=106))                                          # 13
    g.append(lbl('RESCTEXT', 510, 12, 41, 16, 'Metal', 0x11, link='METAL'))                                           # 14
    g.append(slider('ENERGY', 510, 58, 120, 16, attribs=1, assoc=20, rng=106))                                         # 15
    g.append(lbl('TEXT', 510, 46, 57, 18, 'Energy', 0x11, link='ENERGY'))                                              # 16
    g.append(lbl('ENERGYTEXT', 578, 46, 37, 12, '#', 0x14))                                                            # 17
    g.append(lbl('METALTEXT', 578, 12, 37, 13, '#', 0x14))                                                             # 18
    g.append(button('PLAYERx', 9, 69, 96, 20, 'Player', attribs=2, active=0))                                          # 19
    g.append(button('COMMANDER', 510, 94, 120, 20, 'Continues|Game ends|Deathmatch', attribs=1, stages=3))             # 20
    g.append(button('MAPPING', 510, 175, 120, 20, 'Unmapped|Mapped', attribs=0x4001, stages=2))                        # 21
    g.append(button('LOSTYPE', 510, 215, 120, 20, 'True|Circular|Permanent', attribs=1, stages=3))                     # 22
    g.append(button('CHEATING', 510, 255, 120, 20, 'Disallowed|Allowed', attribs=0x4001, stages=2))                    # 23
    g.append(button('FIXEDLOC', 510, 134, 120, 20, 'Random|Fixed', attribs=1, stages=2))                               # 24
    g.append(button('WATCHING', 510, 295, 120, 20, 'Disallowed|Allowed', attribs=0x4001, stages=2))                    # 25
    g.append(lbl('MAPNAME', 110, 308, 191, 13, 'Map Name', 0x11))                                                      # 26
    g.append(slider('MAXUNITS', 510, 374, 120, 16, attribs=1, assoc=60, rng=106))                                      # 27
    g.append(lbl('MAXUNITSTEXT', 590, 362, 24, 14, '#', 0x14))                                                         # 28
    g.append(lbl('TEXT', 510, 362, 86, 14, 'Max Units', 0x11, link='MAXUNITS'))                                        # 29
    g.append(button('GAMEOPEN', 510, 335, 120, 20, 'Closed|Open', attribs=0x4001, stages=2))                           # 30
    g.append(button('RESTRICTIONS', 510, 396, 120, 20, 'Build Restrictions', attribs=2))                               # 31
    g.append(lbl('HELPTEXT', 9, 456, 447, 20, '', 0x12))                                                               # 32
    g.append(lbl('TEXT', 510, 80, 117, 14, 'Dead Commander', 0x11, link='COMMANDER'))                                  # 33
    g.append(lbl('TEXT', 510, 120, 117, 17, 'Location', 0x11, link='FIXEDLOC'))                                        # 34
    g.append(lbl('TEXT', 510, 160, 122, 16, 'Mapping Mode', 0x11, link='MAPPING'))                                     # 35
    g.append(lbl('TEXT', 510, 201, 120, 16, 'Line of Sight', 0x11, link='LOSTYPE'))                                    # 36
    g.append(lbl('TEXT', 510, 241, 114, 17, 'Cheat Codes', 0x11, link='CHEATING'))                                     # 37
    g.append(lbl('TEXT', 510, 281, 114, 16, 'Watching', 0x11, link='WATCHING'))                                        # 38
    g.append(lbl('TEXT', 510, 321, 119, 17, 'Game Status', 0x11, link='GAMEOPEN'))                                     # 39
    g.append(button('SYNCHING', 522, 437, 96, 31, 'Synching', attribs=0x12, grayed=1))                                 # 40
    g.append(gadget(HOTSPOT, 'battlestart', 508, 437, 125, 30, [], attribs=0, active=0))                               # 41
    g.append(picture('CDx', 105, 71, 16, 16))                                                                          # 42 (active 0 below)
    g.append(button('TEAMICONSx', 248, 69, 38, 20, '', attribs=1, active=0, stages=12))                                # 43
    # the picture CDx has `active` 0 in the table
    c, own = g[42]
    c[[k for k, _ in c].index('active')] = ('active', 0)
    return g


def viewmap():
    return [panel('HEADER', 330, 390, 141, 24, escdefault='PREVMENU'),
            button('OK', 191, 336, 96, 20, 'OK', attribs=2),
            gadget(HOTSPOT, 'MAPPIC', 46, 114, 125, 125, [], attribs=0),
            lbl('DESCRIPTION', 49, 269, 235, 20, 'Description', 1),
            lbl('SIZE', 49, 288, 235, 20, 'Size', 1),
            lbl('MAPNAME', 50, 71, 242, 19, 'mapname', 1)]


def control():
    g = [panel('control.GUI', 212, 369, 437, -402, crdefault='OK', escdefault='OK', defaultfocus='OK'),
         button('OK', 70, 317, 96, 31, 'OK', attribs=2)]
    ys = [31, 54, 77, 100]
    for i, y in enumerate(ys):
        g.append(button('PLAYER%d' % i, 62, y, 120, 20, 'BUTTON NAME', attribs=2))
    for i, y in enumerate([123, 147, 170, 193, 215]):
        g.append(button('PLAYER%d' % (4 + i), 61, y, 120, 20, 'BUTTON NAME', attribs=2))
    for i, y in enumerate([32, 55, 78, 101, 123, 146, 169, 192, 215]):
        g.append(gadget(HOTSPOT, 'LOGO%d' % i, 36, y, 20, 20, [], attribs=0))
    g.append(lbl('REJECTTEXT', 51, 13, 129, 17, 'Reject Player:', 0x12))
    g.append(button('WATCHING', 59, 255, 120, 20, 'No Watching|Watching OK', attribs=0x4001, stages=2))
    return g


def allies():
    ys = [12, 35, 58, 82, 104, 127, 150, 173, 196, 219]
    ays = [12, 35, 59, 82, 104, 127, 150, 173, 196, 219]
    g = [panel('allies.GUI', 241, 339, 240, 108, crdefault='OK', escdefault='OK', defaultfocus='OK')]
    for i, y in enumerate(ys):
        g.append(gadget(HOTSPOT, 'LOGO%d' % i, 10, y, 130, 20, [], attribs=0))
    for nm, x, y, w, h in (('PLAYER0', 14, 14, 120, 15), ('PLAYER1', 15, 36, 120, 16), ('PLAYER2', 16, 60, 116, 17), ('PLAYER3', 18, 84, 116, 15)):
        g.append(lbl(nm, x, y, w, h, '', 0x1a))
    for i, y in enumerate([129, 152, 176, 200]):
        g.append(lbl('PLAYER%d' % (5 + i), 15, y, 120, 16, '', 0x1a))
    g.append(button('OK', 79, 297, 96, 31, 'OK', attribs=2))
    g.append(lbl('PLAYER4', 14, 106, 120, 15, '', 0x1a))
    g.append(lbl('TEXT', 64, 250, 106, 17, 'Allied Victory', 0x12))
    g.append(button('VICTORY', 69, 268, 120, 20, 'Off|On', attribs=1, stages=2))
    for y in ays:
        g.append(button('ALLYx', 145, y, 38, 20, '', attribs=1, stages=4))
    for y in ays:
        g.append(button('TEAMICONSx', 193, y, 38, 20, '', attribs=1, stages=12))
    g.append(lbl('PLAYER9', 15, 224, 120, 14, '', 0x1a))
    return g


def restrict2():
    g = [panel('restrict2.GUI', 640, 480, 0, 0),
         slider('SCROLLSLIDER', 447, 50, 16, 399, attribs=2, assoc=1, rng=400, knobsize=175),
         gadget(LIST, 'PICLIST', 39, 57, 36, 385, [], attribs=1, assoc=1),
         button('OK', 480, 381, 120, 20, 'OK', attribs=2),
         button('Cancel', 479, 423, 120, 20, 'Cancel', attribs=2),
         button('Load', 478, 202, 120, 20, 'Load List', attribs=2),
         button('Save', 479, 254, 120, 20, 'Save List', attribs=2),
         gadget(LIST, 'DESCLIST', 80, 57, 213, 387, [], attribs=1, assoc=1)]
    ys = [66, 97, 130, 162, 193, 225, 258, 290, 322, 353, 386, 419]
    cys = [67, 100, 131, 163, 194, 227, 259, 292, 324, 355, 387, 421]
    for i, y in enumerate(ys):
        g.append(slider('SLIDER%d' % i, 293, y, 90, 16, attribs=1, assoc=11, rng=106))
    for i, y in enumerate(cys):
        g.append(lbl('COUNT%d' % i, 385, y, 50, 15, 'count%d' % i, 0x12))
    g.append(button('Reset', 479, 306, 120, 20, 'Reset List', attribs=2))
    return g


def listdlg(delete_text, games_xy, slider_xy, h, slider_h):
    return [panel('LoadList.GUI', 494, 420, 81, 27, crdefault='LOAD'),
            gadget(LIST, 'GAMES', games_xy[0], games_xy[1], 242, h, [], attribs=1, assoc=1),
            button('LOAD', 353, 325, 96, 20, 'OK', attribs=2),
            button('CANCEL', 353, 360, 96, 20, 'Cancel', attribs=2),
            slider('SLIDER', slider_xy[0], slider_xy[1], 16, slider_h, attribs=2, assoc=1, rng=178),
            gadget(INPUT, 'GAMENAME', 111, 275, 230, 20, [('maxchars', 20), ('text', 'Name Of List To Save')], attribs=0),
            button('DELETE', 368, 208, 96, 20, delete_text, attribs=2)]


def loadgame():
    return [panel('HEADER', 494, 420, 81, 27, crdefault='LOAD'),
            gadget(LIST, 'GAMES', 65, 71, 242, 176, [], attribs=1, assoc=1),
            button('LOAD', 353, 324, 96, 20, 'OK', attribs=2),
            button('CANCEL', 353, 359, 96, 20, 'Cancel', attribs=2),
            slider('SLIDER', 317, 63, 16, 184, attribs=2, assoc=1, rng=178),
            gadget(INPUT, 'GAMENAME', 111, 275, 230, 20, [('maxchars', 20), ('text', 'Name Of Game to Load')], attribs=0),
            lbl('GAMETYPE', 162, 315, 147, 15, 'Game type:', 0x21),
            lbl('MISSION', 162, 346, 157, 18, 'Mission/Map:', 0x21),
            lbl('TIME', 162, 378, 155, 15, 'Time elapsed:', 0x21),
            lbl('SIDE', 162, 330, 157, 18, 'text', 0x21),
            gadget(HOTSPOT, 'RADAR', 348, 71, 121, 113, [], attribs=0x402),
            lbl('DIFF', 162, 362, 155, 16, 'Difficulty', 0x21),
            button('DELETE', 367, 207, 96, 20, 'Delete Game', attribs=2),
            picture('SaveGame', 48, 17, 56, 12)]


def build(ctx):
    gui(ctx, 'LOUNGE2', lounge2())
    gui(ctx, 'VIEWMAP', viewmap())
    gui(ctx, 'CONTROL', control())
    gui(ctx, 'ALLIES', allies())
    gui(ctx, 'RESTRICT2', restrict2())
    gui(ctx, 'SAVELIST', listdlg('Delete List', (65, 71), (317, 63), 170, 184))
    gui(ctx, 'LOADLIST', listdlg('Delete Game', (86, 82), (339, 76), 170, 183))
    gui(ctx, 'LOADGAME', loadgame())
    # the pictures of the slot gadgets (4.G.2.3): `SIDEx` 5 frames, `ALLYx` 4, `TEAMICONSx` 12, `CDx` 1 and `battlestart` 9 frames of 128 x 31
    lg = 'anims/lounge2.gaf'
    ctx.gaf_entry(lg, 'SIDEx', 5, sizes=[(44, 20, 0, 0)] * 5)
    ctx.gaf_entry(lg, 'ALLYx', 4, sizes=[(38, 20, 0, 0)] * 4)
    ctx.gaf_entry(lg, 'TEAMICONSx', 12, sizes=[(38, 20, 0, 0)] * 12)
    ctx.gaf_entry(lg, 'CDx', 1, sizes=[(16, 16, 0, 0)])
    ctx.gaf_entry(lg, 'battlestart', 9, sizes=[(128, 31, 0, 0)] * 9)
    al = 'anims/allies.gaf'
    ctx.gaf_entry(al, 'ALLYx', 4, sizes=[(38, 20, 0, 0)] * 4)
    ctx.gaf_entry(al, 'TEAMICONSx', 12, sizes=[(38, 20, 0, 0)] * 12)
    ctx.gaf_entry('anims/loadgame.gaf', 'SaveGame', 1, sizes=[(56, 12, 0, 0)])
    ctx.gaf_entry('textures/logos.gaf', '32xlogos', 10, sizes=[(32, 32, 0, 0)] * 10)
    # the backing pictures (4.G.1)
    rnd = random.Random(11)
    pal = ctx.palette()
    for name, w, h in (('battleroom', 640, 480), ('DVIEWMAP', 640, 480), ('UnitRestrict5x', 640, 480), ('DSaveList', 640, 480),
                       ('DLoadList', 640, 480), ('DSAVEGAME2', 640, 480), ('DLOADGAME2', 640, 480)):
        px = bytearray(w * h)
        for y in range(h):
            for x in range(w):
                px[y * w + x] = (rnd.randrange(256) if (x * 5 + y * 11) % 7 == 0 else (x // 32 + y // 24) & 15)
        ctx.write('bitmaps/%s.PCX' % name, pcx(w, h, px, pal), overwrite=True)
    # a map with a real TNT header (4.G.2.6: the checksum of a TNT whose first field is 0x2000 is not 0)
    m = ctx.map('MP Test', 20, 20)
    m.minimap = (252, 252, bytes(rnd.randrange(256) for _ in range(252 * 252)))
    m.feature_names = ['tree1']
    m.feature_cells = {(3, 4): 0}
    m.ota = ('[GlobalHeader]\n{\n\tmissiondescription=A map of the multiplayer room test.;\n\tmemory=16 mb;\n\tnumplayers=2, 4;\n'
             '\t[SCHEMA 0]\n\t{\n\t\ttype=Network 1;\n\t\t[specials]\n\t\t{\n'
             + ''.join('\t\t\t[spot%d]\n\t\t\t{\n\t\t\t\tspecialwhat=StartPos%d;\n\t\t\t\tXPos=100;\n\t\t\t\tZPos=100;\n\t\t\t}\n' % (i, i + 1) for i in range(4))
             + '\t\t}\n\t}\n}\n')
    # two lists of limits (4.G.7.3): the count, then pairs (checksum, value)
    ctx.write('savegame/first.lst', struct.pack('<I', 2) + struct.pack('<Ii', 0x12345678, 5) + struct.pack('<Ii', 0x0, 0))
    ctx.write('savegame/second list.lst', struct.pack('<I', 0))


def finish(ctx):
    # the message box (frontend spec 4.F.9) when no other plug-in made it: the panel 372 by 272 at (116, 82), `OK` at (264, 208), 80 by 42
    if 'guis/msgbox.gui' not in ctx.written:
        gui(ctx, 'MSGBOX', [panel('MsgBox.GUI', 372, 272, 116, 82), button('OK', 264, 208, 80, 42, 'OK', attribs=2)])
    # the unit keys the restrictions read (4.G.6.1): `Side`, `BuildCostMetal`, `BuildCostEnergy`, the marks `norestrict` and `wacky`   # choice
    for i, u in sorted(ctx.units.items()):
        u.fbi.setdefault('Side', 'ARM' if u.name.lower().startswith('arm') else 'CORE')
        u.fbi.setdefault('BuildCostMetal', 40 + (i * 7) % 400)
        u.fbi.setdefault('BuildCostEnergy', 90 + (i * 13) % 900)
        if i % 17 == 5:
            u.fbi.setdefault('norestrict', 1)
        if i % 11 == 3:
            u.fbi.setdefault('wacky', 1)
    # a few portraits `unitpics/<unitname>.PCX` (4.G.6.5); the other units have none
    pal = ctx.palette()
    for i, u in sorted(ctx.units.items()):
        if i % 4 == 0 and i < 120:
            w = 64
            px = bytearray(w * w)
            for y in range(w):
                for x in range(w):
                    px[y * w + x] = 1 + ((x + y + i) // 8) % 200
            ctx.write('unitpics/%s.PCX' % u.name.upper(), pcx(w, w, px, pal), overwrite=True)
    # the sound names the chapter asks for (4.G Words): `MULTI` and `ALLY`, when the table has not got them
    import os
    p = os.path.join(str(ctx.root), 'gamedata/allsound.tdf')
    txt = open(p, encoding='latin-1').read() if os.path.exists(p) else ''
    add = ''
    for n in ('MULTI', 'ALLY'):
        if '[%s]' % n not in txt:
            add += '// c\n[%s]\n{\n\tsound=%s_f;\n\tvolume=1;\n}\n' % (n, n.lower())
    if add:
        ctx.plugin = 'gui_save'
        ctx.write('gamedata/allsound.tdf', txt + add, overwrite=True)
