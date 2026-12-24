# Redaction

Redaction removes content from a PDF for good: the text, images and drawings under a mark are taken
out, not covered. It takes three steps. You mark what should go, apply the marks, and save a file
that no longer has it.

> [!IMPORTANT]
> Only a save with <xref:EmbedPDF.SaveMode.Rewrite> leaves the removed content out of the file. An
> incremental save appends the redaction after the original bytes, so the file still holds
> everything you removed, and anyone can cut it back to the earlier version. The two files look the
> same in a reader. When a mark covered an annotation or a form field, a rewrite isn't
> enough either: see [what to do instead](#when-a-rewrite-isnt-enough).

Install `Interaction`, `Annotation` and `Redaction` together, and `Search` or `Selection` for the
calls that need them. Here `path` is the PDF and `redactedPath` where the redacted one goes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#redact)]

The example throws when nothing matched. A search that finds nothing isn't an error to the viewer,
and applying no marks isn't either, so without that check the file would be saved with everything
still in it.

A [signed document refuses the rewrite](#signed-documents), so check for signatures before you
start.

## Mark what to remove

A mark is an annotation. It removes nothing yet: the text under it can still be read and copied,
the user can move, resize, delete or undo it, and it's saved with the PDF and shows in other apps.
A file saved with marks nobody applied still has all its content, whatever the save mode.

The examples from here on take `redaction`, the document's <xref:EmbedPDF.RedactionCapability>, and
`page`, the <xref:EmbedPDF.PageRef> of a page:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#mark)]

`MarkSelectionAsync` needs the `Selection` plugin and `MarkMatchesAsync` the `Search` plugin, or
they throw `unsupported`. After selecting from code, check that `MarkSelectionAsync` returned a mark
for each page you meant: it makes none, with no error, on a page whose text [wasn't loaded
first](text.md#select-text). `MarkMatchesAsync` runs the query as the document's search, so it
replaces the one the user had. Cancelling it keeps the marks made so far.

> [!IMPORTANT]
> A search finds only text the PDF has as text. A scanned page without a text layer has none, a word
> can be drawn as a picture, and an account number can be written with different spacing. Look at the
> pages before you rely on a search to find everything.

To let the user mark by hand, activate the redact tool. It exists only with the `Selection` plugin
installed, and without it `ActivateToolAsync` throws `not-found`. It marks text the user drags over,
and an area anywhere else, once your view sends it
[pointer input](viewing.md#pointer-touch-and-wheel):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#tool)]

## Review the marks

<xref:EmbedPDF.RedactionCapability.GetPendingAsync*> lists the marks, on every page or on one,
including those another app left in the file. Here `keep` is your reviewer's decision about a mark:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#review)]

A mark's `PageIndex` counts from 0. `UnmarkAsync` skips a ref that isn't a mark and lists it under
`Skipped`. <xref:EmbedPDF.RedactionCapability.ClearPendingAsync*> removes every mark. Each mark made
or removed is an undo step of its own, and the history keeps 100, so a search with many matches
pushes earlier edits out of the undo. Take such marks back with `ClearPendingAsync`, not with undo.

## Choose what's left in its place

A redacted area is filled with black. The fill and the label's look are settings, and the label's
text belongs to each mark. Here `mark` is a mark's <xref:EmbedPDF.AnnotationRef>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#look)]

| Setting | What it is | Default |
|---|---|---|
| `Fill` | The color of the area | `#000000` |
| `OverlayText.Color` | The label's color | `#ffffff` |
| `OverlayText.FontFamily` | The label's font | `helvetica` |
| `OverlayText.FontSize` | Its size in points; 0 fits it to the area | 0 |

The settings are for every document in the viewer, and a change reaches only the marks made after
it. Pass the same <xref:EmbedPDF.RedactionConfig> as `PdfViewerOptions.Redaction` to start with
them. In a <xref:EmbedPDF.RedactionLabelPatch>, `Repeat` fills the area with the label over and
over, and `ClearOverlayText` removes it.

`FontFamily` takes the [14 standard fonts](drawing-tools.md#fonts), in lowercase as listed there, and
the colors only the form `#rrggbb`. A wrong value isn't refused when you set it: every mark made
after it throws `invalid-input`, in every document.

> [!IMPORTANT]
> The fonts cover Western European text. A label in another script, such as Cyrillic or Chinese,
> throws nothing and doesn't draw as letters, and an applied label can't be changed. Try your labels
> on a copy first.

## Apply the marks

> [!IMPORTANT]
> Applying can't be undone. It also ends undo for every change made before it.

Other annotations and form fields that overlap a mark, even in part, are removed too, because they
could show what was there. <xref:EmbedPDF.RedactionCapability.EstimateCollateralAsync*> says how
many annotations before you apply. It doesn't count form fields, or popups outside the mark. Here
`confirm` asks the user:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#apply)]

`ApplyAllAsync` applies every mark in the document, including marks another app or another person
left there. <xref:EmbedPDF.RedactionCapability.ApplyPagesAsync*> applies the ones on some pages, and
<xref:EmbedPDF.RedactionCapability.ApplyAsync*> the ones you name.

An apply is all or nothing. When a page fails, no page changes and the call throws. The
<xref:EmbedPDF.RedactionApplyResult> has a <xref:EmbedPDF.RedactionPageStatus> for each page,
`Applied` or `Unchanged` for a page without marks, and how many other annotations went. The result
is the number to trust, since the estimate leaves out form fields and some popups.

> [!NOTE]
> A cancelled apply may still have happened. Cancelling stops your wait at once, while the engine
> may be past the point where it can stop. Look at `GetPendingAsync` or the `Applied` event before
> you tell the user that nothing changed.

### What is removed and what isn't

| Under a mark | What happens |
|---|---|
| Text | The characters are deleted, so nobody can search, select or copy them. Text beside the mark stays. |
| Images | The pixels inside the mark are erased. |
| Lines, shapes and fills | The parts inside the mark are cut away. |
| Annotations and form fields | Removed whole when they overlap the mark, with their popups. A form field with a box elsewhere stays, with its value. The saved file [can still hold them](#when-a-rewrite-isnt-enough). |

> [!IMPORTANT]
> `MarkPageAsync` marks the part of the page people see. A cropped page can have text and pictures
> outside it, which stay in the file, and a search still finds such text. To take those too, use
> `MarkAreaAsync` with an area larger than any page: `new PdfRect(-20000, -20000, 40000, 40000)`.

Redaction works on what a page shows. The same name can also be in the document's title and other
metadata, in the outline, in an attached file or in a form field elsewhere, and a mark doesn't reach
any of those. Check them with the [metadata, outline and attachment](document-structure.md) plugins.

> [!IMPORTANT]
> Some text no call in the viewer shows, removes or finds. In a tagged PDF, a tag can have a title, a
> table summary, properties or an ID that repeats the text you removed. Named destinations, page
> label prefixes, page templates, layers, measuring areas, scripts, article threads, alternative
> text and the private data of other apps have text of their own too. A rewrite keeps all of it. If
> any of that could hold what you removed, share [pictures](#when-a-rewrite-isnt-enough).
>
> An extract leaves out what belongs to the document, such as its tags, named destinations and
> scripts. What belongs to a page or to a drawing on it can stay, also on a page you redacted: private
> data and metadata of other apps, alternative text, the page's own scripts, and the names of layers
> and measuring areas. The titles of article threads stay too.

## Save the redacted file

Save with `SaveMode.Rewrite` and give people that file. A rewrite holds the document as it is now
and none of its earlier versions. These don't:

- `SaveMode.Incremental` keeps the original bytes at the start of the file, removed content included.
- <xref:EmbedPDF.PdfViewer.SaveLayerAsync*> returns only the edits, and restoring them needs the
  original PDF.

Nothing changes the file, stream or URL you opened, or any copy of it. The source still has
everything until you replace or delete it, and so do your backups. If the viewer runs on the user's
own device, the user already had the content.

To check a redacted file, open the saved bytes in a new document and search it for what you removed.
Open the bytes you're about to hand out, not the document you still have open: that one looks right
after either kind of save. The search covers the text of the pages only, not the values of form
fields or what comments and links say.

### When a rewrite isn't enough

> [!WARNING]
> In this version, something you removed can stay in a rewritten file, with all its text, when
> anything else in the file still refers to it. It's gone from the pages and from every list, and no
> error tells you. That goes for redacted and deleted annotations of any kind, form fields, deleted
> pages and attached files. The text, images and drawings of a page you keep don't have this problem,
> but [a tag can repeat them](#what-is-removed-and-what-isnt).

You can't see from the viewer whether something refers to it. A tagged PDF refers to its
annotations and fields, a form to its calculated fields, a bookmark or a link to its page, and a
PDF/A-3 or e-invoice file to its attachments. An XFA form also keeps a second copy of every value,
which a rewrite leaves in.

When a mark covers an annotation or a form field, or you deleted something that mustn't be read
again, there are two ways out:

- Pictures. [Render the pages](rendering.md) after you apply, and share those. This is the only
  output that can't hold anything but what the page shows. The cost is that it has no text to search
  or copy and no form.
- An extract, a new PDF of the pages. It leaves out the outline, the XFA copy and nearly everything
  else outside the pages, but it takes along whatever the pages it has still refer to. That can be a
  field or an annotation you removed, or one on a page you left out. It also shows every layer of
  those pages, including text that nobody saw in the viewer because its layer is off.

For an extract:

1. Before you apply, delete what would bring something along, on every page you keep:
   - Annotations under a mark that have replies or are in a [group](annotations.md#delete).
     `DeleteAsync` on the one the others hang off removes them all.
   - Form fields under a mark that have more than one box, with
     <xref:EmbedPDF.FormCapability.DeleteAsync*>. Applying removes only the box under the mark, and
     the field keeps its value.
   - Buttons and links with an [action](actions.md) that resets, submits or hides fields, and in a
     tagged PDF every link to a place in the document.
   - Signature fields. In files other programs signed, one can bring the whole original document
     along.
2. Apply the marks.
3. Extract the pages with the `PageEdit` plugin:

   [!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#extract)]

4. Open the extract and look at every page before you hand it out. If a hidden layer now shows, use
   pictures instead.

> [!IMPORTANT]
> The steps cover the cases we know of, not every PDF. An action that runs when a page opens and a
> file listed on a page itself can bring something along too, and so can [hidden text that belongs
> to a page](#what-is-removed-and-what-isnt). No call here removes any of them. For a file from
> another program that must be clean, use pictures.

The extract is another document. It keeps the title and the form fields on its pages, but not the
rest of the metadata, the outline or the document's list of attached files.

## Signed documents

A signature covers the exact bytes of the file, so a signed document refuses `SaveMode.Rewrite` with
`permission-denied`. What that means for redaction depends on the signature:

| Document | Marking and applying | Clean file |
|---|---|---|
| Not signed | Allowed | `SaveMode.Rewrite`, or [pictures or an extract](#when-a-rewrite-isnt-enough) when a mark covered an annotation or a field |
| Signed with an approval signature, also one that locks fields only | Allowed | None from a save. The rewrite is refused, and the incremental save still holds the removed content. |
| Certified, or a [lock with a `Permission`](signature-workflows.md#lock-fields) on the first signature | `CanApplyAsync` is `false`, but the apply still goes through: [ask first](#permissions). Marking is refused at levels 1 and 2. At level 3 it's allowed, and the mark alone breaks the certification | None |

> [!IMPORTANT]
> The middle row is the dangerous one. The redaction works, the document on screen looks right, and
> the only save that succeeds leaks what you removed. It breaks the signature too: a validator
> reports a change it doesn't allow.

So check before you mark. This needs the `Signature` and `Form` plugins, and `document` is the open
document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#signed)]

The best fix is order: redact, rewrite, and sign the result. When the document is already signed,
redact the unsigned original if you have it, and have the new file signed again.

Without that original, share [pictures or an extract](#when-a-rewrite-isnt-enough). Follow the steps
there, and delete the signature fields before you apply: a signature another program made can carry
the whole original document into the extract, removed content included. The extract is unsigned.
Search it for what you removed before you hand it out.

That works for an approval signature. A certification refuses to delete the signature field and other
form fields, and a signature's lock refuses it for the fields it locks. When the steps ask you to
delete one of those, share pictures. If marking is refused too, as at levels 1 and 2, cover the area
on the picture yourself.

## Follow redactions

Here `stop` is a token you cancel when you no longer want events:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#events)]

`Applied` comes after every apply that had marks to work on, and `PendingChanged` when marks are
made, changed or removed. <xref:EmbedPDF.RedactionCapability.IsApplyingAsync*> says whether an apply
is running, and <xref:EmbedPDF.RedactionCapability.GetLastResultAsync*> returns the result of the
last one. An apply that finds no marks raises nothing and leaves that result as it was. A save waits
for a running apply. The count of pending marks can lag an apply for a moment, so refresh a badge
from the events rather than right after the call.

An apply [pauses annotation sync](sync.md#what-pauses-the-exchange), so the redacted file has to be
saved, shared and opened as a new one. While server-ordered edits wait for an answer, it throws
`pending-submissions`.

## Permissions

| Action | Permission | Check |
|---|---|---|
| Mark | `annotations:create` | `CanMarkAsync` |
| Remove a mark | `annotations:delete`, for that mark | `CanUnmarkAsync` |
| Change a label | `annotations:update`, for that mark | `CanUpdateLabelAsync` |
| Apply | `doc.redact`, `doc.pages.modify` and `doc.annotate.modify` | `CanApplyAsync` |

A reviewer without `doc.redact` can prepare marks for somebody else to apply.
[Permissions](permissions.md) explains scopes.

> [!IMPORTANT]
> The apply calls don't check these permissions themselves yet. `ApplyAsync`, `ApplyPagesAsync` and
> `ApplyAllAsync` remove content even when `CanApplyAsync` is `false`, so
> [ask it before every apply](permissions.md#applying-redactions-isnt-checked).
