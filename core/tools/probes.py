import sys,ast,subprocess
f=sys.argv[1]; pat=sys.argv[2:]
out=subprocess.run(['python3','-I','/work/core/tools/verdict.py',f,'ui'],capture_output=True,text=True).stdout
for l in out.splitlines():
    if ' ui {' not in l: continue
    n=l.split()[0]
    if pat and not any(p in n for p in pat): continue
    d=ast.literal_eval(l[l.index('{'):])
    print(n, d.get('tick'), d.get('line')); print('   ', d.get('value'))
