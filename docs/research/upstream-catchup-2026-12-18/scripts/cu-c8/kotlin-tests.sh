#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/kotlin-tests.sh, unchanged but for this line.
# 2026-12-14 (CU-C8), from ../../../upstream-catchup-2026-12-07/scripts/cu-c7/kotlin-tests.sh, with this run's paths.
# 2026-12-07 (CU-C7). usage: kotlin-tests.sh <checkout> <label> <test filter>...   in the amd64 container.
# The embedpdf module's JVM unit tests limited to the given --tests filters (kotlin.sh's
# environment), for the TDD steps; JUnit counts and failures go to the summary.
set -uo pipefail
C=$1; LABEL=$2; shift 2
OUT=/workspaces/logs/CU-C8/kotlin-tdd-$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
export CARGO_TARGET_DIR=${T:-/workspaces/target} CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-14} CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PDF_RUNTIME_LIB_DIR=$C/packages/engine/runtime/build/libpdfium
cd "$C" || exit 2
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; $(uname -m); filters: $*; start $(date -u +%FT%TZ)" >> "$R"
F=(); for t in "$@"; do F+=(--tests "$t"); done
rm -rf platforms/android/embedpdf/embedpdf/build/test-results
(cd platforms/android/embedpdf && ./gradlew --console=plain --no-daemon :embedpdf:testDebugUnitTest "${F[@]}" --continue) > "$OUT/gradle.log" 2>&1
echo "gradle exit=$?" >> "$R"
python3 - "$C/platforms/android/embedpdf/embedpdf/build/test-results" >> "$R" <<'PY'
import glob, sys, xml.etree.ElementTree as ET
for path in sorted(glob.glob(f"{sys.argv[1]}/**/*.xml", recursive=True)):
    s = ET.parse(path).getroot()
    print(f"  {s.get('name')}: tests={s.get('tests')} failures={s.get('failures')} errors={s.get('errors')} skipped={s.get('skipped')}")
    for case in s.iter("testcase"):
        for bad in list(case.findall("failure")) + list(case.findall("error")):
            print(f"    FAIL {case.get('name')}: {(bad.get('message') or '').splitlines()[0][:220] if bad.get('message') else ''}")
PY
grep -E "^e: |BUILD (SUCCESSFUL|FAILED)" "$OUT/gradle.log" | head -20 >> "$R"
echo "end $(date -u +%FT%TZ)" >> "$R"; echo KTDONE >> "$R"
