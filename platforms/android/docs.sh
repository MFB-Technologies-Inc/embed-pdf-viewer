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
echo "API reference: $ROOT/platforms/android/embedpdf/build/dokka/html/index.html"
