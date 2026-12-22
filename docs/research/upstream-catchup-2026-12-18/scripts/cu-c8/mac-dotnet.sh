#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/mac-dotnet.sh, unchanged but for this line.
# 2026-12-14 (CU-C8), from ../../../upstream-catchup-2026-12-07/scripts/cu-c7/mac-dotnet.sh, with this run's paths.
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/mac-dotnet.sh, with this run's paths.
# RSHA (default 4e1acb1cf, the runtime this tree pins) names the darwin archives.
# 2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/mac-dotnet.sh, with this run's paths.
# 2026-11-30 (CU-C8). Run on the Mac host. usage: S=<scratch dir> E=<host worktree> mac-dotnet.sh <label>
# The osx-arm64 and osx-x64 rows of dotnet.sh with HOST_TESTS=0: epdf-capi for the Apple target
# with host cargo into $S/target-mac, then pack.sh and validate.sh. .NET SDK 11.0.100 and runtime
# 10.0.15 for each architecture are in $S/dotnet-arm64 and $S/dotnet-x64 (dotnet-install.sh); the
# darwin archives are in $S/archives, unpacked into $S/libpdfium, checked against the checkout's
# engine-runtime-build.json. osx-x64 runs under Rosetta with /usr/bin/python3; osx-arm64 also runs
# check-dotnet-engine.sh, with the user's gh.
set -u
LABEL=$1; cd "$E"
export LOGS=$S/c8/logs CARGO_TARGET_DIR=$S/target-mac LIBPDFIUM=${LIBPDFIUM:-$S/libpdfium-${RSHA:-4e1acb1cf}} HOST_TESTS=0 CARGO_BUILD_JOBS=6
D=${D:-$(cd "$(dirname "$0")" && pwd)/dotnet.sh}  # this script's own copy: the checkouts it runs on need not carry it
PATH=$S/dotnet-arm64:$PATH DOTNET_ROOT=$S/dotnet-arm64 bash "$D" "$E" "$LABEL" osx-arm64 "$S/archives/libembedpdf-runtime-darwin-arm64-${RSHA:-4e1acb1cf}.tar.gz"
ENGINE_CHECK=0 arch -x86_64 /usr/bin/env PATH="$S/dotnet-x64:/usr/bin:/bin:/usr/sbin:/sbin:$HOME/.cargo/bin" DOTNET_ROOT="$S/dotnet-x64" \
  LOGS="$LOGS" CARGO_TARGET_DIR="$CARGO_TARGET_DIR" LIBPDFIUM="$LIBPDFIUM" HOST_TESTS=0 HOME="$HOME" \
  /bin/bash "$D" "$E" "$LABEL" osx-x64 "$S/archives/libembedpdf-runtime-darwin-x64-${RSHA:-4e1acb1cf}.tar.gz"
cat "$LOGS/dotnet-$LABEL-osx-arm64/summary.txt" "$LOGS/dotnet-$LABEL-osx-x64/summary.txt"
