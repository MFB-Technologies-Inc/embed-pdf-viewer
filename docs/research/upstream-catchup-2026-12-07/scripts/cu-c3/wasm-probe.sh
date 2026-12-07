#!/usr/bin/env bash
# CU-C3 (2026-12-07), new: R7's wasm rows (wasm.sh with the 15ef16e5f pin, its wasm32-eh library put
# in the checkout first), then the #1212 digest probe (digest-probe.rs, copied in for one run and
# removed).
set -uo pipefail
W=$1; L=/workspaces/logs/CU-C3; S=$(dirname "$0"); PIN=/workspaces/wasm32-eh-pin-15ef16e5f.json
cd $W
PDF_RUNTIME_BUILD_FILE=$PIN bash packages/engine/runtime/scripts/fetch-libpdfium.sh wasm32-eh > $L/fetch-wasm32-eh.log 2>&1; echo "fetch wasm32-eh exit=$?"
cat packages/engine/runtime/build/libpdfium/wasm32-eh/BUILD-METADATA.json | grep '"sha"'
bash $S/wasm.sh $W wasm $PIN; echo "wasm.sh exit=$?"
export CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
cp $S/digest-probe.rs crates/epdf-engine/tests/zz_cu_c3_digest_probe.rs
cargo test -p epdf-engine --test zz_cu_c3_digest_probe -- --nocapture > $L/digest-probe.log 2>&1; echo "probe exit=$?"
rm -f crates/epdf-engine/tests/zz_cu_c3_digest_probe.rs
git status --short
echo WASMPROBE DONE
