# Importing annotations

Take annotations out of one PDF and put them into another, or keep them in your own database apart
from the file.

``AnnotationCapability/export(refs:pages:)`` returns a bundle: JSON text with the annotations and the
images and files they use. Save it as it is, and pass it to
``AnnotationCapability/import(_:optionsJSON:)`` later.

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/CopyAnnotationsToAnotherFile")

| To do this | Pass |
|---|---|
| Move a review to a new version of the file | `"pages": "by-position"`, or pairs when pages were added or removed |
| Paste into another document | pairs, and `"attribution": "stamp"` |
| Put a stored set back into the same file, from code you trust | neither |

Treat the bundle as opaque. An import refuses text that isn't a bundle, or whose images don't match
their hashes, with ``PDFError/Code/invalidInput``. To make annotations from your own data, call
``AnnotationCapability/create(_:on:tool:select:history:)-(String,_,_,_,_)`` instead. To copy within one document, use
``AnnotationCapability/duplicate(_:options:)``, which can also move the copies.

## Choose what to export

With neither argument the bundle holds every annotation. `refs` picks annotations, `pages` picks
pages, and with both you get the union. Threads stay whole: exporting a comment brings its replies,
and exporting a reply brings the comments above it. You can't turn that off. An annotation brings its popup, and a popup its
annotation. The last edit is in the bundle too, because `export` waits for those still being written.

```swift
let selection = try await annotations.export(refs: annotations.selected().map(\.annotationRef))
let firstPage = try await annotations.export(pages: [page])
```

Each picture or file is in the bundle once, so a logo in a hundred stamps costs its size once.

Form fields aren't in the bundle. <doc:FormData> covers moving their values. Exporting needs
`doc.annotate.read` and `doc.download`, or it throws ``PDFError/Code/permissionDenied``. An unknown ref or page throws ``PDFError/Code/notFound``.

## Match the pages

The `pages` option says where each annotation goes:

| `pages` | Use it for |
|---|---|
| `"same"`, the default | The same file, or a saved copy of it. Pages match by their ``PageRef`` |
| `"by-position"` | Another file with the same layout: page 1 to page 1 |
| A list of pairs | Anything else, one pair per page |

A pair names two pages by object number:

```json
{"pages": [{"from": {"kind": "objectNumber", "objectNumber": 2},
            "to": {"kind": "objectNumber", "objectNumber": 14}}]}
```

When a page in the bundle has no match, the import throws ``PDFError/Code/invalidInput``; a `to` page
the document doesn't have is ``PDFError/Code/notFound``. A page that a link goes to needs a match as well as the pages
the annotations are on. The error's `detail` names those without one, such as `obj:3`. Annotations keep their position on
the page, measured from the top left corner of its visible part.
Nothing is scaled, so a page of another size can leave them in the wrong place.

> Warning: `"same"` compares object numbers, not files. Two unrelated PDFs can both have a page 2, and
> then the import succeeds onto a page that has nothing to do with the original.

The options have no Swift type. A misspelled option name is ignored without an error, and a value the
engine can't read throws ``PDFError/Code/operationFailed``.

## Keep the authors, or become the author

By default an import restores who wrote each annotation, and when. That needs `doc.annotate.modify`
and `doc.annotate.import`, because it writes comments in other people's names. It keeps the `author`, both dates,
`userId`, `createdBy`, `modifiedBy` and `groupId` as the bundle has them, and nothing checks that they're true.
`importedBy` in `fieldsJSON` records who ran the import, from the viewer's identity. Use it in
code you trust, such as a sync from your own database, and never for what a user pastes.

Pass `{"attribution": "stamp"}` to leave the old names out, make the viewer's user the
author and date the annotations now. That's right for
pasting or for reusing a set of marks, and needs only the right to create annotations. An annotation that
belongs to a group still takes the right to use that group.

An attached file keeps its own dates either way.

With an ``ViewerConfigBuilder/identity(_:)`` on the viewer, stamped annotations get its user as owner, and as author when it has
a `displayName`, as if they had drawn them, so a rule such as `annotations:update:self` covers them. That writes the user's name and ID into the file.
Without an identity they have no author.

## Read the result

An import that throws has changed nothing. One that returns can still have left things out, so read
all three members of ``AnnotationImportResult``:

- `annotationInfos` are the annotations as they are now in the document.
- `refMap` pairs each ref in the bundle with the new one. Use it to update refs you stored.
- `droppedJson` is a JSON list of what was left out. An entry with a `field` lost only that field; the
  annotation itself arrived.

| Reason | What it means |
|---|---|
| `name-conflict` | The page already has an annotation with this name, or one earlier in the bundle took it |
| `parent-missing`, `parent-dropped` | A reply whose comment isn't in the bundle, or was left out |
| `popup-taken` | The comment already has a popup |
| `unsupported-kind`, `widget` | A kind the engine doesn't write, or a form field |
| `unsupported-action` | A link action this engine can't write |
| `geospatial`, `unknown-measure` | The field `measure`: a map's scale, or one of a kind the engine doesn't know. The line arrives without it |
| `unsupported-value` | A field the engine can't write, such as a beveled border, or the whole annotation when that value is its shape, such as a polyline of one point |

> Important: An annotation from another app that the engine can't make again isn't left out like that. One of them
> makes the whole import throw ``PDFError/Code/invalidInput``. The usual ones are a text box in a font outside the
> standard set, such as Calibri or Verdana, or that names none (<doc:FreeText>), a stamp without a picture (its
> appearance), a file attachment without its file, and a highlight or underline without its lines. `detail` gives
> the item's position in the bundle, counted from 0, and what's wrong with it. Export again
> with `refs`, and leave out that annotation, every popup, and everything joined to it through `inReplyTo`, in
> either direction: replies, review states, group members, and the link on it. Any of those can bring it back. The
> popups of the annotations you do export come along anyway.

An import draws each annotation again from its data, and only stamps keep their own picture. A highlight or a text
box that another app drew can look a little different afterwards. Notes and attached files get the engine's own icon in the
same `rect`. Any other `rect` is worked out again from the box, points or quads, so it can differ slightly, and so is a
measurement's label, from its scale.

With nothing left out, exporting the imported annotations gives the same data and files. Only the refs and `importedBy` differ,
and with `"stamp"` the author, the user ids, the group, the dates and the names.

Names are why a second import does no harm. Every annotation made here has one, so importing the same
bundle twice adds nothing the second time, and `droppedJson` lists each as `name-conflict`. With
`"stamp"` they get new names, and a second import adds a second copy.

An import is one step to undo, and each annotation arrives as `.created` on
``AnnotationCapability/events``. Pass `{"history": false}` for annotations the user didn't add. Nothing in the events marks
the last one, so take the return of `import` as the end of the batch.

An undo takes each imported thread away whole. A thread in which someone changed or answered anything since stays whole,
and counts as one in `skipped` of `.undone`. After an import that restored the authors it needs `doc.annotate.modify` and
`doc.annotate.import`, not the right to delete other people's annotations. A redo brings the annotations back under the same
refs.

This menu exports and imports in one open document. Importing here makes copies each time, because of `"stamp"`:

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/ExportAndImportButtons")

## Limits

A bundle past one of these is refused with ``PDFError/Code/invalidInput``, and `detail` names the
limit: 50 MiB in all, 16 MiB of JSON, 10,000 annotations, 2,000 pages, 2,000 images and files of up to
50 MiB each, and 40 million pixels in one image. Export page by page to stay under them.

A bundle carries a format version, and this engine reads exactly version 1. Another version is refused with
``PDFError/Code/invalidInput``. Nothing here converts one, so if you store bundles for long, keep the PDF too.

## Keep annotations in your own database

The file stays as it was, and your database holds what people added. There are three ways.

One snapshot per document is the simplest. Open the document with `sync: .client`, apply the stored
snapshot, and store a new one when something changes. Nothing is sent anywhere:

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/KeepAnnotationsInYourDatabase")

A snapshot holds the annotations that differ from the file as you opened it: what people added, and what
they changed or deleted of the file's own. <doc:SyncingAnnotations> lists the few changes it leaves out and
the permissions it needs. It applies only to the same bytes.

Form values, metadata and any other edits aren't in it. If people make those, close with
`close(replacingFile:)` every time, which stores the whole file and drops the snapshot. Never store a new
file yourself while the old one's snapshot is still there, or the next open throws
``PDFError/Code/otherVersion``.

A snapshot also stops fitting once somebody signs, edits pages, applies redactions or attaches a file of
over 50 MB. Nothing more is stored then until you close, and `close()` throws `NeedsNewFile` and leaves the
document open for you to pick the new file. After a redaction that's the copy <doc:Redaction> makes, since a
plain save keeps what was removed.

An edit to an odd annotation from another app can make a snapshot that no longer applies, with everyone's edits in
it. <doc:SyncingAnnotations> gives examples. In a file you didn't make, have `store` apply each snapshot to a second
copy of the file before it replaces the last good one. Open that copy with `sync: .client` and `activate: false`, and
close it afterwards. If that throws, throw `NeedsNewFile` from `store`, so that
closing stores the whole file and no edits are lost.

Each store writes the whole snapshot, so with many annotations wait for a pause in the edits. Always store
once more before you close, as the sample's `close()` does: an edit whose store hasn't finished is
gone otherwise. The last writer wins: two people with the same document overwrite each other.

> Warning: Don't use an export bundle for this when the file has annotations of its own. An import
> leaves out an annotation whose name the document already has, so a change to one is dropped, a reply to one is
> dropped with it, and a deleted one is back. If you then export and store again, the edits are lost
> for good.

One row per annotation fits when you query them on the server. Key it by page and name: a name is unique only on its
page, and a duplicated page repeats them. Write from the events: `.created` and
`.updated` carry the annotation, and `.deleted` its refs. An event means the engine applied the
change. When `.resynced` arrives, after a load, a flatten, applied redactions, or an undo or redo that
brings an annotation back, read
``AnnotationCapability/list(_:)`` again. Events don't say who made a change: one that sync applied
looks like the user's own.

Deleting a page, or undoing one that was added, sends none of these. When ``PDFViewer/documentEvents`` delivers
`.pagesChanged`, call ``AnnotationCapability/refresh()``. The `.resynced` it sends makes you read everything again. Let that finish
before you close the document, because a closed one can't be read any more:

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/OneRowPerAnnotation")

A row holds the annotation's fields, not the picture of a stamp or the bytes of an attached file. If you need to put
annotations back from the server, store a snapshot too.

For several people at once, use <doc:SyncingAnnotations>, which merges edits instead of replacing
them.

### Which id to store

Store the annotation's name, `nm` in ``AnnotationInfo/fieldsJSON``, with its page's object number
and your document's id. The name is in the file, it survives every save, and it's the same in every copy. An annotation from another app may have
none, and importing one of those again adds it twice. An ``AnnotationRef`` identifies the
annotation in this file only: <doc:Concepts> says how long it holds.
