# ``EmbedPDF``

Open, render, search, annotate, fill and sign PDF documents from Swift on iOS and macOS.

## Overview

You build a ``PDFViewer`` from a ``ViewerConfigBuilder``, then reach each feature through a typed
capability, such as ``SearchCapability`` or ``AnnotationCapability``. The viewer engine owns the
documents and their state; your app supplies the platform pieces it can't, like the network
transport and the signer.

## Topics

### Getting started

- ``PDFViewer``
- ``ViewerConfigBuilder``
- ``ViewerConfig``
- ``Registration``

### Opening and saving

- ``DocumentFetcher``
- ``URLSessionDocumentFetcher``
- ``PDFDocument``
- ``DocumentInfo``
- ``SaveMode``
- ``DocumentPermission``
- ``DocumentProtection``

### Concepts

- ``PageRef``
- ``PageGeometry``
- ``Point``
- ``Size``
- ``Rect``
- ``Quad``
- ``DocumentEvent``
- ``PDFError``
- ``ViewerError``
- ``JSONValue``
- ``Nullable``

### Plugins

- ``StageCapability``
- ``PageNavigator``
- ``PageZoom``
- ``RenderCapability``
- ``RenderSnapshot``
- ``RenderedPage``
- ``PageRenderResolution``
- ``InteractionCapability``
- ``ToolSwitcher``
- ``ToolID``
- ``LinkCapability``
- ``ActionsCapability``
- ``JavaScriptCoreEngineFactory``
- ``CommandsCapability``
- ``CommandHandler``
- ``ShellCapability``
- ``ViewManagerCapability``
- ``FeedbackCapability``
- ``I18nCapability``
- ``BundleLocaleLoader``

### Text

- ``SearchCapability``
- ``SelectionCapability``

### Annotations

- ``AnnotationCapability``
- ``AnnotationDraftsCapability``
- ``AnnotationSelectionCapability``
- ``AnnotationThreadsCapability``
- ``AnnotationToolsCapability``
- ``AnnotationDraft``
- ``AnnotationPatch``
- ``AnnotationInfo``
- ``AnnotationSubtype``
- ``AnnotationColor``
- ``MeasurementCapability``
- ``RedactionCapability``
- ``StampCapability``
- ``StampPreview``
- ``FileStampLibraryStore``

### Forms and signatures

- ``FormCapability``
- ``SignatureCapability``
- ``KeychainSigner``
- ``KeychainSignerError``
- ``TrustAnchors``
- ``URLSessionSignatureTransport``

### Pages, outline, attachments, metadata, history

- ``PageEditCapability``
- ``OutlineCapability``
- ``AttachmentCapability``
- ``MetadataCapability``
- ``HistoryCapability``
