# Annotations

An annotation is a standard PDF mark on top of a page, such as a highlight, a shape, a note or a
stamp. It's kept apart from the page's own content, so you can change or remove it later. The engine
draws each one and stores the drawing with it, so other PDF apps such as Acrobat show the same.
`SaveAsync` writes annotations into the PDF. Without a save, they're gone when the document closes.

The `Annotation` plugin reads, creates, changes and deletes a document's annotations. Install
`Interaction` beside it.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>. `page` is the <xref:EmbedPDF.PageRef> of a page in it, from
<xref:EmbedPDF.PdfViewer.GetPagesAsync*>.

[Drawing tools](drawing-tools.md) covers what your users draw, type and measure with, and
[Stamps and attached files](stamps.md) covers pictures and files on a page.

## Create

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#create)]

Each subtype has a typed draft, such as <xref:EmbedPDF.SquareAnnotationDraft> or
<xref:EmbedPDF.NoteAnnotationDraft>, whose required geometry is its constructor and whose styling
is optional. `CreateAsync` returns the new annotation's <xref:EmbedPDF.AnnotationRef> once the
engine has confirmed it. A value the engine refuses throws `invalid-input` and names the field.

`WhenSyncedAsync` waits until the plugin has read the document's existing annotations. Call it
before you list or change annotations right after an open. Until then the list is empty, so show
that it's loading, or your user takes it for a document without annotations. `GetStatusAsync`
answers without waiting: `Idle`, `Loading`, `Ready`, `Forbidden` when the user may not read
annotations, or `Error`. `RefreshAsync` reads every annotation from the engine again. Changes arrive
without it, except after a page was [deleted](#follow-changes).

> [!NOTE]
> The typed drafts and patches cover the fields most apps set. For a subtype or field they leave
> out, such as a popup, `CreateAsync` and `UpdateAsync` also take the engine's own field bag as
> JSON. A form field's widget is refused here: [the form](designing-forms.md) creates those.

| Kind | Draft | Without styling of your own |
|---|---|---|
| Rectangle, ellipse | <xref:EmbedPDF.SquareAnnotationDraft>, <xref:EmbedPDF.CircleAnnotationDraft> | A red line 1 point wide, no fill |
| Line, polyline, polygon | <xref:EmbedPDF.LineAnnotationDraft>, <xref:EmbedPDF.PolylineAnnotationDraft>, <xref:EmbedPDF.PolygonAnnotationDraft> | The same |
| Ink | <xref:EmbedPDF.InkAnnotationDraft> | The same |
| Highlight | <xref:EmbedPDF.HighlightAnnotationDraft> | Yellow, blended with `multiply` so the text shows through |
| Underline, squiggly, strikeout | <xref:EmbedPDF.UnderlineAnnotationDraft>, <xref:EmbedPDF.SquigglyAnnotationDraft>, <xref:EmbedPDF.StrikeoutAnnotationDraft> | Black |
| Note | <xref:EmbedPDF.NoteAnnotationDraft> | Yellow, with the `Note` icon |
| Text box | <xref:EmbedPDF.FreeTextAnnotationDraft> | Black 12 point Helvetica in a black border, see [Text boxes](drawing-tools.md#text-boxes) |
| Caret | <xref:EmbedPDF.CaretAnnotationDraft> | Red |
| Link | <xref:EmbedPDF.LinkAnnotationDraft> | Draws nothing, see [Links](#links) |
| Redaction mark | <xref:EmbedPDF.RedactionAnnotationDraft> | See [Redaction](redaction.md) |

A stamp and an attached file need bytes, so they have [calls of their own](stamps.md).

### Mark text

The four text markups take a list of quads, one for each line of text. Here `annotations` is the
capability from above and `hit` a <xref:EmbedPDF.SearchHit> from [a search](text.md):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#highlight-hit)]

`hit.Bounds` is a single box around the whole match. On a match that wraps, it covers words that
aren't part of it, so don't mark with it.

A <xref:EmbedPDF.PdfQuad> names its corners as the letters stand. `UpperLeft` to `UpperRight` is the
top edge of the letters, and `LowerLeft` to `LowerRight` the bottom edge. On text that runs down the
page, the upper left corner isn't the one nearest the top left of the page. Right-to-left text starts
at the right corners.

What the user selected takes one call. It needs the `Selection` plugin, and the tool decides what
the mark is and how it looks:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#mark-selection)]

A selection your user dragged is ready to mark. One [made from code](text.md#select-from-code) is
only once each page it covers [is loaded](text.md#select-text). Otherwise the call makes no mark,
clears the selection and reports nothing. Marking takes the right to select text and to create
annotations, not the right to copy, so it works on a document that forbids copying.

Activating a text-marking [tool](drawing-tools.md#activate-a-tool) marks the current selection too.

The mark doesn't hold the words it covers. To keep them, read them first with
<xref:EmbedPDF.SelectionCapability.ReadTextAsync*>, which needs `doc.text.copy`, and write them to
the mark's `Contents`. To change what a mark covers, set `QuadPoints` in a patch.

`ToolId.InsertText` puts a caret after the selection, and `ToolId.ReplaceText` strikes the
selection out as well. The caret and the strikeout are one group: one edit, not a comment and its
reply. `replacement` is the text your user suggests:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#suggest-replacement)]

Without a selection, create the parts yourself. `after` is the point at the bottom of the line where
the new words belong, and `oldText` the quad of the words to replace. The two intents and the
strikeout's `Reply` are what make PDF apps treat them as one suggestion:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#suggest-from-code)]

### Draw shapes

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#shapes)]

Every shape shares `Color` for the line, `InteriorColor` for the fill (ink has none), `Opacity`,
`StrokeWidth`, `BorderStyle` and `DashArray`. A color has no transparency of its own; use `Opacity`,
which is 1 unless you set it.
Set `Color` to `JsonNullable<AnnotationColor>.Null` for a shape with no line. `CloudyIntensity`
takes a number above 0, usually 1 or 2, on rectangles, ellipses and polygons, and
`JsonNullable<double>.Null` for no clouds.

A border is `Solid` unless you set `BorderStyle` to `Dashed`. A `DashArray` alone changes nothing
you see: a solid border keeps it for later. A dashed border without one gets 3 points on and 3 off.
Don't set it to `Null` on a dashed border, because the engine then draws its default dashes while
Acrobat draws the line solid. An empty list throws `invalid-input`.

For the stroke of a highlighter pen, start from that tool. `strokes` holds one list of points for
each stroke:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#ink-highlighter)]

`BlendMode` says how an annotation's colors mix with the page under it. A highlight you create starts
as `Multiply`, which keeps the text readable, and every other kind as `Normal`, which paints over the
page. The `InkHighlight` tool draws with `Multiply` too. <xref:EmbedPDF.AnnotationBlendMode> has the
16 modes a PDF knows. A link and a stamp have no `BlendMode`.

`LineEndings` on a line or a polyline takes one ending for each end: `None`, `Square`, `Circle`,
`Diamond`, `OpenArrow`, `ClosedArrow`, `ReversedOpenArrow`, `ReversedClosedArrow`, `Butt` or `Slash`.
A reversed arrow points back along the line. Of these, the arrows drawn as triangles, the
square, the circle and the diamond are filled with `InteriorColor`.

`Rotation` is in degrees, clockwise as the user sees it. `Box` is the shape before the turn, and
`Rect` on the created annotation is the upright rectangle that holds the result.

When you know the place on the page that a turned square, ellipse, text box or caret should fill,
create it as JSON from its `rect` instead of its `box`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#quarter-turn)]

That works for a `rotation` of 0, 90, 180 or 270. Any other angle throws `invalid-input` and asks
for the `box`, and when you send both, the `rect` is ignored. A stamp takes a `Rotation` in [its own
call](stamps.md).

The points of a turned line, polyline, polygon or ink drawing read back as they were before the turn,
and no call gives them as the page shows them. To get those, turn each point clockwise by `Rotation`
about the middle of the box around all of them. With that middle at (cx, cy) and y pointing down, a
point (x, y) lands at cx + (x - cx) cos r - (y - cy) sin r and cy + (x - cx) sin r + (y - cy) cos r.

### Author

An annotation carries an author only when you tell the viewer who is using it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#author)]

Without `Identity`, `Author` stays `null` on everything the user makes. One viewer is one user, and
`Identity` can't change once it's running, so a new sign-in needs a new viewer. An author you pass
in a draft's JSON is ignored.

To show who wrote an annotation and when, read `Author`, `CreatedAt` and `ModifiedAt`. The ids behind
the name are in `FieldsJson`: `userId`, whose annotation it is, `createdBy` and `modifiedBy`, the
last one to change it. Another app writes no such ids, so they're `null` on its annotations, and any
of the others can be missing too. A date the engine can't read is `null`, and nothing gives you the
file's own text.

## List

Here `annotations` is the capability and `page` the page to read:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#list)]

Each <xref:EmbedPDF.AnnotationInfo> carries the subtype, the rectangle in page space and the
subtype's own fields. Leave the filter out to list every annotation in the document. That copies
every one of them and gets slow with thousands, so list page by page where you can, and
[export](import-export.md#export) when you need them all. They come in drawing order.

To keep a list or a count on screen, read it once and again after each change. `show` is your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#live-list)]

Replies, review statuses and check marks are in the list too, as annotations of the subtype `Text`,
most of them without text. Their `InReplyTo` names the annotation they belong to. To list or count
the notes your user placed, skip those, but not every annotation with an `InReplyTo`: the members of
a [group](#tools-selection-and-comments) have one too. In `FieldsJson`, `reply.type` is `group` for
a group's member and `reply` for the others.

An annotation of a kind the engine doesn't model is listed as `AnnotationSubtype.Unsupported`, with
its position and common fields. You can't create one. In a tagged PDF, `structurePosition` in
`FieldsJson` says where the tags put an annotation: the index at each step down from the root of the
tag tree. Compare two of them number by number to list annotations in reading order. It's `null` for
an annotation that isn't tagged. Form fields aren't in the list; read them
through [the form](forms-and-signatures.md).

## Change and delete

Here `square` is the <xref:EmbedPDF.AnnotationRef> `CreateAsync` returned:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#update)]

A patch changes only the members you set and leaves the rest alone. Removing a value isn't the
same as leaving it alone, so a member the engine can set to nothing is a
<xref:EmbedPDF.JsonNullable`1>, with three states. Leave it `null` to keep the current value, set
`JsonNullable<T>.Null` to remove the value, or assign a value, which converts implicitly. A patch
of another subtype's fields throws `invalid-input`.

Each call is one undo step, and there's no way to join several into one. Marking selected text is
the exception: it takes one step for each page the selection covers. Pass `new
AnnotationWriteOptions { History = false }` for a change that undo should skip. It can cost you
earlier steps: an undo [leaves alone what changed since](document-structure.md#what-an-undo-covers),
so a step on the same annotation may no longer put anything back.

### Move

A patch moves an annotation through the member that holds its geometry: `Box`, `Vertices`, `InkList`,
`QuadPoints` or `Rect`. A line takes `Start` and `End` together. In JSON, `rect` moves any kind:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#move)]

A `rect` of another size stretches the drawing into it. With a `Rotation`, that works only for a kind
with a `Box`, turned by 90, 180 or 270 degrees. On any other turned drawing a `rect` can move it but
not resize it, and another size throws `invalid-input`: change its `Box` or its points instead.

### Change its kind

A highlight, an underline, a squiggly and a strikeout can turn into one another, and so can a square
and a circle. The annotation keeps its ref. Select it and send the new kind through the selection,
which is `annotations.GetSelection()`: `UpdateAsync("""{"subtype":"underline"}""")`. The capability's
own JSON update ignores a `subtype` that comes alone, without an error, and takes it when the patch
sets another field too. Any other kind stays what it is, and a patch that asks for one along with
other fields is refused whole: create a new annotation and delete the old one.

A mark that becomes a highlight keeps its `Normal` blend mode and paints over the text, so send
`"blendMode":"multiply"` along with the `subtype`.

A strikeout that belongs to a suggested replacement stays a strikeout until you clear its `Intent`,
in an update of its own. Until then the call on the selection changes nothing and still lists it in
`Applied`, and the capability's own update throws `invalid-input`. Here `strikeout` is its ref:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#replacement-kind)]

That makes two undo steps. The highlight stays in the group with the caret, so deleting the caret
still deletes it.

### Copy and reorder

`first` and `second` are two annotations on the same page:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#copy-reorder)]

A copy has its own identity, dates and author, the user who made it. Set `Page` to copy to another
page, where the copy keeps its distance from the page's top left corner, moved by `Offset`. Without
an `Offset`, a copy lies exactly on its original, where nobody sees it; only the [call on the
selection](#tools-selection-and-comments) moves the copies by itself. Replies are copied only when
you name them too, and `DroppedJson` lists what a copy couldn't carry. One call takes as much as [an
export](import-export.md#limits) and throws past that, so copy a large set in parts.

Enable a Duplicate button with `CanDuplicateAsync`, on the capability or the selection. It answers
`false` with nothing selected, without the right to create annotations, and for a locked annotation,
whose copy would be locked too. Leave the button out where `IsMovableAsync` answers `false`, as for
marks on text: nobody could drag the copy off the original. Copying doesn't need `doc.download`.

No call works out the `Box` or the points that put an annotation at a rectangle of your choice. To
place a copy somewhere, duplicate it and then set the copy's `rect`, as under [Move](#move).

### Delete

`DeleteAsync` also removes the annotation's popup and every reply to it. It deletes all of them or
none: when one is somebody else's and the user may not delete it, the call throws. `CanDeleteAsync`
takes the replies into account.

A [group](#tools-selection-and-comments) hangs off the member that was furthest back in the drawing
order when it was grouped. Reordering doesn't change that: it's the member whose `InReplyTo` is
`null`. Deleting that one deletes the whole group, and with a suggested replacement, deleting the
caret takes the strikeout along. Deleting another member removes only that one. To keep the rest,
call `UngroupAsync` on the selection first. Do that too before you group members again that you've
reordered: otherwise deleting any of them can delete them all.

### Flags

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#flags)]

| Flag | Effect |
|---|---|
| `Print` | Shows on paper. On for a new annotation, and the only one that is, except that the `Note` and `Attachment` tools turn on `NoZoom` and `NoRotate` too |
| `Hidden` | Not shown anywhere |
| `NoView`, `ToggleNoView` | `NoView`: not shown on screen. `ToggleNoView` is kept for other readers and does nothing here |
| `ReadOnly` | Shown, but the user can't select or change it |
| `Locked` | The user can't move, restyle or delete it |
| `LockedContents` | The user can't change its text |
| `NoZoom`, `NoRotate` | Meant to keep its size when the view zooms, or stay upright on a turned page. Clicks follow them, but the drawing doesn't: see [Notes](#notes-and-formatted-comments) |
| `Invisible` | Hides an annotation of a kind no viewer knows |

`Common` also takes a `Subject` and a `GroupId`, the group of people that a scope with `:group=`
compares. It doesn't join annotations: [`GroupAsync`](#tools-selection-and-comments) does that, or
a [`Reply` of the type `Group`](#comments) when you create them.
`Nm`, a name of your own, can only be set in the draft that creates the annotation, and has to be
unique on its page. An `UpdateAsync` patch ignores it without an error.

`CanUpdateAsync` and `CanDeleteAsync` answer `false` for an annotation that's `Locked`, `ReadOnly`,
`Hidden` or `NoView`, and the tools don't move, restyle or erase it. A double click still opens a
locked text box for typing, unless `LockedContents` is on too. The capability's own `UpdateAsync` and
`DeleteAsync` go through all the same, so ask first. The exception is clearing such a flag, to show
a hidden annotation again for example: call `UpdateAsync` without asking.

> [!IMPORTANT]
> On the selection, the calls that restyle, turn, delete or link skip an annotation that's locked,
> or that the user may not change, and still list it in `Applied`. Nothing lands in `Failed`. Two
> things still change on a locked one: its flags, so you can unlock it, and its text, unless
> `LockedContents` is on. A locked group member or reply is still deleted along with the annotation
> it hangs off, and `CanDeleteAsync` on that one answers `false` then. Before you tell the user that it worked, ask
> `CanUpdateAsync` or `CanDeleteAsync` for each selected ref. Kinds you left out of the [`editable`
> setting](drawing-tools.md#what-happens-after-drawing) are skipped the same way, and those two
> calls don't tell you. `DuplicateAsync` and `GroupAsync` skip nothing: they copy and group locked
> annotations too.

### Permissions

Before you offer an edit, ask `CanCreateAsync`, `CanUpdateAsync` or `CanDeleteAsync` whether
this document's session may make it.

Reading takes `doc.annotate.read` and writing `doc.annotate.modify`. Narrower scopes limit whose
annotations a user may touch. With these, `userId` adds annotations and changes only their own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#own-only)]

`:self` compares the `UserId` stored in the annotation with the viewer's, `:group=` followed by a
name compares the group, and `:all` matches everyone. This user can still reply to other people's
annotations and set a review status, because both create something. They can't save the file, export
the annotations or read an attached file back, not even their own: all three need `doc.download`, so
add it if they should. See [Let people change only their own
annotations](permissions.md#let-people-change-only-their-own-annotations) for the other forms, and
[Permissions](concepts.md#permissions) for what a scope doesn't protect.

## Follow changes

The plugin reports annotations created, changed or deleted, by anyone, on its event stream. One case
is missing: deleting a page removes its annotations with no event here, only a
<xref:EmbedPDF.DocumentEvent.PagesChanged> on <xref:EmbedPDF.PdfViewer.ObserveDocumentEvents*>.
Here `stop` is a token you cancel when you no longer want events:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#events)]

> [!IMPORTANT]
> The plugin can show a change before the engine has written it to the document. When that write
> fails, <xref:EmbedPDF.AnnotationEvent.WriteFailed> comes. A call you await also throws, or lists
> the annotation in `Failed` when it's one on the selection, so don't show the same failure twice.
> For what the user draws or drags there's no call to throw, and the event is the only sign.

While a change is on screen and not yet written, `IsPendingAsync` answers `true`. A failed write
puts the annotation back as it was. To store each change as it happens, see [Keep annotations in your
own database](import-export.md#keep-annotations-in-your-own-database), and to send changes to other
people, [Sync](sync.md).

| Event | When |
|---|---|
| `Created`, `Updated`, `Deleted`, `Reordered` | An annotation changed |
| `Resynced` | Many may have changed at once: list them again |
| `ThreadChanged` | A call on the threads changed a reply, a status or a check mark. An `UpdateAsync` on the capability raises only `Updated`, and an undo or redo `Updated`, `Deleted` or `Resynced` |
| `SelectionChanged`, `HoverChanged` | The user pointed at something else |
| `EditingChanged` | Typing in a text box started or ended |
| `DraftChanged` | A shape the user is drawing gained or lost a point, or ended |
| `WriteFailed` | The engine refused a change that was already on screen |

## Comments

Any annotation's `Contents` is its comment, and other annotations can reply to it. A thread is the
annotation, its replies and its review status. No comments panel ships with the packages; this
reads what one shows:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#threads)]

Every annotation but a link or a popup starts a thread, whether it has a comment or not, which is
why the loop skips the silent ones. A group has one thread, on the member the others hang off, so
read the other members' `Contents` from the annotations themselves. For the thread of one annotation,
such as the one your user clicked, call `GetThreadAsync` with its ref. A reply's ref or a status's
gives the same thread. Read the threads again on
`ThreadChanged`, `Created`, `Updated`, `Deleted` and `Resynced`. Replies other people make reach you
through [sync](sync.md). To jump to a comment, scroll to its annotation's `Rect` with [the
stage](viewing.md#move-through-the-pages) and select it.

`comment` is the ref of any annotation in the thread:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#review)]

A reply always hangs off the thread's root, also when you answer a reply. It's drawn on the page, as
a small comment icon at the annotation's top left. The status is `Accepted`, `Rejected`,
`Cancelled`, `Completed` or `None`, and the latest one counts. The mark is a personal check:
`MarkedBy` lists the `UserId` of everyone who set theirs. Without an `Identity` in the viewer
options, setting it succeeds and nobody is listed. Hide the buttons that
<xref:EmbedPDF.AnnotationCommentPermissions> answers `false` for:

| Answer | Takes | Also `false` when |
|---|---|---|
| `CanReply` | `annotations:create` | |
| `CanSetStatus`, for the check mark too | `annotations:create` | |
| `CanEditText` | `annotations:update` | The comment is `LockedContents` or `ReadOnly`, or a measurement's |
| `CanDelete` | `annotations:delete` | The comment is `Locked` or `ReadOnly`, or a reply to it can't be deleted |
| `CanDeleteThread` | `annotations:delete` | Anything in the thread can't be deleted |

To choose a reply's place, icon and color yourself, create it as a note with a `Reply`. `comment` is
the annotation it answers, which has to be on the same page:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#own-reply)]

A `Reply` of the type `Group` joins the new annotation to the other one's
[group](#tools-selection-and-comments) instead, with nothing selected. A patch with `Reply` set to
`JsonNullable<AnnotationReply>.Null` takes a reply out of its thread and leaves an annotation of its
own.

`Status` is one answer for the thread. When several people review, each status is an annotation of
its own with its author, so you can show what each of them decided:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#verdicts)]

A state of `none` means that person took their verdict back. People are told apart by name here; two
with the same name need the `userId` from `FieldsJson`.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#delete-thread)]

`DeleteAsync` on the threads removes the reply you pass. Pass the thread's first comment and it
deletes the annotation itself with every reply. To clear only that comment's text, call
`SetTextAsync` with an empty string. A measurement's comment is its label, so
`SetTextAsync` throws `invalid-input` for one.

### Review a file from start to finish

This opens a file, puts every comment thread before your reviewer and saves the outcome. Text boxes
and measurements come along, because their text is a comment too. A group has one thread, so what is
written on its other members doesn't. `viewer` needs an
[`Identity`](#author), or the replies and verdicts carry no name. `decide` shows your dialog and
returns `null` for a comment that stays open:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#review-file)]

The save appends to the original file, so a signature on it still covers what was signed. On a
signed document, ask `CanSetStatus` and `CanReply` first, because a certified one can forbid comments.
To have several people review at once, use [sync](sync.md) instead of passing the file around. For an
approve button in your toolbar, see [Add your own
command](commands-and-panels.md#add-your-own-command).

### Notes and formatted comments

A note is an icon with a comment. The comment of any kind but a link and a popup can have paragraphs
and styled words:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#formatted-comment)]

`Contents` then holds the plain text. Set one or the other; when you send both, they have to match.
Setting `Contents` alone replaces the text and drops the styles, and `RichText` set to `Null` keeps
the text and drops them. `RichText` reads `null` for a comment that never had any.
[Style words in a text box](drawing-tools.md#style-words) lists the style keys. The page doesn't
draw a comment, so its fonts and sizes are a hint to whoever shows it. The other icons are
`Comment`, `Key`, `NewParagraph`, `Paragraph` and `Insert`. An icon of another app that isn't one of
these reads as `note`.

A note from code is opaque yellow, `#ffff00`, with the `Note` icon, in the rectangle you give it. The
`Note` tool makes one of 20 by 20 points around the click, in `#facc15` with the `Comment` icon.
`Open` tells other PDF readers to show the comment's window from the start. Nothing here opens for it.

> [!IMPORTANT]
> Clicks can miss a note or an attached file. A render draws the icon larger as the user zooms in,
> and turned on a turned page, while a click only counts on the spot the icon would take at its
> fixed size, upright. At a zoom of 3, a click just 9 points into a 20 point note misses. When a tap
> selects nothing, call `HitTestAsync` with its point on the page, which goes by the icon as drawn,
> and select what it returns.

### Popups

A popup is the window that some PDF readers show a comment in. You don't need one for a comment to
work here. To place it for those readers, create it as JSON. Here `note` is the annotation it
belongs to:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#popup)]

An annotation has one popup at most, and a second create throws `invalid-input`.

## Links

A link is a rectangle with a target: a place in the document, a web address, or a page command.
Here `target` is the <xref:EmbedPDF.PageRef> to go to:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#links)]

| Destination | Shows |
|---|---|
| `PageDestination.Xyz` | A point at the top left and a zoom, where 1 is 100%. `null` keeps what the reader has |
| `Fit`, `FitB` | The whole page, or the box around its content |
| `FitH`, `FitBH` | The page's or the content's width, with a `Y` at the top |
| `FitV`, `FitBV` | The page's or the content's height, with an `X` at the left |
| `FitR` | A rectangle |

This viewer uses the whole page for `FitB`, `FitBH` and `FitBV`. Other readers may fit the content.

`AnnotationLinkTarget.Named` takes an <xref:EmbedPDF.AnnotationLinkVerb>: `NextPage`,
`PreviousPage`, `FirstPage` or `LastPage`. You can't create a link that opens another file, starts a
program or runs a script.

Any other annotation can carry a link too. The threads capability attaches it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#attach-link)]

This adds invisible link annotations over the annotation, which move with it and show up in
`ListAsync`. Don't pass a `Named` target here. It isn't stored: an annotation without a link gets one
that leads nowhere, which `ClearLinkAsync` removes, and an existing link keeps its old target.
Nothing happens for an annotation that is itself a link: change that one with a
<xref:EmbedPDF.LinkAnnotationPatch>.

### Follow a link

The plugin never opens an address. Here `goTo` scrolls to a destination and `open` hands an address
to the system:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#follow-link)]

> [!IMPORTANT]
> Whoever made the PDF chose the address. Open `http`, `https`, `mailto` and `tel` and nothing else,
> and show the address first. [Open web links safely](actions.md#open-web-links-safely) has the
> whole function, and the `Link` plugin on that page finds and follows the links under a pointer.

## Tools, selection and comments

<xref:EmbedPDF.AnnotationCapability> hands out four sub-capabilities, each of which you dispose:
`GetTools()` and `GetDrafts()` for [drawing](drawing-tools.md), `GetThreads()` for
[comments](#comments) and links, and `GetSelection()` for what follows. Pointer editing reaches the
active tool through <xref:EmbedPDF.InteractionCapability>.

With the default tool active, a click selects an annotation, a click with Shift adds or removes one,
and a drag that starts on empty page selects what it touches. A click on empty page clears the
selection. With the `Link` plugin installed, it doesn't select or move links: that takes the `Link`
tool. All of this works once your view [forwards pointer
events](drawing-tools.md#forward-the-pointer), or [reports a mouse's
drags](viewing.md#with-stagereadermodel) to `StageReaderModel` as pointer events. From code:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#selection)]

`SelectAsync(refs, adding: true)` adds to the selection instead of replacing it. `SelectAllAsync`
takes a page, or the whole document without one. It selects replies as well, and grouping those
[breaks their threads](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/198). For a
label such as "3 selected", count `GetSelectedAsync` on `SelectionChanged`.

A change to the selection is one undo step however many annotations it covers. `DuplicateAsync` puts
the copies 10 points right and down, or left or up where they'd leave the page, unless you pass an
offset. A group isn't a thread: its members are parts of one drawing, and selecting one selects them
all.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#hit-test)]

`HitTestAsync` finds what a click there would select, and [a note](#notes-and-formatted-comments)
wherever its icon is drawn. An unfilled shape answers on its line, not inside it, and a `ReadOnly`
annotation doesn't answer. [Build a style panel](drawing-tools.md#build-a-style-panel) shows the
controls that fit the selection.

### Show a menu beside an annotation

Put it next to what your user selected. `showMenu` and `hideMenu` are your own, and `stage` is the
document's <xref:EmbedPDF.StageCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#annotation-menu)]

`place` is in viewport units and holds until the view moves, so hide the menu or ask again on
<xref:EmbedPDF.StageEvent.CameraChanged>. `Updated` comes when the user has dragged the annotation
elsewhere. Offer only what `selected.CanUpdate` and `selected.CanDelete` allow.

A card with the comment, shown while the mouse rests on an annotation, works the same way:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#hover-card)]


`HoverChanged` needs the mouse moves [forwarded](drawing-tools.md#forward-the-pointer), also those
with no button down. A finger doesn't hover, so on touch show the card on a tap. Pick your own delay
before the card opens: the event comes at once.

A mark that stays on its annotation, such as a badge with the number of replies, needs a place for
each. `show` draws your badges, each beside a rectangle in viewport units:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Annotations.cs#reply-badges)]

Run it again on `CameraChanged` and on the events that [change a thread](#comments).

After its document closes, every call on the capability throws `instance-closed`.

## Erasing ink

`ToolId.InkEraser` erases the part of an ink stroke it passes over, highlighter strokes included.
A stroke it cuts stays in the same annotation as the pieces left; an annotation with nothing left
is deleted. Its width is its `strokeWidth` default, in page points: 16 unless you change it with
`UpdateDefaultsAsync` on `GetTools()` for `ToolId.InkEraser`. One gesture is one undo step,
however many annotations it changes. A .NET reader has no draft overlay, so it shows nothing while
the eraser moves and shows the cut once the page redraws.

## What isn't there

There's no call that draws one annotation as an image. Render the page with or without its
annotations instead, see [Annotations and form fields](rendering.md#annotations-and-form-fields), or
[turn annotations into a stamp](stamps.md#make-a-stamp-from-annotations), which gives you their
drawing as a PDF. Nor is there a call that flattens annotations into the page, or one that prints.
[Exporting and importing annotations](import-export.md) moves them between documents.
