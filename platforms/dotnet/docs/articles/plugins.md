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

## What each plugin needs

Some plugins need another installed beside them, and some call back into your app through an
interface you implement or one the packages ship. Each capability's reference page has its
members.

| Option | Accessor | Needs | Your app provides |
|---|---|---|---|
| `Metadata` | `GetMetadataAsync(document)` | | |
| `Search` | `GetSearchAsync(document)` | | |
| `Render` | `GetRenderAsync(document)` | | |
| `Interaction` | `GetInteractionAsync(document)` | | <xref:EmbedPDF.IInteractionHandler> |
| `Feedback` | `GetFeedbackAsync()` | | <xref:EmbedPDF.IPlatformFeedback> |
| `Stage` | `GetStageAsync(document)` | | <xref:EmbedPDF.IStageInitialViewProvider> |
| `Selection` | `GetSelectionAsync(document)` | `Interaction` | |
| `Link` | `GetLinkAsync(document)` | `Interaction` | |
| `Annotation` | `GetAnnotationAsync(document)` | `Interaction` | <xref:EmbedPDF.IAnnotationFilePicker> |
| `History` | `GetHistoryAsync(document)` | | |
| `Outline` | `GetOutlineAsync(document)` | | |
| `Attachment` | `GetAttachmentsAsync(document)` | | |
| `Form` | `GetFormAsync(document)` | `Interaction` | <xref:EmbedPDF.IFormFocusTarget> |
| `Redaction` | `GetRedactionAsync(document)` | `Annotation` | |
| `Measurement` | `GetMeasurementAsync(document)` | `Interaction`, `Annotation` | |
| `Stamp` | `GetStampsAsync()` | `Interaction`, `Annotation` to place a stamp | <xref:EmbedPDF.IStampLibraryStore>, or <xref:EmbedPDF.FileStampLibraryStore> |
| `PageEdit` | `GetPageEditAsync(document)` | | |
| `ViewManager` | `GetViewManagerAsync()` | | |
| `Shell` | `GetShellAsync(document)` | | |
| `I18n` | `GetI18nAsync()` | | <xref:EmbedPDF.ILocaleLoader>, or <xref:EmbedPDF.EmbeddedResourceLocaleLoader> |
| `Commands` | `GetCommandsAsync()` | | <xref:EmbedPDF.IStandardCommandsPlatform> |
| `Actions` | `GetActionsAsync(document)` | | <xref:EmbedPDF.IActionExecutor>, a script engine such as <xref:EmbedPDF.Scripting.Jint.JintScriptEngineFactory> |
| `Signature` | `GetSignaturesAsync(document)` | `Form` | <xref:EmbedPDF.ISignatureSigner> (<xref:EmbedPDF.X509CertificateSigner>), <xref:EmbedPDF.ISignatureTrust> (<xref:EmbedPDF.TrustAnchors>) |

`Redaction` needs `Annotation`, and `Signature` needs `Form`, which each need `Interaction` in
turn. [Concepts](concepts.md#threading) says which thread calls each one.

> [!NOTE]
> A few calls need a second plugin and refuse on the call, not at the accessor:
> `RedactionCapability` needs `Selection` to mark a selection and `Search` to mark search
> matches, and `StageCapability.RegisterScrollHandlerAsync` needs `Interaction`.
