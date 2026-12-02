# Native Platform Documentation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the Apple, Android and .NET packages complete API documentation in source and a
published guide set in each platform's own documentation system.

**Architecture:** Each platform gets its first-party generator: DocC for Swift, Dokka (KDoc) for
Kotlin, DocFX (XML doc comments) for C#. A coverage gate goes in first on each platform, so "missing
API docs" is a list the build prints, not a guess. Inline docs are filled until the gate passes,
then the guides are written on top. Generated sites deploy to the existing GitHub Pages site under
`/swift/`, `/android/` and `/dotnet/`.

**Tech Stack:** swift-docc-plugin, Dokka 2.x Gradle plugin, DocFX (`docfx` dotnet tool),
UniFFI 0.32.0 doc-comment propagation, GitHub Actions `deploy-pages`.

**Spec:** No separate spec. The request (2026-12-02) is: review https://www.embedpdf.com/docs, plan
docs for Apple, Android and C#/.NET, use the platform's canonical doc system where one exists and
Markdown where none does, and add any API documentation missing from the source files.

## What the web docs look like (the template)

The site has three products: Viewer, Headless and Engine. Each page opens with a complete, runnable
example, then explains it in short second-person sections. Quick starts are numbered H2 steps
(Install, Show a PDF, Make it yours, Talk to the viewer). Plugin pages end in Methods, State,
Settings, Events and Permissions tables and a "Good to know" section. Nothing on the site mentions
Swift, Kotlin, .NET or native mobile. Source is `docs/content/{viewer,headless,engine}`, synced into
`website/src/content/docs` by `docs/content/scripts/sync.mjs`.

The native docs copy the page shapes and the topic tree, not the reference tables. DocC, Dokka and
DocFX generate the symbol reference, so a guide links symbols (``PDFViewer``, `[PdfViewer]`,
`<xref:EmbedPDF.PdfViewer>`) instead of restating their methods in a table. That keeps one source
of truth per symbol. The cost: a reader moving from the web docs won't find the same tables in the
same place.

## Where each platform stands today

| Platform | Doc system | Inline coverage (approx.) | Existing prose | Sample |
|---|---|---|---|---|
| Apple | none (no `.docc` catalog) | `EmbedPDF` 42%, `EmbedPDFModels` 55%, `EmbedPDFUI` 53% | `platforms/apple/README.md`, 1233 lines | `platforms/apple/EmbedPDFDemo/` |
| Android | none (no Dokka) | facade 16%, `models` 34%, `compose` 8% | `platforms/android/README.md`, 1210 lines | `platforms/android/EmbedPDFDemo/app` |
| .NET | none (no XML doc file, no DocFX) | `EmbedPDF.Viewer` 94%, `EmbedPDF.Models` 88%, `EmbedPDF.Engine` 0% | `platforms/dotnet/README.md`, 531 lines | `platforms/dotnet/samples/EmbedPDF.Sample.Console` |

The percentages come from a rough comment scan. Task 1 of each phase replaces them with the
generator's own count.

Two READMEs are wrong today. `platforms/apple/README.md:6` names `apple-engine-8a472a28bcfb9c14`,
but both manifests pin `apple-engine-d180c7cfc165e8bc`. `platforms/android/README.md` says nothing is
released, but tags `0.0.0-android.1` through `0.0.0-android.8` exist on `fork`. Tasks A5 and K5 fix
these.

## Global Constraints

- Docs prose follows the house voice, maintainer register 4 (documentation): second person,
  present tense, contractions, no em dashes, caveats in callouts.
- Neutral wording: no page, comment or sample names another project, company or person. The
  `platforms/apple/NutrientDemo/` comparison app is never mentioned or linked.
- Every code sample compiles in CI: DocC snippets, Dokka `@sample`, DocFX `[!code-csharp]` includes
  from a built project. No hand-typed sample that the compiler never sees.
- Gates fail the build: DocC `--warnings-as-errors`, Dokka `failOnWarning = true` with
  `reportUndocumented = true`, C# `GenerateDocumentationFile` with `CS1591` as an error (already
  implied by `TreatWarningsAsErrors` in `platforms/dotnet/Directory.Build.props`).
- Android and .NET builds run in a devcontainer. DocC runs on the host (it needs Xcode for the
  iOS-only `EmbedPDFUI` symbols).
- No TypeScript changes on `research/multi-platform-rust-core-impl-plugins`. Linking the native docs
  from embedpdf.com (`website/src/content/docs/_meta.ts`) is out of scope for this plan.
- The consumer manifest at repo-root `Package.swift` gets no new dependency. The DocC plugin goes in
  `platforms/apple/EmbedPDF/Package.swift` only.
- One topic tree for all three platforms (below). A platform skips a topic only where the API does
  not exist (.NET has no UI package).

## Shared topic tree

Each platform's guide set has these articles, named in its own idiom. Brackets mark the web page it
mirrors.

1. Getting started: install, show a PDF, change the config, call a plugin [viewer quick-start]
2. Opening and saving documents, fetchers, passwords [engine documents/opening, saving]
3. Concepts: coordinates, identity, permissions, events, errors and cancelling [engine concepts/*]
4. Plugins overview: `ViewerConfigBuilder`, which capability does what [headless overview table]
5. Text: search and selection [headless text/*]
6. Annotations: drafts, stamps, measurements, redaction [headless annotations/*]
7. Forms and signatures, including the platform signer [headless forms/*]
8. Pages, outline, attachments, metadata, history [headless documents/*]
9. Models without a UI framework (UIKit/AppKit, Android Views, any .NET UI) [headless how-it-works]
10. The ready-made reader and its components (SwiftUI, Compose; .NET: binding guide) [viewer/*]

The README content for each article moves into the article. Each README shrinks to install, a
ten-line quick start and a link to the hosted docs.

## Review Focus

1. Re-exported generated types. `platforms/apple/EmbedPDF/Sources/EmbedPDF/Exports.swift` typealiases
   UniFFI records from `EmbedPDFBindings`, which is not a product. A reader clicking one in DocC must
   land on a documented page, not an empty typealias. Task R1 pins this.
2. iOS-only symbols. `EmbedPDFUI` uses UIKit in `HapticFeedback.swift`. A macOS-only DocC build drops
   those symbols silently. Task A1 builds docs for the iOS destination and checks the symbol count.
3. Internal generated C#. The `.Ffi.cs` files are `internal`, so `CS1591` won't fire on them, but a
   public wrapper that returns one of their types would leave a dead link. Task N1 runs DocFX with
   `--warningsAsErrors` to catch unresolved xrefs.
4. Samples drifting from the API. A guide sample that stops compiling must fail CI, not the reader.
   Tasks A2, K2 and N2 wire every sample through the compiler.
5. The Pages site is shared. `perf-history-pages.yml` deploys `perf-compare/history` as the whole
   site, so a separate docs deploy would wipe it (or be wiped). Task P1 merges both into one deploy.

---

## Phase R: Rust doc comments that feed Swift and Kotlin

### Task R1: Document the UniFFI-exported records at the Rust source

**Files:**
- Modify: `crates/plugins/*/src/**/*.rs` (items with `#[derive(uniffi::Record)]`,
  `uniffi::Enum`, `uniffi::Object`, `#[uniffi::export]`)
- Regenerate: `platforms/apple/EmbedPDF/Sources/EmbedPDFBindings/*.swift`, `:bindings` Kotlin sources

**Interfaces:**
- Produces: `///` docs on every exported item; UniFFI 0.32.0 copies them into the Swift and Kotlin
  bindings, which DocC and Dokka then show behind the `Exports.swift` typealiases and Kotlin
  re-exports.

- [ ] **Step 1:** List undocumented exported items. Add `#![warn(missing_docs)]` to each plugin
  crate behind the `uniffi` feature and run `cargo clippy --features uniffi` in the devcontainer.
  Expected: a warning list. Save it to the scratchpad as the work list.
- [ ] **Step 2:** Write `///` docs on each listed item, one batch per crate. Field docs say units and
  coordinate space (page points, origin top-left, or whatever the crate uses; read
  `docs/content/engine/concepts/coordinates` first).
- [ ] **Step 3:** Run the clippy command again. Expected: no `missing_docs` warnings.
- [ ] **Step 4:** Regenerate bindings with the existing scripts and check that
  `grep -c '///' platforms/apple/EmbedPDF/Sources/EmbedPDFBindings/epdf_plugin_annotation.swift`
  rose from 7.
- [ ] **Step 5:** Commit, one commit per crate batch, explicit paths.

C# generated code is `internal`, so this task does nothing for .NET. The cost is a large binding
diff in review, with no behavior change.

## Phase A: Apple (DocC)

### Task A1: DocC plugin, catalogs and coverage gate

**Files:**
- Modify: `platforms/apple/EmbedPDF/Package.swift` (add
  `.package(url: "https://github.com/swiftlang/swift-docc-plugin", from: "1.4.0")`)
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/EmbedPDF.md`
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFModels/EmbedPDFModels.docc/EmbedPDFModels.md`
- Create: `platforms/apple/EmbedPDF/Sources/EmbedPDFUI/EmbedPDFUI.docc/EmbedPDFUI.md`
- Create: `platforms/apple/docs.sh` (builds all three for iOS and macOS, prints coverage)

**Interfaces:**
- Produces: `platforms/apple/docs.sh [--coverage] [--output DIR]`, used by A3, A4 and P1.

- [ ] **Step 1:** Write the three landing pages with a `## Topics` section that groups symbols to
  match the shared topic tree.
- [ ] **Step 2:** In `docs.sh`, run
  `xcodebuild docbuild -scheme EmbedPDFUI -destination 'generic/platform=iOS'` for `EmbedPDFUI`
  and `swift package generate-documentation --target <T> --experimental-documentation-coverage
  --level brief --warnings-as-errors` for the other two, with `EMBEDPDF_LOCAL_ENGINE=1`.
- [ ] **Step 3:** Run `platforms/apple/docs.sh --coverage`. Expected: it builds and prints a
  per-target table of undocumented symbols. Save it as the A3/A4 work list. Check the `EmbedPDFUI`
  count includes the iOS-only haptics symbols (Review Focus 2).
- [ ] **Step 4:** Commit.

### Task A2: Snippets wired to the compiler

**Files:**
- Create: `platforms/apple/EmbedPDF/Snippets/GettingStarted/*.swift` and one folder per topic

- [ ] **Step 1:** Add one snippet per article in the topic tree, each a complete program using the
  demo's sample PDF. Use `// snippet.hide` for setup lines.
- [ ] **Step 2:** Run `swift build` in `platforms/apple/EmbedPDF`. Expected: snippets compile.
  Break one on purpose and confirm the build fails, then revert.
- [ ] **Step 3:** Commit.

### Task A3: Inline docs for `EmbedPDF`

**Files:** `platforms/apple/EmbedPDF/Sources/EmbedPDF/**/*.swift`, the A1 work list.

- [ ] **Step 1:** Document `PDFViewer`, `ViewerConfigBuilder`, `PDFError`, `DocumentFetch`.
  Each type gets a summary line, a discussion paragraph and a short example where use isn't
  obvious; each throwing member gets `- Throws:`.
- [ ] **Step 2:** Document `Plugins/` in batches of about eight files (40 files, five batches).
  Commit after each batch.
- [ ] **Step 3:** For each `Exports.swift` typealias, confirm R1's docs show through. Add a
  `///` on the typealias only where the generated doc is missing or names Rust-only concepts.
- [ ] **Step 4:** Run `platforms/apple/docs.sh --coverage`. Expected: `EmbedPDF` at 100% of public
  symbols, no warnings.

### Task A4: Inline docs for `EmbedPDFModels` and `EmbedPDFUI`

Same steps as A3 against `Sources/EmbedPDFModels` and `Sources/EmbedPDFUI`. Each SwiftUI view's doc
names the model it observes and includes a `#Preview`-free usage snippet. Expected end state: both
targets at 100% with no warnings.

### Task A5: Articles and README

**Files:**
- Create: `EmbedPDF.docc/GettingStarted.md`, `OpeningAndSaving.md`, `Concepts.md`, `Plugins.md`,
  `Text.md`, `Annotations.md`, `FormsAndSignatures.md`, `DocumentStructure.md`,
  `MigratingFromSwift4.md`, `NameCollisions.md`
- Create: `EmbedPDFModels.docc/UsingModelsWithUIKitAndAppKit.md`
- Create: `EmbedPDFUI.docc/ReaderView.md`, `Components.md`
- Modify: `platforms/apple/README.md` (fix the engine pin at `platforms/apple/README.md:6`, cut to
  install, quick start and a link)

- [ ] **Step 1:** Move each README section into its article, rewritten in the house voice. Each
  article opens with a `@Snippet(path:)` from A2.
- [ ] **Step 2:** Run `platforms/apple/docs.sh`. Expected: no warnings, every ``symbol`` link
  resolves.
- [ ] **Step 3:** Open the built archive with `xcrun docc preview` and read each article once.
- [ ] **Step 4:** Commit.

## Phase K: Android (Dokka and KDoc)

Kotlin's first-party system is KDoc rendered by Dokka. Dokka has no article system beyond one
Markdown "includes" file per module and package, so the guides go in Markdown (decision D2 below).

### Task K1: Dokka and the undocumented-symbol gate

**Files:**
- Modify: `platforms/android/embedpdf/gradle/libs.versions.toml` (Dokka 2.x)
- Modify: `platforms/android/embedpdf/build.gradle.kts` and the module scripts for `:embedpdf`,
  `:models`, `:compose`, `:javascript`, `:bindings`
- Create: `platforms/android/embedpdf/<module>/Module.md` for each published module

**Interfaces:**
- Produces: `./gradlew :dokkaGenerate` writing the aggregated site to `build/dokka/html`.

- [ ] **Step 1:** Apply Dokka to the five published modules, aggregate at the root, set
  `reportUndocumented = true`, `failOnWarning = false` for now, suppress `:smoke`.
- [ ] **Step 2:** Run `./gradlew :dokkaGenerate` in the devcontainer. Expected: a site and a list
  of undocumented declarations per module. Save it as the K3 work list.
- [ ] **Step 3:** Commit.

### Task K2: Samples that compile

**Files:**
- Create: `platforms/android/embedpdf/smoke/src/main/kotlin/com/embedpdf/samples/*.kt`

- [ ] **Step 1:** Add one function per topic, referenced from KDoc with `@sample` and from the
  Markdown guides by an include marker the guides check script (K4) verifies.
- [ ] **Step 2:** Run `./gradlew :smoke:compileDebugKotlin`. Expected: pass.
- [ ] **Step 3:** Commit.

### Task K3: KDoc for `:embedpdf`, `:models`, `:compose`, `:javascript`

This is the largest task in the plan: about 84% of the facade and 92% of `compose` are
undocumented. Batch it the way A3 does, about eight files per commit, starting with `PdfViewer`,
`ViewerConfigBuilder`, `PdfException` and the fetchers. Mirror the Swift wording where the APIs
match, so the two sites read alike. Composables document their state parameter and the model they
expect.

- [ ] **Step 1..n:** One batch per commit, re-running `./gradlew :dokkaGenerate` after each.
- [ ] **Last step:** Set `failOnWarning = true`. Run `./gradlew :dokkaGenerate apiCheck`. Expected:
  pass with no undocumented-declaration warnings.

### Task K4: Markdown guides and README

**Files:**
- Create: `platforms/android/docs/getting-started.md` and one file per topic in the shared tree
  (`opening-and-saving.md`, `concepts.md`, `plugins.md`, `text.md`, `annotations.md`,
  `forms-and-signatures.md`, `document-structure.md`, `views-without-compose.md`,
  `compose-reader.md`), plus `README.md` as the index
- Create: `platforms/android/docs/check-samples.py` (fails if a guide's fenced Kotlin block doesn't
  match the sample function it names)
- Modify: `platforms/android/README.md` (fix "Nothing is released yet", cut to install, quick start
  and a link)

- [ ] **Step 1:** Move README sections into the guides, rewritten in the house voice.
- [ ] **Step 2:** Link the guide index from each `Module.md` so the Dokka site and the guides point
  at each other.
- [ ] **Step 3:** Run `python3 platforms/android/docs/check-samples.py`. Expected: pass.
- [ ] **Step 4:** Commit.

## Phase N: .NET (XML doc comments and DocFX)

### Task N1: XML doc files, DocFX project and gate

**Files:**
- Modify: `platforms/dotnet/Directory.Build.props` (`<GenerateDocumentationFile>true` for packable
  projects)
- Create: `platforms/dotnet/docs/docfx.json`, `toc.yml`, `index.md`
- Create: `platforms/dotnet/.config/dotnet-tools.json` (pin `docfx`)

- [ ] **Step 1:** Turn on `GenerateDocumentationFile`. Add `<NoWarn>$(NoWarn);CS1591</NoWarn>` to
  `platforms/dotnet/EmbedPDF/EmbedPDF.csproj` only, since `EmbedPDF.Engine` is at 0% and would
  break the build. N3 removes it.
- [ ] **Step 2:** Run `dotnet build platforms/dotnet/EmbedPDF.sln`. Expected: the remaining
  `CS1591` errors in `EmbedPDF.Viewer` and `EmbedPDF.Models` (the ~6% and ~12% gaps) are the N3 work
  list.
- [ ] **Step 3:** Configure DocFX metadata over the five public packages. Run
  `dotnet docfx platforms/dotnet/docs/docfx.json --warningsAsErrors`. Expected: it builds once N3
  is done; for now, save its xref warnings (Review Focus 3).
- [ ] **Step 4:** Commit.

### Task N2: Compiled samples

**Files:**
- Create: `platforms/dotnet/samples/EmbedPDF.Docs.Samples/` (a console project, one file per topic,
  `#region` per snippet)

- [ ] **Step 1:** Add the project to the solution. Guides include regions with
  `[!code-csharp[](../samples/EmbedPDF.Docs.Samples/Search.cs#basic)]`.
- [ ] **Step 2:** Run `dotnet build`. Expected: pass.
- [ ] **Step 3:** Commit.

### Task N3: Fill the XML docs

- [ ] **Step 1:** Close the `CS1591` list in `EmbedPDF.Viewer` and `EmbedPDF.Models`.
- [ ] **Step 2:** Document `EmbedPDF.Engine` (`PdfEngine`, `PdfDocument`, `TextGeometry`), then
  delete the `NoWarn` from N1 step 1.
- [ ] **Step 3:** Run `dotnet build` and the DocFX command from N1 step 3. Expected: both pass with
  no warnings, and `EmbedPDF.Viewer.xml` appears in the `pack.sh` output (so NuGet consumers get
  IntelliSense).
- [ ] **Step 4:** Commit.

### Task N4: DocFX articles and README

**Files:**
- Create: `platforms/dotnet/docs/articles/*.md` for the shared tree, with topic 10 written as
  "Binding the models to your UI" and a separate article for the narrow `EmbedPDF.Engine` reader
  (absorbing `platforms/dotnet/EmbedPDF-CSharp-Existing-App.md.in` if it is still current)
- Create: an article on dependency injection (`services.AddEmbedPdf(...)`) and one on the GitHub
  Packages feed and its `read:packages` token
- Modify: `platforms/dotnet/README.md` (cut to install, quick start and a link)

Same steps as A5, with the DocFX command as the check.

## Phase P: Publishing

### Task P1: One Pages deploy for perf history and all three doc sites

**Files:**
- Modify: `.github/workflows/perf-history-pages.yml` (rename to `pages.yml`)

- [ ] **Step 1:** Assemble one directory: `perf-compare/history` at the root, DocC output
  (`--transform-for-static-hosting --hosting-base-path embed-pdf-viewer/swift`) at `/swift/`, Dokka
  at `/android/`, DocFX at `/dotnet/`. DocC runs on a `macos` runner; the rest on `ubuntu-latest`.
- [ ] **Step 2:** Trigger on pushes that touch `perf-compare/history/**` or any docs input.
- [ ] **Step 3:** Push to `fork` (after confirming with Andrew) and open
  `https://mfb-technologies-inc.github.io/embed-pdf-viewer/swift/documentation/embedpdf/`,
  `/android/` and `/dotnet/`. Expected: all three load and the perf history root still loads.
- [ ] **Step 4:** Add the three URLs to each platform README and to `docs/releases/README.md`.

## Decisions to confirm before starting

- D1, hosting: the plan puts docs on the existing Pages site next to perf history. The alternative is
  a separate docs repo, which costs another repo to keep in sync but keeps perf history and docs
  deploys independent.
- D2, Android guides in Markdown: Dokka renders KDoc but has no article system, so the guides live
  in `platforms/android/docs/` and are read on GitHub. Folding them into Dokka `Module.md` includes is
  possible, but one long page per module reads badly.
- D3, Rust docs (R1): documenting at the Rust source helps Swift and Kotlin at once but means a big
  regenerated-bindings diff. Skipping it means documenting each `Exports.swift` typealias and Kotlin
  re-export by hand, twice.
- D4, embedpdf.com: no link from the web docs until the TypeScript freeze on this branch lifts.

## Rough effort (agent time)

| Phase | Estimate | Why |
|---|---|---|
| R | 3 to 5 hours | every exported record across ~24 plugin crates |
| A | 1.5 to 2 days | ~50% of a large surface undocumented, 13 articles |
| K | 2.5 to 3 days | lowest coverage (8% to 34%), plus guides and samples |
| N | 1 day | inline docs mostly done; `EmbedPDF.Engine` and articles remain |
| P | 2 to 3 hours | one workflow, three builds |
