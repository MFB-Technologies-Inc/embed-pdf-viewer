# Installing

The viewer packages are published to the GitHub Packages NuGet feed of the account that releases
them, not to nuget.org. You add one feed entry with a token, then one package reference.

## Add the feed

GitHub Packages needs a token even to read a public package, so the feed entry carries
credentials. Create a personal access token with the `read:packages` scope, keep it out of source
control, and pass it in through an environment variable:

```xml
<!-- nuget.config -->
<configuration>
  <packageSources>
    <add key="nuget.org" value="https://api.nuget.org/v3/index.json" />
    <add key="embedpdf" value="https://nuget.pkg.github.com/MFB-Technologies-Inc/index.json" />
  </packageSources>
  <packageSourceMapping>
    <packageSource key="embedpdf"><package pattern="EmbedPDF" /><package pattern="EmbedPDF.*" /></packageSource>
    <packageSource key="nuget.org"><package pattern="*" /></packageSource>
  </packageSourceMapping>
  <packageSourceCredentials>
    <embedpdf>
      <add key="Username" value="<user>" />
      <add key="ClearTextPassword" value="%EMBEDPDF_FEED_TOKEN%" />
    </embedpdf>
  </packageSourceCredentials>
</configuration>
```

`<user>` is your own GitHub user name. If you take the packages from a fork's releases instead,
put the fork owner's account in the feed URL in place of `MFB-Technologies-Inc`. The source
mapping sends `EmbedPDF` and `EmbedPDF.*` to that feed and everything else to nuget.org, so the
token is never offered to another source.

> [!IMPORTANT]
> Every machine that restores your project needs the token, CI included. That's the cost of this
> feed over nuget.org, which would need a reserved package prefix and package signing that these
> packages don't have yet.

## Reference the packages

```xml
<PackageReference Include="EmbedPDF" Version="0.0.0-dotnet.<n>" />
```

Each release tag names its version, `0.0.0-dotnet.<n>`. `EmbedPDF` brings `EmbedPDF.Runtime`
with it. Add the others at the same version when you use them:

| Package | Add it when |
|---|---|
| `EmbedPDF` | Always. The viewer: <xref:EmbedPDF.PdfViewer>, every plugin and <xref:EmbedPDF.PixelBuffer>. Its assembly is `EmbedPDF.Viewer.dll` and its namespace `EmbedPDF`. |
| `EmbedPDF.Models` | Your UI binds to observable state. See [Binding the models to your UI](binding-models.md). |
| `EmbedPDF.Extensions.DependencyInjection` | You register the viewer with a service collection. See [Dependency injection](dependency-injection.md). |
| `EmbedPDF.Scripting.Jint` | Your documents run JavaScript actions. Pass <xref:EmbedPDF.Scripting.Jint.JintScriptEngineFactory> to the actions plugin. |
| `EmbedPDF.Runtime` | Never directly. It holds the native engine and no managed code. |

`EmbedPDF.Models` depends on exactly the `EmbedPDF` version it was built with, `[x.y.z]`, because
it calls the viewer's internals and any other version may lack them. Keep the two on the same
version.

The facade's assembly is `EmbedPDF.Viewer.dll` rather than `EmbedPDF.dll` because the second name
would collide with the Windows PDFium library, `embedpdf.dll`, on a case-insensitive file system.

### Install without a network

To build on a closed network, bring the packages in as a folder. On a connected machine with the
same .NET SDK, restore your project for the runtime you publish for, into a folder of its own:

```shell
dotnet restore -r linux-x64 --packages offline-packages
```

If you publish self-contained, trimmed, ReadyToRun or with NativeAOT, set `SelfContained`,
`PublishTrimmed`, `PublishReadyToRun` or `PublishAot` in the project file before you restore. Each
can need more packages, and on the closed network it's too late to fetch them.

The folder has everything the project needs, including the packages that EmbedPDF depends on and the
SDK's own. Copy it over, and make it the only source in the `nuget.config` there:

```xml
<configuration>
  <packageSources>
    <clear />
    <add key="offline" value="offline-packages" />
  </packageSources>
</configuration>
```

Then build and publish with the same `-r`. Repeat this for each new version and each runtime.
`packageSourceMapping` has to go, or map `*` to the folder.

The connected machine doesn't need a token if you take the packages from a
[release](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases) instead: each one has
the `.nupkg` files attached, with a `.sha256` beside each. Put them in a folder, add it as a source
beside nuget.org, and restore as above. A `packageSourceMapping` on that machine has to send
`EmbedPDF` and `EmbedPDF.*` to this folder. `EmbedPDF.Runtime` has a version of its own, so take the
file that's in the same release.

## Move to a newer version

These are previews, and any one of them may change or remove what you call. The number after
`dotnet.` only counts releases and doesn't tell you which do. Name an exact version in your
`PackageReference`, not a range or `*`, and move every EmbedPDF package at once.

Before you do, read the notes of each release between yours and the new one, on the [releases
page](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases). What can stop your code from
compiling is under "Breaking changes". That includes positional records that gained a
member, such as <xref:EmbedPDF.FormField>, if you construct or deconstruct one. Then rebuild and run
your tests, because a fix can change behavior without a compile error.

> [!IMPORTANT]
> Copies that [sync](sync.md) with each other and data you stored from one version, such as a
> checkpoint or a bundle, can outlive the version that wrote them. A version that can't read them
> refuses them, so try the new one on a copy of your stored data first.

## Runtimes

All five packages target `net10.0`, so your app needs .NET 10 or later. The four with managed code
set `IsAotCompatible`. A .NET 11 app uses the same `net10.0` assemblies. The target moves up only
when .NET 10 leaves support, in November 2028.

`EmbedPDF.Runtime` carries the native engine and the PDFium it links for five runtime
identifiers: `linux-x64`, `linux-arm64`, `osx-arm64`, `osx-x64` and `win-x64`.

On Linux it needs glibc 2.35 or later, as in Ubuntu 22.04 and Debian 12. It doesn't load on a
distribution with an older one, or on Alpine, which uses musl: choose a Debian or Ubuntu image for
your container. Creating a viewer throws <xref:EmbedPDF.NativeRuntimeNotFoundException> there.

> [!NOTE]
> NativeAOT publishing is supported on `linux-x64` and `linux-arm64` only. On the other runtime
> identifiers, publish framework-dependent. See [Known gaps](known-gaps.md).

The engine contacts no server by itself:
[What the viewer contacts](actions.md#what-the-viewer-contacts) lists what you can turn on.

It draws Western European text without any installed font. Text in another script whose font the PDF
doesn't embed can come out blank, above all on a server or in a container: see
[Fonts](known-gaps.md#fonts).

## Where the native library comes from

You don't set `LD_LIBRARY_PATH`, `DYLD_LIBRARY_PATH` or `PATH`. At run time the viewer looks for
its native host beside your application, where a RID-specific build copies it, then under
`runtimes/<rid>/native`, where a portable build leaves it, then through the runtime's own probing.
It loads PDFium from the host's directory first. The Linux and macOS hosts also carry a runpath to
their own directory, so either way finds it.

When no host loads, creating a viewer throws <xref:EmbedPDF.NativeRuntimeNotFoundException>, a
<xref:EmbedPDF.PdfException> that names the runtime identifier and lists every path it tried.
When a host was there but failed to load, the message says so and the loader's error is the
inner exception. To find out before you create a viewer, call
<xref:EmbedPDF.NativeRuntime.EnsureLoaded*>.

> [!NOTE]
> Each package family bundles its own PDFium. An app that references both the viewer and
> `EmbedPDF.Engine` loads two copies and pays their memory twice. [The engine
> reader](engine-reader.md) explains when to pick which.
