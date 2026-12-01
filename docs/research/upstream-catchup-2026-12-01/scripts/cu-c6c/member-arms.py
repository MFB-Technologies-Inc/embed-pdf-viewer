#!/usr/bin/env python3
# CU-C6c (2026-12-01): every member a plugin harness lists that no match arm in the
# same harness names. A member list is a `const <NAME>MEMBERS<...>: &[&str] = &[...]` in
# crates/plugins/<crate>/src/harness.rs or src/harness/*.rs. An arm is a string literal in
# pattern position: followed by `=>`, `|` or `if`, or preceded by `|`. Members a harness
# answers some other way (a shared helper, a prefix test, a nested object) show up here too,
# so each hit is read by hand before it is called a bug.
# usage: member-arms.py <checkout>  prints one line per harness, then `MISSING <crate> <list> <member>`.
import re
import sys
from pathlib import Path

root = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
LIST = re.compile(r"const\s+([A-Z_]*MEMBERS[A-Z_]*)\s*:\s*&\[&str\]\s*=\s*&?\[(.*?)\];", re.S)
LIT = re.compile(r'"((?:[^"\\]|\\.)*)"')
ARM_AFTER = re.compile(r'"((?:[^"\\]|\\.)*)"\s*(?:=>|\||if\b)')
ARM_BEFORE = re.compile(r'\|\s*"((?:[^"\\]|\\.)*)"')


def strip_comments(text: str) -> str:
    return re.sub(r"//[^\n]*", "", text)


missing_total = 0
for crate in sorted((root / "crates/plugins").iterdir()):
    files = []
    single = crate / "src/harness.rs"
    if single.is_file():
        files.append(single)
    folder = crate / "src/harness"
    if folder.is_dir():
        files.extend(sorted(folder.rglob("*.rs")))
    if not files:
        continue
    text = "\n".join(strip_comments(f.read_text()) for f in files)
    lists = [(name, LIT.findall(body)) for name, body in LIST.findall(text)]
    if not lists:
        continue
    arms = set(ARM_AFTER.findall(text)) | set(ARM_BEFORE.findall(text))
    gaps = [(name, m) for name, members in lists for m in members if m not in arms]
    counts = ", ".join(f"{name} {len(members)}" for name, members in lists)
    print(f"{crate.name}: {counts}; {len(gaps)} without an arm")
    for name, m in gaps:
        print(f"MISSING {crate.name} {name} {m}")
    missing_total += len(gaps)
print(f"total without an arm: {missing_total}")
