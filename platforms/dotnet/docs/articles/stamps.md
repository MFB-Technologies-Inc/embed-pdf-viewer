# Stamps and attached files

A stamp is a picture on a page. An attached file is an icon on a page that holds a document. Both are
annotations, so [listing, changing and deleting](annotations.md) work as for the rest.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, `document`, an open
<xref:EmbedPDF.DocumentInfo>, `annotations`, its <xref:EmbedPDF.AnnotationCapability>, and `page`, the
<xref:EmbedPDF.PageRef> of one of its pages.

## Place a picture

`image` is a stream over the picture:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#place-picture)]

A stamp takes a PNG, a JPEG or a PDF of one page, and the bytes decide, not the name. A PDF stays
sharp at any zoom. Anything else throws `invalid-input`, a PDF with two pages too. The point is the
stamp's middle. For a PNG or a JPEG the height follows the width. A PDF gets a square box with the
drawing in its middle, so set its `Box` to the right shape afterwards, or place it from a
[library](#offer-a-library), which keeps its proportions.

Some PDFs of one page are refused too, with `invalid-input`: those whose page has no `MediaBox` of its
own and takes its size from the page tree. Add such a PDF to a library with `CreateAssetAsync`, as in
[Make stamps](#make-stamps), and place it from there. A signature's mark and a push button's image
refuse it the same way. Give them what `GetAssetBytesAsync` returns for that stamp. With such a PDF an
armed stamp, or a tool that has it as its `source`, places nothing on a click and throws nothing.
<xref:EmbedPDF.AnnotationEvent.WriteFailed> comes instead.

On a turned page, a stamp you place from code lies on its side, while one the user places with the
tool stands upright. Set `Rotation` on the placement to 360 minus the page's rotation, so 270 on a
page turned by 90.

To change a stamp that's on a page, where `stamp` is its ref:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#change-stamp)]

`Fit` says how the picture fills a box of another shape: `Contain` shows all of it, `Cover` fills the
box and cuts the rest, `Fill` stretches it. The picture itself can't be replaced. Delete the stamp and
place another.

`DuplicateAsync` on the capability [copies a stamp](annotations.md#copy-and-reorder) with its picture.
The file holds the drawing once, however many copies show it, and the same goes for a stamp you place
again. Changing or deleting one leaves the others as they are.
A stamp from another app can have a name and no picture. That one can't be copied: the call throws,
although `CanDuplicateAsync` answers `true`. An attached file whose bytes are missing does the same.

## Offer a library

The `Stamp` plugin keeps stamps to choose from. Install it with `Stamp = new StampConfig()`. A library
is a PDF: each page is a stamp and the document's title is the library's name, so stamp files made by
other PDF apps import too. `libraryPdf` is the bytes of one:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#import-library)]

> [!NOTE]
> No stamps ship with the packages. Bring a PDF of your own or make the stamps from code.

Importing the same file again adds a second library. If you [keep libraries between
sessions](#keep-libraries-between-sessions), import only when the restore brought none back.

Your picker shows a button for each asset. Here `stamps` is the capability and `asset` one of its
<xref:EmbedPDF.StampAsset> values:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#picker)]

The stamp stays armed after a click, so your user can place it again. The packages [draw no
ghost](drawing-tools.md#what-the-packages-dont-draw) of it under the pointer. To place it from code:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#place-asset)]

<xref:EmbedPDF.StampPlacementOptions> has the same `Rotation` for turned pages.
`PlaceOnPagesAsync` uses one for all its pages, so call it once for each way the pages are turned.
Each page it stamps is an undo step of its own.

Refresh the picker from the events, which cover changes your own code makes too:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#events)]

### Make stamps

A mark becomes a stamp: typed text, strokes, an image, or a page of a PDF.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#marks)]

`StampMark.Text` takes the [14 standard fonts](drawing-tools.md#fonts) and no others, so there's no
handwriting font for typed initials.

`Kind` on a library keeps signatures apart from stamps;
[Keep a person's signature](signature-workflows.md#keep-a-persons-signature) uses that. It's `stamps`
unless you say otherwise, and it can be a word of your own. List by kind so that signatures stay out
of a stamp picker:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#library-kinds)]

### Rename, move and delete

`library` and `archive` are the ids of two libraries, and `asset` is a stamp in the first:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#manage-library)]

A moved stamp gets a new id, so drop the one you had. None of this touches stamps already placed on a
page.

### Make a stamp from annotations

`refs` are annotations on one page, for example what your user selected:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#from-annotations)]

`drawing` is a one-page PDF of what they look like, which is also the way to export an annotation's
picture. This needs `doc.download`, because it copies content out of the document.

Without a `LibraryId` in the <xref:EmbedPDF.StampAddAssetInput>, each call makes a library of its own,
which shows in your picker and is stored when you keep libraries. Name one of yours to add the stamp
there. After an export, remove the library again: `GetAssetAsync` gives the asset's `LibraryId` for
`DeleteLibraryAsync`.

### Keep libraries between sessions

Libraries live in memory. `directory` is a folder your app owns:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#persist)]

Only changes made after `PersistAsync` are written, so import and create libraries after it: one
that was there before isn't stored until it changes. Keep `saving` and call `Unregister` on it to
stop. The files hold your users' signatures as they are, unencrypted, when a library has any. For
another place to store them, implement <xref:EmbedPDF.IStampLibraryStore>.

A stored library that can't be imported is skipped, and the others still come back. When the store
itself can't be read, because the disk or a permission fails, `RestoreAsync` throws and brings
nothing back. Catch it, so that your app still starts and offers the stamps it imports itself, and
don't call `PersistAsync` on that store until a restore succeeds. A library made or imported under an
id that the store already has would replace the stored one. The same goes for a library that was
skipped, so name it in `except`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#restore-safely)]

When `saving` is `null`, new stamps last only until the app closes, so tell the user. A library named
in `except` isn't stored at all: give the one that takes its place another id.

Create a library together with its first stamp. One that's empty when it's stored or exported comes
back with a blank stamp named `Stamp1`.

### Stamps that fill themselves in

A stamp from another PDF app can carry form fields and a script that writes the user's name and the
date. With [document JavaScript](actions.md#run-document-javascript) on, the script runs when the
stamp is placed, and the result becomes part of the picture. Without it, the fields are missing from
the placed stamp, though the library's picture shows them. `Dynamic = false` in
<xref:EmbedPDF.StampConfig> turns this off.

## Let the tool ask for a file

When the `Stamp` tool is active with nothing armed, or the `Attachment` tool, a click asks your app
for the file. `choosePath` opens your file dialog with the accepted types and returns a path, or
`null` when your user cancels:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#file-picker)]

`request.Accept` lists MIME types for a stamp and is `null` for an attachment, which takes any file.
An exception you throw cancels the placement, like `null`.

A tool can also carry its picture, for a button that always places the same stamp. `png` is the
picture's bytes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#stamp-tool)]

It needs no picker and no `Stamp` plugin.

## Attach a file to a page

`csv` is the file's bytes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#attach-file)]

The name is required, and the point is the icon's top left. Without a patch, the icon is an opaque
yellow paperclip of 24 by 24 points. `Opacity` in the patch takes 0 to 1. When the user zooms in,
[clicks can miss the icon](annotations.md#notes-and-formatted-comments). The icons are `Graph`,
`PushPin`, `Paperclip` and `Tag`, and any other icon another app wrote reads as `PushPin`. A file
over 50 MiB attaches, but `DuplicateAsync` refuses to copy it. To read it back:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#read-file)]

`File` also has the size, the MD5 sum and the dates, any of which another app may have left out. The
bytes can't be replaced: delete the annotation and attach the new file.

> [!IMPORTANT]
> The name and the type come from the document. Don't build a path from the name as it is, and don't
> open the file without asking.

A PDF can also hold files that sit on no page. [Attachments](document-structure.md#attachments) lists
both kinds together. Adding and deleting a file on a page follows the annotation permissions, though,
not the ones for attachments. Reading its bytes needs `doc.download`.

## Permissions

`CanPlaceAsync` answers whether the user may add a stamp, which takes the right to create
annotations. `CanCreateFromAnnotationsAsync` and `ReadAttachmentAsync` need `doc.download`.
Libraries belong to your app, so changing one needs no permission from any document.
