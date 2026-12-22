"""glyphs.py SCENARIO FRAME TARGET -- the text of each button/label of a stored list (glyph runs) with its underline."""
import lzma, sys
sc, F, tgt = sys.argv[1], int(sys.argv[2]), sys.argv[3]
cur = None; out = []; txt = ''; x0 = None
def flush():
    global txt, x0
    if txt: out.append('TEXT %r at x %s' % (txt, x0))
    txt = ''; x0 = None
for l in lzma.open('/data/reference/displaylists/%s.txt.xz' % sc, 'rt', encoding='latin-1'):
    p = l.split(' ')
    if p[0] == 'frame': cur = int(p[1]); continue
    if cur != F or p[0] == 'picture' or len(p) < 3 or p[1] != tgt: continue
    if p[0] in ('sprite', 'sprite_lit') and 'hattfont' in l:
        c = int(p[6].split('):')[1].split(':')[0])
        if x0 is None: x0 = p[2]
        txt += chr(c)
    else:
        flush()
        if p[0] == 'line': out.append('   LINE %s %s -> %s %s col %s' % (p[2], p[3], p[4], p[5], p[-1]))
        elif p[0] == 'sprite' : out.append('%s %s %s' % (p[0], ' '.join(p[2:6]), p[6][:48]))
        else: out.append(' '.join(p[:7])[:90])
flush()
print('\n'.join(out))
