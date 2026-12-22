import json,sys
d=json.load(open(sys.argv[1]))
print(d['verdict'])
for k,v in d['scopes'].items(): print(k, v if v=='equal' else (v['scenario'],v['frame'],v['tick'],v['item']))
for sc,lst in d.get('differences',{}).items():
    if sc in ('display','frontend'): continue
    print('==',sc,len(lst))
    for x in lst: print('  ',x['scenario'],x['frame'],x['tick'],x['item'])
