"""_guikit: helpers shared by the gui_* plug-ins (not a plug-in itself: the name starts with `_`).

* the GUI writer: a layer is a list of gadgets, each `(common keys, own keys)`; `gui_text` writes the TDF the way the widget kit
  reads it (interface spec 4.3.1: one top-level section for each gadget, the common keys in the section's `[COMMON]`, the kind's own
  keys in the section itself; the first section is the panel);
* the glyph tables of the two GAF fonts, as the stored lists show them (see GUI-NOTES.md, "The fonts").
"""

# --- kinds (interface spec 4.3.1) ---------------------------------------------------------------------------------------
PANEL, BUTTON, LIST, INPUT, SLIDER, LABEL, HOTSPOT, FONT, SURFACE, LINE, SUBPANEL, PICTURE, PROGRESS = 0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13

# --- button attribs ---
LEFT, CENTRE, RIGHT, BOTTOM_TEXT, FLIP, RADIO, TOGGLE, CHECK, CYCLE, SKIP_KEY, STAGE1 = 1, 2, 4, 0x20, 8, 0x10, 0x40, 0x80, 0x100, 0x400, 0x4000


def gadget(kind, name, x, y, w, h, own=(), attribs=0, assoc=0, commonattribs=0, active=1, colorf=0, colorb=0, help=''):
    """One gadget: the keys of `[COMMON]` then the own keys. `active` is always written (a missing key reads 0: not drawn)."""
    common = [('id', kind), ('assoc', assoc), ('name', name), ('xpos', x), ('ypos', y), ('width', w), ('height', h),
              ('attribs', attribs), ('colorf', colorf), ('colorb', colorb), ('active', active), ('commonattribs', commonattribs)]
    if help:
        common.append(('help', help))
    return (common, list(own))


def panel(name, w, h, xpos, ypos, bg='', crdefault='', escdefault='', defaultfocus=''):
    own = [('panel', bg)] if bg else []
    for k, v in (('crdefault', crdefault), ('escdefault', escdefault), ('defaultfocus', defaultfocus)):
        if v:
            own.append((k, v))
    return gadget(PANEL, name, xpos, ypos, w, h, own)


def button(name, x, y, w, h, text='', key='', attribs=0, assoc=0, commonattribs=0, active=1, grayed=0, stages=0):
    own = []
    if text:
        own.append(('text', text))
    if key:
        own.append(('quickkey', key))
    if grayed:
        own.append(('grayedout', 1))
    if stages:
        own.append(('stages', stages))
    return gadget(BUTTON, name, x, y, w, h, own, attribs, assoc, commonattribs, active)


def label(name, x, y, w, h, text, attribs=0, colorf=0, colorb=0, link='', active=1):
    own = [('text', text)]
    if link:
        own.append(('link', link))
    return gadget(LABEL, name, x, y, w, h, own, attribs, 0, 0, active, colorf, colorb)


def slider(name, x, y, w, h, attribs=0, assoc=0, rng=0, knobsize=0, active=1):
    own = [('range', rng), ('knobpos', 0), ('knobsize', knobsize), ('thick', 0)]
    return gadget(SLIDER, name, x, y, w, h, own, attribs, assoc, 0, active)


def picture(name, x, y, w, h):
    return gadget(PICTURE, name, x, y, w, h)


def gui_text(ctx, gadgets):
    """The TDF text of a layer: gadget 0 (the panel) first."""
    items = []
    for i, (common, own) in enumerate(gadgets):
        items.append(('GADGET%d' % i, [('COMMON', common)] + own))
    return ctx.tdf(items)


# --- fonts ----------------------------------------------------------------------------------------------------------------
# code:width,height,xoffset,yoffset as the display list names them (the y offset already lowered by the height of frame 73).
# From every unclipped glyph sprite of the stored lists, on the layers' targets and on `screen` (the score panel's digits).
GLYPH11 = ('35:11,10,0,-1;39:4,5,0,-1;44:4,5,0,-6;46:3,3,-1,-8;88:6,10,0,-1;40:5,10,0,-1;41:5,10,0,-1;43:5,5,0,-3;48:6,10,0,-1;49:5,10,0,-1;50:6,10,0,-1;51:6,10,0,-1;52:7,10,0,-1;'
           '53:6,10,0,-1;54:6,10,0,-1;55:6,10,0,-1;56:5,10,0,-1;57:5,10,0,-1;58:3,6,0,-4;63:6,10,0,-1;65:7,10,0,-1;66:6,10,0,-1;'
           '67:6,10,0,-1;68:6,10,0,-1;69:5,10,0,-1;70:5,10,0,-1;71:6,10,0,-1;73:3,10,0,-1;76:5,10,0,-1;77:7,10,0,-1;78:7,10,0,-1;'
           '79:6,10,0,-1;80:6,10,0,-1;82:6,10,0,-1;83:6,10,0,-1;84:6,10,0,-1;85:6,10,0,-1;87:8,10,0,-1;89:6,10,0,-1;97:6,8,0,-3;'
           '98:6,10,-1,-1;99:6,8,0,-3;100:6,10,0,-1;101:6,8,0,-3;102:5,10,0,-1;103:6,10,0,-3;104:6,10,0,-1;105:4,10,0,-1;108:3,10,0,-1;'
           '109:8,8,0,-3;110:6,8,0,-3;111:6,8,0,-3;112:6,9,0,-3;114:6,8,0,-3;115:6,8,0,-3;116:5,10,0,-1;117:6,8,0,-3;119:9,8,0,-3;'
           '120:5,8,0,-3;121:6,9,0,-3')
GLYPH12 = ('43:7,7,0,-5;46:5,4,0,-9;48:8,12,0,-1;49:6,12,0,-1;50:8,12,0,-1;51:7,12,0,-1;52:9,12,0,-1;53:8,12,0,-1;54:7,12,0,-1;'
           '55:7,12,0,-1;56:7,12,0,-1;57:8,12,0,-1;58:5,9,0,-4;60:8,7,0,-6;62:8,7,0,-6;65:8,12,0,-1;66:7,12,0,-1;67:8,12,0,-1;'
           '68:8,12,0,-1;69:7,12,0,-1;70:7,12,0,-1;71:8,12,0,-1;72:7,12,0,-1;73:5,12,0,-1;75:8,12,0,-1;76:6,12,0,-1;77:11,12,0,-1;'
           '78:8,12,0,-1;79:8,12,0,-1;80:7,12,0,-1;82:7,12,0,-1;83:8,12,0,-1;84:8,12,0,-1;85:8,12,0,-1;86:8,12,0,-1;87:11,12,0,-1;'
           '88:9,12,0,-1;89:9,12,0,-1;97:7,10,0,-3;98:7,12,-1,-1;99:7,10,0,-3;100:7,12,0,-1;101:7,10,0,-3;102:7,12,0,-1;103:7,12,0,-3;104:7,12,0,-1;'
           '105:5,12,0,-1;107:8,12,0,-1;108:5,12,0,-1;109:10,10,0,-3;110:8,10,0,-3;111:7,10,0,-3;112:7,12,0,-3;114:8,10,0,-3;'
           '115:7,10,0,-3;116:7,12,0,-1;117:7,10,0,-3;118:8,10,0,-3;119:11,10,0,-3;120:8,10,0,-3;121:8,12,0,-3;122:7,10,0,-3')
HI = {11: 10, 12: 12}   # the height of frame 73 (`I`) of each font: LH = HI + 2 (12 and 14)
SPACE = 7               # the advance of a space in both fonts (the gaps between words of the stored strings)


def glyph_table(font):
    """code -> (w, h, xo, yo) as the display list names the glyph, for the codes the stored lists show."""
    out = {}
    for part in (GLYPH11 if font == 11 else GLYPH12).split(';'):
        c, rest = part.split(':')
        out[int(c)] = tuple(int(v) for v in rest.split(','))
    return out


def glyph_default(font, code):
    """A glyph no stored list shows: capitals, digits and ascenders `HI` high, the rest lower; widths by class (made up)."""
    hi = HI[font]
    ch = chr(code)
    if code == 32:
        return (SPACE, 1, 0, 0)
    upper = ch.isupper() or ch.isdigit() or ch in '!"#$%&\'()*/<>?@[\\]^_`{|}~bdfhklt'
    w = (6 if font == 11 else 8) if (ch.isupper() or ch.isdigit()) else (6 if font == 11 else 7)
    if ch in "!'.,:;|il":
        w = 3 if font == 11 else 5
    if upper:
        return (w, hi, 0, -1)
    return (w, hi - 2, 0, -3)


def glyph_frames(font, extra=None):
    """The 256 frames (w, h, xo, yo) of a font as the file holds them: the y offset is the displayed one plus HI."""
    t = dict(extra or {})
    t.update(glyph_table(font))
    hi = HI[font]
    out = []
    for c in range(256):
        w, h, xo, yo = t.get(c) or glyph_default(font, c)
        out.append((w, h, xo, yo + hi))
    return out


def text_width(font, s):
    """The width of a string in a GAF font (sum of the advances, every byte counted)."""
    t = glyph_table(font)
    return sum((t.get(ord(c)) or glyph_default(font, ord(c)))[0] for c in s)
