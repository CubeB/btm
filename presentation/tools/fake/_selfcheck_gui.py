"""_selfcheck_gui.py GAMEDIR [CASE ...] -- reads the GUI files, GAF files, FBI files and palettes of the fake game directory back the way the
interface spec says the widget kit does, draws the layers' first full draw (and a few second passes) as display items, and compares them
with the items of the stored display lists (/data/reference/displaylists). Run with python3 -I. Exit status 1 when anything differs.

It is a small model of the kit of interface spec 4.3 (layout 4.3.3, background 4.3.6, buttons 4.3.7, sliders 4.3.8, lists, labels, text
inputs 4.3.9, quick keys 4.3.11) written for these files: the pieces the lists never exercise (wrapped labels, hot keys, key navigation of
more than the first step) are not modelled. The cases are the layers' stored full draws; see GUI-NOTES.md.
"""
import sys, os, re, struct, lzma, json
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from common import esc  # noqa: E402

ROOT = Path(sys.argv[1]) if len(sys.argv) > 1 else None


def find(path):
    p = ROOT
    for part in path.replace('\\', '/').split('/'):
        hit = [e for e in os.listdir(p) if e.lower() == part.lower()]
        if not hit:
            return None
        p = p / hit[0]
    return p


# --- TDF (nested sections, comments are not used by the fake files) ----------------------------------------------------------
def parse_tdf(text):
    pos = 0
    out = []

    def block():
        nonlocal pos
        items = []
        while True:
            m = re.compile(r'\s*(?:\[([^\]]*)\]\s*\{|([^=;\[\]{}\s][^=;{}]*)=([^;]*);|\})').match(text, pos)
            if not m:
                return items
            pos = m.end()
            if m.group(0).strip() == '}':
                return items
            if m.group(1) is not None:
                items.append((m.group(1), block()))
            else:
                items.append((m.group(2).strip().lower(), m.group(3)))

    m = re.compile(r'\s*\[([^\]]*)\]\s*\{')
    secs = []
    while True:
        mm = m.match(text, pos)
        if not mm:
            break
        pos = mm.end()
        secs.append((mm.group(1), block()))
    return secs


def read_gui(name):
    p = find('guis/%s.GUI' % name)
    secs = parse_tdf(p.read_text('latin-1'))
    gads = []
    for sname, items in secs:
        g = {}
        for k, v in items:
            if isinstance(v, list):
                if k.upper() == 'COMMON':
                    for k2, v2 in v:
                        g[k2] = v2
            else:
                g[k] = v
        gads.append(g)
    return gads


def ival(g, k, d=0):
    try:
        return int(g.get(k, d))
    except ValueError:
        return d


# --- GAF -----------------------------------------------------------------------------------------------------------------------
GAFS = {}


def read_gaf(path):
    key = path.lower()
    if key in GAFS:
        return GAFS[key]
    p = find(path)
    if p is None:
        GAFS[key] = None
        return None
    b = p.read_bytes()
    n = struct.unpack_from('<I', b, 4)[0] & 0xffff
    ents = {}
    for i in range(n):
        at = struct.unpack_from('<I', b, 12 + 4 * i)[0]
        cnt = struct.unpack_from('<H', b, at)[0]
        name = b[at + 8:b.index(b'\0', at + 8)].decode('latin-1')
        frames = []
        for j in range(cnt):
            fo = struct.unpack_from('<I', b, at + 40 + 8 * j)[0]
            w, h, x, y = struct.unpack_from('<HHhh', b, fo)
            frames.append((w, h, x, y))
        ents.setdefault(name.lower(), (name, frames))
    GAFS[key] = ents
    return ents


class Pic:
    """A frame: file (as the lists spell it), entry (as the file spells it), index, size and offsets (0 when zeroed)."""

    def __init__(self, file, entry, frames, zero):
        self.file, self.entry, self.frames, self.zero = file, entry, frames, zero

    def n(self):
        return len(self.frames)

    def size(self, i):
        f = self.frames[min(i, len(self.frames) - 1)]
        return f[0], f[1]

    def off(self, i):
        f = self.frames[min(i, len(self.frames) - 1)]
        return (0, 0) if self.zero else (f[2], f[3])

    def name(self, i):
        o = self.off(i)
        return '%s:%s:%d%s' % (self.file, esc(self.entry), i, ':%d,%d' % o if self.zero else '')


def lookup(layer, name, zero=False):
    """4.3.2: the panel archive (anims/<layer>.gaf), then the common archive."""
    for file in ('anims/%s.gaf' % layer.lower(), 'anims/commongui.gaf'):
        g = read_gaf(file)
        if g and name.lower() in g:
            e, frames = g[name.lower()]
            return Pic(file, e, frames, zero)
    return None


# --- fonts -------------------------------------------------------------------------------------------------------------------
class Font:
    def __init__(self, n):
        self.file = 'anims/hattfont%d.gaf' % n
        g = read_gaf(self.file)
        self.entry, self.frames = next(iter(g.values()))
        self.hi = self.frames[73][1]
        self.lh = self.hi + 2

    def adv(self, c):
        return self.frames[c][0] if c < len(self.frames) else 0

    def width(self, s):
        return sum(self.adv(ord(c)) for c in s)

    def glyph(self, target, tw, th, c, x, y):
        w, h, xo, yo = self.frames[c]
        yo_item = yo - self.hi
        pic = '%s:%s:%d:%d,%d' % (self.file, esc(self.entry), c, xo, yo_item)
        x0, y0 = x - xo, y - yo_item
        return cut('sprite', target, tw, th, x0, y0, x0 + w, y0 + h, '%s %d %d' % (pic, x, y))


def cut(kind, target, tw, th, x0, y0, x1, y1, rest):
    x0, y0, x1, y1 = max(x0, 0), max(y0, 0), min(x1, tw), min(y1, th)
    if x0 >= x1 or y0 >= y1:
        return None
    return ('%s %s %d %d %d %d %s' % (kind, target, x0, y0, x1, y1, rest)).rstrip()


# --- the layer ---------------------------------------------------------------------------------------------------------------
class Gad:
    pass


class Layer:
    def __init__(self, file, gads, target=None, pan_archive=None):
        self.file = file
        self.target = target or (file + '.GUI')
        self.pan_archive = pan_archive or file
        self.fonts = {12: Font(12), 11: Font(11)}
        self.g = []
        for i, d in enumerate(gads):
            a = Gad()
            a.d = d
            a.i = i
            a.kind = ival(d, 'id')
            a.name = d.get('name', '')[:16]
            a.x, a.y, a.w, a.h = ival(d, 'xpos'), ival(d, 'ypos'), ival(d, 'width'), ival(d, 'height')
            a.attribs = ival(d, 'attribs')
            a.active = ival(d, 'active')
            a.assoc = ival(d, 'assoc')
            a.colorf, a.colorb = ival(d, 'colorf'), ival(d, 'colorb')
            a.text = d.get('text', '')
            a.key = d.get('quickkey', '')
            a.stages = ival(d, 'stages')
            a.grayed = ival(d, 'grayedout') & 1
            a.status = 0
            a.stage = 0
            a.pic = None
            a.base = 0
            a.knob = 0
            a.ks = ival(d, 'knobsize')
            a.rng = ival(d, 'range')
            a.end = None
            self.g.append(a)
        self.panel = self.g[0]

    def set_pos(self, screen=(640, 480), mode=None):
        p = self.panel
        w, h = p.w, p.h
        x, y = p.x, p.y
        sw, sh = screen
        if mode == 'centred' or x == -1:
            x, y = int((sw - w) / 2), int((sh - h) / 2)
        elif mode == 'view' or x == -2:
            x, y = int((sw - 128 - w) / 2) + 128, int((sh - h) / 2)
        if x + w > sw:
            x = int((sw - w) / 2)
        if y + h > sh:
            y = int((sh - h) / 2)
        if y < 0:
            y += sh
        self.x, self.y = x, y
        self.w, self.h = w, h

    def entry(self, name, zero=False):
        for file in ('anims/%s.gaf' % self.pan_archive.lower(), 'anims/commongui.gaf'):
            g = read_gaf(file)
            if g and name.lower() in g:
                e, frames = g[name.lower()]
                return Pic(file, e, frames, zero)
        return None

    # 4.3.3 layout, in index order
    def layout(self):
        taken = []
        ends = []
        for a in self.g[1:]:
            if a.kind == 1:
                self.layout_button(a)
            elif a.kind == 4:
                self.layout_slider(a, ends)
            elif a.kind == 12:
                a.pic = self.entry(a.name)
            elif a.kind == 2:
                a.rows = []
        self.g += ends
        # quick keys (4.3.11): every gadget counts, keys of the gadgets not yet laid out included
        for a in self.g[1:]:
            if a.kind != 1 or a.end:
                continue
            if ival(a.d, 'attribs') & 0x10000:
                continue
            if a.stages or (a.attribs & 0x4000):
                a.key = ''
                continue
            if not a.text:
                continue
            a.key = ''
            held = {x.key.lower() for x in self.g if x.kind == 1 and x.key}
            for c in a.text.split('|')[0]:
                if c != ' ' and c.lower() not in held:
                    a.key = c
                    break

    def layout_button(self, a):
        if a.d.get('gaffile'):
            pass
        pic = self.entry(a.name)
        txt = a.text
        if pic is None:
            zero = True
            if a.attribs & 0x80:
                nm = 'CHECKBOX'
            elif a.stages:
                if txt == 'Off|On' or a.stages == 1 or a.attribs & 0x4000:
                    nm = 'stagebuttn1'
                    a.stages = 2
                    a.attribs = 0x4000
                else:
                    nm = 'stagebuttn%d' % min(a.stages, 4)
            else:
                nm = 'BUTTONS0'
            pic = lookup(self.pan_archive, nm, True)
            best = None
            for b in range(0, pic.n(), 4):
                w, h = pic.size(b)
                d = abs(a.h - h) + abs(a.w - w)
                if best is None or d < best[0]:
                    best = (d, b)
            a.base = best[1]
            a.w, a.h = pic.size(a.base)
        a.pic = pic
        if a.stages:
            a.strs = a.text.split('|')
            a.attribs = 1 | (a.attribs & 0x4000)
            if not a.strs:
                a.strs = ['']

    def layout_slider(self, a, ends):
        pic = lookup(self.pan_archive, 'SLIDERS', True)
        a.pic = pic
        horizontal = a.w > a.h
        s = 10 if horizontal else 0
        a.style = s
        a.w = pic.size(s)[0] if a.w < a.h else a.w
        if a.w >= a.h:
            a.h = pic.size(s)[1]
        w6, h6 = pic.size(s + 6)
        less = Gad()
        more = Gad()
        for e, fr in ((less, s + 6), (more, s + 8)):
            e.kind, e.end, e.x, e.y, e.i = 1, fr, a.x, a.y, 0
            e.w, e.h = pic.size(fr)
            e.name, e.text, e.key, e.stages, e.grayed, e.status, e.stage = '', '', '', 0, 0, 0, 0
            e.attribs, e.active, e.pic, e.base, e.assoc, e.d = 0x2800, a.active, pic, fr, a.assoc, {}
            e.colorf = e.colorb = 0
        if a.w > a.h:
            more.x = a.x - (w6 - a.w)
            a.x += w6
            a.w -= 2 * w6
            a.ks = pic.size(s + 5)[0]
            a.rng = a.w - a.ks - 4
        else:
            more.y = a.y - (h6 - a.h)
            a.y += h6
            a.h -= 2 * h6
        ends += [less, more]

    # --- drawing
    def items(self, bg=True, state=None):
        out = []
        t = self.target
        if bg:
            out += self.background(0, 0, self.w, self.h, self.panel)
        for a in self.g[1:]:
            if not a.active:
                continue
            out += self.draw(a)
        return [o for o in out if o]

    def background(self, x, y, w, h, a):
        t = self.target
        e = self.entry(a.d.get('panel', '')) if a.d.get('panel') else None
        zero = False
        if e is None:
            e = lookup(self.pan_archive, 'BackTile', True)
        out = []
        if e.n() == 1:
            ox, oy = e.off(0)
            fw, fh = e.size(0)
            out.append(cut('sprite', t, self.w, self.h, x - ox + ox, y - oy + oy, x - ox + ox + fw, y - oy + oy + fh, '%s %d %d' % (e.name(0), x, y)))
            return out
        tw, th = e.size(0)
        yoff = 0
        while yoff < h:
            base = 0 if yoff == 0 else (3 if yoff <= h - th else 6)
            ry = yoff
            if yoff + th > h:
                ry = h - th
            xx = 0
            while xx < w:
                if xx == 0:
                    off = 0
                    cx = 0
                elif xx + tw >= w:
                    off, cx = 2, w - tw
                else:
                    off, cx = 1, xx
                out.append(cut('sprite', t, self.w, self.h, x + cx, y + ry, x + cx + tw, y + ry + th, '%s %d %d' % (e.name(base + off), x + cx, y + ry)))
                xx += tw
            yoff += th
        return out

    def frame_for(self, a):
        pic = a.pic
        n = pic.n()
        N = a.stages
        S = a.status
        K = a.stage
        B = a.base
        gray = a.grayed
        if gray and a.attribs & 0x100:
            return n - 1, False
        if gray and N > 0:
            return K, True
        if gray and a.end:
            return B, True
        if gray:
            return B + min(n - 1, S + 2), not (a.attribs & 0x80)
        if S and n > N:
            return (n - 2 if N > 0 else B + S), False
        return (K if N > 0 else B), False

    def draw(self, a):
        k = a.kind
        t, tw, th = self.target, self.w, self.h
        if k == 12:
            p = a.pic
            if p is None:
                return []
            w, h = p.size(0)
            ox, oy = p.off(0)
            return [cut('sprite', t, tw, th, a.x, a.y, a.x + w, a.y + h, '%s %d %d' % (p.name(0), a.x + ox, a.y + oy))]
        if k == 1:
            return self.draw_button(a)
        if k == 5:
            return self.draw_label(a)
        if k == 4:
            return self.draw_slider(a)
        if k == 3:
            out = []
            if a.attribs & 1:
                out.append(cut('fill', t, tw, th, a.x, a.y, a.x + a.w, a.y + a.h, '%d' % self.C0))
            return out
        if k == 2:
            return self.draw_list(a)
        return []

    C0 = 0

    def draw_button(self, a):
        t, tw, th = self.target, self.w, self.h
        out = []
        fr, border = self.frame_for(a)
        p = a.pic
        w, h = p.size(fr)
        ox, oy = p.off(fr)
        out.append(cut('sprite', t, tw, th, a.x, a.y, a.x + w, a.y + h, '%s %d %d' % (p.name(fr), a.x + ox, a.y + oy)))
        txt = a.text
        if a.stages:
            txt = a.strs[a.stage] if a.stage < len(a.strs) else ''
        if txt and a.attribs & 0x27:
            f = self.fonts[11 if a.attribs & 0x8000 else 12]
            s = a.text.split('|')[0] if a.stages else txt
            W = f.width(s)
            cut_txt = txt
            while f.width(cut_txt) > 0 and f.width(a.text.split('|')[0] if a.stages else cut_txt) > a.w - 6 and False:
                cut_txt = cut_txt[:-1]
            pressed = a.status != 0
            tt = 1 if pressed else 0
            ff = tt
            left, top, right, bottom = a.x, a.y, a.x + a.w - 1, a.y + a.h - 1
            y = (bottom - f.lh - top) // 2 + ff + top
            if a.attribs & 1:
                x = left + 3 + tt
            elif a.attribs & 4:
                x = max(left, right - W - 3)
            else:
                x = (right - W - left) // 2 + tt + left + 1
            if a.attribs & 0x20:
                y = bottom - 4 - f.lh + ff
            wtxt = txt
            key = a.key
            idx = wtxt.find(key) if key else -1
            if a.attribs & 2 and key and not a.grayed and idx >= 0 and not a.attribs & 0x20:
                out += self.string(f, x, y, wtxt[:idx])
                xk = x + f.width(wtxt[:idx])
                xk2 = xk + f.adv(ord(wtxt[idx]))
                out += self.string(f, xk, y, wtxt[idx])
                out.append(cut('line', t, tw, th, xk, y + f.lh - 1, xk2, y + f.lh, '%d %d %d %d %d' % (xk, y + f.lh - 1, xk2 - 1, y + f.lh - 1, 0 if pressed else 2)))
                out += self.string(f, xk2, y, wtxt[idx + 1:])
            else:
                out += self.string(f, x, y, wtxt, limit=a.w)
        if border:
            out.append(cut('gray', t, tw, th, a.x, a.y, a.x + a.w, a.y + a.h, ''))
            out.append(cut('fade', t, tw, th, a.x, a.y, a.x + a.w, a.y + a.h, '-20'))
        return out

    def string(self, f, x, y, s, limit=None, row=0):
        out = []
        M = limit
        for ch in s:
            c = ord(ch)
            if c < 32:
                continue
            if c >= len(f.frames):
                continue
            w = f.adv(c)
            if M is not None and w > M:
                break
            if ch != ' ':
                out.append(f.glyph(self.target, self.w, self.h, c, x, y))
            if M is not None:
                M -= w
                if M < 0:
                    break
            x += w
        return out

    def draw_label(self, a):
        f = self.fonts[11]
        W = f.width(a.text)
        x = a.x
        if a.attribs & 4:
            x = a.x + a.w - W
        elif a.attribs & 2:
            x = a.x + a.w // 2 - W // 2
        out = []
        if a.colorb:
            out.append(cut('fill', self.target, self.w, self.h, a.x, a.y, a.x + a.w, a.y + a.h, '%d' % a.colorb))
        return out + self.string(f, x, a.y, a.text, limit=a.w)

    def draw_slider(self, a):
        t, tw, th = self.target, self.w, self.h
        p = a.pic
        s = a.style
        out = []

        def spr(fr, x, y):
            w, h = p.size(fr)
            out.append(cut('sprite', t, tw, th, x, y, x + w, y + h, '%s %d %d' % (p.name(fr), x, y)))

        if a.w >= a.h:
            limit = a.x + a.w - 1
            spr(s, a.x, a.y)
            x = a.x + p.size(s)[0]
            while x + p.size(s + 1)[0] - 1 <= limit:
                spr(s + 1, x, a.y)
                x += p.size(s + 1)[0]
            spr(s + 2, limit - p.size(s + 2)[0] + 1, a.y)
            kx = min(a.knob + a.x + 3, limit - p.size(s + 3)[0] - 2)
            spr(s + 3, kx, a.y + p.size(s + 2)[1] // 2 - p.size(s + 3)[1] // 2)
        else:
            limit = a.y + a.h - 1
            spr(s, a.x, a.y)
            y = a.y + p.size(s)[1]
            while y + p.size(s + 1)[1] - 1 <= limit:
                spr(s + 1, a.x, y)
                y += p.size(s + 1)[1]
            spr(s + 2, a.x, limit - p.size(s + 2)[1] + 1)
            N = min(a.h - 6, a.ks)
            y0 = min(a.knob + a.y + 3, limit - N - 2)
            kx = a.x + 3
            spr(s + 3, kx, y0)
            y = y0 + 1
            while y + 3 <= y0 + N - 1:
                spr(s + 4, kx, y)
                y += 3
            spr(s + 4, kx, y0 + N - 4)
            spr(s + 5, kx, y0 + N - 1)
        return out

    def draw_list(self, a):
        # the LISTBOX nine-part tiling over G grown by 3 (4.3.9)
        e = lookup(self.pan_archive, 'LISTBOX', True)
        x, y, w, h = a.x - 3, a.y - 3, a.w + 6, a.h + 6
        out = []
        tw_, th_ = e.size(0)
        yoff = 0
        while yoff < h:
            base = 0 if yoff == 0 else (3 if yoff <= h - th_ else 6)
            ry = h - th_ if yoff + th_ > h else yoff
            xx = 0
            while xx < w:
                if xx == 0:
                    off, cx = 0, 0
                elif xx + tw_ >= w:
                    off, cx = 2, w - tw_
                else:
                    off, cx = 1, xx
                out.append(cut('sprite', self.target, self.w, self.h, x + cx, y + ry, x + cx + tw_, y + ry + th_, '%s %d %d' % (e.name(base + off), x + cx, y + ry)))
                xx += tw_
            yoff += th_
        return out


# --- the stored lists ------------------------------------------------------------------------------------------------------
LISTS = {}


def stored(scenario, frame, target):
    """The items of `frame` whose target is `target` (picture lines left out), in order."""
    key = scenario
    if key not in LISTS:
        LISTS[key] = None
    p = '/data/reference/displaylists/%s.txt.xz' % scenario
    out = []
    on = False
    for l in lzma.open(p, 'rt', encoding='latin-1'):
        if l.startswith('frame '):
            on = int(l.split()[1]) == frame
            if int(l.split()[1]) > frame:
                break
            continue
        if on and not l.startswith('picture') and not l.startswith('cursor'):
            q = l.rstrip('\n').split(' ')
            if q[1] == target and q[0] not in ('blit', 'outline_lit', 'pixels'):
                out.append(l.rstrip('\n'))
    return out


def first_pass(items):
    """The items up to the second occurrence of the first one (a full draw is drawn twice in one frame)."""
    for i in range(1, len(items)):
        if items[i] == items[0]:
            return items[:i]
    return items


def compare(case, got, want):
    got = [g for g in got if g]
    if got == want:
        print('ok   %-34s %d items' % (case, len(got)))
        return 0
    n = 0
    for i, (g, w) in enumerate(zip(got, want)):
        if g != w:
            print('FAIL %-34s item %d\n       got  %s\n       want %s' % (case, i, g, w))
            n = 1
            break
    if not n:
        print('FAIL %-34s length %d, stored %d (next %s)' % (case, len(got), len(want), (want[len(got)] if len(want) > len(got) else got[len(want)])))
    return 1


def layer_of(file, **kw):
    gads = read_gui(file)
    L = Layer(file, gads, **kw)
    L.set_pos(mode=kw.get('mode')) if False else L.set_pos()
    L.layout()
    return L


CASES = []


def case(name):
    def deco(f):
        CASES.append((name, f))
        return f
    return deco


def simple(file, scenario, frame, nbg=False, target=None):
    L = layer_of(file, target=target) if target else layer_of(file)
    got = L.items(bg=not nbg)
    want = first_pass(stored(scenario, frame, L.target))
    return got, want


for f_, sc, fr, nbg in [('ARMCOM1', 'ui-click-select', 16, False), ('ARMGEN', 'ui-click-select', 26, False), ('ARMLAB1', 'ui-build-menu', 16, False),
                        ('ARMCOM2', 'ui-score-panel', 204, False), ('ARMCOM3', 'ui-score-panel', 214, False), ('ARMCA1', 'view-bars-builds', 22, False),
                        ('CORFMD1', 'ui-antinuke-range', 3612, False), ('ARMOPT', 'ui-dialogs', 29, False), ('PREFS', 'ui-dialogs', 33, True),
                        ('EXITMENU', 'ui-dialogs', 96, False), ('YESORNO', 'ui-dialogs', 108, False), ('TABMENU', 'display-tab-menu', 14, False),
                        ('TALK', 'ui-share-chat', 54, True)]:
    CASES.append(('%s %s:%d' % (f_, sc, fr), (lambda f_=f_, sc=sc, fr=fr, nbg=nbg: simple(f_, sc, fr, nbg))))


def share_case():
    L = layer_of('SHARE')
    for a in L.g:
        if a.name == 'PLYRBAR':
            a.ks = 10   # the full draw is made before the list has a row: knob size 10 (4.3.8)
    got = L.items()
    return got, first_pass(stored('ui-share-chat', 19, L.target))


CASES.append(('SHARE ui-share-chat:19', share_case))


def merged(page, scenario, frame, target, knobs):
    """PREFS.GUI with the page merged into a PANEL 150 by the panel's height at (128, 0) (4.8.3, 7.15): the page's gadgets move by
    dx = (150 - page w) / 2 + 128, dy = (354 - page h) / 2."""
    pre = Layer('PREFS', read_gui('PREFS'))
    pg = Layer(page, read_gui(page))
    dx = (150 - pg.panel.w) // 2 + 128
    dy = (pre.panel.h - pg.panel.h) // 2
    gads = [pre.panel] + pre.g[1:] + pg.g[1:]
    # rebuild as one layer: PREFS gadgets (kept), then the page's, moved
    L = Layer(page, read_gui(page), target=target, pan_archive=page)
    L.g = []
    for a in pre.g:
        L.g.append(a)
    for a in pg.g[1:]:
        a.x += dx
        a.y += dy
        L.g.append(a)
    L.panel = pre.g[0]
    L.panel.w += 150
    L.panel.x, L.panel.y = 0, -354
    L.panel.d = dict(L.panel.d)
    L.panel.d.pop('panel', None)
    L.set_pos()
    L.pan_archive = 'prefs'
    # layout in index order (PREFS gadgets first)
    L.layout()
    for a in L.g:
        if a.kind == 4 and a.name in knobs:
            a.knob = knobs[a.name]
    got = L.items()
    return got, first_pass(stored(scenario, frame, target))


CASES.append(('SPEEDSRT ui-dialogs:36', lambda: merged('SPEEDSRT', 'ui-dialogs', 36, 'SPEEDSRT.GUI', {})))
CASES.append(('VISUALRT view-shadow-again:31', lambda: merged('VISUALRT', 'view-shadow-again', 31, 'VISUALRT.GUI', {})))


# --- second passes: the order bits of 4.4.3 applied to a page, from the FBI files -----------------------------------------------
def fbi(name):
    p = find('units/%s.fbi' % name)
    return {m[1].lower(): m[2] for m in re.finditer(r'(\w+)\s*=\s*([^;]*);', p.read_text('latin-1'))}


def num(d, k):
    try:
        return int(d.get(k, 0))
    except ValueError:
        return 0


def has_pages(name):
    return find('guis/%s1.GUI' % name) is not None


def found(L, text):
    for a in L.g[1:]:
        if text in a.name:
            return a
    return None


def apply_bits(L, units, only_unit=None, open_=0):
    """4.4.3: `units` is a list of (type, fireOrder, moveOrder, activate bit 0, cloakOrder); `only_unit` the one unit given to the apply."""
    fire, move, onoff, cloak = 4, 4, 3, 3
    can = dict(move=0, stop=0, attack=0, guard=0, patrol=0, load=0, repair=0, reclaim=0, capture=0, dgun=0)
    for t, fo, mo, act, co in units:
        d = fbi(t)
        if num(d, 'firestandorders'):
            fire = fo if fire == 4 else (fire if fire == fo else 3)
        if num(d, 'mobilestandorders'):
            move = mo if move == 4 else (move if move == mo else 3)
        if num(d, 'onoffable'):
            onoff = act if onoff == 3 else (onoff if onoff == act else 2)
        if num(d, 'cloakcost') > 0:
            cloak = co if cloak == 3 else 2
        for k, key in (('move', 'canmove'), ('stop', 'canstop'), ('attack', 'canattack'), ('guard', 'canguard'), ('patrol', 'canpatrol'),
                       ('load', 'canload'), ('repair', 'canreclamate'), ('reclaim', 'canreclamate'), ('capture', 'cancapture'), ('dgun', 'candgun')):
            if num(d, key):
                can[k] = 1
    gray = lambda a: a and setattr(a, 'grayed', 1)
    status = lambda a, v: a and setattr(a, 'status', v)
    pages = only_unit is not None and has_pages(only_unit)
    a = found(L, 'BUILD')
    status(a, open_) if pages else gray(a)
    a = found(L, 'ORDERS')
    status(a, 1 - open_) if pages else gray(a)
    a = found(L, 'CLOAK')
    gray(a) if cloak == 3 else status(a, cloak)
    a = found(L, 'ONOFF')
    gray(a) if onoff == 3 else status(a, onoff)
    a = found(L, 'MOVEORD')
    gray(a) if move == 4 else status(a, move)
    a = found(L, 'FIREORD')
    gray(a) if fire == 4 else status(a, fire)
    for nm, k in (('MOVE', 'move'), ('STOP', 'stop'), ('ATTACK', 'attack'), ('DEFEND', 'guard'), ('PATROL', 'patrol'), ('RECLAIM', 'reclaim'),
                  ('REPAIR', 'repair'), ('CAPTURE', 'capture')):
        a = found(L, nm)
        if a and not can[k]:
            gray(a)
    a = found(L, 'LOAD')
    u = found(L, 'UNLOAD')
    b = found(L, 'BLAST')
    if not can['load']:
        if a:
            a.active = 0
        gray(u)
        if not can['dgun']:
            gray(b)
    elif b:
        b.active = 0


def last_pass(items):
    for i in range(len(items) - 1, 0, -1):
        if items[i] == items[0]:
            return items[i:]
    return items


def page_case(file, scenario, frame, units, only=None, open_=0, texts=None):
    L = layer_of(file)
    apply_bits(L, units, only, open_)
    for a in L.g:
        if texts and a.name in texts:
            a.text = texts[a.name]
    got = L.items()
    return got, last_pass(stored(scenario, frame, L.target))


PEEWEE = ('armpw', 2, 1, 0, 0)
COMMANDER = ('armcom', 2, 0, 0, 0)
LAB = ('armlab', 0, 1, 0, 0)
for nm, args in [
        ('ARMGEN peewee ui-click-select:26', ('ARMGEN', 'ui-click-select', 26, [PEEWEE], 'armpw')),
        ('ARMGEN commander ui-score-panel:264', ('ARMGEN', 'ui-score-panel', 264, [COMMANDER], 'armcom', 0)),
        ('ARMGEN commander+lab ui-scroll-groups:305', ('ARMGEN', 'ui-scroll-groups', 305, [COMMANDER, LAB])),
        ('ARMGEN lab+peewee ui-scroll-groups:655', ('ARMGEN', 'ui-scroll-groups', 655, [LAB, PEEWEE])),
        ('ARMGEN llt view-follow-structure:16', ('ARMGEN', 'view-follow-structure', 16, [('armllt', 2, 0, 0, 0)], 'armllt')),
        ('ARMGEN peep view-overlays:201', ('ARMGEN', 'view-overlays', 201, [('armpeep', 0, 1, 0, 0)], 'armpeep')),
        ('ARMCOM1 ui-click-select:16', ('ARMCOM1', 'ui-click-select', 16, [COMMANDER], 'armcom', 1)),
        ('ARMLAB1 ui-build-menu:16', ('ARMLAB1', 'ui-build-menu', 16, [LAB], 'armlab', 1)),
        ('ARMCA1 view-bars-builds:22', ('ARMCA1', 'view-bars-builds', 22, [('armca', 0, 1, 0, 0)], 'armca', 1)),
        ('CORFMD1 ui-antinuke-range:3612', ('CORFMD1', 'ui-antinuke-range', 3612, [('corfmd', 0, 0, 0, 0)], 'corfmd', 1, {'CORMAKEANTI': '1'}))]:
    CASES.append((nm + ' (2nd pass)', (lambda args=args: page_case(*args))))


# --- the first current gadget of the dialogs (4.3.3 step 6, 4.3.10): the stored selection boxes ---------------------------------
def first_current(file, sx, sy, mode=None):
    L = layer_of(file)
    cur = found(L, L.panel.d.get('defaultfocus', '\0')) if L.panel.d.get('defaultfocus') else None
    if cur:
        return cur.name
    cols = []
    keys = {}
    for a in L.g[1:]:
        ok = a.active and a.kind in (1, 2, 3, 4, 6) and not a.attribs & 0x400 and not (a.kind == 1 and a.grayed) and not (a.kind == 4 and a.w < a.h)
        if ok:
            keys[a.name] = a.x + 5000 * a.y
    pk = sx + 5000 * sy
    best = None
    for n, k in keys.items():
        kk = k if k > pk else k + 25000000
        if best is None or kk < best[0]:
            best = (kk, n)
    return best[1] if best else None


for nm, file, pos, want in [('ARMOPT', 'ARMOPT', (0, 128), 'OK'), ('PREFS', 'PREFS', (0, 126), 'PREV'), ('EXITMENU', 'EXITMENU', (309, 162), 'MAINMENU'),
                            ('TABMENU', 'TABMENU', (130, 447), 'OPTIONS')]:
    def f(file=file, pos=pos, want=want, nm=nm):
        got = first_current(file, *pos)
        return ['current %s' % got], ['current %s' % want]
    CASES.append(('first current gadget of %s' % nm, f))



# --- the main layouts' pictures: HB of frame 0's pixels is the hash of the stored `pixels <P>MAIN2.GUI` item --------------------------
def hb(bs):
    h, P, M = 0xcbf29ce484222325, 0x100000001b3, (1 << 64) - 1
    i, n = 0, len(bs)
    while n - i >= 8:
        h = ((h ^ int.from_bytes(bs[i:i + 8], 'little')) * P) & M
        i += 8
    while i < n:
        h = ((h ^ bs[i]) * P) & M
        i += 1
    return h


def pan2_case(entry, want):
    b = find('anims/commongui.gaf').read_bytes()
    n = struct.unpack_from('<I', b, 4)[0] & 0xffff
    for i in range(n):
        at = struct.unpack_from('<I', b, 12 + 4 * i)[0]
        if b[at + 8:b.index(b'\0', at + 8)].decode() == entry:
            fo = struct.unpack_from('<I', b, at + 40)[0]
            w, h, x, y, tr = struct.unpack_from('<HHhhB', b, fo)
            data = struct.unpack_from('<I', b, fo + 16)[0]
            px = b[data:data + w * h]
            ok = (w, h, x, y, tr, 9 in px) == (128, 352, 0, 0, 9, False)
            return ['%s %016x %s' % (entry, hb(px), ok)], ['%s %s True' % (entry, want)]
    return ['missing %s' % entry], [want]


CASES.append(('ARMPAN2 pixels (stored hash)', lambda: pan2_case('ARMPAN2', '471347fa79a62c47')))
CASES.append(('CORPAN2 pixels (stored hash)', lambda: pan2_case('CORPAN2', '447cac27febf6beb')))


# --- second passes of the dialogs: the opener sets texts (4.8.2, 4.8.4) ----------------------------------------------------------
def rekey(L, a):
    """4.3.11: the gadget's own key is cleared and it takes the first character of its text that no button's key equals."""
    a.key = ''
    held = {x.key.lower() for x in L.g if x.kind == 1 and x.key}
    for c in a.text:
        if c != ' ' and c.lower() not in held:
            a.key = c
            return


def opened_case(file, scenario, frame, over, nbg=False):
    L = layer_of(file)
    for name, kv in over.items():
        a = next(x for x in L.g if x.name == name)
        for k, v in kv.items():
            setattr(a, k, v)
        if 'text' in kv and a.kind == 1:
            rekey(L, a)
    return L.items(bg=not nbg), last_pass(stored(scenario, frame, L.target))


CASES.append(('ARMOPT Settings ui-dialogs:29 (2nd pass)', lambda: opened_case('ARMOPT', 'ui-dialogs', 29, {'MISSION': {'text': 'Settings'}})))
CASES.append(('EXITMENU Restart ui-dialogs:96 (2nd pass)', lambda: opened_case('EXITMENU', 'ui-dialogs', 96, {'RESTART': {'text': 'Restart', 'active': 1}})))
CASES.append(('YESORNO exit ui-dialogs:108 (2nd pass)', lambda: opened_case('YESORNO', 'ui-dialogs', 108, {'TITLE': {'text': 'Surrender this battle and exit to Windows?'}})))
CASES.append(('PREFS 2nd ui-dialogs:33', lambda: opened_case('PREFS', 'ui-dialogs', 33, {'SPEEDS': {}}, nbg=True)))


def main():
    only = sys.argv[2:]
    bad = 0
    for name, fn in CASES:
        if only and not any(o in name for o in only):
            continue
        try:
            got, want = fn()
        except Exception as e:  # a case that cannot run is a failure
            import traceback
            traceback.print_exc()
            print('FAIL %-34s %r' % (name, e))
            bad += 1
            continue
        bad += compare(name, got, want)
    print('selfcheck_gui:', 'ok' if not bad else '%d failures' % bad)
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
