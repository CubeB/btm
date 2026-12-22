import json,subprocess,sys,os,re,collections
kinds=["select","underattack","activate","deactivate","ok","arrived","cant","unitcomplete","build","repair","working","load","unload","cloak","uncloak","capture","count5","count4","count3","count2","count1","count0","canceldestruct"]
absent=set()
if os.path.exists('absent.json'): absent=set(tuple(x) for x in json.load(open('absent.json')))
def gen(files_json='files.json'):
    f=json.load(open('files_base.json'))
    t=''
    for d in range(1,401):
        t+='[CAT%d]\n{\n'%d
        for ki,k in enumerate(kinds):
            if (d,ki+1) in absent: continue
            t+='\t%s=%s_%d;\n'%(k,k,d)
        t+='}\n'
    f['gamedata\\sound.tdf']=t
    json.dump(f,open(files_json,'w'))
scen=[s for s in os.listdir('/data/reference/presentation') if os.path.exists(f'bins/{s}.bin') and os.path.exists(f'/data/reference/sounds/{s}.txt')]
def run(s):
    out=subprocess.run(['node','harness.js','../target/trace.wasm',f'bins/{s}.bin','files.json','--dump'],capture_output=True,text=True).stdout.split('\n')
    mine=[];att=[]
    for l in out:
        p=l.split()
        if len(p)>=3 and p[0].isdigit() and p[1].isdigit():
            if p[2]=='wav': att.append((int(p[0]),int(p[3])))
            elif p[2]=='play_file': mine.append(int(p[0]))
    return mine,att
def expected(s):
    exp=json.load(open(f'bins/{s}.bin.json'))
    tot=sum(exp['sc'])+exp['tail']
    return [int(l.split()[0]) for l in exp['exp'][:tot] if ' play_file ' in l]
changed=True; it=0
while changed and it<8:
    it+=1; changed=False; gen()
    bad=collections.Counter(); totalbad=0
    for s in scen:
        mine,att=run(s); exp=expected(s)
        # attempts that produce a play_file: walk attempts and mine in order (every attempt yields one play_file line when gates ok)
        # mine lines correspond 1:1 with attempts
        if len(mine)!=len(att): print('mismatch len',s,len(mine),len(att)); continue
        # greedy match mine vs exp with tolerance
        j=0
        for (t,code),mt in zip(att,mine):
            while j<len(exp) and exp[j]<mt-1: j+=1
            if j<len(exp) and abs(exp[j]-mt)<=1: j+=1
            else:
                bad[(code//100,code%100)]+=1; totalbad+=1
    print('iter',it,'unmatched attempts',totalbad,len(bad))
    for key,c in bad.items():
        if key not in absent: absent.add(key); changed=True
    json.dump(sorted(absent),open('absent.json','w'))
