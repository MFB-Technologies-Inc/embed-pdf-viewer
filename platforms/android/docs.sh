#!/usr/bin/env bash
# Builds the Android API reference: the Dokka site for the five published
# modules, written to platforms/android/embedpdf/build/dokka/html.
#
#   bash platforms/android/docs.sh            # extra arguments go to Gradle
#
# Runs on Linux, in the dev container. The bindings' Kotlin is generated from
# this tree's Rust, so its KDoc carries the Rust doc comments: Gradle builds
# epdf-viewer-host and uniffi-bindgen for the host (`:bindings:buildLinuxHost`)
# and generates the Kotlin before Dokka reads it. That build links the host's
# PDFium runtime slice, which this script fetches when it is missing. Dokka
# also needs the Android SDK's android-36 platform under ANDROID_HOME. The
# `@sample` code in :samples compiles first, so a sample that no longer
# matches the API fails here.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

if [[ "$(uname -s)" != Linux ]]; then
  echo "Build the Android docs inside the Linux dev container." >&2
  exit 1
fi

if [[ -z "${ANDROID_HOME:-}" || ! -f "$ANDROID_HOME/platforms/android-36/android.jar" ]]; then
  echo "Set ANDROID_HOME to the Android SDK and install platforms;android-36 there." >&2
  exit 1
fi

python3 -I "$ROOT/platforms/android/docs/test_check_samples.py"
python3 "$ROOT/platforms/android/docs/check-samples.py"

case "$(uname -m)" in
  aarch64 | arm64) slice=linux-arm64 ;;
  *) slice=linux-x64 ;;
esac
runtime_dir="${PDF_RUNTIME_LIB_DIR:-$ROOT/packages/engine/runtime/build/libpdfium}/$slice"
if [[ ! -d "$runtime_dir/lib" ]]; then
  bash "$ROOT/packages/engine/runtime/scripts/fetch-libpdfium.sh" "$slice"
fi

cd "$ROOT/platforms/android/embedpdf"
./gradlew :samples:compileReleaseKotlin :dokkaGenerate "$@"
python3 - "$PWD/build/dokka/html" <<'PY'
import re
import sys
from pathlib import Path

# Dokka renders the whole @sample body, including any guide region markers.
# Leave the other Kotlin comments and non-sample HTML as they are.
sample_code = re.compile(
    r'(<div class="sample-container"><pre><code\b[^>]*>)(.*?)(</code></pre>)',
    re.DOTALL,
)
region_marker = re.compile(
    r'^[ \t]*// (?:region [\w-]+|endregion)[ \t]*(?:\n|\Z)',
    re.MULTILINE,
)


def strip_region(sample):
    opening, code, closing = sample.groups()
    cleaned = region_marker.sub("", code)
    if not code.endswith("\n"):
        cleaned = cleaned.removesuffix("\n")
    return opening + cleaned + closing


for path in Path(sys.argv[1]).rglob("*.html"):
    html = path.read_text(encoding="utf-8")
    cleaned = sample_code.sub(strip_region, html)
    if cleaned != html:
        path.write_text(cleaned, encoding="utf-8")
PY
echo "API reference: $ROOT/platforms/android/embedpdf/build/dokka/html/index.html"
