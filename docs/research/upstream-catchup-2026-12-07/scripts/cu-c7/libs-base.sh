#!/usr/bin/env bash
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/libs-base.sh, with this run's paths.
# 2026-12-01 (CU-C7). usage: libs-base.sh <base checkout>
# Gives the base worktree (8981b9b5d) the PDFium its platform rows need, beside the linux-arm64 it
# has: linux-x64 from its engine-runtime-build.json pin (checked against its sha256) and the
# android slices its Android pin names, through its own fetch-android-runtime.sh.
set -euo pipefail
C=$1; D=$C/packages/engine/runtime/build/libpdfium
read -r url sha < <(python3 -c "import json,sys; a=json.load(open(sys.argv[1]))['artifacts']['linux-x64']; print(a['url'], a['sha256'])" "$C/packages/engine/runtime/engine-runtime-build.json")
A=/workspaces/pdfium/archives/$(basename "$url")
[[ -f $A ]] || curl -sSfL -o "$A" "$url"
echo "$sha  $A" | sha256sum -c -
rm -rf "$D/linux-x64"; mkdir -p "$D/linux-x64"; tar -xzf "$A" -C "$D/linux-x64"
(cd "$C" && PDF_RUNTIME_LIB_DIR=$D bash platforms/android/fetch-android-runtime.sh)
ls "$D"
