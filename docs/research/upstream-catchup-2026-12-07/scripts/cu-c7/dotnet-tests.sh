#!/usr/bin/env bash
# 2026-12-07 (CU-C7). usage: dotnet-tests.sh <label> [filter]   in the arm64 container, on /workspaces/wt/CU-C7.
# For the TDD steps: an unstripped epdf-viewer-host release build and generate-bindings.sh (as
# dotnet.sh), upstream's route helper (platforms/android/tests/signature-routes.mjs) on a loopback
# port as EMBEDPDF_SIGNATURE_ROUTES, then EmbedPDF.Viewer.Tests limited to <filter> (default: the
# signature and transport classes), one target framework after the other.
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
LABEL=$1; FILTER=${2:-FullyQualifiedName~SignatureTests|FullyQualifiedName~SignatureTransportTests}
OUT=$L/dotnet-tdd-$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"; : > "$OUT/viewer-test.log"
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; filter $FILTER; start $(date -u +%FT%TZ)" >> "$R"
cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib > "$OUT/host-build.log" 2>&1; echo "host build exit=$?" >> "$R"
bash platforms/dotnet/generate-bindings.sh > "$OUT/generate-bindings.log" 2>&1; echo "generate-bindings exit=$?" >> "$R"
coproc ROUTES { exec node platforms/android/tests/signature-routes.mjs "$W" 2>&1; }
read -r line <&"${ROUTES[0]}"; export EMBEDPDF_SIGNATURE_ROUTES="http://127.0.0.1:${line#READY }"; echo "routes $line" >> "$R"
cat <&"${ROUTES[0]}" > /dev/null &
# One framework at a time: the helper's query counter is global, and two test hosts signing
# against it at once break ACallWithoutAnAuthoritySendsNoQuery's before/after count.
for fw in net10.0 net11.0; do
  dotnet test platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj -f $fw --filter "$FILTER" >> "$OUT/viewer-test.log" 2>&1; echo "dotnet test $fw exit=$?" >> "$R"
done
exec {ROUTES[1]}>&-; kill "$ROUTES_PID" 2>/dev/null
grep -E "^(Passed|Failed)!|error CS|^\s+Failed " "$OUT/viewer-test.log" | sort -u | head -30 >> "$R"
echo "end $(date -u +%FT%TZ)" >> "$R"; echo DNDONE >> "$R"
