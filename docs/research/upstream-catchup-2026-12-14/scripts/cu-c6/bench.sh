#!/usr/bin/env bash
# CU-C6 bench: Rust release at HEAD (all modes), Rust release at base (off mode), TS engine (upstream test)
L=/workspaces/logs/CU-C6/bench; mkdir -p $L
LIB=/workspaces/wt/CU-C6/packages/engine/runtime/build/libpdfium
run_rust() { # worktree target modes log
  (cd $1 && CARGO_TARGET_DIR=$2 CARGO_BUILD_JOBS=8 CARGO_INCREMENTAL=0 PDF_RUNTIME_LIB_DIR=$LIB LD_LIBRARY_PATH=$LIB/linux-x64/lib \
    EPDF_SYNC_BENCH=1 EPDF_SYNC_BENCH_MODES=$3 EPDF_SYNC_ROUNDS=5 \
    cargo test --release -p epdf-engine --test sync_bench annotation_sync_on_the_engine -- --nocapture --test-threads=1 > $L/$4 2>&1); echo "$4 exit=$?"
}
run_rust /workspaces/wt/CU-C6 /workspaces/target all rust-head.log
run_rust /workspaces/wt/CU-C6-red /workspaces/target-red off rust-base-off.log
run_rust /workspaces/wt/CU-C6 /workspaces/target off rust-head-off.log
(cd /workspaces/wt/CU-C6/packages/engine/main && EPDF_SYNC_BENCH=1 EPDF_SYNC_ROUNDS=5 timeout 3000 pnpm exec vitest run test/sync-bench.test.ts > $L/ts.log 2>&1); echo "ts exit=$?"
echo BENCH DONE
