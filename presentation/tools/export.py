import sys,struct,lzma,json,os
sys.path.insert(0,'/data/tools')
import presentationrec as pr
from pathlib import Path
s=sys.argv[1]; out=sys.argv[2]
data=pr.load(Path(f'/data/reference/presentation/{s}/presentation.bin.xz'))
h=pr.header(data)
o=open(out,'wb')
o.write(struct.pack('<I',h.view_seed))
sc=[];tail=0
for l in lzma.open(f'/data/reference/presentation/{s}/scopes.txt.xz','rt'):
    p=l.split()
    if p[0]=='bt-presentation-scopes': continue
    if p[0]=='tail': tail=int(p[1]); continue
    sc.append(int(p[11]))
nf=0
for f in pr.frames(data):
    v=b''
    if f.view is not None:
        n=struct.unpack_from('<I',f.view,52)[0]
        pc=struct.unpack_from('<I',f.view,56)[0]; oc=struct.unpack_from('<I',f.view,60)[0]
        v=f.view[:1144+84*n]+struct.pack('<I',oc)+f.view[1144+84*n+20*pc:1144+84*n+20*pc+24*oc]
    o.write(struct.pack('<IIIIIII',f.number,f.tick,f.steps,f.match_event,len(f.inputs),len(f.events),len(v)))
    for i in f.inputs: o.write(struct.pack('<iii',*i))
    for t,e in f.events: o.write(struct.pack('<i',t)+e)
    o.write(v)
    nf+=1
o.close()
exp=[]
for l in (open(f'/data/reference/sounds/{s}.txt') if os.path.exists(f'/data/reference/sounds/{s}.txt') else []):
    if l.startswith('bt-sound'): continue
    exp.append(l.rstrip('\n'))
json.dump({'sc':sc,'tail':tail,'exp':exp,'frames':nf},open(out+'.json','w'))
