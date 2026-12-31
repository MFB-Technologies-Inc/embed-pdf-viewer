# Redaction

Mark text, images and drawings for review, then apply the marks to remove the content.
You can undo a mark. Applying is permanent.

> Warning: Applying alone doesn't make a PDF safe to share. When disclosure would cause harm,
> share only reviewed pictures of the pages, as in “Share pictures of the pages” below.
> For a searchable, fillable copy, the sample deletes overlapping annotations, applies the
> marks, extracts every page and clears the title. Even that copy can keep hidden content.
>
> Work on a private copy with editing paused. The default incremental save keeps the original
> bytes at the start of the file. Apply and rewrite before the first signature. Earlier signed
> revisions can contain the original content. If a signature blocks marking or applying,
> redact the unsigned original and have the result signed again.

The original on disk or on your server still holds everything. Redact before the file reaches
the recipient, for example on your server. Redacting on their device is too late. Check the
output wherever you process it.

Before you apply, check what else could hold the same information.

| Where to look | What to do |
|---|---|
| A field with several boxes | If any box stays outside the marks, the field keeps its value. Mark every box or delete the field. |
| XFA data | Refresh the form. Require `.ready` from `status()` and a value from `snapshot()` (see <doc:FormsAndSignatures>). If `formKind` is `.xfa`, applying leaves the XML data intact. Share reviewed pictures instead. |
| Text elsewhere in the PDF | Even a rewrite can keep accessibility tag titles and IDs, named destinations, page label prefixes, layers, scripts and article threads. You can't inspect or edit those tag titles and IDs here. If you can't check the output, share only reviewed pictures. |

``RedactionCapability`` comes from ``PDFViewer/redaction(for:)``. Its plugin needs interaction and
annotation, and marking text also needs selection or search. The sample uses
the form plugin to check for XFA, plus page edit and metadata to make the copy. Review
the individual fields yourself. Deletions before the apply stand even if the apply or the copy fails.

A search with no matches succeeds, as can `applyAll()` with no marks. Stop if an expected
match is missing, even if you marked other areas.

In `approve`, show every mark on its page, including marks already in the file. Show each
line of a text mark. If any line has an empty box, show the mark's whole rectangle instead.
That's what applying removes. If you can't establish the region, refuse approval and ask
the person to remove the mark and draw it again.

Compare the regions with every place you meant to cover. Return `true` only when the person
confirms that exact set. Keep editing and sync off through export. The check and the apply
are separate calls.

Both copy examples stop if a mark changes or has no usable region. They check the returned scope,
require `.applied` on every expected page and check that no marks remain. On cancellation or
failure, discard the working copy. On success, open the **copy for review**. Inspect every page
for missed text and images and check the fields, comments and attachments that remain.

Start with `markAndReview` at the end of the example. It opens a private copy and makes the marks.
`makeReviewCopy` asks for approval, checks that the marks still match, removes overlapping
annotations and makes the new PDF. The helpers at the top refresh annotations and check what
the marks cover.

@Snippet(path: "EmbedPDF/Snippets/Redaction/RedactAndSave")

## Mark what to remove

People mark by hand with the ``ToolID/redact`` tool: a drag over text marks the text, and a drag elsewhere
marks an area. Each call adds marks. Marking the same area, page or matches twice leaves two
sets of marks.

| Call | What it marks |
|---|---|
| ``RedactionCapability/markArea(_:on:)`` | a rectangle on a page |
| ``RedactionCapability/markPage(_:)`` | the whole visible page |
| ``RedactionCapability/markSelection()`` | the selected text, one mark per page. It clears the selection |
| ``RedactionCapability/markMatches(_:on:)`` | every search match, one mark each. `on:` takes the pages to stay on |

Disable a "Mark selected text" button while ``SelectionCapability/hasSelection()`` is `false`, and ask again on each
element of ``SelectionCapability/events``. A "Mark this page" button takes its page from `pageIndex` of
`StageReaderModel`, as an index into ``PDFViewer/pages(of:)``.

> Warning: `markPage(_:)` covers what the page shows. Text and pictures in margins the PDF crops off aren't
> covered. If you know the full page bounds, pass them to `markArea(_:on:)` in page coordinates.
> For example, a 540 by 720 crop with 36 points hidden on each side needs
> `Rect(x: -36, y: -36, width: 612, height: 792)`. If you don't know the margins, share pictures.

> Warning: `markSelection()` marks only the pages whose text is loaded, and skips the rest without an error. After
> `selectAll()`, or any selection you make in code, that can be no page at all. Load every page first
> and stop if `isLoaded(_:)` returns `false`. With dozens of pages the result can omit marks you made. Read
> ``RedactionCapability/pending(on:)`` instead, compare its pages with the ones you expect, and review those marks before applying:
>
> ```swift
> struct TextUnavailable: Error { let page: PageRef }
> for info in try await viewer.pages(of: document) {
>   try await selection.ensureLoaded(info.page)
>   guard try await selection.isLoaded(info.page) else {
>     throw TextUnavailable(page: info.page)
>   }
> }
> try await selection.selectAll()
> _ = try await redaction.markSelection()
> // Marks made earlier, or that came with the file, are in here too.
> let marks = try await redaction.pending()
> ```

`markMatches` runs through the search plugin, so it replaces the search the user has open. If another search
starts before it returns, it can mark some of the matches or none, without an error, so keep the search field disabled
meanwhile. Cancelling can abort the search or stop between marks. Check what's pending before
retrying, since earlier marks stay.

Inspect the pages too. Different spacing can hide a number from your query. A scan with no text
layer gives empty text and no hits. There's no text recognition, so mark the area by hand.

A query can also be a pattern, for every number of one kind. <doc:Text> has the rules for regular expressions. And a mark
is an annotation, so you can make one yourself with ``RedactionAnnotationDraft``, to give it a look of its own or to mark
only the matches you choose:

@Snippet(path: "EmbedPDF/Snippets/Redaction/MarkYourOwn")

With usable `quadPoints`, the quads decide what's removed, so leave `rect` out when creating the mark. If any line of an imported mark has an empty box, applying uses the mark's whole rectangle instead.
``SearchCapability/findAll(_:snippets:)`` doesn't touch the search the user has open.

A mark is a `redact` annotation, saved in the file like any other. Until you apply it, the text under it
can still be read, searched and copied. It shows as an outline, red by default, around the area or around each line
of text. People can move, resize or delete an area mark in the reader. A text mark stays bound to its lines, so they
delete it and mark again. Other PDF apps show the marks too, and some preview the fill and label when the pointer is over one.

## Review the marks

``RedactionCapability/pending(on:)`` lists one page's marks or all marks in page order.
``RedactionCapability/unmark(_:)`` removes some and ``RedactionCapability/clearPending()`` every one.
Check both results. A reference that isn't pending goes in `skipped` without an error.
A mark that can't go, for example because it's locked, goes in `failed`. Ask
``RedactionCapability/canUnmark(_:)`` before offering removal.
A `RedactionMark` has what a row needs: `kind` (`.text` or `.area`), `pageIndex`, `bounds`, `overlayText` and `repeat`.
``RedactionCapability/pendingItem(_:)`` returns the mark of one annotation, or `nil` when it isn't pending, and
``RedactionCapability/pendingCount(on:)`` counts them for a page or the document.
Each mark made or removed is its own undo step, so a long list takes as many undos: <doc:UndoAndRedo>.

> Important: ``RedactionCapability/applyAll()`` also applies marks that were in the file when you
> opened it, whichever app made them, and marks on pages nobody has looked at. Show the whole list first.

Bind `annotationsUnder` to the captured session's viewer and document.
Pass `makeReviewCopy` as `makeCopy`. Your app supplies `reviewOnPages`.
Follow the same approval rules as in the first example. Use the captured annotation records
because the lines can change without changing the bounds. If any line has an empty box, show
the whole rectangle for approval.

Return `true` only when the person approves every region. The sample checks that the
records still match. It can't check what your app showed. Leaving the screen cancels this
preliminary review. If the task is cancelled, close the review interface without approving
anything.

The confirmation dialog warns about other annotations that will be lost. Only its confirmation
button starts the export. If the marks change, review them again. Keep one
`RedactionWork(model: model, session: session)` per ready session and give the review
`.id(ObjectIdentifier(session.reader))`. Once the person confirms redaction, keep the working
document open and pause edits and sync until the operation finishes, even if the view goes away.
Supply `present` to open the result when the user chooses Inspect copy. Discard the working
copy on failure.

@Snippet(path: "EmbedPDF/Snippets/Redaction/ReviewMarks")

``RedactionCapability/estimateCollateral(_:)`` covers all pending marks when you omit the
argument. It lists the annotations that would go along, with their `count`
to tell the user, and the `refs` to delete. ``AnnotationCapability/delete(_:history:)`` takes the
replies too. The estimate sees only annotations that are loaded, so call
``AnnotationCapability/refresh()`` first and check that `status()` is `.ready`.
It leaves out form fields. It counts a popup only if the popup itself overlaps a mark.
Applying can also remove a popup outside the mark along with its note.

> Important: The estimate can miss annotations in a file from another app: one whose box has no width or height,
> one whose box or mark has its corners stored the wrong way round, and one under a text mark with an empty line,
> which applies to its whole box. A missed comment can keep its text in the file. Use `annotationsUnder` from
> the first sample, which finds those too.
>
> A mark can be empty as well: a box without a width or height, and no usable lines. It removes nothing, and when
> it's the only mark on its page the apply throws ``PDFError/Code/operationFailed``. The first sample refuses it with
> `emptyMark` before it deletes anything. Take it out with ``RedactionCapability/unmark(_:)``.
>
> Neither finds a form field without a width or height, and applying leaves it with its value. An app can hide a
> field that way, so go through ``FormCapability/fields(_:)`` and delete what shouldn't stay with
> ``FormCapability/delete(_:)`` before you apply. That takes the form plugin.

For slanted text, such as a diagonal watermark, the estimate and `annotationsUnder` take the upright box around
each line. The sample deletes overlapping annotations in that box, though applying alone would leave the ones in its empty
corners. On a page with a large watermark this can cost most of the comments. Tell the
user before you apply.

Add the plugins to the reader with
`PDFReaderModel(configure: { $0.redaction(RedactionConfig()).form(FormConfig()).pageEdit().metadata() })`.

## Choose what's left in its place

An applied region is painted with the `fill` of ``RedactionConfig``, black unless you change it. A label
goes on top, in the style of its `overlayText`: white Helvetica that shrinks or grows to fit, unless you
give a `fontSize`. Use a neutral label. Once applied, it becomes ordinary page text that
people can search and select. Test it on a disposable copy first. Characters the standard fonts
lack can appear as boxes without an error, and you can't edit the applied label.

A mark from another app can carry its own drawing. Applying uses that drawing when present,
otherwise the mark's fill and label. Changing the label or changing `repeat` can replace the
drawing. With no fill or label, the new overlay is empty. Check the result on a disposable
copy before changing imported marks.

Set the text for one mark before applying. `updateLabel` returns the updated `RedactionMark`.

```swift
try await redaction.updateLabel(
  mark.annotationRef, RedactionLabelPatch(overlayText: "REDACTED", repeat: true))
```

`repeat` alone adds no text. With text it tiles the label over the region, at 12 points unless
you give a size. Start a form with the mark's `overlayText` and `repeat`. To remove the label
when the text field is empty, send `clearOverlayText: true`.
The `fontFamily` in the config's `overlayText` takes the 14 names listed in <doc:FreeText>, such as `times-roman`.
Use `#rrggbb` for colors. Settings can accept an invalid font name or color and the next mark
can fail with `.invalidInput`.
``RedactionCapability/updateSettings(_:)`` changes the style for marks made from then on. Marks that
exist keep theirs.

To restyle a mark that exists, update its annotation:

```swift
try await annotations.update(
  mark.annotationRef,
  RedactionAnnotationPatch(
    interiorColor: "#336699", fontFamily: "times-roman", fontSize: 9, fontColor: "#ffffff", textAlign: .center))
```

`textAlign` takes `.left`, `.center` or `.right`, and refuses `.justify`. A `fontSize` of 0 fits the label to the region.
`color` isn't the fill but the outline shown until you apply: `#e44234` on marks from the tool and the calls above,
`#ff0000` on a draft of your own unless you set it. To leave the region blank, with the page showing through, pass
`interiorColor: .null` and `overlayText: .null`. A draft of your own starts out that way.
If you add text to a draft, it defaults to black 12-point Helvetica aligned `.left`. Set
`fontColor` to a contrasting color for a dark fill.

## Apply

``RedactionCapability/apply(_:)`` applies the marks you pass, ``RedactionCapability/apply(pages:)`` every
mark on those pages, and ``RedactionCapability/applyAll()`` every mark in the document.
An empty page list or a repeated page gives `.invalidInput`. A missing page gives
`.notFound`. With annotation references, the call skips any that aren't pending and throws
`.notFound` if none match. Compare the references in the returned `scope` with those you approved.

An apply is all or nothing. If the engine can't decode an image it needs to redact, for
example, it refuses the whole apply. The marks stay pending. Tell the user it failed and
withhold the copy.

Check `results` in ``RedactionApplyResult``. Each page you meant to redact must report
`.applied`. A page with no marks reports `.unchanged`. The `removedAnnotationCount` counts
other annotations and field boxes removed alongside the content. It excludes the marks.

Applying also ends undo for earlier edits. A save waits for the apply.
``RedactionCapability/isApplying()`` has no change event. Disable the button yourself until
the call finishes.

Cancelling the task can prevent a call from starting. Once started, an apply can finish and
return its result despite cancellation. If you get ``PDFError/Code/operationCancelled``,
don't retry or share based on `isApplying()` alone. Even when it's false, applied marks can
still look pending until annotations reload. Refresh and compare the marks with your review.

## What gets removed

| Under a mark | What happens |
|---|---|
| Text | characters whose boxes intersect the mark, even partly. Check adjacent lines afterward. Invisible text, such as the text layer of a scan, goes too, unless its font has no shapes: see below |
| Images | the pixels inside the mark are erased on that page, and the rest of the picture stays. For a slanted mark that's the box around it |
| Drawings | the parts of lines, shapes and fills inside the mark |
| Annotations and form fields | the whole annotation or field box, even where only a part overlaps, with its popup. Replies outside the mark stay, and so does an annotation or a field whose box has no width or height, such as a level line from another app |

An overlapping annotation can show the very content you're removing. That's why the whole
annotation goes. The page also loses its stored thumbnail, page metadata and application-private
data, which can hold copies. Rebuild what you need from the redacted page.

Text or a logo that several pages share, such as a letterhead, is removed only on the pages you marked.

> Warning: Some things can stay in the file though the page no longer shows them, and the call reports success:
>
> - Text, a picture or a drawing that the page draws through a pattern or a soft mask, when the mark covers only part
>   of it.
> - The replacement text a PDF can store for accessibility, when another page lists it too.
> - The original of a picture or drawing, with any text in it, when another page lists it among its resources. That page doesn't have
>   to show it, so you can't see it coming. An extract that includes the other page has it too.
> - The invisible text of a scan, when its font has no shapes. A mark from `markMatches` or `markSelection()`
>   then misses some or all of the word, and people can still search and copy it.
>
> For a scan, expanding the mark by a point on each side with ``RedactionCapability/markArea(_:on:)`` can remove the word and
> sometimes a neighbouring letter too. Nothing in the package finds the others, and searching the copy proves
> nothing: it skips them, and it misses a word that's only partly left. So share pictures of the pages.

> Important: Redaction works on pages. The saved document can keep the title and other document metadata,
> the outline and attached files. Check those for the same words, with
> <doc:AttachmentsAndMetadata> and <doc:Outline>. Search doesn't look inside annotations, so
> `markMatches` misses comments and text boxes. Read their `contents` from
> ``AnnotationCapability/list(_:)``, and form values from ``FormCapability/fields(_:)``.

## Make a copy of the pages

``PageEditCapability/extract(_:)`` copies the pages into a new PDF. The copy has no outline,
document attachment list, accessibility tree, password or restrictions. A page can still bring
along a file it refers to, including one also listed as a document attachment. The source title
carries over and can repeat a name you just redacted.

> Warning: You can extract pages from a signed PDF. A signature copied with its page no longer
> validates, but it can still block a rewrite. If clearing the title or rewriting the copy fails,
> keep the copy private. An incremental save keeps the old title in the file.

The sample opens the copy, clears the title with `MetadataPatch(clear: [.title])` and checks
that the returned `title` is `nil`. It returns the copy only after saving it with `.rewrite`.

Search the result for places you forgot to mark. Search misses the hidden content described
above. It also skips annotations and form fields, so read the remaining annotations' `contents`
and the field values.

> Important: Layers that the PDF hides are visible in the copy, on every page: an answer layer, or an older
> revision of a drawing. Look through the copy before you send it.
>
> Files attached to a page come along with it. List them with
> ``AttachmentCapability/files()`` and remove the ones that shouldn't, before you extract. A PDF can also
> tie a file to a page without an annotation (`/AF`). The package doesn't list those, and they stay.

If you need the outline or the document attachment list, save the working document itself with
`.rewrite` before signing it. The following items can keep their text in the file even when the
page no longer shows it.

| What keeps its text | How to get it out |
|---|---|
| An annotation with a reply, or one whose box has no width or height | Delete it before you apply |
| The comment on a mark that has a reply or a verdict of its own | Delete the replies and verdicts before you apply |
| A form field with a calculate script, or one whose box has no width or height | Delete it with ``FormCapability/delete(_:)`` before you apply |
| An annotation in a tagged PDF | Only the copy leaves it out |
| A picture or drawing whose page inherits its resources, or shares them with other pages | Share pictures of the pages |

The first two keep their text in an extract as well, and so does the field without a width or height. The
sample deletes the first two. It doesn't delete fields. <doc:OpeningAndSaving>
explains the two save modes.

### Share pictures of the pages

Install the render plugin alongside interaction, annotation and redaction. Keep the viewer
open on a private copy with editing and sync off until `makePicturesForReview` returns.
In `approve`, follow the same rules as in the first example, including the whole-rectangle
fallback for an empty line. Return `true` only after the person confirms every region.

Put this example in the same Swift file as `box` and `regions(of:)` from the first example.

@Snippet(path: "EmbedPDF/Snippets/Redaction/ShareAsPictures")

The copy for review holds only a picture of each page. It leaves out hidden text, layers,
attachments, the title and shared originals. People can't search, select or fill in anything.
VoiceOver has nothing to read, and the file is large, often several megabytes.
Raise `pixelsPerPoint` for print and lower it for size.

Open the new PDF before sharing it. Compare every page with the original. Check that every name,
number and picture you meant to remove is gone, including repeated occurrences. Look for partly
visible letters and check that the marks haven't hidden anything you meant to keep. If anything
is wrong, discard the copy and start again from the original.

## Permissions

| Ask | Needs |
|---|---|
| ``RedactionCapability/canMark()`` | `annotations:create` |
| ``RedactionCapability/canUnmark(_:)`` | `annotations:delete`, for that mark |
| ``RedactionCapability/canUpdateLabel(_:)`` | `annotations:update`, for that mark |
| ``RedactionCapability/canApply()`` | `doc.redact`, `doc.pages.modify` and `doc.annotate.modify`, all three |

Without them, or on a document whose certification or field lock forbids it, the apply calls throw ``PDFError/Code/permissionDenied`` and change nothing. Ask
``RedactionCapability/canApply()`` before you let the user confirm. An ordinary signature doesn't stop an apply, which
breaks it.

So one person can mark and another approve. See <doc:Permissions>.
``RedactionCapability/canApply()`` can be `true` for a signed document, so it isn't a check for a
`.rewrite` save. Both examples need `doc.annotate.read` to review the marks. The searchable
copy also needs `doc.forms.read` to check the form, `annotations:delete` for annotations it
deletes, `doc.download` to extract and save the pages, and `doc.metadata.modify` to clear
the title.

## Follow the marks

Refresh annotations before your first read. Deleting a page takes its marks with it without
a redaction event. When `viewer.documentEvents` sends `.pagesChanged` for this document,
refresh annotations and read `pending()` again.

``RedactionCapability/events`` delivers `.pendingChanged(pages:)` when a mark is created
or updated. Deleting any annotation can send it too. Applying consumes marks without that
notification. On `.applied(result:)`, call `annotations.refresh()`, check `status()` for
`.ready` and reload the list.

``RedactionCapability/lastResult()`` starts at `nil` and tracks the latest `.applied` result,
including changes from another session. Don't wait for an event to finish a call. When
nothing is written, there's no event and the last result stays the same. Even with no marks,
the engine can assign object numbers to inline annotations and send an event. Check each
page's status. It still reads `.unchanged` if no marks were applied.
