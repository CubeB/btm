"""Check the archive reader against the files gate's vectors (load calls). Usage: vfscheck.py CORE"""
import hashlib, json, subprocess, sys, tempfile, os
core = sys.argv[1]
fx = tempfile.mkdtemp()
subprocess.run([sys.executable, '-I', '/data/tools/filesfixtures.py', 'build', fx], check=True)
bad = ok = 0
for g in ('lookup', 'reading', 'mounting'):
    for v in json.load(open(f'/data/reference/files/{g}.json'))['vectors']:
        mounted = False
        for call, res in zip(v['calls'], v['results']):
            if call[0] == 'mount':
                mounted = True
            if call[0] == 'load' and mounted:
                r = subprocess.run([core, 'cat', f"{fx}/{v['fixture']}", call[1].replace('\\', '/') if False else call[1]], capture_output=True)
                want = res[1]
                if want[0] == -1:
                    got_ok = r.returncode != 0
                else:
                    got_ok = r.returncode == 0 and len(r.stdout) == want[0] and hashlib.sha256(r.stdout).hexdigest() == want[1]
                if got_ok: ok += 1
                else:
                    bad += 1
                    print('DIFF', g, v['name'], call, want, len(r.stdout), r.returncode)
print('ok', ok, 'bad', bad)
