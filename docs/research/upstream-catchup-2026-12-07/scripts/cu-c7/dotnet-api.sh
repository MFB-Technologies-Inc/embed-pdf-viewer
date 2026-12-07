#!/usr/bin/env bash
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/dotnet-api.sh, with this run's paths.
# 2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/dotnet-api.sh, with this run's paths.
# 2026-11-30 (CU-C8). usage: dotnet-api.sh <label>
# Builds what the .NET public API check needs in the CU-C8 worktree (an unstripped epdf-viewer-host
# release build and generate-bindings.sh, as dotnet.sh does), then builds EmbedPDF.Viewer and applies
# its RS0016 and RS0017 diagnostics to PublicAPI.Unshipped.txt with public-api.py, and builds again.
set -uo pipefail
LABEL=$1; source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
OUT=$L/$LABEL; mkdir -p "$OUT"; R=$OUT/api.all; : > "$R"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
ln -sfn "$CARGO_TARGET_DIR" "$W/target" 2>/dev/null || true
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
row host-build cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib
row generate-bindings bash platforms/dotnet/generate-bindings.sh
row build1 dotnet build platforms/dotnet/EmbedPDF.Viewer/EmbedPDF.Viewer.csproj
python3 /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/public-api.py "$OUT/build1.log" platforms/dotnet/EmbedPDF.Viewer/PublicAPI.Unshipped.txt >> "$R"
row build2 dotnet build platforms/dotnet/EmbedPDF.Viewer/EmbedPDF.Viewer.csproj
grep -E "error|warning" "$OUT/build2.log" | grep -v "0 Warning\|0 Error" | sort -u | head -20 >> "$R"
echo APIDONE >> "$R"
