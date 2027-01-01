# Attachments and metadata

List, add, download and remove the files a PDF carries, and read and change its title, author, dates
and keys of your own.

> Warning: An `.incremental` save, the default, keeps the file as you opened it and adds your changes
> after it. A removed attachment or an old author name is still in there, and PDF tools can get it
> back. When it has to be gone, save with `.rewrite` (<doc:OpeningAndSaving>). The viewer refuses
> a rewrite when it detects a protected signature.
>
> A rewrite can keep a removed file when another part of the PDF still refers to it. Examples
> include an associated file (`/AF`) and a page attachment named in accessibility tags. An
> extract leaves the document attachment list behind, but a page or anything on it can still
> bring the file along (<doc:Pages>). For confidential material, share rendered pictures of
> the pages you keep (<doc:Redaction>).

## Attachments

``AttachmentCapability`` needs `attachment()` in the viewer's configuration.

> Warning: Treat every attachment as untrusted. A harmless name or declared type doesn't make
> a file safe. Save it to a folder you choose. The package never opens or runs it. Let the user
> decide whether to open it outside your app.
>
> Two attachments can have the same name. Saving by name can overwrite the first file or one
> already on disk. Use `.withoutOverwriting` and try a numbered name on a collision. If the file
> system refuses a long name, shorten the part before the extension.

Here `data` holds the PDF bytes and `folder` is a writable directory. The example exports only
the file it adds, under a name you control.

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/AttachAndDownload")

### List the files

Call ``AttachmentCapability/ensureLoaded()`` to read the document's list. Calls share a read
in progress and reuse a loaded list. ``AttachmentCapability/refresh()`` reads it again.
``AttachmentCapability/status()`` covers only this list. `.idle` means no read yet, `.loading`
means it's underway, `.ready` means it loaded, `.forbidden` means access was denied and `.error`
means the read failed.

``AttachmentCapability/files()`` lists document attachments in the PDF's name-tree order,
followed by page attachments in the annotation list's order. A document attachment's key
can differ from its displayed `name`. Listing doesn't decode the files.

A page attachment is an annotation pinned to a spot on a page. These files can appear
independently of the document list. They're silently omitted
without `.interaction().annotation()` or `doc.annotate.read`. Before showing an empty list, check
``AnnotationCapability/canRead()`` and that both the annotation and attachment statuses are
`.ready`. Label a document-only list as such. An empty list can still miss unreadable entries.

An ``AttachedFile`` has no index. Count rows yourself and use `id` for identity, since adding
or removing a file can shift later rows.

| Field | What it is |
|---|---|
| `id` | what ``AttachmentCapability/file(_:)`` takes. It returns `nil` for a missing ID |
| `home` | where the file lives: `.document(file:)` or `.page(annotation:)` |
| `name` | the name, as the PDF gives it |
| `mimeType`, `description` | what the PDF declares; nothing checks that the type is true |
| `sizeBytes`, `md5` | the declared size and checksum. Hexadecimal MD5 reads in lowercase. Nonhex text passes through unchanged |
| `createdAt`, `modifiedAt` | ISO 8601 text |

Everything after `name` is `nil` when the PDF doesn't say. Don't use `sizeBytes` as a limit: it's only what the file claims, and a small
compressed file can decode to gigabytes. The download limit counts decoded bytes.

Pass a file or its `id` to a call, never its `name`. Store the `key` from its `.document` home
to find the file again after a save:

```swift
let key = "invoice.xml"
let file = try await attachments.files().first { $0.home == .document(file: AttachmentRef(key: key)) }
```

``AttachmentCapability/reveal(_:)`` selects the page attachment's annotation. With the stage
plugin it also scrolls there. It does nothing for a document file or a missing annotation.

``AttachmentCapability/select(_:)`` replaces the file selection. Pass `[]` to clear it.
``AttachmentCapability/selectedFiles()`` returns files in selection order, omitting missing IDs.

> Important: `name` is whatever the PDF says. It can hold control characters, and direction overrides
> that make one extension read as another. The `name` on a downloaded ``AttachmentContent`` has both
> taken out. It can still hold a path, so take its last component and choose the folder yourself.

Clean names yourself before listing them. Otherwise a program can read as `invoiceexe.pdf`.
For display only, wrap the cleaned name in U+2068 and U+2069 so a different writing direction
doesn't reorder the rest of the row.

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/CleanAFileName")

### Add, download and remove

``AttachmentCapability/add(_:)`` takes your bytes as `Data`, with a `name` for each file. A key the
document already has gets a number, such as `notes (2).txt`, so nothing is replaced. The engine
records the size, the checksum and the time. It doesn't guess a type: without a `mimeType`, the file
has none. This adds to the document. To pin a file to a page, create an annotation
(<doc:Annotations>).

Keep one `AttachmentWrite` per open document until its operation finishes. Pass the viewer,
the document and its attachment capability.
The picker starts fresh when either the viewer or the document changes. Two viewers can
use the same document ID.

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/AttachAPickedFile")

An addition appears in `files()` at once. Use ``AttachmentCapability/isPending(_:)`` for a
progress mark on that row. For a document file it checks whether the confirmed list lacks
the key. Don't use it to track removal. For a previously confirmed document file, it
stays `false` until the removal lands, then `true` while the key is absent.

``AttachmentCapability/download(_:)`` returns the bytes, cleaned name and declared type in memory.
It and ``AnnotationDraftsCapability/readAttachment(_:)`` throw ``PDFError/Code/invalidInput``
above 256 MiB (268,435,456 decoded bytes). The same code can mean an entry names a file but contains
no stream. `PDFError` has no separate limit field. Report that file and continue with the others.
Adding has no such check, so you can attach a file the package won't read back.

``AttachmentCapability/remove(_:)`` takes one file. Removing a page attachment deletes its
annotation, including its comment, replies, grouped parts, review states and popups. Show
everything that will go before asking for confirmation. Keep the files with the viewer and
document you read them from. Another PDF or a replacement file can have the same IDs and
properties. Dismiss the confirmation when the reader switches documents. Pause edits from
the start of the review until removal finishes.

Earlier removals stand if a later call fails. After cancellation, read the list again before
retrying. The last removal may already have reached the document.

This example removes confirmed document attachments.

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/RemoveFiles")

Adding a batch takes one undo step. Removing five files takes five (<doc:UndoAndRedo>).
Undo removes an added document file only if it still matches what you added. It restores a
removed one with its bytes, description and dates only if its key is free. Reopening a saved
editing layer starts a new undo history. Supply the original PDF's opening password again
if it needs one (<doc:OpeningAndSaving>).

### Permissions and events

| Call | Needs | Ask with |
|---|---|---|
| ``AttachmentCapability/files()`` | No grant for document files. Without `doc.annotate.read`, the list omits page files. | ``AnnotationCapability/canRead()`` for the pages' files |
| ``AttachmentCapability/download(_:)`` | `doc.download` | ``AttachmentCapability/canDownload()`` |
| ``AttachmentCapability/add(_:)`` | `doc.attachments.modify` | ``AttachmentCapability/canAdd()`` |
| ``AttachmentCapability/remove(_:)`` | `doc.attachments.modify` for a document file, the right to delete the annotation for a page file | ``AttachmentCapability/canRemove(_:)`` |

A refused call throws ``PDFError/Code/permissionDenied``.

Load the list and check for `.ready` before relying on ``AttachmentCapability/events``.
Adding files loads it too. Before the first load even your own changes can go unreported.
The stream delivers `.changed(kind:files:origin:)` for a confirmed change, with a
`kind` of `created`, `deleted`, or `restored` when an undo brought a file back. A deletion's `files` are as they were before it.
`.resynced(files:)` means the list was read, first or again. A page's file is an annotation, so its
changes arrive on ``AnnotationCapability/events`` instead.

In a reader, `EmbedPDFUI`'s `AttachmentPanel` lists, imports, exports and removes files over an
`AttachmentModel`. Once the lists you show are ready, leave out the panel button if
`files()` is empty and `canAdd()` is `false`.

## Metadata

This example appends a keyword to the current snapshot and sends the changed fields together.

> Important: Metadata changes aren't undo steps. ``HistoryCapability/undo()`` steps past them to the
> change before. To offer an undo, keep the old values and write them back if nobody has changed
> them since.

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/EditMetadata")

``MetadataCapability`` needs `metadata()` in the viewer's configuration. Reading needs no
document permission. To change metadata you need `doc.metadata.modify`. Check
``MetadataCapability/canUpdate()`` first.

### The standard fields

``MetadataCapability/ensureLoaded()`` asks for standard fields and custom keys together.
Each read shares work in progress and skips data already loaded. Check
``MetadataCapability/status()`` for standard fields and ``MetadataCapability/customStatus()``
for custom keys. Each can be `.idle`, `.loading`, `.ready`, `.forbidden` or `.error`.
``MetadataCapability/snapshot()`` returns `nil` until a read or an update supplies the standard fields.
``MetadataCapability/refresh()`` and ``MetadataCapability/refreshCustom()`` read them again. ``DocumentMetadata`` has:

| Field | What it is |
|---|---|
| `title`, `author`, `subject` | as the file has them |
| `keywords` | one string, often separated by commas |
| `creator` | the app the document was made in |
| `producer` | the software that wrote the PDF |
| `createdAt`, `modifiedAt` | ISO 8601 text |
| `trapped` | a print setting: `.true`, `.false`, or `.unknown`, also when the file doesn't say |

The others are `nil` when the file doesn't set them.

Pass a ``MetadataPatch`` to ``MetadataCapability/update(_:)``. You can't pass the snapshot
itself. Copy only the fields you're changing. A value sets a field and `nil` leaves it alone.
An empty string sets an empty text value. To remove a text or date field, name it in `clear`.
Setting and clearing the same field throws ``PDFError/Code/invalidInput``. The call returns
the fields as they are after the change.

The package has no metadata view. This form lists every standard field and shows the changes before
you apply them. Erasing a value clears that field. Dates without a known offset stay as text.

Keep one `PropertyEdits` per open document until its writes finish and the user saves or discards
the draft. Pass the viewer, the document and its metadata capability. Reuse the same object when
the properties panel reopens. To reload changed properties, let the user copy any unsaved edits
before you replace that object.

The example assumes one editor at a time. If another writer can edit the same fields, serialize
writes and reload before applying a draft. A snapshot check alone can't prevent a simultaneous
write.

Cancelling a save can leave the draft on screen even when the document has changed. Before retrying,
compare the draft with a fresh snapshot. If the values match, the change already reached the
document.

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/TitleField")

### Dates

Dates are strings, such as `2026-01-04T09:00:00+01:00`, with the offset the PDF gives and none when it
gives none. To write one back, pass the original string, even without an offset. A supplied
offset survives the write. A date you write needs a day and a time. `Date.now.formatted(.iso8601)` is one, in UTC. PDF
dates have whole seconds, so fractions are dropped, and text that isn't such a date throws
``PDFError/Code/operationFailed``.

To compute with one, make it a `Date`. One without an offset needs a time zone from you, and that's a guess:

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/ReadAPDFDate")

For display, use Foundation formatters for dates and counts, including comment dates and
page counts. If you installed the translation plugin, get its code with
``I18nCapability/locale()``. Pass `Locale(identifier: code)` to the formatters or set the
SwiftUI view's `locale` environment value. Otherwise use the app's locale.
Keep the formatted text out of the patch.

Nothing updates `modifiedAt` for you, neither an edit nor a save. Set it before you save when your app
wants it right.

### Keys of your own

``MetadataCapability/customSnapshot()`` returns the custom keys and values it could read
from the Info dictionary, including ones written by other apps. It returns `nil` until a read
or an update supplies a snapshot. An empty dictionary with `.ready` means there are no readable
custom properties to show. PDF apps can display these properties, so put nothing private in them.

``MetadataCapability/updateCustom(_:)`` takes `[String: String?]`. A value sets a key, `nil`
removes it, and a key you leave out stays. You get the full dictionary back. Writing an existing
value again won't add a second key, but it can still update the XMP copy.

A key is 1 to 127 printable ASCII characters, doesn't start with `/`, and isn't a standard one such as
`Title` or `ModDate`. One bad key throws ``PDFError/Code/invalidInput``, names the key in `detail`, and nothing is written.

Keep one `CustomEdits` per open document. Reuse it when the panel reopens so a failed write
leaves the key and value available to correct. Before closing the document, finish outstanding
writes and ask whether to discard any remaining input.

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/CustomProperties")

### The XMP copy

Many PDFs carry their metadata twice: in the Info dictionary, and as XML in an XMP packet. Reads use
the Info dictionary only. An update writes both, so an app that prefers the XMP sees your change. A file
without XMP doesn't get any, and XMP that isn't valid XML is left as it is. Of your own keys, only ones
the XMP already has are kept in step.

| Field | XMP property |
|---|---|
| `title` | `dc:title` |
| `author` | `dc:creator` |
| `subject` | `dc:description` |
| `keywords` | `pdf:Keywords`, and a `dc:subject` list that's already there |
| `creator` | `xmp:CreatorTool` |
| `producer` | `pdf:Producer` |
| `createdAt`, `modifiedAt` | `xmp:CreateDate`, `xmp:ModifyDate` |
| `trapped` | `pdf:Trapped` |

A field you set is added to XMP that lacks it, because PDF/A wants the two copies to match. A field that only the XMP has reads as
`nil`, and naming it in `clear` still takes it out.

> Warning: Everything else in the XMP stays, also after a `.rewrite`. An editing history in it can still name
> people and apps. A damaged packet can keep the old author too. Clearing `author` and `creator`
> doesn't make a file anonymous.

### Events

Call `ensureLoaded()` and check both statuses for `.ready` before tracking changes. Without a previous
snapshot, the first update has `nil` for `previous` and lists every key in the new snapshot
in `changedKeys`. Subscribe before taking your initial snapshots so you don't miss an update
between reading and listening.

``MetadataCapability/events`` delivers `.updated(event:)` for the standard fields and
`.customUpdated(event:)` for your own keys, each with the values before and after and the
`changedKeys`. `.resynced(metadata:)` and `.customResynced(custom:)` mean the values were read, first or
again.
