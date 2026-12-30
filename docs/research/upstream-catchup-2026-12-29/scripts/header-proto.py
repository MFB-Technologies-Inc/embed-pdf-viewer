#!/usr/bin/env python3
# CU-R (2026-12-29): copied from ../../upstream-catchup-2026-12-18/scripts/header-proto.py, unchanged but for this line.
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/header-proto.py, unchanged but for this line.
# CU-C1 (2026-12-14), new: the prototype of one function as a built archive's header declares it,
# comments dropped and whitespace normalised, with its parameter count.
# usage: header-proto.py <include-dir> <function>
import pathlib, re, sys
inc, name = pathlib.Path(sys.argv[1]), sys.argv[2]
for h in sorted(p for p in inc.glob("*.h") if not p.name.startswith("._")):
    src = re.sub(r"/\*.*?\*/", " ", h.read_text(), flags=re.S)
    src = re.sub(r"//[^\n]*", " ", src)
    for m in re.finditer(r"FPDF_EXPORT\b[^;{]*?\b" + re.escape(name) + r"\s*\(([^)]*)\)\s*;", src, flags=re.S):
        params = [p for p in (" ".join(x.split()) for x in m.group(1).split(",")) if p]
        print(f"{h.name}: {' '.join(m.group(0).split())}")
        print(f"parameters: {len(params)}; last two: {params[-2:]}")
