# ``EmbedPDFUI``

A ready-made SwiftUI reader, and the views it's built from.

## Overview

``PDFReaderView`` gives you a scrolling reader with search, selection and forms in one view. When
you want your own layout, compose the same pieces yourself: each view reads one model from
`EmbedPDFModels`, which this module re-exports.

## Topics

### Reader and components

- ``PDFReaderView``
- ``StageReaderView``
- ``PageImageView``
- ``TiledPageImage``
- ``ThumbnailStrip``
- ``ToolPicker``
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
