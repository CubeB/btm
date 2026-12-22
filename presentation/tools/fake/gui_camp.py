"""gui_camp: made-up data of the campaign screens (frontend spec 4.B.3 to 4.B.11): `NEWGAME.GUI` and `MSNBRIEF.GUI` (gadgets as the spec's
tables give them), their GAF entries, the three FNT files of the briefing, the pictures, the campaign files (`camps/*.tdf`), the
briefings (`camps/briefs/*.TXT`) and the mission files (`maps/*.ota`) the campaign screens read.

Every position, size and text of a layer is the spec's; the pictures' pixels, the campaigns, the missions and the briefing texts are
made up (the side data of `panels.py` names the sides `Arm` and `Core`, so the campaign files say `campaignside=Arm` and `Core`).
"""
import struct
from _guikit import (gadget, panel, button, label, gui_text, slider, BUTTON, LIST, SLIDER, HOTSPOT, LABEL, FONT, CENTRE, LEFT)
from gui_front import pcx


def gui(ctx, name, gadgets):
    ctx.write('guis/%s.GUI' % name, gui_text(ctx, gadgets), overwrite=True)


def fnt(height, widths, default=7):
    """A `fonts/*.fnt` (frontend 4.A.5.4): byte 0 the height, byte 3 the first code, from byte 4 the 16-bit offsets of the glyphs
    (codes 32 to 255; 0 for none), at an offset one byte, the glyph's width."""
    first = 32
    table = bytearray()
    data = bytearray()
    base = 4 + 2 * (256 - first)
    for c in range(first, 256):
        if c >= 127:
            table += struct.pack('<H', 0)
            continue
        table += struct.pack('<H', base + len(data))
        data += bytes([widths.get(chr(c), default)]) + bytes(height)
    return bytes([height, 0, 0, first]) + bytes(table) + bytes(data)


NARROW = {c: 4 for c in "il.,;:'|!1 "}
WIDE = {c: 10 for c in 'mwMW'}

# the planets the missions name: the briefing GAFs that exist (the others have none: 4.B.6.2 step 6)
PLANETS = {'greenbrief': ('GreenPan', 'GreenRotate'), 'lunarbrief': ('LunarPan', 'LunarRotate'), 'lunar2brief': ('Lunar2Pan', 'Lunar2Rotate')}

# the briefing texts (CR LF line ends as a DOS file has them; `&R` opens a red span, `&G` a green one, `&` closes it)
BRIEFS = {
    'ac01': ('&R*PRIORITY CRITICAL*&\n\nCommander, the enemy has set up a forward base on the northern plateau. Destroy the hostile fortress '
             'before it can launch its attack on our colony.\nUse your forces wisely: a well-timed raid with fast units will break their '
             'supply lines. Capture the resource sites on the way and build up your economy before the main push, and keep '
             'the commander out of the front line.\n\nThe enemy has radar, so expect scouts and early air raids from the east. '
             'Watch your energy levels, because the plasma batteries of the enemy drain the grid. A last word: the weather '
             'will change during the battle, and the wind speed shown above decides how well your wind generators will work.\n'
             'Good luck, Commander. The fate of the colony is in your hands, and in the hands of the troops who follow you '
             'into the valley of the shadow. &Rno retreat& is the order of the day.\n'),
    'ac02': ('&R*SPECIAL PRIORITY*&\n\nA short briefing: hold the line. Take the bridge, then the pass, then the hill and wait for the second wave '
             'of the tanks before you go on with the attack on the northern base of the enemy. Do not forget to keep the radar running.\n'
             'More lines follow here so that a second page exists, and then even more lines so that a third page exists too for the test.\n'),
    'ac04': 'Anything-goes briefing with a very-long-hyphenated-word and a second line to wrap around at some point of the text\r\n',
}

MISSIONS = [  # file, brief, planet, wind min, max, gravity, schema ok, extra
    ('AC01', 'ac01', 'Green planet', 1000, 3000, 112, True),
    ('AC02', 'ac02', 'Green planet', 1500, 2500, 112, True),
    ('AC03', 'ac03', 'Lava', 10, 10, 160, True),     # no brief file; the planet has no briefing GAF
    ('AC04', 'ac04', 'Mystery', -5, 9, 90, True),    # a planet the table does not have
    ('M5', '', 'Green planet', 3, 8, 112, True),   # no briefing text
    ('M6', 'ac02', 'Green planet', 1, 3, 112, False),  # no schema of any difficulty
]

CAMPAIGNS = [  # file name (without .tdf), campaignside, missions: (name, file)
    ('Arm Campaign', 'Arm', [('1: A Hero Returns', 'AC01'), ('2: CORE Kbot Base, Destroy It!', 'AC02'), ('3: Spider Technology', 'AC03'),
                             ('4: CORE Contamination Spreads...', 'AC04'), ('5: Silence', 'M5'), ('6: Broken Mission', 'M6'),
                             ('7: Missing File', 'M7')] + [('%d: Filler %d' % (n, n), 'AC02') for n in range(8, 26)]),
    ('Arm Campaign - Core Contingency', 'Arm', [('Contingency 1', 'AC01'), ('Contingency 2', 'AC02')]),
    ('Battle Tactics - Arm Long', 'Arm', [('Long 1', 'AC01'), ('Long 2', 'AC02'), ('Long 3', 'AC03')]),
    ('Battle Tactics - Arm Medium', 'Arm', [('Medium 1', 'AC01')]),
    ('Battle Tactics - Arm Short', 'Arm', [('Short 1', 'AC02')]),
    ('Battle Tactics - Arm Very Short', 'Arm', [('Very Short 1', 'AC01')]),
    ('Battle Tactics - Core Long', 'Core', [('1: Corealpha one', 'AC02'), ('2: Corealpha twoo', 'AC01'), ('3: Corealpha three', 'AC03'),
                                            ('4: Corealpha fourr', 'AC02'), ('5: Corealpha five', 'AC01'), ('6: Corealpha six', 'AC03')]),
    ('Battle Tactics - Core Medium', 'Core', [('Core Medium 1', 'AC01')]),
    ('Battle Tactics - Core Short', 'Core', [('Core Short 1', 'AC02')]),
    ('Core Campaign', 'Core', [('1: The Core Rises', 'AC02'), ('2: Core Two', 'AC01'), ('3: Core Three', 'AC03')]),
    ('EXAMPLE', 'ALL', [('Example Mission', 'AC01')]),
    ('Krogoth Encounter', 'Arm', [('Krogoth One', 'AC01'), ('Krogoth Two', 'AC04')]),
    ('NoHeader', None, [('Nothing', 'AC01')]),       # no section HEADER: skipped, the scan goes on
]


def build(ctx):
    # --- the layers ---------------------------------------------------------------------------------------------------------
    gui(ctx, 'NEWGAME', [
        panel('NewGame.GUI', 640, 480, 0, 0, crdefault='Start', escdefault='PrevMenu'),
        button('PrevMenu', 461, 372, 119, 19, 'Previous Menu', attribs=2, assoc=243),
        button('Start', 486, 416, 95, 29, 'Start', attribs=2, assoc=243),
        gadget(LIST, 'Campaign', 34, 314, 318, 142, [], attribs=1, assoc=7, active=0),
        gadget(SLIDER, 'CampaignKnob', 369, 314, 15, 136, [('range', 100), ('knobpos', 0), ('knobsize', 20), ('thick', 0)], attribs=2, assoc=7, active=0),
        gadget(SLIDER, 'MissionsKnob', 369, 388, 15, 74, [('range', 50), ('knobpos', 0), ('knobsize', 20), ('thick', 0)], attribs=2, assoc=19, active=0),
        gadget(LIST, 'Missions', 34, 386, 318, 78, [], attribs=1, assoc=19, active=0),
        button('Side0', 177, 74, 132, 106, '', '', attribs=1042, assoc=49),
        button('Side1', 424, 74, 129, 104, '', '', attribs=1042, assoc=49),
        gadget(LABEL, 'SIDENAME', 380, 140, 0, 0, [('text', '')], attribs=1026, assoc=243),
        button('Difficulty', 461, 327, 108, 20, 'Easy|Medium|Hard', attribs=2, assoc=45, stages=3),
        button('Arm', 209, 250, 95, 20, 'Arm', attribs=18, assoc=35),
        button('Core', 456, 250, 95, 20, 'Core', attribs=18, assoc=35),
        gadget(LABEL, 'TEXT', 463, 308, 117, 12, [('text', 'Set Difficulty')], attribs=1, assoc=243),
    ])
    gui(ctx, 'MSNBRIEF', [
        panel('MsnBrief.GUI', 640, 480, 0, 0, bg='PANEL', crdefault='Start', escdefault='PrevMenu', defaultfocus='SHUTUP'),
        button('PrevMenu', 475, 394, 120, 20, 'Previous', attribs=2),
        button('Start', 499, 432, 96, 31, 'Start', attribs=2),
        gadget(HOTSPOT, 'PLANET', 0, 0, 224, 107, [('hotornot', 0)], attribs=1026),
        gadget(HOTSPOT, 'PANORAMA', 45, 130, 550, 123, [('hotornot', 0)], attribs=1026),
        label('MOREBAR', 47, 437, 370, 15, '', attribs=1298),
        label('TextRegion', 48, 285, 360, 148, '', attribs=1297),
        gadget(FONT, 'FONT', 0, 0, 0, 0, [('filename', 'smlfont')]),
        gadget(FONT, 'FONT', 0, 0, 0, 0, [('filename', 'armfont')]),
        gadget(FONT, 'FONT', 0, 0, 0, 0, [('filename', 'corefont')]),
        gadget(HOTSPOT, 'SOLARSYSTEM', 415, 0, 225, 107, [('hotornot', 0)], attribs=1024, active=0),
        button('SHUTUP', 475, 283, 120, 20, 'No Narration|Narration', attribs=16385, stages=2),
    ])
    # --- the pictures ----------------------------------------------------------------------------------------------------------
    ctx.gaf_entry('anims/newgame.gaf', 'Side0', 4, sizes=[(160, 160, 0, 0)] * 4)
    ctx.gaf_entry('anims/newgame.gaf', 'Side1', 4, sizes=[(160, 160, 0, 0)] * 4)
    for gaf, (pan, rot) in PLANETS.items():
        f = 'anims/%s.gaf' % gaf
        # the stock `...Pan` and `...Rotate` entries are compressed (4.B.6.3: the kit draws their frames as sprites); frame 0's offsets as 4.B.6.3 gives
        for fr, _ in ctx.gaf_entry(f, pan, 4, sizes=[(700, 122, 320, 214), (600, 122, 3, 4), (600, 122, 3, 4), (520, 122, 3, 4)]).frames:
            fr.compressed = 1
        for fr, _ in ctx.gaf_entry(f, rot, 6, sizes=[(223, 107, 131, 71)] * 6, duration=3).frames:
            fr.compressed = 1
        ctx.gaf_entry(f, 'PanMask', 2, sizes=[(640, 480, 0, 0)] * 2)
    pal = ctx.palette()
    rev = b''.join(pal[4 * (255 - i):4 * (256 - i)] for i in range(256))
    # the glamour picture's palette: its smallest nonzero component is 8 and none is 9 (4.F.6, "Recorded": eight steps of the fade)
    glam = bytes(8 if 0 < v < 10 else v for v in rev)
    for name, p in (('playanygame4', pal), ('newcampaign4', pal), ('newcampaign4x', pal), ('mbriefARM', rev), ('mbriefCOR', rev),
                    ('glamour/Arm01', glam), ('glamour/Cor01', pal)):
        px = bytearray(640 * 480)
        for y in range(480):
            for x in range(640):
                px[y * 640 + x] = ((x // 32) * 3 + (y // 24) * 5 + len(name)) & 255
        ctx.write('bitmaps/%s.PCX' % name, pcx(640, 480, px, p), overwrite=True)
    # --- the fonts of the briefing (heights 11, 17 and 14: 4.B.6.1) ------------------------------------------------------------
    ctx.write('fonts/smlfont.fnt', fnt(11, dict(NARROW)))
    ctx.write('fonts/armfont.fnt', fnt(17, dict(NARROW, **WIDE)))
    ctx.write('fonts/corefont.fnt', fnt(14, dict(NARROW, **WIDE)))
    # --- the campaigns, the missions, the briefings ------------------------------------------------------------------------------
    for name, side, missions in CAMPAIGNS:
        items = []
        if side is not None:
            items.append(('HEADER', [('campaignside', side), ('campaignname', name)]))
        for n, (mname, mfile) in enumerate(missions):
            items.append(('MISSION%d' % n, [('missionname', mname), ('missionfile', mfile + '.ota')]))
        ctx.write('camps/%s.tdf' % name, ctx.tdf(items), overwrite=True)
    ctx.write('camps/.hidden.tdf', '[HEADER]\n{\n\tcampaignside=ALL;\n}\n', overwrite=True)
    ctx.write('camps/ZZ Empty.tdf', '', overwrite=True)
    for mfile, brief, planet, wmin, wmax, grav, ok in MISSIONS:
        schemas = [('Schema 0', [('type', 'Easy')]), ('Schema 1', [('type', 'Medium')]), ('Schema 2', [('type', 'Hard')])] if ok else \
                  [('Schema 0', [('type', 'Solo')])]
        keys = [('missiondescription', 'A made-up mission'), ('brief', brief), ('narration', brief + 'n' if brief else ''),
                ('glamoursound', brief + 'g' if brief else ''), ('Planet', planet), ('minwindspeed', wmin), ('maxwindspeed', wmax),
                ('gravity', grav), ('killmul', 50), ('timemul', 0), ('nomovie', 0), ('glamour', 'arm01' if mfile == 'AC01' else ''),
                ('numplayers', 2), ('memory', '16 mb')]
        ctx.write('maps/%s.ota' % mfile, ctx.tdf([('GlobalHeader', keys + schemas)]), overwrite=True)
    # the missions' maps: a TNT with the minimap block (4.B.9: the load's minimap items read the mission's file)
    import random
    rnd = random.Random(7)
    for mfile in ('AC01', 'AC02', 'AC03', 'AC04'):
        t = bytearray(64)
        struct.pack_into('<I', t, 4, 300)
        struct.pack_into('<I', t, 8, 300)
        struct.pack_into('<I', t, 0x28, 64)
        struct.pack_into('<I', t, 0x2c, 1)
        mini = bytearray(rnd.randrange(256) for _ in range(252 * 252))
        ctx.write('maps/%s.tnt' % mfile, bytes(t) + struct.pack('<II', 252, 252) + bytes(mini), overwrite=True)
    for name, text in BRIEFS.items():
        ctx.write('camps/briefs/%s.TXT' % name, text, overwrite=True)


def finish(ctx):
    # the menu sounds of the campaign screens (4.B.10) that the made-up sound table of `base` does not have: appended at its end
    p = ctx.root / 'gamedata/allsound.tdf'
    text = p.read_text(encoding='latin-1')
    for n in ('SIDESELECT', 'SIDESELECT2', 'MORE', 'ENDGAMESTATBAR', 'ENDGAMESCORE', 'ACTIVATEALLSTATBARS'):
        if '[%s]' % n not in text.upper():
            text += '// c\n[%s]\n{\n\tsound=%s_f;\n\tvolume=1;\n}\n' % (n, n.lower())
    ctx.write('gamedata/allsound.tdf', text, overwrite=True)
