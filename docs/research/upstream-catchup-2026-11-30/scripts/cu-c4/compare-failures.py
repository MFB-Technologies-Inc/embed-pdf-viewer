#!/usr/bin/env python3
# CU-C4 (2026-11-30): failing cargo tests at CU-C3 against now, by crate.
# usage: compare-failures.py <cu-c3 cargo-by-crate.tsv> <now cargo-by-crate.tsv>
# Each tsv line: crate<TAB>binary<TAB>test (as cargo-by-crate.py writes it).
import sys
def load(path):
    rows = set()
    for line in open(path):
        parts = line.rstrip("\n").split("\t")
        if len(parts) >= 3:
            rows.add((parts[0], parts[2]))
    return rows
before, now = load(sys.argv[1]), load(sys.argv[2])
crates = sorted({c for c, _ in before | now})
print("crate\tCU-C3\tnow\tfixed\tnew")
for crate in crates:
    b = {t for c, t in before if c == crate}
    n = {t for c, t in now if c == crate}
    print(f"{crate}\t{len(b)}\t{len(n)}\t{len(b - n)}\t{len(n - b)}")
print(f"total\t{len(before)}\t{len(now)}\t{len(before - now)}\t{len(now - before)}")
for c, t in sorted(now - before):
    print(f"NEW\t{c}\t{t}")
