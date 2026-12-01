#!/usr/bin/env bash
# CU-C9c-kd (2026-11-30), new; the Mac steps of ../cu-c8/ (mac-dotnet.sh, emulator.sh). Run on the
# Mac host; no Node tool. usage: S=<scratch dir> E=<host worktree> mac.sh <part>
# Parts:
#   engine    check-dotnet-engine.sh and check-android-engine.sh with the user's gh, into
#             $S/c9c-kd/logs/engine/
#   dotnet    the osx-arm64 and osx-x64 rows of dotnet.sh with HOST_TESTS=0, as CU-C8's
#             mac-dotnet.sh: .NET SDK 11.0.100 and runtime 10.0.15 for each architecture in
#             $S/dotnet-arm64 and $S/dotnet-x64, the darwin archives in $S/archives unpacked into
#             $S/libpdfium, cargo into $S/target-mac; osx-x64 under Rosetta
#   stage     copies the container's build-aar.sh output (bindings/src/main/jniLibs and the generated
#             kotlin) from CU-C9b's container worktree into the host worktree, and the AAR's sha256
#   emulator  emulator.sh on the running Pixel_4 AVD, keeping each module's JUnit XML
# Afterwards $S/c9c-kd/logs is copied to /workspaces/logs/CU-C9c-kd/mac for rows.py.
set -u
PART=$1; cd "$E" || exit 2
L=$S/c9c-kd/logs; mkdir -p "$L"
SC=$E/docs/research/upstream-catchup-2026-11-30/scripts/cu-c9c-kd
CW=/workspaces/wt/CU-C9b; CT=embed-pdf-catchup1130
case $PART in
  engine)
    mkdir -p "$L/engine"
    bash platforms/dotnet/check-dotnet-engine.sh > "$L/engine/check-dotnet-engine.log" 2>&1; echo "check-dotnet-engine exit=$?" > "$L/engine/summary.txt"
    bash platforms/android/check-android-engine.sh > "$L/engine/check-android-engine.log" 2>&1; echo "check-android-engine exit=$?" >> "$L/engine/summary.txt"
    echo "dotnet-engine-hash $(bash platforms/dotnet/dotnet-engine-hash.sh | tail -1)" >> "$L/engine/summary.txt"
    echo "android-engine-hash $(bash platforms/android/android-engine-hash.sh | tail -1)" >> "$L/engine/summary.txt"
    echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l | tr -d ' ') dirty" >> "$L/engine/summary.txt"
    cat "$L/engine/summary.txt" ;;
  dotnet)
    export LOGS=$L CARGO_TARGET_DIR=$S/target-mac LIBPDFIUM=$S/libpdfium HOST_TESTS=0 CARGO_BUILD_JOBS=6
    PATH=$S/dotnet-arm64:$PATH DOTNET_ROOT=$S/dotnet-arm64 ENGINE_CHECK=0 bash "$SC/dotnet.sh" "$E" final osx-arm64 "$S/archives/libembedpdf-runtime-darwin-arm64-a0b1daa34.tar.gz"
    rm -rf "$E"/platforms/dotnet/*/bin "$E"/platforms/dotnet/*/obj
    ENGINE_CHECK=0 arch -x86_64 /usr/bin/env PATH="$S/dotnet-x64:/usr/bin:/bin:/usr/sbin:/sbin:$HOME/.cargo/bin" DOTNET_ROOT="$S/dotnet-x64" \
      LOGS="$LOGS" CARGO_TARGET_DIR="$CARGO_TARGET_DIR" LIBPDFIUM="$LIBPDFIUM" HOST_TESTS=0 HOME="$HOME" \
      /bin/bash "$SC/dotnet.sh" "$E" final osx-x64 "$S/archives/libembedpdf-runtime-darwin-x64-a0b1daa34.tar.gz"
    cat "$L/dotnet-final-osx-arm64/summary.txt" "$L/dotnet-final-osx-x64/summary.txt" ;;
  stage)
    B=platforms/android/embedpdf/bindings/src/main
    rm -rf "$E/$B/jniLibs" "$E/$B/kotlin"
    docker exec -u node $CT bash -c "cd $CW/$B && git -C $CW status --short --ignored -- $B | grep -c . >&2; tar -cf - jniLibs kotlin" | tar -xf - -C "$E/$B"
    docker exec -u node $CT bash -c "cd $CW && git rev-parse HEAD && find platforms/android/embedpdf/bindings/build/outputs/aar -name '*.aar' -exec stat -c '%n %s' {} \; -exec sha256sum {} \;" > "$L/aar.txt"
    find "$E/$B/jniLibs" -type f | sort >> "$L/aar.txt"; cat "$L/aar.txt" ;;
  emulator)
    bash "$SC/emulator.sh" "$E" final "$L"
    for m in embedpdf javascript compose; do
      mkdir -p "$L/emulator-final/xml/$m"
      find "$E/platforms/android/embedpdf/$m/build/outputs/androidTest-results/connected" -name '*.xml' -exec cp {} "$L/emulator-final/xml/$m/" \;
    done
    cat "$L/emulator-final/summary.txt" ;;
  *) echo "unknown part $PART"; exit 2 ;;
esac
