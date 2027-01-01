# Importing annotations

Take annotations out of one PDF and put them into another, or keep them in your own database apart
from the file.

``AnnotationCapability/export(refs:pages:)`` returns a bundle: JSON text with the annotations and the
images and files they use. Save it as it is and pass it to
``AnnotationCapability/import(_:optionsJSON:)`` later. The default restores the authors in the
bundle, so use it only with data you trust. For a paste, choose `"attribution": "stamp"`.

> Warning: Before you export, let the user finish the stroke and pause editing. Export waits for
> typing and queued writes, but the pen can still be waiting to join another stroke. Its
> configurable `joinWindow` defaults to 800 ms for `.ink`. Await `drafts.finishInkDraft()` first.
> It leaves a stroke in progress alone and returns before confirmation. Watch for `.created` or
> `.writeFailed` from the start of drawing. A visible edit can still be pending. Confirm each
> expected write before relying on the bundle. Keep the original until you resolve any failures.

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/CopyAnnotationsToAnotherFile")

| To do this | Pass |
|---|---|
| Move a review to a new version of the file | `"pages": "by-position"`, or pairs when pages were added or removed |
| Paste into another document | pairs, and `"attribution": "stamp"` |
| Put a stored set back into the same file, from code you trust | neither |

Keep the bundle intact. Import rejects a malformed bundle, a resource whose bytes don't match
its ID, a missing resource or one no item names with ``PDFError/Code/invalidInput``.
To make annotations from your own data, call
``AnnotationCapability/create(_:on:tool:select:history:)-(String,_,_,_,_)`` instead. To copy within one document, use
``AnnotationCapability/duplicate(_:options:)``, which can also move the copies.

## Choose what to export

With neither argument the bundle holds every annotation. `refs` picks annotations, `pages` picks
pages, and with both you get the union. An empty list adds nothing. With `refs: []` alone you get
no annotations, so check the selection first. Threads stay whole: exporting a comment brings its replies,
and exporting a reply brings the comments above it. You can't turn that off. An annotation brings its popup, and a popup its
annotation.

```swift
try await annotations.drafts.finishInkDraft()
let selection = try await annotations.export(refs: annotations.selected().map(\.annotationRef))
let firstPage = try await annotations.export(pages: [page])
```

If your server reads version 1, `items` holds each annotation's data as in `fieldsJSON`, in page
order and then in the page's annotation order. Each picture or file appears once in `resources`,
keyed by `sha256-` followed by the lowercase hexadecimal SHA-256 of its bytes. A logo in a hundred
stamps costs its size once.

Form fields aren't in the bundle. <doc:FormData> covers moving their values. Exporting needs
`doc.annotate.read` and `doc.download`, or it throws ``PDFError/Code/permissionDenied``. An unknown
ref or page, or the ref of a form widget, throws ``PDFError/Code/notFound``.

## Match the pages

Check the bundle's `pages` before importing. It gives the ref, zero-based position and size of
every page that holds an item or that an item points to. The `pages` option says where each
annotation goes:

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

If a page in the bundle has no match or you list a `from` page twice, the import throws
``PDFError/Code/invalidInput``. A missing `to` page throws ``PDFError/Code/notFound``. A page that a link goes to needs a match as well as the pages
the annotations are on. The error's `detail` names those without one, such as `obj:3`. Annotations keep their position on
the page, measured from the top left corner of its visible part.
Nothing is scaled, so a page of another size can leave them in the wrong place.

> Warning: `"same"` compares object numbers, not files. Two unrelated PDFs can both have a page 2, and
> then the import succeeds onto a page that has nothing to do with the original.

The options have no Swift type. A misspelled option name is ignored without an error, and a value the
engine can't read throws ``PDFError/Code/operationFailed``.

## Keep the authors, or become the author

By default an import restores who wrote each annotation, and when. That needs `annotations:create`
as well as `doc.annotate.modify` and `doc.annotate.import`, because it writes comments in other
people's names. It keeps the `author`, both dates,
`userId`, `createdBy`, `modifiedBy` and `groupId` as the bundle has them, and nothing checks that they're true.
`importedBy` in `fieldsJSON` records who ran the import, from the viewer's identity. Use it in
code you trust, such as a sync from your own database, and never for what a user pastes.

Pass `{"attribution": "stamp"}` to leave the old names out, make the viewer's user the
author and date the annotations now. That's right for
pasting or for reusing a set of marks, and needs only the right to create annotations. An annotation that
belongs to a group still takes the right to use that group.

An attached file keeps its own dates either way.

With ``ViewerConfigBuilder/identity(_:)``, stamped annotations belong to the viewer's user.
A rule such as `annotations:update:self` covers them. This writes the user's ID into the file
and uses their `displayName` as author when available.
Without an identity they have no author.

## Read the result

A validation failure leaves the document unchanged. If you lose the result, for example on
cancellation, check the target before retrying. Even a completed import can leave things out.
Read all three members of ``AnnotationImportResult``:

- `annotationInfos` lists the imported annotations in bundle order, skipping dropped items.
- `refMap` pairs each imported item's original ref with the new one. Use it to update refs you stored.
- `droppedJson` is a JSON list of what was left out. Each entry gives the bundle's `ref` and
  a `reason`. With a `field`, only that field was lost. The annotation arrived.

| Reason | What it means |
|---|---|
| `name-conflict` | The page already has an annotation with this name, or one earlier in the bundle took it |
| `parent-missing`, `parent-dropped` | A reply or popup whose parent is missing on that page in the bundle or was dropped |
| `popup-taken` | The comment already has a popup |
| `unsupported-kind`, `widget` | A kind the engine doesn't write, or a form field |
| `unsupported-action` | With `target`, a link target the engine can't write. With `actions`, other actions lost from any kind of annotation |
| `geospatial`, `unknown-measure` | The field `measure`: a map's scale, or one of a kind the engine doesn't know. The line arrives without it |
| `unsupported-value` | A field the engine can't write, such as a beveled border, or the whole annotation when that value is its shape, such as a polyline of one point |

> Important: An annotation from another app that the engine can't make again isn't left out like that. One of them
> makes the whole import throw ``PDFError/Code/invalidInput``. The usual ones are a text box in a font outside the
> standard set, such as Calibri or Verdana, or that names none (<doc:FreeText>), a stamp without a picture (its
> appearance), a file attachment without its file, and a highlight or underline without its lines.
> A text box with a callout line but no callout intent, or a note with a custom state but no
> `stateModel`, can also stop the import. `detail` gives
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

Restoring skips names already on the destination page (`name-conflict`). It won't update a
matching annotation. Retrying can duplicate unnamed items. With `"stamp"` even named items get
fresh names, so a new import makes another copy.

To retry the same import, set a unique `opId` in `optionsJSON` from the first attempt. Reuse it
only with the same bundle and options. While the open document remembers the ID, you can get
the original result or refusal. Check the document for later edits. Once the ID leaves the
last 4,096 change outcomes or you reopen, the same import can run again.

An import is one step to undo, and each annotation arrives as `.created` on
``AnnotationCapability/events``. Pass `{"history": false}` for annotations the user didn't add. Nothing in the events marks
the last one, so take the return of `import` as the end of the batch.

An undo takes each imported thread away whole. A thread in which someone changed or answered anything since stays whole,
and counts as one in `skipped` of `.undone`. After an import that restored the authors it needs `doc.annotate.modify` and
`doc.annotate.import`, not the right to delete other people's annotations. A redo brings the annotations back under the same
refs.

Keep editing paused while this menu exports. Give the menu `.id(ObjectIdentifier(session.reader))`
and keep that session open until the import or export finishes. Keep one
`CommentFiles(session: session)` with the document. The menu offers the file only after
`confirmEdits` succeeds. Importing makes copies each time because it uses `"stamp"`.

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/ExportAndImportButtons")

## Limits

The limits are fixed. A bundle past one of these is refused with ``PDFError/Code/invalidInput``, and `detail` names the
limit: 50 MiB in all, 16 MiB of JSON, 10,000 annotations, 2,000 pages, 2,000 images and files of up to
50 MiB each, and 40 million pixels in one image. The total counts the
JSON manifest plus the resource bytes. A large import can delay calls on other documents in the
same viewer. Export smaller sets by page or ref and import them separately. Each import with
history gets its own undo step. A single large thread can still exceed a limit.

A bundle carries a format version, and this engine reads exactly version 1. Another version is refused with
``PDFError/Code/invalidInput``. Nothing here converts one, so if you store bundles for long, keep the PDF too.

## Keep annotations in your own database

A snapshot keeps annotations apart from the PDF. This example saves it locally.

Import `EmbedPDF` and `Foundation`. Run this example in an `async throws` function. Start a viewer
with annotations enabled. Use an unlocked PDF with at least one page as `data` and a new local file
URL as `url`. The only edit is an awaited `create`, which returns after confirmation. The example
stores all snapshot parts together and restores them over the original PDF bytes.

```swift
let original = try await viewer.open(data, sync: .client)
let page = try await viewer.pages(of: original)[0].page
let note = try await viewer.annotations(for: original).create(
  NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20), contents: "Check this"),
  on: page)
let sync = viewer.clientSync(for: original)
guard let key = try await sync.keyOf(note) else {
  throw PDFError(.notFound, detail: "Missing note key.")
}
let parts = try await DocumentSync.splitSnapshot(sync.snapshot()).map(DocumentSync.stringifySnapshot)
try JSONEncoder().encode(parts).write(to: url, options: .atomic)
try await viewer.close(original)

let restored = try await viewer.open(data, sync: .client)
let target = viewer.clientSync(for: restored)
for part in try JSONDecoder().decode([String].self, from: Data(contentsOf: url)) {
  let result = try await target.apply(DocumentSync.parseSnapshot(part))
  guard result.dropped.isEmpty else { throw PDFError(.operationFailed, detail: "Incomplete restore.") }
}
guard try await target.refOf(key) != nil else {
  throw PDFError(.notFound, detail: "Note missing after restore.")
}
```

`restored` is now the open document. Close it when you're finished. If restoration fails, keep the
stored file and close the partially restored document before trying again. If storing fails, keep
`original` open so you can retry.

When people draw or type, start a confirmation listener before they edit. Use the next example
if you also want background saves. Skip a save if someone is still typing or a write is pending.

> Warning: Follow “Close a synced document” in <doc:SyncingAnnotations>, skipping the transport
> steps. A successful save alone can't confirm the edits. Keep the document open on failure.

Read the file and its snapshot from one committed generation. Store the part count and each part's
position with that generation. Check that every position occurs once and read the parts in order.
Pass `nil` only when you've established that no snapshot exists. If a read fails or a part is
missing, stop before starting background saves. Keep the previous generation and discard the
partially restored document.

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/KeepAnnotationsInYourDatabase")

A snapshot holds the annotations that differ from the file as you opened it: what people added, and what
they changed or deleted of the file's own. <doc:SyncingAnnotations> lists the few changes it leaves out and
the permissions it needs. It applies only to the same bytes.

Form values, metadata and any other edits aren't in it. If people make those, close with
`close(replacingFile:)` every time, which stores the whole file and drops the snapshot. Never store a new
file yourself while the old one's snapshot is still there, or the next open throws
``PDFError/Code/otherVersion``.

After signing, a page edit or applied redactions, the old base no longer works. A single record
with its resources can also exceed 50 MiB, even if the attachment alone fits. In either case the
sample stops storing snapshots. Its `close()` throws `NeedsNewFile` and leaves the document open.
After a redaction, pass the copy <doc:Redaction> makes to `close(replacingFile:)`. A plain save
can keep what you removed. Otherwise, with edits paused, pass a fresh `viewer.save(document)`.

An edit to an odd annotation from another app can make a snapshot that no longer applies, with everyone's edits in
it. <doc:SyncingAnnotations> gives examples. To test a snapshot from an unfamiliar file,
open a second copy with `sync: .client` and `activate: false`. Apply the parts before replacing
the last good snapshot. Close the test copy afterwards.

Each store writes the whole snapshot, so with many annotations wait for a pause in the edits. Two
people replacing the same snapshot overwrite each other. For concurrent reviews, use
<doc:SyncingAnnotations>. Edits to different annotations can both survive. For the same annotation,
one whole version wins, even if one person moved it and the other changed only the text.

> Warning: Don't use an export bundle for this when the file has annotations of its own. An import
> leaves out an annotation whose name the document already has, so a change to one is dropped, a reply to one is
> dropped with it, and a deleted one is back. If you then export and store again, the edits are lost
> for good.

Use one row per annotation as a query index during editing.
This query index covers named annotations whose names are unique on their page. Give each document
its own table or partition, using your database's permanent document ID. Two viewers can assign the
same ID to different open documents. If two annotations share a page and name, stop indexing and
keep the previous index until you can distinguish them.
A duplicated page has a new page ref but can repeat annotation names. `.created` and `.updated`
carry the annotation. The key table lets you delete a row when `.deleted` gives you only a ref.
These events report applied changes, including synced edits, without identifying the sender.

Moving or deleting a page or undoing a page addition sends no annotation event. On `.pagesChanged`
from ``PDFViewer/documentEvents``, call ``AnnotationCapability/refresh()``. It sends `.resynced`,
as do loads and applied redactions. Undo and redo can bring annotations back, so rebuild the
key table from ``AnnotationCapability/list(_:)`` on `.resynced`. The next full replacement removes
a deleted page's rows.

Pause edits for the initial and final replacements. Await `mirror` before editing. If its task
fails, pause and restart it. After confirming the last edits, cancel and await the task, refresh
and await `replaceRows` before closing. `whenSynced()` waits even for failed loads. Replace rows
only when `status()` is `.ready`. Keep the document open if the final replacement fails.

@Snippet(path: "EmbedPDF/Snippets/ImportingAnnotations/OneRowPerAnnotation")

A row holds the annotation's fields, not the picture of a stamp or the bytes of an attached file. If you need to put
annotations back from the server, store a snapshot too.

### Who edited a comment

`author` names the original writer. Compare `modifiedBy` in `fieldsJSON` with your user's ID to
identify the last recorded editor. An edit without an identity supplies no new ID and can leave
an older one in place. A deletion gives you refs without an editor.

### Which id to store

For this index, store `nm` from ``AnnotationInfo/fieldsJSON`` with the page's object number and your
database's document ID. A PDF can contain unnamed annotations or repeated names on one page.
Importing an unnamed annotation again can add another copy. For sync, use ``SyncKey``, which also
distinguishes those annotations. <doc:Concepts> explains how long an ``AnnotationRef`` remains
valid.
