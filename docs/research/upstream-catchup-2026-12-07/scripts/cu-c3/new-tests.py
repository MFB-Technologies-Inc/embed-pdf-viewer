# CU-C3 (2026-12-07), new.
# new-tests.py [root]: every `it(`/`test(` title that 7b7201308..00d5eaf190 added to or changed in
# the TypeScript test files and conformance runners of the signing, kernel and pointer PRs, one TSV
# row each: file, status (added or changed), the enclosing describe titles joined by " > ", title.
# A test's body is the text up to the next `it(`/`test(`/`describe(` call; a test whose body text
# differs is "changed". Counts per file go to stderr.
import re, subprocess, sys
root = sys.argv[1] if len(sys.argv) > 1 else '/workspaces/wt/CU-C2'
BASE, TIP = '7b7201308', '00d5eaf190'
PATHS = ['packages/core/signature/test', 'packages/plugin/signature/test', 'packages/core/main/test',
         'packages/engine/core/src/conformance', 'packages/engine/main/test',
         'packages/framework/web/test', 'packages/plugin/interaction/test']
def show(rev, path):
    r = subprocess.run(['git', '-C', root, 'show', f'{rev}:{path}'], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ''
STR = r"""(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)"|`((?:[^`\\]|\\.)*)`)"""
CALL = re.compile(r'\b(describe|it|test)(?:\.(?:each\([^)]*\)|skip|only|concurrent|sequential))?\(\s*' + STR)
def tests(text):
    out = {}
    calls = list(CALL.finditer(text))
    stack = []  # (title, end-offset estimate by indentation)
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
        out[key] = re.sub(r'\s+', ' ', body)
    return out
files = subprocess.check_output(['git', '-C', root, 'diff', '--name-only', BASE, TIP, '--', *PATHS]).decode().split()
for f in sorted(files):
    if not re.search(r'(\.test\.(ts|mts|mjs)|/run\w+\.ts)$', f):
        continue
    old, new = tests(show(BASE, f)), tests(show(TIP, f))
    c = {'added': 0, 'changed': 0, 'removed': 0, 'same': 0}
    for t in new:
        s = 'added' if t not in old else ('changed' if old[t] != new[t] else 'same')
        c[s] += 1
        if s != 'same':
            print(f'{f}\t{s}\t{t}')
    for t in old:
        if t not in new:
            c['removed'] += 1
            print(f'{f}\tremoved\t{t}')
    print(f'# {f}: {len(new)} tests at {TIP}; added {c["added"]}, changed {c["changed"]}, removed {c["removed"]}', file=sys.stderr)
