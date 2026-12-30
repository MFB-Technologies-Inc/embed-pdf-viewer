#!/usr/bin/env bash
# CU-R (2026-12-29): links probe.c against one extracted slice and runs it where it can run.
# usage: link-probe.sh <lib-root> <target>   (<lib-root>/<target>/{include,lib})
# In the dev container: wasm32, with emsdk 3.1.72 at /opt/emsdk, run under node.
# On the Mac: darwin-static-arm64 and darwin-static-x64, run (x64 under Rosetta); ios-arm64 and
# ios-sim-arm64, linked only.
set -euo pipefail
L=${1:?usage: link-probe.sh <lib-root> <target>}/${2:?usage: link-probe.sh <lib-root> <target>}; T=$2
S=$(cd "$(dirname "$0")" && pwd)
O=$(mktemp -d); trap 'rm -rf "$O"' EXIT
apple() {
  local sdk=$1 triple=$2; shift 2
  xcrun -sdk "$sdk" clang -target "$triple" -I"$L/include" "$S/probe.c" "$L/lib/libembedpdf.a" -lc++ \
    -framework CoreFoundation -framework CoreGraphics -framework Foundation "$@" -o "$O/probe"
  echo "$T links: $(file -b "$O/probe")"
}
case "$T" in
  wasm32)
    /opt/emsdk/upstream/emscripten/emcc --version | head -1
    /opt/emsdk/upstream/emscripten/emcc -c -I"$L/include" "$S/probe.c" -o "$O/probe.o"
    /opt/emsdk/upstream/emscripten/em++ "$O/probe.o" "$L/lib/libembedpdf.a" -sENVIRONMENT=node \
      -sALLOW_MEMORY_GROWTH=1 -o "$O/probe.js"
    echo "$T links"; node "$O/probe.js" ;;
  darwin-static-arm64) apple macosx arm64-apple-macosx14.0 -framework AppKit; "$O/probe" ;;
  darwin-static-x64) apple macosx x86_64-apple-macosx14.0 -framework AppKit; "$O/probe" ;;
  ios-arm64) apple iphoneos arm64-apple-ios17.0 ;;
  ios-sim-arm64) apple iphonesimulator arm64-apple-ios17.0-simulator ;;
  *) echo "no link recipe for $T" >&2; exit 2 ;;
esac
