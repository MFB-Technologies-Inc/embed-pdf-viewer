#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/emulator.sh, unchanged but for this line.
# 2026-12-14 (CU-C8), from ../../../upstream-catchup-2026-12-07/scripts/cu-c7/emulator.sh, with this run's paths.
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/emulator.sh, with this run's paths.
# 2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/emulator.sh, with this run's paths.
# 2026-11-30 (CU-C8). Run on the Mac host. usage: emulator.sh <host worktree> <label> <log dir>
# The instrumented tests of the three Android modules on the running emulator (the Pixel_4 AVD,
# 16 KB pages), with the AAR's jniLibs and generated bindings already copied from the container's
# build-aar.sh output into bindings/src/main, so Gradle on the Mac builds only the APKs
# (as the 2026-11-27 CU-C8-D13). JUnit counts are summed from each module's androidTest results.
set -uo pipefail
C=$1; LABEL=$2; OUT=$3/emulator-$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
export ANDROID_HOME=$HOME/Library/Android/sdk
ADB=$ANDROID_HOME/platform-tools/adb
$ADB wait-for-device
until [[ "$($ADB shell getprop sys.boot_completed | tr -d '\r')" == 1 ]]; do sleep 5; done
echo "checkout $(git -C "$C" rev-parse HEAD); device $($ADB shell getprop ro.build.id | tr -d '\r'), page size $($ADB shell getconf PAGE_SIZE | tr -d '\r'); start $(date -u +%FT%TZ)" >> "$R"
cd "$C/platforms/android/embedpdf" || exit 2
rm -rf */build/outputs/androidTest-results
./gradlew --console=plain --no-daemon :embedpdf:connectedDebugAndroidTest :javascript:connectedDebugAndroidTest :compose:connectedDebugAndroidTest --continue > "$OUT/gradle.log" 2>&1
echo "connectedDebugAndroidTest exit=$?" >> "$R"
python3 - "$PWD" >> "$R" <<'PY'
import glob, sys, xml.etree.ElementTree as ET
root = sys.argv[1]; total = [0, 0, 0, 0]
for module in ("embedpdf", "javascript", "compose"):
    c = [0, 0, 0, 0]
    for path in glob.glob(f"{root}/{module}/build/outputs/androidTest-results/connected/**/*.xml", recursive=True):
        s = ET.parse(path).getroot()
        for i, k in enumerate(("tests", "failures", "errors", "skipped")):
            c[i] += int(s.get(k, 0))
    total = [a + b for a, b in zip(total, c)]
    print(f"  {module}: tests={c[0]} failures={c[1]} errors={c[2]} skipped={c[3]}")
print(f"  total: tests={total[0]} failures={total[1]} errors={total[2]} skipped={total[3]}")
PY
echo "end $(date -u +%FT%TZ)" >> "$R"
