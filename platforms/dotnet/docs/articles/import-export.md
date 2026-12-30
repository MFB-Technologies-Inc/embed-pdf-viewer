# Exporting and importing annotations

Export takes annotations out of a document as one bundle of text, with the stamp drawings and
attached files they carry. Import puts a bundle into the same document or another one. Use it to
keep annotations in your own database apart from the PDF, to move a review to a new version of a
file, or to paste from one document into another.

This page is about data you store or move once. To keep open copies in step while people edit, use
[sync](sync.md). To write the annotations into the PDF itself, [save
it](opening-and-saving.md#save).

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer> with `Interaction` and `Annotation`
installed, and `document`, an open <xref:EmbedPDF.DocumentInfo>.

## Export

Here `path` is the file to write, `comment` the <xref:EmbedPDF.AnnotationRef> of a note and `page`
the <xref:EmbedPDF.PageRef> of a page:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#export)]

With no filter, `ExportAsync` takes every annotation. Form fields aren't annotations here: it leaves
them out without a word, and a field's ref throws `not-found`. With `refs` or `pages` it takes what
either one names, and an empty list names nothing. A selection brings what it needs: a comment
brings its replies, a reply brings the comments above it, and an annotation and its popup come
together. A page or annotation the document doesn't have throws. Replies can't be left out: delete the
ones you don't want after the import. The call first waits for changes on their way to the document,
text being typed included, so the last edit is in the bundle.

The bundle is JSON text, and you can store it as it is. Treat it as opaque: it's the engine's
format, with a version in it, and an import checks all of it. A version it doesn't know throws
`invalid-input`, and so does a drawing or a file that was changed, is missing or that no annotation in the
bundle uses. Nothing promises that a later release reads today's bundles, so keep the PDF too. A drawing
or file is in the bundle once, however many annotations use it.

## Import

Here `annotations` is the document's <xref:EmbedPDF.AnnotationCapability> and `path` a stored
bundle:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#import)]

An import is all or nothing. Text that isn't a bundle throws `invalid-input`, and so does a bundle
with an annotation the engine can't make, and neither changes the document. What can't be carried
but does no harm to leave out is [listed in the result](#what-an-import-leaves-out) instead.

A second argument takes the options as JSON, because there's no typed form of them:

| Member | Values | Default |
|---|---|---|
| `pages` | `"same"`, `"by-position"`, or a list of page pairs | `"same"` |
| `attribution` | `"restore"` or `"stamp"` | `"restore"` |
| `history` | `false` keeps the import out of undo | one undo step |

A member the engine doesn't know is ignored. A misspelled `attribution` therefore runs as
`"restore"`.

### Choose the pages

`"same"` puts each annotation on the page with the same <xref:EmbedPDF.PageRef>, which fits the
document the bundle came from or a copy of it. For another document, `"by-position"` matches the
first page to the first page and so on. Or name each pair. Here `target` is the capability of the
document to import into, `from` a page of the bundle and `to` a page of the target:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#map-pages)]

Every page an annotation is on, or a link in it points to, needs a match, or the import throws
`invalid-input` and names the page. A `to` page this document doesn't have throws `not-found`. The
annotation keeps its distance from the page's top left corner. An import doesn't move or scale it to
fit a page of another size.

> [!IMPORTANT]
> `"same"` compares page numbers inside the file and can't tell one file from another. Two unrelated
> PDFs often share them, and then the annotations land on whatever page has that number. Use it only
> when you know the file is the same.

### Choose whose name goes on them

With `"restore"`, each annotation keeps its author, its dates and its owner. That writes annotations
in other people's names, so it needs `doc.annotate.modify` and `doc.annotate.import`, and it belongs
in jobs you trust, such as loading from your own database. Who ran the import is recorded too:
`importedBy` in `FieldsJson` is the `UserId` of the viewer's <xref:EmbedPDF.PdfViewerOptions.Identity>,
or `null` without one.

With `"stamp"`, each annotation is a new one: it gets a new name and today's date, and the names in
the bundle are left behind. It needs the permission to create annotations, and for one that's in a
group other than the user's own, [the right to set that
group](permissions.md#let-people-change-only-their-own-annotations). Use it when a user
pastes. An attached file keeps its own dates either way. Here `source` and `target` are the capabilities
of two documents and `selected` the refs to copy:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#paste)]

With an `Identity`, a stamped annotation belongs to the viewer's user as if they had drawn it: its
owner is the `UserId`, its author the `DisplayName` if there is one, and its group the user's unless
it already has one. So a user whose scope covers only their own annotations, with
`annotations:update:self` and `annotations:delete:self`, can change and delete what they pasted. The
cost is that the user's name and id are then in the file. Without an `Identity` it has no author and no owner.

A bundle that came from a user can claim any author. Import it with `"stamp"`, or check it on your
server first.

Exporting takes the annotations and the files in them out of the document, so it needs
`doc.annotate.read` and `doc.download`. A call without its permission throws
`permission-denied`. [Permissions](permissions.md) explains scopes.

### Undo an import

An import is one undo step: one undo removes everything it added, and a redo brings it back. That's
right for a paste. When your app loads stored annotations by itself, pass `"history": false`, or the
user's first undo takes them all away.

A thread that was changed or answered since stays whole, and counts as one in `Skipped` of
<xref:EmbedPDF.HistoryEvent.Undone>. A redo gives the same refs, so those you stored stay good. Undoing a
restoring import needs `doc.annotate.modify` and `doc.annotate.import`.

An import raises one `Created` for each annotation, so redraw a list once, when `ImportAsync` returns.

## What an import leaves out

<xref:EmbedPDF.AnnotationImportResult.DroppedJson> is a JSON list of what didn't come in. Each entry
has the annotation's `ref` as the bundle names it and a `reason`. An entry with a `field` means the
annotation came in without that field.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#dropped)]

| `reason` | What was left out |
|---|---|
| `name-conflict` | An annotation whose name is already used on its page, or by an earlier one in the bundle. |
| `parent-missing` | A reply or popup whose parent isn't in the bundle on the same page. |
| `parent-dropped` | A reply or popup whose parent was left out. |
| `popup-taken` | A second popup for the same annotation. |
| `widget` | A form field's widget, in a bundle made elsewhere. Forms have [an export of their own](forms-and-signatures.md). |
| `unsupported-kind` | An annotation of a kind the engine doesn't model. |
| `unsupported-value` | A value the engine can't write: that field, or the whole annotation when it can't do without it. |
| `unsupported-action` | A link's `target` that the engine can't write, or the `actions` of any annotation. |
| `geospatial`, `unknown-measure` | The `measure` field, when it holds a map's scale or a kind the engine doesn't know. |

`name-conflict` is why restoring the same bundle twice doesn't duplicate annotations the viewer
made: they have a name, and the second import leaves them out. It also means an import never updates
an annotation that's already there, and a new reply to one is left out with it, as `parent-dropped`.
A stamping import gives out new names, so doing that twice makes two copies.

An import redraws each annotation from its data, and only stamps keep their original drawing. A
highlight or a text box another app drew can look a little different afterwards. `Rect` is worked out
again too and can differ a little, and so is a measurement's label, which another app may have rounded
differently.

When `DroppedJson` is empty, exporting the copy gives the same data and files again. Only the refs
and `importedBy` differ, and with `"stamp"` the names, the author, the user ids, the group and the
dates.

## Limits

A bundle holds at most 10,000 annotations, 2,000 pages and 2,000 files or images, 16 MiB of
annotation JSON and 50 MiB in all, and an image in it at most 40 million pixels. The same limits
apply to an export, an import and `DuplicateAsync`, and past one the call throws and names the limit.
Export fewer pages at a time to stay under them. They can't be changed.

> [!IMPORTANT]
> An import gets slow long before the limit, and the viewer's other calls wait for it, those on other
> documents too. In one test on a 20-page document, on 29 December 2026 with a build newer than
> `0.0.0-dotnet.12`, 200 annotations took 0.2 seconds and 1,600 took 7.3 seconds, with other
> calls held up for as long as 4.8. Importing the same 1,600 in bundles of 50 took as long in total,
> but no call waited more than 0.4 seconds. Each bundle is then an undo step of its own. Many on one
> page take longer: 400 took 0.6 seconds over 20 pages and 4 on one.

## Keep annotations in your own database

There are three designs, and they differ in what you store and when.

Store one bundle per document when one person works on it at a time. Open the original PDF, import
what's stored, and export again when the user saves. Here `load` and `store` stand for your
database:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#restore)]

The cost is that a bundle only adds. An annotation that came with the PDF is in it too, and imports
as a `name-conflict` when it has a name and as a duplicate when it doesn't. A user's change to it,
or its deletion, isn't restored, and neither is a reply your user added to one with a name: it's in
`DroppedJson` as `parent-dropped`, with no error. And if the PDF came with one the engine can't
make, such as a text box that names no font, the whole import throws and nothing you stored loads.
For a PDF that already has annotations, save the PDF or [a layer](opening-and-saving.md#save), or
use sync.

Store each annotation as it changes when your database needs rows to query. Listen to
[the annotation events](annotations.md#follow-changes) and write each one:

| Event | What to write |
|---|---|
| `Created`, `Updated` | The annotation it carries, as it is now. |
| `Deleted` | Remove each of its `Refs`, replies and popups included. |
| `Reordered` | The page's new order, if you keep one. `Order` is all of it, from the back to the front, as `ListAsync` gives it. |
| `Resynced` | Compare your rows with `ListAsync` for its `Pages`, or for all of them when it's `null`. It comes after a load, a redaction, or an undo or redo that brings annotations back, instead of an event per annotation. |

Deleting a page takes its annotations with it and raises no annotation event. Listen for
<xref:EmbedPDF.DocumentEvent.PagesChanged> on <xref:EmbedPDF.PdfViewer.ObserveDocumentEvents*> too.
When it comes, call `GetPagesAsync` and remove the rows whose page isn't in the list. Don't compare
with `ListAsync` there: for a moment after the event it still has the deleted page's annotations.

Use the <xref:EmbedPDF.AnnotationRef> as the key. An `ObjectNumber` ref stays valid when the
document is saved and opened again. An `Index` ref, which only a file from another program has,
holds while the document is open, so don't store it. The annotation gets an object number once you
change, delete or reorder one of the page's `Index` annotations and save the file. Adding another
annotation isn't enough.

The type has no text form for a database key or a URL. Two numbers make one, such as `12-87`, unique in
one document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#text-key)]

> [!NOTE]
> The events don't say whether a change was made here or arrived through
> [sync](sync.md). An app that writes every event to a server would write other people's edits back.

With sync in client order, take this user's own edits from
<xref:EmbedPDF.DocumentSync.Client.ObserveChangesAsync*> instead, which leaves out what came in
through `ApplyAsync`. `save` and `remove` stand for your database:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/ImportExport.cs#own-changes)]

A deletion has a record for the annotation alone. Its replies, and the members of its group, go
with it but get no record, and an undo sends only the annotation again. So keep their rows with the
parent's key. Let `remove` mark a row as deleted instead of dropping it, and add a marked row when
there's none, because the comment may have come with the PDF. `save` takes the mark away. Leave out
the rows under a marked one, at every level. A parent without any row wasn't deleted by this user:
it came with the PDF, or somebody else made it.

Use [sync](sync.md) when several people edit at once, or when the rows have to be applied to a PDF
again. It gives each annotation a key that's the same on every copy, carries deletions, and lets
your server refuse an edit.
