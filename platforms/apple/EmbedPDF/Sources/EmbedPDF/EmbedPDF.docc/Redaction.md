# Redaction

Take text, images and drawings out of a page for good, and save a file that no longer holds them.

Redaction has two steps. You mark regions, which changes nothing on the page and can be taken back. Then
you apply the marks, which removes the content under them.

> Warning: Applying can't be undone. And only a `.rewrite` save, `viewer.save(document, mode: .rewrite)`,
> leaves the removed content out of the file. The default incremental save keeps the original file, byte
> for byte, at the start of the new one, so anyone can get back what you removed.
>
> A signed document refuses a rewrite with `permission-denied`, though it doesn't refuse the apply. Redact
> before anyone signs. The file you opened, on disk or on your server, still has everything.
>
> Delete the annotations under your marks yourself, before you apply. The apply takes them off the page,
> but one that has a reply keeps its text in the file, rewritten or extracted. The samples below do it.

``RedactionCapability`` comes from ``PDFViewer/redaction(for:)``. Its plugin needs interaction and
annotation, and marking text also needs selection or search:

@Snippet(path: "EmbedPDF/Snippets/Redaction/RedactAndSave")

## Mark what to remove

People mark by hand with the ``ToolID/redact`` tool: a drag over text marks the text, and a drag elsewhere
marks an area. From code:

| Call | What it marks |
|---|---|
| ``RedactionCapability/markArea(_:on:)`` | a rectangle on a page |
| ``RedactionCapability/markPage(_:)`` | the whole page. Marking it twice makes two marks |
| ``RedactionCapability/markSelection()`` | the selected text, one mark per page. It clears the selection |
| ``RedactionCapability/markMatches(_:on:)`` | every search match, one mark each |

`markMatches` runs through the search plugin, so it replaces the search the user has open. Cancelling
its task aborts the search, or stops between marks and keeps the ones already made. Search finds only
text: a name inside a scanned picture needs an area mark.

A mark is a `redact` annotation, saved in the file like any other. Until you apply it, the text under it
can still be read, searched and copied.

## Review the marks

``RedactionCapability/pending(on:)`` lists the marks, for one page or all.
``RedactionCapability/unmark(_:)`` removes some and ``RedactionCapability/clearPending()`` every one.

> Important: ``RedactionCapability/applyAll()`` also applies marks that were in the file when you
> opened it, whichever app made them, and marks on pages nobody has looked at. Show the whole list first.

@Snippet(path: "EmbedPDF/Snippets/Redaction/ReviewMarks")

``RedactionCapability/estimateCollateral(_:)`` lists the annotations that would go along: their `count`
to tell the user, and the `refs` to delete. ``AnnotationCapability/delete(_:history:)`` takes the
replies too. The estimate sees only annotations that are loaded, so call
``AnnotationCapability/refresh()`` first, and it leaves out form fields.

The sample applies the marks the user confirmed, not ones that arrived since. It also tries the
rewrite before anything is removed, because a document that refuses it would leave you with content
gone from the page and no clean file.

The reader installs no redaction plugin by itself. Add it with
`PDFReaderModel(configure: { $0.redaction(RedactionConfig()) })`.

## Choose what's left in its place

An applied region is painted with the `fill` of ``RedactionConfig``, black unless you change it. A label
goes on top, in the style of its `overlayText`: white Helvetica that shrinks or grows to fit, unless you
give a `fontSize`. Set the text for one mark, before you apply it:

```swift
try await redaction.updateLabel(
  mark.annotationRef, RedactionLabelPatch(overlayText: "REDACTED", repeat: true))
```

`repeat` tiles the label over the region, and `clearOverlayText` removes it.
``RedactionCapability/updateSettings(_:)`` changes the style for marks made from then on. Marks that
exist keep theirs.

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

## What gets removed

| Under a mark | What happens |
|---|---|
| Text | the characters whose place is marked, not their neighbours. Invisible text, such as the text layer of a scan, goes too |
| Images | the pixels inside the mark are erased, and the rest of the picture stays. For a slanted mark that's the box around it |
| Drawings | the parts of lines, shapes and fills inside the mark |
| Annotations and form fields | the whole annotation or field box, even where only a part overlaps, with its popup. Replies outside the mark stay, and keep its text in the file, so delete it first |

Text or a logo that several pages share, such as a letterhead, is removed only on the pages you marked.

> Important: Redaction works on pages. It leaves the title and other metadata, the outline, and
> attached files as they are, and a rewrite save keeps them. Check those for the same words, with
> <doc:AttachmentsAndMetadata> and <doc:Outline>. Search doesn't look inside annotations, so
> `markMatches` misses comments and text boxes. Read their `contents` from
> ``AnnotationCapability/list(_:)``, and form values from ``FormCapability/exportValues()``.

## Save, and check before you share

Save with `.rewrite`, open the result, and search it for what you removed. A rewrite has a cost: it drops
the file's revision history, and it's the save that a signed document refuses. If the document already
carries a signature, redact the unsigned original instead. Without one, apply the marks and
``PageEditCapability/extract(_:)`` every page: that new file doesn't have the content either. It has no
outline or attached files, and of the metadata only the title. A title often repeats a name you just
redacted: open the extract, clear it with ``MetadataCapability/update(_:)`` and
`MetadataPatch(clear: [.title])`, and save with `.rewrite`. A signature copied along with its page is
no longer valid.
``SignatureCapability/signatures()`` tells you before you start. See <doc:OpeningAndSaving> for the two
modes.

## Permissions

| Ask | Needs |
|---|---|
| ``RedactionCapability/canMark()`` | `annotations:create` |
| ``RedactionCapability/canUnmark(_:)`` | `annotations:delete`, for that mark |
| ``RedactionCapability/canUpdateLabel(_:)`` | `annotations:update`, for that mark |
| ``RedactionCapability/canApply()`` | `doc.redact`, `doc.pages.modify` and `doc.annotate.modify`, all three |

So one person can mark and another approve. See <doc:Permissions>. ``RedactionCapability/canApply()`` can be
`true` for a signed document, so it isn't a check for the rewrite.

## Follow the marks

``RedactionCapability/events`` delivers `.pendingChanged(pages:)` when marks are made, changed or removed,
and `.applied(result:)` after an apply. ``RedactionCapability/lastResult()`` is the latest result.
