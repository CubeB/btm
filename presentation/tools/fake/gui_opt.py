"""gui_opt: made-up data of the options screens and dialogs (frontend spec 4.D): the `.GUI` files of the frontend's options panel
(`STARTOPT`) and its pages (`SPEEDS`, `SOUNDS`, `MUSIC`, `VISUALS`), of the help, mission briefing, game settings and restart dialogs
(`HELP`, `BRIEFING`, `GAMEOPTIONS`, `RESTART`), their backing pictures, `gamedata/help.tdf`, the two FNT fonts of the briefing, a campaign
with one mission and its briefing text, and the page archive `anims/music.gaf`.

Every position, size, text, kind and group of a gadget is the spec's table (4.D.3, 4.D.4, 4.D.5, 4.D.7 to 4.D.10); what the spec does not
give (the music page's positions, the label sizes, the pictures' pixels, the help rows' words, the briefing's text) is made up and marked
`# made up`.
"""
import struct
from _guikit import gadget, panel, button, label, slider, gui_text, CENTRE, LEFT, RADIO

FONT = 7


def gui(ctx, name, gadgets):
    common, own = gadgets[0]
    own.append(('totalgadgets', len(gadgets) - 1))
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


def hslider(name, x, y, w=121, assoc=0):
    """A horizontal slider of a frontend page: attribs 1; the range is the widgets' (w - 18 - 10 - 4)."""
    return slider(name, x, y, w, 16, attribs=1, assoc=assoc, rng=w - 32, knobsize=10)


def stage(name, x, y, text, stages, w=120, h=20, assoc=0):
    return button(name, x, y, w, h, text=text, assoc=assoc, stages=stages)


def small_label(name, x, y, text, w=120, h=14, **kw):
    return label(name, x, y, w, h, text, **kw)


def layers():
    L = {}
    # 4.D.3: the panel; the radio buttons are group 30, the others group 243; `PREV` is `defaultfocus`; `escdefault` and `crdefault` empty
    L['STARTOPT'] = [
        panel('Startopt.GUI', 640, 480, 0, 0, defaultfocus='PREV'),
        button('SOUND', 68, 82, 120, 20, 'SOUND', attribs=CENTRE | RADIO, assoc=30),
        button('SPEEDS', 68, 182, 120, 20, 'INTERFACE', attribs=CENTRE | RADIO, assoc=30),
        button('VISUALS', 68, 232, 120, 20, 'VISUALS', attribs=CENTRE | RADIO, assoc=30),
        button('PREV', 478, 285, 120, 20, 'OK', attribs=CENTRE, assoc=243),
        button('CANCEL', 478, 325, 120, 20, 'Cancel', attribs=CENTRE, assoc=243),
        button('MUSIC', 68, 132, 120, 20, 'MUSIC', attribs=CENTRE | RADIO, assoc=30),
        button('RESTORE', 478, 365, 120, 20, 'Restore Default', attribs=CENTRE, assoc=243),
        button('UNDO', 478, 405, 120, 20, 'Undo Changes', attribs=CENTRE, assoc=243),
    ]
    # 4.D.4: the speed page; the stage button UNITCHAT holds the file key `o` (79), which takes `O` from `PREV` in the merged layer
    L['SPEEDS'] = [
        panel('Speeds.GUI', 640, 480, 0, 0),
        hslider('GAME', 281, 102), hslider('SCREEN', 281, 159), hslider('TXTSCROL', 281, 215), hslider('MAXLINES', 281, 271),
        button('UNITCHAT', 282, 326, 120, 20, 'Off|Medium|Full', key=79, stages=3),
        button('LEFTCLICK', 281, 383, 120, 20, 'Left Click|Right Click', stages=2),
        small_label('TEXT', 283, 82, 'Game Speed'), small_label('TEXT', 282, 139, 'Screen Scroll'),
        small_label('TXTTEXT', 284, 194, 'Screen Text Delay'), small_label('TEXT', 301, 363, 'Interface'),
        small_label('TEXT', 279, 306, 'Unit Text Acks'), small_label('TEXT', 283, 250, 'Text Lines'),
        small_label('GAMETEXT', 298, 93, '', w=60),
    ]
    # 4.D.5: the sound page (640 by 479, position (0, 1)); the stage button TEST is a plain button holding the file key `c`
    L['SOUNDS'] = [
        panel('Sounds.GUI', 640, 479, 0, 1),
        stage('MODE', 277, 101, 'Off|Mono|3D', 3),
        label('VOLTEXT', 277, 149, 120, 18, 'Sound Volume'),
        hslider('FXVOL', 276, 171),
        stage('SPEECH', 277, 236, 'Off|Medium|Full', 3),
        button('TEST', 276, 284, 120, 20, 'Sound Test', key=99),
        small_label('TEXT', 277, 85, 'Sound Mode'),     # made up: its place
        small_label('TEXT', 277, 220, 'Unit Sounds'),   # made up: its place
    ]
    # 4.D.5: the music page of the frontend (positions of the recorded frame 98 of `frontend-menu-settings`; the sizes of the labels are made up)
    L['MUSIC'] = [
        panel('Music.GUI', 640, 480, 0, 0),
        stage('NOTRAK', 280, 103, 'Off|On', 2),
        small_label('TEXT', 317, 83, 'CD Music'),
        hslider('MUSICVOL', 280, 170),
        small_label('TEXT', 304, 152, 'Music Volume'),
        stage('TRACKTYPE', 280, 313, 'Building|Battle|Victory|Defeat|Unused', 5),
        button('CDPREV', 281, 262, 30, 15), button('CDSTOP', 311, 262, 30, 15), button('CDPLAY', 341, 262, 30, 15),
        button('CDNEXT', 371, 262, 30, 15),
        label('TRACKNUM', 279, 283, 120, 14, '#', attribs=2),
        stage('TRACKMODE', 281, 215, 'Play All|Random|Repeat|Custom', 4),
    ]
    # 4.D.5: the visual page (639 by 480)
    L['VISUALS'] = [
        panel('Visuals.GUI', 639, 480, 0, 0),
        hslider('GAMMA', 278, 99, w=122), hslider('VIDSLDR', 278, 181),
        label('VIDVAL', 281, 165, 120, 14, '640x480'),
        button('SHADING', 278, 245, 120, 20, 'Off|On', key=79, stages=2), stage('ANTI', 278, 313, 'Off|On', 2), stage('BSHADOWS', 278, 381, 'Off|On', 2),
        small_label('TEXT', 278, 83, 'Gamma'), small_label('TEXT', 278, 149, 'Screen Size'), small_label('TEXT', 278, 229, 'Shading'),
        small_label('TEXT', 278, 297, 'Anti-aliasing'), small_label('TEXT', 278, 365, 'Shadows'),
    ]
    # 4.D.7: the help dialog; `TEXT` is inactive in the file
    L['HELP'] = [
        panel('Help.GUI', 492, 419, 0, 0, crdefault='OK', escdefault='OK', defaultfocus='Page'),
        label('TEXT', 6, 16, 365, 16, 'Keyboard Commands', active=0),
        button('OK', 310, 377, 120, 20, 'OK', attribs=CENTRE),
        button('Page', 63, 377, 120, 20, 'Page 1|Page 2|Page 3', stages=3),
    ]
    # 4.D.8: the mission briefing dialog: the panel is at (16, 138), 607 by 203; MOREBAR and TextRegion are not clickable in the file (0x10)
    L['BRIEFING'] = [
        panel('Briefing.GUI', 607, 203, 16, 138),
        button('OK', 478, 165, 95, 20, 'OK', attribs=CENTRE),
        label('MOREBAR', 23, 175, 370, 15, '', attribs=0x10),
        label('TextRegion', 24, 17, 360, 148, '', attribs=0x11),
        gadget(FONT, 'FONT', 0, 0, 0, 0, [('filename', 'smlfont')]),
        gadget(FONT, 'FONT', 0, 0, 0, 0, [('filename', 'armfont')]),
        gadget(FONT, 'FONT', 0, 0, 0, 0, [('filename', 'corefont')]),
    ]
    # 4.D.9: the game settings dialog: 269 by 351, `OK` (85, 311; 95 by 20), no `defaultfocus`
    L['GAMEOPTIONS'] = [
        panel('Gameoptions.GUI', 269, 351, 0, 0, crdefault='OK', escdefault='OK'),
        button('OK', 85, 311, 95, 20, 'OK', attribs=CENTRE),
    ]
    # 4.D.10: the restart dialog: 252 by 221; `CANCEL` is the Enter and Escape gadget, `Difficulty` the `defaultfocus`; `MISSIONNAME1`
    # is in the file's last position; `HEADING` is inactive
    L['RESTART'] = [
        panel('Restart.GUI', 252, 221, 0, 0, crdefault='CANCEL', escdefault='CANCEL', defaultfocus='Difficulty'),
        label('HEADING', 67, 20, 120, 20, 'Restart', active=0),
        label('Adjust', 67, 110, 120, 14, 'Adjust Difficulty'),
        button('CANCEL', 43, 178, 80, 20, 'Cancel', attribs=CENTRE),
        button('RESTART', 134, 178, 80, 20, 'Restart', attribs=CENTRE),
        stage('Difficulty', 67, 127, 'Easy|Medium|Hard', 3),
        label('MISSIONNAME', 25, 50, 200, 14, '', attribs=2),
        label('MISSIONNAME1', 25, 68, 200, 14, '', attribs=2),
    ]
    return L


def fnt(height, width=7):
    """A FNT file (4.A.5.4): line height, 3 bytes, `first` 32, the table of offsets, the glyphs (a width byte and rows)."""
    first = 32
    table = bytearray()
    data = bytearray()
    base = 4 + 2 * (256 - first)
    for c in range(first, 256):
        if c >= 127:
            table += struct.pack('<H', 0)
            continue
        table += struct.pack('<H', base + len(data))
        data += bytes([width if c != 32 else 4]) + bytes(height)
    return bytes([height, 0, 0, first]) + bytes(table) + bytes(data)


HELP_ROWS = {  # made up: the words of the help lines (the spec gives the keys `Line0` to `Line48`, `Line12` and `Line31` being `|`)
    12: '|', 31: '|',
}


def help_tdf():
    lines = []
    for k in range(49):
        v = HELP_ROWS.get(k, 'Key%d|Description of the command number %d' % (k, k))
        lines.append('\tLine%d=%s;\n' % (k, v))
    return '[Help]\n{\n' + ''.join(lines) + '}\n'


def build(ctx):
    for name, gads in layers().items():
        gui(ctx, name, gads)
    # the backing pictures (640 by 480 each, made up)
    pal = ctx.palette()
    for k, name in enumerate(('options4x', 'optinterface4x', 'optsound4x', 'optmusic4x', 'optvisual4x', 'dhelp', 'igmbrief',
                              'gamesettings', 'drestart')):
        px = bytearray(640 * 480)
        for y in range(480):
            for x in range(640):
                px[y * 640 + x] = (x // 16 + y // 16 + k) & 255
        ctx.write('bitmaps/%s.PCX' % name, pcx(640, 480, px, pal), overwrite=True)
    ctx.write('gamedata/help.tdf', help_tdf(), overwrite=True)
    # 4.A.5.4: the briefing's fonts: line heights 11, 17, 14 (4.B.6.1)
    ctx.write('fonts/smlfont.fnt', fnt(11, 5), overwrite=True)
    ctx.write('fonts/armfont.fnt', fnt(17, 8), overwrite=True)
    ctx.write('fonts/corefont.fnt', fnt(14, 7), overwrite=True)
    # a campaign with a mission and its briefing (4.B.4): the text has colour spans and more than one page
    ctx.write('camps/Test Campaign.tdf', ctx.tdf([
        ('HEADER', [('campaignside', 'ALL')]),
        ('MISSION0', [('missionname', 'First Mission'), ('missionfile', 'T01.ota')]),
    ]), overwrite=True)
    ctx.write('maps/T01.OTA', ctx.tdf([
        ('GlobalHeader', [('brief', 'T01'), ('Planet', 'Green planet'), ('minwindspeed', 0), ('maxwindspeed', 10), ('gravity', 112)]),
    ]), overwrite=True)
    # made up: numbered sentences (so that each page differs), a few colour spans (`&R`, `&G`, `&Y`), and one span that crosses a line end
    sents = []
    for n in range(1, 31):
        t = 'Sentence number %d of the briefing text goes on for a while so that it wraps. ' % n
        if n % 7 == 0:
            t = 'Sentence number %d has &Ra red span that is long enough to cross the end of a line&. ' % n
        elif n % 5 == 0:
            t = 'Sentence number %d has &Ga green word& and &Ya yellow one&. ' % n
        sents.append(t)
    text = ''.join(sents).replace('\n', '\r\n')
    ctx.write('camps/briefs/T01.TXT', text, overwrite=True)
    # 4.D.5: the music page's transport buttons are pictures of `anims/music.gaf`
    # (the frames are those of `anims/musicrt.gaf`: 30 by 15, offsets of the stored list; 4.D.5 gives `CDPREV:0 562 413` for the button at 281 262)
    for n, xo, yo in (('CDPREV', 281, 151), ('CDSTOP', 279, 150), ('CDPLAY', 279, 152), ('CDNEXT', 282, 148)):
        ctx.gaf_entry('anims/music.gaf', n, 3, sizes=[(30, 15, xo, yo)] * 3)
