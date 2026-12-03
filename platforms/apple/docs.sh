#!/usr/bin/env bash
# Builds the DocC archives for EmbedPDF, EmbedPDFModels and EmbedPDFUI, for
# macOS and for iOS, and optionally reports which public symbols have no doc
# comment.
#
# Usage: platforms/apple/docs.sh [--coverage] [--no-strict] [--output DIR]
#   --coverage   print a per-target table of undocumented public symbols
#                declared in that target's sources, from the iOS build
#   --no-strict  drop --warnings-as-errors (for a coverage run while doc
#                comment links still fail to resolve)
#   --output DIR where the archives go (default: platforms/apple/EmbedPDF/.build/docs).
#                Archives land in DIR/macos/<Target>.doccarchive and
#                DIR/ios/<Target>.doccarchive.
#
# macOS archives come from `swift package generate-documentation`, one per
# target. iOS archives come from one `xcodebuild docbuild` of the EmbedPDFUI
# scheme, which also builds its two dependencies: EmbedPDFUI's UIKit code is
# only compiled for iOS, so this is the build the coverage report reads.
#
# The engine comes from wherever the manifest's environment selects it. With
# no variables set, SwiftPM downloads the pinned apple-engine release.
# EMBEDPDF_LOCAL_ENGINE=1 builds against build-xcframework.sh output instead.
set -euo pipefail

APPLE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PACKAGE_DIR="$APPLE_DIR/EmbedPDF"
TARGETS=(EmbedPDF EmbedPDFModels EmbedPDFUI)

coverage=0
strict=1
output="$PACKAGE_DIR/.build/docs"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --coverage)
      coverage=1
      shift
      ;;
    --no-strict)
      strict=0
      shift
      ;;
    --output)
      output="${2:?--output needs a directory}"
      shift 2
      ;;
    *)
      echo "unknown argument: $1" >&2
      exit 64
      ;;
  esac
done

mkdir -p "$output"
output="$(cd "$output" && pwd)"
rm -rf "$output/macos" "$output/ios"
mkdir -p "$output/macos" "$output/ios"

docc_flags=()
ios_docc_flags=()
if [[ $strict == 1 ]]; then
  docc_flags+=(--warnings-as-errors)
fi
if [[ $coverage == 1 ]]; then
  docc_flags+=(--experimental-documentation-coverage --coverage-summary-level brief)
  ios_docc_flags+=(--experimental-documentation-coverage --coverage-summary-level brief)
fi

cd "$PACKAGE_DIR"

python3 -I "$APPLE_DIR/check-quick-start.py"
# SwiftPM exposes snippets as products. Building one by name type-checks its code
# without building test targets and their fixtures.
snippet_products="$(swift package describe --type json | python3 -c '
import json, sys
names = [p["name"] for p in json.load(sys.stdin)["products"] if "snippet" in p["type"]]
if not names:
    sys.exit("No SwiftPM snippet products found.")
print("\n".join(sorted(names)))
')"
while IFS= read -r product; do
  echo "==> Compile $product"
  swift build --product "$product"
done <<< "$snippet_products"

for target in "${TARGETS[@]}"; do
  echo "==> $target (macOS)"
  swift package --allow-writing-to-directory "$output/macos" \
    generate-documentation --target "$target" \
    --output-path "$output/macos/$target.doccarchive" \
    ${docc_flags[@]+"${docc_flags[@]}"}
done

echo "==> EmbedPDFUI and its dependencies (iOS)"
# The iOS build is never strict. Xcode doesn't run SwiftPM's snippet
# extraction, so every @Snippet in the articles warns "Snippet named ...
# couldn't be found" here and the iOS archives carry no snippet code. These
# archives feed the coverage report only; the published ones, EmbedPDFUI's
# included, are the macOS archives above, built strict. The cost: a broken
# link in a doc comment that only the iOS build compiles (UIKit-only code)
# no longer fails any build, so check the iOS warnings by hand.
derived="$PACKAGE_DIR/.build/docs-xcode"
# Start each iOS build clean so the coverage report can't count a symbol graph
# left by an earlier run (an @Module extension graph that no longer exists,
# say). Deleting only the symbol-graph directories isn't enough: an
# up-to-date incremental build skips the compile step that writes them. The
# package checkouts and the engine download live outside Build/ and are kept.
rm -rf "$derived/Build"
xcodebuild docbuild \
  -scheme EmbedPDFUI \
  -destination 'generic/platform=iOS' \
  -derivedDataPath "$derived" \
  -quiet \
  OTHER_DOCC_FLAGS="${ios_docc_flags[*]-}"
for target in "${TARGETS[@]}"; do
  cp -R "$derived/Build/Products/Debug-iphoneos/$target.doccarchive" "$output/ios/"
done

if [[ $coverage == 0 ]]; then
  exit 0
fi

# DocC's own coverage numbers count every public symbol on a page, including
# members inherited from SwiftUI's View and synthesized Equatable and Codable
# conformances, which no doc comment can reach. The table below counts only
# symbols declared in the target's own sources, read from the iOS symbol
# graphs, so each undocumented entry is a doc comment someone can write.
python3 -I - "$PACKAGE_DIR" "$derived" "$output" "${TARGETS[@]}" <<'PY'
import glob
import json
import os
import sys
from urllib.parse import unquote, urlparse

package_dir, derived, output, *targets = sys.argv[1:]


def symbol_graphs(target):
    pattern = os.path.join(
        derived, "Build", "Intermediates.noindex", "**", f"{target}-t.build",
        "symbol-graph", "**", "*.symbols.json",
    )
    files = [
        f for f in glob.glob(pattern, recursive=True)
        if os.path.basename(f) == f"{target}.symbols.json"
        or os.path.basename(f).startswith(f"{target}@")
    ]
    if not files:
        sys.exit(f"no symbol graph for {target} under {derived}")
    return files


def documented(symbol, target):
    doc = symbol.get("docComment")
    if not doc or not any(line.get("text", "").strip() for line in doc.get("lines", [])):
        return False
    # DocC drops a doc comment inherited from another module's declaration.
    return doc.get("module", target) == target


def public_count(archive):
    path = os.path.join(archive, "documentation-coverage.json")
    with open(path) as f:
        entries = json.load(f)
    return sum(1 for e in entries if e["kind"].get("isSymbol"))


rows = []
lists = []
for target in targets:
    source_root = os.path.realpath(os.path.join(package_dir, "Sources", target)) + os.sep
    seen = {}
    for graph in symbol_graphs(target):
        with open(graph) as f:
            data = json.load(f)
        for symbol in data["symbols"]:
            if symbol.get("accessLevel") not in ("public", "open"):
                continue
            if symbol["kind"]["identifier"] == "swift.extension":
                continue
            location = symbol.get("location")
            if not location:
                continue
            file = os.path.realpath(unquote(urlparse(location["uri"]).path))
            if not file.startswith(source_root):
                continue
            key = symbol["identifier"]["precise"]
            seen[key] = (
                os.path.relpath(file, os.path.realpath(os.path.join(package_dir, "..", "..", ".."))),
                location["position"]["line"] + 1,
                symbol["kind"]["displayName"],
                ".".join(symbol["pathComponents"]),
                documented(symbol, target),
            )
    if not seen:
        sys.exit(f"no {target} symbols matched {source_root}")
    total = len(seen)
    missing = sorted((s for s in seen.values() if not s[4]), key=lambda s: (s[0], s[1]))
    done = total - len(missing)
    percent = 100.0 * done / total if total else 100.0
    rows.append((target, total, done, len(missing), percent))
    lists.append((target, missing))

print()
print("Documentation coverage (iOS build, symbols declared in each target's sources)")
print()
print(f"| {'Target':<15} | {'Public':>6} | {'Documented':>10} | {'Undocumented':>12} | {'Coverage':>8} |")
print(f"|{'-' * 17}|{'-' * 8}|{'-' * 12}|{'-' * 14}|{'-' * 10}|")
for target, total, done, missing, percent in rows:
    print(f"| {target:<15} | {total:>6} | {done:>10} | {missing:>12} | {percent:>7.1f}% |")

print()
print("DocC page symbols per target, iOS against macOS (a gap means platform-only API):")
for target in targets:
    ios = public_count(os.path.join(output, "ios", f"{target}.doccarchive"))
    mac = public_count(os.path.join(output, "macos", f"{target}.doccarchive"))
    print(f"  {target}: iOS {ios}, macOS {mac}")

for target, missing in lists:
    print()
    print(f"## {target}: {len(missing)} undocumented")
    for file, line, kind, path, _ in missing:
        print(f"{file}:{line}  {kind}  {path}")
PY
