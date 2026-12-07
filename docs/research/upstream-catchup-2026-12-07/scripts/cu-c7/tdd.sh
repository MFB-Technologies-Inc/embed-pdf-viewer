#!/usr/bin/env bash
# 2026-12-07 (CU-C7). usage: tdd.sh <label> [test filter...]   in the arm64 container, on /workspaces/wt/CU-C7.
# The Rust TDD steps: the signature plugin's ffi tests (uniffi) and epdf-viewer-host's viewer_host
# tests, each filtered to the names given (all when none), with the result lines kept.
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
LABEL=$1; shift; F=("$@")
OUT=$L/tdd-$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; filters: ${F[*]:-none}; start $(date -u +%FT%TZ)" >> "$R"
cargo test --no-fail-fast -p epdf-plugin-signature --features uniffi --test ffi -- "${F[@]}" > "$OUT/ffi.log" 2>&1; echo "ffi exit=$?" >> "$R"
grep -E "^test result:|^error(\[|:)|panicked|FAILED|^test .* \.\.\. " "$OUT/ffi.log" | head -40 >> "$R"
cargo test --no-fail-fast -p epdf-viewer-host --test viewer_host -- "${F[@]}" > "$OUT/viewer-host.log" 2>&1; echo "viewer_host exit=$?" >> "$R"
grep -E "^test result:|^error(\[|:)|panicked|FAILED|^test .* \.\.\. " "$OUT/viewer-host.log" | head -40 >> "$R"
echo "end $(date -u +%FT%TZ)" >> "$R"; echo TDDDONE >> "$R"
