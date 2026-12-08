#!/usr/bin/env bash
# CU-FX (2026-12-07). usage: framework.sh <checkout> <log dir>   on the Mac host.
# CU-C8's framework build: build-xcframework.sh over the runtime 15ef16e5f slices CU-C8 staged
# (LIB_ROOT, the fork tree's out/embedpdf-runtime-staging under PERF_WORK_DIR), Rust 1.100.0's
# llvm-nm, then package-engine-framework.sh. PERF_WORK_DIR is the viewer repo's perf-compare/.work.
set -uo pipefail
C=$(cd "$1" && pwd); LOGS=$2; mkdir -p "$LOGS"
WORK=${PERF_WORK_DIR:?set PERF_WORK_DIR to the viewer repo perf-compare/.work}
SHA=$(git -C "$C" ls-tree HEAD packages/engine/runtime/runtime-src | awk '{print $3}')
export LIB_ROOT=$WORK/fork/$SHA/runtime-src/out/embedpdf-runtime-staging
export EMBEDPDF_NM=$(ls "$HOME"/.rustup/toolchains/1.100.0-*/lib/rustlib/*/bin/llvm-nm | head -1)
export CARGO_BUILD_JOBS=8
cd "$C"
T0=$SECONDS
bash platforms/apple/build-xcframework.sh > "$LOGS/build-xcframework.log" 2>&1; B=$?
echo "build-xcframework exit=$B secs=$((SECONDS - T0))"
[[ $B == 0 ]] || exit $B
bash platforms/apple/package-engine-framework.sh > "$LOGS/package.log" 2>&1; P=$?
echo "package exit=$P; $(tail -1 "$LOGS/package.log")"
grep -c "native graph verified" "$LOGS/build-xcframework.log"
exit $P
