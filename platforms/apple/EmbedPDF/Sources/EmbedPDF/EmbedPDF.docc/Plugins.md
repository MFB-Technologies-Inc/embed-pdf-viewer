# Plugins

Choose the plugins a viewer installs, reach each one through its capability, and know what each
needs beside it.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Plugins/ConfigureAndNavigate")

## Choose the plugins

Everything past opening and saving is a plugin, and none is installed until you ask for it. The
viewer reads its ``ViewerConfig`` once, when you create it.

``ViewerConfigBuilder`` has one method per plugin, and each returns a changed copy, so a builder
is a plain value you can keep and extend. A field you don't set is the engine's default: the
plugin is left out, and the scope is `nil`, which follows the PDF's own permission flags
(<doc:Concepts> has the details). So `ViewerConfigBuilder().build()` equals `ViewerConfig()`, and
``PDFViewer`` takes either.

`ViewerConfig`'s memberwise initializer works too, as `ViewerConfig(search: SearchConfig())`.
Its parameter list grows with every plugin we add, which is why the builder exists. The cost is
a second spelling we keep in step; a test fails when `ViewerConfig` gains a field the builder
lacks.

Give this screen `.id(url)` where you present it. Save edits before changing files.
This reader sets the layout at startup and the colors when the session is ready, even if the
user has to unlock the file first. If text is selected, choosing Highlight can mark it immediately.

@Snippet(path: "EmbedPDF/Snippets/Plugins/ConfigureSeveralPlugins")

| Plugin | What it gives you | Guide |
|---|---|---|
| render | a page, or part of one, as an image | <doc:Rendering> |
| stage | a scrolling, zooming viewport over the pages | <doc:ViewingPages> |
| interaction | the active tool, and touches sent to whoever handles them | <doc:PanelsAndToolbars> |
| selection | selecting and copying text | <doc:Text> |
| search | finding text | <doc:Text> |
| link | finding and following links | <doc:LinksAndActions> |
| annotation | reading, drawing and editing annotations, comments included | <doc:Annotations> |
| stamp | libraries of stamps to place | <doc:Stamps> |
| measurement | scales, distances and areas | <doc:Measurements> |
| redaction | removing content for good | <doc:Redaction> |
| form | filling and building forms | <doc:FormsAndSignatures> |
| signature | signing, and checking signatures | <doc:Signatures> |
| history | undo and redo | <doc:UndoAndRedo> |
| outline | the bookmarks | <doc:Outline> |
| attachment | embedded files | <doc:AttachmentsAndMetadata> |
| metadata | the title, the author and the other properties | <doc:AttachmentsAndMetadata> |
| page-edit | turning, moving, inserting, removing and extracting pages | <doc:Pages> |
| view-manager | which documents are open in which pane | <doc:SeveralDocuments> |
| commands | actions with an id, a label, a state and a shortcut | <doc:Commands> |
| shell | which of your panels and menus are open | <doc:PanelsAndToolbars> |
| i18n | your strings and the command labels in several languages | <doc:Translations> |
| actions | what a PDF's buttons, links and scripts do | <doc:LinksAndActions> |
| feedback | haptics, when your code asks for them, or dispatches a long press that selects a word | [Haptics in Components](https://mfb-technologies-inc.github.io/embed-pdf-viewer/swift/documentation/embedpdfui/components#haptics) and ``FeedbackCapability`` |

## Reach a plugin

Each plugin has an accessor on ``PDFViewer``. A per-document plugin takes the document, as
``PDFViewer/search(for:)`` does; a workspace plugin takes nothing, as ``PDFViewer/stamps()``
does. The capability it returns keeps the viewer alive. After its document closes,
calls on a document capability generally throw ``PDFError/Code/instanceClosed``.
The stage's `setCamera`, `panBy`, `scrollBy` and `zoomAround` do nothing after close.

A plugin you left out is refused at its accessor with ``PDFError/Code/unsupported``, even for a
document that's closed or still loading. So a capability you hold always has its plugin.

## What each plugin needs

Call the builder methods in any order. The viewer puts the plugins in dependency order.
Some plugins need another beside them.
``PDFViewer/init(_:documentFetcher:)-(ViewerConfig,_)`` throws when one is
missing. Some call back into your app through a protocol you implement or one the package ships.

| Plugin | Builder | Accessor | Needs | Your app provides |
|---|---|---|---|---|
| metadata | `metadata()` | ``PDFViewer/metadata(for:)`` | | |
| search | `search(_:)` | ``PDFViewer/search(for:)`` | | |
| render | `render(_:)` | ``PDFViewer/render(for:)`` | | |
| interaction | `interaction()` | ``PDFViewer/interaction(for:)`` | | ``InteractionHandler`` |
| feedback | `feedback(_:)` | ``PDFViewer/feedback()`` | | ``PlatformFeedback``, or `EmbedPDFUI`'s `HapticFeedback` |
| stage | `stage(_:)` | ``PDFViewer/stage(for:)`` | | ``StageInitialViewProvider`` |
| selection | `selection()` | ``PDFViewer/selection(for:)`` | interaction | |
| link | `link()` | ``PDFViewer/link(for:)`` | interaction | |
| annotation | `annotation(settingsJSON:)` | ``PDFViewer/annotations(for:)`` | interaction | ``AnnotationFilePicker`` |
| history | `history()` | ``PDFViewer/history(for:)`` | | |
| outline | `outline()` | ``PDFViewer/outline(for:)`` | | |
| attachment | `attachment()` | ``PDFViewer/attachments(for:)`` | | |
| form | `form(_:)` | ``PDFViewer/form(for:)`` | interaction | ``FormFocusTarget`` |
| redaction | `redaction(_:)` | ``PDFViewer/redaction(for:)`` | annotation | |
| measurement | `measurement(_:)` | ``PDFViewer/measurement(for:)`` | interaction, annotation | |
| stamp | `stamp(_:)` | ``PDFViewer/stamps()`` | annotation, to place a stamp | ``StampLibraryStore``, or ``FileStampLibraryStore`` |
| page-edit | `pageEdit()` | ``PDFViewer/pageEdit(for:)`` | | |
| view-manager | `viewManager()` | ``PDFViewer/viewManager()`` | | |
| shell | `shell()` | ``PDFViewer/shell(for:)`` | | |
| i18n | `i18n(_:)` | ``PDFViewer/i18n()`` | | ``LocaleLoader``, or ``BundleLocaleLoader`` |
| commands | `commands()` | ``PDFViewer/commands()`` | | ``CommandHandler``, ``StandardCommandsPlatform``. Files go to a ``ViewerFileSaver`` |
| actions | `actions(_:)` | ``PDFViewer/actions(for:)`` | | ``ActionExecutor``, and a script engine such as ``JavaScriptCoreEngineFactory`` |
| signature | `signature(_:)` | ``PDFViewer/signatures(for:)`` | form | a signer such as ``KeychainSigner``, ``TrustAnchors``, ``URLSessionSignatureTransport`` |

The interaction plugin is each document's pointer hub. It owns the active tool and sends every
touch to the plugins that handle one, which is why selection, link, annotation, form and
measurement need it. Other pages, and the doc comments of ``ToolID`` and
``InteractionCapability``, call it the hub.

Redaction needs annotation, and signature needs form, and each of those needs interaction in
turn. Installed alongside, some plugins use each other without needing to: annotation uses
selection for markup from selected text and history for undo; outline uses stage, actions, link,
selection and i18n; attachment uses annotation and stage.

> Note: A few calls need a companion plugin and refuse on the call, with
> ``PDFError/Code/unsupported``, when it's left out.
> ``RedactionCapability/markSelection()`` needs selection, and
> ``RedactionCapability/markMatches(_:on:)`` needs search.
> ``StageCapability/registerScrollHandler(panFallback:)`` needs interaction.
> ``SignatureCapability/place(_:at:)`` with a `.free` target needs stamp for an `.asset` mark and
> annotation for a `.source` mark. Placing a stamp without annotation throws
> ``PDFError/Code/permissionDenied`` instead, and ``StampCapability/canPlace(in:)`` reads `false`.
> Every other optional companion is skipped without an error.

> Note: Printing isn't implemented. It needs a native `HostPrinter`, with prepared PDF or picture
> representations and their disposal, which the package doesn't have yet. <doc:OpeningAndSaving> shows
> how to print a saved copy with the system instead.

> Note: Flattening, which draws annotations and form fields into the page itself, has no call in the
> package either. ``PageEditCapability/extract(_:)`` copies pages with their annotations still
> editable. ``DocumentPermission/downloadFlattened`` names a permission the engine checks, but no Swift
> call makes the flattened copy it allows.

## From plugin to view

`EmbedPDFModels` turns a capability into observable state, and `EmbedPDFUI` draws that state. A
`PDFReaderModel` feature installs a plugin and makes its model for you, in the ready session.
For a plugin no feature installs, add it with `configure:` and make the model from the session's
viewer, as <doc:GettingStarted> does for the outline.

| Plugin | `PDFReaderModel` feature | Model | View |
|---|---|---|---|
| render, stage | every reader | `StageReaderModel`; `ThumbnailModel` and `TiledPageModel` are yours to make | `StageReaderView`; `ThumbnailStrip`, `PageImageView` and `TiledPageImage` are yours to place |
| search | `.search` | `SearchModel` | `SearchBar`, `SearchHighlightOverlay` |
| selection | `.selection` | `TextSelectionModel` | `TextSelectionOverlay` |
| link | `.links` | `StageReaderModel` | `StageReaderView` |
| interaction, annotation | `.tools` | `ToolModel`, `AnnotationOverlayModel`; `AnnotationModel` is yours to make | `AnnotationOverlay`; `ToolPicker`, which you place |
| form, signature | `.forms` | `FormLayerModel` | `FormLayer` |
| outline | none | `OutlineModel` | `OutlinePanel` |
| history | none | `HistoryModel` | `HistoryControls` |
| attachment | none | `AttachmentModel` | `AttachmentPanel` |
| feedback | none | none | `HapticFeedback` |

`PDFReaderView` shows the views for its features itself, except `ToolPicker`. For a thumbnail
strip, make a `ThumbnailModel` from `session.viewer.render(for: session.document)` and
`session.pages`.

## Standard commands

<doc:Commands> lists each standard command's id and covers shortcuts, a palette and commands of your
own.

## Change settings while it runs

Fifteen of the plugins have settings you can change at any time, with `updateSettings(_:)` on their
capability: stage, render, search, selection, interaction, annotation, measurement, redaction, stamp,
form, signature, history, i18n, commands and actions. <doc:Concepts> shows how, how far a change
reaches, and what needs a new viewer instead.

| Plugin | What its settings hold | Details |
|---|---|---|
| stage | layout, spacing, zoom limits, where things land, scrolling | <doc:ViewingPages> |
| render | full-page and tile rendering, snapshot scale and box | <doc:Rendering> |
| search | the colors of the hits, and where the view puts the active one | <doc:Text> |
| selection | the highlight and handle colors, and how far a drag goes before it selects | <doc:Text> |
| interaction | the default tool | <doc:PanelsAndToolbars> |
| annotation | tools, handles, snapping, what may be edited, what happens after drawing | <doc:AnnotationTools> |
| measurement | the default scale and the presets | <doc:Measurements> |
| redaction | the fill and the label's style | <doc:Redaction> |
| stamp | the preview's width, and whether dynamic stamps fill in | <doc:Stamps> |
| form | validation, field colors, which fields can be filled in, the field tools | <doc:FormsAndSignatures> |
| signature | the mode, certifying, timestamps and revocation | <doc:Signatures> |
| history | how many steps undo keeps, 100 by default | <doc:UndoAndRedo> |
| i18n | the language, the fallback and the language packs | <doc:Translations> |
| commands | commands and categories that are off, and how a disallowed one shows | <doc:Commands> |
| actions | the policy, the triggers, the open sequence, JavaScript | <doc:LinksAndActions> |

When you change `locales` through `I18nSettingsPatch`, send the whole configured list. The viewer
removes codes you omit from the previous list. Separately registered codes outside that list
stay, as do the loaders for lazy languages. See <doc:Translations>.

## One viewer or several

One viewer holds any number of documents (<doc:SeveralDocuments>), and that's the usual choice for an
app. Keep it, or the one `PDFReaderModel`, in the state of your app or scene, and pass it down or put it in the environment. A view that makes
its own starts another engine. Make a second one when something fixed at creation has to differ: another person's identity,
another scope, another set of plugins. Two viewers can run side by side and share nothing. Each has an
engine thread of its own, and a document open in both is loaded twice, with edits that don't meet.

## What the viewer doesn't have

- Fonts of your own. There's no way to register a font or a fallback, and no list of a document's
  fonts. The engine has built-in faces for the 14 standard PDF fonts. When a PDF doesn't
  embed the font, the engine can also ask the system for a substitute, for example for
  Chinese, Japanese or Korean text. Test the scripts you need on
  each device. If no font covers a character, it can appear blank. For new text boxes and
  changes to imported text, see <doc:FreeText>.
- An engine on a server. The Swift package always runs on the device (<doc:Security>).
- A setting for how images are encoded or for how edits to signed documents are treated.
  ``RenderCapability/renderPolicy()`` reads the render policy, and nothing sets it.

## Task-named entry points

``StageCapability`` and ``InteractionCapability`` are named after the engine part that does the
work, and each has dozens of members. Three small entry points are named after what you want to
do instead. Each forwards to its capability, and every member has the capability member's name,
signature and errors:

| To | Get | It forwards to | For everything else |
|---|---|---|---|
| move between pages | ``PDFViewer/pageNavigator(for:)`` | ``StageCapability`` | ``PageNavigator/stage`` |
| zoom and fit pages | ``PDFViewer/pageZoom(for:)`` | ``StageCapability`` | ``PageZoom/stage`` |
| pick the active tool | ``PDFViewer/toolSwitcher(for:)`` | ``InteractionCapability`` | ``ToolSwitcher/interaction`` |

The last column is the entry point's property that hands back the whole capability. A
`PDFReaderModel` reader doesn't need ``PDFViewer/toolSwitcher(for:)``: its session's `tools` is a
`ToolModel` that already picks the active tool.

They're additive. An entry point needs the same plugin and throws the same ``PDFError`` as its
capability. ``ShellCapability`` (which panels, sheets and menus are open) and
``ViewManagerCapability`` (documents as tabs in panes) don't get one: they're small, and their
members already say the task.

## When the typed API doesn't cover a field

A few calls take the engine's own JSON payload, for a field the typed layer doesn't cover yet:
``ViewerConfigBuilder/annotation(settingsJSON:)``, the annotation field bag
``AnnotationCapability/update(_:_:history:)-(AnnotationRef,String,Bool)``, and the form overloads
``FormCapability/create(draftJSON:)``, ``FormCapability/update(_:patchJSON:)`` and
``FormCapability/addWidget(to:placementJSON:)``.

The generated layer under the package, `EmbedPDFBindings`, isn't a product and isn't an API to build
on: its shape follows the engine and can change in any release. `import EmbedPDFBindings` does
compile, and a target that turns on `MemberImportVisibility` needs it (see <doc:GettingStarted>). Even
there, use the names `EmbedPDF` gives you. If you need something only the generated layer has, ask us
for a typed member.

## Scripts

A document's JavaScript is off until you give the actions plugin a script engine.
<doc:LinksAndActions> shows how, and what it can do.
