# ``EmbedPDF``

Open, render, search, annotate, fill and sign PDF documents from Swift on iOS and macOS.

## Overview

A SwiftUI app shows a document with `PDFReaderView` and `PDFReaderModel`, from `EmbedPDFUI`
and `EmbedPDFModels`. <doc:GettingStarted> starts there and adds tools, an outline and form
input one step at a time.

Under the reader, you build a ``PDFViewer`` from a ``ViewerConfigBuilder``, then reach each
feature through a typed capability, such as ``SearchCapability`` or ``AnnotationCapability``.
The viewer engine owns the documents and their state; your app supplies the platform pieces it
can't, like the network transport and the signer.

## Topics

### Getting started

- <doc:GettingStarted>
- ``PDFViewer``
- ``ViewerConfigBuilder``
- ``ViewerConfig``
- ``Registration``

### Opening and saving

- <doc:OpeningAndSaving>
- ``DocumentFetcher``
- ``URLSessionDocumentFetcher``
- ``DocumentInfo``
- ``SaveMode``
- ``DocumentPermission``
- ``DocumentProtection``
- ``DocumentSync``
- ``ClientDocumentSync``
- ``ServerDocumentSync``
- ``SyncRecovery``
- ``SyncSend``
- ``SyncConnection``
- ``SyncStorage``
- ``SyncStorageSession``
- ``SyncChange``
- ``SyncSnapshot``
- ``SyncAuthor``

### Concepts

- <doc:Concepts>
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

- <doc:Plugins>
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

- <doc:Text>
- ``SearchCapability``
- ``SelectionCapability``

### Annotations

- <doc:Annotations>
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

- <doc:FormsAndSignatures>
- ``FormCapability``
- ``SignatureCapability``
- ``KeychainSigner``
- ``KeychainSignerError``
- ``TrustAnchors``
- ``URLSessionSignatureTransport``

### Pages, outline, attachments, metadata, history

- <doc:DocumentStructure>
- ``PageEditCapability``
- ``OutlineCapability``
- ``AttachmentCapability``
- ``MetadataCapability``
- ``HistoryCapability``

