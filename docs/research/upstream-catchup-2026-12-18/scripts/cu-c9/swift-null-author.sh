#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c9/swift-null-author.sh, unchanged but for this line.
# CU-C9 (2026-12-14), after ../cu-c8/kotlin-null-author.sh: a missing author must not compile in
# Swift. Run on the Mac host after sync-tests.sh, whose build it type-checks against.
# usage: swift-null-author.sh <checkout>
# Each line of the probe that passes nil or an optional lookup must be an error; the same calls with a SyncAuthor,
# and with the author left out, must compile.
set -uo pipefail
C="$(cd "$1" && pwd)"; P="$C/platforms/apple/EmbedPDF"; W="$(mktemp -d)"; trap 'rm -rf "$W"' EXIT
B="$(cd "$P" && EMBEDPDF_PREBUILT_ENGINE=local swift build --show-bin-path)"
check() {
  echo "== $1"
  xcrun swiftc -typecheck -swift-version 6 -target arm64-apple-macosx14.0 -sdk "$(xcrun --sdk macosx --show-sdk-path)" \
    -I "$B/Modules" -I "$B" -F "$B" "$W/$1.swift" > "$W/out" 2>&1; echo "exit=$?"
  grep -E "swift:[0-9]+:[0-9]+: error:" "$W/out" | sed "s#$W/##" | sort -u
}
probe() { cat <<SWIFT
import EmbedPDF
func probe(sync: DocumentSync, change: SyncChange, snapshot: SyncSnapshot, lookup: () -> $1) async throws {
  _ = try await sync.apply(change, author: lookup())
  _ = try await sync.apply(snapshot, author: lookup())
$2
}
SWIFT
}
probe 'SyncAuthor?' '  _ = try await sync.apply(change, author: nil)
  _ = try await sync.apply(snapshot, author: nil)
  _ = try await sync.apply(change, origin: nil)' > "$W/missing.swift"
probe 'SyncAuthor' '  _ = try await sync.apply(change)
  _ = try await sync.apply(snapshot)' > "$W/given.swift"
check missing; check given
