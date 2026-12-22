#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/dotnet-tests.sh, unchanged but for this line.
# 2026-12-14 (CU-C8), from ../../../upstream-catchup-2026-12-07/scripts/cu-c7/dotnet-tests.sh, without
# the signature route helper. usage: dotnet-tests.sh <label> [filter]   in the dev container, on
# /workspaces/wt/CU-C8. For the TDD steps: an unstripped epdf-viewer-host release build and
# generate-bindings.sh (as dotnet.sh), then EmbedPDF.Viewer.Tests limited to <filter> (default: the
# sync tests), one target framework after the other.
set -uo pipefail
W=/workspaces/wt/CU-C8; L=/workspaces/logs/CU-C8
LABEL=$1; FILTER=${2:-FullyQualifiedName~SyncTests}
OUT=$L/dotnet-tdd-$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"; : > "$OUT/viewer-test.log"
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
export CARGO_TARGET_DIR=${T:-/workspaces/target} CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-6} CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-x64/lib
cd "$W" || exit 2
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; filter $FILTER; start $(date -u +%FT%TZ)" >> "$R"
cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib > "$OUT/host-build.log" 2>&1; echo "host build exit=$?" >> "$R"
bash platforms/dotnet/generate-bindings.sh > "$OUT/generate-bindings.log" 2>&1; echo "generate-bindings exit=$?" >> "$R"
for fw in net10.0 net11.0; do
  dotnet test platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj -f $fw --filter "$FILTER" >> "$OUT/viewer-test.log" 2>&1; echo "dotnet test $fw exit=$?" >> "$R"
done
grep -E "^(Passed|Failed)!|error [A-Z]+[0-9]+|^\s+Failed " "$OUT/viewer-test.log" | sort -u | head -40 >> "$R"
echo "end $(date -u +%FT%TZ)" >> "$R"; echo DNDONE >> "$R"
