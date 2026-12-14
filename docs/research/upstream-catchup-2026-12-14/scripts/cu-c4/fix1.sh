#!/usr/bin/env bash
# CU-C4 (2026-12-14) fix round 1, new. usage: fix1.sh <label>  at /workspaces/wt/CU-C4: the covering
# tests (undo_popups, the changes unit tests, annotation_attribution, one_create, undo_peers),
# then clippy -D warnings and cargo fmt --check for epdf-engine. Logs in /workspaces/logs/CU-C4/<label>-*.log.
set -uo pipefail
S=$(cd "$(dirname "$0")" && pwd); L=$1
bash $S/ct.sh $L-tests test -p epdf-engine --no-fail-fast --lib --test undo_popups --test annotation_attribution --test one_create --test undo_peers -- --test-threads=4
cd /workspaces/wt/CU-C4
export CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 PDF_RUNTIME_LIB_DIR=/workspaces/wt/CU-C4/packages/engine/runtime/build/libpdfium
cargo clippy -p epdf-engine --all-targets -- -D warnings > /workspaces/logs/CU-C4/$L-clippy.log 2>&1; echo "clippy exit=$?"
cargo fmt -p epdf-engine --check > /workspaces/logs/CU-C4/$L-fmt.log 2>&1; echo "fmt exit=$?"
