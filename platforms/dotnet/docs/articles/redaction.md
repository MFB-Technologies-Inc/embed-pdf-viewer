# Redaction

Redaction takes content off the pages of a PDF for good: the text, images and drawings under a mark
are deleted, not covered. It takes three steps. You mark what should go, apply the marks, and save a
new file.

> [!IMPORTANT]
> Save with <xref:EmbedPDF.SaveMode.Rewrite>. An incremental save appends the redaction after the
> original bytes, so the file still holds everything you removed, and anyone can cut it back to the
> earlier version. The two files look the same in a reader. Even a rewrite can keep something you
> removed, such as a picture that another page lists too. When nobody may read it again, share
> [pictures of the pages](#when-a-rewrite-isnt-enough) instead.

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
A file saved with marks nobody applied still has all its content, whatever the save mode. Until you
apply it, a mark is a thin outline, and its fill and label don't show. Some PDF apps preview them
under the pointer. The .NET packages don't, so draw the fill over the mark's `Bounds` yourself if
reviewers need it.

The examples from here on take `redaction`, the document's <xref:EmbedPDF.RedactionCapability>, and
`page`, the <xref:EmbedPDF.PageRef> of a page:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#mark)]

`MarkSelectionAsync` needs the `Selection` plugin and `MarkMatchesAsync` the `Search` plugin, or
they throw `unsupported`. After selecting from code, check with `GetPendingAsync` that each page
you meant has a mark: `MarkSelectionAsync` makes none, with no error, on a page whose text [wasn't
loaded first](text.md#select-text), and past 64 pages it returns only some of the marks it made.
`MarkMatchesAsync` runs the query as the document's search, so it replaces the one the user had.
Cancelling it keeps the marks made so far, and when another search starts meanwhile, it can return
few marks or none, with no error.

Offer "Redact the selection" only while `SelectionCapability.HasSelectionAsync` is `true`: marking
clears the selection. "Redact this page" takes the page from `StageCapability.GetCurrentPageAsync`.

> [!IMPORTANT]
> A search finds only text the PDF has as text. A scanned page without a text layer has none, a word
> can be drawn as a picture, and an account number can be written with different spacing. Look at the
> pages before you rely on a search to find everything.

To let the user mark by hand, activate the redact tool. It exists only with the `Selection` plugin
installed, and without it `ActivateToolAsync` throws `not-found`. It marks text the user drags over,
and an area anywhere else, once your view sends it
[pointer input](viewing.md#pointer-touch-and-wheel):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#tool)]

### Make a mark of your own

`MarkMatchesAsync` marks every match, and the calls above give each mark the look in the settings. A
mark is a `redact` annotation, so you can also create one yourself. Here `search` is the document's
<xref:EmbedPDF.SearchCapability>, `annotations` its <xref:EmbedPDF.AnnotationCapability>, `isTheOne`
your choice among the matches, and `mark` the <xref:EmbedPDF.AnnotationRef> of a mark:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#own-marks)]

With `QuadPoints` you leave `Rect` out, and the quads decide what's removed. For an area, give a
`Rect` and no `QuadPoints`.

A <xref:EmbedPDF.RedactionAnnotationPatch> restyles one mark with the members a draft has:
`FontFamily`, `FontSize`, `FontColor` and `TextAlign`, which is `Left` unless you set it and
refuses `Justify` with `invalid-input`. A draft takes nothing from the settings: its label is 12
points unless you set `FontSize`. `Color` isn't the fill but the outline, shown only until you
apply: `#e44234` on marks from the tool and the `Mark` calls, and `#ff0000` on a draft that names
none. The settings can't say "no fill", so to leave an area blank, set both members to null as the
sample does.

## Review the marks

<xref:EmbedPDF.RedactionCapability.GetPendingAsync*> lists the marks, on every page or on one,
including those another app left in the file. They load with the annotations, after the document
opens. Until then the list is empty, but `ApplyAllAsync` applies them all, so wait before you list
or count them. Here `annotations` is the document's <xref:EmbedPDF.AnnotationCapability>, and `keep`
your reviewer's decision about a mark:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#review)]

With the `Stage` plugin, a click on a row of your list can bring its mark into view:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#reveal)]

`GetPendingItemAsync` returns the mark behind an annotation ref, or `null` when that isn't waiting
to be applied. `GetPendingCountAsync` counts the marks, on every page or on the one you pass. Show
that count on an Apply button, and "Remove all" only while it's above 0. The sample turns Apply off
without marks, and when `CanApplyAsync` says no. No event says that an apply has started, so turn
the button off yourself when it's pressed. Here `showApply` updates your button, and `stop` is a
token you cancel when the button goes away:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#apply-button)]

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
| `OverlayText.FontSize` | Its size in points; 0 fits it to the area, or draws a label that repeats at 12 | 0 |

The settings are for every document in the viewer, and a change reaches only the marks made after
it. Pass the same <xref:EmbedPDF.RedactionConfig> as `PdfViewerOptions.Redaction` to start with
them. In a <xref:EmbedPDF.RedactionLabelPatch>, `Repeat` fills the area with the label over and
over, and `ClearOverlayText` removes it. To edit a label in a form, fill the form from the
`OverlayText` and `Repeat` of the <xref:EmbedPDF.RedactionMark>, and send an emptied text box as
`ClearOverlayText = true`.

A mark from another app keeps the look it came with. If it brings a finished drawing, that is what
stays in its place, unless you set a label or `Repeat` on it: the label then replaces the drawing, and
`Repeat` without a label leaves the spot empty. Otherwise its own fill and label are used, and with
neither, the content goes and nothing marks the spot.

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
many annotations before you apply. Pass it the marks when you apply only some. `Refs` in its result
names the annotations, so you can show them. The count leaves out form fields, and popups outside
the mark. Here `confirm` asks the user:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#apply)]

`ApplyAllAsync` applies every mark in the document, including marks another app or another person
left there. <xref:EmbedPDF.RedactionCapability.ApplyPagesAsync*> applies the ones on some pages,
and <xref:EmbedPDF.RedactionCapability.ApplyAsync*> the ones you name. It skips a ref that isn't a
waiting mark without telling you, and throws `not-found` when none of them is one.

An apply is all or nothing. When a page fails, no page changes and the call throws. The
<xref:EmbedPDF.RedactionApplyResult> has a <xref:EmbedPDF.RedactionPageStatus> for each page,
`Applied` or `Unchanged` for a page without marks, and how many other annotations went. The result
is the number to trust, since the estimate leaves out form fields and some popups.

> [!NOTE]
> A cancelled apply may still have happened, because the engine may be past the point where it can
> stop. Look at `GetPendingAsync` or the `Applied` event before you tell the user that nothing
> changed.

### What is removed and what isn't

This is what happens to the page. The saved file [can still hold some of
it](#when-a-rewrite-isnt-enough).

| Under a mark | What happens |
|---|---|
| Text | The characters are deleted. Text beside the mark stays. |
| Images | The pixels inside the mark are erased. For a slanted mark, as over turned text, that's the upright box around it. |
| Lines, shapes and fills | The parts inside the mark are cut away. |
| Annotations and form fields | Removed whole when they overlap the mark, with their popups. For a mark over several lines of text, each line counts, not the box around them all. A form field with a box elsewhere stays, with its value. |
| Content that several pages share, such as a letterhead | Removed from the marked page only. Mark it on the others too. |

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

## Save the redacted file

Save with `SaveMode.Rewrite`. It writes the document as it is now, without the file's earlier
versions. These two aren't for sharing:

- `SaveMode.Incremental` keeps the original bytes at the start of the file, removed content included.
- <xref:EmbedPDF.PdfViewer.SaveLayerAsync*> returns only the edits, and restoring them needs the
  original PDF.

Nothing changes the file, stream or URL you opened, or any copy of it. The source still has
everything until you replace or delete it, and so do your backups. If the viewer runs on the user's
own device, the user already had the content. So when somebody may see only the redacted version,
redact before the file reaches them: run the viewer on your server, and send them the rewritten
file. That file [can still hold something you removed](#when-a-rewrite-isnt-enough), and pictures
of the pages can't.

To check a redacted file, open the saved bytes in a new document and search it for what you removed.
Open the bytes you're about to hand out, not the document you still have open: that one looks right
after either kind of save. The search covers the text of the pages only. It can't see the values of
form fields, what comments and links say, or anything the file still holds that no page shows.

### When a rewrite isn't enough

> [!WARNING]
> In this version, something you removed can stay in a rewritten file, for anyone who takes the file
> apart. No error tells you, and the pages don't show it.

These can stay:

- A picture, a drawing, a pattern, a soft mask or replacement text that anything else in the file
  lists too, such as another page, the list all pages share, or a tag, even if no page shows it. The
  same goes for those of a deleted page.
- The covered part of a pattern or of content behind a soft mask, when the mark covers only some of
  it.
- The hidden text of a scan, when its font has no outlines.
- An annotation or a form field with no width or height.
- Any annotation, form field, page or attached file you deleted or redacted, when something else in
  the file still refers to it. A tagged PDF refers to its pages, annotations and fields, a form to
  its calculated fields, a bookmark or a link to its page, and a PDF/A-3 or e-invoice file to its
  attachments.
- The second copy an XFA form keeps of every value.
- [Tags and other text](#what-is-removed-and-what-isnt) that repeat what you removed.

When nobody may read again what you removed, [render the pages](rendering.md) after you apply, look
at the pictures, and share those. A picture holds only what the page shows. The cost is that it has
no text to search or copy and no form.

[Extracting the pages](document-structure.md#extract-pages) isn't a way out. The new PDF can take
along the same pictures, drawings, fields and annotations, and it shows layers that were hidden.

## Signed documents

A signature covers the exact bytes of the file, so a signed document refuses `SaveMode.Rewrite` with
`permission-denied`. What that means for redaction depends on the signature:

| Document | Marking and applying | What to share |
|---|---|---|
| Not signed | Allowed | A `SaveMode.Rewrite` save, or [pictures](#when-a-rewrite-isnt-enough) |
| Signed with an approval signature, also one that locks fields only | Allowed | Pictures. The rewrite is refused, and the incremental save still holds the removed content. |
| Certified, or limited by a [lock's `Permission`](signature-workflows.md#lock-fields) | `CanApplyAsync` is `false`, but the apply still goes through: [ask first](#permissions). Marking is refused at levels 1 and 2. At level 3 it's allowed, and the mark alone breaks the certification | Pictures |

> [!IMPORTANT]
> The middle row is the dangerous one. The redaction works, the document on screen looks right, and
> the only save that succeeds leaks what you removed. It breaks the signature too: a validator
> reports a change it doesn't allow.

So check before you mark. This needs the `Signature` and `Form` plugins, and `document` is the open
document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#signed)]

The best fix is order: redact, rewrite, and sign the result. When the document is already signed,
redact the unsigned original if you have it, and have the new file signed again.

Without that original, apply the marks and share [pictures of the
pages](#when-a-rewrite-isnt-enough). If marking or applying is refused, render the page first and
cover the area on the picture yourself.

## Follow redactions

Here `stop` is a token you cancel when you no longer want events:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Redaction.cs#events)]

`Applied` comes after every apply that had marks to work on, and `PendingChanged` when marks are
made, changed or removed. <xref:EmbedPDF.RedactionCapability.IsApplyingAsync*> says whether an apply
is running, and <xref:EmbedPDF.RedactionCapability.GetLastResultAsync*> returns the result of the
last one. An apply that finds no marks raises nothing and leaves that result as it was. A save waits
for a running apply. The count of pending marks can lag an apply for a moment, so refresh a badge
from the events rather than right after the call. A change of the settings raises no event: read
`GetSettingsAsync` again after your own.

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
