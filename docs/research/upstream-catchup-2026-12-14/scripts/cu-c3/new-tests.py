# CU-C3 (2026-12-14), from 2026-12-07 scripts/cu-c3/new-tests.py: range moved to
# 00d5eaf190..5c27704b47, every test file and conformance runner under packages/, the line of each
# test at the tip, and the job that ports it.
# new-tests.py [root]: every `it(`/`test(` title that 00d5eaf190..5c27704b47 added to or changed in
# a TypeScript test file or conformance runner under packages/, one TSV row each: job, file:line at
# 5c27704b47, status (added or changed), the enclosing describe titles joined by " > ", title.
# A test's body is the text up to the next `it(`/`test(`/`describe(` call; a test whose body text
# differs is "changed". Counts per file go to stderr. Titles built at run time (template literals
# with ${...}, `it.each` tables, tests in loops) are listed once, as written.
import re, subprocess, sys
root = sys.argv[1] if len(sys.argv) > 1 else '/workspaces/wt/CU-C2'
BASE, TIP = '00d5eaf190', '5c27704b47'
# The job that ports each file's cases, from the plan's job text (first match wins).
JOBS = [
    (r'conformance/runChangeConformance\.ts$', 'CU-C4'),
    (r'conformance/runAnnotationAttributionConformance\.ts$', 'CU-C4'),
    # annotation-import and page-residency-host only add `authority` to annotations.create (#1239).
    (r'engine/main/test/(annotation-import|page-residency-host)\.test\.ts$', 'CU-C4'),
    (r'engine/core/test/sync/', 'CU-C5'),
    (r'engine/core/test/', 'CU-C5'),
    (r'engine/main/test/sync-', 'CU-C6'),
    (r'engine/main/test/', 'CU-C6'),
    (r'plugin/(form|signature)/test/', 'CU-C7'),
]
def job(f):
    return next((j for p, j in JOBS if re.search(p, f)), '?')
def show(rev, path):
    r = subprocess.run(['git', '-C', root, 'show', f'{rev}:{path}'], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ''
STR = r"""(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"|`((?:[^`\\]|\\.)*)`)"""
CALL = re.compile(r'\b(describe|it|test)(?:\.(?:each\([^)]*\)|skip|only|concurrent|sequential|skipIf\([^)]*\)|runIf\([^)]*\)))?\(\s*' + STR)
def tests(text):
    out = {}
    calls = list(CALL.finditer(text))
    stack = []
    for i, m in enumerate(calls):
        kind = m.group(1)
        title = next(g for g in m.groups()[1:] if g is not None)
        line_start = text.rfind('\n', 0, m.start()) + 1
        indent = m.start() - line_start
        while stack and stack[-1][1] >= indent:
            stack.pop()
        if kind == 'describe':
            stack.append((title, indent))
            continue
        body = text[m.end(): calls[i + 1].start() if i + 1 < len(calls) else len(text)]
        key = ' > '.join([s[0] for s in stack] + [title])
        out[key] = (re.sub(r'\s+', ' ', body), text.count('\n', 0, m.start()) + 1)
    return out
files = subprocess.check_output(['git', '-C', root, 'diff', '--name-only', BASE, TIP, '--', 'packages']).decode().split()
tot = {'added': 0, 'changed': 0, 'removed': 0}
for f in sorted(files):
    if not re.search(r'(\.test\.(ts|tsx|mts|mjs)|/conformance/run\w+\.ts)$', f):
        continue
    old, new = tests(show(BASE, f)), tests(show(TIP, f))
    c = {'added': 0, 'changed': 0, 'removed': 0, 'same': 0}
    for t, (body, line) in new.items():
        s = 'added' if t not in old else ('changed' if old[t][0] != body else 'same')
        c[s] += 1
        if s != 'same':
            print(f'{job(f)}\t{f}:{line}\t{s}\t{t}')
    for t in old:
        if t not in new:
            c['removed'] += 1
            print(f'{job(f)}\t{f}:{old[t][1]}\tremoved\t{t}')
    for k in tot: tot[k] += c[k]
    print(f'# {job(f)} {f}: {len(new)} tests at {TIP}; added {c["added"]}, changed {c["changed"]}, removed {c["removed"]}', file=sys.stderr)
print(f'# total: added {tot["added"]}, changed {tot["changed"]}, removed {tot["removed"]}', file=sys.stderr)
