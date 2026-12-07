#!/usr/bin/env bash
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/libs-setup.sh, with this run's paths.
# 2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/libs-setup.sh, with this run's paths.
# 2026-11-30 (CU-C8). usage: libs-setup.sh <checkout> <android-archive-dir> <android-sha>
# Gives a checkout the PDFium the platform rows need, in packages/engine/runtime/build/libpdfium:
# linux-arm64 (CU-C1's /workspaces/pdfium/lib, or the checkout's own), linux-x64 for the
# Kotlin JVM tests and .NET linux-x64, fetched from the checkout's engine-runtime-build.json pin and
# checked against its sha256, and the android-arm64 and android-x64 slices from <android-archive-dir>
# (built locally from the fork, CU-C8-D2). The x64 archive is kept in /workspaces/pdfium/archives.
set -euo pipefail
C=$1; ADIR=$2; ASHA=$3
D=$C/packages/engine/runtime/build/libpdfium; mkdir -p "$D"
[[ -e $D/linux-arm64 ]] || ln -s /workspaces/pdfium/lib/linux-arm64 "$D/linux-arm64"
read -r url sha < <(python3 -c "import json,sys; a=json.load(open(sys.argv[1]))['artifacts']['linux-x64']; print(a['url'], a['sha256'])" "$C/packages/engine/runtime/engine-runtime-build.json")
A=/workspaces/pdfium/archives/$(basename "$url")
[[ -f $A ]] || curl -sSfL -o "$A" "$url"
echo "$sha  $A" | sha256sum -c -
rm -rf "$D/linux-x64"; mkdir -p "$D/linux-x64"; tar -xzf "$A" -C "$D/linux-x64"
for abi in arm64 x64; do
  rm -rf "$D/android-$abi"; mkdir -p "$D/android-$abi"
  tar -xzf "$ADIR/libembedpdf-runtime-android-$abi-$ASHA.tar.gz" -C "$D/android-$abi"
done
ls "$D" "$D"/*/lib | head -30
