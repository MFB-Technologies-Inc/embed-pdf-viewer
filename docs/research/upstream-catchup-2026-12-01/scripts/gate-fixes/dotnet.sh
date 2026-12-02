#!/usr/bin/env bash
# 2026-12-01 (gate fixes), from ../cu-c8/dotnet-bindings.sh and ../cu-c7/dotnet-api.sh.
# usage: dotnet.sh <label> [rows]   in the arm64 container, on /workspaces/wt/CU-C8.
# Rows: host (an unstripped epdf-viewer-host release build and generate-bindings.sh), api (build
# EmbedPDF.Viewer, apply its RS0016/RS0017 diagnostics to PublicAPI.Unshipped.txt with
# ../cu-c7/public-api.py, build again), build (EmbedPDF.Viewer with its PublicAPI analyzer, and the
# test project), test (EmbedPDF.Viewer.Tests on net10.0 and net11.0, linux-arm64), coverage (the C#
# API coverage check and its unit tests). Each row's exit code goes to <logs>/<label>/summary.txt.
set -uo pipefail
LABEL=$1; ROWS="${2:-host build test coverage}"
source /workspaces/wt/CU-C8/docs/research/upstream-catchup-2026-12-01/scripts/cu-c8/env-c8.sh /workspaces/wt/CU-C8
OUT=/workspaces/logs/gate-fixes/dotnet-$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
ln -sfn "$CARGO_TARGET_DIR" "$W/target" 2>/dev/null || true
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; rows: $ROWS; start $(date -u +%FT%TZ)" >> "$R"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
V=platforms/dotnet/EmbedPDF.Viewer/EmbedPDF.Viewer.csproj
T=platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj
for r in $ROWS; do case $r in
  host)
    row host-build cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib
    row generate-bindings bash platforms/dotnet/generate-bindings.sh ;;
  api)
    row api-build1 dotnet build $V
    python3 /workspaces/wt/CU-C8/docs/research/upstream-catchup-2026-12-01/scripts/cu-c7/public-api.py "$OUT/api-build1.log" platforms/dotnet/EmbedPDF.Viewer/PublicAPI.Unshipped.txt >> "$R"
    row api-build2 dotnet build $V ;;
  build)
    row viewer-build dotnet build $V
    row tests-build dotnet build $T
    grep -hE "Warning\(s\)|Error\(s\)" "$OUT"/viewer-build.log "$OUT"/tests-build.log >> "$R" ;;
  test)
    row viewer-test dotnet test $T ${TEST_FILTER:+--filter "$TEST_FILTER"}
    grep -E "^(Passed|Failed)!" "$OUT/viewer-test.log" | tail -4 >> "$R" ;;
  coverage)
    row coverage python3 scripts/check-api-coverage.py --platform csharp; tail -1 "$OUT/coverage.log" >> "$R"
    row coverage-unittest python3 -m unittest scripts/test_check_api_coverage.py; tail -1 "$OUT/coverage-unittest.log" >> "$R" ;;
esac; done
rm -f "$W/target"
echo "end $(date -u +%FT%TZ)" >> "$R"; echo DOTNETDONE >> "$R"
