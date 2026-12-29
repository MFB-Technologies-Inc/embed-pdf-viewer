# Attachments and metadata

List, add, download and remove the files a PDF carries, and read and change its title, author, dates
and keys of your own.

> Warning: An `.incremental` save, the default, keeps the file as you opened it and adds your changes
> after it. A removed attachment or an old author name is still in there, and PDF tools can get it
> back. When it has to be gone, save with `.rewrite` (<doc:OpeningAndSaving>). A signed document
> refuses a rewrite.
>
> A rewrite still keeps two kinds of removed attachment: one the PDF also lists as an associated file
> (`/AF`), as electronic invoices do, and one pinned to a page of a PDF with accessibility tags.
> ``AttachmentCapability/files()`` no longer shows it, but its bytes are there. An extract of every page
> leaves both out, also for a signed document, at the cost <doc:Pages> describes. Only a file
> that a page, or something on it, also points to stays even then.

## Attachments

Here `data` holds the bytes of a PDF you've read and `folder` is a folder you can write to:

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/AttachAndDownload")

``AttachmentCapability`` needs `attachment()` in the viewer's configuration.

### List the files

``AttachmentCapability/files()`` is empty until ``AttachmentCapability/ensureLoaded()`` returns.
Listing doesn't decode the files, so it's quick however large they are. An ``AttachedFile`` has:

| Field | What it is |
|---|---|
| `id` | what ``AttachmentCapability/file(_:)`` takes |
| `home` | where the file lives: `.document(file:)` or `.page(annotation:)` |
| `name` | the name, as the PDF gives it |
| `mimeType`, `description` | what the PDF declares; nothing checks that the type is true |
| `sizeBytes`, `md5` | the size and checksum the PDF states |
| `createdAt`, `modifiedAt` | ISO 8601 text |

Everything after `name` is `nil` when the PDF doesn't say.

A file with the `.document` home belongs to the whole document. One with the `.page` home is a file
attachment annotation, pinned to a spot on a page. Those are listed after the others, and only with the
annotation plugin installed. ``AttachmentCapability/reveal(_:)`` selects a page's file and scrolls to
it, and does nothing for a document's.

``AttachmentCapability/select(_:)`` and ``AttachmentCapability/selectedFiles()`` keep a selection for
you to show.

> Important: `name` is whatever the PDF says. It can hold control characters, and direction overrides
> that make one extension read as another. The `name` on a downloaded ``AttachmentContent`` has both
> taken out. It can still hold a path, so take its last component and choose the folder yourself.

Only ``AttachmentCapability/download(_:)`` cleans it, so clean a name before you list it too. Otherwise a program can
read as `invoiceexe.pdf`:

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/CleanAFileName")

### Add, download and remove

``AttachmentCapability/add(_:)`` takes your bytes as `Data`, with a `name` for each file. A name the
document already has gets a number, such as `notes (2).txt`, so nothing is replaced. The engine
records the size, the checksum and the time. It doesn't guess a type: without a `mimeType`, the file
has none. This adds to the document. To pin a file to a page, create an annotation
(<doc:Annotations>).

``AttachmentCapability/download(_:)`` returns the bytes, the cleaned name and the declared type, all
in memory. A file that decodes to more than 256 MB (268,435,456 bytes) throws
``PDFError/Code/invalidInput``. Adding has no such check, so you can attach a file this package won't
read back.

``AttachmentCapability/remove(_:)`` removes either kind. For a page's file that means deleting its
annotation, comment included.

Adding and removing are undo steps, one for each call however many files it takes (<doc:UndoAndRedo>).

> Note: The package never opens or runs a downloaded file. What you do with the bytes is up to
> your app.

### Permissions and events

| Call | Needs | Ask with |
|---|---|---|
| ``AttachmentCapability/files()`` | `doc.open`; `doc.annotate.read` for the pages' files, which are left out without it | ``AnnotationCapability/canRead()`` for the pages' files |
| ``AttachmentCapability/download(_:)`` | `doc.download` | ``AttachmentCapability/canDownload()`` |
| ``AttachmentCapability/add(_:)`` | `doc.attachments.modify` | ``AttachmentCapability/canAdd()`` |
| ``AttachmentCapability/remove(_:)`` | `doc.attachments.modify`; for a page's file, the right to delete the annotation | ``AttachmentCapability/canRemove(_:)`` |

A refused call throws ``PDFError/Code/permissionDenied``.

``AttachmentCapability/events`` delivers `.changed(kind:files:origin:)` for a confirmed change, with a
`kind` of `created`, `deleted`, or `restored` when an undo brought a file back.
`.resynced(files:)` means the list was read, first or again. A page's file is an annotation, so its
changes arrive on ``AnnotationCapability/events`` instead.

In a reader, `EmbedPDFUI`'s `AttachmentPanel` lists, imports, exports and removes files over an
`AttachmentModel`.

## Metadata

@Snippet(path: "EmbedPDF/Snippets/AttachmentsAndMetadata/EditMetadata")

``MetadataCapability`` needs `metadata()` in the viewer's configuration. Reading needs only
`doc.open`. Changing anything needs `doc.metadata.modify`, which ``MetadataCapability/canUpdate()`` asks
about.

### The standard fields

``MetadataCapability/snapshot()`` is `nil` until ``MetadataCapability/ensureLoaded()`` returns, which
reads the standard fields and your own keys together. ``DocumentMetadata`` has:

| Field | What it is |
|---|---|
| `title`, `author`, `subject` | as the file has them |
| `keywords` | one string, often separated by commas |
| `creator` | the app the document was made in |
| `producer` | the software that wrote the PDF |
| `createdAt`, `modifiedAt` | ISO 8601 text |
| `trapped` | a print setting: `.true`, `.false`, or `.unknown`, also when the file doesn't say |

The others are `nil` when the file doesn't set them.

``MetadataCapability/update(_:)`` takes a ``MetadataPatch``. A value sets a field and `nil` leaves it
alone. To remove a field, name it in `clear`. An empty string is a value, not a removal. Setting and
clearing the same field throws ``PDFError/Code/invalidInput``. The call returns the fields as they are
after the change.

> Important: Metadata changes aren't undo steps. ``HistoryCapability/undo()`` steps past them to the
> change before. To offer an undo, keep the old values and write them back.

### Dates

Dates are strings, such as `2026-01-04T09:00:00+01:00`, with the offset the PDF gives and none when it
gives none. A date you write needs a day and a time. `Date.now.formatted(.iso8601)` is one, in UTC. PDF
dates have whole seconds, so fractions are dropped, and text that isn't such a date throws
``PDFError/Code/operationFailed``.

Nothing updates `modifiedAt` for you, neither an edit nor a save. Set it before you save when your app
wants it right.

### Keys of your own

``MetadataCapability/customSnapshot()`` has every other key in the Info dictionary, yours and other
apps'. ``MetadataCapability/updateCustom(_:)`` takes `[String: String?]`: a value sets a key, `nil`
removes it, and a key you leave out stays.

A key is 1 to 127 printable ASCII characters, doesn't start with `/`, and isn't a standard one such as
`Title` or `ModDate`. One bad key throws ``PDFError/Code/invalidInput`` and nothing is written.

### The XMP copy

Many PDFs carry their metadata twice: in the Info dictionary, and as XML in an XMP packet. Reads use
the Info dictionary only. An update writes both, so an app that prefers the XMP sees your change. A file
without XMP doesn't get any, and XMP that isn't valid XML is left as it is. Of your own keys, only ones
the XMP already has are kept in step.

> Warning: Everything else in the XMP stays, also after a `.rewrite`. An editing history in it can still name
> people and apps, so clearing `author` and `creator` doesn't make a file anonymous.

### Events

``MetadataCapability/events`` delivers `.updated(event:)` for the standard fields and
`.customUpdated(event:)` for your own keys, each with the values before and after and the
`changedKeys`. `.resynced(metadata:)` and `.customResynced(custom:)` mean the values were read, first or
again.
