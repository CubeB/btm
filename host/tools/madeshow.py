import subprocess,lzma,sys
bin_,game,n,x0,y0,x1,y1=sys.argv[1:8]
x0,y0,x1,y1=map(int,(x0,y0,x1,y1))
exec(open('/work/host/tools/madediff.py').read().split("print(len(mine)")[0].replace("bin_,game,n=sys.argv[1:4]","pass").replace("import subprocess,sys,lzma","import sys"))
a,b=mine[1040:],ref[1040:]
def ch(v):
    return {3:'.',1:'o',0:'0'}.get(v,chr(33+v%90))
for y in range(y0,y1):
    print('%3d'%y,''.join(ch(a[y*640+x]) for x in range(x0,x1)),' ',''.join(ch(b[y*640+x]) for x in range(x0,x1)))
