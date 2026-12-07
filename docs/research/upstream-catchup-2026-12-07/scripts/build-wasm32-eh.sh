#!/usr/bin/env bash
# CU-C1 (2026-12-07), from 2026-12-01's with this run's branch and upstream tag only.
# CU-C1 (2026-12-01), from 2026-11-30 with this run's branch and tag, and LOGDIR so a second run
# (BRANCH=<commit>, the baseline) keeps its own logs. Runs inside the linux/amd64 build container.
# Builds the fork's wasm32-eh PDFium from the runtime bundle at /work/in/runtime.bundle (branch $BRANCH).
# Each step logs to $LOGDIR/<step>.log (default /work/logs) and writes <step>.done with rc/secs.
set -uo pipefail
export DEBIAN_FRONTEND=noninteractive
L=${LOGDIR:-/work/logs}
mkdir -p $L /work/artifacts
date -u +%FT%TZ > $L/.start
step() {
  local name="$1"; shift
  local t0=$SECONDS
  "$@" > "$L/$name.log" 2>&1
  local rc=$?
  echo "$name rc=$rc secs=$((SECONDS - t0))" | tee "$L/$name.done"
  [[ $rc -eq 0 ]] || { echo "STEP FAILED: $name"; exit $rc; }
}

step apt bash -c 'apt-get update && apt-get install -y --no-install-recommends git python3 curl ca-certificates xz-utils bzip2 lsb-release file pkg-config tar patch'
step depot-tools bash -c '[[ -d /work/depot_tools ]] || git clone --depth 1 https://chromium.googlesource.com/chromium/tools/depot_tools.git /work/depot_tools'
export PATH="/work/depot_tools:$PATH" DEPOT_TOOLS_UPDATE=0
git config --global --add safe.directory '*'
step depot-tools-bootstrap /work/depot_tools/ensure_bootstrap

# The bundle holds only the merge commit: its parents come from GitHub (the
# fork branch and the upstream release tag named by FORK_BRANCH/UPSTREAM_TAG).
export BRANCH="${BRANCH:-catchup/2026-12-07-runtime}"
export FORK_BRANCH="${FORK_BRANCH:-research/multi-platform-rust-core}"
export UPSTREAM_TAG="${UPSTREAM_TAG:-runtime-d70edea379fbd6e40cd4748d0ee7029e72bbe00e}"
step clone bash -c '
  set -e
  [[ -d /work/runtime/.git ]] || git clone --filter=blob:none --branch "$FORK_BRANCH" https://github.com/MFB-Technologies-Inc/embed-pdf-runtime.git /work/runtime
  cd /work/runtime
  git remote get-url upstream >/dev/null 2>&1 || git remote add upstream https://github.com/embedpdf/runtime.git
  git fetch --filter=blob:none upstream "refs/tags/$UPSTREAM_TAG:refs/tags/$UPSTREAM_TAG"
  git rev-parse -q --verify "$BRANCH" >/dev/null || git fetch /work/in/runtime.bundle "$BRANCH:$BRANCH"
  git checkout "$BRANCH"
  git rev-parse HEAD'

cd /work/runtime
step sync env PDF_RUNTIME_TARGET_OS_LIST=emscripten scripts/embedpdf-runtime/ensure-deps.sh
step emsdk-4.0.0 bash -c '
  set -e
  [[ -x third_party/emsdk/emsdk ]] || git clone https://github.com/emscripten-core/emsdk.git third_party/emsdk
  third_party/emsdk/emsdk install 4.0.0
  third_party/emsdk/emsdk activate 4.0.0'
export PATH="/work/runtime/third_party/emsdk/upstream/emscripten:/work/runtime/third_party/emsdk/upstream/bin:$PATH"
step wasm32-eh env PDF_RUNTIME_TARGET_OS_LIST=emscripten scripts/embedpdf-runtime/build-target.sh wasm32-eh
step package env PDF_RUNTIME_ARTIFACT_DIR=/work/artifacts scripts/embedpdf-runtime/package-target.sh wasm32-eh
(cd /work/artifacts && sha256sum ./*.tar.gz > SHA256SUMS && cat SHA256SUMS)
echo ALL DONE
