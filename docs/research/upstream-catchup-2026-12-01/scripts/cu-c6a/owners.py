# CU-C3 (2026-11-27b): copied from 2026-11-27 scripts/cu-c3/owners.py.
# CU-C3 (2026-11-30): copied from 2026-11-27b scripts/cu-c3/owners.py.
# CU-C3 (2026-12-01): copied from 2026-11-30 scripts/cu-c3/owners.py.
# CU-C6a (2026-12-01): copied from cu-c3/owners.py with the upstream range moved to 2011f746d..7b7201308.
# owners.py [--write]: currentOwners rows in historical/*/source-evidence.json whose package source changed:
# re-pin sha256 (and definition, lastOwnerCommit where the row has them) to the file at HEAD.
# Only paths upstream changed in c4e744345..9af4d9ee7: older stale rows are not this catch-up's.
import hashlib, json, os, subprocess, sys, glob
root = '/workspaces/wt/CU-C2'; hist = f'{root}/tooling/plugin-conformance/historical'
write = '--write' in sys.argv
only = [a for a in sys.argv[1:] if not a.startswith('--')]
upstream = set(subprocess.check_output(['git', '-C', root, 'diff', '--name-only', '2011f746d', '7b7201308']).decode().split())
for path in sorted(glob.glob(f'{hist}/*/source-evidence.json')):
    if only and os.path.basename(os.path.dirname(path)) not in only: continue
    text = open(path).read(); data = json.loads(text)
    if not isinstance(data, dict) or 'currentOwners' not in data: continue
    hits = 0
    for row in data['currentOwners']:
        p = f"{root}/{row['path']}"
        if not os.path.exists(p): print('MISSING', row['path']); continue
        b = open(p, 'rb').read(); cur = hashlib.sha256(b).hexdigest()
        if cur == row['sha256'] or row['path'] not in upstream: continue
        c = subprocess.check_output(['git', '-C', root, 'log', '-1', '--format=%H', 'HEAD', '--', row['path']]).decode().strip()
        print(os.path.relpath(path, hist), row['path'], row['sha256'][:12], '->', cur[:12], 'owner', c[:9])
        hits += 1
        if write:
            row['sha256'] = cur
            if 'definition' in row: row['definition'] = b.decode()
            if 'lastOwnerCommit' in row: row['lastOwnerCommit'] = c
    if write and hits:
        for indent in (2, None):
            if json.dumps(json.loads(text), indent=indent, ensure_ascii=False) + '\n' == text: break
        else:
            sys.exit(f'{path}: unknown formatting, not rewritten')
        open(path, 'w').write(json.dumps(data, indent=indent, ensure_ascii=False) + '\n')
