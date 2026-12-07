#!/usr/bin/env bash
# 2026-12-07 (CU-C7). usage: clippy.sh <label>   in the arm64 container, on /workspaces/wt/CU-C7.
# rust.sh's clippy rows on +1.100.0 in /workspaces/target-clippy, as CU-C6's table.sh: the pinned
# 1.100.1 toolchain has no clippy, so rust.sh's own clippy rows exit 1 at once.
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
export CARGO_TARGET_DIR=/workspaces/target-clippy
OUT=$L/rust-$1; mkdir -p "$OUT"; R=$OUT/clippy-summary.txt; : > "$R"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; start $(date -u +%FT%TZ)" >> "$R"
cargo +1.100.0 clippy --all-targets -p epdf-plugin-signature -p epdf-viewer-host --features epdf-plugin-signature/uniffi -- -D warnings > "$OUT/clippy.log" 2>&1; echo "clippy touched -D warnings exit=$?" >> "$R"
cargo +1.100.0 clippy --workspace --all-targets > "$OUT/clippy-workspace.log" 2>&1; echo "clippy workspace exit=$?" >> "$R"
grep -E "^(warning|error)(\[|:)" "$OUT/clippy-workspace.log" | grep -v "generated [0-9]* warning" | sort | uniq -c >> "$R"
echo "end $(date -u +%FT%TZ)" >> "$R"; echo CLIPPYDONE >> "$R"
