import json,subprocess,sys,os
bin_,game=sys.argv[1],sys.argv[2]
d=json.load(open('/data/reference/core/raster-made.json'))
os.makedirs('/tmp/rmrun/raster-made',exist_ok=True)
for v in d['vectors']:
    n=v['name']
    if len(sys.argv)>3 and n not in sys.argv[3:]: continue
    lst=f'raster-made/{n}.txt'
    open('/tmp/rmrun/'+lst,'w').write(open(f'{game}/lists/{n}.txt').read())
    open('/tmp/rmrun/calls','w').write(''.join('\t'.join(c)+'\n' for c in v['calls']))
    subprocess.run([bin_,'raster-made','--game',game,'/tmp/rmrun/calls','/tmp/rmrun/out'],cwd='/tmp/rmrun')
    out=[l.rstrip('\n').split('\t',1) for l in open('/tmp/rmrun/out')]
    ok=len(out)==len(v['results']) and all(json.loads(o[1])==r[1] for o,r in zip(out,v['results']))
    print(n,'equal' if ok else 'DIFF')
