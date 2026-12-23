# Module embedpdf-compose

Jetpack Compose views over the models in `embedpdf-models`, drawn with Material 3. `PdfReader` is
the whole reader in one composable: pages, search, thumbnails, panels, tools and history. The
smaller pieces it's built from, such as `StageReader`, `SearchBar` and `ThumbnailStrip`, are
public too, so you can lay out your own screen.

Where to start:

- A whole reader: `PdfReader`
- Pages: `StageReader`, `PageImageView`, `TiledPageImage`, `ThumbnailStrip`
- Text: `SearchBar`, `SearchHighlightOverlay`, `TextSelectionOverlay`
- Tools, annotations and forms: `ToolPicker`, `AnnotationOverlay`, `FormLayer`
- Panels: `OutlinePanel`, `AttachmentPanel`, `HistoryControls`

See the [Android guides](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/) for installation and examples.
