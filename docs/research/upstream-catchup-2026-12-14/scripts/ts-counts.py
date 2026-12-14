# CU-C2 (2026-11-30), new. ts-counts.py <ts.log>: sums vitest's per-package "Tests" lines of a
# CU-C2 (2026-12-01): copied from 2026-11-30 scripts/ts-counts.py, unchanged.
# CU-C2 (2026-12-07): copied from 2026-12-01 scripts/ts-counts.py, unchanged.
# CU-C2 (2026-12-14): copied from 2026-12-07 scripts/ts-counts.py, unchanged.
# `turbo run test` log (ANSI codes dropped) and the turbo task line.
import re, sys
text = re.sub(r'\x1b\[[0-9;]*m', '', open(sys.argv[1], errors='replace').read())
tot = {'passed': 0, 'failed': 0, 'skipped': 0}; pkgs = 0
for m in re.finditer(r'^(\S+):test:\s+Tests\s+(.*)$', text, re.M):
    pkgs += 1
    for n, k in re.findall(r'(\d+) (passed|failed|skipped)', m.group(2)): tot[k] += int(n)
tasks = re.search(r'Tasks:\s+(.*)', text)
print(f"packages with a Tests line: {pkgs}; passed={tot['passed']} failed={tot['failed']} skipped={tot['skipped']}; turbo: {tasks.group(1).strip() if tasks else '?'}")
