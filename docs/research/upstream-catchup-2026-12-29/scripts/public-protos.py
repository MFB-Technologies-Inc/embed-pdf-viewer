#!/usr/bin/env python3
# CU-R (2026-12-29): copied from ../../upstream-catchup-2026-12-18/scripts/public-protos.py, unchanged but for this line.
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/public-protos.py, unchanged but for this line.
# CU-C1 (2026-12-14): 2026-12-07's, unchanged but for this line.
# CU-C1 (2026-12-07): 2026-12-01's, unchanged but for this line.
# CU-C1 (2026-12-01), new: the exported prototypes of public/*.h at two commits of the
# runtime clone (run from its root), and which were added, removed or changed. A name diff
# (runtime-verify.sh, lib-exports.sh) misses a changed parameter list.
# usage: public-protos.py <old-commit> <new-commit>
import re, subprocess, sys

def protos(rev):
    files = subprocess.run(["git", "ls-tree", "--name-only", rev, "public/"],
                           check=True, capture_output=True, text=True).stdout.split()
    out = {}
    for f in files:
        if not f.endswith(".h"):
            continue
        src = subprocess.run(["git", "show", f"{rev}:{f}"], check=True,
                             capture_output=True, text=True).stdout
        src = re.sub(r"/\*.*?\*/", " ", src, flags=re.S)
        src = re.sub(r"//[^\n]*", " ", src)
        for m in re.finditer(r"FPDF_EXPORT\b[^;{]*?;", src, flags=re.S):
            decl = " ".join(m.group(0).split())
            name = re.search(r"(\w+)\s*\(", decl)
            if name:
                out[name.group(1)] = (f, decl)
    return out

old, new = protos(sys.argv[1]), protos(sys.argv[2])
print(f"  prototypes: {len(old)} -> {len(new)}")
for n in sorted(new.keys() - old.keys()):
    print(f"  added   {new[n][0]}: {new[n][1]}")
for n in sorted(old.keys() - new.keys()):
    print(f"  removed {old[n][0]}: {old[n][1]}")
for n in sorted(old.keys() & new.keys()):
    if old[n][1] != new[n][1]:
        print(f"  changed {new[n][0]}:\n    old {old[n][1]}\n    new {new[n][1]}")
