#!/usr/bin/env bash
# 2026-12-01 (final review fix wave), from ../cu-c8/swift-tests.sh: macOS arm64 only, through a
# consumer staged by ../cu-c8/stage-mac-consumer.py, on the local framework
# (package-engine-framework.sh), with the -only-testing filters given.
#   swift-mac.sh <checkout> <log dir> <name> [-only-testing:... ...]
set -uo pipefail
CHECKOUT="$(cd "$1" && pwd)"; LOGS="$2"; NAME="$3"; shift 3
mkdir -p "$LOGS"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/final-fixes-swift.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT
python3 -I "$(dirname "$0")/../cu-c8/stage-mac-consumer.py" "$CHECKOUT/platforms/apple/EmbedPDF" "$WORK/EmbedPDF"
(cd "$WORK/EmbedPDF" && env -u EMBEDPDF_LOCAL_ENGINE -u EMBEDPDF_EXPERIMENTAL_BRIDGE -u PDF_RUNTIME_LIB_DIR \
  -u EMBEDPDF_FORK_TARGET -u LIB_ROOT -u DYLD_LIBRARY_PATH -u DYLD_FALLBACK_LIBRARY_PATH EMBEDPDF_PREBUILT_ENGINE=local \
  xcodebuild test -scheme EmbedPDF-Package -destination "platform=macOS,arch=arm64" \
  -derivedDataPath "$WORK/derived" -jobs 2 "$@") > "$LOGS/$NAME.log" 2>&1
status=$?
echo "$NAME exit $status" | tee -a "$LOGS/status.txt"
grep -E '^(Test run with|✘|✔ Test run|\*\* TEST)' "$LOGS/$NAME.log" | tail -8
grep -E 'Executed [0-9]+ tests' "$LOGS/$NAME.log" | tail -2
