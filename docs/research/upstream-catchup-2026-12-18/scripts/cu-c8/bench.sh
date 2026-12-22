#!/usr/bin/env bash
# CU-C8 Step 5, one at a time on a quiet container. Rust sync_bench: every mode at the merged tip,
# the off mode at b4a7ff6d73 (the 12-14 end, /workspaces/wt/CU-C8-base, its own target and the
# 4e1acb1cf library) and again at the tip; then upstream's TS sync-bench and sync-recovery-bench
# (wasm and native runtimes). Logs in /tmp/cu-c8/bench.
set -uo pipefail
L=/tmp/cu-c8/bench; mkdir -p $L; : > $L/all
export CI=true NPM_TOKEN="" TZ=UTC
rust() { # dir target lib modes log
  (cd $1 && CARGO_TARGET_DIR=$2 CARGO_BUILD_JOBS=8 PDF_RUNTIME_LIB_DIR=$3 LD_LIBRARY_PATH=$3/linux-arm64/lib \
    EPDF_SYNC_BENCH=1 EPDF_SYNC_BENCH_MODES=$4 EPDF_SYNC_ROUNDS=5 \
    cargo test --release -p epdf-engine --test sync_bench -- --nocapture --test-threads=1 > $L/$5 2>&1); echo "$5 exit=$?" >> $L/all
}
TIP=/workspaces/embed-pdf-viewer; BASE=/workspaces/wt/CU-C8-base
TIPLIB=$TIP/packages/engine/runtime/build/libpdfium; BASELIB=/workspaces/pdfium/lib-4e1acb1cf
# build both first, untimed
(cd $BASE && CARGO_TARGET_DIR=$BASE/target CARGO_BUILD_JOBS=8 PDF_RUNTIME_LIB_DIR=$BASELIB cargo test --release -p epdf-engine --test sync_bench --no-run) > $L/base-build.log 2>&1; echo "base-build exit=$?" >> $L/all
(cd $TIP && CARGO_TARGET_DIR=$TIP/target CARGO_BUILD_JOBS=8 PDF_RUNTIME_LIB_DIR=$TIPLIB cargo test --release -p epdf-engine --test sync_bench --no-run) > $L/tip-build.log 2>&1; echo "tip-build exit=$?" >> $L/all
rust $BASE $BASE/target $BASELIB off rust-base-off.log
rust $TIP $TIP/target $TIPLIB off rust-tip-off.log
rust $BASE $BASE/target $BASELIB off rust-base-off-2.log
rust $TIP $TIP/target $TIPLIB off rust-tip-off-2.log
rust $TIP $TIP/target $TIPLIB all rust-tip-all.log
cd $TIP/packages/engine/main
EPDF_SYNC_BENCH=1 EPDF_SYNC_ROUNDS=5 timeout 3000 npx vitest run test/sync-bench.test.ts > $L/ts-sync-bench.log 2>&1; echo "ts-sync-bench exit=$?" >> $L/all
for rt in wasm native; do for s in queue shared history waiting large; do
  NODE_OPTIONS=--expose-gc EPDF_RECOVERY_BENCH=$s EPDF_RUNTIME=$rt timeout 1800 npx vitest run test/sync-recovery-bench.test.ts > $L/recovery-$rt-$s.log 2>&1; echo "recovery-$rt-$s exit=$?" >> $L/all
done; done
echo BENCH DONE >> $L/all
