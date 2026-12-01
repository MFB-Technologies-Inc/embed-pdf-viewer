#!/usr/bin/env bash
# CU-C9c-kd (2026-11-30), new. usage: repeat.sh <runs> <test name> <framework>
# Runs one EmbedPDF.Viewer.Tests case <runs> times in CU-C9b's worktree, on the build dotnet.sh left
# (linux-arm64, /workspaces/target), and counts the outcomes into /workspaces/logs/CU-C9c-kd/repeat/.
set -uo pipefail
N=$1; T=$2; F=$3; W=/workspaces/wt/CU-C9b; O=/workspaces/logs/CU-C9c-kd/repeat; mkdir -p "$O"; R=$O/$T-$F.txt; : > "$R"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1 PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-arm64/lib
cd "$W" || exit 2
for i in $(seq 1 "$N"); do
  dotnet test platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj --no-build -f "$F" --filter "FullyQualifiedName~$T" > "$O/run-$T-$F-$i.log" 2>&1
  echo "run $i exit=$?" >> "$R"
done
echo "passed $(grep -c 'exit=0' "$R") of $N" >> "$R"; tail -1 "$R"
