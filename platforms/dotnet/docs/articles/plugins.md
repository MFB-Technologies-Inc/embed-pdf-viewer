# Plugins

Everything the viewer does past opening and saving is a plugin, and no plugin is installed until
you ask for it. You choose them once, when you create the viewer, and reach each one through an
accessor that returns a capability.

## Choose the plugins

<xref:EmbedPDF.PdfViewerOptionsBuilder> installs one plugin per method:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Plugins.cs#builder)]

Each method returns a changed copy, so a builder is a value you can keep and extend. The same
options work as an object initializer on <xref:EmbedPDF.PdfViewerOptions>, if you prefer that:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Plugins.cs#initializer)]

Install only what you call. Asking for a plugin you left out throws
<xref:EmbedPDF.PdfException> with `unsupported`, even for a document that's closed or still
loading, so a capability you hold always has its plugin.

## Reach a plugin

Every accessor is a `Get...Async` method on <xref:EmbedPDF.PdfViewer>. A plugin that works on one
document takes that document; a viewer-wide one takes nothing. Here `viewer` is a started viewer
and `document` an open document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Plugins.cs#accessors)]

The capability is `IDisposable`. Disposing it releases its native handle and nothing else, so
take one when you need it and dispose it when you're done.

## The pointer hub

The interaction plugin is each document's pointer hub. It owns the active tool and sends every
pointer event to the plugins that handle one, which is why selection, links, annotations, forms
and measurement need it. <xref:EmbedPDF.InteractionCapability> is its capability, and the API
reference calls it the hub.

## What each plugin needs

Some plugins need another installed beside them, and some call back into your app through an
interface you implement or one the packages ship. Each capability's reference page has its
members.

| Option | Accessor | Reader feature | Model | Needs | Your app provides |
|---|---|---|---|---|---|
| `Metadata` | `GetMetadataAsync(document)` |  |  | | |
| `Search` | `GetSearchAsync(document)` | `Search` | <xref:EmbedPDF.Models.SearchModel> | | |
| `Render` | `GetRenderAsync(document)` | every reader | <xref:EmbedPDF.Models.ThumbnailModel> | | |
| `Interaction` | `GetInteractionAsync(document)` | `Selection`, `Tools`, `Links` | <xref:EmbedPDF.Models.ToolModel> | | <xref:EmbedPDF.IInteractionHandler> |
| `Feedback` | `GetFeedbackAsync()` |  |  | | <xref:EmbedPDF.IPlatformFeedback> |
| `Stage` | `GetStageAsync(document)` | every reader | <xref:EmbedPDF.Models.StageReaderModel> | | <xref:EmbedPDF.IStageInitialViewProvider> |
| `Selection` | `GetSelectionAsync(document)` | `Selection` | <xref:EmbedPDF.Models.TextSelectionModel> | `Interaction` | |
| `Link` | `GetLinkAsync(document)` | `Links` |  | `Interaction` | |
| `Annotation` | `GetAnnotationAsync(document)` | `Tools` |  | `Interaction` | <xref:EmbedPDF.IAnnotationFilePicker> |
| `History` | `GetHistoryAsync(document)` |  | <xref:EmbedPDF.Models.HistoryModel> | | |
| `Outline` | `GetOutlineAsync(document)` |  | <xref:EmbedPDF.Models.OutlineModel> | | |
| `Attachment` | `GetAttachmentsAsync(document)` |  | <xref:EmbedPDF.Models.AttachmentModel> | | |
| `Form` | `GetFormAsync(document)` |  |  | `Interaction` | <xref:EmbedPDF.IFormFocusTarget> |
| `Redaction` | `GetRedactionAsync(document)` |  |  | `Annotation` | |
| `Measurement` | `GetMeasurementAsync(document)` |  |  | `Interaction`, `Annotation` | |
| `Stamp` | `GetStampsAsync()` |  |  | `Interaction`, `Annotation` to place a stamp | <xref:EmbedPDF.IStampLibraryStore>, or <xref:EmbedPDF.FileStampLibraryStore> |
| `PageEdit` | `GetPageEditAsync(document)` |  |  | | |
| `ViewManager` | `GetViewManagerAsync()` |  |  | | |
| `Shell` | `GetShellAsync(document)` |  |  | | |
| `I18n` | `GetI18nAsync()` |  |  | | <xref:EmbedPDF.ILocaleLoader>, or <xref:EmbedPDF.EmbeddedResourceLocaleLoader> |
| `Commands` | `GetCommandsAsync()` |  |  | | <xref:EmbedPDF.IStandardCommandsPlatform> |
| `Actions` | `GetActionsAsync(document)` |  |  | | <xref:EmbedPDF.IActionExecutor>, a script engine such as <xref:EmbedPDF.Scripting.Jint.JintScriptEngineFactory> |
| `Signature` | `GetSignaturesAsync(document)` |  |  | `Form` | <xref:EmbedPDF.ISignatureSigner> (<xref:EmbedPDF.X509CertificateSigner>), <xref:EmbedPDF.ISignatureTrust> (<xref:EmbedPDF.TrustAnchors>) |

A reader feature installs its plugins, and <xref:EmbedPDF.Models.PdfReaderModel> builds their
models into the session for you. For any other model, take its capability from the accessor and
pass it to the model's constructor.

`Redaction` needs `Annotation`, and `Signature` needs `Form`, which each need `Interaction` in
turn. [Concepts](concepts.md#threading) says which thread calls each one.

> [!NOTE]
> A few calls need a second plugin and refuse on the call, not at the accessor:
> `RedactionCapability` needs `Selection` to mark a selection and `Search` to mark search
> matches, and `StageCapability.RegisterScrollHandlerAsync` needs `Interaction`.
