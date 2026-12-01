#!/usr/bin/env bash
# CU-C9c-kd (2026-11-30), new. usage: container.sh <part>, run through heavy-build.sh with
#   docker exec -u node <container> bash container.sh <part>
# Parts: kotlin (in cu-c8-x64-1130), dotnet-arm64 (in embed-pdf-catchup1130), dotnet-x64 (in
# cu-c8-x64-1130). The checkout is CU-C9b's worktree; logs go to /workspaces/logs/CU-C9c-kd. Each
# .NET part removes platforms/dotnet/*/bin and obj first, so no app host of the other arch is reused
# (CU-C8's x64 parity row), and dotnet-x64 points the checkout's target link back at
# /workspaces/target afterwards. image-arm64 and image-x64 in the log root hold `docker inspect`'s
# image id of each container, for validate.sh's EPDF_IMAGE_ID.
set -uo pipefail
W=/workspaces/wt/CU-C9b; D=$(cd "$(dirname "$0")" && pwd); A=/workspaces/pdfium/archives
export LOGS=/workspaces/logs/CU-C9c-kd PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH"
export LIBPDFIUM=$W/packages/engine/runtime/build/libpdfium
clean() { rm -rf "$W"/platforms/dotnet/*/bin "$W"/platforms/dotnet/*/obj; }
case $1 in
  kotlin)
    T=/workspaces/target-c8-x64 bash "$D/kotlin.sh" "$W" final ;;
  dotnet-arm64)
    clean
    CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=8 EPDF_IMAGE_ID=$(cat "$LOGS/image-arm64") \
      EPDF_HOST_OS="macOS 27.2.1 (Docker Desktop, linux/arm64 VM)" \
      bash "$D/dotnet.sh" "$W" final linux-arm64 "$A/libembedpdf-runtime-linux-arm64-a0b1daa34.tar.gz" ;;
  dotnet-x64)
    clean
    PATH=/workspaces/tools/dotnet-x64:$PATH DOTNET_ROOT=/workspaces/tools/dotnet-x64 CARGO_TARGET_DIR=/workspaces/target-c8-x64 \
      CARGO_BUILD_JOBS=8 EPDF_IMAGE_ID=$(cat "$LOGS/image-x64") \
      EPDF_HOST_OS="macOS 27.2.1 (Docker Desktop, linux/amd64 under Rosetta)" \
      bash "$D/dotnet.sh" "$W" final linux-x64 "$A/libembedpdf-runtime-linux-x64-a0b1daa34.tar.gz"
    ln -sfn /workspaces/target "$W/target"; clean ;;
  *) echo "unknown part $1"; exit 2 ;;
esac
