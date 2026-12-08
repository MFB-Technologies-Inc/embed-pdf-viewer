#!/usr/bin/env bash
# CU-FX (2026-12-07, fix wave 2). Run on the Mac host. usage: rows.sh <step>...
# The container rows at the head, one heavy-build each: rust (workspace tests, fmt and clippy on
# the touched crates, workspace clippy), browser (core-wasm vitest, test:gc and typecheck on a
# fresh epdf-web build, then the epdf-web wasm tests), dotnet (EmbedPDF.Viewer.Tests on both
# frameworks, without the routes, as CU-C7's rows), kotlin (the JVM row of ../cu-c7/kotlin.sh in
# the amd64 container). Logs in /workspaces/logs/CU-FX/rows-<step>/.
set -u
HB=${EMBEDPDF_SCRATCH:?set EMBEDPDF_SCRATCH to the host scratch directory that holds heavy-build.sh}/heavy-build.sh
P=/workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts
arm() { docker exec -u node embed-pdf-catchup1207 bash -c "$1"; }
x64() { docker exec -u node -e PATH=/workspaces/tools/dotnet-x64:/opt/binaryen/bin:/home/node/.cargo/bin:/home/node/.npm-global/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin -e DOTNET_ROOT=/workspaces/tools/dotnet-x64 cu-c7-x64-1207 bash -c "$1"; }
export -f arm x64
for s in "$@"; do case $s in
  rust) $HB CU-FX-rust -- bash -c 'arm "$1"' _ "bash $P/cu-fx/rows-in.sh rust" ;;
  browser) $HB CU-FX-browser -- bash -c 'arm "$1"' _ "bash $P/cu-fx/rows-in.sh browser" ;;
  dotnet) $HB CU-FX-dotnet -- bash -c 'arm "$1"' _ "bash $P/cu-fx/with-target.sh /workspaces/target bash $P/cu-fx/rows-in.sh dotnet" ;;
  kotlin) $HB CU-FX-kotlin -- bash -c 'x64 "$1"' _ "bash $P/cu-c7/kotlin.sh /workspaces/wt/CU-C7 fx-head jvm" ;;
esac; echo "rows: $s exit=$? $(date '+%T')"; done
