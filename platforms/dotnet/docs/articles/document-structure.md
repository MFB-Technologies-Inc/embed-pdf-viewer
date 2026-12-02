# Document structure

This page covers the parts of a document around its content: its pages, its outline, the files
attached to it, its Info metadata, and the undo history of your edits. Each is its own plugin
except the page list, which every viewer has.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>.

## Pages

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#pages)]

Each <xref:EmbedPDF.PageInfo> has the page's <xref:EmbedPDF.PageRef>, which survives page moves,
and its current `Index`. Sizes are unrotated, in PDF points. [Concepts](concepts.md#coordinates)
shows how to map them to the rotated page you display.

## Edit pages

The `PageEdit` plugin rotates, moves, deletes and extracts pages:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#page-edit)]

Every edit names pages by their refs, and a <xref:EmbedPDF.PageEditPlacement> names a neighbour
page or an end of the document, never an index, so an edit means the same thing whatever moved
before it. Read the page list again after an edit for the new order.

`ExtractAsync` returns a new PDF of the pages you name and leaves the open document as it was.

> [!NOTE]
> Deleting every page throws and keeps them all.

## Outline

The outline is the document's bookmarks, a tree you read one level at a time:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#outline)]

`ActivateAsync` follows a bookmark the way a click does.

## Attachments

Here `directory` is a folder you write the attached files to and read `data.csv` from:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#attachments)]

> [!IMPORTANT]
> An attachment's name comes from the document, so treat it like any input from outside. The
> example keeps only the file name part with `Path.GetFileName` before it writes anything.

## Metadata

The `Metadata` plugin reads and edits the document's Info dictionary: title, author, subject,
keywords and the rest of its entries.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#metadata)]

Nothing reads the fields until you ask, so a viewer that never shows them never pays for the
read. `UpdateAsync` returns once the change has reached the snapshot and the plugin's events. A
member you leave `null` in the <xref:EmbedPDF.MetadataPatch> keeps its value; to remove a field,
name it in the patch's `Clear`.

## History

The `History` plugin records the document's changes so they can be undone and redone:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DocumentStructure.cs#history)]

A <xref:EmbedPDF.HistoryChangeLabel> names the change as a localization key and the values it
interpolates, not as display text, so you build the menu item's text in your own language.

> [!TIP]
> For an undo button bound to your UI, <xref:EmbedPDF.Models.HistoryModel> follows the history and
> gives you `CanUndo` and `UndoTitle` to bind. See [Binding the models to your
> UI](binding-models.md).
