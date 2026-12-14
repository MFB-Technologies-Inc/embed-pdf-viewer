#!/usr/bin/env bash
# CU-C2 (2026-12-14): 2026-12-07 scripts/run-suites.sh for the merge at /workspaces/wt/CU-C2 only,
# with prep.sh first. No baseline run: CU-C0 built 237155ff0f, and failing TS packages are rerun at
# the baseline by hand. suite.sh runs without its cargo part, since `cargo build --workspace` is
# expected to stop at crates/pdfium/src/capture.rs until CU-C4.
L=/workspaces/logs/CU-C2
W=/workspaces/wt/CU-C2
export PATH="/workspaces/bin:$PATH"
WASM32_EH_PIN=/workspaces/wasm32-eh-pin-97f36fbb2.json CARGO_TARGET_DIR=/workspaces/target \
  bash /workspaces/scripts/prep.sh $W > $L/prep-head.log 2>&1; echo "exit=$?" >> $L/prep-head.log
CARGO_TARGET_DIR=/workspaces/target bash /workspaces/scripts/prep-extra.sh $W > $L/prep-extra-head.log 2>&1
(cd $W && CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium \
  cargo build --workspace --locked > $L/cargo-build.log 2>&1; echo "exit=$?" >> $L/cargo-build.log)
CARGO_TARGET_DIR=/workspaces/target bash /workspaces/scripts/suite.sh $W $L/head engconf plugconf ts > $L/suite-head.log 2>&1
echo ALL SUITES DONE
