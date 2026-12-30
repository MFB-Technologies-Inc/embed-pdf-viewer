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

Some settings go in the options, and the rest are changed through the plugin once the viewer runs. This
sets up a reader with two pages side by side, colors of its own and a yellow highlighter. It installs
no `Form` or `Redaction`, turns one command off and adds another. `approve` is your code:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Plugins.cs#several)]

[Settings](concepts.md#settings) says what each plugin lets you change.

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

Every plugin follows the same pattern: take the capability, change its settings, listen, call it and
read its state. This is all of it for `Search`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Plugins.cs#one-plugin)]

## What each plugin gives you

| Plugin | What it gives you | Guide |
|---|---|---|
| `Render` | Pictures of pages, thumbnails, and an event when one is out of date | [Rendering](rendering.md) |
| `Stage` | Layout, zoom, scrolling and rotation for a view of many pages | [Viewing](viewing.md) |
| `ViewManager` | Panes that show several documents | [Side by side](commands-and-panels.md#show-documents-side-by-side) |
| `Search` | Text and pattern search, with progress and a current hit | [Search](text.md#search) |
| `Selection` | Selected text, its boxes and its copy | [Select text](text.md#select-text) |
| `Interaction` | The active tool and the pointer events behind it | [Drawing tools](drawing-tools.md#activate-a-tool) |
| `Link` | The links on a page and a safe way to follow them | [Links](actions.md#read-and-follow-links) |
| `Annotation` | Highlights, shapes, ink, text boxes, notes and comments | [Annotations](annotations.md) |
| `Stamp` | Stamps from pictures and PDFs, and libraries that keep them | [Stamps](stamps.md) |
| `Measurement` | Distances, areas and the scale they use | [Measure](drawing-tools.md#measure) |
| `Redaction` | Marks for content to remove, and its removal | [Redaction](redaction.md) |
| `Form` | Fields to fill in, check, design and assign | [Filling in](forms-and-signatures.md), [designing](designing-forms.md) |
| `Signature` | Signing, certifying and validating | [Sign](forms-and-signatures.md#sign), [workflows](signature-workflows.md) |
| `PageEdit` | Inserting, moving, turning, deleting and extracting pages | [Edit pages](document-structure.md#edit-pages) |
| `Outline` | The document's bookmarks, to read and edit | [Outline](document-structure.md#outline) |
| `Attachment` | Files attached to the document | [Attachments](document-structure.md#attachments) |
| `Metadata` | The title, the author and other fields | [Metadata](document-structure.md#metadata) |
| `History` | Undo and redo | [History](document-structure.md#history) |
| `Actions` | What a document's buttons, opening actions and scripts may do | [Links and actions](actions.md) |
| `Commands` | Named actions with labels, shortcuts and an enabled state, for toolbars and menus | [Commands](commands-and-panels.md) |
| `Shell` | Which panels, dialogs and menus are open | [Open panels](commands-and-panels.md#track-open-panels) |
| `I18n` | Translated labels | [Translate](commands-and-panels.md#translate-your-interface) |
| `Feedback` | Haptic feedback, played by your app | [Haptics](commands-and-panels.md#give-haptic-feedback) |

Opening, saving and [sync](sync.md) belong to the viewer itself. There's no plugin for fonts, and
none for printing: see [Known gaps](known-gaps.md).

You can't write a plugin of your own. What you can add goes through the ones here: commands, pointer
tools, action executors, [a script engine](actions.md#run-document-javascript) and languages.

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
| `Commands` | `GetCommandsAsync()` |  |  | | <xref:EmbedPDF.IStandardCommandsPlatform>, and <xref:EmbedPDF.IViewerFileSaver> for files |
| `Actions` | `GetActionsAsync(document)` |  |  | | <xref:EmbedPDF.IActionExecutor>, a script engine such as <xref:EmbedPDF.Scripting.Jint.JintScriptEngineFactory> |
| `Signature` | `GetSignaturesAsync(document)` |  |  | `Form` | <xref:EmbedPDF.ISignatureSigner> (<xref:EmbedPDF.X509CertificateSigner>), <xref:EmbedPDF.ISignatureTrust> (<xref:EmbedPDF.TrustAnchors>) |

A reader feature installs its plugins, and <xref:EmbedPDF.Models.PdfReaderModel> builds their
models, except `ThumbnailModel`, into the session for you. For any other model, take its capability
from the accessor and pass it to the model's constructor. Four more models have no row:
`ViewerModel` follows the open documents, `AnnotationModel` says whether to offer annotation tools,
`TiledPageModel` draws a page at a high zoom, and `RenderRevisions` says which pages to draw again.
[The models](binding-models.md#the-models) lists them all.

`Redaction` needs `Annotation`, and `Signature` needs `Form`, which each need `Interaction` in
turn. [Concepts](concepts.md#threading) says which thread calls each one.

> [!NOTE]
> A few calls need a second plugin and refuse on the call, not at the accessor:
> `RedactionCapability` needs `Selection` to mark a selection and `Search` to mark search
> matches, `Annotation` has no highlight, underline or redact tool without `Selection`, and
> `StageCapability.RegisterScrollHandlerAsync` needs `Interaction`.
