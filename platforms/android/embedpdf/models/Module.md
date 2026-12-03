# Module embedpdf-models

Observable models over a `PdfViewer`, one per feature: the reader, the stage, search, text
selection, thumbnails, the outline, attachments, forms, tools and history. Each one exposes its
state as `StateFlow`s, so you can drive a View-based screen or a Compose one from the same model.
The module takes no Compose dependency. `PdfViewerViewModel` keeps one viewer alive across
configuration changes.

See the [Android guides](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/) for installation and examples.
