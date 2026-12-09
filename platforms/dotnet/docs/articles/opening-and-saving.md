# Opening and saving

The viewer opens a PDF from a file, a stream, bytes or a URL, and gives it back to you as bytes
when you save. It never writes a file on its own: where the saved bytes go is up to you.

The examples on this page take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, a
<xref:EmbedPDF.DocumentInfo> one of the opens returned.

## Open a document

Here `path` is a file, `stream` a stream you own and `bytes` a PDF already in memory:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#open)]

Each open makes a tab in the viewer and returns its <xref:EmbedPDF.DocumentInfo>. A new tab
becomes the active document unless you set `Activate = false`. Set `Name` in the options to name the tab.
When you omit it, `OpenFileAsync` uses the file name.

The stream stays open after the call: the viewer reads it to its end and leaves disposal to you.
When the file or stream can't be read, you get the reader's own exception, such as a
`FileNotFoundException` or an `IOException`, not a <xref:EmbedPDF.PdfException>. It's your file
that failed, not the engine.

> [!NOTE]
> Bytes that aren't a PDF throw a <xref:EmbedPDF.PdfException> with the code `operation-failed`,
> and the open still leaves a tab behind. Its <xref:EmbedPDF.DocumentInfo.Status> is `Failed` and
> its `Error` says why. You'll find it in <xref:EmbedPDF.PdfViewer.GetDocumentsAsync*>, and
> <xref:EmbedPDF.PdfViewer.CloseAsync*> removes it.

## Open from a URL

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#open-url)]

The viewer downloads the document through <xref:EmbedPDF.PdfViewerOptions.DocumentFetcher>. The
default, <xref:EmbedPDF.HttpClientDocumentFetcher>, sends a `GET` through an `HttpClient` and also
reads `file:` URLs. Give it your own `HttpClient`, or implement <xref:EmbedPDF.IDocumentFetcher>,
when you need control of the request. The tab's status is `Loading` while the bytes arrive.

Cancelling the token closes the loading tab and cancels the download. An HTTP failure or a
response that isn't a PDF leaves a failed tab and throws a <xref:EmbedPDF.PdfException>; a `404`,
for example, throws `not-found`. <xref:EmbedPDF.PdfViewer.RetryAsync*> fetches the failed tab
again in the same position. Use the document `RetryAsync` returns: the engine may give the tab
a new id.

## Open a password-protected document

A wrong password, or none, doesn't fail the open. The document opens with the status `Locked`,
and you unlock it once you have the password. Here `bytes` is the PDF and `password` what your
user typed:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#password)]

When you know the password before you open, pass it with the options instead:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#password-up-front)]

## Save

`SaveAsync` returns the whole document as PDF bytes. Here `path` is where you want them:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#save)]

Pick the <xref:EmbedPDF.SaveMode> by what the document carries. `Incremental` appends your edits
after the original bytes, so every existing signature stays valid; the file grows with each save.
`Rewrite` writes a smaller file without the revision history, and a signed document refuses it.

> [!IMPORTANT]
> Saving needs the `doc.download` permission in the document's scope. A scope without it throws
> `permission-denied`; ask <xref:EmbedPDF.PdfViewer.CanDownloadAsync*> first if you show a save
> button. [Concepts](concepts.md#permissions) explains scopes.

<xref:EmbedPDF.PdfViewer.SaveLayerAsync*> is the other way out: an artifact that holds only your
edits. <xref:EmbedPDF.PdfViewer.OpenLayerAsync*> restores it over the exact original PDF it was
made from, so store the two together. It's smaller than a full save when you keep the original
anyway. The cost is that the artifact is useless without that original.

Nothing saves on its own, and the viewer never writes back to the file, stream or URL a document
came from: edits you don't save are gone when the document closes. Both calls return a `byte[]`,
and your app sends it to wherever the document lives, on disk or on your server.

## Close

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/OpeningAndSaving.cs#close)]

Closing a document ends its event streams and makes the capabilities you took for it stop
working. Closing every document leaves the viewer running, ready for the next open. Disposing the
viewer closes everything and shuts the engine down.
