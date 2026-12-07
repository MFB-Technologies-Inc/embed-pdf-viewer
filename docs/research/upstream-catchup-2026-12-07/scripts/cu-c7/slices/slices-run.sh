#!/usr/bin/env bash
# CU-C7 (2026-12-07): CU-C1's ../../slices/slices-run.sh for both Android ABIs of catchup/2026-12-07-runtime at
# 15ef16e5f (the tree's runtime-src pin), folder c1207-15ef16e5f, volume cu-c7-1207-android. Not for release.
# 2026-12-01 (CU-C7). Run on the Mac host. Builds the android-arm64 and android-x64 fork slices of
# CU-C1's runtime (b1b66a3f9) in a temporary linux/amd64 debian:trixie container on volume
# cu-c7-android, with the host runtime repo read-only at /src, and copies the archives to
# ~/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/android/.
set -euo pipefail
S=$(cd "$(dirname "$0")" && pwd)
B=$HOME/repos/embed-pdf-runtime-builds/c1207-15ef16e5f
mkdir -p "$B/android" "$B/android-logs"
docker volume create cu-c7-1207-android >/dev/null
run() { docker run --rm --platform linux/amd64 -v cu-c7-1207-android:/work -v "$HOME/repos/embed-pdf-runtime:/src:ro" -v "$B/android-logs:/logs" -v "$S:/scripts:ro" debian:trixie bash "$@"; }
# One container for both: the setup's apt packages live only in the container that installed them.
run -c 'bash /scripts/slices-setup.sh > /logs/setup.log 2>&1 && bash /scripts/slices.sh'
docker run --rm --platform linux/amd64 -v cu-c7-1207-android:/work -v "$B/android:/out" debian:trixie bash -c 'cp /work/archives/libembedpdf-runtime-android-*.tar.gz /out/'
(cd "$B/android" && shasum -a 256 libembedpdf-runtime-android-*.tar.gz > SHA256SUMS && cat SHA256SUMS)
