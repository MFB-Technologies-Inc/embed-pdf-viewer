# EmbedPDF for .NET 10

These packages open, render, search, annotate, fill and sign PDF documents from .NET 10, on a
native engine that ships inside the packages.

## Install

The packages come from a GitHub Packages NuGet feed, which needs a token with `read:packages`
even to read. Add the feed to your `nuget.config` as
[Installing](docs/articles/installing.md) shows, then reference the viewer:

```xml
<PackageReference Include="EmbedPDF" Version="0.0.0-dotnet.<n>" />
```

## Quick start

Here `path` is the PDF to open. [Getting started](docs/articles/getting-started.md) walks through
each line.

<!-- A copy of the first-document region of samples/EmbedPDF.Docs.Samples/GettingStarted.cs,
     which the docs build compiles. Copy it again when that region changes. -->

```csharp
using EmbedPDF;

// Install only the plugins you call. Each is off until you set it.
await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
{
    Search = new SearchConfig(),
    Render = new RenderConfig(),
});

var document = await viewer.OpenFileAsync(path);
Console.WriteLine($"{document.Name}: {document.PageCount} pages");

// Plugins are reached per document. Each capability is IDisposable.
using var search = await viewer.GetSearchAsync(document);
var result = await search.SearchAsync(new SearchQuery("invoice"));
Console.WriteLine($"{result.HitCount} hits ({result.Status})");

using var render = await viewer.GetRenderAsync(document);
var firstPage = (await viewer.GetPagesAsync(document))[0];
var rendered = await render.RenderPageAsync(firstPage.Page, new RenderPageOptions { Scale = 2 });
Console.WriteLine($"page 1 rendered at {rendered.Width}x{rendered.Height} pixels");

await viewer.CloseAsync(document);
```

## Documentation

The full documentation, with the API reference, is at
<https://mfb-technologies-inc.github.io/embed-pdf-viewer/dotnet/>. Its source is
[`docs/`](docs/), and these are its articles:

- [Getting started](docs/articles/getting-started.md)
- [Installing](docs/articles/installing.md)
- [Opening and saving](docs/articles/opening-and-saving.md)
- [Concepts](docs/articles/concepts.md): coordinates, identity, permissions, events, errors,
  cancellation and threading
- [Plugins](docs/articles/plugins.md)
- [Text](docs/articles/text.md): search and selection
- [Annotations](docs/articles/annotations.md)
- [Forms and signatures](docs/articles/forms-and-signatures.md)
- [Document structure](docs/articles/document-structure.md): pages, outline, attachments,
  metadata and history
- [Binding the models to your UI](docs/articles/binding-models.md)
- [Dependency injection](docs/articles/dependency-injection.md)
- [The engine reader](docs/articles/engine-reader.md): the narrow `EmbedPDF.Engine` package
- [Known gaps](docs/articles/known-gaps.md)

Build the site with `docs/build.sh` in the dev container. It builds the samples first, checks
that every code include names a region that exists, and fails on any DocFX warning.

## Working on this package

The rest of this file is for people changing the packages in this repository.

### Package internals

We support the .NET versions Microsoft supports: .NET 10 (LTS, to November 2028) and .NET 11. A
.NET 11 app uses the same `net10.0` assemblies, so there is one build. `EmbedPDF.Viewer.Tests`,
`EmbedPDF.Models.Tests` and the consumer check in `packaging/package.py` run on both runtimes;
`.github/actions/setup-dotnet` installs the SDK and the .NET 10 runtime beside it. The target moves
up only when .NET 10 leaves support, and the `Microsoft.Extensions.*` references stay on the 10.x
line until then (`renovate.json` caps them), so a .NET 10 app never pulls a newer major.

The facade's assembly is `EmbedPDF.Viewer.dll` because `EmbedPDF.dll` would collide with win-x64
PDFium's `embedpdf.dll` on a case-insensitive file system. It compiles the UniFFI-generated C# as
`internal` types, so every public type is a hand-written record or wrapper, and
`Microsoft.CodeAnalysis.PublicApiAnalyzers` fails the build when the public surface changes without
its `PublicAPI.Unshipped.txt`. `EmbedPDF.Models` calls the facade's internals through
`InternalsVisibleTo`, which is why its range is exact: any other `EmbedPDF` may lack them.
`packaging/libraries.py pack-libraries` fails the pack when that range isn't `[x.y.z]`.

### The runtime pin and local mode

`EmbedPDF` depends on `EmbedPDF.Runtime` at the version in
`EmbedPDF.Runtime/EmbedPDF.Runtime.props`, `0.0.0-engine.<hash>`. `dotnet-engine-hash.sh` computes
the hash over every input of the native library: the tracked files of each crate
`epdf-viewer-host` links, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, the PDFium pin and
commit, `build-viewer-host.sh`, `packaging/package.py` and `EmbedPDF.Runtime.csproj`. Facade, model
and documentation work leaves it alone, so it never needs a new runtime package.
`check-dotnet-engine.sh` exits 0 when the pin matches the tree, 1 when it doesn't and the tree's
runtime isn't on the package feed, and 2 when the runtime is on the feed and only the pin is stale.
It asks the feed with `gh api` (the owner's `packages/nuget/EmbedPDF.Runtime/versions`), so off CI
its token needs `read:packages`. CI's `runtime-pack` job runs it before it packs anything.

For engine work there is a local mode: build the host from this tree, stage and pack it, generate
the bindings, and pack the facade against that runtime. In the dev container, from the repository
root:

```sh
bash packages/engine/runtime/scripts/fetch-libpdfium.sh linux-arm64
bash platforms/dotnet/build-viewer-host.sh linux-arm64          # prints the library path
python3 platforms/dotnet/packaging/package.py stage-runtime --rid linux-arm64 \
  --native-lib target/aarch64-unknown-linux-gnu/release/libepdf_viewer_host.so --out /tmp/rt/slice-linux-arm64
python3 platforms/dotnet/packaging/package.py pack-runtime --slice /tmp/rt/slice-linux-arm64 --out /tmp/rt/pack --allow-dirty
cargo rustc -p epdf-viewer-host --release --locked --crate-type cdylib   # unstripped, for the generator
bash platforms/dotnet/generate-bindings.sh
python3 platforms/dotnet/packaging/package.py pack-facade \
  --runtime-package /tmp/rt/pack/EmbedPDF.Runtime.<version>.nupkg --out /tmp/rt/pack
EPDF_IMAGE_ID=sha256:<image> python3 platforms/dotnet/packaging/package.py validate-runtime --rid linux-arm64 \
  --package /tmp/rt/pack/EmbedPDF.Runtime.<version>.nupkg --facade /tmp/rt/pack/EmbedPDF.0.0.0-local.nupkg \
  --manifest /tmp/rt/pack/package-manifest.runtime.json --record /tmp/rt/record.json
```

The tests skip the packing: `EmbedPDF.Viewer.Tests` and `EmbedPDF.Models.Tests` copy the host from
`EpdfViewerNativeDir` (default `target/release/`), so after the unstripped build and
`generate-bindings.sh`, `dotnet test` runs against the tree. The generator needs that unstripped
build because the uniffi metadata lives in the symbol table that `build-viewer-host.sh` strips.

`pack-runtime` takes one `--slice` per RID and re-checks every staged file against the slice's
record, so a slice edited after staging can't be packed. Without `--allow-dirty` it refuses a slice
staged from a dirty tree. `validate-runtime` restores the two packages into a fresh consumer with
its own NuGet cache and a `nuget.config` that serves `EmbedPDF` and `EmbedPDF.*` from the local feed
only and everything else from nuget.org, runs it RID-specific and portable, and checks it fails
with the host or PDFium hidden.

Sizes from CI run 45895350480 at `8114b0224` (engine `0.0.0-engine.06ced45f4c89b5ad`, Rust
1.100.0, SDK 10.0.404), in bytes. Every RID was built and validated on its own native runner; the
records are under `validation/2026-11-26-phase-6-runtime-<rid>/`.

| RID | Viewer host | PDFium | Validation |
|---|---|---|---|
| `linux-arm64` | 29,629,784 | 11,376,920 | native, Debian trixie container |
| `linux-x64` | 33,861,616 | 11,616,560 | native, Debian trixie container |
| `osx-arm64` | 28,566,816 | 9,879,008 | native, `macos15 20261118.0550.1` |
| `osx-x64` | 31,357,536 | 10,659,320 | native, `macos15 20260824.0482.1` |
| `win-x64` | 45,687,808 | 10,510,848 | native, `win22 20261116.370.1` |

The five-RID `EmbedPDF.Runtime` nupkg is 96,977,460 bytes.

### API coverage

`scripts/check-api-coverage.py --platform csharp` checks the facade against the Rust plugins'
`ffi.rs` members (`platforms/dotnet/csharp-api-coverage.json`): 880 members, 730 ported, 0
pending, 150 exclusions, each with its reason.

### Manual validation

Build and test inside the pinned project container, with the pinned PDFium
mounted at `/opt/pdfium`:

```sh
export PDF_RUNTIME_LIB_DIR=/opt/pdfium
export LD_LIBRARY_PATH=/opt/pdfium
cargo rustc -p epdf-capi --release --crate-type cdylib
EPDF_NATIVE_DIR="$PWD/target/release" dotnet test platforms/dotnet/EmbedPDF.Tests/EmbedPDF.Tests.csproj
```

The library finds PDFium through `LD_LIBRARY_PATH` (above), so keep it set when the tests run, or loading `libepdf_capi.so` fails with `libembedpdf.so: cannot open shared object file`.

When `CARGO_TARGET_DIR` is configured, point `EPDF_NATIVE_DIR` to its `release`
directory. `EPDF_NATIVE_DIR` is read **only by the test assembly's resolver**;
the production facade does not consume it or widen library search paths.
From `platforms/dotnet`, the SDK resolver uses the scoped `global.json`.

Tests cover native reads/render/search/helpers, binary startup fonts, typed
errors, compile-time index misuse, all committed layout/charmap probes, wire
operation vocabulary, search DTO ranges, malformed frames, result disposal
races, GC, stale documents, concurrent disposal and admission/cancellation
stress. Repeated operations under small native input/job/result limits prove
capacity is reusable; managed slot/byte counters return to zero. The C ABI has
no public resource-counter export, so tests do not claim direct inspection of
native registries. The default annotation/widget renderer also runs in a child
test process, so native crashes are reported without losing the other results.

The checked-in validation record identifies source/image/runtime/font/fixture
pins, commands, exit codes and actual artifact hashes. Linux arm64 is the
only facade integration environment validated here. Five-RID loading/packing,
relocation, native macOS/Windows validation and live browser parity remain the
separate packaging/parity slices. No published platform support is implied.

Known upstream regression: the unchanged pinned PDFium build still crashes
with SIGSEGV in the broad engine
`document_session::a_page_held_past_close_keeps_a_registry_layers_base_alive`
test ([issue #16](https://github.com/roanutil/embed-pdf-viewer/issues/16)).
Ordinary facade default rendering is covered separately and does not reproduce
that held-layer-page case. No test is skipped and no alternate runtime is used.

### Console sample and consumer check

`samples/EmbedPDF.Sample.Console` is a console app that uses the packages the way an app outside
this repository does. It references `EmbedPDF`, `EmbedPDF.Models`,
`EmbedPDF.Extensions.DependencyInjection` and `EmbedPDF.Scripting.Jint` as packages, never as
projects, and is not in `EmbedPDF.sln`. It builds a `PdfViewer` through `AddEmbedPdf`, opens a PDF,
searches it, renders page 1 to a PNG with its own encoder (`Png.cs`, `ZLibStream` and CRC-32), adds
a square annotation, saves and reopens the document, drives `SearchModel`, and runs one script in
Jint. Each step prints one line, and the first failure exits 1:

```text
PASS di: PdfViewer from AddEmbedPdf, runtime linux-arm64
PASS open: report.pdf, 14 pages
PASS search: "the" 985 hits (Complete)
PASS render: page 1 612x792 -> /tmp/out/page-1.png
PASS annotate: square on page 1 (ObjectNumber)
PASS save: 1017209 bytes -> /tmp/out/annotated.pdf, reopened with 1 square(s)
PASS model: SearchModel "2 of 985", 17 property changes
PASS script: Jint alert "sample 42"
```

The script step warms Jint first, in a throwaway realm with a 30 s budget. On a cold runtime the
first realm can spend longer than the viewer's 50 ms script budget compiling Jint, and the check
then fails with a disposed sandbox; an app that runs document scripts can warm up the same way at
startup.

`dotnet-consumer.sh` is the check. It packs all five packages (or takes them from `--packages`),
copies the sample out of the tree, restores it from a local feed that alone may serve `EmbedPDF*`
ids, and runs it with no `EPDF_NATIVE_DIR` or `LD_LIBRARY_PATH`. Then it publishes the sample with
`PublishAot=true` and runs the binary. `packaging/png_check.py` checks both PNGs.

```sh
bash platforms/dotnet/dotnet-consumer.sh                    # host RID, builds every package
bash platforms/dotnet/dotnet-consumer.sh --rid linux-x64 --packages <dir> --no-aot
```

The NativeAOT publish reports six warnings, all from Jint: IL2104 and IL3053 for the assembly, and
IL2026 from `Jint.Options.Apply`, its display class, `DefaultTypeConverter.BuildDelegate` and
`DefaultObjectConverter.ConvertSystemTextJsonValue`. They are Jint's CLR interop and JSON paths,
which `EmbedPDF.Scripting.Jint` never enables, and the script step passes in the native binary.
The script fails on any other trim or AOT warning. An app that needs no document JavaScript drops
`EmbedPDF.Scripting.Jint` and publishes with no warning.

Sizes on `linux-arm64` in the dev container, in bytes: the NativeAOT executable is 18,572,016, and
its publish directory is 106,370,152, of which 47,024,824 is the `.dbg` symbol file and 40,744,448
the viewer host and PDFium. Under the container's x86_64 emulation, `linux-x64` gives 18,096,808
and 100,835,330.

`EmbedPDF.Models` depends on exactly the `EmbedPDF` version it was built with (`[x.y.z]`), because
it calls the facade's internals. `packaging/libraries.py pack-libraries` packs the three library
packages and fails when that range is not exact. It is a separate file because `package.py` is an
input of `dotnet-engine-hash.sh`, and managed packaging must not move the runtime's version.

### Releases and the package feed

The release train (`.github/workflows/release-train.yml`) releases the viewer packages when it is
dispatched with `dotnet_version`, `0.0.0-dotnet.<n>`. After its one approval,
`dotnet-viewer-release` runs `packaging/release-viewer.sh`, which pushes the five packages to the
GitHub Packages NuGet feed of the repository's owner, `EmbedPDF.Runtime` first, and tags the
prerelease `<dotnet_version>` with the packages, their `.sha256` files and the merged runtime
manifest. A manual run of `release-dotnet.yml` with a `dotnet_version` prints those pushes, the
tag and the release instead (`viewer-release-preview`). `docs/releases/README.md` has the rest.

### Contributor gaps

- Swift has no counterpart yet for the duplicate, movability and remeasure members C# added in
  `AnnotationCapability`, `AnnotationSelectionCapability` and `FormCapability`; the handoff is
  `docs/superpowers/plans/2026-11-26-swift-ffi-duplicate-and-cancel.md`.
- The three signature route tests (`SignatureTransportTests`) are skipped unless
  `EMBEDPDF_SIGNATURE_ROUTES` is set, as Swift's are, because their helper needs
  `packages/core/signature/dist` built.
