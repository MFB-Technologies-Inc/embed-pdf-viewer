#!/usr/bin/env bash
# CU-C2 (2026-11-30) driver, 2026-11-27b's with a workspace build first: prep-extra, then
# CU-C2 (2026-12-01): copied from 2026-11-30 scripts/run-suites.sh, baseline moved to 8981b9b5d.
# `cargo build --workspace --locked` at the merge, then suite.sh at the merge (target
# /workspaces/target) and at the baseline 8981b9b5d (target /workspaces/target-base), one after
# the other.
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
