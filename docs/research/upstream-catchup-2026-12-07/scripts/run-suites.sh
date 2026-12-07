#!/usr/bin/env bash
# CU-C2 (2026-12-07): 2026-12-01 scripts/run-suites.sh with the merge at /workspaces/wt/CU-C2 and
# the baseline moved to 30d1e2535 (plugins). Kept as the record of the order: prep-extra on both
# checkouts, `cargo build --workspace --locked` at the merge, then suite.sh at the merge (target
# /workspaces/target) and at the baseline (target /workspaces/target-base), one after the other.
L=/workspaces/logs/CU-C2
export PATH="/workspaces/bin:$PATH"
CARGO_TARGET_DIR=/workspaces/target bash /workspaces/scripts/prep-extra.sh /workspaces/wt/CU-C2 > $L/prep-extra-head.log 2>&1
CARGO_TARGET_DIR=/workspaces/target-base bash /workspaces/scripts/prep-extra.sh /workspaces/wt/base > $L/prep-extra-base.log 2>&1
(cd /workspaces/wt/CU-C2 && CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
  PDF_RUNTIME_LIB_DIR=/workspaces/wt/CU-C2/packages/engine/runtime/build/libpdfium \
  cargo build --workspace --locked > $L/cargo-build.log 2>&1; echo "exit=$?" >> $L/cargo-build.log)
CARGO_TARGET_DIR=/workspaces/target bash /workspaces/scripts/suite.sh /workspaces/wt/CU-C2 $L/head > $L/suite-head.log 2>&1
CARGO_TARGET_DIR=/workspaces/target-base bash /workspaces/scripts/suite.sh /workspaces/wt/base $L/base > $L/suite-base.log 2>&1
echo ALL SUITES DONE
