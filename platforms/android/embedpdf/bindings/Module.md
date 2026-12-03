# Module embedpdf-bindings

The engine's native libraries for `arm64-v8a` and `x86_64`, and the Kotlin bindings generated for
them in the `uniffi.*` packages. Their documentation comes from the engine's Rust sources. You
normally reach these types through the `embedpdf` facade, whose typealiases name some of them.

> Note: The `uniffi.*` packages aren't supported API. A change to the engine can rename or
> reshape a generated type without notice, and the binary-compatibility checks cover
> `com.embedpdf.*` only.

See the [Android guides](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/) for installation and examples.
