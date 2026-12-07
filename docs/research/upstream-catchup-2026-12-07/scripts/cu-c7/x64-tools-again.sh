#!/usr/bin/env bash
# 2026-12-07 (CU-C7). usage: x64-tools-again.sh <checkout> <label>   in the amd64 container.
# dotnet.sh's parity self-test and C# API coverage again for linux-x64. Both worktrees are shared
# with the arm64 container, whose rows left arm64 apphosts in EmbedPDF.Parity and
# tools/EmbedPDF.ApiDump; an amd64 `dotnet run` then can't start them ("No such file or directory").
# Their bin and obj go first. The results are added to the linux-x64 summary.
set -uo pipefail
C=$1; LABEL=$2; OUT=/workspaces/logs/CU-C7/dotnet-$LABEL-linux-x64; R=$OUT/summary.txt
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
cd "$C" || exit 2
rm -rf platforms/dotnet/EmbedPDF.Parity/bin platforms/dotnet/EmbedPDF.Parity/obj platforms/dotnet/tools/EmbedPDF.ApiDump/bin platforms/dotnet/tools/EmbedPDF.ApiDump/obj
(cd platforms/dotnet && dotnet run --project EmbedPDF.Parity -- self-test) > "$OUT/parity2.log" 2>&1
echo "parity self-test (clean x64 build) exit=$? passed=$(grep -c '"status":"passed"' "$OUT/parity2.log")" >> "$R"
python3 scripts/check-api-coverage.py --platform csharp > "$OUT/api-coverage2.log" 2>&1
echo "csharp api coverage (clean x64 build) exit=$? $(tail -1 "$OUT/api-coverage2.log")" >> "$R"; tail -2 "$R"
