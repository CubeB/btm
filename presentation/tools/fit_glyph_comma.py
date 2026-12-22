import sys, re, itertools
sys.path.insert(0,'/data/tools'); sys.path.insert(0,'/work/presentation/tools/fake')
import displaylog as dl
from _guikit import glyph_table, glyph_default
src=open('/tmp/work/perm173.py').read().split("G={'list'")[0].replace("frames[173]","frames[125]").replace("HASH=('459a07658ec912d9','8e779bc73dbf608c')","HASH=('8effc523437128c2','33a8fc8b4d4e91d2')")
exec(src)
st={}
for l in open('/data/reference/display/frontend-skirmish.txt'):
    p=l.split()
    if p and p[0].isdigit(): st[int(p[0])]=p
target=st[125]
tbl=glyph_table(11)
def metr(c):
    return tbl.get(ord(c)) or glyph_default(11,ord(c))
TXT='16 mb  Players: 2, 4, 8'
# the SIZE label glyph lines in my output: the 13... find lines with y origin 330
idx=[i for i,l in enumerate(items) if 'hattfont11' in l and l.endswith(' 330')]
print(len(idx), items[idx[0]], items[idx[-1]])
first,last=idx[0],idx[-1]
def make(comma):
    out=[]; x=60; y=330
    for c in TXT:
        if c==' ': x+=7; continue
        w,h,xo,yo = comma if c==',' else metr(c)
        nm='anims/hattfont11.gaf:Haettenschweiler%%20(120):%d:%d,%d'%(ord(c),xo,yo)
        out.append('sprite SELMAP.GUI %d %d %d %d %s %d %d'%(x-xo,y-yo,x-xo+w,y-yo+h,nm,x,y))
        x+=w
    return out
base=make((3,5,0,-6))
print(len(base),len(idx))
# sanity: my current lines equal make() with my default comma?
mine=items[first:last+1]
dc=glyph_default(11,44); print('default comma',dc)
print(make(dc)==mine)
n=0
for w,h,xo,yo in itertools.product(range(1,8),range(1,12),range(-3,3),range(-13,3)):
    it=items[:first]+make((w,h,xo,yo))+items[last+1:]
    body=[fl]+it+[cur]
    t='bt-display 1.2\n'+'\n'.join(body)+'\n'
    d=dl.digest_text(t).strip().split('\n')[-1].split()
    n+=1
    if d[3:5]==target[3:5]:
        print('FOUND',w,h,xo,yo); break
print('tried',n)
