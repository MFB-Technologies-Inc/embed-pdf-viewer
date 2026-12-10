# ``EmbedPDFModels``

Observable models that turn the viewer's capabilities into state your interface can read.

## Overview

Start with ``PDFReaderModel``: it starts a viewer, opens one document at a time and makes the
models a reader shows, ready in its session. Every other model is an `@Observable` class on the
main actor that you create from a `PDFViewer` or one of its capabilities, for a plugin the reader
doesn't wrap or a reader of your own. Nothing here imports SwiftUI, UIKit or AppKit, so you can
drive any of them from the interface framework you already use.

## Topics

### Reader

- ``PDFReaderModel``
- ``StageReaderModel``
- ``ViewerModel``
- <doc:UsingModelsWithUIKitAndAppKit>

### Pages and rendering

- ``RenderRevisions``
- ``TiledPageModel``
- ``ThumbnailModel``

### Tools

- ``ToolModel``

### Text

- ``SearchModel``
- ``TextSelectionModel``

### Annotations

- ``AnnotationModel``
- ``AnnotationOverlayModel``

### Forms and signatures

- ``FormLayerModel``

### Pages, outline, attachments, metadata, history

- ``OutlineModel``
- ``AttachmentModel``
- ``HistoryModel``
