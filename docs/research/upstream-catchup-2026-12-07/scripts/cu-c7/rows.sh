#!/usr/bin/env bash
# 2026-12-07 (CU-C7). Run on the Mac host. usage: rows.sh <step>...
# The container rows, one heavy-build each, in order: rust (head), browser (head), dnarm-head,
# dnarm-base, kt-head, kt-base, dnx64-head, dnx64-base. Head is /workspaces/wt/CU-C7, base
# /workspaces/wt/base (30d1e2535). arm64 rows in embed-pdf-catchup1207 (target /workspaces/target,
# base /workspaces/target-base), amd64 rows in cu-c7-x64-1207 (target /workspaces/target-x64, base
# /workspaces/target-x64-base) with .NET SDK 11.0.100 and runtime 10.0.15 from /workspaces/tools.
set -u
# EMBEDPDF_SCRATCH is the host scratch directory that holds heavy-build.sh.
HB=${EMBEDPDF_SCRATCH:?set EMBEDPDF_SCRATCH to the host scratch directory that holds heavy-build.sh}/heavy-build.sh
P=/workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7
A=/workspaces/pdfium/archives
arm() { docker exec -u node embed-pdf-catchup1207 bash -c "$1"; }
x64() { docker exec -u node -e PATH=/workspaces/tools/dotnet-x64:/opt/binaryen/bin:/home/node/.cargo/bin:/home/node/.npm-global/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin -e DOTNET_ROOT=/workspaces/tools/dotnet-x64 cu-c7-x64-1207 bash -c "$1"; }
export -f arm x64
# heavy-build.sh runs its command directly, so each row goes through bash -c, which sees the exported functions.
for s in "$@"; do case $s in
  rust) $HB CU-C7-rust -- bash -c 'arm "$1"' _ "bash $P/rust.sh head" ;;
  clippy) $HB CU-C7-clippy -- bash -c 'arm "$1"' _ "bash $P/clippy.sh head" ;;
  browser) $HB CU-C7-browser -- bash -c 'arm "$1"' _ "bash $P/browser.sh head 'vitest gc typecheck epdf-web'" ;;
  dnarm-head) $HB CU-C7-dnarm-head -- bash -c 'arm "$1"' _ "bash $P/dotnet.sh /workspaces/wt/CU-C7 head linux-arm64 $A/libembedpdf-runtime-linux-arm64-d70edea37.tar.gz" ;;
  dnarm-base) $HB CU-C7-dnarm-base -- bash -c 'arm "$1"' _ "CARGO_TARGET_DIR=/workspaces/target-base bash $P/dotnet.sh /workspaces/wt/base base linux-arm64 $A/libembedpdf-runtime-linux-arm64-42f70f654.tar.gz" ;;
  kt-head) $HB CU-C7-kt-head -- bash -c 'x64 "$1"' _ "bash $P/kotlin.sh /workspaces/wt/CU-C7 head 'coverage context jvm apidump api aar'" ;;
  kt-base) $HB CU-C7-kt-base -- bash -c 'x64 "$1"' _ "T=/workspaces/target-x64-base bash $P/kotlin.sh /workspaces/wt/base base 'coverage context jvm api aar'" ;;
  dnx64-head) $HB CU-C7-dnx64-head -- bash -c 'x64 "$1"' _ "CARGO_TARGET_DIR=/workspaces/target-x64 LIBPDFIUM=/workspaces/wt/CU-C7/packages/engine/runtime/build/libpdfium bash $P/dotnet.sh /workspaces/wt/CU-C7 head linux-x64 $A/libembedpdf-runtime-linux-x64-d70edea37.tar.gz" ;;
  dnx64-base) $HB CU-C7-dnx64-base -- bash -c 'x64 "$1"' _ "CARGO_TARGET_DIR=/workspaces/target-x64-base LIBPDFIUM=/workspaces/wt/base/packages/engine/runtime/build/libpdfium bash $P/dotnet.sh /workspaces/wt/base base linux-x64 $A/libembedpdf-runtime-linux-x64-42f70f654.tar.gz" ;;
esac; echo "rows: $s exit=$? $(date '+%T')"; done
