#!/usr/bin/env python3
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c9/coverage-counts.py, unchanged but for this line.
"""CU-C8 (2026-12-07), copied unchanged from ../../../upstream-catchup-2026-12-01/scripts/cu-c8/coverage-counts.py. CU-C9 (2026-11-30): counts a Swift coverage manifest's member rows by what
each carries: a Swift symbol (ported), an exclusion, or a pending mark.

    coverage-counts.py <label> <swift-api-coverage.json>...  (or - for stdin)
"""
import json
import sys

label = sys.argv[1]
for path in sys.argv[2:]:
    data = json.load(sys.stdin if path == '-' else open(path))
    rows = data['members']
    ported = sum('swift' in r for r in rows)
    excluded = sum('exclusion' in r for r in rows)
    pending = sum('pending' in r for r in rows)
    print(f'{label}: {len(rows)} members, {ported} ported, {excluded} exclusions, {pending} pending')
