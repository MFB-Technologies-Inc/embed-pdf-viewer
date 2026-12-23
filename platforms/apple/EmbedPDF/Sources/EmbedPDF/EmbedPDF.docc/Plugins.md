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

## Reach a plugin

Each plugin has an accessor on ``PDFViewer``. A per-document plugin takes the document, as
``PDFViewer/search(for:)`` does; a workspace plugin takes nothing, as ``PDFViewer/stamps()``
does. The capability it returns keeps the viewer alive, and after its document closes every
call throws ``PDFError/Code/instanceClosed``.

A plugin you left out is refused at its accessor with ``PDFError/Code/unsupported``, even for a
document that's closed or still loading. So a capability you hold always has its plugin.

## What each plugin needs

Some plugins need another beside them;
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
| commands | `commands()` | ``PDFViewer/commands()`` | | ``CommandHandler``, ``StandardCommandsPlatform`` |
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
> representations and their disposal, which the package doesn't have yet.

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

The commands plugin can install ready-made commands for the other plugins' actions, for your menus,
buttons and command palette. Name the lists you want with
``ViewerConfigBuilder/standardCommands(_:)``, beside
``ViewerConfigBuilder/commands(_:)``, and give the viewer a ``StandardCommandsPlatform`` for the
clipboard and the files:

@Snippet(path: "EmbedPDF/Snippets/Plugins/RunStandardCommands")

| List | Commands |
|---|---|
| `.stage` | `zoom:in`, `zoom:out`, `zoom:fit-width`, `zoom:fit-page`, `page:next`, `page:previous`, `page:first`, `page:last`, `view:rotate-clockwise`, `view:rotate-counterclockwise` |
| `.interaction` | `tool:pointer`, `tool:pan`, `tool:zoom`, and `tool:<id>` for every other registered tool |
| `.selection` | `selection:copy` |
| `.annotation` | `annotation:delete` |
| `.history` | `history:undo`, `history:redo` |
| `.render` | `tool:snapshot`, `snapshot:copy`, `snapshot:save`, `snapshot:clear` |
| `.document` | `document:download`, `document:print` |

A list doesn't install its plugin. Without the plugin its commands are there but disabled or
hidden, so name only the lists whose plugins you install.

`document:print` never prints, because printing isn't implemented. For an open document it's hidden by
default, and shows disabled when the `notAllowed` setting in ``CommandsSettings`` is `.disable`. With
no document, or one that's still loading, locked or failed, it can still show. Leave it out of your
menus by its id.

``CommandsCapability/commands(document:)`` gives each command's label, shortcuts and whether it's
enabled, and ``CommandsCapability/execute(_:document:args:)`` runs one. The package binds no keys. Pass
a key press to ``CommandsCapability/matchStroke(_:isMac:inTextField:)`` to find its command, or give
your own menu items the shortcuts.

> Important: Without ``PDFViewer/setCommandsPlatform(_:)``, a copy throws
> ``PDFError/Code/invalidInput``, but `document:download` reports `.executed` and saves nothing.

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

The actions plugin runs a document's JavaScript through the script engine you give it, set on
the ``ActionsConfig`` that the actions plugin installs with. Build that config with
``EmbedPDFBindings/ActionsConfig/forCurrentTimeZone(policy:triggers:openSequence:javascript:)``
to capture the device's current UTC offset for script dates. You can pass `policy`, `triggers`,
`openSequence` and `javascript` as needed. The offset stays fixed for the viewer's lifetime.

The package ships a script engine on JavaScriptCore. Pass
`ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory())` as `javascript`.

> Important: JavaScriptCore has no public execution time limit, so
> ``JavaScriptCoreEngineFactory`` enforces a script's time budget by abandoning its realm. A
> runaway script keeps one thread busy until the app exits. Memory and stack budgets aren't
> enforced. JavaScript on a real document also needs the form and annotation plugins, whose
> engine paths the script world reads.
