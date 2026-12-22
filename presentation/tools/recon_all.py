import sys, re, subprocess
sys.path.insert(0,'/data/tools')
exec(open('/tmp/work/recon_digest.py').read().split("st={}")[0].replace("pre=sys.argv[1]; scen=sys.argv[2]; frames_wanted=[int(x) for x in sys.argv[3:]]","pre=sys.argv[1]; scen=sys.argv[2]"))
st={}
for l in open('/data/reference/display/%s.txt'%scen):
    p=l.split()
    if p and p[0].isdigit(): st[int(p[0])]=p
bad=[]; good=0
for f in sorted(frames):
    if f not in st or f>int(sys.argv[3]) or (len(sys.argv)>4 and f<int(sys.argv[4])): continue
    d=dig(f).split()
    if d[2:]==st[f][2:]: good+=1
    else: bad.append(f)
print('equal',good,'differ',len(bad))
# compress ranges
out=[]; 
for f in bad:
    if out and f==out[-1][1]+1: out[-1][1]=f
    else: out.append([f,f])
print(out)
