# Annotations

The `Annotation` plugin reads, creates, changes and deletes a document's annotations. Install
`Interaction` beside it.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>. `page` is the <xref:EmbedPDF.PageRef> of a page in it, from
<xref:EmbedPDF.PdfViewer.GetPagesAsync*>.

## Create

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#create)]

Each subtype has a typed draft, such as <xref:EmbedPDF.SquareAnnotationDraft> or
<xref:EmbedPDF.NoteAnnotationDraft>, whose required geometry is its constructor and whose styling
is optional. `CreateAsync` returns the new annotation's <xref:EmbedPDF.AnnotationRef> once the
engine has confirmed it. A value the engine refuses throws `invalid-input` and names the field.

`WhenSyncedAsync` waits until the plugin has read the document's existing annotations. Call it
before you list or change annotations right after an open.

A search hit turns into a highlight through its bounds. Here `annotations` is the capability from
above and `hit` a <xref:EmbedPDF.SearchHit> from [a search](text.md):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#highlight-hit)]

> [!NOTE]
> The typed drafts and patches cover the fields most apps set. For a subtype or field they leave
> out, such as a popup or a widget, `CreateAsync` and `UpdateAsync` also take the engine's own
> field bag as JSON.

## List

Here `annotations` is the capability and `page` the page to read:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#list)]

Each <xref:EmbedPDF.AnnotationInfo> carries the subtype, the rectangle in page space and the
subtype's own fields. Leave the filter out to list every annotation in the document.

## Change and delete

Here `square` is the <xref:EmbedPDF.AnnotationRef> `CreateAsync` returned:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#update)]

A patch changes only the members you set and leaves the rest alone. Removing a value isn't the
same as leaving it alone, so a member the engine can set to nothing is a
<xref:EmbedPDF.JsonNullable`1>, with three states. Leave it `null` to keep the current value, set
`JsonNullable<T>.Null` to remove the value, or assign a value, which converts implicitly. A patch
of another subtype's fields throws `invalid-input`.

Before you offer an edit, ask `CanCreateAsync`, `CanUpdateAsync` or `CanDeleteAsync` whether
this document's session may make it.

## Follow changes

The plugin reports every annotation created, changed or deleted, by anyone, on its event stream.
Here `stop` is a token you cancel when you no longer want events:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#events)]

> [!IMPORTANT]
> The plugin can show a change before the engine has written it to the document. When that write
> fails, the failure arrives as <xref:EmbedPDF.AnnotationEvent.WriteFailed>, not as an exception
> from your call, so watch the stream if your app relies on every edit landing.

## Tools, selection and comments

<xref:EmbedPDF.AnnotationCapability> also hands out sub-capabilities for what an annotation UI
needs beyond records: `GetTools()` for the authoring tools and their defaults, `GetSelection()`
to select, group, rotate and restyle annotations, `GetDrafts()` for drafts in progress and
stamps, and `GetThreads()` for comment threads and links. Pointer editing reaches the active tool
through <xref:EmbedPDF.InteractionCapability>.

After its document closes, every call on the capability throws `instance-closed`.

## Erasing ink

`ToolId.InkEraser` erases the part of an ink stroke it passes over, highlighter strokes included.
A stroke it cuts stays in the same annotation as the pieces left; an annotation with nothing left
is deleted. Its width is its `strokeWidth` default, in page points: 16 unless you change it with
`UpdateDefaultsAsync` on `GetTools()` for `ToolId.InkEraser`. One gesture is one undo step,
however many annotations it changes. A .NET reader has no draft overlay, so it shows nothing while
the eraser moves and shows the cut once the page redraws.
