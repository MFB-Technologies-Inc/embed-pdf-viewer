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

A page of an open document works as a picture too, extracted as a PDF of its own. `source` is that
document and `from` the page. This takes the `PageEdit` plugin and `doc.download`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#page-as-stamp)]

To let your user click where a picture goes, call `ArmStampAsync` on the drafts with the same
`source` and width. It activates the `Stamp` tool without asking for a file, and each click places
one. `HasArmedStampAsync` is for showing your button as pressed. `DisarmStampAsync` puts the stamp
away and goes back to the tool that was active before. Switching to another tool puts it away too.

`Name` is any text, a standard stamp name such as `Approved` or your own. It's there for lists and for
other apps, and doesn't choose a picture.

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
> No stamps ship with the packages. Bring a PDF of your own or make the stamps from code. The npm
> package `@embedpdf/default-stamps` has a ready-made set, with `Approved`, `Draft`, `Confidential`
> and others: one library PDF each for `en`, `de`, `nl`, `fr`, `es`, `zh-CN`, `sv` and `ja`, at
> `nl/stamps.pdf` for example. The names are the same in every language and only the labels differ, so
> import the one closest to `CultureInfo.CurrentUICulture`.

Importing the same file again adds a second library. If you [keep libraries between
sessions](#keep-libraries-between-sessions), import only when the restore brought none back.

`StampImportOptions` can also set the library's `Id`, so that your app can name a stamp in it, and
its `LibraryKind`, whatever the file says. An `Id` that's taken isn't used: the call returns a new
one. So delete the old library before you import a new version under the same id. `CanImportAsync`
says whether to show an Import button.

Your picker shows a button for each asset. Here `stamps` is the capability and `asset` one of its
<xref:EmbedPDF.StampAsset> values:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#picker)]

Show the asset's `Label`, which can be translated. Its `Name` is the lasting one: `UpdateAssetAsync`
changes only the label, and a placed stamp gets the name, so you can find every `Approved` in a
document later.

The stamp stays armed after a click, so your user can place it again. `DisarmAsync` goes back to the
tool that was active before, and switching to another tool puts the stamp away too. Escape doesn't:
call `DisarmAsync` yourself when it's pressed. The packages [draw no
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

Without a `Name` in the input, the stamp gets one in the form Acrobat gives its own, so it stays the
same stamp when Acrobat opens the library.

`Kind` on a library keeps signatures apart from stamps;
[Keep a person's signature](signature-workflows.md#keep-a-persons-signature) uses that. It's `stamps`
unless you say otherwise, and it can be a word of your own. List by kind so that signatures stay out
of a stamp picker:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#library-kinds)]

### Make a library file

Any tool that writes PDFs can make a library. The document's title is the library's name and each page
is one stamp. Name the pages in the PDF's `/Names /Pages` tree as `identifier=label`, such as
`Approved=Goedgekeurd`: the first part becomes the asset's `Name`, and the rest its `Label` and the
subject of the stamps placed from it. An empty identifier, or the same one twice, makes the import
throw `invalid-input`. In a PDF without page names, the stamps are called `Stamp1`, `Stamp2` and so on.
A library you exported and Acrobat's stamp files have the names already.

### Rename, move and delete

`library` and `archive` are the ids of two libraries, and `asset` is a stamp in the first:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#manage-library)]

A moved stamp gets a new id, so drop the one you had. None of this touches stamps already placed on a
page.

### Make a stamp from annotations

`refs` are annotations on one page, for example what your user selected:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#from-annotations)]

`drawing` is a one-page PDF of what they look like, which is also the way to export an annotation's
picture. This needs `doc.download`, because it copies content out of the document. The page is as large
as the box around the annotations. The call takes all of them or none: with one that's hidden, is on
another page or has no drawing, such as a popup, it throws `invalid-input`.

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

Don't store a library that ships with your app, or an update never shows. Import it at each start under
an id you choose and leave that id out of what's stored. `shipped` is the bytes of the PDF:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#ship-library)]

If an earlier version of your app stored that library, call `DeleteLibraryAsync` with the id after the
restore, or the import gets another id. Leave Rename and Delete out of your panel for it: no library
is read-only, and the next start undoes both.

Create a library together with its first stamp. One that's empty when it's stored or exported comes
back with a blank stamp named `Stamp1`.

### Stamps that fill themselves in

A stamp from another PDF app can carry form fields and a script that writes the user's name and the
date. With [document JavaScript](actions.md#run-document-javascript) on, the script runs when the
stamp is placed, and the result becomes part of the picture. The stamp in the library doesn't change.
The name is the `DisplayName` of the viewer's [`Identity`](annotations.md#author), or its `UserId`, and
stays empty without one. With JavaScript off, the fields are missing from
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
bytes can't be replaced: delete the annotation and attach the new file. The name, the type and the
description can be, as JSON on the capability:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Stamps.cs#rename-file)]

Send all you want to keep. A type or a description you leave out is removed, and without the name the
call throws `invalid-input`.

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
