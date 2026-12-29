# Getting started on Android

Show a PDF with [`PdfReader`], the ready-made Compose reader, then add tools, bookmarks and form
input one step at a time. A View-based app hosts the same reader in a `ComposeView`. Under the
reader is [`PdfViewer`], the engine handle, for work with no interface. The SDK runs on
Android 7.0 (API 24) or later.

[`PdfReader`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/compose/com.embedpdf.compose/-pdf-reader.html
[`PdfViewer`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-pdf-viewer/index.html

## Choose what to build on

| You want | Start with | You write |
|---|---|---|
| A finished reader | [`PdfReader`](#show-a-pdf-in-compose) and a `PdfReaderModel` | The screen around it |
| Your own interface | [`StageReader` and the other pieces](compose-reader.md#compose-the-pieces), or [the models with Views](views-without-compose.md) | The toolbars, panels and layout |
| No interface | [`PdfViewer`](#work-with-the-viewer-directly) | Everything the user sees |

You can start with the first and move down. The ready-made reader is built from the same pieces,
over the same viewer. What it can't do is show several documents: it holds one at a time, and a
[tabbed app](tabs.md) builds on the pieces.

## What stays on the device

The engine is a native library that runs inside your app's process. It opens, renders, searches,
edits and saves on the device, so nothing is uploaded and it all works offline. There's no cloud
engine to switch to.

The network comes in only where you ask for it: a URL you open, the signature services you
configure, and the [sync connection](sync.md) you provide. A PDF can also ask to open a link or
send a form, and your app decides what happens then. [Links and actions](links-and-actions.md)
lists every case, which is what you need for an app that runs without a network.

## Options the native viewer doesn't have

If you know the web viewer, a few of its options have no counterpart here:

- Fonts. You can't register a font, set a fallback one or list the fonts. Text whose font isn't in
  the PDF is drawn with a substitute, and a character the substitute lacks as an empty box, so check your own files if they use Chinese, Japanese or
  Korean text without embedding the font.
- An image encoder. A page image arrives as raw pixels, and your app encodes it.
- A policy for editing signed documents, and a render policy.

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
| JDK that runs Gradle | 17 or later. Tested with 21 |
| Android Gradle Plugin | 8.9.1 or later. Tested with 9.5.3 |
| Gradle | 8.11.1 or later. Tested with 9.9.3 |
| Compose BOM in your app | 2026.06.01 or earlier (Compose UI 1.11.4, Material 3 1.4.0) |

> Note: The Kotlin standard library comes in through the POMs. Your app needs Kotlin 2.3 or
> later to read the libraries' metadata.
>
> The lowest JDK, plugin and Gradle versions are what the libraries, their dependencies and
> `compileSdk` 36 ask for. We haven't built an app with them, or with anything below the tested ones. A newer
> plugin needs a newer Gradle, as [Google's table][agp] says.
>
> Compose BOM 2026.08.00 and later resolve Compose 1.12 or later and raise your `compileSdk`
> floor to 37. The Compose module's BOM can raise the Compose versions on your runtime classpath,
> while your app's own BOM controls its compile classpath.

[agp]: https://developer.android.com/build/releases/about-agp

> Note: The JavaScript sandbox library declares `minSdk` 26. The `embedpdf-javascript` manifest
> includes `tools:overrideLibrary="androidx.javascriptengine"`, so your `minSdk` 24 app can merge
> it as-is. The viewer reports JavaScript unavailable below API 26.

### Take an update

This is a preview, so any release can rename or remove part of the API, or change what a call does. Pin one
exact version, and read the notes of each release after yours before you move: they're on the [releases page],
and in the repository as `docs/releases/0.0.0-android.<n>.md`. Update all the `com.embedpdf` artifacts
together. There's no migration guide besides those notes.

[releases page]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/releases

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
mkdir -p third_party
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
> artifact before publication. It holds only the EmbedPDF artifacts, so a machine without internet also needs mirrors
> of `google()` and `mavenCentral()`.

[release workflow]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/.github/workflows/release-android.yml

## From GitHub Packages

All five artifacts are in this repository's registry, `0.0.0-android.15` included. They're public, but
GitHub Packages requires a token even so: give each machine resolving the packages a classic personal
access token with `read:packages`. The zip needs none, but you keep its files yourself.

Add the registry to `settings.gradle.kts`. Use the same dependency coordinates as for the zip.

```gradle
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
        maven {
            url = uri("https://maven.pkg.github.com/MFB-Technologies-Inc/embed-pdf-viewer")
            content { includeGroup("com.embedpdf") }
            credentials {
                username = providers.gradleProperty("gpr.user").orNull ?: System.getenv("GITHUB_ACTOR")
                password = providers.gradleProperty("gpr.key").orNull ?: System.getenv("GITHUB_TOKEN")
            }
        }
    }
}
```

Keep `gpr.user`, your GitHub user name, and `gpr.key`, the token, in your `~/.gradle/gradle.properties`,
not in the project. In CI, the Gradle block reads `GITHUB_ACTOR` and `GITHUB_TOKEN` instead. Set `GITHUB_TOKEN`
from a secret that holds your token.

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
The [compiled sample] has the full composables, view model, and imports. The demo's
[`DocumentViewModel.kt`] adds a document picker, a metadata sheet, and a note button.

[compiled sample]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/research/multi-platform-rust-core-impl-plugins/platforms/android/embedpdf/samples/src/main/kotlin/com/embedpdf/samples/GettingStarted.kt
[`DocumentViewModel.kt`]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/research/multi-platform-rust-core-impl-plugins/platforms/android/EmbedPDFDemo/app/src/main/kotlin/com/embedpdf/demo/DocumentViewModel.kt

The SDK keeps Material 3 and the activity library out of its API, so your app adds its own. These
are the versions the demo builds with. In the project's `build.gradle.kts`:

```gradle
plugins {
    id("com.android.application") version "9.5.3" apply false
    // AGP 9 compiles Kotlin itself, with 2.2.10. This raises it to a version that reads the SDK.
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}
```

In the app module's `build.gradle.kts`, beside the `embedpdf-compose` line you added above:

```gradle
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}
android {
    compileSdk = 36
    buildFeatures { compose = true }
}
dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.06.01"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.4")
}
```

The view model opens a PDF from its `bytes`, or from the `content:` URI a file picker returns. Keep
`reader.close()` in a scope that outlives `viewModelScope`, which is already cancelled when
`onCleared()` runs.

<!-- sample: GettingStarted.kt#reader-view-model -->
```kotlin
class ReaderViewModel(application: Application) : AndroidViewModel(application) {
    // The default features: search, text selection, tools and links.
    val reader = PdfReaderModel(actionScope = viewModelScope)

    fun open(bytes: ByteArray) = viewModelScope.launch { reader.open(bytes, name = "report.pdf") }

    /** Opens the `content:` Uri a file picker returned. */
    fun open(uri: Uri) = viewModelScope.launch {
        val resolver = getApplication<Application>().contentResolver
        val bytes = try {
            withContext(Dispatchers.IO) { resolver.openInputStream(uri)?.use { it.readBytes() } }
        } catch (e: IOException) {
            Log.w("Reader", "couldn't read the file", e) // tell the user here
            null
        } catch (e: SecurityException) {
            Log.w("Reader", "no access to the file", e)
            null
        }
        if (bytes != null) reader.open(bytes, name = "report.pdf")
    }

    // close() destroys the viewer. viewModelScope is already cancelled here, so a
    // scope that outlives the ViewModel has to run it, or the viewer never closes.
    @OptIn(DelicateCoroutinesApi::class)
    override fun onCleared() {
        GlobalScope.launch(Dispatchers.Main) { reader.close() }
    }
}
```

In your `ReaderScreen` composable, take `model: ReaderViewModel = viewModel()` and pass
`model.reader` to `PdfReader`:

<!-- sample: GettingStarted.kt#reader-screen -->
```kotlin
PdfReader(model.reader, Modifier.fillMaxSize(), onError = { error -> Log.w("Reader", error.detail) })
```

The activity shows that screen under a button that picks a file. Declare it in your manifest as the
launcher activity:

<!-- sample: GettingStarted.kt#reader-activity -->
```kotlin
class MainActivity : ComponentActivity() {
    private val model: ReaderViewModel by viewModels()

    // Gets the file the user picked, or null if they went back.
    private val picker = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) model.open(uri)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            MaterialTheme {
                // The padding keeps the button and the reader clear of the system bars.
                Column(Modifier.fillMaxSize().safeDrawingPadding()) {
                    TextButton(onClick = { picker.launch(arrayOf("application/pdf")) }) { Text("Open a PDF") }
                    ReaderScreen(model)
                }
            }
        }
    }
}
```

A device with no app for choosing files, such as some managed ones, makes `launch` on a file or photo picker throw `ActivityNotFoundException`. Catch it and tell the user if
your app runs on such devices.

> Important: Open from the picker's callback, or from another action of the user's. A call in
> `LaunchedEffect(Unit)` runs again after a rotation, and opening closes the document that was
> there, unsaved edits included.

That's a whole reader: pages, a search bar, a thumbnails panel, text selection and links to
other pages. A web link does nothing until you pass `onLinkActivation`: see
[Open links safely](links-and-actions.md#open-links-safely).
`PdfReaderModel.open` reports PDF errors as `Phase.Failed`. The reader shows that failure and passes
the exception to `onError`. A locked document shows a password prompt. Use `reader.open(URL(url))`
to open a URL. `PdfReaderModel` doesn't take a `content:` URI, which is why the view model reads the
bytes. A raw `PdfViewer` can open that URI directly with a [content resolver
fetcher](opening-and-saving.md#open-a-url-or-a-content-uri).

## Add a tool picker

The `TOOLS` feature, on by default, registers the `POINTER`, `PAN` and `ZOOM` tools and the
annotation tools, such as `INK`, `HIGHLIGHT`, `SQUARE`, `FREE_TEXT` and `NOTE`. Leave `ZOOM` out of
your picker: in the reader, [a drag with it does nothing](viewing.md#zoom-to-an-area). Name the ones to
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

`HIGHLIGHT` needs a page's text before the first drag on it works:
[read it when the page appears](commands-and-tools.md#get-the-text-ready-for-a-tool).

The picker has translated labels for those five tools. Any other tool reads as its id unless you
pass `toolLabel`. A tool the session doesn't register, such as a form tool without `FORMS`,
shows a disabled chip. `ToolId.builtIn` lists every tool id the SDK names, which is more than
any one reader registers.

## Add your own toolbar and colors

`PdfReader` is a composable like any other, so your buttons go beside it. They act on the document
through the session, which is there once the phase is `Ready`. This toolbar zooms, shows the
current level and hands the document to a share function of yours:

<!-- sample: GettingStarted.kt#reader-toolbar -->
```kotlin
val phase by model.reader.phase.collectAsState()
val session = (phase as? PdfReaderModel.Phase.Ready)?.session
val scope = rememberCoroutineScope()
// The reader and its controls take their colors from the theme.
MaterialTheme(colorScheme = lightColorScheme(primary = Color(0xFF00696D))) {
    Column(Modifier.fillMaxSize()) {
        if (session != null) {
            val stage = session.reader.stage
            val camera by session.reader.camera.collectAsState()
            Row(verticalAlignment = Alignment.CenterVertically) {
                TextButton(onClick = { scope.launch { stage.zoomOut() } }) { Text("-") }
                Text("${((camera?.zoom ?: 1.0) * 100).roundToInt()}%")
                TextButton(onClick = { scope.launch { stage.zoomIn() } }) { Text("+") }
                TextButton(onClick = { onShare(session) }) { Text("Share") }
            }
        }
        PdfReader(model.reader, Modifier.weight(1f), onError = { error -> Log.w("Reader", error.detail) })
    }
}
```

To leave a feature out as well, name the others when you make the model, such as
`PdfReaderModel(features = setOf(Feature.SEARCH, Feature.SELECTION, Feature.TOOLS), actionScope = viewModelScope)` for a reader without links. [Several settings
at once](plugins.md#build-a-viewer-config) adds a layout and the colors of marks.

[Share a copy](opening-and-saving.md#share-or-print-a-copy) has a share function. Zooming in
[stops enlarging the page](viewing.md#keep-pages-inside-the-reader) at the reader's size. For zoom modes,
page navigation and layouts, see [Pages, zoom and layout](viewing.md). To give an action a label,
a shortcut and an enabled state that several buttons share, register a
[command](commands-and-tools.md). [Appearance](appearance.md) covers dark mode, page colors and
the reader's languages.

## Add bookmarks, attachments and history

The features cover search, selection, tools, links and forms. They're fixed when you make the `PdfReaderModel`, so another set needs a new
model. Add any other plugin in the model's `configure`. For the outline, attachment and history plugins, the reader adds their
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

This goes from a PDF to a marked copy: it draws page 1, searches, highlights the first hit, saves and closes.

<!-- sample: GettingStarted.kt#start-to-end -->
```kotlin
val config = ViewerConfigBuilder().render(RenderConfig()).search(SearchConfig()).interaction().annotation()
return PdfViewer(config).use { viewer ->
    viewer.start()
    val document = viewer.open(bytes, name = "report.pdf")

    val first = viewer.pages(document).first()
    // Turned as the file stores the page. The width is that of the turned picture.
    val options = RenderPageOptions(width = 1000.0, rotation = first.geometry.turn)
    val picture = viewer.render(document).renderPage(first.page, options)
    picture.image.toBitmap().compress(Bitmap.CompressFormat.PNG, 100, preview)

    val hit = viewer.search(document).findAll(SearchQuery(text = "total")).firstOrNull()
    if (hit != null) {
        viewer.annotations(document).create(
            HighlightAnnotationDraft(quadPoints = hit.segments.map { it.quad }, color = AnnotationColor("#ffd400")),
            page = hit.page,
        )
    }

    val marked = viewer.save(document)
    viewer.close(document)
    viewer.destroy()
    marked
}
```

You can call the viewer from any thread or dispatcher. The engine runs on a thread of its own.
Calls you make one after another in a coroutine run in that order, because each suspends until it's
done. Calls that overlap, from separate coroutines, can start and finish in any order, so wait for
a save to return before you close the document.

### When something is missing

| You see | Cause | Fix |
|---|---|---|
| Plugins that don't work, with no clear error | `open` ran before `start()` returned. Nothing checks the order | Wait for `start()`, then open |
| `UNSUPPORTED` from `viewer.search(document)` and the like | The plugin isn't in the config | [Add it](plugins.md#plugin-settings) before you make the viewer |
| `INVALID_STATE` from a model | Its `run()` isn't running | Launch `run()` for as long as the screen shows. The Compose views do it themselves |
| A URL open that ends in `FAILED`, or `Phase.Failed` in the reader | The app has no `INTERNET` permission | [Declare it](#package-your-app) |
| `UnsatisfiedLinkError` from the first viewer you make, or the first `open` of a `PdfReaderModel` | The app has no native library for the device's ABI | [Ship that ABI, or keep the app off the device](#package-your-app) |

The engine writes nothing to logcat. Errors that no call throws arrive in [`viewer.observeReportedErrors()`](concepts.md#errors).

### Test code that uses the viewer

The native libraries are built for Android's ABIs only, so a test on your computer's JVM can't open a PDF. Put it in `androidTest`
and run it on a device or an emulator. Make, start and destroy a viewer in each test, so no document or setting
reaches the next one.

### Use one viewer or several

One viewer holds many documents, and one is enough for most apps. The permission scope and the
[identity](opening-and-saving.md#say-who-is-editing) are fixed when you make it, so a second user,
or documents with other permissions, need a viewer of their own. Two viewers share no documents,
settings or history and can be on screen together. Each one costs threads of its own and the memory
of what it has open.

Make the viewer once and keep it where every screen can reach it, in your `Application` or in a shared `ViewModel`. Call `start()` early, before the first
document is needed: that open is then quicker.

### Change settings later

The plugins, scope, identity and fetcher can't change after you make the viewer. Most plugins'
settings can. Search, selection, history, rendering and the stage each have `updateSettings`, which
keeps the fields you leave out, and `resetSettings`, which goes back to what you configured. The
viewer has the same pair for its accent and page colors. The new values apply to every document in
that viewer, except the stage's: each document has its own [layout](viewing.md#choose-a-layout).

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
the default at `minSdk` 23 and above, and run `zipalign -c -P 16 4` on the APK you ship. Leaving out a plugin doesn't make the library smaller.

An APK with such a filter doesn't install on a device of another ABI. Without one it can: JNA and Compose bring libraries for 32-bit devices too, so Android takes the
app for a match. Making the first viewer there throws `UnsatisfiedLinkError`, and a later one `NoClassDefFoundError`. Neither is a `PdfException`, so the
reader's `onError` doesn't get it and the app crashes. `catch (e: LinkageError)` gets both.

| ABI | Measured `libepdf_viewer_host.so` | Measured `libc++_shared.so` | Per-ABI total |
|---|---|---|---|
| `arm64-v8a` | 45,155,928 bytes | 1,374,336 bytes | 46,530,264 bytes |
| `x86_64` | 51,405,896 bytes | 1,337,488 bytes | 52,743,384 bytes |

Those are the libraries in the `0.0.0-android.15` release. The sizes change with the engine version.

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

### Licenses and credits

All five packages are under the [Apache License 2.0][license]. The engine inside `embedpdf-bindings` contains
PDFium, which has [a license of its own][pdfium license] that asks for its notice to go with the binary. The
packages don't include that text, so add it to your app's credits. Other libraries the packages bring in, such
as JNA, have their own licenses too.

[license]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/LICENSE
[pdfium license]: https://github.com/MFB-Technologies-Inc/embed-pdf-runtime/blob/e7735d39292448b5ab725bf468625a9ec4eeb2da/LICENSE

## Report a problem

Open an [issue] for a bug or a question. Say which `0.0.0-android.<n>` you use, the device and its Android
version, and the `code` and `detail` of the `PdfException`. Attach a PDF that shows the problem only if
anyone may see it: issues are public.

Don't report a security problem there. [SECURITY.md] says how to do that privately.

[issue]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues
[SECURITY.md]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/SECURITY.md
