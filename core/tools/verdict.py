import json,collections,sys;d=json.load(open(sys.argv[1]))
v=d['vectors']
c=collections.defaultdict(collections.Counter)
sc=collections.defaultdict(dict)
for k,x in v.items():
  p=k.split('/')
  if p[0]=='play' and len(p)==3:
    c[p[2]][x['status']+(':'+x.get('field','')+x.get('reason','') if x['status']!='equal' else '')]+=1
    sc[p[1]][p[2]]=x
print({g:x['status'] for g,x in d['groups'].items()})
for k in c: print(k,dict(c[k]))
print(len(sc), sum(all(s['status']=='equal' for s in x.values()) for x in sc.values()))
if len(sys.argv)>2:
  for s,x in sc.items():
    for k,y in x.items():
      if y['status']!='equal' and k in sys.argv[2].split(','): print(s,k,y)
