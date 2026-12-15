# CU-C9: Swift

`doc.sync` is in Swift, and all three Swift runs pass at `fe7dbbe80` with no test lost against
`237155ff0f`. `PDFViewer.open` takes `sync` and `annotationNamePrefix`, `PDFViewer.sync(for:)` gives a
`DocumentSync` with its six calls, and the ten sync tests pass. The coverage check exits 0 again. The
rows CU-C8's fix round left stale were rerun at the same commit, and none is worse. Nothing was
published or pushed, and no engine pin changed.

There is no new divergence. CU-C8-D11 (the missing-author rule) and CU-C8-D13 (no public native event
shows `origin`) still need the user, and both now cover Swift too.

## Commits

On `research/catchup-2026-12-14-swift`, from `4b7c34273`.

| Commit | Summary |
|---|---|
| `6ba4aa4cd` | `feat(apple): DocumentSync, sync and annotationNamePrefix on open, the sync error codes (D-1, CU-C9)` |
| `fe7dbbe80` | `chore(apple,android): account the form when_synced host lens in the Swift and Kotlin coverage manifests (CU-C9)` |
| the commit that adds this file | the records |

No Rust, TypeScript or .NET file changed, and no Kotlin source.

## The surface

| Upstream | Swift |
|---|---|
| open `sync`, `annotationNamePrefix` | parameters on the three `open` overloads, off and `nil` by default |
| `doc.sync` | `PDFViewer.sync(for:)`, which throws nothing itself |
| `onChange` | `observeChanges() async throws(PDFError) -> AsyncStream<SyncChange>` |
| `apply` | `apply(_:origin:)` and `apply(_:author:origin:)`, each for a `SyncChange` and a `SyncSnapshot` |
| `snapshot`, `keyOf`, `refOf` | `snapshot()`, `keyOf(_:)`, `refOf(_:)` |
| text form | `DocumentSync.stringifyChange(_:)`, `.parseChange(_:)` |
| the three refusals | `PDFError.Code.syncDisabled`, `.otherVersion`, `.needsNewBase` |

The code is `platforms/apple/EmbedPDF/Sources/EmbedPDF/Sync.swift`. The stream finishes on the host's
`on_end` when the document closes, and with the viewer. `StreamRegistry.stream(awaiting:)` in
`EventRelay.swift` is new, for a subscription the host can refuse.

`apply(_:origin:)` is the trusted restore, and its doc comment and the new section in
`OpeningAndSaving.md` say that it checks nobody's rights. `nil` and an optional lookup are compile
errors for `author`: `scripts/cu-c9/swift-null-author.sh` type-checks five such calls and the compiler
refuses all five, while the same probe with a `SyncAuthor`, or with the author left out, compiles.

## Tests

`platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SyncTests.swift` has ten tests: the plan's three, the
six CU-C8's review asked of the other platforms (close, snapshot, prefix, `other-version`,
`needs-new-base`, `origin`), and an `apply` in a cancelled task. As on Kotlin, the `origin` test stops
at the host's door (CU-C8-D13).

RED came first. With the API in place and its calls stubbed, all ten failed on their expectations.
After the wiring, nine mutants in the Swift wrapper (`scripts/cu-c9/mutate.py`) each fail the test
meant for them. Both reasons per test are in
[`../results/CU-C9-red-green.tsv`](../results/CU-C9-red-green.tsv).

## Swift, base against head

No record of `237155ff0f` existed, so we measured it: the base ran on the engine it pins,
`apple-engine-dcc06035414afdc7`, and the head on the local framework. Xcode 27.3 (27C47), iPhone 17 on
iOS 27.3. Each cell is `EmbedPDFUITests`, `EmbedPDFTests`, `EmbedPDFModelsTests`.

| Run | Base `237155ff0f` | Head `fe7dbbe80` |
|---|---|---|
| iOS simulator | 112, 630, 188, all passed | 112, 640, 188, all passed |
| macOS arm64 | 126, 630, 188, all passed | 126, 640, 188, all passed |
| macOS x86_64 | 126, 630, 188, all passed | 126, 640, 188, all passed |
| `check-swift-api-coverage.py` | 910 members, 762 mapped, 148 exclusions | 912, 762 mapped, 150 exclusions, exit 0 |

The difference is the ten sync tests. Base and head skip the same tests: the two latency suites, the
four signature route tests, and on macOS the root manifest test. The two new exclusions are the
kernel's `document_handle` (CU-C8) and the form's `when_synced` (CU-C9-D5).

`docs.sh` in strict mode exits 0, so every DocC link resolves, the renamed `open` ones included.

## Rows CU-C8's fix round left stale

| Row | CU-C8 | Here, at `fe7dbbe80` |
|---|---|---|
| `cargo test --workspace` | 4,197 passed, 0 failed, 2 ignored | 4,202 passed, 0 failed, 2 ignored |
| engine `:check` | 36 of 36 | 36 of 36 |
| plugin checks | 2 of 4 (CU-C3-D2) | 2 of 4, stale on the same two float files |
| `replay:check` | 16,178 cases, 125 files | 16,178 cases, 125 files |
| clippy `-D warnings` | clean | clean |
| `packages/**` | 11,724 passed, 7 failed, 24 skipped | 11,725 passed, 6 failed, 24 skipped |
| Kotlin coverage, its unittest, `apiCheck` | 911 members, OK, passes | 912 (762 ported, 150 exclusions), OK, passes |
| AAR, 16 KB checks | 47,191,568 bytes, passes | 47,202,287 bytes; every `.so` at `0x4000`, test APK aligned |
| Android emulator, Pixel_4, 16 KB pages | 19 of 20 | 19 of 20 |
| `pack.sh`, `validate.sh` osx-arm64, osx-x64 | PASS | PASS on both |
| `check-dotnet-engine.sh` | exit 1 | exit 1 until CU-C10 publishes |

Five of the six `packages/**` failures are the known ones: two OCSP interop tests and three viewer
timeouts. The sixth, `lazy-features.test.ts > opens without fetching anything once fetched`, is
CU-C3-D5's timing failure and passed alone, 3 of 3. The emulator ran twice with the
same count; the second run kept its result files, which name the failure as
`DeviceKeyStoreTest.aKeyThatNeedsTheUserIsPermissionDeniedUserNotAuthenticated`, the lock screen one.

## Slices and framework

`slices.sh` built the four Apple slices at runtime `97f36fbb2`. Each exports 605 `EPDF` and 433 `FPDF`
names, with no difference from the `15ef16e5f` slices, and each header declares the six-parameter
canonical export.

| Target | Build | `libembedpdf.a` sha256 |
|---|---|---|
| `ios-arm64` | 138 s | `03beb3cdf04a9c4fcdf27f8daa1cac10d21a7cb98078d06cf6510bf98c8d5233` |
| `ios-sim-arm64` | 53 s | `63b50d96974bef9789e12405bf3ce32a65f8a7e14e7624818f0448fdfbefbbb0` |
| `darwin-static-arm64` | 50 s | `6483ce479b9fa24c960d4f8dbb45869fab4c7ba7d1e7d3304d646cba89c02d9c` |
| `darwin-static-x64` | 49 s | `2b5669fcc87bc8c0a9cb458951296902d037bc74241fd1ca1406eda2b819f697` |

`framework.sh` (`build-xcframework.sh`, then `package-engine-framework.sh`) took 953 s for the build
and wrote a zip of 124,298,844 bytes, SwiftPM checksum
`eb9b45428506d88349c6ca3e56da0d8f958ca3d33f2cfb8eb9b465df2c3054b8`. `apple-crates.py` finds
`APPLE_CRATES` complete.

## Not run

The four signature route tests: they need a helper server, and this job changed nothing in signing.
`EmbedPDFBindingsSmokeTests`, which exists only with `EMBEDPDF_LOCAL_ENGINE=1`. win-x64, for want of a
Windows machine. The Kotlin JVM, .NET host and core-wasm suites, which CU-C8's fix round ran at
`05198c243`; no file they build from has changed since. `cargo fmt --all --check`, known to fail on two
files this job doesn't touch.

## For CU-C10

The head's engine hashes are Apple `5608c1dac004215d`, Android `fd9917aabee479f9` and .NET
`6ce17a463fd0f826`, moved by fix round 1 (below). All three pins are behind them. The slice tarballs with their `SHA256SUMS` are in
`~/repos/embed-pdf-runtime-builds/c1214-97f36fbb2/apple/`, and this job's Mac logs are beside them in
`logs-CU-C9/`. Container logs are in `/workspaces/logs/CU-C8/c9-after` and `kotlin-c9-head`.

The host worktree `.claude/worktrees/c9-1214-swift` stays for the final review, with its framework in
place, so a Swift rerun needs no rebuild. Remove it afterwards, with the fork tree
`perf-compare/.work/fork/97f36fbb262585df65131b8ba7ab56f807c74dfb/`.

Release note line, Swift: open a document with `sync: true` and `viewer.sync(for:)` exchanges its
annotation changes with other copies of the same file. `apply` without an author trusts the records it
is given; pass an `author` to check each record against their scope.

## Scripts

In [`../scripts/cu-c9/`](../scripts/cu-c9/). `framework.sh`, `sync-tests.sh`, `mutate.py` and
`swift-null-author.sh` are new. The rest are 2026-12-07's CU-C8 scripts, with the log and temporary
directory names changed in `slices.sh` and `swift-tests.sh`.

## Fix round 1

Docs only, in `1f6a66891c`. No behaviour, signature or test changed.

The sync docs said a page, form or redaction edit makes every exchange throw `needs-new-base`. They
now say what upstream's `DocumentSync.ts` at `5c27704b47` and
`crates/epdf-engine/src/features/sync/tracker.rs` do:

- Page insert, delete, restore, reorder and rotation pause the exchange
  (`crates/epdf-engine/src/features/sync/tracker.rs:649-662`), and so do a flatten or a redaction apply
  that wrote something (`crates/epdf-engine/src/host.rs:2850`). Form edits don't.
- Undo doesn't lift the pause. Only a completed signature clears it in place
  (`crates/epdf-engine/src/features/sync/tracker.rs:372`), on the signed file.
- `apply` and `snapshot` throw (`crates/epdf-engine/src/features/sync/tracker.rs:401`). Local editing,
  `keyOf` and `refOf` go on.
- `observeChanges()` neither throws nor ends. A subscription checks only sync and rights
  (`crates/epdf-viewer-host/src/native_engine.rs:1294-1302`), and a paused write makes no records
  (`crates/epdf-engine/src/features/sync/tracker.rs:677`). The docs point to the page and redaction
  events, then to `snapshot()` as the test. `.pagesChanged` alone proves nothing: it fires when the
  viewer's page list changes.

This is in Swift's `Sync.swift`, `PDFError.swift` and `OpeningAndSaving.md`, the host's `sync.rs`,
Kotlin's `Sync.kt` and `PdfException.kt`, and .NET's `Sync.cs` and `PdfErrorCode.cs`. The same files,
with the three `open` docs and the host's `api.rs`, gained the review's Minors 1 to 3: the author comes
from the app's authenticated session, each author has a distinct prefix equal to their `namePrefix`,
and records of the file before a completed signature are `other-version`. CU-C8's other two mismatches
are fixed too: an oversized change is `invalid-input`, and the name prefix applies without sync.

The browser's `packages/core-wasm/src/sync.ts` and upstream's `sync.mdx` pages don't have the wrong
wording, so they are unchanged. No native public call flattens an open document today: the stamp
plugin's two `pages.flatten` calls are in its asset code. The docs name flattening because the engine
pauses on it.

| check | command | result |
| --- | --- | --- |
| format | `cargo fmt -p epdf-viewer-host -- --check` | exit 0 |
| clippy | `cargo clippy -p epdf-viewer-host --all-targets -- -D warnings` | exit 0 |
| host sync tests | `cargo test -p epdf-viewer-host --test sync` | 7 passed |
| .NET build and sync tests, bindings regenerated | `scripts/cu-c8/dotnet-tests.sh c9-fix1` | 10 passed on net10.0 and on net11.0, 0 warnings |
| Kotlin compile, bindings regenerated | `scripts/cu-c8/kotlin.sh /workspaces/wt/CU-C8 c9-fix1 "aar api"` | `build-aar.sh` exit 0, `apiCheck` exit 0 |
| Apple framework | `scripts/cu-c9/framework.sh` | exit 0, 862 s |
| Swift build and sync tests, macOS arm64 | `scripts/cu-c9/sync-tests.sh <checkout> <logs> green-fix1` | 10 passed |
| strict DocC | `EMBEDPDF_PREBUILT_ENGINE=local bash platforms/apple/docs.sh` | exit 0, only the known "Snippet named" warnings |

The full suites were not rerun, since only comments changed. The UniFFI doc text feeds all three
generated bindings, so the framework was rebuilt: the zip is 124,304,738 bytes, SwiftPM checksum
`73713ef63ebc15a6465872c5b577b327c6ac3c74a7802af583d0fdbfa9bb21df`. It replaces the one under "Slices
and framework".

The comments in `crates/` move all three engine hashes:

| engine | before | after |
| --- | --- | --- |
| Apple | `06b82ea988f897b1` | `5608c1dac004215d` |
| Android | `0d54d3957b4a9bd8` | `fd9917aabee479f9` |
| .NET | `14854de99ed30441` | `6ce17a463fd0f826` |

Minors 4 and 5 stay deferred.
