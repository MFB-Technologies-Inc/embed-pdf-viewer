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
- <doc:SeveralDocuments>
- <doc:SyncingAnnotations>
- ``DocumentFetcher``
- ``URLSessionDocumentFetcher``
- ``DocumentInfo``
- ``SaveMode``
- ``SaveOutcome``
- ``ViewerPlatform``
- ``ViewerFileSaver``
- ``ViewerFilePicker``
- ``ViewerURIOpener``
- ``ViewerAlertPresenter``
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
- <doc:Permissions>
- <doc:Security>
- <doc:KnownLimits>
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

### Plugins and interface

- <doc:Plugins>
- <doc:Commands>
- <doc:PanelsAndToolbars>
- <doc:Theming>
- <doc:Translations>
- <doc:LinksAndActions>
- ``CommandsCapability``
- ``CommandHandler``
- ``ShellCapability``
- ``I18nCapability``
- ``BundleLocaleLoader``
- ``LinkCapability``
- ``ActionsCapability``
- ``JavaScriptCoreEngineFactory``
- ``FeedbackCapability``

### Viewing

- <doc:ViewingPages>
- <doc:Rendering>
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
- ``ViewManagerCapability``

### Text

- <doc:Text>
- ``SearchCapability``
- ``SelectionCapability``

### Annotations

- <doc:Annotations>
- <doc:AnnotationTools>
- <doc:FreeText>
- <doc:Comments>
- <doc:Stamps>
- <doc:Measurements>
- <doc:Redaction>
- <doc:ImportingAnnotations>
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
- <doc:BuildingForms>
- <doc:CopyingFields>
- <doc:FieldFormats>
- <doc:FormData>
- <doc:Signatures>
- <doc:SignatureVerdicts>
- <doc:TrustLists>
- <doc:SigningFlow>
- ``FormCapability``
- ``SignatureCapability``
- ``KeychainSigner``
- ``KeychainSignerError``
- ``SignatureClaims``
- ``SignatureClaimedAttribute``
- ``SignatureClaimsProvider``
- ``TrustAnchors``
- ``URLSessionSignatureTransport``

### Pages, outline, attachments, metadata, history

- <doc:DocumentStructure>
- <doc:Pages>
- <doc:Outline>
- <doc:AttachmentsAndMetadata>
- <doc:UndoAndRedo>
- ``PageEditCapability``
- ``OutlineCapability``
- ``AttachmentCapability``
- ``MetadataCapability``
- ``HistoryCapability``

