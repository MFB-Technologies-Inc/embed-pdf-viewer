# Apple

The `EmbedPDF` Swift package opens, renders, searches, annotates, fills and signs PDF documents on
iOS 17 and macOS 14 or later, with a SwiftUI reader on top.

## Install

Add the repository to your `Package.swift` at an exact release, then depend on the products you
use: `EmbedPDF` always, `EmbedPDFModels` for the observable models, and `EmbedPDFUI` for the
SwiftUI views.

```swift
.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-viewer", exact: "0.0.0-swift.15")
```

SwiftPM downloads the prebuilt engine, about 332 MiB, so nothing builds Rust. It needs Xcode 27.1
or later.

## Quick start

Here `url` is the PDF to open. [Getting started](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/GettingStarted.md)
walks through each line.

<!-- A copy of the shown part of EmbedPDF/Snippets/GettingStarted/SearchADocument.swift, which
     the docs build compiles. Copy it again when that snippet changes. -->

```swift
import EmbedPDF

let viewer = try PDFViewer(ViewerConfigBuilder().search(SearchConfig()))
try await viewer.start()

let document = try await viewer.open(try Data(contentsOf: url), name: "Sample.pdf")
print("\(document.pageCount) pages")

// Each plugin you turned on is reached through a capability for one document.
let search = try await viewer.search(for: document)
for hit in try await search.findAll(SearchQuery(text: "invoice")) {
  print("page \(hit.pageIndex + 1): \(hit.snippet?.matched ?? "")")
}

try await viewer.destroy()
```

## Documentation

The full documentation, with the API reference, is at
<https://mfb-technologies-inc.github.io/embed-pdf-viewer/swift/>. Its source is the three DocC
catalogs under `EmbedPDF/Sources/`, and these are its articles:

- [Getting started](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/GettingStarted.md)
- [Opening and saving documents](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/OpeningAndSaving.md)
- [Concepts](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/Concepts.md): coordinates, identity,
  permissions, events, errors, cancelling and profiling
- [Plugins](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/Plugins.md)
- [Text](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/Text.md): search and selection
- [Annotations](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/Annotations.md): drafts, links,
  measurement, stamps and redaction
- [Forms and signatures](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/FormsAndSignatures.md)
- [Pages, outline, attachments, metadata and history](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/DocumentStructure.md)
- [Moving from 0.0.0-swift.4](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/MigratingFromSwift4.md)
- [Names that overlap Apple frameworks](EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/NameCollisions.md)
- [Using the models with UIKit and AppKit](EmbedPDF/Sources/EmbedPDFModels/EmbedPDFModels.docc/UsingModelsWithUIKitAndAppKit.md)
- [The reader in one view](EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/ReaderView.md)
- [Building your own reader](EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/Components.md)

Build the archives with `platforms/apple/docs.sh` on a Mac with Xcode. It builds each target's
macOS archive with warnings as errors, which are the archives to publish, and an iOS build that
`--coverage` reads. The iOS build is never strict, because Xcode doesn't resolve snippets.

## Working on this package

The rest of this file is for people changing the package in this repository.

### The engine pin and local modes

Both manifests pin the engine release `apple-engine-d180c7cfc165e8bc`:
`platforms/apple/EmbedPDF/Package.swift:9` and the repository-root
`Package.swift:16`. SwiftPM downloads that binary by default, so nothing builds
Rust, and the package's tests and the demo run on it.
`bash platforms/apple/check-apple-engine.sh` reports the pin as current for
this tree.

Two local modes remain for engine work: `EMBEDPDF_LOCAL_ENGINE=1` builds
against the source engine and `EMBEDPDF_PREBUILT_ENGINE=local` against a
locally packaged framework. [Where the engine comes from](#where-the-engine-comes-from)
has both. The local source recipe:

```bash
bash platforms/apple/build-xcframework.sh
cd platforms/apple/EmbedPDF
EMBEDPDF_LOCAL_ENGINE=1 xcodebuild test -scheme EmbedPDF-Package -destination 'platform=iOS Simulator,id=<UDID>'
```

When two simulators share a name, `name=` is ambiguous. Pass the device's id
instead, from `xcrun simctl list devices`:
`-destination 'platform=iOS Simulator,id=<UDID>'`.

### The internal target and generated files

`EmbedPDFBindings` is the internal target under the three products, holding the uniffi
Swift for every crate in the archive: `epdf_uniffi`, `epdf_ffi` and
`epdf_viewer_host` today, and each plugin's `ffi` module as it lands. It
compiles in Swift 5 mode, because generated code isn't ours to make strict
concurrency clean. The handwritten targets use Swift 6 mode.

`Package.swift` and the handwritten sources and tests are tracked. The
XCFramework, `Sources/EmbedPDFBindings/` and every `Tests/*/Fixtures/` are
generated, and `platforms/apple/.gitignore` keeps them out of the repository.
The packaged engine ZIP is approximately 332 MiB with all four slices.
Generated bindings and binaries are verified build outputs, not reviewable
handwritten sources.

### Products, and why the generated layer isn't one

The package exports three products, `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI`
(`platforms/apple/EmbedPDF/Package.swift:18-20`, and the repository-root `Package.swift:9-11`).
`EmbedPDFBindings`, the UniFFI-generated Swift, is a target only. Use `PDFViewer` and its typed
capabilities. For a field the typed layer doesn't cover, use the JSON-string entry points, which
take the engine's own payload: `ViewerConfigBuilder.annotation(settingsJSON:)`, the annotation
`update(_:_:)` field bag (`patchJSON`), and the form `create(draftJSON:)`, `update(_:patchJSON:)`
and `addWidget(to:placementJSON:)` overloads. Needing the raw generated API means asking us for a
typed member, not importing the bindings.

We decided against an `EmbedPDFBindings` library product, on 2026-11-10. It would make all 710
public generated types API. Every Rust change to a record, method or callback interface would then
be a break consumers see, where today only the 539 types that `EmbedPDF` re-exports are. It would
also leave the module half-usable: the linker settings (`c++`, `CoreFoundation`, `CoreGraphics`,
`Foundation`, and `AppKit` on macOS) live on the `EmbedPDFBindings` target in the source layout
(`platforms/apple/EmbedPDF/Package.swift:36-42`), but in the binary layouts that target is a
`.binaryTarget` with no settings, and the loop that adds them
(`platforms/apple/EmbedPDF/Package.swift:135-143`) only touches `EmbedPDF`. The root manifest
declares the same settings inline on its `EmbedPDF` target (`Package.swift:23-29`). A
direct importer of the binary would have to repeat them. We'll revisit this
if a typed member can't cover a real use.

This isn't a hard wall. `EmbedPDF` writes `public import EmbedPDFBindings` in the files that
re-export, so a client that imports only `EmbedPDF` sees the generated types below, and
`ProductsTests` fails if either manifest gains a `.library`. We checked by compiling a file that
imports only `EmbedPDF` and names each of the 710 generated public types unqualified:

- 539 resolve, through the same-name `public typealias X = EmbedPDFBindings.X` lines in
  `Sources/EmbedPDF/Exports.swift` and `Sources/EmbedPDF/Plugins/*.swift`. (The deprecated
  `PDFDocument` and `Annotation` aren't among them: they alias `DocumentInfo` and
  `AnnotationRecord`.) `RenderSnapshot` also resolves, but to the handwritten
  `EmbedPDF.RenderSnapshot` (`Plugins/Render.swift:58`), not the generated type.
- 170 don't: `ViewerHost`, `CancelToken`, `Subscription` and `PdfError`, 60 `*Handle` and
  `*HandleProtocol` types, 22 `*EventListener` types, 45 `*Impl` types, 17 other `*Protocol`
  types, and 22 more records and callback types such as `PdfEngine`, `RenderBatch` and
  `ViewerDelegate`.

Three of the names that resolve are there so you can write your own fetcher: `DocumentFetcher`,
`DocumentFetchCompletion` and `DocumentFetchCancellation`, aliased in
`Sources/EmbedPDF/Exports.swift`. They are the types in `PDFViewer.init(_:documentFetcher:)` and
`URLSessionDocumentFetcher.fetch(url:completion:)`, so a conformer imports only `EmbedPDF`.
`FetcherExportTests` compiles one and opens a URL document through it. The cost is that all three
are generated types, so their shape follows the engine's interface, not a protocol we wrote.

Could UniFFI hide the generated layer instead, so we'd get this by construction? Not with 0.32.0,
the version pinned as `=0.32.0` in `crates/uniffi-bindgen/Cargo.toml:14`, each plugin crate
(for example `crates/plugins/form/Cargo.toml:44`) and `Cargo.lock:2343-2344`. The Swift `Config`
(`uniffi_bindgen-0.32.0/src/bindings/swift/gen_swift/mod.rs:167-189`) has `module_name`,
`ffi_module_name`, `generate_immutable_records`, `omit_argument_labels`, `exclude`, `rename` and
the conformance switches, but no access-level option. The templates write `public` literally
(`RecordTemplate.swift:5,11,16`, `EnumTemplate.swift:5`, `ObjectTemplate.swift:68`,
`TopLevelFunctionTemplate.swift:1`, `Protocol.swift:2`). Hiding the types means rewriting the
generated files after `uniffi-bindgen generate`, and then `Exports.swift` and the hand-written
layer, which re-export and conform them publicly, stop compiling.

### Where the engine comes from

`Package.swift` gets the engine one of three ways, chosen by environment variables when the
manifest is evaluated:

- By default, SwiftPM downloads `EmbedPDFBindings.xcframework.zip` from the `engineRelease`
  release on `MFB-Technologies-Inc/embed-pdf-viewer` and verifies it against `engineChecksum`. Nothing
  builds Rust. Releases before `apple-engine-8a472a28bcfb9c14` (and that one) live on
  `MFB-Technologies-Inc/embed-pdf-runtime`; every pin since downloads from this repository.
- `EMBEDPDF_PREBUILT_ENGINE=local` uses the same binary target, read from
  `EmbedPDF/EmbedPDFBindings.xcframework`, which `package-engine-framework.sh` writes.
- `EMBEDPDF_LOCAL_ENGINE=1` is the source layout above: `EmbedPDFFFI.xcframework` plus the
  generated Swift as a source target. `EMBEDPDF_EXPERIMENTAL_BRIDGE=1` implies it. It's the only
  mode with `EmbedPDFBindingsSmokeTests`, because `@testable import` can't see into a binary.

The downloaded engine needs Xcode 27.1 or later: its `.swiftinterface` was written by Swift 6.4
with `-language-mode 5`, and only the Xcode 27.1 toolchain has been checked against it.

The pin goes stale whenever an input to the engine hash changes. There are two
kinds. One is source: the tracked files of each crate the engine links and of
`crates/uniffi-bindgen`, and the commit of `packages/engine/runtime/runtime-src`.
The other is the build inputs `platforms/apple/apple-engine-hash.sh:36-46`
lists: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, four scripts under
`platforms/apple` and `perf-compare/scripts/build-arm.mjs`. `bash
platforms/apple/check-apple-engine.sh` hashes the tree with `apple-engine-hash.sh` and compares
the result with `engineRelease`. Exit 0 means the pin is current. Exit 1 means it's stale and
nothing is published for this tree yet. Exit 2 means the release exists and only the
`Package.swift` bump is missing. Codes 64, 69 and 70 are errors, not verdicts: bad arguments or
manifest, `gh` failing, the hash failing.

To publish:

```sh
node scripts/publish-engine-payload.mjs --dry-run --only apple
node scripts/publish-engine-payload.mjs --only apple
```

It wants a clean, committed tree, since the release notes record `HEAD`. It first checks
`APPLE_CRATES` in `apple-engine-hash.sh` against what `epdf-viewer-host` links according to
`cargo metadata`, and stops on a mismatch. On exit 1 it builds the fork's `ios-arm64` and
`ios-sim-arm64` slices (cached under `perf-compare/.work`, or `PERF_WORK_DIR`), then runs
`build-xcframework.sh` and `package-engine-framework.sh`. Then it runs the `EmbedPDF-Package`
tests against the packaged framework with `EMBEDPDF_PREBUILT_ENGINE=local`, so a broken framework
never reaches a release. Last, it creates `apple-engine-<hash>` with the zip and its `.sha256`, and
rewrites `engineRelease` and `engineChecksum`. On exit 2 it builds nothing and pins from the
release's `.sha256`. `--dry-run` does everything except create the release and rewrite the
manifest.

The test run uses the simulator named iPhone 17. When two share that name, set
`EMBEDPDF_TEST_DESTINATION='platform=iOS Simulator,id=<UDID>'`.

Either way the script leaves `platforms/apple/EmbedPDF/Package.swift` modified for you to commit.
That costs a window: on the commit the release was built from, `check-apple-engine.sh` exits 2.
It has to. The release names a commit, and that commit can't contain its own checksum.

### Plugin plans

Each plugin's Swift surface was built from a plan under `docs/superpowers/plans/`:

| Plugin | Plan |
|---|---|
| metadata | `2026-10-01-swift-package.md` Task 6 |
| search | `2026-10-01-swift-package.md` Task 7 |
| render | `2026-10-01-swift-package.md` Task 8 |
| interaction | `2026-10-06-swift-plugins/01-interaction.md` |
| feedback | `2026-10-06-swift-plugins/01-interaction.md` |
| stage | `2026-10-06-swift-plugins/02-stage.md` |
| selection | `2026-10-06-swift-plugins/03-selection.md` |
| link | `2026-10-06-swift-plugins/04-link.md` |
| annotation | `2026-10-06-swift-plugins/05-annotation.md` |
| history | `2026-11-06-swift-api-plugin-parity.md` |
| outline | `2026-11-06-swift-api-plugin-parity.md` |
| attachment | `2026-11-06-swift-api-plugin-parity.md` |
| form | `2026-10-06-swift-plugins/06-form.md` |
| redaction | `2026-10-06-swift-plugins/07-redaction.md` |
| measurement | `2026-10-06-swift-plugins/08-measurement.md` |
| stamp | `2026-10-06-swift-plugins/09-stamp.md` |
| page-edit | `2026-10-06-swift-plugins/10-page-edit.md` |
| view-manager | `2026-10-06-swift-plugins/11-view-manager.md` |
| shell | `2026-10-06-swift-plugins/12-shell.md` |
| i18n | `2026-10-06-swift-plugins/13-i18n.md` |
| commands | `2026-10-06-swift-plugins/14-commands.md` |
| actions | `2026-10-06-swift-plugins/15-actions.md` |
| signature | `2026-10-06-swift-plugins/16-signature.md` |

### Tests that pin documented behaviour

The articles state behaviour these tests hold in place:

- `DisabledPluginTests` checks every accessor refuses a plugin left out of `ViewerConfig`, and
  fails when `ViewerConfig` gains a plugin without a row.
- `ViewerConfigBuilderTests` fails when `ViewerConfig` gains a field the builder lacks.
- `TaskEntryPointTests` fails when a member of `PageNavigator`, `PageZoom` or `ToolSwitcher`, or
  the capability member it forwards to, disappears or changes signature.
- `FetcherExportTests` compiles a `DocumentFetcher` conformer that imports only `EmbedPDF` and
  opens a URL document through it.
- `AnnotationKindDraftTests` writes every typed draft and patch member through the engine and
  fails if one doesn't come back.
- `AliasRemovalTests` fails if `PDFDocument` or `Annotation` is deleted early or its message
  stops saying it will be removed.
- `Tests/EmbedPDFUITests/StageReaderModelTests.swift` pins the long-press pan:
  `aTapThatMovesWithinTenPointsLeavesADoubleTapZooming` and
  `withPanBeginsOnMovementThePanStartsAtTheCrossingWithNoJump` with
  `StageReaderModel.panBeginsOnMovement` on, and `aZeroTranslationChangeBeginsAPanByDefault` with
  it off.
- `aForwardedDragUnderTheInkToolCreatesInk` in
  `Tests/EmbedPDFModelsTests/StagePointerForwarderTests.swift` pins one ink annotation after the
  lift.
- `neighboursShareTheGapBetweenThem` in `Tests/EmbedPDFUITests/FormLayerTests.swift` pins the
  form layer's halfway rule. `FormLayer.hitOutsets(of:minimum:)`, which is `package` access, sets
  the reach.
- `EmbedPDFDemoUITests/FormLayerTests.swift` drives the form layer in the demo, which opens
  `form_fields.pdf` with `.forms` when launched with `--form-fields`.

### What the script assembles

Per slice, `libtool -static` merges `libepdf_viewer_host.a` with the fork's
`libembedpdf.a` into one archive, because `xcodebuild -create-xcframework` takes
one `-library` per platform. The fork halves come from
`packages/engine/runtime/build/libpdfium/{ios-arm64,ios-sim-arm64}`, put there by
`scripts/fetch-libpdfium.sh` reading `engine-runtime-build.local.json`. There is
no download: those entries are `file://` URLs into a local fork checkout, per
the standing decision not to cut fork releases.

The headers and the Swift are regenerated from the built library on every run
rather than checked in. uniffi's proc macros are the only thing that knows the
current shape of the API, and a hand-kept copy drifts without saying so.

Bindgen runs in library mode against the simulator's static
`libepdf_viewer_host.a`, and uniffi 0.32 reads the metadata straight out of the
archive, so no dylib is needed. It writes one `*FFI.h` and one
`*FFI.modulemap` per crate, and the script concatenates the maps into the
single `module.modulemap` the XCFramework wants. A crate only shows up if the
archive links it: rustc leaves an unreferenced dependency out of a staticlib,
which is why `crates/epdf-viewer-host/src/lib.rs` names `extern crate
epdf_uniffi`. Without that line the bindings come out with no `PdfEngine` and
the smoke tests don't compile.

### What the generated Swift gives the facade

Records conform to everything the facade needs to re-export them. uniffi 0.32
declares `public struct DocumentInfo: Equatable, Hashable` and
`public struct PageRef: Equatable, Hashable`, each followed by
`extension DocumentInfo: Sendable {}` inside `#if compiler(>=6)`. Every record
and enum in the three generated files has the same shape, so the facade needs
no `@retroactive @unchecked Sendable` lines.

Cancelling a Swift `Task` does not cancel the Rust call. The generated
`uniffiRustCallAsync` awaits each poll in a bare `withUnsafeContinuation`, with
no `withTaskCancellationHandler` around it, and only calls `freeFunc(rustFuture)`
from a `defer` once the future reports ready. The headers declare the
`ffi_*_rust_future_cancel_*` functions, but the generated Swift never calls
them. So the Rust future runs to completion, and abort-on-drop in `epdf-ffi`
never fires from Swift. Task 7's `searchCancelsWhenTheTaskIsCancelled` therefore
needs the plan's fallback: a `CancelToken` object passed to every
promise-returning export and cancelled from `withTaskCancellationHandler` in the
facade's `bridged`. The cost is one extra parameter on every such export.

### The smoke test

`Tests/EmbedPDFBindingsSmokeTests/SmokeTests.swift` asserts exactly what
`crates/epdf-uniffi/tests/native_surface.rs` asserts, deliberately. The Rust
test already covers the logic on the host; what only an iOS process can say is
that the XCFramework links, loads and runs there against the simulator slice of
the fork's PDFium. Keeping the assertions identical means a divergence between
the two is a distribution problem and nothing else.

Results, 2026-09-23, Xcode 27.0, iPhone 17 simulator (iOS 26.0): 8 tests, 0
failures, 0.28s.

Results, 2026-10-01, with the archive built from `epdf-viewer-host`: 8 tests, 0
failures, 0.60s.

This is a test bundle rather than an app with a screen. A bundle runs on the
simulator's real iOS runtime through the same dyld path an app uses, and it
runs unattended, which an app with a button does not. What it does not cover is
a physical device: code signing and the hardened runtime are only exercised
there, and Phase 1's device run still needs a device and a signing identity.

### One thing this shook out

`PdfError` carried `#[uniffi(flat_error)]`. Flattening keeps the fields on the
Rust side and lowers only the `Display` string, so `native_surface.rs` went on
matching `PdfError::Engine { code, .. }` while Swift received `case
Engine(message: String)` and no `code` at all. Every facade contract that says
"match on the code and prompt for a password" was unimplementable, and nothing
in the Rust test suite could notice. Removing the attribute gives Swift `case
Engine(code: String, detail: String)`.

The cost of removing it is that every field on every error variant now has to be
an FFI type, so an error can no longer carry an arbitrary Rust payload. That is
the right trade here and worth knowing before adding a variant.

### What `import EmbedPDF` exposes

`EmbedPDF` re-exports the generated records through one `public typealias` each
in `Exports.swift`, and Swift rejects that over an `internal import`: with
`internal import EmbedPDFBindings` the compiler reports "type alias cannot be
declared public because its underlying type uses an internal type", and a public
signature in `PDFViewer.swift` that uses an alias reports "'DocumentInfo' aliases
'EmbedPDFBindings.DocumentInfo' and cannot be used here because
'EmbedPDFBindings' was not imported publicly". So `Exports.swift` and
`PDFViewer.swift` use `public import EmbedPDFBindings`, and every other file
keeps `internal import`.

The cost is that the generated records, enums and callback protocols
re-exported by `Exports.swift` and `Plugins/*.swift` become API. `ViewerHost` and the plugin
handles don't resolve from `import EmbedPDF` alone; see "Products, and why the generated layer
isn't one". The supported API is
`PDFViewer` and the capabilities; anything else from the bindings module is
unsupported and can change with every regeneration.

### The demo app

`EmbedPDFDemo/` is a small SwiftUI app over the one-call reader. A
`PDFReaderModel` opens `report.pdf` on launch and a `PDFReaderView` shows it,
with the package's search bar, long-press text selection and link taps. The
demo adds a `ToolPicker` with the default tool and ink, and a label with the
last link activation. Its model is made with
`configure: { $0.metadata().history().outline().attachment() }`, and those four
plugins back the rest: standard and custom document metadata, undo and redo
for the "Add note" button and the ink tool, bookmark navigation and editing,
and attachment import and export. Native Files sharing exposes its Documents
folder. The open menu takes a PDF from Files or one of two bundled samples.
`encrypted-hello.pdf` shows the reader's password prompt; its password is
`hôtel`.

The Xcode project is generated by Tuist from `Project.swift` and isn't checked in.
`mise.toml` pins the Tuist version. The demo builds against the engine the
package resolves. By default that's the pinned download, `engineRelease` at
`platforms/apple/EmbedPDF/Package.swift:9`, so nothing builds Rust first.
`EMBEDPDF_LOCAL_ENGINE=1` and `EMBEDPDF_PREBUILT_ENGINE=local` select a local
engine instead.

```sh
cd platforms/apple/EmbedPDFDemo
tuist generate
```

It signs ad hoc, which is enough for the simulator. A device run needs a development team
in `Project.swift`.

### Profiling the demo app

`EmbedPDF` emits `os_signpost` intervals under Points of Interest (subsystem
`com.embedpdf`): `open`, `pages`, `search`, `hits`, and `renderPage` split into
`renderPage.rust` (the call into Rust, including the kernel and engine threads) and
`renderPage.cgImage` (wrapping the pixels). They show up in any Instruments template that
has the Points of Interest track, Time Profiler included.

`EmbedPDFDemoUITests` is the scenario: it flings through `report.pdf` and back, searches
for "trace" and steps through ten hits. With `TEST_RUNNER_EMBEDPDF_PROFILE_DELAY=10` it
waits ten seconds after the document appears, long enough to attach Instruments to the
app's process. `scripts/profile.sh` does both:

```sh
cd platforms/apple/EmbedPDFDemo
tuist generate
xcodebuild build-for-testing -workspace EmbedPDFDemo.xcworkspace -scheme EmbedPDFDemo \
  -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath .build/dd
scripts/profile.sh "Time Profiler" time.trace
```

Attach to the process; don't record all processes. An `--all-processes` recording on the
simulator could not be symbolicated, and `XCUIApplication.activate()` relaunches an app
Instruments launched, so the traced process is not the one the test drives.

The simulator runs on the Mac's CPU and GPU. Trust its CPU profiles, allocations and
signpost durations; don't trust its frame times or hitch counts.

### The Nutrient comparison app

`NutrientDemo/` is the same app over Nutrient (PSPDFKit) 26.11.0: the same views,
accessibility identifiers, UI test and signpost names, with `renderPage.engine` standing in
for `renderPage.rust`. It renders through Nutrient's render queue with its default cache
policy and searches with `TextSearch`. It runs without a license key, so Nutrient draws its
evaluation watermark on every page. Generate it with `tuist generate` in `NutrientDemo/`
and profile it with `NutrientDemo/scripts/profile.sh`, exactly as above.

Nutrient keeps a disk cache of rendered pages across launches. Uninstall the app from the
simulator before a measured run (`xcrun simctl uninstall <sim> com.embedpdf.nutrientdemo`),
or its renders are mostly cache hits and the comparison is meaningless.

### Audited API coverage

`swift-api-coverage.json` accounts for 873 public members across 31 Rust plugin-directory
crates and the kernel: 737 mapped members and 136 explicit exclusions. The nine
pure libraries are classified as owner-consumed code without fictional plugin APIs.
The checker inventories public kernel `Documents` operations and `Kernel` methods,
including viewer settings; internal kernel types are classified separately.
These are accounting counts, not an implementation parity percentage or a count
of Swift methods. Open form payload overloads are checked alongside typed conveniences,
matched by Swift argument label so removing one overload cannot hide behind the other.

Delivered workflows include document lookup/order/retry/URL loading and layer
save/open, live settings/read/update/reset for 13 plugins, command disabling and
refusal details, named-action permission checks, annotation bundle import/export
and selected-link edits, independent form widget edits/deletion and calculation
order, snapshots with cancellable owned images, and native zoom boxes. Rust owns
permissions, registration reset values, geometry and document lifetime.

Form authoring keeps its typed convenience methods and accepts the engine's open
payloads through `create(draftJSON:)`, `update(_:patchJSON:)` and
`addWidget(to:placementJSON:)`. A patch's omitted members preserve values;
explicit null removes nullable values. Field script writes use
`{"type":"javascript","script":"event.value = 7"}` inside their event,
rather than the read tree's `root` wrapper. `fieldSettings(_:)` returns typed
family-specific panel descriptors and current values JSON. Malformed JSON or a
non-object payload refuses with `invalid-input` before mutation.

Remaining exclusions name concrete resources or host integrations in the inventory:
Rust caches and ownership handles, painter/appearance and text-editor/pointer
presentation seams, scripting sibling ports, equivalent JSON settings forms, and
startup registration helpers. Printing still requires a native `HostPrinter`
with prepared PDF/picture representations and disposal lifetime; it is not
implemented. Observe current settings through `observeStateRevisions()` and a
fresh settings read. Native rendering uses owned images and render view demand.

The [validation report](../../docs/superpowers/reports/2026-11-09-swift-app-api-coverage.md)
records exact source-engine results. Source commits do not publish an engine:
matching downloaded artifacts and both package pins still need a separate release.

```sh
python3 platforms/apple/check-swift-api-coverage.py
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s platforms/apple/tests -p test_swift_api_coverage.py
```

For local binary verification, first run `package-engine-framework.sh` after
building the source engine, then run the same package tests with
`EMBEDPDF_PREBUILT_ENGINE=local` and `EMBEDPDF_LOCAL_ENGINE` unset. This verifies
the compiled Swift module in addition to the Rust archive. The release workflow
owns release names, hashes and checksums:

```sh
node scripts/publish-engine-payload.mjs --dry-run --only apple
```

The dry run builds and verifies a concrete payload without publishing or changing
engine pins. A real release and updating both manifests are separate authorized
publishing work. Never attach a new checksum to the old release tag.
