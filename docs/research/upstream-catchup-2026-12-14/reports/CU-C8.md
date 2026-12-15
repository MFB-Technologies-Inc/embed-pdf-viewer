# CU-C8: browser, Kotlin and .NET wrappers

`doc.sync` is on all three platforms. Each has the two open options (`sync`,
`annotationNamePrefix`), the change listener, `apply` with `author` and `origin`, `snapshot`,
`keyOf` and `refOf`, and the three tests the plan asks for, all passing. The two-tab browser check
passes. No regression row is worse than at `5631b99d9`, apart from three timing failures that pass
alone (below). `win-x64` was not run.

One new divergence needs the user, CU-C8-D1: the browser's `documentSync` calls answer plain
promises, so they can't be aborted as upstream's `AbortablePromise` can. CU-C6-D2, the fork's
rehearsal open that drops `sync`, is unchanged and still a gate item.

## Commits

On `research/catchup-2026-12-14-plugins`, container worktree `/workspaces/wt/CU-C8`, after
`5631b99d9`.

| Commit | Summary |
|---|---|
| `2172ad44a` | `feat(viewer-host): doc.sync on the native engine and its UniFFI surface, sync and annotationNamePrefix on open (D-1, CU-C8)` |
| `428d3a642` | `feat(core-wasm): documentSync through the Rust kernel, and the bridge onSyncChange (D-1, CU-C8)` |
| `0405cca3d` | `feat(android): DocumentSync, sync and annotationNamePrefix on open, the sync error codes (D-1, CU-C8)` |
| `23b9d12c4` | `feat(dotnet): DocumentSync, Sync and AnnotationNamePrefix on open, the sync error codes (D-1, CU-C8)` |
| `8f5a0ecdc` | `chore(android): apiDump for DocumentSync and the two open options (CU-C8)` |
| `71a4dbd60` | `chore(dotnet): account the form when_synced host lens in the C# coverage manifest (CU-C8)` |
| `591e7019b` | `style(viewer-host): the sync request readers go above the test module, for clippy (CU-C8)` |
| the commit that adds this file | CU-C8 report, decisions, results and scripts |

## The surface

| Upstream | Browser (`packages/core-wasm`) | Kotlin | .NET |
|---|---|---|---|
| open `sync`, `annotationNamePrefix` | engine options of `documents.open` | parameters on every `open` | `OpenDocumentOptions.Sync`, `.AnnotationNamePrefix` |
| `doc.sync` | `documentSync(kernel, documentId)` | `PdfViewer.sync(document)` | `PdfViewer.GetSync(document)` |
| `onChange` | `onChange(handler)` | `observeChanges()`, a `Flow` | `ObserveChangesAsync()`, an awaited stream |
| `apply` | `apply(change, options)` | `apply(change or snapshot, options)` | `ApplyAsync`, `ApplySnapshotAsync` |
| `snapshot`, `keyOf`, `refOf` | the same names | the same names | `SnapshotAsync`, `KeyOfAsync`, `RefOfAsync` |
| text form | upstream's own functions | `stringifySyncChange`, `parseSyncChange` | `DocumentSync.StringifyChange`, `.ParseChange` |

Kotlin and .NET run on the Rust engine through `crates/epdf-viewer-host/src/sync.rs`. The browser
runs the Rust kernel (`epdf-web`) over the TypeScript engine, because no Rust engine is in the wasm
payload (CU-C6-D10).

## Tests

Each platform has the same three tests: sync off answers `sync-disabled`, a record from one
document applied to a second copy shows the annotation, and an author without rights is refused.

| Platform | File | GREEN |
|---|---|---|
| Rust, under Kotlin and .NET | `crates/epdf-viewer-host/tests/sync.rs` | 3 of 3 |
| Browser | `packages/core-wasm/test/document-sync.test.ts` | 3 of 3 |
| Kotlin | `platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SyncTest.kt` | 3 of 3 |
| .NET | `platforms/dotnet/EmbedPDF.Viewer.Tests/SyncTests.cs` | 3 of 3 on `net10.0` and on `net11.0` |

RED is by mutation (CU-C8-D3, `scripts/cu-c8/mutate.py`). Opening every document with sync fails
the first test, dropping the option fails the other two, and applying without the author fails the
author test because the record is written. All 12 tests fail under their mutant on every platform;
the reasons are in [`../results/CU-C8-red-green.tsv`](../results/CU-C8-red-green.tsv).

## Two tabs (ruling R-2)

`scripts/cu-c8/two-tab/two-tab.sh` opens `hello_world.pdf` with `sync: true` in two tabs of headless
Chromium in the container and passes the changes between them as text on a `BroadcastChannel`.

1. Tab A draws a square; tab B shows it under the same key.
2. Tab B moves it 40 points; tab A shows it moved.
3. Tab A undoes its create. The peer's move stays in both tabs, which is upstream's rule
   (`sync-undo.test.ts`).
4. As a control, A draws a second square, B shows it, and A undoes it. It is gone in both.

No apply failed and neither page logged an error
([`../results/CU-C8-two-tab.json`](../results/CU-C8-two-tab.json)). What this covers is the Rust
kernel, its annotation and history plugins and the bridge, over the TypeScript engine (CU-C8-D6).
The same undo rules on the Rust engine are `crates/epdf-engine/tests/sync_undo.rs`.

## Rows

The start is `ts0` for `packages/**`, run by this job at `5631b99d9`, and CU-C7's numbers for the
other shared rows. The platform suites were not run at `237155ff0f`. From there to this head,
`git diff` adds 3 test attributes under `platforms/android` and 3 under `platforms/dotnet` and
removes none, and no test in either suite fails at the head.

| Row | Start | CU-C8 |
|---|---|---|
| `cargo test --workspace` | 4,194 passed, 0 failed, 2 ignored | 4,197 passed, 0 failed, 2 ignored |
| engine `:check` | 36 of 36 | 36 of 36 |
| plugin checks | 2 of 4 (CU-C3-D2) | 2 of 4, the same two |
| `replay:check` | 16,178 cases, 125 files | 16,178 cases, 125 files |
| clippy `-D warnings` | clean | clean at `591e7019b`; it failed at `71a4dbd60` (`items_after_test_module`) |
| `packages/**` | 11,725 passed, 6 failed, 24 skipped | 11,724 passed, 7 failed, 24 skipped |
| core-wasm vitest | 248 of 248 | 251 of 251 on the second run, 250 on the first |
| `test:gc`, core-wasm typecheck | 16 of 16, clean | 16 of 16, clean |
| `epdf-web` | 82 passed, 14 binaries | 82 passed, 14 binaries |
| Kotlin coverage, its unittest | 910 (762 ported, 148 exclusions), unittest not run | 911 (762 ported, 149 exclusions), OK |
| Kotlin `test-command-context.sh` | not run | exit 0 |
| Kotlin JVM tests | not run | 1,101 tests, 0 failures, 1 skipped |
| `apiCheck` | not run | passes |
| AAR, 16 KB checks | not run | builds, 47,191,568 bytes; every `.so` at `0x4000`, test APK aligned |
| Android emulator, Pixel_4, 16 KB pages | not run | 19 of 20 |
| `EmbedPDF.Tests`, linux-arm64 and linux-x64 | not run | 36 of 36 per framework on each |
| `EmbedPDF.Viewer.Tests`, both Linux RIDs | not run | 1,189 passed, 5 skipped of 1,194 per framework |
| `EmbedPDF.Models.Tests`, both Linux RIDs | not run | 163 passed, 1 skipped per framework |
| parity self-test, packaging unittest | not run | 16 on each RID, OK |
| C# API coverage | not run; the first head run failed on `when_synced` (CU-C8-D9) | 912 (762 ported, 150 exclusions) |
| `pack.sh`, `validate.sh` | not run | PASS on linux-arm64, linux-x64, osx-arm64, osx-x64 |
| `check-dotnet-engine.sh` | not run | Mac exit 1, container exit 69 |
| win-x64 | not run | not run: there is no Windows machine here |

Failures, by cause:

- `packages/**`: five are on CU-C3's list (two OCSP interop tests, three viewer emulation
  timeouts). The other two are load-dependent. `small-screens.test.ts > slides in with its layer
  still` failed at `5631b99d9` and here, and the file passed 16 of 16 alone. CU-C3 saw the same
  test fail at `237155ff0f`. `lazy-features.test.ts > opens without fetching anything once fetched`
  is CU-C3-D5; it passed alone here, 3 of 3. CU-C3 never saw that one fail at `237155ff0f`.
- core-wasm: `kernel.test.ts > a change after a quiet frame notifies in a microtask` read 2
  notifications for 1. It needs five tasks inside one frame, so a slow container fails it. The file
  then passed three times alone (25 of 25) and in the second full run.
- Emulator: `DeviceKeyStoreTest.aKeyThatNeedsTheUserIsPermissionDeniedUserNotAuthenticated` wants a
  secure lock screen the AVD doesn't have, as on 2026-12-07.
- `check-dotnet-engine.sh` exits 1 because the head's runtime isn't published, which is CU-C9's
  step, and 69 in the container because it has no `GH_TOKEN`.
- The five skipped .NET viewer tests are the signature route tests and need a helper server.

The context row's summary also lists `embedpdf: tests=3 failures=1`. That is the last RED run's
result file, left in the build directory; the context row doesn't run that module.

The `pack.sh` and `validate.sh` rows, the AAR and the emulator ran at `23b9d12c4` (linux-arm64),
`8f5a0ecdc` (osx) or `71a4dbd60` (linux-x64, AAR). The only Rust change after them is `591e7019b`,
which moves two functions within `crates/epdf-viewer-host/src/native_engine.rs`. After it we reran
clippy and the `epdf-viewer-host` tests, not the packages.

## For CU-C9

The Swift records come from the same `crates/epdf-viewer-host/src/sync.rs`. Swift's coverage check
still fails on `crates/plugins/form/src/read/fields.rs::when_synced`; the C# entry in `71a4dbd60`
has the wording, and the Kotlin manifest needs the same entry once Swift's has it, because the
Kotlin check reads Swift's list. No engine pin changed (CU-C8-D10). The head's hashes are Android
`8af4b75574ec7b4e` and .NET `274385a154d65189`.
