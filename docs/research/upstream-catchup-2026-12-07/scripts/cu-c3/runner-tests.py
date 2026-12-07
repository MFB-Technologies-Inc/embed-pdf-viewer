# CU-C3 (2026-11-30), new.
# CU-C3 (2026-12-01): copied from 2026-11-30 scripts/cu-c3/runner-tests.py, range moved to 2011f746d..7b7201308.
# CU-C3 (2026-12-07): copied from 2026-12-01 scripts/cu-c3/runner-tests.py, range moved to 7b7201308..00d5eaf190.
# runner-tests.py [root]: every `test(...)` in packages/engine/core/src/conformance/run*.ts that
# cda9e82a4..2011f746d added, removed or changed (its body text differs), one TSV row each:
# runner, status, title. Tests are split at each `test(` call; the body is the text up to the next.
import re, subprocess, sys
root = sys.argv[1] if len(sys.argv) > 1 else '/workspaces/wt/CU-C2'
BASE, TIP = '7b7201308', '00d5eaf190'
D = 'packages/engine/core/src/conformance'
def show(rev, path):
    r = subprocess.run(['git', '-C', root, 'show', f'{rev}:{path}'], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ''
TITLE = re.compile(r"""\btest\(\s*(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"|`((?:[^`\\]|\\.)*)`)""")
def tests(text):
    ms = list(TITLE.finditer(text)); out = {}
    for i, m in enumerate(ms):
        title = next(g for g in m.groups() if g is not None)
        body = text[m.end(): ms[i + 1].start() if i + 1 < len(ms) else len(text)]
        out[title] = re.sub(r'\s+', ' ', body)
    return out
files = subprocess.check_output(['git', '-C', root, 'diff', '--name-only', BASE, TIP, '--', D]).decode().split()
counts = {}
for f in sorted(files):
    name = f.rsplit('/', 1)[1][:-3]
    if not name.startswith('run'): continue
    old, new = tests(show(BASE, f)), tests(show(TIP, f))
    c = {'added': 0, 'removed': 0, 'changed': 0, 'same': 0}
    for t in new:
        s = 'added' if t not in old else ('changed' if old[t] != new[t] else 'same')
        c[s] += 1
        if s != 'same': print(f'{name}\t{s}\t{t}')
    for t in old:
        if t not in new: c['removed'] += 1; print(f'{name}\tremoved\t{t}')
    counts[name] = (len(new), c)
for n, (total, c) in counts.items():
    print(f'# {n}: {total} tests at {TIP}; added {c["added"]}, changed {c["changed"]}, removed {c["removed"]}, unchanged {c["same"]}', file=sys.stderr)
