# Redact a document

Redacting takes two steps. You mark what has to go, then you apply the marks, which deletes the
content under them from the document. A mark on its own removes nothing: the text beneath it can
still be selected, copied and searched. Use `viewer.redaction(document)` to get the
[`RedactionCapability`].

Enable `interaction`, `annotation` and `redaction` in the
[viewer config](plugins.md#build-a-viewer-config).
The redact tool and marking the selection also need `selection`, and marking search matches needs
`search`. Without `selection` there is no redact tool, and activating it throws `not-found`, although
`canMark()` is `true`. The two calls throw `unsupported` without the plugin they need.

[`RedactionCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-redaction-capability/index.html

> Important: Applying can't be undone, and an ordinary save still holds the removed content. Save
> with `SaveMode.REWRITE` before you share the file. See
> [Save without the original](#save-without-the-original). If you redacted part of a picture, even that file
> [can still hold the original picture](#pictures-that-stay-in-the-file). If it's a scan, its
> [hidden text can stay](#hidden-text-that-stays-in-a-scan) too.

> Important: Redacting on a device hides nothing from the person who uses the app, because they already have the
> whole PDF. To keep something from someone, redact before the file reaches them, on your server or on the sender's
> device, and hand out only the rewritten file.

## Mark by hand

Turn on the redact tool and let the user select text or drag a box over an area. The tool stays on
until another one is activated. In the readers, [read each page's text first](commands-and-tools.md#get-the-text-ready-for-a-tool), or a drag over
text always draws a box.

> Important: In the readers, a box lands in the wrong place while the page is
> [larger than the reader](viewing.md#keep-pages-inside-the-reader), such as in landscape at the default zoom or
> after the user zooms in. The apply still reports success, and the text stays. Call `fitPage()` before you turn the tool on, tell people
> not to zoom in, and read the page's text after you apply. Or mark from code.

<!-- sample: Redaction.kt#tool -->
```kotlin
if (viewer.redaction(document).canMark()) {
    viewer.toolSwitcher(document).activateTool(ToolId.REDACT)
}
```

## Mark from code

<!-- sample: Redaction.kt#mark -->
```kotlin
val redaction = viewer.redaction(document)
// Page space: points from the page's top-left corner, y down.
redaction.markArea(Rect(x = 40.0, y = 30.0, width = 240.0, height = 60.0), letterhead)
redaction.markPage(appendix)
// Pages whose text isn't loaded are skipped, so load it first, also for pages nobody has looked at.
for (page in viewer.pages(document)) viewer.selection(document).ensureLoaded(page.page)
// One mark for each page the selection is on. Over many pages the returned list is short: read `pending()`.
redaction.markSelection()
// One mark for each match. This search replaces the one the user has open.
redaction.markMatches(SearchQuery(text = """[\w.+-]+@[\w-]+\.[\w.]+""", regex = true))
```

Let nobody search while `markMatches` runs. A search from the search bar takes its place, and the marks
are then incomplete or on the wrong text, with no error.

Turn a "mark selected text" button off while `selection(document).hasSelection()` is false. `markSelection()` clears the
selection when it's done. A "mark this page" button takes its page from `viewer.stage(document).currentPage()`. `markMatches(query, pages = listOf(page))` marks the matches on those pages only.

`markPage` covers the visible page. Text and pictures in margins the PDF crops off aren't removed, and stay
in the file.

Each call adds marks, even where there's one already, so `markPage` called twice leaves two on the
page. A mark is an annotation of the kind `redact`. The user can undo it. One drawn
over an area can be moved and resized. One made on text stays with its text: to change it, take it off
and mark again. Marks are saved with the document, and other PDF apps show them.

### Make a mark of your own

A mark is a `redact` annotation, so you can create one yourself, to give it a look of its own or to mark only the matches
you choose:

<!-- sample: Redaction.kt#own-marks -->
```kotlin
val annotations = viewer.annotations(document)
for (hit in viewer.search(document).findAll(SearchQuery(text = "Dana Smith")).take(2)) {
    val draft = RedactionAnnotationDraft(
        quadPoints = hit.segments.map { it.quad },
        interiorColor = Nullable.Value(AnnotationColor("#111827")),
        overlayText = Nullable.Value("NAME"),
        fontColor = AnnotationColor("#ffffff"),
        textAlign = AnnotationTextAlignment.CENTER,
    )
    annotations.create(draft, hit.page)
}
// One mark that exists. Nullable.Clear leaves the area blank, with the page showing through.
annotations.update(
    mark.annotationRef,
    RedactionAnnotationPatch(interiorColor = Nullable.Clear, overlayText = Nullable.Clear),
)
```

A draft doesn't take the redaction settings: without `interiorColor` it has no fill. With `quadPoints` you leave `rect`
out, and the quads decide what's removed, also along text at an angle. For an area, give a `rect` and no `quadPoints`.

`RedactionAnnotationPatch` restyles one mark with the same members: `fontFamily`, `fontSize`, `fontColor` and `textAlign`,
which is `LEFT` unless you set it and refuses `JUSTIFY` with `invalid-input`. `color` isn't the fill but the outline
shown until you apply: `#e44234` on marks from the tool and the calls above, `#ff0000` on a draft without one. The
settings can't say "no fill", so to leave an area blank, clear both members as the sample does.

### Buttons for marking and applying

This bar turns the tool on and off, and offers the apply with the number of marks:

<!-- sample: RedactionBar.kt#bar -->
```kotlin
/** What the bar shows, read in one go. */
class RedactionState(
    val canMark: Boolean = false,
    val canApply: Boolean = false,
    val marking: Boolean = false,
    val count: Int = 0,
)

/** One button turns the redact tool on and off, the other applies what's marked. */
@Composable
fun RedactionBar(viewer: PdfViewer, document: DocumentInfo, onApply: () -> Unit) {
    val scope = rememberCoroutineScope()
    val state by produceState(RedactionState(), viewer, document.id) {
        attempt {
            val redaction = viewer.redaction(document)
            viewer.annotations(document).refresh() // finds the marks the file came with
            // isApplying() has no event, so read again whenever the viewer changes.
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                val count = redaction.pendingCount().toInt()
                value = RedactionState(
                    canMark = redaction.canMark(),
                    canApply = count > 0 && redaction.canApply() && !redaction.isApplying(),
                    marking = viewer.toolSwitcher(document).activeToolId() == ToolId.REDACT,
                    count = count,
                )
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        BasicText(
            if (state.marking) "✓ Mark" else "Mark",
            Modifier.clickable(enabled = state.canMark) {
                scope.launch {
                    attempt {
                        val tools = viewer.toolSwitcher(document)
                        if (state.marking) tools.activateDefaultTool() else tools.activateTool(ToolId.REDACT)
                    }
                }
            },
        )
        BasicText("Apply ${state.count}", Modifier.clickable(enabled = state.canApply, onClick = onApply))
    }
}
```

`attempt` is a function of your own that catches a `PdfException` and logs it, and `onApply` runs the code under
[Apply](#apply).

## Review the marks

Show the user what's marked before anything is deleted.

<!-- sample: Redaction.kt#review -->
```kotlin
// Marks are annotations, so read those first. This also finds marks the file came with.
viewer.annotations(document).refresh()
val marks = viewer.redaction(document).pending()
```

Until you apply it, a mark shows as an outline, red unless you change its `color`, around the area or around each line of
text. The content stays readable under it. Some PDF apps show the fill and label it will leave while the pointer is
over it. The reader here doesn't.

Each `RedactionMark` has its `page`, `pageIndex`, `bounds` and `kind` (`TEXT` or `AREA`), which
is enough for a list whose rows scroll to the mark:

<!-- sample: Redaction.kt#reveal -->
```kotlin
viewer.stage(document).reveal(mark.page, StageRevealOptions(rect = mark.bounds))
```

`pendingCount()` gives the number for a badge. Both cover only the annotations that are loaded, hence the `refresh()`.
`pending(page)` and `pendingCount(page)` do the same for one page. `pendingItem(ref)` returns the mark behind an
annotation ref, or `null` when it isn't waiting to be applied.

Take a mark off again with `unmark`, or all of them with `clearPending()`. Turn that button off while `pendingCount()`
is 0.

<!-- sample: Redaction.kt#unmark -->
```kotlin
val redaction = viewer.redaction(document)
if (redaction.canUnmark(mark.annotationRef)) {
    val result = redaction.unmark(listOf(mark.annotationRef))
    result.failed.forEach { println("still marked: ${it.message}") }
}
```

To keep the list current, read it once and again on each event. `RedactionEventPendingChanged` can
also arrive when some other annotation on the page was deleted. Deleting a page takes its marks along without an
event here, so if your app edits pages, read the list again on a `DocumentEventPagesChanged` from
`viewer.observeDocumentEvents()` too.

<!-- sample: Redaction.kt#events -->
```kotlin
val redaction = viewer.redaction(document)
// UNDISPATCHED subscribes before launch returns, so the read below it misses nothing.
val job = launch(start = CoroutineStart.UNDISPATCHED) {
    redaction.observeEvents().collect { event ->
        when (event) {
            is RedactionEventPendingChanged -> {}
            // An apply sends no PendingChanged for the marks it used up.
            is RedactionEventApplied -> viewer.annotations(document).refresh()
        }
        show(redaction.pending())
    }
}
show(redaction.pending())
```

`RedactionEventApplied` has only its `result`. It doesn't say who applied, or where the change came from.

## Choose what shows in its place

An applied mark leaves a filled box, black unless you change it. It can carry a label, which is
white Helvetica by default. The color and font are settings; the label's text belongs to each mark.

<!-- sample: Redaction.kt#label -->
```kotlin
val redaction = viewer.redaction(document)
// For marks made from now on, in every document this viewer has open.
redaction.updateSettings(
    RedactionConfig(
        fill = "#111827",
        overlayText = RedactionOverlayText(color = "#ffffff", fontFamily = "helvetica-bold", fontSize = 0.0),
    ),
)
val mark = redaction.markArea(area, page)
redaction.updateLabel(mark.annotationRef, RedactionLabelPatch(overlayText = "REDACTED"))
```

| Setting | Default | What it does |
| --- | --- | --- |
| `fill` | `#000000` | The box's color |
| `overlayText.color` | `#ffffff` | The label's color |
| `overlayText.fontFamily` | `helvetica` | The label's font, one of the [built-in ones](annotation-types.md#fonts) |
| `overlayText.fontSize` | `0` | The label's size in points; 0 fits it to the box |

A mark keeps the style it was made with, so change the settings before you mark. To fill the box
with a repeated label, pass `repeat = true` in the `RedactionLabelPatch`; a repeated label with size
0 is drawn at 12 points. `clearOverlayText = true` removes a label. A form for the label can start from the mark's own
`overlayText` and `repeat`, and send `clearOverlayText = true` when the text is empty.

The label becomes ordinary page text, so people can select it and search for it. A mark from
another app keeps its own look: its drawing if it brings one, or else its own fill and label. With none of these
the content is removed and nothing shows in its place.

## Apply

<!-- sample: Redaction.kt#apply -->
```kotlin
val redaction = viewer.redaction(document)
// Ask first, before the user confirms something that would be refused.
if (!redaction.canApply()) return null
// apply() skips a mark that's no longer pending, so stop if one went away since the review.
if (!redaction.pending().map { it.annotationRef }.containsAll(confirmed)) return null
// The highlights, notes and other annotations that would go too. Form fields and popups aren't counted.
val alsoRemoved = redaction.estimateCollateral(confirmed).count.toInt()
if (!confirm(confirmed.size, alsoRemoved)) return null

try {
    // Find out now if this save is refused, as it is for a signed document or without doc.download.
    viewer.save(document, SaveMode.REWRITE)
    // There's no undo after this. applyPages(pages) and applyAll() take more than these marks.
    val result = redaction.apply(confirmed)
    val changed = result.results.count { it.status == RedactionPageStatus.APPLIED }
    println("redacted $changed pages, removed ${result.removedAnnotationCount} annotations")
} catch (e: PdfException) {
    // Every page is as it was, and the marks are still pending.
    println("nothing was redacted: ${e.message}")
    return null
}
// Any other save keeps the removed content in the file.
return viewer.save(document, SaveMode.REWRITE)
```

| Call | What it applies |
| --- | --- |
| `apply(refs)` | These marks. Skips any that aren't pending, and throws `not-found` when none is. |
| `applyPages(pages)` | Every mark on these pages. Throws `invalid-input` for an empty list or a page listed twice. |
| `applyAll()` | Every mark in the document |

> Important: `applyPages` and `applyAll` also apply marks that were in the file when you opened it,
> including ones made in another app and ones you haven't loaded. Review them first.

An apply is all or nothing. If one page fails, every page stays as it was, and the call throws. One
cause is an image under a mark that can't be decoded, even when the mark covers all of it. Another is a page whose only mark has no width or height.

The sample saves twice on purpose. A save that turns out to be refused after the apply would leave you with
a document you can't take back and can't share.

The result has one entry per page, `APPLIED` or `UNCHANGED` for a page without marks, and a
`removedAnnotationCount` for each page and for the whole apply. The count covers the annotations
under the marks, their popups and form fields, but not the marks themselves. `estimateCollateral` is
an estimate for a confirmation dialog, for the marks you pass or, without any, for every pending one. Its `refs` name the
annotations as well as their `count`, so you can list or highlight them. It compares rectangles of the annotations that are loaded,
and leaves out popups, form fields and annotations whose box is saved with its corners swapped. Expect the
apply to remove more.

After an apply, undo stops there. That change and everything before it can no longer be taken back,
in any part of the document. If you [sync](sync.md#what-pauses-the-exchange), the exchange pauses too.

Applies run one at a time, and a save waits for one that's running. `isApplying()` tells you whether
to show progress. An apply that has started finishes even if you cancel your coroutine, but the
cancelled call ends first. From then on `isApplying()` is `false`, while `lastResult()` and `pending()` still
show the old state until the apply is done. So run it in a scope that outlives the screen, and don't cancel
it.

## What gets removed

Under a mark:

- Text, a whole character at a time. A character goes if any part of its box is under the mark, so an
  area drawn a little too tall also takes letters from the next line. Check the page afterwards. The hidden
  text of a scan [can stay](#hidden-text-that-stays-in-a-scan).
- The pixels of images. The page gets a new image without them, not just a cover. The old one
  [can stay in the file](#pictures-that-stay-in-the-file). Under slanted text, the
  smallest upright box around the text is cleared.
- Lines, shapes and shading, cut off at the mark's edge.
- Other annotations and form fields that touch the mark, even partly, with their popups but not their
  replies. A form field
  that has no box left elsewhere is removed from the form. For a mark on text its lines decide, not the box around all
  of them, so a note between two marked lines stays.
- Content the page takes from a shared part of the file, such as a letterhead or a repeated logo, but only on the pages
  you marked.

The page also loses its stored thumbnail, its metadata and other apps' private data, which could
hold a copy of what was there.

Applying looks only at the pages and areas you marked. It doesn't look for the same words elsewhere,
so check these yourself:

- Other pages, headers and footers. `markMatches` finds the text, but not words inside a picture, and in a scan
  [the text it marks can stay](#hidden-text-that-stays-in-a-scan).
- Margins the PDF crops off. Nobody sees them in a reader, but what's in them stays in the file, also
  after `markPage`.
- Comments. A note beside the mark stays, and so can the replies to a comment that was removed, because
  each reply has a small box of its own. Read `annotations.list()` after you apply, and delete what
  repeats the content.
- Comments under the mark, too. One that has a reply can stay in the file with its text, although no list
  shows it any more. In a tagged PDF, made for screen readers, any removed annotation can. For the first,
  delete the comment with its replies before you apply. For the second, share an
  [`extract`](document-structure.md#split-a-pdf) instead of a save.
- Annotations and form fields whose box has no width or height. An apply never removes those. Delete them
  yourself.
- Bookmark titles and attached files. See [Document structure](document-structure.md).
- The document's title, author and other properties.
- The titles of accessibility tags, in a PDF made for screen readers. A tag's title can repeat a heading or
  a name. Applying removes the alternative text of the tags on the page content it takes out. It leaves their
  titles, and also the alternative text of a tag that belongs to a removed annotation or form field. No call
  here reads or changes either.
- A form field's value, when the field also has a box outside the mark.
- A calculated field's value, even when all its boxes are removed and also when it has only one. The list
  of calculations can keep the field, and its value, in the file. Delete the field with `form.delete(ref)` before you apply. Clearing it isn't enough.
- The form's XFA data, when `formKind` is [`XFA`](forms-and-signatures.md). It can repeat field
  values inside the file, and applying doesn't change it.

### Hidden text that stays in a scan

> Important: Many scans carry a hidden text layer, so people can search them. When its font has no
> shapes for its characters, a mark made from that text, by `markMatches`, `markSelection` or the redact
> tool, can leave all of the text or its first letter behind. The page shows the box and the apply reports
> `APPLIED`, but the text can still be searched and copied, also after a `SaveMode.REWRITE`.

For a scan, use `markArea` with a box at least one point larger than the text on every side. That can take a
letter of the next word too. After you apply, read the page's text before you share it, though that can miss a
letter that stands alone. A search for the word misses a part of it that stayed, and looking at the page doesn't show what's left.

### Pictures that stay in the file

> Important: After an apply, the unredacted picture can still be in the file, also after a
> `SaveMode.REWRITE`. No page shows it, but someone who takes the file apart can get it out. It happens
> when something else in the PDF lists the picture too: the other pages, because many PDF writers give all pages one
> list, or a footer or a stamp. The same goes for a
> drawing that's stored like a picture, with the text in it. The apply doesn't tell you.

An [`extract`](document-structure.md#split-a-pdf) of only the pages where you applied
a redaction often leaves this original out, but it can stay, such as when a footer or a stamp on the page lists the same
picture. With any other page in it, it's more likely to come along. That extract can also hold other
redacted content: something drawn through a pattern or a soft mask stays whole unless the mark covers all of it,
replacement text for screen readers stays when several pages share it, and so does
[what an apply doesn't look for](#what-gets-removed). Pictures of the pages you left out
[can come along too](document-structure.md#split-a-pdf). No call here is sure to remove them all, and
searching the file for the words doesn't prove they're gone: many PDFs store text as codes, or in pieces, that a search
doesn't match.

## Save without the original

`SaveMode.REWRITE` writes a file without the earlier versions of the document. It can still hold
[the original of a redacted picture](#pictures-that-stay-in-the-file), and a deleted page, comment or attached
file that [something else points at](#what-gets-removed). The default save,
`SaveMode.INCREMENTAL`, keeps the original bytes and appends the changes: the redacted text is gone
from the page, but anyone who cuts the appended part off has it back. `saveLayer` holds only the
changes and has to be opened over the original file, so it's no way to share a redacted document
either. [Save a PDF or just its edits](opening-and-saving.md#save-a-pdf-or-just-its-edits) compares
the three.

A signed document refuses a rewrite, because it would break the signatures. With only ordinary signatures
it doesn't refuse the apply, which breaks them all the same and can't be undone. Redact before you sign.

The file you opened isn't touched. The original on the device, in the document provider or on your
server still has everything, and so does any copy you made of it. Replacing or deleting those is up
to your app.

## Check permissions

| Check | True when |
| --- | --- |
| `canMark()` | The user may create annotations (`annotations:create`) |
| `canUnmark(ref)` | It's a pending mark, and the user may delete it |
| `canUpdateLabel(ref)` | It's a pending mark, and the user may change it |
| `canApply()` | The user has all of `doc.redact`, `doc.pages.modify` and `doc.annotate.modify` |

Without them, or on a document whose certification or field lock forbids it, `apply`, `applyPages` and
`applyAll` throw `permission-denied` and change nothing. Call `canApply()` before you ask the user to confirm: it's
`false` in all these cases.

`canUnmark` and `canUpdateLabel` follow the rules of any annotation, so someone with `annotations:delete:self` can take off
only the marks they made.

Marking and changing a label throw `permission-denied` without the permission, and `unmark` lists
the mark in `failed`. Marking doesn't need `doc.redact`, so one person can prepare the marks and
another apply them. Saving the result needs `doc.download`. See
[Permissions](concepts.md#permissions) for where these come from.
