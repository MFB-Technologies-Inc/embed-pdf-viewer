#!/usr/bin/env python3
"""Median ms per fixture, mode and step from sync-bench JSON lines (Rust and TS logs). usage: bench-summary.py <name>=<log> ..."""
import json, re, statistics, sys
rows = {}
for arg in sys.argv[1:]:
    name, path = arg.split('=', 1)
    for line in open(path, errors='replace'):
        m = re.search(r'(\{"mode".*\})\s*$', line)
        if not m: continue
        try: r = json.loads(m.group(1))
        except Exception: continue
        if 'round' not in r: continue
        for step, ms in r['ms'].items():
            if step in ('live', 'peak', 'retained'): continue
            rows.setdefault((r['label'], step, name, r['mode']), []).append(ms)
print("label\tstep\tengine\tmode\tmedian_ms\tn")
for k in sorted(rows):
    v = rows[k]; print("\t".join(map(str, k)) + f"\t{statistics.median(v):.3f}\t{len(v)}")
