#!/usr/bin/env bash
# CU-FX (2026-12-07). usage: rows-in.sh <rust|browser|dotnet>   in the arm64 container (rows.sh).
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-fx/env.sh
OUT=$L/rows-$1; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; start $(date -u +%FT%TZ)" >> "$R"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
count() { grep -E "^test result:" "$OUT/$1.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "  '"$1"': passed=" p " failed=" f " ignored=" i " binaries=" NR}' >> "$R"; }
CRATES=(-p epdf-engine -p epdf-viewer-host -p epdf-web)
case $1 in
  rust)
    row fmt cargo +1.100.0 fmt --check "${CRATES[@]}"
    row workspace cargo test --workspace --no-fail-fast; count workspace
    grep -E "^test .* FAILED$" "$OUT/workspace.log" | head -20 >> "$R"
    row clippy env CARGO_TARGET_DIR=/workspaces/target-clippy cargo +1.100.0 clippy --all-targets -p epdf-engine -p epdf-viewer-host -- -D warnings
    row clippy-web env CARGO_TARGET_DIR=/workspaces/target-clippy CARGO_BUILD_JOBS=4 cargo +1.100.0 clippy --target wasm32-unknown-unknown --all-targets -p epdf-web -- -D warnings
    row clippy-workspace env CARGO_TARGET_DIR=/workspaces/target-clippy cargo +1.100.0 clippy --workspace --all-targets
    grep -E "^(warning|error)(\[|:)" "$OUT/clippy-workspace.log" | grep -v "generated [0-9]* warning" | sort | uniq -c >> "$R" ;;
  browser)
    S=/workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-fx
    bash $S/corewasm.sh rows-browser-vitest build >> "$R" 2>&1
    (cd packages/core-wasm && row gc npx vitest run -c vitest.gc.config.ts); sed 's/\x1b\[[0-9;]*m//g' "$OUT/gc.log" | grep -E "^ +(Tests|Test Files) " >> "$R"
    (cd packages/core-wasm && row typecheck pnpm run typecheck)
    row epdf-web env CARGO_BUILD_JOBS=4 CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'
    grep -E "^test result:" "$OUT/epdf-web.log" | awk '{p+=$4; f+=$6} END {print "  epdf-web: passed=" p " failed=" f " binaries=" NR}' >> "$R" ;;
  dotnet)
    export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1
    row host-build cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib
    row generate-bindings bash platforms/dotnet/generate-bindings.sh
    row viewer-test env -u EMBEDPDF_SIGNATURE_ROUTES dotnet test platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj
    grep -E "^(Passed|Failed)!" "$OUT/viewer-test.log" >> "$R" ;;
esac
echo "end $(date -u +%FT%TZ)" >> "$R"; echo ROWSDONE >> "$R"
