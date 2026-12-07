#!/bin/bash
# CU-C7 (2026-12-07): CU-C1's ../../slices/slices-setup.sh, checked out at 15ef16e5f.
# 2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/slices-setup.sh, runtime catchup/2026-12-01-runtime (b1b66a3f9).
# 2026-11-30 (CU-C8), from ../../../upstream-catchup-2026-11-27/scripts/cu-c8/, from ../../../upstream-catchup-2026-11-18/scripts/cu-c8c/.
# Run inside the temporary linux/amd64 container (CU-C8-D4), /work its volume, /logs the host log dir.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends git curl ca-certificates python3 xz-utils lsb-release sudo file pkg-config procps rsync bzip2 unzip patch >/dev/null
apt-get clean; rm -rf /var/lib/apt/lists/*
git config --global --add safe.directory '*'
[ -d /work/depot_tools ] || git clone -q https://chromium.googlesource.com/chromium/tools/depot_tools.git /work/depot_tools
[ -d /work/runtime ] || git clone -q --no-local /src /work/runtime -b catchup/2026-12-07-runtime
git -C /work/runtime checkout -q 15ef16e5f0c4701eebf2f81f05feb11ed7c3ab46 && git -C /work/runtime log --oneline -1
export PATH=/work/depot_tools:$PATH DEPOT_TOOLS_UPDATE=0
/work/depot_tools/ensure_bootstrap >/dev/null 2>&1 || true
gclient --version
