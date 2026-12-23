# Getting started on Android

Show a PDF with [`PdfReader`], the ready-made Compose reader, then add tools, bookmarks and form
input one step at a time. A View-based app hosts the same reader in a `ComposeView`. Under the
reader is [`PdfViewer`], the engine handle, for work with no interface. The SDK runs on
Android 7.0 (API 24) or later.

[`PdfReader`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/compose/com.embedpdf.compose/-pdf-reader.html
[`PdfViewer`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-pdf-viewer/index.html

## Choose your dependency

| What you're building | Depend on | It brings |
|---|---|---|
| A Compose reader | `embedpdf-compose` | `embedpdf-models`, `embedpdf`, `embedpdf-bindings` |
| A reader with Views or your own Compose UI | `embedpdf-models` | `embedpdf` and `embedpdf-bindings` |
| Engine calls only | `embedpdf` | `embedpdf-bindings` |
| PDF JavaScript | Add `embedpdf-javascript` to any of the above | `androidx.javascriptengine` 1.1.1 |

All five artifacts use the group `com.embedpdf`. Use the same `0.0.0-android.<n>` release version
for your dependencies. The POMs pick `embedpdf-bindings` at its own engine version,
`0.0.0-engine.<hash>`.

| Requirement | Version |
|---|---|
| `minSdk` | 24 or later |
| `compileSdk` | 36 or later |
| ABIs | `arm64-v8a`, `x86_64` |
| Compose BOM in your app | 2026.06.01 or earlier (Compose UI 1.11.4, Material 3 1.4.0) |

> Note: The Kotlin standard library comes in through the POMs. Your app needs Kotlin 2.3 or
> later to read the libraries' metadata.
>
> Compose BOM 2026.08.00 and later resolve Compose 1.12 or later and raise your `compileSdk`
> floor to 37. The Compose module's BOM can raise the Compose versions on your runtime classpath,
> while your app's own BOM controls its compile classpath.

> Note: The JavaScript sandbox library declares `minSdk` 26. The `embedpdf-javascript` manifest
> includes `tools:overrideLibrary="androidx.javascriptengine"`, so your `minSdk` 24 app can merge
> it as-is. The viewer reports JavaScript unavailable below API 26.

## From the release zip

Download and verify the zip for your chosen [Android release]. The zip's root is a Maven
repository with all five artifacts, a `maven-metadata.xml` per artifact, and the checksums that
a remote repository serves. You can read it without a token.

[Android release]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/tag/0.0.0-android.15

Run these commands from your app's root to download and unpack the repository for
`0.0.0-android.15`.

```bash
V=0.0.0-android.15
base=https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases/download/$V
curl -fLO "$base/embedpdf-android-maven-$V.zip" -fLO "$base/embedpdf-android-maven-$V.zip.sha256"
sha256sum -c "embedpdf-android-maven-$V.zip.sha256"   # shasum -a 256 -c on macOS
unzip -q "embedpdf-android-maven-$V.zip" -d third_party/embedpdf-maven
```

Add the unpacked directory to `settings.gradle.kts`.

```gradle
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        maven {
            url = uri(settingsDir.resolve("third_party/embedpdf-maven"))
            content { includeGroup("com.embedpdf") }
        }
    }
}
```

Add the dependencies to your app module's `build.gradle.kts`. You can replace
`embedpdf-compose` with `embedpdf-models` or `embedpdf` from the table above.

```gradle
dependencies {
    implementation("com.embedpdf:embedpdf-compose:0.0.0-android.15")
    // Only for PDF JavaScript:
    implementation("com.embedpdf:embedpdf-javascript:0.0.0-android.15")
}
```

> Note: The zip contains both ABIs and the engine's native debug symbols. You can check the
> unzipped directory in, keep it in Git LFS, or download and unpack it in CI. The
> [release workflow] builds the demo with the same repository settings from the unzipped
> artifact before publication.

[release workflow]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/.github/workflows/release-android.yml

## From GitHub Packages

Check the release notes for the registry that received the artifacts. The release train chooses it
with `android_packages_repository`. Give each machine resolving the packages a classic personal
access token with `read:packages`, or use the job's `GITHUB_TOKEN` in a workflow of the repository
that holds them. GitHub Packages requires a token even for public packages.

In `settings.gradle.kts`, replace `OWNER/REPO` with the owner and repository holding the
packages. Use the same dependency coordinates as for the zip.

```gradle
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        maven {
            url = uri("https://maven.pkg.github.com/OWNER/REPO")
            content { includeGroup("com.embedpdf") }
            credentials {
                username = providers.gradleProperty("gpr.user").orNull ?: System.getenv("GITHUB_ACTOR")
                password = providers.gradleProperty("gpr.key").orNull ?: System.getenv("GITHUB_TOKEN")
            }
        }
    }
}
```

Keep `gpr.user` and `gpr.key` in your `~/.gradle/gradle.properties`. The Gradle block also reads
`GITHUB_ACTOR` and `GITHUB_TOKEN` when the job supplies them.

## From source

Run this in the dev container at the repository root to build the engine and publish all five
artifacts at a local version of your choosing.

```bash
bash platforms/android/build-aar.sh
cd platforms/android/embedpdf
./gradlew publishToMavenLocal -Pembedpdf.version=0.0.0-mine.1
```

Add `mavenLocal { content { includeGroup("com.embedpdf") } }` to your app's
`dependencyResolutionManagement.repositories`, and use `0.0.0-mine.1` in your dependency
coordinates. To pick up source changes in your next app build, you can instead substitute the
projects with an included build in `settings.gradle.kts`.

```gradle
includeBuild("../embed-pdf-viewer/platforms/android/embedpdf") {
    dependencySubstitution {
        substitute(module("com.embedpdf:embedpdf-bindings")).using(project(":bindings"))
        substitute(module("com.embedpdf:embedpdf")).using(project(":embedpdf"))
        substitute(module("com.embedpdf:embedpdf-javascript")).using(project(":javascript"))
        substitute(module("com.embedpdf:embedpdf-models")).using(project(":models"))
        substitute(module("com.embedpdf:embedpdf-compose")).using(project(":compose"))
    }
}
```

The [demo settings] use this included build by default. With `-Pembedpdf.fromMavenLocal`, the demo
resolves Maven Local instead. The [Local engine guide](local-engine.md) has the toolchain and
local consumer check.

[demo settings]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/platforms/android/EmbedPDFDemo/settings.gradle.kts

## Show a PDF in Compose

Hold `PdfReaderModel` in an Android `ViewModel` so your screen keeps its document after rotation.
Add `androidx.lifecycle:lifecycle-viewmodel-compose:2.9.4` to your app for `viewModel()`. The
[compiled sample] has the full composables, view model, and imports. The demo's
[`DocumentViewModel.kt`] adds a document picker, a metadata sheet, and a note button.

[compiled sample]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/research/multi-platform-rust-core-impl-plugins/platforms/android/embedpdf/samples/src/main/kotlin/com/embedpdf/samples/GettingStarted.kt
[`DocumentViewModel.kt`]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/research/multi-platform-rust-core-impl-plugins/platforms/android/EmbedPDFDemo/app/src/main/kotlin/com/embedpdf/demo/DocumentViewModel.kt

Give `ReaderViewModel.open` your PDF `bytes`. Keep `reader.close()` in a scope that outlives
`viewModelScope`, which is already cancelled when `onCleared()` runs.

<!-- sample: GettingStarted.kt#reader-view-model -->
```kotlin
class ReaderViewModel(application: Application) : AndroidViewModel(application) {
    // The default features: search, text selection, tools and links.
    val reader = PdfReaderModel(actionScope = viewModelScope)

    fun open(bytes: ByteArray) = viewModelScope.launch { reader.open(bytes, name = "report.pdf") }

    // close() destroys the viewer. viewModelScope is already cancelled here, so a
    // scope that outlives the ViewModel has to run it, or the viewer never closes.
    @OptIn(DelicateCoroutinesApi::class)
    override fun onCleared() {
        GlobalScope.launch(Dispatchers.Main) { reader.close() }
    }
}
```

In your `ReaderScreen` composable, take `model: ReaderViewModel = viewModel()` and pass
`model.reader` to `PdfReader`. Call `model.open(bytes)` when you have the PDF to display.

<!-- sample: GettingStarted.kt#reader-screen -->
```kotlin
PdfReader(model.reader, Modifier.fillMaxSize(), onError = { error -> Log.w("Reader", error.detail) })
```

That's a whole reader: pages, a search bar, a thumbnails panel, text selection and links.
`PdfReaderModel.open` reports PDF errors as `Phase.Failed`. The reader shows that failure and
passes the exception to `onError`. A locked document shows a password prompt. Use
`reader.open(URL(url))` to open a URL. For an Android `content:` URI, read it with your
`ContentResolver` on `Dispatchers.IO`, close the stream with `use`, and pass the bytes to
`reader.open`. A raw `PdfViewer` can open that URI directly with a
[content resolver fetcher](opening-and-saving.md#open-a-url-or-a-content-uri).

## Add a tool picker

The `TOOLS` feature, on by default, registers the `POINTER`, `PAN` and `ZOOM` tools and the
annotation tools, such as `INK`, `HIGHLIGHT`, `SQUARE`, `FREE_TEXT` and `NOTE`. Name the ones to
offer in `tools`, and the reader shows a picker under the pages:

<!-- sample: GettingStarted.kt#reader-tools -->
```kotlin
PdfReader(
    model.reader,
    Modifier.fillMaxSize(),
    // The `TOOLS` feature registers these; the picker labels them in the app's language.
    tools = listOf(ToolId.POINTER, ToolId.PAN, ToolId.INK, ToolId.HIGHLIGHT, ToolId.NOTE),
    onError = { error -> Log.w("Reader", error.detail) },
)
```

The picker has translated labels for those five tools. Any other tool reads as its id unless you
pass `toolLabel`. A tool the session doesn't register, such as a form tool without `FORMS`,
shows a disabled chip. `ToolId.builtIn` lists every tool id the SDK names, which is more than
any one reader registers.

## Add bookmarks, attachments and history

The features cover search, selection, tools, links and forms. Add any other plugin in the
model's `configure`. For the outline, attachment and history plugins, the reader adds their
views itself:

<!-- sample: GettingStarted.kt#reader-panels -->
```kotlin
// No feature installs these plugins, so `configure` adds them. The reader then
// shows a Bookmarks and an Attachments toggle, and undo and redo under the pages.
PdfReaderModel(
    configure = { it.outline().attachment().history() },
    actionScope = scope,
)
```

For a plugin the reader shows no view for, reach its capability through the session. This
suspend function reads the session from your `reader`, a `PdfReaderModel`, and moves its stage
to the last page.

<!-- sample: GettingStarted.kt#call-a-plugin -->
```kotlin
// Read the session each time: the next open or close replaces it.
val session = (reader.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: return
session.viewer.pageNavigator(session.document).goToLastPage()
```

## Take form input

Turn on `FORMS` to fill form fields and take signatures. The reader lays its form layer over
each page, so there's no view to add.

<!-- sample: GettingStarted.kt#reader-forms -->
```kotlin
// FORMS isn't a default feature. It installs the form and signature plugins.
PdfReaderModel(features = PdfReaderModel.Feature.entries.toSet(), actionScope = scope)
```

Text still open in a field's editor isn't in the document yet. See
[Save or sign with open editors](forms-and-signatures.md#save-or-sign-with-open-editors) before
you export.

The [Compose reader guide](compose-reader.md) shows a page overlay and the smaller pieces the
reader is built from. A View-based app hosts the reader in a `ComposeView`, as the
[Views guide](views-without-compose.md#show-the-ready-made-reader) shows.

## Work with the viewer directly

Under the reader is `PdfViewer`, the engine handle. It isn't a view. Use it for work with no
interface, or to reach a capability the reader's models don't wrap. From a suspend function, pass your PDF `bytes` to a viewer configured with the search plugin.
Start the viewer before opening the document, then use its search capability for that document.

<!-- sample: GettingStarted.kt#first-document -->
```kotlin
// `use` releases the native handle at the end, also when a call throws.
PdfViewer(ViewerConfigBuilder().search(SearchConfig())).use { viewer ->
    viewer.start()
    val document = viewer.open(bytes, name = "report.pdf")
    println("${document.pageCount} pages")

    // Each plugin you turned on is reached through a capability for one document.
    val search = viewer.search(document)
    for (hit in search.findAll(SearchQuery(text = "invoice"))) {
        println("page ${hit.pageIndex + 1u}: ${hit.snippet?.matched.orEmpty()}")
    }

    // Tears down the plugins and every open document, and waits for them.
    viewer.destroy()
}
```

You can call the viewer from any thread or dispatcher. The engine runs on a thread of its own.
Calls you make one after another in a coroutine run in that order, because each suspends until it's
done. Calls that overlap, from separate coroutines, can start and finish in any order, so wait for
a save to return before you close the document.

See [Plugin configuration](plugins.md) for the other ways to build `ViewerConfig` and the full
list of capabilities.

## Package your app

Add `<uses-permission android:name="android.permission.INTERNET" />` to your app's manifest if
it opens a URL. The libraries request no permissions themselves. Opens from bytes and
`content:` URIs need no network permission. Without the permission, a URL open ends in
`Phase.Failed`, and the exception's detail carries the network error.

> Note: An `http://` URL also needs your network security config to allow cleartext traffic to
> that host. Cleartext traffic is off by default starting in API 28.

The `embedpdf-bindings` consumer rules keep JNA and the generated `uniffi.*` classes that JNA
reaches by reflection. Your app needs no extra R8 rules.

The engine ships stripped and stored uncompressed, so it can map directly from the APK on a
16 KB page device. Use an App Bundle to deliver just one ABI per device, or configure ABI splits
in your app's `build.gradle.kts` when shipping APKs.

```gradle
android {
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "x86_64")
            isUniversalApk = false
        }
    }
}
```

You can ship only `arm64-v8a` with `defaultConfig { ndk { abiFilters += "arm64-v8a" } }`. This
drops `x86_64` emulators and devices. Keep `packaging { jniLibs { useLegacyPackaging = false } }`,
the default at `minSdk` 23 and above, and run `zipalign -c -P 16 4` on the APK you ship.

| ABI | Measured `libepdf_viewer_host.so` | Measured `libc++_shared.so` | Per-ABI total |
|---|---|---|---|
| `arm64-v8a` | 39,838,344 bytes | 1,374,336 bytes | 41,212,680 bytes |
| `x86_64` | 45,100,200 bytes | 1,337,488 bytes | 46,437,688 bytes |

Those measurements are from the minified demo build that produced a 92,403,389-byte universal
APK. The sizes change with the engine version.

### Native crash symbols

Fetch the `native-debug-symbols` classifier for the engine version your app resolved. The
release zip and the Maven registry both carry it. For example, in `build.gradle.kts` for a
build that resolves the `0.0.0-android.15` engine:

```gradle
val engineSymbols by configurations.creating
dependencies {
    engineSymbols("com.embedpdf:embedpdf-bindings:0.0.0-engine.23265cac3f4f0193:native-debug-symbols@zip")
}
```

Upload the zip to your store console, or unzip it and run `ndk-stack -sym <dir>/<abi>` on the
crash tombstone.
