"""gui_layers: the `guis/*.GUI` files of the in-game panels and dialogs (interface spec 4.3 to 4.4 and 4.8).

Every position, size, text and gadget order below is read off the first full draw of the layer in the stored display lists (the
items of a layer come in gadget index order; a button's text is the glyphs after its sprite; see GUI-NOTES.md for each layer's
frames). What the lists do not determine (a gadget kind, `attribs`, groups, key names) is chosen as the spec says and marked
`# choice`. Run `python3 -I _selfcheck_gui.py GAMEDIR` to read the files back the way the widget kit does.
"""
from _guikit import *

# the groups (`assoc`): buttons of one group are a radio group (4.3.7); every group has one purpose, no gadget is left in group 0
# (4.3.1, 4.4.3: ORDERS and BUILD are group 8, the order buttons group 1, FIREORD MOVEORD ONOFF CLOAK group 0)
G_TAB, G_ORD, G_FIRE, G_MOVEO, G_ONOFF, G_CLOAK, G_PREV, G_NEXT, G_UNIT, G_PREFS, G_LIST = 8, 1, 0, 0, 0, 0, 17, 18, 9, 10, 20

# the order buttons (4.4.3): name -> (x, y, w, h, attribs, assoc). ORDERS and BUILD are radio buttons (their status is the page's
# open flag); the order modes are toggles of one group, STOP a plain button of that group (4.4.7 releases "the group of STOP");
# the four standing/special orders are cycle buttons (frame n - 1 when grayed: ARMFIREORD:5, ARMONOFF:4 in the lists).
ORDER = {
    'ORDERS': (3, 4, 58, 18, RADIO, G_TAB), 'BUILD': (65, 4, 58, 18, RADIO, G_TAB),
    'MOVE': (5, 247, 54, 30, TOGGLE, G_ORD), 'STOP': (64, 247, 54, 30, 0, G_ORD), 'PATROL': (64, 282, 54, 30, TOGGLE, G_ORD),
    'ATTACK': (5, 317, 54, 30, TOGGLE, G_ORD), 'DEFEND': (5, 282, 54, 30, TOGGLE, G_ORD),
    'FIREORD': (6, 35, 113, 21, CYCLE, G_FIRE), 'MOVEORD': (6, 59, 113, 21, CYCLE, G_MOVEO), 'ONOFF': (6, 92, 113, 21, CYCLE, G_ONOFF),
    'CAPTURE': (64, 207, 54, 30, TOGGLE, G_ORD), 'RECLAIM': (5, 172, 54, 30, TOGGLE, G_ORD), 'REPAIR': (5, 207, 54, 30, TOGGLE, G_ORD),
    'LOAD': (64, 317, 54, 30, TOGGLE, G_ORD), 'CLOAK': (6, 116, 113, 21, CYCLE, G_CLOAK), 'BLAST': (64, 317, 54, 30, TOGGLE, G_ORD),
    'UNLOAD': (64, 172, 54, 30, TOGGLE, G_ORD),
}
# the stock quick keys (4.4.3, "The order keys"): the same on every page that holds the button
KEYS = {'ORDERS': 'o', 'BUILD': 'b', 'MOVE': 'm', 'STOP': 's', 'PATROL': 'p', 'ATTACK': 'a', 'DEFEND': 'g', 'BLAST': 'd', 'FIREORD': 'f',
        'MOVEORD': 'v', 'ONOFF': 'x', 'CAPTURE': 'c', 'RECLAIM': 'e', 'REPAIR': 'r', 'LOAD': 'l', 'CLOAK': 'k', 'UNLOAD': 'u'}
GEN_ORDER = ['ORDERS', 'BUILD', 'MOVE', 'STOP', 'PATROL', 'ATTACK', 'DEFEND', 'FIREORD', 'MOVEORD', 'ONOFF', 'CAPTURE', 'RECLAIM', 'REPAIR',
             'LOAD', 'CLOAK', 'BLAST', 'UNLOAD']          # ARMGEN.GUI, in the stored draw order (4.4.3)
PAGE_ORDER = ['ORDERS', 'BUILD', 'MOVE', 'STOP', 'PATROL', 'ATTACK', 'DEFEND', 'BLAST']   # the build pages
SLOTS = [(0, 27), (64, 27), (0, 91), (64, 91), (0, 155), (64, 155)]   # the six build slots (4.4.5)


def order_buttons(prefix, names):
    out = []
    for n in names:
        x, y, w, h, at, grp = ORDER[n]
        out.append(button(prefix + n, x, y, w, h, key=KEYS[n], attribs=at, assoc=grp))
    return out


def build_page(prefix, file, units, bg):
    """A build page: PREV, NEXT, the six slots (a unit type's name, or `igpatch` for an empty one), the order buttons.
    `units` is a list of 6 (name, w, kind) with kind 'build' (commonattribs 4), 'stock' (8) or None (empty slot)."""
    g = [panel(file, 128, 352, 0, 128, bg=bg),
         button(prefix + 'PREV', 8, 222, 45, 17, assoc=G_PREV), button(prefix + 'NEXT', 72, 222, 45, 17, assoc=G_NEXT)]
    for (x, y), (name, w, kind) in zip(SLOTS, units):
        if kind is None:   # an empty slot is the file's grayed `igpatch` button (4.4.5); the build mark lets a download entry fill it
            g.append(button('igpatch', x, y, 64, 64, attribs=BOTTOM_TEXT, assoc=G_UNIT, commonattribs=4, grayed=1))
        else:
            g.append(button(name, x, y, w, 64, attribs=BOTTOM_TEXT, assoc=G_UNIT, commonattribs=4 if kind == 'build' else 8))
    return g + order_buttons(prefix, PAGE_ORDER)


def b(name, w=64):
    return (name, w, 'build')


EMPTY = ('', 64, None)

PAGES = {
    # file: (prefix, background, slots)
    'ARMCOM1': ('ARM', 'ARMPAN', [b('ARMSOLAR'), b('ARMWIN'), b('ARMESTOR'), b('ARMMSTOR'), b('ARMMEX'), b('ARMMAKR')]),
    'ARMCOM2': ('ARM', 'ARMPAN', [b('ARMLAB'), b('ARMVP'), b('ARMAP'), b('ARMSY'), b('ARMLLT'), b('ARMRAD')]),
    'ARMCOM3': ('ARM', 'ARMPAN', [b('ARMSONAR'), b('ARMTIDE'), b('ARMUWES'), b('ARMUWMS'), b('ARMUWMEX'), b('ARMFMKR')]),
    'ARMCA1': ('ARM', 'ARMPAN', [b('ARMSOLAR'), b('ARMWIN'), b('ARMESTOR'), b('ARMMSTOR'), b('ARMMEX'), b('ARMMAKR')]),
    'ARMLAB1': ('ARM', 'ARMPAN', [b('ARMCK'), b('ARMPW'), b('ARMROCK', 65), b('ARMHAM'), b('ARMJETH'), EMPTY]),
    # choice: the spec says ARMLAB2.GUI exists (4.4.1: page count 3) and no list shows it: six empty slots
    'ARMLAB2': ('ARM', 'ARMPAN', [EMPTY] * 6),
    'CORFMD1': ('COR', 'CORPAN', [('CORMAKEANTI', 64, 'stock'), EMPTY, EMPTY, EMPTY, EMPTY, EMPTY]),
}


def gen_page(prefix, file):
    return [panel(file, 128, 352, 0, 128, bg=prefix + 'PAN')] + order_buttons(prefix, GEN_ORDER)


def dlg_button(name, x, y, w, h, text, **kw):
    """A button of a dialog: its text is centred (attribs 2) and its picture is a generic BUTTONS0 frame of the same size."""
    return button(name, x, y, w, h, text=text, attribs=CENTRE, **kw)


def stage_button(name, x, y, text, assoc, stages=2, w=120, h=20, key='', attribs=0):
    return button(name, x, y, w, h, text=text, key=key, attribs=attribs, assoc=assoc, stages=stages)


def prefs_buttons(g0=0):
    """The six buttons of PREFS.GUI (4.8.3), in the stored draw order; the radio buttons share one group."""
    return [
        button('SOUND', 13, 24, 96, 31, text='SOUND', attribs=CENTRE | RADIO, assoc=G_PREFS),
        button('SPEEDS', 13, 108, 96, 31, text='INTERFACE', attribs=CENTRE | RADIO, assoc=G_PREFS),
        button('VISUALS', 13, 150, 96, 31, text='VISUALS', attribs=CENTRE | RADIO, assoc=G_PREFS),
        button('PREV', 13, 251, 96, 31, text='OK', attribs=CENTRE, assoc=11),
        button('CANCEL', 13, 293, 96, 31, text='Cancel', attribs=CENTRE, assoc=12),
        button('MUSIC', 13, 66, 96, 31, text='MUSIC', attribs=CENTRE | RADIO, assoc=G_PREFS),
    ]


def slider_h(name, x, y, assoc, knob=10):
    """A 120 by 16 horizontal slider of the in-game pages (4.8.3): attribs 1, range 88 after the widgets' layout."""
    return slider(name, x, y, 120, 16, attribs=1, assoc=assoc, rng=88, knobsize=knob)


def speedsrt():
    # The page is merged into PREFS.GUI's PANEL (dx 128, dy 1): file = merged - (128, 1).
    return [
        panel('SPEEDSRT', 150, 352, 0, 0),
        picture('SPEEDSRT', 0, 0, 150, 352),
        slider_h('GAME', 13, 24, 31), label('GAMETEXT', 13, 8, 100, 14, 'Game'),
        slider_h('SCREEN', 13, 63, 32), label('SCRLTEXT', 12, 45, 100, 14, 'Screen Scroll'),
        slider_h('TXTSCROL', 13, 180, 33), label('TXTTEXT', 13, 164, 120, 14, 'Text Delay (secs)'),
        stage_button('LEFTCLICK', 13, 219, 'Left Click|Right Click', 34, 2),
        label('LCTEXT', 13, 202, 120, 14, 'Button Interface'),
        dlg_button('RESTORE', 13, 269, 120, 20, 'Restore Defaults', assoc=35),
        dlg_button('UNDO', 13, 304, 120, 20, 'Undo Changes', assoc=36),
        label('UCTEXT', 13, 84, 100, 14, 'Unit Chat'), label('LINESTEXT', 13, 126, 100, 14, 'Text Lines'),
        slider_h('MAXLINES', 12, 142, 37),
        # choice: the file key `o` of this stage button is why PREV's `O` is taken in the merged page (stored: `OK` with the line under the `K`)
        stage_button('UNITCHAT', 13, 101, 'Off|Medium|Full', 38, 3, key=79),
    ]


def visualrt():
    return [
        panel('VISUALRT', 150, 352, 0, 0),
        picture('VISUALSRT', 0, 0, 150, 352),
        label('SHADETEXT', 13, 47, 100, 14, 'Shading'),
        # choice: a stage button that carries the file key `c`, so that the layout of CANCEL (laid out before it) finds `C` taken
        # and takes `a`, as the stored underline does (view-shadow-again, frame 31: `Ca` with the line under the `a`)
        stage_button('SHADING', 13, 63, 'Off|On', 41, stages=0),
        label('ANTITEXT', 13, 91, 100, 14, 'Antialias'),
        stage_button('ANTI', 13, 108, 'Off|On', 42, stages=0),
        slider_h('GAMMA', 13, 24, 43), label('GAMMATEXT', 13, 8, 100, 14, 'Gamma'),
        dlg_button('RESTORE', 13, 269, 120, 20, 'Restore Defaults', assoc=35, key=99),
        dlg_button('UNDO', 13, 304, 120, 20, 'Undo Changes', assoc=36, key=99),
        label('SHADOWTEXT', 13, 135, 100, 14, 'Shadows'),
        stage_button('BSHADOWS', 13, 152, 'Off|On', 44, stages=0),
    ]


def soundsrt():
    # merged (dx 128, dy 1) positions from the spec's 4.D.5 and the stored frame (ui-options-sound-pages, 16 and 25): file = merged - (128, 1)
    return [
        panel('SOUNDSRT', 150, 352, 0, 0),
        picture('SOUNDSRT', 0, 0, 150, 352),
        slider('FXVOL', 12, 68, 122, 16, attribs=1, assoc=61, rng=88, knobsize=10),
        stage_button('SPEECH', 13, 108, 'Off|Medium|Full', 62, 3),
        label('UNITTEXT', 12, 91, 100, 14, 'Unit Sounds'),
        stage_button('MODE', 14, 24, 'Off|Mono|3D', 63, 3),
        dlg_button('RESTORE', 13, 269, 120, 20, 'Restore Defaults', assoc=35),
        dlg_button('UNDO', 13, 304, 120, 20, 'Undo Changes', assoc=36),
        label('MODETEXT', 11, 6, 100, 14, 'Sound Mode'),
        label('VOLTEXT', 12, 51, 100, 14, 'Sound Volume'),
        # choice: the file key `c` of TEST (the spec's 4.D.3: CANCEL takes `a`)
        dlg_button('TEST', 14, 152, 120, 20, 'TEST', assoc=64, key=99),
    ]


def musicrt():
    return [
        panel('MUSICRT', 150, 352, 0, 0),
        picture('MUSICRT', 0, 0, 150, 352),
        stage_button('NOTRAK', 14, 24, 'Off|On', 71, 2),
        slider('MUSICVOL', 12, 68, 121, 16, attribs=1, assoc=72, rng=88, knobsize=10),
        label('MVTEXT', 13, 50, 100, 14, 'Music Volume'),
        stage_button('TRACKTYPE', 13, 202, 'Building|Battle|Victory|Defeat|Unused', 73, 5),
        button('CDPREV', 13, 151, 30, 15, assoc=74), button('CDSTOP', 44, 151, 30, 15, assoc=75),
        button('CDPLAY', 74, 151, 30, 15, assoc=76), button('CDNEXT', 104, 151, 30, 15, assoc=77),
        stage_button('TRACKMODE', 14, 108, 'Play All|Random|Repeat|Custom', 78, 4),
        label('TRACKNUM', 14, 178, 116, 14, '#', attribs=2),
        dlg_button('RESTORE', 13, 269, 120, 20, 'Restore Defaults', assoc=35),
        # choice: a key `c` held by one of the page's buttons, as in the sound page
        dlg_button('UNDO', 13, 304, 120, 20, 'Undo Changes', assoc=36, key=99),
    ]


def share():
    return [
        panel('SHARE', 233, 396, 324, 51),
        label('TEXT', 64, 14, 110, 14, 'TRANSFER RESOURCES', attribs=16),
        dlg_button('CANCEL', 65, 348, 96, 31, 'Cancel', assoc=51),
        dlg_button('OK', 65, 312, 96, 31, 'OK', assoc=52),
        slider_h('METAL', 49, 188, 53), label('METALTEXT', 49, 173, 60, 14, 'Metal'),
        slider_h('ENERGY', 49, 222, 54), label('ENERGYTEXT', 48, 207, 60, 14, 'Energy'),
        # choice: both stage buttons read `Text|Text` with attribs 0x4000 so that stage 1 shows the same words (frame 41)
        stage_button('SHARUNIT', 53, 246, 'Chosen Units', 55, stages=1),
        label('METAL#', 174, 191, 50, 14, 'METAL#'), label('ENERGY#', 175, 223, 50, 14, 'ENERGY#'),
        gadget(LIST, 'PLYRLIST', 39, 59, 133, 96, [('itemheight', 15)], attribs=LEFT | 0x10, assoc=G_LIST),
        label('SELTEXT', -1, 40, 233, 14, 'Select Player:', attribs=CENTRE | 1),
        stage_button('MAPINFO', 53, 271, 'Map Info', 56, stages=1),
        slider('PLYRBAR', 176, 56, 16, 105, attribs=0, assoc=G_LIST, rng=0, knobsize=10),
    ]


def talk():
    return [
        panel('TALKBOX', 512, 33, 128, 447),
        picture('console', 2, 0, 508, 32),
        gadget(INPUT, 'TALK', 16, 7, 350, 19, [('maxchars', 127)], attribs=1, assoc=61, colorf=15),
        # choice: the stored frame 14 draws a stage button `Options` in the opening's full draw and in no later redraw; its name is not
        # in any list (the opener has to make it inactive: see GUI-NOTES.md)
        stage_button('SENDTO', 375, 6, 'Options', 62, stages=1),
    ]


def layers():
    L = {}
    L['ARMMAIN2'] = [panel('ARMMAIN2', 128, 352, 0, 128, bg='ARMPAN2')]
    L['CORMAIN2'] = [panel('CORMAIN2', 128, 352, 0, 128, bg='CORPAN2')]
    L['ARMGEN'] = gen_page('ARM', 'ARMGEN')
    for f, (prefix, bg, slots) in PAGES.items():
        L[f] = build_page(prefix, f, slots, bg)
    L['ARMOPT'] = [
        panel('ARMOPT', 128, 352, 0, 128, escdefault='OK', defaultfocus='OK'),   # choice: defaultfocus (4.3.3 step 6, see notes)
        picture('OPTBG', 0, 0, 128, 352),
        dlg_button('OK', 14, 291, 96, 31, 'Resume', assoc=1),
        dlg_button('SAVEGAME', 13, 64, 96, 31, 'Save Game', assoc=2),
        dlg_button('PREFS', 13, 105, 96, 31, 'Options', assoc=3),
        dlg_button('EXIT', 13, 231, 96, 31, 'Exit', assoc=4),
        dlg_button('MISSION', 13, 147, 96, 31, 'Briefing', assoc=5),
        dlg_button('LOADGAME', 13, 22, 96, 31, 'Load Game', assoc=6),
        dlg_button('HELP', 13, 189, 96, 31, 'Help', assoc=7),
    ]
    L['PREFS'] = [panel('PREFS', 128, 354, 0, 126, defaultfocus='PREV'), picture('IGOPT', 0, 2, 128, 352)] + prefs_buttons()
    L['SPEEDSRT'] = speedsrt()
    L['VISUALRT'] = visualrt()
    L['SOUNDSRT'] = soundsrt()
    L['MUSICRT'] = musicrt()
    L['EXITMENU'] = [
        panel('EXITMENU', 150, 155, 0, 0),
        dlg_button('MAINMENU', 16, 20, 120, 20, 'Exit to Menu', assoc=1),
        dlg_button('EXITGAME', 16, 50, 120, 20, 'Exit Game', assoc=2),
        dlg_button('CANCEL', 15, 123, 120, 20, 'Cancel', assoc=3),
        dlg_button('RESTART', 15, 81, 120, 20, '', assoc=4, active=0),   # made active with the text `Restart` by the opener (4.8.4)
    ]
    L['YESORNO'] = [
        panel('HEADER', 400, 100, 112, 118),
        dlg_button('CHOICE1', 80, 55, 95, 20, 'Yes', assoc=1),
        dlg_button('CHOICE2', 225, 55, 95, 20, 'No', assoc=2),
        label('TITLE', 25, 25, 350, 20, 'Title', attribs=2),
    ]
    L['TABMENU'] = [
        panel('TABMENU', 510, 33, 130, 447),
        dlg_button('OPTIONS', 8, 6, 120, 20, 'Options Menu', assoc=1),
        dlg_button('SHARE', 255, 6, 120, 20, 'Share', assoc=2),
        dlg_button('ALLIES', 132, 6, 120, 20, 'Allies', assoc=3),
        dlg_button('CONTROL', 379, 6, 120, 20, 'Control', assoc=4),
    ]
    L['SHARE'] = share()
    L['TALK'] = talk()
    return L


def fuzzed(gads, mode):
    """GUIFUZZ: variants of the made-up files in fields the stored lists do not show (a check of the module's reading, not data)."""
    out = []
    for common, own in gads:
        c = []
        name = dict(common).get('name')
        for k, v in common:
            if mode == 'assoc0' and k == 'assoc' and name not in ('PLYRLIST', 'PLYRBAR'):
                v = 0
            if mode == 'assocsame' and k == 'assoc' and name not in ('PLYRLIST', 'PLYRBAR'):
                v = 7
            if mode == 'colorcd' and k in ('colorf', 'colorb') and v == 0 and name in ('CHOICE1', 'CHOICE2'):
                v = 0xcdcd
            if mode == 'cattr' and k == 'commonattribs':
                v = 0xcdcd
            c.append((k, v))
        o = list(own)
        if mode == 'statuscd':
            o = o + [('status', 0)]
        if mode == 'noncommon':
            pass
        out.append((c, o))
    return out


def build(ctx):
    import os
    fuzz = os.environ.get('GUIFUZZ', '')
    for name, gads in layers().items():
        if fuzz and name in ('YESORNO', 'SHARE', 'VISUALRT'):
            gads = fuzzed(gads, fuzz)
        # the panel's `totalgadgets` is not used by the widgets (4.3.1) but the real files carry it
        common, own = gads[0]
        own.append(('totalgadgets', len(gads) - 1))
        ctx.write('guis/%s.GUI' % name, gui_text(ctx, gads))
