# CU-I: integration

The merged catch-up holds together: 5,214 Rust tests pass, every replayed case matches, and no vector changed here. Three
rows are red: `engine-typecheck`, `packages-test` and `dotnet-parity`. All three were red before the catch-up started.
`packages-test` now fails in two places, the old one and a browser test that finds no browser through that row and passes
when it is told where one is. Running upstream's viewer tests on the Rust kernel found bugs
older than this catch-up, which we fixed. 21 of those 779 tests still don't pass, each with a cause we know.

## Rows

`scripts/rows.sh CU-I` ran every row at `fcd1658b6a`, on arm64. `c10a5c3b9b`, the commit after it, changes only
`rust-coverage.json`. `rust-coverage:check` was red in that full run, because the file had been measured with binaries of
earlier builds in `target/llvm-cov-target`. The review fixes came after it, and "After the review" below says which rows
ran again.

| Row | CU-C0 | Now | Cause of the difference |
|---|---|---|---|
| `cargo-test` | 4,860 in 449 binaries, 2 ignored | 5,214 in 466, 2 ignored | tests of the ports |
| `cargo-fmt`, `cargo-clippy` | clean | clean | |
| clippy on `epdf-web` for wasm32 | not a row | clean | |
| `plugin-conformance` | 91 | 97 | tests of the ports |
| `wire-contract` | 22 | 22 | |
| `vectors:check` | 128 files | 141 files | suites CU-V added |
| `replay:check` | 1,149, 1 ignored | 1,333, 1 ignored | the new suites |
| `coverage:check` | 87,933 of 92,398 statements | 90,589 of 95,108 | regenerated |
| `rust-coverage:check` | red, stale (CU-C0-D1) | current | regenerated, see below |
| `audit:kernel` | pass | pass | |
| `test:harness`, `plugin-typecheck` | 111; clean | 111; clean | |
| engine-conformance `:check` | 36 of 36 | 36 of 36 | |
| `engine-typecheck` | red | red, the same two `TS2352` | CU-C0-D4 |
| `node-addon-build`, `node-addon`, `wasm-build` | pass | pass | |
| `core-wasm-test` | 895, 1 skipped | 1,091, 1 skipped | tests of CU-W, and 32 of CU-I |
| `core-wasm-gc` | 18 | 23 | CU-W |
| `core-wasm-typecheck` | clean | clean | |
| `epdf-web` | 82 | 82 | |
| `packages-test` | 13,170, 1 failed, 23 skipped | 13,889, 1 failed, 34 skipped | upstream's new tests; the failure is CU-C0-D2; `strict-csp.test.ts` below |
| `packages-typecheck` | 102 of 102 | 102 of 102 | |
| `dotnet-parity` | red | red, the same way | CU-C0-D3 |

`packages/viewer/main/test/strict-csp.test.ts` came with upstream's diff. Its 11 tests are the 11 new skips: they need a
Chromium, turbo doesn't pass `PLAYWRIGHT_BROWSERS_PATH` on, and the image's browsers are in `/workspaces/ms-playwright`.
Run directly with that variable, all 11 pass. `pnpm test:csp` in `packages/rust-viewer-bundle` passes 11 of 11 against the
Rust bundle, and CI doesn't run it.

## Tests that failed now and then

We made each race happen with one sleep of 500 ms, fixed it, and took the sleep out (`23f1097e26`).

- `crates/epdf-viewer-host/src/sync.rs` counted the pending calls in one job and closed the document in the next, so a
  call could settle in between. Both are one job of the kernel thread now.
- `crates/epdf-viewer-host/tests/sync_storage_foreign.rs` read the storage status as soon as the edit resolved, but the
  storage thread notes it after that. The test waits for the status. It also opens the document with the default storage options instead of `quick()`'s
  200 ms limit, which a busy machine can exceed. What the test proves, a valid answer being stored, has no time in it.
- `crates/plugins/annotation/tests/ffi.rs` allowed no call beside the commit, and an engine answer may add an empty one.
  `assert_one_commit_after` still demands exactly one commit of the page.

## Generated files

No frozen vector changed. `coverage.json` and `rust-coverage.json` are new measurements. Delete
`target/llvm-cov-target` before measuring the second one: `cargo llvm-cov` counts the binaries of earlier builds too, and
our first two measurements were wrong that way while their check passed. The replay reaches 75,734 of 138,814 lines.

The C#, Kotlin and Swift bindings generate. At `8b17a9ba2a`, before the browser fixes below, C# builds without a warning and `EmbedPDF.Viewer.Tests` has 1,234 passes and
3 failures, on .NET 10 and 11: `AWrongPasswordParksTheTabAndAWrongUnlockIsPermissionDenied`,
`OpeningAndClosingAreObserved` and `ALockedOpenSaysNoPasswordWasGiven`, which wait for CU-NET to map
`DocumentEvent.IdChanged`. Gradle's `apiCheck` and the Swift build didn't run: the image has the Android SDK on amd64
only, and Swift needs a Mac. `scripts/check-api-coverage.py` passes for Kotlin. For Swift and C# it names 27 new and 4
moved Rust members that the wrappers have yet to account for.

## Evidence tests

`tooling/plugin-conformance/test/*.test.ts` had 782 tests at `5cc1a41818`, 11 of them red. The merged tip had 89 red. All
782 pass now (`1a805652b3`). The causes are #1307 (links open through the platform), #1317 (links, messages, submits and
the opening page), #1324 (the script policy), #1309 (print), #1329 (the file picker), and the two older catch-ups that
nobody re-pinned (CU-I-D2).

## Upstream's viewer tests on the Rust kernel

`scripts/cu-i/viewer-rust.sh` builds upstream's snippet door on the Rust kernel and runs `packages/viewer/main/test`
unchanged. Of 779 tests, 714 passed at first. Now 758 do.

| Fixed | Commit |
|---|---|
| A second viewer on a page: the browser used the test harness's stamp factory, which allows one kernel | `4ba1e021c9` |
| The snapshot tool: each read of a snapshot was a new object, so the page layer rendered until memory ran out | `98432faa07` |
| Members with no Rust side: `canOpenFiles`, `getTextItem`, `getFamilyOfCss`, `getWidgetFontCss`, annotation `duplicate` | `3b022d3661` |
| A command run with a `File` got its bytes, so a dropped PDF didn't open and an attachment had no name | `8c5a60a3c6` |
| A `PluginError` an app throws became `operation-failed` | `bf32592167` |

`packages/core-wasm/test/members.test.ts` compares every member of the kernel and of 20 plugins with upstream's, so the
next missing one fails a test.

What is left, 8 failures and 13 skips:

| Test file | Failed, skipped | Cause |
|---|---|---|
| `signature-trust.test.ts` | 4, 0 | CU-C8-D2 of the 2026-12-18 catch-up: `trustedCertificates()`'s result has no members here |
| `open-uri.test.ts` | 1, 0 | `identify` for cloud grants isn't ported (CU-I-D3) |
| `live-config.test.ts` | 1, 0 | a function in `appState` (CU-I-D3, accepted as C5-M3) |
| `plugins-config.test.ts` | 0, 5 | an app's own plugin with a `create` (CU-I-D3) |
| `page-without-zod.test.ts` | 0, 2 | needs `dist/index.js` of the npm door, which this build doesn't have |
| `components.test.ts`, `live-config.test.ts`, `shortcuts.test.ts` | 2, 6 | the element is defined only once the kernel's wasm has loaded, and these tests look at it right after the page loads (CU-I-D3) |

The last group passes when the page is given time to define the element. The shipped bundle has the same order, so its
users see that difference too. Only the two skips in `page-without-zod.test.ts` are this script's own limit.

## After the review

The review found two faults that a page can meet, and some smaller ones. `3376d1eac9`..`bc56ac0864` fix them, each with
a test that failed first.

| What was wrong | Fix | Test |
|---|---|---|
| An `<embedpdf-viewer src>` in the page's HTML stayed empty, with nothing in the console: the bundle defined the element before the kernel had loaded | `3376d1eac9` | `packages/rust-viewer-bundle/test/html-element.test.mjs` |
| Another viewer's `getTranslator()` replaced the first one's function, which was then released while the app held it | `fefb6a906a` | `packages/core-wasm/test/two-viewers.test.ts` |
| Starting a viewer dropped `labelParams` from what the other's `getSettings()` answers. The same cache kept every command definition after `destroy()` | `fefb6a906a` | the same file |
| A source that rejects with a `CancelledError` failed the open instead of cancelling it, and any error named `PluginError` counted as one | `db18c9778e` | `packages/core-wasm/test/plugin-errors.test.ts` |
| `onSnapshotChanged` told another object than `getSnapshot()` | `dde9acba7a` | `packages/core-wasm/test/snapshot.test.ts` |
| Destroying the first of two viewers kept its harness alive in the signature plugin's console sink. The annotation plugin did the same with the last one | `bc56ac0864` | `tests/live_console.rs` in both plugins |

A second review found that the bundle still showed nothing for an element that got a property, such as `config` or
`theme`, before it was defined. `8e3ab674e2` fixes it: the engine is registered first, and `initKernel()` resolves once the
element is defined. `html-element.test.mjs` has six more tests for it; five were red before, and the sixth checks that `initKernel()` resolves in time to listen for `epdf:ready`. `$file` and `$snapshot` joined the
marks that `packages/core-wasm/test/literal-keys.test.ts` checks. `core-wasm-test`, its typecheck, `test:csp` and
upstream's viewer tests ran again after it: 1,103 tests in `core-wasm-test`, four of them for the two marks, and the other numbers as before.

The bundle's fix costs a download: a page that imports it and shows no viewer has fetched the kernel's wasm.

These rows ran again at `bc56ac0864`, all green: `cargo-test` with 5,216 tests in 468 binaries, `plugin-conformance` 97,
`wire-contract` 22, `replay:check` 1,335, `core-wasm-test` 1,099, `core-wasm-gc` 23, `core-wasm-typecheck`, `epdf-web`
82, and fmt and both clippy runs. `test:csp` passes 11 of 11, and the bundle's new `test:browser` 9 of 9. CI runs neither.
Upstream's viewer tests give 758, 8 and 13 again, and the same eight fail. The other rows didn't run again.
`rust-coverage:check` asked for a new file because the fixes moved Rust lines, so we measured again from an empty
`target/llvm-cov-target`.

### State that two kernels share

We read every `thread_local!`, `static` and module-level variable in `crates/plugins/*/src/harness.rs` (and
`harness/`), `crates/epdf-web/src` and `packages/core-wasm/src`. Two were wrong, `TRANSLATOR_FN` of i18n and `PRINTED` of
commands, and both are fixed above. The rest are safe:

| State | Why two kernels can share it |
|---|---|
| `CONTROLLERS` in attachment, outline, render, search and selection; `REMEMBERED` in commands; `CHECK_ORDINALS` in signature and signature-core; `FIXTURES` in signature-core | only scripted cases use it, and a browser kernel names real signals and check ids |
| `INSTALLED` in stamp | only the `stamp-current` factory of the test harness, and the browser uses `stamp-live` |
| `DIAGNOSTICS` in form | only scripted cases, and a live build leaves the sink empty |
| `STAND_INS`, `TOOL_SPELLINGS`, `VECTOR_SAMPLES` in interaction | equal JSON gives an equal stand-in; keyed by a live `Weak<Tool>`; pushed and popped around one synchronous dispatch |
| `LOADER_REFS` in i18n | `LoaderRef::belongs_to` checks that the ref is live on that harness |
| Tokens in a `LazyLock`, `NULL` in ui-core | constants |
| The adapters' own fields (`Printed` in annotation, `live_loaders` in i18n) | `adapters()` makes them anew for each kernel |
| `ARMED`, `STARTED`, `DEPTH`, `AT_EXIT`, `UUID_SOURCE` in `crates/epdf-web/src/runtime.rs` | they belong to the one runtime of the wasm instance; `AT_EXIT` holds a `Weak` per kernel |
| Three `Once` in `crates/epdf-web/src/exports.rs` | the panic hook and two host functions, which look up the bridge that owns the id |
| `allHosts`, `nextHostId`, `pendingRelease`, `releaseScheduled`, `liveBridges` in `engine-bridge.ts` | host ids are unique on the page, and each has one owning bridge |
| `RustKernel`, `wasmMemoryBytes`, `tables`, `liveKernels` in `kernel.ts` | the loaded module, and collections keyed by kernel |
| `followed` in `app-functions.ts`, `pins` and `owners` in `sync.ts` | `WeakMap`s keyed by the app's own object |
| `hosts` in `plugins.ts` | the page's own functions, read when a plugin is made |
| Constant sets and tables | never written |

## Decisions

CU-I-D1 (`der.rs`), CU-I-D2 and CU-I-D3 are in [`decisions.md`](../decisions.md), and CU-W-D9 and CU-W-D10, the two web
divergences, in [`decisions-web.md`](../decisions-web.md).
