"""List the items of the first frame of TICK whose area holds X,Y. Usage: whohit.py LIST TICK X Y"""
import sys
lst, tick, X, Y = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
inframe = False
done = set()
n = 0
for ln, line in enumerate(open(lst), 1):
    if line.startswith('frame '):
        t = int(line.split()[2])
        inframe = (t == tick and t not in done)
        if inframe: done.add(t)
        n = 0
        continue
    if line.startswith('cursor'):
        if inframe: break
        continue
    if line.startswith('picture'): continue
    if not inframe: continue
    n += 1
    tk = line.split(' ')
    x0, y0, x1, y1 = map(int, tk[2:6])
    if x0 <= X < x1 and y0 <= Y < y1:
        print(ln, n, tk[0], tk[1], tk[2:6], ' '.join(tk[6:])[:120])
