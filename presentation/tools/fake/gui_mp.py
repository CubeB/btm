"""gui_mp: made-up data of the multiplayer menus (frontend spec 4.E): the `.GUI` files `SELPROV TCP SERIAL MODEM SELGAME NEWMULTI REPORT`
(and `MSGBOX` when no other plug-in made it) and the four backing pictures `selconnect2 selectgame2x createnew scorebg`.

The files are made up: the gadget names, kinds, groups and texts are the spec's (4.E.3 to 4.E.9, "Texts and maxima"); every position and size
is a choice (the spec gives the address screens' panel, 501 by 154 at (70, 97), and `SERVICEX`, x 81, y 221, 321 by 20), and so are the pictures'
pixels.
"""
import random
from _guikit import (gadget, panel, button, label, slider, gui_text, BUTTON, LIST, INPUT, SLIDER, LABEL, CENTRE, LEFT, CHECK)
from gui_front import pcx


def gui(ctx, name, gadgets):
    ctx.write('guis/%s.GUI' % name, gui_text(ctx, gadgets), overwrite=True)


def lst(name, x, y, w, h, assoc, attribs=LEFT, help=''):
    return gadget(LIST, name, x, y, w, h, [], attribs=attribs, assoc=assoc, help=help)


def inp(name, x, y, w, h, maxchars):
    return gadget(INPUT, name, x, y, w, h, [('maxchars', maxchars), ('text', '')], attribs=0)


def bar(name, x, y, h, assoc):
    return gadget(SLIDER, name, x, y, 16, h, [('range', h - 6), ('knobpos', 0), ('knobsize', 20), ('thick', 0)], assoc=assoc)


def build(ctx):
    rnd = random.Random(11)
    # --- 4.E.3: SELPROV.GUI. No crdefault (the opener makes SELECT the Enter gadget), escdefault PREVMENU; SERVICEX is inactive.
    gui(ctx, 'SELPROV', [
        panel('SelProv.GUI', 640, 480, 0, 0, bg='NULL', escdefault='PREVMENU'),
        label('TEXT', 81, 70, 320, 14, 'Select a connection'),
        lst('DPLAY', 81, 100, 300, 112, 1),
        bar('SLIDER', 385, 98, 116, 1),
        button('SELECT', 420, 100, 96, 20, 'Select', attribs=CENTRE),
        button('PREVMENU', 420, 130, 120, 20, 'Previous Menu', attribs=CENTRE),
        button('SETTINGS', 420, 160, 96, 20, 'Options', attribs=CENTRE),
        button('SERVICEX', 81, 221, 321, 20, '', attribs=CENTRE, active=0),
    ])
    # --- 4.E.4: TCP.GUI (501 by 154 at (70, 97), no `panel` key); the Enter gadget names HOST, which the file does not have (E-Q8)
    gui(ctx, 'TCP', [
        panel('TCP.GUI', 501, 154, 70, 97, crdefault='HOST', escdefault='PREV', defaultfocus='ADDRESS'),
        label('TEXT', 20, 20, 460, 14, 'Enter TCP address (leave blank to search)'),
        inp('ADDRESS', 20, 50, 460, 20, 63),
        button('OK', 150, 100, 96, 20, 'OK', attribs=CENTRE),
        button('PREV', 260, 100, 96, 20, 'Cancel', attribs=CENTRE),
    ])
    # --- 4.E.5: SERIAL.GUI (the Enter gadget is HOST, the Escape gadget the first button that begins with PREV)
    gui(ctx, 'SERIAL', [
        panel('SERIAL.GUI', 501, 154, 70, 97, crdefault='HOST'),
        label('TEXT', 20, 12, 100, 14, 'Port'),
        label('TEXT', 160, 12, 100, 14, 'Speed'),
        lst('PORTS', 20, 30, 100, 64, 2),
        lst('SPEEDS', 160, 30, 100, 96, 3),
        button('HOST', 320, 30, 96, 20, 'Host', attribs=CENTRE),
        button('JOIN', 320, 60, 96, 20, 'Join', attribs=CENTRE),
        button('PREV', 320, 90, 96, 20, 'Cancel', attribs=CENTRE),
    ])
    # --- 4.E.6: MODEM.GUI (the file's Enter gadget is HOST, the Escape gadget PREV)
    gui(ctx, 'MODEM', [
        panel('MODEM.GUI', 501, 154, 70, 97, crdefault='HOST', escdefault='PREV'),
        label('TEXT', 10, 8, 150, 14, 'Modem'),
        label('TEXT', 170, 8, 150, 14, 'Phone Numbers'),
        label('TEXT', 340, 8, 100, 14, 'Name'),
        label('TEXT', 340, 52, 100, 14, 'Number'),
        lst('MODEMS', 10, 25, 150, 64, 4),
        lst('ACCOUNTS', 170, 25, 140, 64, 5),
        bar('ACCSLIDE', 312, 23, 68, 5),
        inp('NAME', 340, 25, 150, 20, 63),
        inp('NUMBER', 340, 69, 150, 20, 63),
        button('JOIN', 20, 110, 96, 20, 'Dial', attribs=CENTRE),
        button('HOST', 130, 110, 96, 20, 'Answer', attribs=CENTRE),
        button('PREV', 240, 110, 96, 20, 'Cancel', attribs=CENTRE),
    ])
    # --- 4.E.7: SELGAME.GUI: ten lists and a slider in group 1; no gadget JOIN and none named PASSWORDTEXT (E-Q2)
    cols = [('GAMENAME', 20, 130), ('PLAYERS', 153, 40), ('MAPNAME', 196, 110), ('STATUS', 309, 42), ('METAL', 354, 46),
            ('ENERGY', 403, 46), ('COMMANDER', 452, 36), ('LOS', 491, 30), ('PING', 524, 36), ('FULLMAP', 563, 40)]
    # the help texts of 4.E.7 ("The columns"), each by what its list shows (the file's `help` keys, which the module reads)
    helps = {'GAMENAME': 'Game Name', 'PLAYERS': 'Players in game / Max players', 'MAPNAME': 'Map game will play on',
             'STATUS': 'Tells if game is in play', 'METAL': 'Starting metal amount', 'ENERGY': 'Starting energy amount',
             'COMMANDER': 'Does dead commander end game?', 'LOS': 'Type of Line of Sight', 'PING': 'Average latency (big is bad)',
             'FULLMAP': 'Tells if you start with map'}
    g = [panel('SelGame.GUI', 640, 480, 0, 0, bg='NULL', crdefault='STARTNEW', escdefault='PREVMENU', defaultfocus='STARTNEW')]
    for n, x, w in cols:
        g.append(lst(n, x, 120, w, 208, 1, help=helps[n]))
    g += [bar('SLIDER', 606, 120, 208, 1),
          label('HELPTEXT', 20, 95, 560, 14, ''),
          button('UPDATE', 20, 350, 96, 20, 'Update', attribs=CENTRE),
          button('PREVMENU', 130, 350, 120, 20, 'Previous Menu', attribs=CENTRE),
          button('STARTNEW', 260, 350, 96, 20, 'New', attribs=CENTRE),
          button('JOINGAME', 370, 350, 96, 20, 'Join', attribs=CENTRE),
          button('WATCH', 480, 350, 96, 20, 'Watch', attribs=CENTRE),
          label('TEXT', 20, 404, 90, 14, 'Name'),
          inp('NICKNAME', 120, 400, 130, 20, 63),
          label('TEXT', 300, 404, 90, 14, 'Password'),
          inp('PASSWORD', 400, 400, 130, 20, 63)]
    gui(ctx, 'SELGAME', g)
    # --- 4.E.8: NEWMULTI.GUI (the Enter gadget OK is the file's defaultfocus and crdefault, the Escape gadget CANCEL)
    gui(ctx, 'NEWMULTI', [
        panel('NewMulti.GUI', 640, 480, 0, 0, bg='NULL', crdefault='OK', escdefault='CANCEL', defaultfocus='OK'),
        label('TEXT', 160, 150, 120, 14, 'Game Name'),
        inp('GAMENAME', 290, 146, 200, 20, 63),
        label('TEXT', 160, 190, 120, 14, 'Your Name'),
        inp('NICKNAME', 290, 186, 200, 20, 10),
        label('TEXT', 160, 230, 120, 14, 'Password'),
        inp('PASSWORD', 290, 226, 200, 20, 10),
        button('OK', 400, 300, 96, 20, 'Next', attribs=CENTRE),
        button('CANCEL', 160, 300, 96, 20, 'Previous', attribs=CENTRE),
    ])
    # --- 4.E.9: REPORT.GUI (unreachable: CHK<i> and SERVICE<i> are made active by the opener)
    r = [panel('Report.GUI', 640, 480, 0, 0, bg='NULL', crdefault='OK')]
    for i in range(16):
        r.append(button('CHK%d' % i, 120, 80 + 20 * i, 20, 16, '', attribs=CHECK, active=0))
        r.append(label('SERVICE%d' % i, 150, 82 + 20 * i, 300, 14, '', active=0))
    r.append(button('OK', 500, 400, 96, 20, 'OK', attribs=CENTRE))
    gui(ctx, 'REPORT', r)
    # --- 4.F.9: MSGBOX.GUI when no other plug-in made it (panel 372 by 272 at (116, 82), `OK` at (264, 208), 80 by 42)
    if 'guis/msgbox.gui' not in ctx.written:
        gui(ctx, 'MSGBOX', [
            panel('MsgBox.GUI', 372, 272, 116, 82),
            button('OK', 264, 208, 80, 42, 'OK', attribs=CENTRE),
        ])
    # --- the backing pictures (4.E.1): 640 by 480, 8-bit PCX
    pal = ctx.palette()
    for name in ('selconnect2', 'selectgame2x', 'createnew', 'scorebg'):
        px = bytearray(640 * 480)
        for y in range(480):
            for x in range(640):
                px[y * 640 + x] = (rnd.randrange(256) if (x * 5 + y * 11) % 7 == 0 else (x // 32 + y // 24) & 15)
        ctx.write('bitmaps/%s.PCX' % name, pcx(640, 480, px, pal), overwrite=True)
