# Redaction

Take text, images and drawings out of a page for good, and save a file that no longer holds them.

Redaction has two steps. You mark regions, which changes nothing on the page and can be taken back. Then
you apply the marks, which removes the content under them.

> Warning: Applying can't be undone, and it isn't enough by itself. The document you applied to can
> still hold what you removed, whichever way you save it. When a leak would do harm, hand out pictures of
> the pages: "Share pictures of the pages" below. Only those are sure to leave it out.
>
> For a file people can still search and fill in, hand out a copy made as the sample below does: delete the
> annotations under the marks, apply, extract every page and clear the title. That copy leaves out much more than a
> save does, but in some files it keeps redacted words, pictures or drawings that nobody can see on the page.
>
> The default incremental save is the worst choice. It keeps the original file, byte for byte, at the
> start of the new one. The file you opened, on disk or on your server, still has everything too.
>
> Redacting on a device hides nothing from the person who holds it, since they already have the file. To keep content
> from someone, redact before the file reaches them, for example on your server, and send only the result. What can stay in a redacted file, listed below, can stay in that
> one too.

``RedactionCapability`` comes from ``PDFViewer/redaction(for:)``. Its plugin needs interaction and
annotation, and marking text also needs selection or search. The copy takes page edit and metadata too:

@Snippet(path: "EmbedPDF/Snippets/Redaction/RedactAndSave")

## Mark what to remove

People mark by hand with the ``ToolID/redact`` tool: a drag over text marks the text, and a drag elsewhere
marks an area. From code:

| Call | What it marks |
|---|---|
| ``RedactionCapability/markArea(_:on:)`` | a rectangle on a page |
| ``RedactionCapability/markPage(_:)`` | the whole visible page. Marking it twice makes two marks |
| ``RedactionCapability/markSelection()`` | the selected text, one mark per page. It clears the selection |
| ``RedactionCapability/markMatches(_:on:)`` | every search match, one mark each. `on:` takes the pages to stay on |

Disable a "Mark selected text" button while ``SelectionCapability/hasSelection()`` is `false`, and ask again on each
element of ``SelectionCapability/events``. A "Mark this page" button takes its page from `pageIndex` of
`StageReaderModel`, as an index into ``PDFViewer/pages(of:)``.

> Warning: `markPage(_:)` covers what the page shows. Text and pictures in margins the PDF crops off aren't
> removed, and stay in the file. When they matter, share pictures of the pages.

> Warning: `markSelection()` marks only the pages whose text is loaded, and skips the rest without an error. After
> `selectAll()`, or any selection you make in code, that can be no page at all. Load every page first. Don't
> rely on the list you get back either: with dozens of pages it can leave out marks that were made. Read
> ``RedactionCapability/pending(on:)`` instead, compare its pages with the ones you expect, and apply those marks:
>
> ```swift
> for info in try await viewer.pages(of: document) {
>   try await selection.ensureLoaded(info.page)
> }
> try await selection.selectAll()
> _ = try await redaction.markSelection()
> // Marks made earlier, or that came with the file, are in here too.
> let marks = try await redaction.pending()
> ```

`markMatches` runs through the search plugin, so it replaces the search the user has open. If another search
starts before it returns, it can mark some of the matches or none, without an error, so keep the search field disabled
meanwhile. Cancelling
its task aborts the search, or stops between marks and keeps the ones already made. Search finds only
text: a name inside a scanned picture needs an area mark.

A query can also be a pattern, for every number of one kind. <doc:Text> has the rules for regular expressions. And a mark
is an annotation, so you can make one yourself with ``RedactionAnnotationDraft``, to give it a look of its own or to mark
only the matches you choose:

@Snippet(path: "EmbedPDF/Snippets/Redaction/MarkYourOwn")

With `quadPoints`, the quads decide what's removed and not the box around them, and you leave `rect` out.
``SearchCapability/findAll(_:snippets:)`` doesn't touch the search the user has open.

A mark is a `redact` annotation, saved in the file like any other. Until you apply it, the text under it
can still be read, searched and copied. It shows as an outline, red by default, around the area or around each line
of text. People can move, resize or delete an area mark in the reader. A text mark stays bound to its lines, so they
delete it and mark again. Other PDF apps show the marks too, and some preview the fill and label when the pointer is over one.

## Review the marks

``RedactionCapability/pending(on:)`` lists the marks, for one page or all.
``RedactionCapability/unmark(_:)`` removes some and ``RedactionCapability/clearPending()`` every one.
`unmark` doesn't throw for a mark that can't go, one that's locked for example: read `failed` in its result, or ask
``RedactionCapability/canUnmark(_:)`` first.
A `RedactionMark` has what a row needs: `kind` (`.text` or `.area`), `pageIndex`, `bounds`, `overlayText` and `repeat`.
``RedactionCapability/pendingItem(_:)`` returns the mark of one annotation, or `nil` when it isn't pending, and
``RedactionCapability/pendingCount(on:)`` counts them for a page or the document.
Each mark made or removed is its own undo step, so a long list takes as many undos: <doc:UndoAndRedo>.

> Important: ``RedactionCapability/applyAll()`` also applies marks that were in the file when you
> opened it, whichever app made them, and marks on pages nobody has looked at. Show the whole list first.

@Snippet(path: "EmbedPDF/Snippets/Redaction/ReviewMarks")

``RedactionCapability/estimateCollateral(_:)`` lists the annotations that would go along: their `count`
to tell the user, and the `refs` to delete. ``AnnotationCapability/delete(_:history:)`` takes the
replies too. The estimate sees only annotations that are loaded, so call
``AnnotationCapability/refresh()`` first, and it leaves out form fields.

> Important: The estimate can miss annotations in a file from another app: one whose box has no width or height,
> one whose box or mark has its corners stored the wrong way round, and one under a text mark with an empty line,
> which applies to its whole box. A missed comment can keep its text in the file. Use `annotationsUnder` from
> the first sample, which finds those too.
>
> A mark can be empty as well: a box without a width or height, and no usable lines. It removes nothing, and when
> it's the only mark on its page the apply throws ``PDFError/Code/operationFailed``. The sample refuses it with
> `emptyMark` before it deletes anything. Take it out with ``RedactionCapability/unmark(_:)``.
>
> Neither finds a form field without a width or height, and applying leaves it with its value. An app can hide a
> field that way, so go through ``FormCapability/fields(_:)`` and delete what shouldn't stay with
> ``FormCapability/delete(_:)`` before you apply. That takes the form plugin.

For slanted text, such as a diagonal watermark, the estimate and `annotationsUnder` take the upright box around
each line. The sample deletes every annotation in that box, though applying alone would leave the ones in its empty
corners. Nothing leaks that way, but on a page with a large watermark it can cost most of the comments. Tell the
user before you apply.

The view applies the marks the user confirmed, not ones that arrived since. Its two closures call the
functions from the first sample, and `redact` also shares the copy it gets back.

The reader installs none of the plugins `redact` needs beyond annotation. Add them with
`PDFReaderModel(configure: { $0.redaction(RedactionConfig()).pageEdit().metadata() })`.

## Choose what's left in its place

An applied region is painted with the `fill` of ``RedactionConfig``, black unless you change it. A label
goes on top, in the style of its `overlayText`: white Helvetica that shrinks or grows to fit, unless you
give a `fontSize`. Set the text for one mark, before you apply it:

```swift
try await redaction.updateLabel(
  mark.annotationRef, RedactionLabelPatch(overlayText: "REDACTED", repeat: true))
```

`repeat` tiles the label over the region, at 12 points unless you give a size, and `clearOverlayText` removes it. A form
for the label can start from the mark's own `overlayText` and `repeat`, and send `clearOverlayText: true` when the field is empty.
The `fontFamily` in the config's `overlayText` takes the 14 names listed in <doc:FreeText>, such as `times-roman`.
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

A mark that another app made keeps its own look too: its drawing if it brings one, or else its own fill and label. With
none of these, the content is removed and nothing shows in its place.

## Apply

``RedactionCapability/apply(_:)`` applies the marks you pass, ``RedactionCapability/apply(pages:)`` every
mark on those pages, and ``RedactionCapability/applyAll()`` every mark in the document. An apply is all or
nothing: when a page fails, the call throws and no page changes. References that aren't pending
marks are skipped without a word, and `not-found` comes only when none is one. Compare the list with
``RedactionCapability/pending(on:)`` first if somebody else can remove marks.

``RedactionApplyResult`` has one result per page, `.applied` or `.unchanged` for a page with no marks.
`removedAnnotationCount` counts the other annotations and form fields that went with the content. It
doesn't count the marks.

Applying also ends undo for everything done before it. ``RedactionCapability/isApplying()`` says whether
one is running, and a save waits for it.

Don't count on cancelling the task that applies. An apply that has started finishes, and the call usually returns its
result. If the call throws ``PDFError/Code/operationCancelled``, wait a moment and compare
``RedactionCapability/pending(on:)`` with the marks you passed before you apply again.

## What gets removed

| Under a mark | What happens |
|---|---|
| Text | the characters whose place is marked, not their neighbours. Invisible text, such as the text layer of a scan, goes too, unless its font has no shapes: see below |
| Images | the pixels inside the mark are erased on that page, and the rest of the picture stays. For a slanted mark that's the box around it |
| Drawings | the parts of lines, shapes and fills inside the mark |
| Annotations and form fields | the whole annotation or field box, even where only a part overlaps, with its popup. Replies outside the mark stay, and so does an annotation or a field whose box has no width or height, such as a level line from another app |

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
> For a scan, a mark a point larger on each side, made with ``RedactionCapability/markArea(_:on:)``, removes the word, and
> sometimes a neighbouring letter too. Nothing in the package finds the others, and searching the copy proves
> nothing: it skips them, and it misses a word that's only partly left. So share pictures of the pages.

> Important: Redaction works on pages. It leaves the title and other metadata, the outline, and
> attached files as they are, and saving the document keeps them. Check those for the same words, with
> <doc:AttachmentsAndMetadata> and <doc:Outline>. Search doesn't look inside annotations, so
> `markMatches` misses comments and text boxes. Read their `contents` from
> ``AnnotationCapability/list(_:)``, and form values from ``FormCapability/fields(_:)``.

## Make a copy of the pages

``PageEditCapability/extract(_:)`` copies the pages into a new PDF, and what the rest of the file held stays
behind. It has a cost: the copy has no outline, metadata or accessibility tags, and none of the files
attached to the document. It also has no password and no restrictions, even when the original did. The
title is the exception. It comes along and often repeats a name you just redacted, which is why the sample opens
the copy, clears it and saves with `.rewrite`. Search the result for places you forgot to mark, which doesn't
show the hidden cases above, and read the `contents` of the annotations and the values of the form fields that are left, since search skips
both.

> Important: Layers that the PDF hides are visible in the copy, on every page: an answer layer, or an older
> revision of a drawing. Look through the copy before you send it.
>
> Files attached to a page come along with it. List them with
> ``AttachmentCapability/files()`` and remove the ones that shouldn't, before you extract. A PDF can also
> tie a file to a page without an annotation (`/AF`). The package doesn't list those, and they stay.

Extracting also works on a signed document, where a rewrite throws `permission-denied`. A signature copied along
with its page is no longer valid.

If you need the outline or the attached files, save the document itself with `.rewrite`. These then
keep their text in the file, whether or not the page still shows them:

| What keeps its text | How to get it out |
|---|---|
| An annotation with a reply, or one whose box has no width or height | Delete it before you apply |
| The comment on a mark that has a reply or a verdict of its own | Delete the replies and verdicts before you apply |
| A form field with a calculate script, or one whose box has no width or height | Delete it with ``FormCapability/delete(_:)`` before you apply |
| An annotation in a tagged PDF | Only the copy leaves it out |
| A picture or drawing whose page inherits its resources, or shares them with other pages | Share pictures of the pages |

The first two keep their text in an extract as well, and so does the field without a width or height. The
sample deletes the first two. It doesn't look at fields. <doc:OpeningAndSaving>
explains the two save modes.

### Share pictures of the pages

The surest copy holds a picture of each page and nothing else. It needs the render plugin:

@Snippet(path: "EmbedPDF/Snippets/Redaction/ShareAsPictures")

What a page doesn't show can't be in it: no hidden text, layers, attachments, title or shared originals. The cost is
that people can't search, select or fill in anything, VoiceOver has nothing to read, and the file is large, often
several megabytes. Raise `pixelsPerPoint` for print and lower it for size. Look at every page before you send it:
whatever you didn't mark is still there to read.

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
`.rewrite` save. Making the copy also takes `doc.download` and `doc.metadata.modify`.

## Follow the marks

``RedactionCapability/events`` delivers `.pendingChanged(pages:)` when marks are made, changed or removed,
and `.applied(result:)` after an apply. ``RedactionCapability/lastResult()`` is the latest result.
