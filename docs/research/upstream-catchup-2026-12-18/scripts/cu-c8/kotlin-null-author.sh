#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/kotlin-null-author.sh, unchanged but for this line.
# CU-C8 fix round 1 (2026-12-14): a nullable author must not compile in Kotlin.
# usage: kotlin-null-author.sh <label>   in the container, on /workspaces/wt/CU-C8. Adds a test source
# that passes a nullable lookup to both `apply` overloads, expects the compiler to refuse both lines
# and nothing else, and removes it. With a non-null author the same source must compile.
set -uo pipefail
W=/workspaces/wt/CU-C8; OUT=/workspaces/logs/CU-C8/kotlin-null-author-$1; mkdir -p "$OUT"
F=$W/platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/NullAuthorProbe.kt
export CARGO_TARGET_DIR=${T:-/workspaces/target} CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
trap 'rm -f "$F"' EXIT
for type in 'SyncAuthor?' 'SyncAuthor'; do
  cat > "$F" <<KT
package com.embedpdf

internal suspend fun probe(sync: DocumentSync, change: SyncChange, snapshot: SyncSnapshot, lookup: () -> $type) {
    sync.apply(change, lookup())
    sync.apply(snapshot, lookup())
    sync.apply(change, author = lookup())
    sync.apply(snapshot, author = lookup())
}
KT
  (cd "$W/platforms/android/embedpdf" && ./gradlew --console=plain --no-daemon :embedpdf:compileDebugUnitTestKotlin) > "$OUT/gradle.log" 2>&1
  echo "lookup: () -> $type: gradle exit=$?"
  grep -E "^e: |BUILD (SUCCESSFUL|FAILED)" "$OUT/gradle.log" | sed "s#file://$W/##" | cut -c1-260
done | tee "$OUT/summary.txt"
