# ``EmbedPDFUI``

A ready-made SwiftUI reader, and the views it's built from.

## Overview

``PDFReaderView`` gives you a scrolling reader with search, selection and forms in one view. When
you want your own layout, compose the same pieces yourself. Most views take the model they observe
from `EmbedPDFModels`, which this module re-exports; ``PageImageView`` renders straight from a
`RenderCapability`.

## Topics

### Reader and components

- <doc:ReaderView>
- <doc:Components>
- ``PDFReaderView``
- ``StageReaderView``
- ``PageImageView``
- ``TiledPageImage``
- ``ThumbnailStrip``
- ``ThumbnailCell``
- ``ToolPicker``
- ``AnnotationOverlay``
- ``HapticFeedback``

### Text

- ``SearchBar``
- ``SearchHighlightOverlay``
- ``TextSelectionOverlay``

### Forms and signatures

- ``FormLayer``

### Pages, outline, attachments, metadata, history

- ``OutlinePanel``
- ``AttachmentPanel``
- ``AttachmentExportDocument``
- ``HistoryControls``
