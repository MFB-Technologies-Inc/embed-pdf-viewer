#!/usr/bin/env python3
# CU-C4 (2026-11-30): what each recorded step of a change vector answered, for the report.
# outcomes.py <vector.json>: each case's steps with what the worker answered (ok or the refusal)
import json, sys
v = json.load(open(sys.argv[1]))
for c in v['cases']:
    out = []
    for s in c['steps']:
        label = s.get('opId') or s.get('read') or s.get('call')
        codes = []
        for ex in s.get('exchanges', []):
            a = ex.get('answer', {})
            codes.append(a['reject'] if 'reject' in a else 'ok')
        out.append(f"{label}:{','.join(codes) or '-'}")
    print(c['name'], ' '.join(out))
