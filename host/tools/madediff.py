import subprocess,sys,lzma
bin_,game,n=sys.argv[1:4]
open('/tmp/rmrun/calls','w').write(f'frame-dump\traster-made/{n}.txt\t20\n')
open(f'/tmp/rmrun/raster-made/{n}.txt','w').write(open(f'{game}/lists/{n}.txt').read())
subprocess.run([bin_,'raster-made','--game',game,'/tmp/rmrun/calls','/tmp/rmrun/out'],cwd='/tmp/rmrun')
o=open('/tmp/rmrun/out').read().split('\t',1)[1].strip().strip('"')
mine=bytes.fromhex(o)
ref=lzma.open(f'/data/reference/rastermade/frames/{n}/20.bin.xz').read()
print(len(mine),len(ref))
px=lambda b:b[16+1024:]
a,b=px(mine),px(ref)
d=[i for i in range(len(a)) if a[i]!=b[i]]
print(n,'diff pixels',len(d), 'pal same',mine[16:1040]==ref[16:1040])
if d:
    xs=[i%640 for i in d];ys=[i//640 for i in d]
    print('bbox',min(xs),min(ys),max(xs),max(ys),'first',xs[0],ys[0],a[d[0]],b[d[0]])
if len(sys.argv)>4:
    x0,y0,x1,y1=map(int,sys.argv[4:8])
    for y in range(y0,y1):
        print(' '.join('%3d'%a[y*640+x] for x in range(x0,x1)),'|',' '.join('%3d'%b[y*640+x] for x in range(x0,x1)))
