#!/usr/bin/env bash
# CU-C1 (2026-12-14), from 2026-12-07's build-wasm32-eh.sh and slices/slices.sh. Runs inside the
# throwaway linux/amd64 debian:trixie container embedpdf-runtime-build-c1214, with the dev volume
# embedpdf-catchup1214 at /dev-ws and its own volume at /work. Clones catchup/2026-12-14-runtime from
# /dev-ws/runtime, syncs once for linux, android and emscripten, and builds and packages each target
# in $TARGETS (default: wasm32-eh linux-x64 android-arm64). Archives go to /work/artifacts and
# /dev-ws/pdfium/archives. Each step logs to $LOGDIR/<step>.log and appends rc/secs to
# $LOGDIR/status; a step that passed is skipped on a rerun. Smoke builds, not for release.
set -uo pipefail
export DEBIAN_FRONTEND=noninteractive
L=${LOGDIR:-/work/logs}
mkdir -p "$L" /work/artifacts
step() {
  local name="$1"; shift
  if grep -q "^$name rc=0" "$L/status" 2>/dev/null; then echo "skip $name"; return 0; fi
  local t0=$SECONDS
  "$@" > "$L/$name.log" 2>&1
  local rc=$?
  echo "$name rc=$rc secs=$((SECONDS - t0))" | tee -a "$L/status"
  [[ $rc -eq 0 ]] || { echo "STEP FAILED: $name"; exit $rc; }
}
step apt bash -c 'apt-get update && apt-get install -y --no-install-recommends git python3 curl ca-certificates xz-utils bzip2 lsb-release file pkg-config tar patch sudo procps rsync unzip binutils'
step depot-tools bash -c '[[ -d /work/depot_tools ]] || git clone --depth 1 https://chromium.googlesource.com/chromium/tools/depot_tools.git /work/depot_tools'
export PATH="/work/depot_tools:$PATH" DEPOT_TOOLS_UPDATE=0
git config --global --add safe.directory '*'
step depot-tools-bootstrap /work/depot_tools/ensure_bootstrap
export BRANCH="${BRANCH:-catchup/2026-12-14-runtime}"
step clone bash -c '
  set -e
  [[ -d /work/runtime/.git ]] || git clone -q --no-local -b "$BRANCH" /dev-ws/runtime /work/runtime
  git -C /work/runtime rev-parse HEAD'
cd /work/runtime
export PDF_RUNTIME_TARGET_OS_LIST="linux android emscripten"
step sync scripts/embedpdf-runtime/ensure-deps.sh
step emsdk-4.0.0 bash -c '
  set -e
  [[ -x third_party/emsdk/emsdk ]] || git clone https://github.com/emscripten-core/emsdk.git third_party/emsdk
  third_party/emsdk/emsdk install 4.0.0
  third_party/emsdk/emsdk activate 4.0.0'
for t in ${TARGETS:-wasm32-eh linux-x64 android-arm64}; do
  if [[ $t == wasm32* ]]; then
    P="/work/runtime/third_party/emsdk/upstream/emscripten:/work/runtime/third_party/emsdk/upstream/bin:$PATH"
  else
    P="$PATH"
  fi
  step "build-$t" env PATH="$P" scripts/embedpdf-runtime/build-target.sh "$t"
  step "gn-args-$t" bash -c "gn args out/embedpdf-runtime/$t --list --short | grep -E '^(pdf_enable_rust_png|pdf_enable_rust_bmp|enable_rust|enable_rust_cxx|android_ndk_api_level|use_custom_libcxx|use_clang_modules|pdf_is_complete_lib|ios_deployment_target) '"
  step "package-$t" env PDF_RUNTIME_ARTIFACT_DIR=/work/artifacts scripts/embedpdf-runtime/package-target.sh "$t"
done
mkdir -p /dev-ws/pdfium/archives
cp /work/artifacts/*.tar.gz /dev-ws/pdfium/archives/
(cd /work/artifacts && sha256sum ./*.tar.gz | tee SHA256SUMS)
echo ALL DONE
