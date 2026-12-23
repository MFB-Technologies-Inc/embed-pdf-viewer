# Module embedpdf

The Kotlin API for the PDF viewer engine. You build a `PdfViewer` from a `ViewerConfig`, start
it, open documents, and reach each plugin through its typed capability, such as `StageCapability`
or `AnnotationCapability`. A call that waits on the engine is a `suspend` function that throws
`PdfException`. A few only post work and return at once from any thread, such as
`StageCapability.panBy` and `InteractionCapability.dispatchPointer`. Events arrive as `Flow`s
from the `observe*` functions. The document fetchers carry opens from a URL or a `content:` `Uri`.

Where to start:

- Open, save and close: `PdfViewer`, `ViewerConfigBuilder`, `DocumentInfo`, `SaveMode`
- Fetch documents: `HttpDocumentFetcher`, `ContentResolverDocumentFetcher`, `DocumentFetcher`
- Show pages: `StageCapability`, `PageNavigator`, `PageZoom`, `RenderCapability`, `PageGeometry`
- Work with text: `SearchCapability`, `SelectionCapability`
- Annotate: `AnnotationCapability`, `AnnotationInfo`, `ToolId`, `StampCapability`,
  `MeasurementCapability`, `RedactionCapability`
- Fill and sign: `FormCapability`, `SignatureCapability`, `AndroidKeyStoreSigner`, `TrustAnchors`
- Edit the document: `PageEditCapability`, `OutlineCapability`, `AttachmentCapability`,
  `MetadataCapability`, `HistoryCapability`
- Sync edits: `DocumentSync`, `SyncStorage`, `SyncConnect`, `SyncRecovery`
- Handle errors: `PdfException`

See the [Android guides](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/) for installation and examples.
