# ``EmbedPDFModels``

Observable models that turn the viewer's capabilities into state your interface can read.

## Overview

Each model is an `@Observable` class on the main actor that you create from a `PDFViewer` or one of
its capabilities. Nothing here imports SwiftUI, UIKit or AppKit, so you can drive any of them from
the interface framework you already use.

## Topics

### Models without a UI framework

- <doc:UsingModelsWithUIKitAndAppKit>
- ``ViewerModel``
- ``PDFReaderModel``
- ``StageReaderModel``
- ``RenderRevisions``
- ``TiledPageModel``
- ``ThumbnailModel``
- ``ToolModel``

### Text

- ``SearchModel``
- ``TextSelectionModel``

### Annotations

- ``AnnotationModel``

### Forms and signatures

- ``FormLayerModel``

### Pages, outline, attachments, metadata, history

- ``OutlineModel``
- ``AttachmentModel``
- ``HistoryModel``
