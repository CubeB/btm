import sys, re, itertools
sys.path.insert(0,'/data/tools')
import displaylog as dl
sys.argv=['x']
exec(open('/tmp/work/recon_digest.py').read().split("st={}")[0].replace("pre=sys.argv[1]; scen=sys.argv[2]; frames_wanted=[int(x) for x in sys.argv[3:]]","pre='/tmp/work/out/rc'; scen='frontend-skirmish'"))
HASH=('459a07658ec912d9','8e779bc73dbf608c')
lines=[patch(l) for l in frames[173]]
fl=lines[0]; cur=lines[-1]; items=lines[1:-1]
print(len(items))
# groups
def grp(items):
    g=[]; i=0
    g.append(items[0:1]); g.append(items[1:2])   # blit screen, blit backing
    rest=items[2:]
    # find boundaries by kind/target
    idx={}
    for k,l in enumerate(rest):
        if l.startswith('sprite SELMAP.GUI') and 'BUTTONS0:12' in l: idx.setdefault('btn',[]).append(k)
        if 'SLIDERS:0:' in l: idx['slider']=k
        if l.startswith('quad SELMAP.GUI'): idx['quad']=k
        if 'SLIDERS:6:' in l: idx['end']=k
    return rest,idx
rest,idx=grp(items)
print(idx)
G={'list':rest[0:162],'cancel':rest[162:170],'select':rest[170:181],'slider':rest[181:202],'quad':rest[202:203],'desc':rest[203:238],'size':rest[238:251],'ends':rest[251:253]}
print({k:len(v) for k,v in G.items()}, len(rest))
st={}
for l in open('/data/reference/display/frontend-skirmish.txt'):
    p=l.split()
    if p and p[0].isdigit(): st[int(p[0])]=p
target=st[173]; print(target)
head=[fl]+items[0:2]
import time
t0=time.time()
names=list(G)
found=0
for perm in itertools.permutations(names):
    body=head+[l for n in perm for l in G[n]]+[cur]
    t='bt-display 1.2\n'+'\n'.join(body)+'\n'
    d=dl.digest_text(t).strip().split('\n')[-1].split()
    if d[3:5]==target[3:5]:
        print('FOUND',perm); found=1; break
print('done',time.time()-t0,found)
