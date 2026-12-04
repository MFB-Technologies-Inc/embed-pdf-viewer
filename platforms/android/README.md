<!-- Generated from docs/content/native/android/package-readme.mdx by docs/content/scripts/readmes.mjs. Edit there, then run `pnpm readme:sync`. -->

# Android

EmbedPDF's Android SDK gives you a Compose reader, observable models for your own UI, and
typed Kotlin capabilities for the Rust viewer. Use Android 7.0 (API 24) or later with
`arm64-v8a` or `x86_64`.

## Install and show a PDF

Follow [Getting started](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/android/getting-started) to add the release zip, a GitHub Packages
registry, or a local build to Gradle. For Compose, add
`com.embedpdf:embedpdf-compose:0.0.0-android.8` to your app module.

In your `ReaderScreen` composable, use the guide's `ReaderViewModel` as `model` and call
`model.open(bytes)` when you have the PDF. Pass `model.reader` to `PdfReader`.

<!-- sample: GettingStarted.kt#reader-screen -->
```kotlin
PdfReader(
    model.reader,
    Modifier.fillMaxSize(),
    tools = listOf(ToolId.POINTER, ToolId.INK),
    onError = { error -> Log.w("Reader", error.detail) },
)
```

[Android guides](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/android) · [Kotlin API reference](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/)

## Documentation

[Full documentation](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/android/)
