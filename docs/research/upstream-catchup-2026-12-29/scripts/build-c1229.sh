#!/usr/bin/env bash
# CU-R (2026-12-29): copied from ../../upstream-catchup-2026-12-18/scripts/build-c1218.sh, with this run's branch,
# container, volume and archive folder.
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/build-c1214.sh, with this
# run's branch and targets, and both emsdks: wasm32 builds on 3.1.72 and wasm32-eh on 4.0.0
# (emsdk-version.sh). emsdk unpacks every release into the same third_party/emsdk/upstream, so a
# second install replaces the first: each wasm target installs and activates its own right before
# build-target.sh checks it.
# Runs inside the throwaway linux/arm64 debian:trixie container embedpdf-runtime-build-c1229 (or,
# on a toolchain failure there, the linux/amd64 embedpdf-runtime-build-c1229-amd64), with the dev
# volume embedpdf-catchup1229 at /dev-ws and its own volume at /work. Clones $BRANCH from
# /dev-ws/runtime, syncs once for linux, android and emscripten, and builds and packages each
# target in $TARGETS (default: wasm32-eh wasm32 linux-arm64 android-arm64). Archives go to
# /work/artifacts and /dev-ws/pdfium/archives-c1229. Each step logs to $LOGDIR/<step>.log and
# appends rc/secs to $LOGDIR/status; a step that passed is skipped on a rerun. Smoke builds, not
# for release.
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
echo "host: $(uname -m)" | tee -a "$L/status"
step apt bash -c 'apt-get update && apt-get install -y --no-install-recommends git python3 curl ca-certificates xz-utils bzip2 lsb-release file pkg-config tar patch sudo procps rsync unzip binutils'
step depot-tools bash -c '[[ -d /work/depot_tools ]] || git clone --depth 1 https://chromium.googlesource.com/chromium/tools/depot_tools.git /work/depot_tools'
export PATH="/work/depot_tools:$PATH" DEPOT_TOOLS_UPDATE=0
git config --global --add safe.directory '*'
step depot-tools-bootstrap /work/depot_tools/ensure_bootstrap
export BRANCH="${BRANCH:-catchup/2026-12-29-runtime}"
step clone bash -c '
  set -e
  [[ -d /work/runtime/.git ]] || git clone -q --no-local -b "$BRANCH" /dev-ws/runtime /work/runtime
  git -C /work/runtime rev-parse HEAD'
cd /work/runtime
export PDF_RUNTIME_TARGET_OS_LIST="linux android emscripten"
step sync scripts/embedpdf-runtime/ensure-deps.sh
step emsdk-clone bash -c '[[ -x third_party/emsdk/emsdk ]] || git clone https://github.com/emscripten-core/emsdk.git third_party/emsdk'
for t in ${TARGETS:-wasm32-eh wasm32 linux-arm64 android-arm64}; do
  if [[ $t == wasm32* ]]; then
    v=$(scripts/embedpdf-runtime/emsdk-version.sh "$t")
    # Always run, so the emsdk in third_party/emsdk is this target's.
    sed -i "/^emsdk-$t rc=/d" "$L/status" 2>/dev/null
    step "emsdk-$t" bash -c "third_party/emsdk/emsdk install $v && third_party/emsdk/emsdk activate $v"
    P="/work/runtime/third_party/emsdk/upstream/emscripten:/work/runtime/third_party/emsdk/upstream/bin:$PATH"
  else
    P="$PATH"
  fi
  step "build-$t" env PATH="$P" scripts/embedpdf-runtime/build-target.sh "$t"
  step "gn-args-$t" bash -c "gn args out/embedpdf-runtime/$t --list --short | grep -E '^(pdf_enable_rust_png|pdf_enable_rust_bmp|pdf_enable_rust_jpeg|enable_rust|enable_rust_cxx|android_ndk_api_level|use_custom_libcxx|use_clang_modules|pdf_is_complete_lib|ios_deployment_target) '"
  step "package-$t" env PDF_RUNTIME_ARTIFACT_DIR=/work/artifacts scripts/embedpdf-runtime/package-target.sh "$t"
done
mkdir -p /dev-ws/pdfium/archives-c1229
cp /work/artifacts/*.tar.gz /dev-ws/pdfium/archives-c1229/
(cd /work/artifacts && sha256sum ./*.tar.gz | tee SHA256SUMS)
echo ALL DONE
