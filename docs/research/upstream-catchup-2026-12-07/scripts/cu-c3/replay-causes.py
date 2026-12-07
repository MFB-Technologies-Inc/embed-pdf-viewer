# CU-C3 (2026-11-30), new. replay-causes.py <replay-cases.tsv>: per vector file, the first
# CU-C3 (2026-12-01): copied from 2026-11-30 scripts/cu-c3/replay-causes.py.
# CU-C3 (2026-12-07): copied from 2026-12-01 scripts/cu-c3/replay-causes.py.
# differences of its failing cases with array indices and case-specific values folded, counted,
# most frequent first, so each file's causes read as a short list.
import collections, re, sys
by = collections.defaultdict(collections.Counter)
for line in open(sys.argv[1], errors='replace'):
    parts = line.rstrip('\n').split('\t')
    if len(parts) < 3: continue
    f, _, diff = parts
    d = re.sub(r'/\d+(?=/|\b)', '/[]', diff)
    d = re.sub(r'\[\d+\]', '[]', d)
    d = re.sub(r'(expected|got|actual|left|right)\s.*$', r'\1 …', d)
    by[f][d[:150]] += 1
for f in sorted(by):
    print(f'== {f} ({sum(by[f].values())} cases)')
    for d, n in by[f].most_common(6): print(f'  {n}x {d}')
