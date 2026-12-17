import sys,ast,subprocess,json
f=sys.argv[1]; kinds=sys.argv[2].split(','); pat=sys.argv[3:]
j=json.load(open(f))['vectors']
for k,v in sorted(j.items()):
    p=k.split('/')
    if p[0]!='play' or len(p)!=3 or p[2] not in kinds: continue
    if pat and not any(x in p[1] for x in pat): continue
    if v['status']=='equal': continue
    print(p[1],p[2],v.get('tick'),v.get('line')); print('   ',v.get('value'))
