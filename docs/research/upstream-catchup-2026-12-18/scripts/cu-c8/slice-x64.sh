#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/slice-x64.sh, unchanged but for this line.
# CU-C8 (2026-12-14), from ../build-c1214.sh and 2026-12-07's cu-c7/slices/. Run on the Mac host.
# usage: EMBEDPDF_RUNTIME_REPO=... slice-x64.sh
# Builds the android-x64 fork slice CU-C1 left out, at 84c80b866 (CU-C1's commit; the tree's pin
# 97f36fbb2 differs from it only outside the build), in a throwaway linux/amd64 debian:trixie
# container on volume cu-c8-1214-android, with the host runtime repo read-only at /src. The
# archive goes to embed-pdf-runtime-builds/c1214-84c80b866/android-x64/. Remove the volume
# after. Not for release.
set -euo pipefail
R=${EMBEDPDF_RUNTIME_REPO:?set EMBEDPDF_RUNTIME_REPO to the host runtime fork}
B=$(dirname "$R")/embed-pdf-runtime-builds/c1214-84c80b866/android-x64; mkdir -p "$B"
docker volume create cu-c8-1214-android > /dev/null
docker run --rm --name cu-c8-1214-android --platform linux/amd64 -v cu-c8-1214-android:/work -v "$R:/src:ro" -v "$B:/out" debian:trixie bash -c '
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive DEPOT_TOOLS_UPDATE=0 PDF_RUNTIME_TARGET_OS_LIST="linux android" PDF_RUNTIME_ARTIFACT_DIR=/out
apt-get update -qq > /out/apt.log 2>&1
apt-get install -y -qq --no-install-recommends git python3 curl ca-certificates xz-utils bzip2 lsb-release file pkg-config tar patch sudo procps rsync unzip binutils >> /out/apt.log 2>&1
git config --global --add safe.directory "*"
[ -d /work/depot_tools ] || git clone -q --depth 1 https://chromium.googlesource.com/chromium/tools/depot_tools.git /work/depot_tools
export PATH=/work/depot_tools:$PATH
/work/depot_tools/ensure_bootstrap > /out/bootstrap.log 2>&1
[ -d /work/runtime/.git ] || git clone -q --no-local -b catchup/2026-12-14-runtime /src /work/runtime
cd /work/runtime; git checkout -q 84c80b866; git log --oneline -1
scripts/embedpdf-runtime/ensure-deps.sh > /out/sync.log 2>&1; echo "sync ok"
scripts/embedpdf-runtime/build-target.sh android-x64 > /out/build.log 2>&1; echo "build ok"
scripts/embedpdf-runtime/package-target.sh android-x64 > /out/package.log 2>&1; echo "package ok"'
(cd "$B" && shasum -a 256 libembedpdf-runtime-android-x64-*.tar.gz | tee SHA256SUMS)
