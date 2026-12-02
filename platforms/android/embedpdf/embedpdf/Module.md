# Module embedpdf

The Kotlin API for the PDF viewer engine. You build a `PdfViewer` from a `ViewerConfig`, start
it, open documents, and reach each plugin through its typed capability, such as `StageCapability`
or `AnnotationCapability`. Every call is a `suspend` function that throws `PdfException`. The
document fetchers carry opens from a URL or a `content:` `Uri`.
