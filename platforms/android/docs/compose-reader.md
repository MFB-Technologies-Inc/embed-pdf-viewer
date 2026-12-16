# Build a Compose reader

Use [`PdfReader`] over a [`PdfReaderModel`] for the whole reader, or compose its public pieces.
Keep the model in a `ViewModel` so your screen keeps its document after rotation.
[Compose quick start](getting-started.md#show-a-pdf-in-compose).

[`PdfReader`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/compose/com.embedpdf.compose/-pdf-reader.html
[`PdfReaderModel`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/models/com.embedpdf.models/-pdf-reader-model/index.html

## What each feature installs

Each `PdfReaderModel.Feature` installs only the plugins it needs, and fills one field of the
ready session. Every reader also installs the render and stage plugins.

| Feature | Default | Plugins | Session field | What `PdfReader` shows |
|---|---|---|---|---|
| `SEARCH` | on | search | `search` | the search bar and hit highlights |
| `SELECTION` | on | interaction, selection | `selection` | text selection |
| `TOOLS` | on | interaction, annotation | `tools`, `overlay` | a tool picker for the `tools` you name, and annotations while they are drawn |
| `LINKS` | on | interaction, link | none: taps reach `onLinkActivation` | nothing extra |
| `FORMS` | off | interaction, form, signature | `form` | the form layer |

With `TOOLS`, the interaction plugin registers `POINTER`, `PAN` and `ZOOM`, and the annotation
plugin registers its drawing and markup tools, such as `INK`, `HIGHLIGHT`, `SQUARE`,
`FREE_TEXT` and `NOTE`. The annotation plugin is already there, so `configure` doesn't need to
add it.

`session.overlay` is an `AnnotationOverlayModel`. `PdfReader` runs its `start()` and puts an
`AnnotationOverlay` on each page, above the form layer and below your `pageOverlay`. It draws
a stroke or shape while you make it. After a commit it keeps drawing it until the page image
shows the new render, so the mark never blinks out. In a `StageReader` of your own, place
`AnnotationOverlay` over each page with `session.overlay` and run its `start()` once yourself.
A model you build yourself also needs `pageRendered(page)` each time
`StageReaderModel.presentedRevisions` moves; the session's model gets it already.

Each annotation change reads every page the overlay shows again, a commit on another page
included. Selection handles and a live move, resize or rotate aren't drawn by the overlay: they
show once the page re-renders. A form-field tool's preview draws without the field's tint or
placeholder.

Three panels need a plugin no feature installs. Add it in `configure`, and `PdfReader` shows
its view: `outline()` adds a Bookmarks toggle, `attachment()` an Attachments toggle, and
`history()` undo and redo under the pages. The thumbnails panel is always there.

## Use the ready-made reader

A ready document shows pages, a search bar, a toggle for each enabled panel (thumbnails,
bookmarks, and attachments), a tool picker, and history controls. At 600 dp of width or more,
panels sit beside the pages. Below it, panels open in a bottom sheet and search gets its own
row. A locked document shows a password prompt. A failed open shows a localized message and
passes its exception to `onError`.

In a composable, pass your `model` to the reader. Choose the tools you show, handle
`onLinkActivation` for external links, and use `pageOverlay` to draw in the page's frame.

<!-- sample: Reader.kt#reader -->
```kotlin
val context = LocalContext.current
PdfReader(
    model,
    Modifier.fillMaxSize(),
    tools = listOf(ToolId.POINTER, ToolId.HIGHLIGHT, ToolId.NOTE, ToolId.INK),
    // The reader never opens a web link itself.
    onLinkActivation = { activation ->
        if (activation is LinkActivationUri) {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(activation.uri)))
        }
    },
    onError = { error -> Log.w("Reader", error.detail) },
    // Laid over each visible page, in the page's frame.
    pageOverlay = { visiblePage, _ ->
        Box(Modifier.fillMaxSize().padding(8.dp), contentAlignment = Alignment.TopEnd) {
            BasicText("Page ${visiblePage.pageIndex + 1u}")
        }
    },
)
```

> Note: The reader saves open form controls, confirmations, and an attachment copy that's
> waiting for the save picker across configuration changes. The typed password stays out of
> saved state.

## Compose the pieces

You can arrange `StageReader`, `TiledPageImage`, `PageImageView`, `ThumbnailStrip`,
`SearchBar`, `OutlinePanel`, `AttachmentPanel`, `HistoryControls`, and `ToolPicker`
in your own screen. Each runs its model while composed. `TextSelectionOverlay` and
`SearchHighlightOverlay` draw over a page from a model you run separately.

A mouse wheel over `StageReader` scrolls the pages in any tool mode. Page overlays
can consume a wheel event before the reader handles it.

Inside a composable, read the current session from your `model`. This layout uses
`SearchBar` to run search, `StageReader` to draw and highlight hits, and `ThumbnailStrip`
to navigate pages.

<!-- sample: Reader.kt#custom-reader -->
```kotlin
val phase by model.phase.collectAsState()
val session = (phase as? PdfReaderModel.Phase.Ready)?.session ?: return
val scope = rememberCoroutineScope()
val search = session.search
val pageIndex by session.reader.pageIndex.collectAsState()
// ThumbnailModel needs the render capability, which takes a suspend call to get.
val thumbnails by produceState<ThumbnailModel?>(null, session) {
    value = try {
        ThumbnailModel(session.viewer.render(session.document), session.pages)
    } catch (e: PdfException) {
        Log.w("Reader", e.detail) // the document closed, say
        null
    }
}

Column(Modifier.fillMaxSize()) {
    // Each piece runs its model while it's composed.
    if (search != null) SearchBar(search)
    StageReader(session.reader, Modifier.weight(1f)) { visiblePage ->
        val info = session.pageInfo(visiblePage) ?: return@StageReader
        // The overlays draw a model something else runs: here, the search bar.
        if (search != null) SearchHighlightOverlay(search, visiblePage, info, Modifier.fillMaxSize())
    }
    thumbnails?.let { strip ->
        ThumbnailStrip(
            strip,
            session.pages,
            current = session.pages.getOrNull(pageIndex)?.page,
            onSelect = { page ->
                scope.launch {
                    try {
                        session.viewer.pageNavigator(session.document).goToPage(page.page)
                    } catch (e: PdfException) {
                        Log.w("Reader", e.detail) // the document closed, say
                    }
                }
            },
        )
    }
}
```

The engine leaves search highlights to the UI. `SearchHighlightOverlay` draws each line of
each hit on the page, using `highlight.color`, `highlight.activeColor`, and the
`highlight.blendMode` from `SearchModel.highlight`. The overlay maps page coordinates to the
frame, so it follows zoom and rotation. `PdfReader` places it below the text selection.
The overlay takes no touches and adds no semantics.

> Note: Colors accept CSS hex, `rgb()`, `rgba()`, or a basic color name. An unrecognized
> value uses the plugin's default for that slot. Below API 29, blend modes outside Porter-Duff
> fall back to multiply. The model reads highlight settings on each state revision, which adds
> an engine call during scrolling.

## Enable form input

Choose `PdfReaderModel.Feature.FORMS` when you create the `reader` model. The defaults leave
it off. It adds the form plugin, the signature plugin, and the
[pointer hub](plugins.md#the-pointer-hub). You can enable every feature with
`PdfReaderModel.Feature.entries.toSet()`.

<!-- sample: Reader.kt#features -->
```kotlin
// Each feature installs the plugins it needs. FORMS also installs signatures.
val reader = PdfReaderModel(
    features = setOf(
        PdfReaderModel.Feature.SEARCH,
        PdfReaderModel.Feature.SELECTION,
        PdfReaderModel.Feature.TOOLS,
        PdfReaderModel.Feature.LINKS,
        PdfReaderModel.Feature.FORMS,
    ),
    configure = { it.history() },
)
```

With forms enabled, `session.form` is a `FormLayerModel`. It is `null` without the feature.
A config that omits the signature plugin can still open a form. In that case, tapping a signature
or image widget has no effect.

`PdfReader` places `FormLayer` above text selection and below your `pageOverlay`. With `TOOLS`,
the annotation overlay sits between the form layer and your `pageOverlay`, so a stroke drawn
over a field shows. `PdfReader` runs
the form model's `start()` while the document shows, and cancels observation when the
session ends at a new open or close. The rendered page paints the fields. The form layer
adds a tint, edge, placeholder, and controls. A tap toggles a checkbox or radio, runs a
button's action, opens a text editor, a dropdown menu, or a list box dialog, or makes a
signature or image widget the target of the next mark or picture. TalkBack reads the field
label and the value of text and choice controls.

A single-line field's keyboard Next action commits and moves to the next field. Done or
lost focus also commits. Text commits when you tap outside the widgets, hide the keyboard,
turn off input, or pick a tool. While a tool other than the default is active, it receives
all touches instead of the form layer.

After a commit the box keeps showing the typed text until the page image shows it. A
`FormLayerModel` you build yourself needs the page's revisions for that: pass
`reader::presentedRevision` and `reader::renderRevision` as its last two arguments, and keep the
reader's `run()` running, which counts them. Without them, a text committed while an earlier
commit's image is being drawn shows its old value until the next image. The same happens if you
draw the page images yourself and call only `pageRendered`: call the reader's `pagePresented`
first, as `StageReader` does.

> Note: Back can hide the keyboard while the field still has focus, and multiline editors
> can have no Done key. Hiding the keyboard commits the draft in both cases.

> Note: A widget gets a target of at least 48 dp per axis where space allows. The layer never
> extends it more than halfway to its neighbour or past the page's edge, and disables
> Compose's touch-target expansion within the layer. A 12 dp checkbox can pick up a tap about 18 dp outside the
> rendered box.

A tap in a widget's target goes to the widget alone, so a double tap on a checkbox presses it
twice and doesn't zoom. A long press there belongs to the widget too and starts no text
selection: to select text right beside a small widget, press a little further away. A widget near
the page's edge gets a smaller target, since the distance to the edge limits it on all four
sides. One that touches the edge takes a tap only on itself.

While a text editor is open, a tap on the page outside every widget ends the edit. What's under
the layer gets that tap too, so it can also follow a link. A scroll, a pinch or a long press there
keeps the edit, and the keyboard stays up through it. The exception is a pinch with its fingers on
two pages, which can end the edit. Hiding the keyboard ends the edit once the keyboard has stayed
away for 250 ms, so text you dismiss with Back commits that much later.

Read `session.form?.error` for the last failed write, focus move, signature or image target,
or press whose action couldn't be started, and `session.form?.lastRejection` for the last
rejected value. The layer leaves error display to your app. Listen for
`SignatureEventTargetChanged` from `session.viewer.signatures(session.document)` to see
the active signature or image target.

> Note: A form write reloads widgets on every loaded page. A stage revision, including a
> scroll, reads the layer's mode and settings.

See [Save or sign with open editors](forms-and-signatures.md#save-or-sign-with-open-editors)
before exporting a document with form input.
