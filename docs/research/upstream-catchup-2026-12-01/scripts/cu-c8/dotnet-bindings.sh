#!/usr/bin/env bash
# 2026-12-01 (CU-C8 fix round 1), from ../cu-c7/dotnet-api.sh. usage: dotnet-bindings.sh <label>
# in the arm64 container, on /workspaces/wt/CU-C8: an unstripped epdf-viewer-host release build,
# generate-bindings.sh (the C# uniffi bindings with this job's records), then EmbedPDF.Viewer with
# its PublicAPI analyzer (RS0016/RS0017 are errors) and the test project. Nothing is rewritten:
# the check is that the new records need no public API change.
set -uo pipefail
LABEL=$1; source /workspaces/wt/CU-C8/docs/research/upstream-catchup-2026-12-01/scripts/cu-c8/env-c8.sh /workspaces/wt/CU-C8
OUT=$L/$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
ln -sfn "$CARGO_TARGET_DIR" "$W/target" 2>/dev/null || true
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
row host-build cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib
row generate-bindings bash platforms/dotnet/generate-bindings.sh
row viewer-build dotnet build platforms/dotnet/EmbedPDF.Viewer/EmbedPDF.Viewer.csproj
row tests-build dotnet build platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj
grep -hE "RS00(16|17)|error " "$OUT"/viewer-build.log "$OUT"/tests-build.log | sort -u | head -20 >> "$R"
grep -hE "Warning\(s\)|Error\(s\)" "$OUT"/viewer-build.log "$OUT"/tests-build.log >> "$R"
rm -f "$W/target"
echo DOTNETDONE >> "$R"
