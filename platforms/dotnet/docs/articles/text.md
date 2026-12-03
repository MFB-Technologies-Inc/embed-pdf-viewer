# Text

Two plugins work with a document's text. `Search` finds it and keeps a find bar's state, and
`Selection` selects it and reads it back. Install `Interaction` beside `Selection`.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>.

## Search

<xref:EmbedPDF.SearchCapability.SearchAsync*> runs a search and keeps its hits, so you can step
through them the way a find bar does:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#search)]

Each <xref:EmbedPDF.SearchHit> has its page and its bounds in page space, ready to draw over a
render. The search is the document's one current search: a new `SearchAsync` replaces the last
one's hits, and <xref:EmbedPDF.SearchCapability.GetActiveHitAsync*> is the hit the find bar is on.

When you want every match without touching that state, for an index or an export, use
<xref:EmbedPDF.SearchCapability.FindAllAsync*>. Here `search` is the capability from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#find-all)]

> [!NOTE]
> A hit's `Snippet`, the text around the match, needs the `doc.text.copy` permission. By default a
> document that forbids copying gives you hits without snippets. Pass `ContentInclusion.Always`
> and the same document throws `permission-denied` instead.

## Select text

Here `page` is the <xref:EmbedPDF.PageRef> of the page your user pointed at, and the point is in
page space:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#selection)]

`GetRectsAsync` gives you the selection's rectangles on one page, in page space, to highlight.
Read the selected text with `ReadTextAsync`.

A search hit selects as a text range. Here `search` and `selection` are the two capabilities for
the same document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Text.cs#select-hit)]

> [!TIP]
> For a find bar bound to your UI, <xref:EmbedPDF.Models.SearchModel> wraps the search capability
> with the text, the summary ("3 of 12") and the commands a view binds to. See
> [Binding the models to your UI](binding-models.md).
