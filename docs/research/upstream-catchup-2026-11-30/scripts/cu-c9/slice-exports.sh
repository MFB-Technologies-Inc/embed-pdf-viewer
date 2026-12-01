#!/usr/bin/env bash
# CU-C9 (2026-11-30): CU-C1 found no export change between runtime 9472117ed and
# 571ae44f4. This checks the same in each Apple slice: the EPDF* and FPDF*
# exports of each new archive against the old archive of the same target, read
# with the Rust toolchain's llvm-nm (Apple nm cannot read Rust bitcode). Exit 1
# on any difference.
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
  [[ -z "$d" ]] || { echo "$d"; status=1; }
  echo "  new sha256 $(shasum -a 256 "$b" | awk '{print $1}')"
done
exit $status
