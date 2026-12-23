# Build and consume a local engine

Use the Gradle projects from your checkout when you need to change the Kotlin libraries or the
native engine. The demo uses the projects by default and reads the engine and generated bindings
that `build-aar.sh` writes into `platforms/android/embedpdf/bindings/src/main`.

## Build the engine and check the libraries

Use the amd64 development container with JDK 21, the SDK at `/opt/android-sdk`, NDK r29
at `/opt/android-ndk-r29`, and the Rust toolchain from `rust-toolchain.toml`. Run the build
from the repository root.

```bash
bash platforms/android/build-aar.sh
bash platforms/android/build-aar.sh test
PROFILE=dev bash platforms/android/build-aar.sh test
cd platforms/android/embedpdf && ./gradlew check
```

The first command builds the engine for both ABIs and runs checks. Pass `test` to add JVM tests
or set `PROFILE=dev` to build an unoptimized engine while iterating. The Gradle `check` task
runs the unit tests, lint, and `apiCheck`.

## Try the published layout locally

Run `./gradlew publishToMavenLocal` in `platforms/android/embedpdf` to write all five artifacts
to Maven Local. Use the [source installation](getting-started.md#from-source) steps to consume
that repository or include the projects. You can test the layout with the demo in a separate
Maven repository.

```bash
bash platforms/android/android-consumer.sh
```

## Run the demo

Build the demo from the repository root in the dev container after building the engine.

```bash
platforms/android/embedpdf/gradlew -p platforms/android/EmbedPDFDemo :app:assembleDebug
```

The demo opens the bundled `report.pdf`, the protected `encrypted-hello.pdf` with password
`hôtel`, or a PDF from the system picker. Use it to try ink, the thumbnail, bookmark, and
attachment panels, history, a note on the first page, and the metadata sheet.
`DocumentViewModel` holds the reader model so rotation keeps the document and activity
finish closes it.

> Note: The demo's minified release variant uses a debug signing key. Use it to check R8 and
> APK packaging locally. The contributor README records [device and emulator coverage].

[device and emulator coverage]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/docs/content/native/android/package-readme.mdx#device-runs
