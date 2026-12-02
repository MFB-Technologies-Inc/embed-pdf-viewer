# CU-C8 decisions

Job CU-C8 (Swift) of the 2026-12-01 catch-up. Ledger lines are in [`../decisions.md`](../decisions.md);
the results are in [`../reports/CU-C8.md`](../reports/CU-C8.md).

## CU-C8-D1. A host worktree for the branch, a container worktree for the Rust rows

Decision: `research/catchup-2026-12-01-swift` was made with `git worktree add -b` at `7cea147b0`
(CU-C7's tip) in the host worktree `.claude/worktrees/c8-swift`, where every commit was made. A
second worktree on the same branch name in the container, `/workspaces/wt/CU-C8`, got the host's
changes since `7cea147b0` through `scripts/cu-c8/sync.sh` and ran fmt, clippy and the Rust tests
(`scripts/cu-c8/rust.sh`, target `/workspaces/target`, PDFium from CU-C7's
`/workspaces/wt/CU-C7/packages/engine/runtime/build/libpdfium`, the same runtime pin). `cargo fmt`
output came back to the host by `docker exec cat`.
Reason: Xcode and the simulators need the Mac; cargo for anything but the Apple targets stays in
the container (brief rule 1).
Cost: the container branch never gets a commit; it is a scratch copy CU-C10 removes.

## CU-C8-D2. `finish` and `can_finish` reach uniffi in this job

Decision: `SignatureHandle::finish(options, signer, cancel) -> SignatureFinishResult` and
`can_finish()` are added in `crates/plugins/signature/src/ffi/mod.rs`, with
`SignatureFinishOptions { field, signer, certify, lock, timestamp_authority }`,
`SignatureFinishLock::{Without, Fields { lock }}` and `SignatureFinishResult::{Signed { field,
result }, Incomplete { missing, invalid }}` in `ffi/records.rs` (`0fa0d2ade`). `signer` is a
per-call key, as `sign` takes it. CU-C7's hand-off listed this as CU-C8's work (its report, "What
CU-C8 (Swift) must add", item 3); at `7cea147b0` the handle had neither member. `mark` was already
optional on `SignatureSignInput` and `SignaturePrepareInput` (since `47940f726`), so nothing changed
there.
Reason: D-2 puts `finish()` in Swift, and Swift reaches the plugin only through uniffi.
Cost: Kotlin's and .NET's generated bindings gain the three types and two members too; neither
wraps them (D-2), and Kotlin's rows stay `pending` `phase-2-finish` (CU-C7-D6).

## CU-C8-D3. `lock` is an enum, so "left out" and `null` stay apart

Decision: upstream's `lock?: FieldLockSpec | null` has three states. `lock: None` is "left out"
(the signer's part), `Some(Without)` is `null` (no lock of `finish`'s own), and `Some(Fields {
lock })` is a lock, mapped to the plugin's `Option<Option<Value>>` in `into_core`. The record
follows `SignatureCallAuthority::Without`.
Reason: a plain `Option<SignatureFieldLock>` can't say `null`.
Cost: one more enum in every binding.

## CU-C8-D4. The incomplete answer carries the form plugin's own rows

Decision: `Incomplete { missing: Vec<FormField>, invalid: Vec<FormInvalidValue> }` uses
`epdf_plugin_form::ffi`'s records, so the signature crate's `uniffi` feature now turns on
`epdf-plugin-form/uniffi` (`crates/plugins/signature/Cargo.toml`), and `FormField::from_json` is
`pub` (`crates/plugins/form/src/ffi.rs`).
Reason: upstream's `SignatureFinishResult` lists `FormField` and `FormInvalidValue`, and the same
records already reach Swift through `validateValues`.
Cost: the two plugin crates' uniffi halves are now coupled; `APPLE_CRATES` is unchanged
(`apple-crates.py`: none missing, none extra), because `epdf-viewer-host` linked both already.

## CU-C8-D5. Swift names and defaults

Decision: `FormCapability.repeat(_:options:)` (`` `repeat` `` escaped) and `canRepeat(_:)`;
`SignatureCapability.finish(_:with:)` and `canFinish()`. `repeat` takes `options` with no default,
so the pages are always named, as CU-C7's fix round 1 made .NET; `FormRepeatOptions(pages:)` has no
default for `pages`. `finish` defaults its options to `SignatureFinishOptions()`, since upstream's
`finish(options?)` takes everything as optional, and its signer to `nil`, as `sign(_:with:)` does.
`repeat` is `@discardableResult`, so a caller may ignore the new widgets. Aliases: `FormRepeatOptions`,
`FormRepeatPages`, `FormRepeatAs`, `FormRepeatResult`, `SignatureFinishOptions`,
`SignatureFinishLock`, `SignatureFinishResult`. `repeatAs` keeps CU-C7-D3's name.
Reason: the file's existing calls set the labels; the pages rule is upstream's
(`packages/plugin/form/src/contract.ts:548`).
Cost: `finish()` with no argument picks a field for the caller, which is upstream's behaviour but
easy to call by accident.

## CU-C8-D6. The Apple slices are built locally at runtime `b1b66a3f9`

Decision: `scripts/cu-c8/slices.sh` (a copy of the 2026-11-30 script) cloned
`perf-compare/.work/fork/571ae44f4…` into `fork/b1b66a3f957ba1f3a70130d5d5b7770a020be7d5/`,
checked out `b1b66a3f9` from `~/repos/embed-pdf-runtime` and built `ios-arm64`, `ios-sim-arm64`,
`darwin-static-arm64` and `darwin-static-x64`. The tarballs and `SHA256SUMS` are in
`~/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/apple/`, beside CU-C7's Android slices.
`slice-exports.sh` now expects exactly one added export, `EPDFForm_HasFieldValuesList`.
Reason: the merge's slices are on no release until CU-C9 publishes `runtime-<sha>`.
Cost: the framework tested here is built from slices only this machine has.

## CU-C8-D7. The base runs on the pinned engine, the head on the local framework; the pin stays

Decision: base is `8981b9b5d` in `.claude/worktrees/c7-base-mac` (detached), fixtures copied by
`fixtures.sh`, `swift-tests.sh … download` on the pinned `apple-engine-2cd1bce46da85ad5` (the
hash of that tree). Head is the branch with `EMBEDPDF_PREBUILT_ENGINE=local` on the framework
`build-xcframework.sh` built from CU-C8-D6's slices. `Package.swift` still pins
`apple-engine-2cd1bce46da85ad5`.
Reason: no earlier report records Swift numbers at `8981b9b5d`; re-pinning is CU-C9's.
Cost: until CU-C9 publishes `apple-engine-1fb0d28e6ba54c06` (the head tree's hash) and re-pins, the
branch's Swift package builds only against a local engine.

## CU-C8-D8. The native form layer shows a repeated field on every page

Decision: no change to `FormLayerModel`. `FormLayerModelTests.aFieldRepeatedAsBoxesGetsABoxOnEveryPage`
repeats a text field as boxes onto all six pages of `report.pdf` with the model started and every
page loaded: each page then holds one item of the field, each with its own widget, and text
committed in the last page's box is the field's value. The model reads its loaded pages again on
the form's field events (`platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift:403`), and the test shows `repeat` sends one.
Reason: the plan's #62 check passes as the layer is.
Cost: a page loaded after the repeat isn't covered by this test, but `load` reads the page fresh.
