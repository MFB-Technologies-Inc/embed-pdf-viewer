# Module embedpdf-models

Observable models over a `PdfViewer`, one per feature. Start with `PdfReaderModel`: it starts
the viewer, opens documents, and makes the models its features need, such as `SearchModel` and
`ToolModel`. The others cover the stage, text selection, thumbnails, the outline, attachments,
forms and history. Each one exposes its
state as `StateFlow`s, so you can drive a View-based screen or a Compose one from the same model.
The module takes no Compose dependency. `PdfViewerViewModel` keeps one viewer alive across
configuration changes.

Where to start:

- A whole reader: `PdfReaderModel`
- A viewer and its open documents: `PdfViewerViewModel`, `ViewerModel`
- Pages: `StageReaderModel`, `TiledPageModel`, `ThumbnailModel`, `RenderRevisions`
- Text: `SearchModel`, `TextSelectionModel`
- Tools, annotations and forms: `ToolModel`, `AnnotationModel`, `AnnotationOverlayModel`, `FormLayerModel`
- Panels: `OutlineModel`, `AttachmentModel`, `HistoryModel`

See the [Android guides](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/) for installation and examples.
