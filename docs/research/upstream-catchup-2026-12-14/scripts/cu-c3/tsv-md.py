# CU-C3 (2026-12-14), new.
# tsv-md.py <new-tests.tsv>: new-tests.py's rows as markdown, one section per job, one line per test:
# "`file:line` (status) describe > title". Counts per job in each heading.
import sys, collections
rows = [l.rstrip('\n').split('\t') for l in open(sys.argv[1]) if l.strip()]
by = collections.defaultdict(list)
for job, loc, status, title in rows: by[job].append((loc, status, title))
for job in sorted(by):
    print(f'### {job} ({len(by[job])} tests)\n')
    for loc, status, title in by[job]:
        t = title.replace('${options.label}', '<label>').replace('|', '\\|')
        print(f'- `{loc}`{" (changed)" if status == "changed" else ""}: {t}')
    print()
