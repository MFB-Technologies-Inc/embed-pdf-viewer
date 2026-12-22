#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c9/slice-exports.sh, unchanged but for this line.
# CU-C8 (2026-12-07), copied from ../../../upstream-catchup-2026-12-01/scripts/cu-c8/slice-exports.sh. Run with EXPECT="" and the b1b66a3f9 slices as the old root: CU-C1 found no export added or removed.
# CU-C8 (2026-12-01), from ../../../upstream-catchup-2026-11-30/scripts/cu-c9/slice-exports.sh.
# Change: runtime 571ae44f4 to b1b66a3f9 adds one export, EPDFForm_HasFieldValuesList
# (the plan's "What the probes found"), so the expected diff is that one added
# line, named in EXPECT (default "> EPDFForm_HasFieldValuesList"). Checks each
# Apple slice: the EPDF* and FPDF* exports of each new archive against the old
# archive of the same target, read with the Rust toolchain's llvm-nm (Apple nm
# cannot read Rust bitcode). Exit 1 on any other difference.
#
#   slice-exports.sh <llvm-nm> <old staging root> <new staging root> <target>...
set -uo pipefail
NM="$1"; OLD="$2"; NEW="$3"; shift 3
status=0
syms() { "$NM" -gUj "$1" 2>/dev/null | sed 's/^_//' | grep -E '^(EPDF|FPDF)' | sort -u; }
for t in "$@"; do
  a="$OLD/$t/lib/libembedpdf.a"; b="$NEW/$t/lib/libembedpdf.a"
  d="$(diff <(syms "$a") <(syms "$b"))"
  echo "$t: old $(syms "$a" | grep -c ^EPDF) EPDF $(syms "$a" | grep -c ^FPDF) FPDF; new $(syms "$b" | grep -c ^EPDF) EPDF $(syms "$b" | grep -c ^FPDF) FPDF; diff lines $(printf '%s' "$d" | grep -c '^[<>]')"
  [[ -z "$d" ]] || echo "$d"
  [[ "$(printf '%s\n' "$d" | grep '^[<>]')" == "${EXPECT-> EPDFForm_HasFieldValuesList}" ]] || status=1
  echo "  new sha256 $(shasum -a 256 "$b" | awk '{print $1}')"
done
exit $status
