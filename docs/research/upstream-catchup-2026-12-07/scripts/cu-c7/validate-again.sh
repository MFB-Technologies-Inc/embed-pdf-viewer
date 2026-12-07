#!/usr/bin/env bash
# 2026-12-07 (CU-C7). usage: validate-again.sh <checkout> <label> <rid>   in the container of the RID.
# dotnet.sh's last step again for a package it already packed, with EPDF_IMAGE_ID (the container's
# image, given by the caller) and EPDF_HOST_OS set: package.py refuses a Linux validation without
# them, and dotnet.sh's copy no longer says so. The result goes to the same summary.
set -uo pipefail
C=$1; LABEL=$2; RID=$3; OUT=/workspaces/logs/CU-C7/dotnet-$LABEL-$RID; R=$OUT/summary.txt
: "${EPDF_IMAGE_ID:?}" "${EPDF_HOST_OS:?}"
cd "$C" || exit 2
env -u LD_LIBRARY_PATH bash platforms/dotnet/validate.sh --rid $RID --runtime-manifest "$C/packages/engine/runtime/engine-runtime-build.json" --record "$OUT/validate-record.json" \
  --package "$OUT/pack/EmbedPDF.Engine.0.0.0-local.nupkg" --manifest "$OUT/pack/package-manifest.$RID.json" > "$OUT/validate2.log" 2>&1
echo "validate (image $EPDF_IMAGE_ID) exit=$? $(tail -1 "$OUT/validate2.log")" >> "$R"; tail -1 "$R"
