# Installing

The viewer packages aren't on nuget.org. Each release tagged `0.0.0-dotnet.<n>`, titled "C# viewer",
has them attached as `.nupkg` files, which anyone can download without an account. Put them in a
folder, name the folder in your `nuget.config`, and add one package reference. There's [a package
feed](#use-the-package-feed-instead) too, for GitHub accounts that have been given access to it.

You need the .NET 10 SDK or later. If you don't have a project yet, make one:

```shell
dotnet new console -o ReadPdf
cd ReadPdf
```

## Download the packages

You need two files from one release: `EmbedPDF`, and the `EmbedPDF.Runtime` it brings along,
which has a version of its own. These are the ones of
[`0.0.0-dotnet.12`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/tag/0.0.0-dotnet.12).
In the project's folder, on macOS or Linux:

```shell
mkdir embedpdf-packages
cd embedpdf-packages
release=https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/0.0.0-dotnet.12
for package in EmbedPDF.0.0.0-dotnet.12 EmbedPDF.Runtime.0.0.0-engine.a16512672583905c; do
  curl -fLO "$release/$package.nupkg"
  curl -fLO "$release/$package.nupkg.sha256"
done
shasum -a 256 -c *.sha256
cd ..
```

On Windows, download the two `.nupkg` files from [that release's
page](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/tag/0.0.0-dotnet.12) into a
folder of the same name. For a newer version, look on the [releases
page](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases) for the highest
`0.0.0-dotnet.<n>`: the tag is the version, and the page lists other platforms' releases as well. Take
both files from the same release.

Then add the folder as a package source, in a `nuget.config` beside the project:

```xml
<!-- nuget.config -->
<configuration>
  <packageSources>
    <clear />
    <add key="nuget.org" value="https://api.nuget.org/v3/index.json" />
    <add key="embedpdf" value="embedpdf-packages" />
  </packageSources>
  <packageSourceMapping>
    <packageSource key="embedpdf"><package pattern="EmbedPDF" /><package pattern="EmbedPDF.*" /></packageSource>
    <packageSource key="nuget.org"><package pattern="*" /></packageSource>
  </packageSourceMapping>
</configuration>
```

The path is relative to the `nuget.config` file. The mapping takes `EmbedPDF` and `EmbedPDF.*` from
the folder and everything else from nuget.org. If your project already has a `nuget.config`, add the
`embedpdf` source and its mapping to it.

> [!IMPORTANT]
> Every machine that restores your project needs the folder, CI included. `EmbedPDF.Runtime` is about
> 110 MB, more than GitHub accepts for a file in a repository, so let CI run the download instead of
> committing the files.

## Reference the packages

```xml
<PackageReference Include="EmbedPDF" Version="0.0.0-dotnet.12" />
```

`EmbedPDF` brings `EmbedPDF.Runtime` with it. Add the others at the same version when you use them, and
put their files from the same release in the folder too:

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

### Use the package feed instead

The same packages are on a GitHub Packages NuGet feed, which saves you the downloads. It works only for
GitHub accounts that have been given access to the packages. For any other account a restore fails,
whatever its token allows.

With access, create a [personal access token
(classic)](https://github.com/settings/tokens/new?scopes=read:packages) with the `read:packages` scope.
GitHub Packages doesn't take a fine-grained token. Keep it out of source control, and pass it in
through an environment variable:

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
> Every machine that restores your project needs the token, CI included.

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

## Move to a newer version

These are previews, and any one of them may change or remove what you call. The number after
`dotnet.` only counts releases and doesn't tell you which do. Name an exact version in your
`PackageReference`, not a range or `*`, and move every EmbedPDF package at once. If you restore from a
folder, download all of them again, `EmbedPDF.Runtime` included.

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

An app published for one of them, with `dotnet publish -r <rid>`, grows by 51 to 72 MB, or 21 to 26 MB
zipped:

| Runtime | On disk | Zipped |
|---|---|---|
| `linux-x64` | 59 MB | 24 MB |
| `linux-arm64` | 54 MB | 22 MB |
| `osx-arm64` | 51 MB | 21 MB |
| `osx-x64` | 56 MB | 23 MB |
| `win-x64` | 72 MB | 26 MB |

Those are for `0.0.0-dotnet.12` in a console app that isn't self-contained. Without `-r` the app gets
the native files of all five. Leaving a plugin out of <xref:EmbedPDF.PdfViewerOptions> doesn't make it
smaller, because every plugin is in the one native library. It changes what runs, not the size.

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

## License

All five packages are under the [Apache License
2.0](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-dotnet.12/LICENSE).
`EmbedPDF.Runtime` also contains PDFium, which has its own license and asks that its notice goes with
every copy. Include that notice in your app's credits. Its text is the file `PDFIUM_LICENSE`, beside
the native library in `runtimes/<rid>/native` of the package.

## Report a problem

Open an [issue](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues) for a bug or a
question. Give the package version, the runtime identifier, the exception's `Code` and `Detail`, and a
PDF that shows it. Issues are public, so don't attach a file with somebody's data in it.

Don't open an issue for a security problem. [The security
policy](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/HEAD/SECURITY.md) says how to
report one in private.
