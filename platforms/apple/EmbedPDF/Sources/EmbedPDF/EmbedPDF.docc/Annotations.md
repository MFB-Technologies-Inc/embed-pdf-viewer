# Annotations

Read, create and change annotations with typed drafts and patches. To highlight search results,
go to <doc:Annotations#Mark-text>. To let someone draw on the page, see <doc:AnnotationTools>.
To answer a note, see <doc:Comments>.

An annotation is a standard PDF mark on top of the page's own content. Acrobat and other PDF apps show it and can
edit it, and changing or deleting one leaves the page under it alone. ``PDFViewer/save(_:mode:)`` writes annotations,
comments and stamps into the PDF. They're kept nowhere else, unless you sync or export them.

A PDF can store a picture of an annotation, called its appearance. The engine normally keeps
another app's picture until an edit needs a new one. Before you restyle an imported text box,
keep an original copy of the PDF. Even an opacity change can replace the font. See <doc:FreeText>.

The annotation plugin needs interaction. Reach it with ``PDFViewer/annotations(for:)``.
Create a draft, keep its ref, and use that ref to update or delete the annotation.
Here `data` holds the bytes of a PDF you've read from a file or the network.

@Snippet(path: "EmbedPDF/Snippets/Annotations/CreateAndEditAnnotations")

## Kinds

| Kind | What it draws | Draft | Tool |
|---|---|---|---|
| Highlight, underline, squiggly, strikeout | A color over text, a straight or a wavy line under it, or a line through it | ``HighlightAnnotationDraft``, ``UnderlineAnnotationDraft``, ``SquigglyAnnotationDraft``, ``StrikeoutAnnotationDraft`` | `highlight`, `underline`, `squiggly`, `strikeout` |
| Square, circle | A rectangle or an ellipse in its box | ``SquareAnnotationDraft``, ``CircleAnnotationDraft`` | `square`, `circle` |
| Line, polyline, polygon | Straight strokes between points | ``LineAnnotationDraft``, ``PolylineAnnotationDraft``, ``PolygonAnnotationDraft`` | `line`, `polyline`, `polygon` |
| Ink | Pen strokes | ``InkAnnotationDraft`` | `ink`, `inkHighlight` |
| Free text | Typed text, or a callout with a line | ``FreeTextAnnotationDraft``: <doc:FreeText> | `freeText`, `freeTextCallout` |
| Note | A comment behind an icon | ``NoteAnnotationDraft``: <doc:Comments> | `note` |
| Caret | A mark where text should go | ``CaretAnnotationDraft`` | `insertText`, `replaceText` |
| Link | Nothing: an area that goes somewhere | ``LinkAnnotationDraft`` | `link` |
| Stamp | A picture or a PDF page | None: <doc:Stamps> | `stamp` |
| File attachment | An icon that holds a file | None: see Attach a file, below | `attachment` |
| Redaction | A region to remove | ``RedactionAnnotationDraft``: <doc:Redaction> | `redact` |

The tools are ``ToolID`` values, written with hyphens in JSON (`free-text`), and <doc:AnnotationTools> says what a
tap or a drag does with each. A measurement is a line, polyline or polygon with a scale and a dimension
`intent`: <doc:Measurements>.

## Read

Annotations load when a document opens. Check `canRead()` before offering a list. A denied
read can return an empty list without throwing. Call
``AnnotationCapability/whenSynced()`` to wait for outstanding reads, then check that
``AnnotationCapability/status()`` is `.ready` before treating the list as complete.
Show a permission message for `.forbidden` and offer a retry for `.error`.
``AnnotationCapability/refresh()`` requests another full read and waits for it. While the status is
`.idle` or `.loading`, the list can be empty or out of date.

This list reads again when annotations change. Tap a row to jump to it with
``StageCapability/reveal(_:options:)``. The list clears the old selection before selecting
the row's annotation and checks `refs()`. If the annotation can't be selected, nothing is selected.
A failed edit has its own message.

@Snippet(path: "EmbedPDF/Snippets/Annotations/ListAnnotations")

``AnnotationCapability/get(_:)``,
``AnnotationCapability/list(_:)``,
``AnnotationCapability/selected()`` and
``AnnotationCapability/hitTest(at:on:)`` return
``AnnotationInfo``. It types what the engine keeps as text: `createdAt` and `modifiedAt` are
`Date?`, the subtype is an ``AnnotationSubtype``, colors are ``AnnotationColor``, and every
subtype except popup and widget has typed members of its own. `record` gives the generated
``AnnotationRecord`` back when you need a field the typed layer doesn't have.

`list` copies matching records from the viewer without asking the engine. On large documents
pass just the visible pages in `AnnotationFilter.pages`. You get annotations in drawing order,
bottom first, with no entries for empty pages. For all pages use `viewer.pages(of:)`. Match
`AnnotationInfo.page` or a search hit's page to the `PageRef` in that list.

``AnnotationFilter`` narrows the list to pages, or to
a subtype by the `rawValue` of its ``AnnotationSubtype``, such as `"free-text"`. Another spelling finds
nothing and doesn't throw. A list can hold more than what your users drew:

- Replies and review verdicts, which are hidden notes. A list for people should start from
  ``AnnotationThreadsCapability/threads()``. When filtering a flat list, keep `.group`
  relationships. Group members also have an `inReplyTo`.
- The popups another app saved.
- Links attached to other marks. Skip `.link` records with an `inReplyTo` to avoid listing
  these separately.
- Kinds the engine has no reader for, such as sound or 3D. They read as
  ``AnnotationSubtype/unsupported`` with a position and common fields. A save keeps them.
  You can't update these marks, even if `canUpdate` is true.

Form fields aren't in it. Their widgets belong to the form plugin: <doc:FormsAndSignatures>.

``AnnotationCapability/hitTest(at:on:)`` takes a page point and returns the topmost hit or `nil`.
Other marks take precedence over text markup and redaction marks, even if you reorder them.
An unfilled shape answers only on its line. Hidden, `noView` and read-only marks don't answer.

Selected handles count too. The call tests at one unit per page point, so when you zoom in it
can find a handle farther from the shape than you see it. Pointer gestures use the actual zoom.
They treat notes and attachment icons as fixed in size and upright. Above 100% the page image can
enlarge the icon, and page rotation can turn it, so a tap near its edge can miss. If nothing was selected, try
`hitTest(at:on:)` at the tap's page point. Check the returned mark before passing its ref to
`selection.select(_:adding:)` in an array.

## Create and edit

Every subtype the engine creates from a field bag has a typed draft, such as
``SquareAnnotationDraft``, ``LineAnnotationDraft`` or ``FreeTextAnnotationDraft``, and a patch
to match. A patch changes only the members you set. Stamps and file attachments have a patch
only, because creating one needs image or file bytes:
``AnnotationDraftsCapability/placeStamp(_:at:targetWidth:)`` and
``AnnotationDraftsCapability/createAttachment(_:at:on:)`` take those.

`create` ignores the style your user picked for a tool, and leaves the selection alone. Pass `tool:` to
fill in what the draft leaves out from that tool's defaults, and `select: true` to select the result.
Use `tools.updateDefaults(_:for:)` for style. It can store a `box` or an `id` without checking it.
Neither sets the position or identity of the next mark you draw.

The typed layer leaves out popup and widget. The JSON field bag,
``AnnotationCapability/update(_:_:history:)-(AnnotationRef,String,Bool)``, still takes those.

Four members repeat across the drafts and patches:

- `contents` is the comment that PDF apps show for the annotation. On a text box it's the text itself, and on a
  measurement the label, which the engine writes. `.null` clears it.
- `common` is an ``AnnotationCommonFields``: the name, subject, flags, reply and group every kind
  shares.
- `richText` is an ``AnnotationRichText`` of styled runs, on every kind but link and widget.
- `measure` is the ``PdfMeasurement`` scale of a dimension, on lines, polygons and polylines.

Rich text sets `contents` to its plain text. A free-text note written with the rich text
"Checked " and a bold "twice" reads back `"Checked twice"` in `contents`.

> Important: If you pass `contents` beside `richText`, it must equal the plain text.
> The engine checks each write against its schema and throws ``PDFError/Code/invalidInput``
> if they differ.

A link and a stamp have no `blendMode`. The engine writes a blend mode while it draws an
appearance, and it draws neither.

### Fields every kind has

``AnnotationCommonFields`` goes in a draft's or a patch's `common`:

| Member | What it is |
|---|---|
| `nm` | The annotation's name, unique on its page. The engine makes one. You can choose it in a draft, but one the page already has throws ``PDFError/Code/invalidInput`` and creates nothing. In a typed patch it's ignored, and in a JSON patch another name throws. |
| `subject` | A short label that PDF apps show with the comment. `.null` clears it. |
| `reply` | The mark this one answers or groups with. A reply across pages throws `invalidInput`. |
| `groupID` | On creation, the draft's group wins. If you omit it, a tool you pass can supply its own default. Otherwise the engine uses your group. On an update, omit it to keep the current group. Changing it requires update rights. Assigning another group also needs permission for that group. For example, `.value("legal")` needs `annotations:set-group:group=legal` if that's another group (<doc:Permissions>). You can't clear an existing group with `.null`. |
| The flags | See Flags, below |

Use the same nonempty `nm` when retrying a create on the same page. If that name is taken,
check the existing mark before treating it as yours. For imported marks with missing or
duplicate names, use `annotationRef`. You can't rename them.

To move a mark to another page, duplicate it there. Check the copy, its replies and
`droppedJson` before deleting the original. A patch can't change the page.

In a tagged PDF, `structurePosition` in ``AnnotationInfo/fieldsJSON`` says where the annotation sits in the document's
logical structure. Compare the child indexes from the root down, one number at a time, to sort
tagged annotations in reading order. It's `null` for untagged marks and you can't write it.

### Change, move and clear

@Snippet(path: "EmbedPDF/Snippets/Annotations/ChangeAnnotations")

For a clearable ``Nullable`` member, `.null` clears it. Use `nil` or omit it to keep it. A member you set
is replaced whole. Send all the points, dashes, line endings or rich text, not only what changed.

For a JSON update, send only the keys you mean to change. Sending all of
``AnnotationInfo/fieldsJSON`` can overwrite a newer edit. The engine ignores read-only fields
such as `ref`, `author` and dates. Omit an empty `fontFamily` from an imported text box.
An empty string isn't a valid font choice. To halve full opacity, send just `{"opacity":0.5}`.

A drawn annotation moves by what it's drawn from: `box`, the points, or a mark's `quadPoints`. Notes,
links, attachments and redactions move by `rect`. For the drawn kinds ``AnnotationInfo/rect`` is worked
out, as the upright box around everything drawn, so their typed patches have no `rect`. The JSON update
takes one for any kind and maps the drawing onto it, which spares you the arithmetic:

```swift
// 40 points right, whatever kind it is.
let rect = info.rect
try await annotations.update(
  info.annotationRef,
  #"{"rect":{"x":\#(rect.x + 40),"y":\#(rect.y),"width":\#(rect.width),"height":\#(rect.height)}}"#)
```

A different size stretches the drawing but keeps the stroke width and ending sizes. Read
`rect` again for the actual bounds. Sending it back unchanged has no effect.

| What you're moving | How to resize it |
|---|---|
| Note, link or attachment | Check both dimensions yourself. These take even a zero width or height, which can leave no area to tap. |
| Unturned drawing or a box turned by a multiple of 90° | Change `rect` or the underlying geometry. Changing a dimension to or from zero throws ``PDFError/Code/invalidInput``. |
| Other turned drawings, including a line turned 90° | Move with `rect` at the same size. Resize through the box or points. A different size in `rect` throws `invalidInput`. |

Don't send a changed `rect` alongside a changed `box`. The engine refuses competing changes.

No call works out the `box` or the points that put an annotation at a rectangle of your choice. To place a
copy somewhere, duplicate it, then set the copy's `rect` this way.

### Change the kind

Highlight, underline, squiggly and strikeout can become one another, and so can square and circle. The
annotation keeps its ref, name, author, creation date and place in the order. Its replies,
popup and group stay with it. Only a JSON update does it, because
a typed patch carries no subtype. A typed patch of a sibling kind changes the members it sets and leaves
the kind alone.

> Important: Send another field along with `subtype`, such as the `color` in the example. An update with
> the `subtype` alone does nothing, and reports nothing. ``AnnotationSelectionCapability/update(_:)-(String)`` does
> take it alone, for what's selected. There, a strikeout that belongs to a replacement stays as it is and is still
> listed in `applied`.

A mark that becomes a highlight keeps its `normal` blend mode, so it paints over the text. Send
`"blendMode":"multiply"` too. Any other change of kind throws ``PDFError/Code/invalidInput``, with the
kinds it can become in the message. For those, create a new annotation from the old one's fields and delete the old one.
A strikeout that belongs to a replacement throws too, until you clear
its `intent`, in an update of its own: the message says "in the same change", and that throws again. That makes two steps
to undo. The caret and the group stay, so delete the caret as well when the suggestion should go. Ungroup first, or the mark
goes with it.

### Order

``AnnotationCapability/reorder(_:to:)`` restacks annotations of one page. In ``AnnotationPosition``,
`.start` is the back and `.end` is the front; `.before(annotation:)` and `.after(annotation:)` go next to
another. Several refs move together and end up in the order you pass them. Form fields always draw above annotations.

### Copy

Use ``AnnotationCapability/duplicate(_:options:)`` to copy marks within the document.
For another page, set `page` in ``AnnotationDuplicateOptions`` to a `PageRef` from
`viewer.pages(of:)`. An index won't do. The copy keeps its distance from the top left
corner. Set `offset` in page points to move it. Without an offset on the same page, the
copy covers the original. Use `select: true` to select the copies.

Before deleting an original, check the copy's page, position, text and replies, and look
for omissions in `droppedJson`. The copies share one undo step. Each has its own ref and
name, you as its author and today's dates. Check that the look, flags, file and link came
across too.

Ask ``AnnotationCapability/canDuplicate(_:)`` before you offer a Duplicate button. It's `false` for an empty list, when the
user may not create annotations, and when one of them is locked or of a kind that can't be copied. `duplicate` itself
does copy a locked one, and the copy is locked too.

``AnnotationSelectionCapability/duplicate(offset:)`` copies what's selected, 10 points down and to the
right (or up and left where the page ends), and selects the copies. To carry annotations to another document, or store them apart from the
PDF, export them: <doc:ImportingAnnotations>.

#### Check what was copied

The `annotations` of the ``AnnotationDuplicateResult`` are in the order you named the originals, and a ref named twice is
copied twice. A reply or group member points to the first copy. There's no ref map.
To pair originals and copies by position, first omit originals listed in `droppedJson` without
a `field`. A drop with a `field` still has a copy. Check the counts before pairing.

Replies and verdicts don't come along, unless you name them. Copied with what they belong to, they point at the copy, so a
whole group makes a group of its own. A member of a group copied alone stands
alone. `droppedJson` lists what the engine had to leave out, as
`"[]"` when that's nothing: a kind it doesn't know, a popup without its annotation, or one field, such as a link's action
it can't create or a map's scale. <doc:ImportingAnnotations> lists the reasons.

Even after `canDuplicate` returns `true`, handle errors. An imported box the engine can't recreate
can fail the whole copy with `invalidInput`. Also handle a stamp without a picture or an
attachment without bytes. The default limits are 10,000 annotations and 2,000 resources
(files and pictures), with 50 MiB per resource and 50 MiB for all resources together. A shared
stamp drawing counts once. Each copy of a file counts again. Exceeding a limit throws
`invalidInput` and copies nothing. Check `PDFError.detail` for the limit's name or the
maximum permitted file size.

Creating from `fieldsJSON` also sends the original `nm`. If the page already has that name,
the call throws ``PDFError/Code/invalidInput``, as it does for a kind or a value the engine can't write. A form field's box isn't copied by `duplicate` either: it throws
``PDFError/Code/invalidInput`` in design mode and ``PDFError/Code/notFound`` outside it. Use
``FormCapability/duplicateWidgets(_:options:)``, or `duplicate(offset:)` on a selection made in design mode.

### Delete

``AnnotationCapability/delete(_:history:)`` takes the mark's replies, verdicts, popup and attached
links with it. When you group marks, the backmost one becomes the parent. Deleting that parent
by ref deletes the whole group. Deleting another member leaves the others.

Ungroup first to keep the children when deleting the parent. Do the same before regrouping
after a reorder. Grouping writes links on all but the new parent, which can still point to
the old one. Deleting either can then remove both.

One undo normally restores the deletion. If you deleted a popup alone and its parent changed
or got another popup, undo skips the step. It restores the popup and its link together or neither.

### When a change shows

An edit can appear before the engine accepts it. ``AnnotationCapability/isPending(_:)`` tells you
whether the displayed record differs from the confirmed one.

A refused `create`, `update` or `delete` throws. For a batch, check `failed` in the result. For
typing, `draftContents` submits the text and `endTextEdit()` ends the edit. Neither confirms that
the engine saved the text. Keep the draft and check the box as <doc:FreeText> shows.

Listen for `.writeFailed` on ``AnnotationCapability/events``. It reports the affected refs and the
error for a refused staged change. Read those annotations again. After cancellation or closure,
check the outcome before retrying.

Each call is its own step in <doc:UndoAndRedo>, or none with `history: false`. Marking selected text is one step
for each page. No call makes several
different edits one step. ``AnnotationSelectionCapability/update(_:)-(AnnotationPatch)``, which gives
everything selected the same change, comes closest.

### Style

| Member | What it sets | Default |
|---|---|---|
| `color` | The line, or the mark | Yellow for a highlight, note or attachment; black for the other text marks and free text; red for the rest |
| `interiorColor` | The fill of a closed shape or line ending | none |
| `opacity` | 0 to 1 | 1 |
| `strokeWidth` | Line width in points | 1 |
| `borderStyle` | `.solid` or `.dashed` | `.solid` |
| `dashArray` | Lengths of line and gap for `.dashed` | `[3, 3]` |
| `blendMode` | How the color mixes with the page | `.multiply` for a highlight, else `.normal` |

For a dashed border from another app, `dashArray` can be `nil`. Show the default pattern in
your style panel in that case. An explicitly empty dash pattern reads as solid.

A dashed line takes both members, such as `borderStyle: .dashed, dashArray: [6, 3]`. With `dashArray` alone the line stays
solid, and keeps the pattern for when you make it `.dashed`. A pattern needs at least one length and none below 0, or
the call throws ``PDFError/Code/invalidInput``. Don't set it to `.null` on a dashed line: the engine then draws 3 on and 3
off, but Acrobat draws a solid line.

An ``AnnotationColor`` is `#rrggbb` and never holds transparency; that's what `opacity` is for. A highlight with
`blendMode: .normal` paints over the text, so give it an `opacity` of about 0.4 to keep the text readable.

## Mark text

A mark takes one ``Quad`` for each line it covers, and at least one, or the call throws ``PDFError/Code/invalidInput``. A
search match has them ready. Use the matched spelling when the search returns a snippet.
Otherwise this example uses the query as the comment.

@Snippet(path: "EmbedPDF/Snippets/Annotations/MarkSearchMatches")

Pass the quads as you get them. Read the corners with the letters upright, even for turned
text. `upperLeft` is the left end of the top edge. Arabic starts at `upperRight`. To put a
caret after a right-to-left line, use `lowerLeft`. The engine sorts other corner orders on
read. A mark over three lines is one annotation with three quads.
To move it to other text, patch `quadPoints`, which replaces them all.

With the selection plugin, activating a markup tool through `InteractionCapability.activateTool(_:)`
can immediately mark a completed selection and clear it. Treat that button as an edit.
To mark the selection explicitly, use `createFromSelection`.

For a selection made in code, call ``SelectionCapability/ensureLoaded(_:)`` on every page
and check `isLoaded(_:)` before marking it. A failed read can return normally. An unloaded
page gets no mark. Do this even after `selectAll()`.

```swift
let marks = try await annotations.drafts.createFromSelection(tool: .highlight)
```

By default the call clears the selection. It makes one mark per selected page in the tool's
style (`.insertText` makes one in all). With no selection it returns an empty list.
With dozens of pages, the returned list can leave out some of the new annotations. Wait for
reads to finish and check for `.ready` before using
``AnnotationCapability/list(_:)`` to find them all. Without the selection plugin the result is empty.

`tool:` takes a text-marking tool of your own too. An unregistered tool or one without
selection behavior throws ``PDFError/Code/notFound``. Use `clear: false` to keep the selection.

A mark stores where the text is, not what it says. If you want the words later, put them in `contents`
when you create it. PDF apps then show them as the mark's comment. For that, create the marks yourself from the selection's
quads. This example selects one page. For several pages, read each page's words separately.
`readText()` joins the whole selection with newlines.

@Snippet(path: "EmbedPDF/Snippets/Annotations/KeepTheMarkedWords")

### Suggest an edit

A caret marks a spot where text should go, with the new text in its `contents`. With text selected,
`createFromSelection(tool: .insertText)` puts one after it. `.replaceText` also strikes the selected text
out, groups the two, and returns the caret. A selection over several pages gives one caret for each page, and
this writes the suggestion into the first, so the others only strike text out:

```swift
if let caret = try await annotations.drafts.createFromSelection(tool: .replaceText).first {
  try await annotations.update(caret, CaretAnnotationPatch(contents: "invoice"))
}
```

The caret carries the replies, and deleting it deletes the strikeout.

Without a selection, create the parts yourself. The caret's `intent` and the strikeout's `intent` and `reply` are
what make PDF apps treat the two as one suggestion:

@Snippet(path: "EmbedPDF/Snippets/Annotations/SuggestEdits")

## Shapes, lines and ink

@Snippet(path: "EmbedPDF/Snippets/Annotations/DrawShapes")

A polyline needs at least two points and a polygon at least three. A polygon closes itself.
Use at least two points for a perimeter and three for an area. A distance needs exactly two points.
An invalid count throws `invalidInput` and creates nothing.

The line of a square or circle is drawn inside its `box`, so a thicker one doesn't make the shape bigger. Ink is drawn as a
smooth curve with round ends. The curve can miss a sample point by about 1.4 page points.
One point makes a dot. Ink uses one width throughout and keeps no pen pressure.
Give it a positive `strokeWidth` and at least one stroke. Empty strokes or an `interiorColor`
throw ``PDFError/Code/invalidInput``.

| ``AnnotationLineEnding`` | What's drawn |
|---|---|
| `.noEnding` | Nothing |
| `.openArrow`, `.closedArrow` | An arrowhead pointing outward, as two lines or a triangle |
| `.reversedOpenArrow`, `.reversedClosedArrow` | The same, pointing back along the line |
| `.square`, `.circle`, `.diamond` | That shape |
| `.butt`, `.slash` | A short line across the end, straight or slanted |

The closed ones, which are the two closed arrows, the square, the circle and the diamond, fill with the line's
`interiorColor`, and are outlines without one. Endings grow with `strokeWidth`: each side of an arrowhead is 9 times as long.
`lineEndings` left out means none at either end. The intent `.lineArrow` only labels a line as an arrow for other apps, and
draws nothing.

- No line: `color: .null` draws the fill alone. The fill stops where the middle of the line would be, and the line comes
  back at the same `strokeWidth` when you set a color. Ink without a color draws nothing. `strokeWidth: 0` isn't the same,
  because a line or polyline can still draw as a hairline. A horizontal or vertical line with
  no endings can disappear at zero width. To keep only filled endings on a line or polyline,
  clear `color` and keep `interiorColor` and `strokeWidth`. The endings keep their size.
  A shape from another app whose file gives no color reads `nil`.
- Cloudy: `cloudyIntensity`, usually 1 or 2, on a square, circle or polygon. The bumps stick out past
  `box`, and `rect` makes room for them. They're always solid, so a dash pattern does nothing here. A polygon's
  `.polygonCloud` intent is a label and draws none.
- Turned: `rotation`, in degrees clockwise about the middle. Give the box or the points as they are
  before the turn, and move a turned shape by those too. `.null` straightens it. See Turned shapes, below.
- Highlighter: ink with `intent: .value(.inkHighlight)`, a wide `strokeWidth`, a light color and
  `blendMode: .multiply`. The intent is a label; the other three make the look.

A shape from another app can read `beveled` or `inset` as its border style. It draws solid, and you can't
set either one. Sending the same value back in JSON preserves it.

### Turned shapes

When you know the place on the page that a turned square, circle, text box or caret should fill, create it as
JSON from its `rect` instead of its `box`:

```swift
// Fills 120 by 40 points on the page. Its box, before the turn, is 40 by 120.
let turned = try await annotations.create(
  #"{"subtype":"square","rect":{"x":100,"y":200,"width":120,"height":40},"rotation":90}"#, on: page)
```

That works for a `rotation` of 0, 90, 180 or 270. Any other angle throws ``PDFError/Code/invalidInput`` and asks
for the `box`. When you send both, the `rect` is ignored. A stamp can't be created this way: place it, then set
its `rotation` (<doc:Stamps>).

When another app moves a turned line, polyline, polygon or ink drawing, its points read as drawn from then on, and its
`rotation` as `nil`.

The points of a turned line, polyline, polygon or ink drawing read back as they were before the turn, and no
call gives them as the page shows them. To get those, turn each point clockwise by `rotation` about the middle of
the box around all of them. With that middle at (cx, cy) and an angle r, a point (x, y) lands at
cx + (x - cx) cos r - (y - cy) sin r and cy + (x - cx) sin r + (y - cy) cos r.

For readers who know PDF: the points are `/L`, `/Vertices` and `/InkList`, the endings `/LE`, the fill `/IC`, and a cloud
is `/BE`. Clearing a stroke stores an empty `/C` array. For a cloud, `/RD` gives the
distances from the outer `/Rect` around the bumps to the shape inside. The turn and the box
before it are in `/EMBD_Metadata`, where the angle counts counterclockwise as PDF
angles do. A suggestion is `/IRT` with `/RT /Group`, `/IT /Replace` on the caret and `/IT /StrikeOutTextEdit` on the
strikeout.

## Attach a file

A file attachment is an icon on the page that holds a file:

@Snippet(path: "EmbedPDF/Snippets/Annotations/AttachFileToPage")

The icon is 24 points square with its top left corner at the point you give. ``FileAttachmentAnnotationPatch``
changes its `icon` (`.graph`, `.pushPin`, `.paperclip`, `.tag`), color, opacity and `rect`. A new one is a
yellow paperclip. The icon fills `rect`, so a larger box makes it larger. For a 20 by 20 point
icon, set both dimensions to 20. The PDF stores the icon in `/Name`. An unknown name reads
as `.pushPin`.

You can't replace the bytes of an attached file. Attach the new file and check it before deleting
the old annotation. Setting `"file": null` on an annotation with a file throws `invalidInput`. The
file's name can't be empty, and `rawModifiedAt` is `nil` for a file attached here.

The `name` is the only thing an ``AnnotationAttachmentFile`` needs besides the bytes. `mimeType` and `description`, which PDF
apps show beside the file, are optional, and the type is never guessed.
``AnnotationInfo/fileAttachment`` has an optional `file`.
Its `sizeBytes`, `md5`, `rawCreatedAt` and `rawModifiedAt` are read-only and can each be `nil`.
Updates ignore them. The raw dates are ISO 8601 strings. Use `createdAt` and `modifiedAt` for
`Date` values. The engine normally writes the attachment time in UTC.

A copy keeps the file's name, type, description and dates. The engine draws its own icon
even if another app drew the original.

The name, type and description can change, but only as JSON. Send all you want to keep, because a key you leave out is
removed, and without `name` the call throws ``PDFError/Code/invalidInput``:

```swift
try await annotations.update(
  attached, #"{"file":{"name":"totals-may.csv","mimeType":"text/csv","description":"May"}}"#)
```

These buttons attach a file the user picks and save an attached file. Keep the page or
attachment together with the reader session you obtained it from. When the session changes,
discard that target and read it again. Document IDs belong to a viewer. Page and annotation
refs belong to a file.

Keep one `AttachmentWriter` in the document model for each ready session. It finishes the
create even if the button disappears. Show the returned ref or the error. If the result is
uncertain, check the document before attaching the file again.

@Snippet(path: "EmbedPDF/Snippets/Annotations/AttachAndSaveFiles")

The name comes from the PDF, so the sample keeps only its last part. <doc:AttachmentsAndMetadata> says what else it
can hold.

``AttachmentCapability`` lists these files together with the ones attached to the document as a whole. The
`home` of each tells you which it is: <doc:AttachmentsAndMetadata>.

## Flags

Flags are members of `common`. They tell PDF apps how to treat an annotation:

| Flag | What it does |
|---|---|
| `print` | Prints with the page. On for everything you create but a popup. |
| `hidden` | Neither shown nor printed, and not found by ``AnnotationCapability/hitTest(at:on:)`` |
| `noView` | Not shown on screen; it can still print |
| `toggleNoView` | Hovering doesn't change visibility. A selected annotation with both `noView` and `toggleNoView` can appear in the viewer's annotation layer. |
| `locked` | People can't move, resize or delete it |
| `lockedContents` | People can't change its text |
| `readOnly` | People can't change it at all |
| `noZoom`, `noRotate` | Requests a fixed size or upright position. The page image can still scale or turn the mark. See Read above. |
| `invisible` | Hidden in an app that doesn't know the kind |

```swift
var flags = AnnotationCommonFields()
flags.locked = true
try await annotations.update(square, SquareAnnotationPatch(common: flags))
```

An annotation from another app may have `print` off and stay off paper. Set it on the ones that should
print. Printing itself is the system's job: <doc:OpeningAndSaving>.

## Authors

New annotations take their author from the viewer. Give it a ``SyncIdentity`` with a `displayName`
when you build it, and every annotation made in it has that name as its ``AnnotationInfo/author``,
which the saved file keeps:

```swift
ViewerConfigBuilder()
  .annotation()
  .identity(SyncIdentity(userId: "user-17", displayName: "Alex"))
```

`userId` alone sets no author, and neither does a viewer without an identity. The identity is fixed
when you create the viewer, so a different user needs a new one.

The author can't be set per annotation: the drafts and patches have no member for it, and an `author`
in the JSON field bag, or in what you pass to `updateDefaults`, does nothing and gives no error.
Registering a tool with an `author` in its `defaults` is refused. Editing somebody else's
annotation leaves their name on it. An import keeps names too:
``AnnotationCapability/import(_:optionsJSON:)`` writes each annotation's `author` as the bundle has
it by default. With `"attribution": "stamp"` it puts the viewer's user there instead.

``AnnotationInfo/author`` is a name to show. The ids that permissions go by are in
``AnnotationInfo/fieldsJSON``: `userId` for the owner, `createdBy` and `modifiedBy`.
``AnnotationInfo/groupID`` is the owner's group of people, which has nothing to do with annotations
grouped on the page.

## Permissions

Reading takes `doc.annotate.read`, and ``AnnotationCapability/canRead()`` asks for it.
`doc.annotate.modify` allows everything else on every annotation. For less than that, give a viewer a
scope with an action and a filter:

@Snippet(path: "EmbedPDF/Snippets/Annotations/OwnAnnotationsOnly")

The actions `create`, `update` and `delete` each need a filter. `annotations:create` alone
makes every open throw ``PDFError/Code/invalidInput``. `:self` covers what the viewer's own `userId` owns, so it needs an
identity with one. `:group=legal` covers a group's, and `:all` everybody's. <doc:Permissions> has the full
list.

| To do this | A user needs |
|---|---|
| Mark text | `annotations:create` and `doc.text.select`. Copying isn't needed. |
| Put the marked words in `contents` | `doc.text.copy` as well, to read them |
| Copy annotations | `doc.annotate.read` and `annotations:create` |
| Attach a file | `annotations:create`, not `doc.attachments.modify` |
| Read an attached file | `doc.download` |
| Export annotations | `doc.annotate.read` and `doc.download` |

``AnnotationInfo/canUpdate`` and ``AnnotationInfo/canDelete`` answer for one annotation, for enabling
your buttons. They count the flags too: a locked annotation says `false`. Your code can still change it,
because flags bind people and permissions bind both.

## Links

Use a link annotation for a named page command. On another mark, pass only `.goto` or `.uri`
to `setLink(_:on:)`. A `.named` target can leave the old destination or make a link that does
nothing, even when the call returns normally.

@Snippet(path: "EmbedPDF/Snippets/Annotations/CreateLinks")

A link target is an ``AnnotationLinkTarget``: `.goto` with a ``PageDestination``, `.uri`, or
`.named`. A `.goto` destination is in page space, measured from the top left of the destination
page's visible box with y pointing down. A link to a page the document doesn't have throws
``PDFError/Code/notFound``.

| ``PageDestination`` | What the reader shows |
|---|---|
| `.xyz(page:x:y:zoom:)` | That point at the top left, at that zoom. `nil` keeps what the reader has. |
| `.fit(page:)`, `.fitB(page:)` | The whole page |
| `.fitH(page:y:)`, `.fitBh(page:y:)` | The page's width, from `y` down |
| `.fitV(page:x:)`, `.fitBv(page:x:)` | The page's height, from `x` |
| `.fitR(page:x:y:width:height:)` | That rectangle |

`zoom` is a factor: 1 is 100% and 2 is 200%. A link to a place the PDF only names reads as `.goto` with that place's page
and position. When the PDF doesn't have the name, the link reads as one that does nothing, or `linkTarget` throws as for a
script, below, depending on how the file stores it.

Other apps can fit `.fitB`, `.fitBh` and `.fitBv` to the box around the page's content.

`.named` runs `.nextPage`, `.previousPage`, `.firstPage` or `.lastPage`. A new link has no border.
You can't create other kinds, or other named actions such as `Print` or `GoBack`. A link that has one keeps it when you save.

Change a link annotation with a ``LinkAnnotationPatch``, where `target: .null` leaves a link that does
nothing. ``LinkAnnotationDraft`` always needs a target, so create such a link with any and clear it. Any other annotation can
carry a link of its own, a stamp that opens a website for example:
``AnnotationThreadsCapability/setLink(_:on:)-(AnnotationLinkTarget,_)`` writes it and
``AnnotationThreadsCapability/clearLink(_:)`` removes it. Neither changes a link annotation
or a missing mark. Read back the target before showing success.
``AnnotationThreadsCapability/linkTarget(_:)`` reads both sorts. Reach the
threads part through ``AnnotationCapability/threads``. ``LinkCapability`` takes the same type in
``LinkCapability/resolve(_:)``, ``LinkCapability/activate(_:)-(AnnotationLinkTarget)`` and
``LinkCapability/label(for:)-(AnnotationLinkTarget)``.

A link that runs a script, opens another file or starts an app stays in the PDF as it was. You can't create
one, and `linkTarget` throws ``PDFError/Code/operationFailed`` for it. ``AnnotationThreadsCapability/link(_:)`` reads
it as JSON, such as `{"kind":"goto-remote","file":"other.pdf"}`. For a script that's only
`{"kind":"javascript"}`, without its text. Moving the annotation keeps what it
does; a new `target` replaces all of it, with any further steps the PDF had after the first. <doc:LinksAndActions> covers what happens when a user taps a link, and why a tap on a shape
that carries one selects the shape.

## Text boxes and comments

<doc:FreeText> covers text boxes, callouts, fonts and the editor your app draws over a box being typed in.
<doc:Comments> covers notes, replies and reviews.

## Settings

``ViewerConfigBuilder/annotation(settingsJSON:)`` takes the plugin's settings as JSON, and
``AnnotationCapability/updateSettings(_:)`` changes shared settings while the app runs.
Each document builds its tools only when it opens. To change a tool in an open document,
use `tools.register(toolJSON:)`. Keep the returned registration if you want to undo that change.
``AnnotationCapability/resetSettings()`` goes back to what you built the viewer with. A key the engine
doesn't know is kept and does nothing, so check your spelling.

| Key | What it does | Default |
|---|---|---|
| `tools` | Changes or adds tools for documents opened later. See <doc:AnnotationTools> | `[]` |
| `afterCreate` | After a tool draws: `select` the result, whether the `tool` stays active (`"stay"` or `"default"`), and `editText` to start typing in a new text box | `true`, `"stay"`, `true` |
| `editable` | What people may change by hand: `true`, `false`, or a list of subtypes | `true` |
| `snap`, `chrome` | Snapping, and the sizes and look of the handles | on |

<doc:AnnotationTools> goes through each one.

## Render and export

A page image has its annotations drawn in. For the page without them, render it with
`RenderPageOptions(includeAnnotations: false)`; <doc:Rendering> has the rest.

`update` doesn't tell you whether the appearance changed. With the render plugin, use
`.invalidated` on `RenderCapability.events` to find pages to redraw. A PDF can store normal,
rollover and pressed appearances, even for a button. Page rendering uses the normal one.
There's no call to list the variants or render a single annotation as an image.

To get a few annotations as a PDF, make them a stamp and take its bytes.

```swift
// Needs the stamp plugin.
let stamps = try await viewer.stamps()
let asset = try await stamps.createAsset(from: [square], in: document, on: page)
let pdf = try await stamps.assetBytes(asset)
// Each call made a library for its asset.
if let library = try await stamps.asset(asset)?.libraryId { try await stamps.deleteLibrary(library) }
```

The result is a one-page PDF the size of the box around them. Deleting only the asset
would leave an empty library behind. A hidden annotation is refused.

## Tools, selection and style panels

<doc:AnnotationTools> covers what each tool draws with, tools of your own, selecting and grouping, and a
panel for the style of what's selected.

## The parts of the capability

For a list or inspector, read rows with ``AnnotationCapability/list(_:)`` and edit them with
``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)``.
`AnnotationModel` in `EmbedPDFModels` holds only whether the user may read and create
annotations. Use it to enable controls.

``AnnotationCapability`` gives you four parts for more specific tasks.

- ``AnnotationCapability/selection``, an ``AnnotationSelectionCapability``, selects and edits the
  selected annotations. The select calls return at once. `update`, `delete` and `updateLink`
  answer an ``AnnotationBatchResult`` rather than throw for one that failed.
- ``AnnotationCapability/tools``, an ``AnnotationToolsCapability``, reads and writes each tool's
  defaults. Tools that share a preset share their defaults.
- ``AnnotationCapability/drafts``, an ``AnnotationDraftsCapability``, drives the plugin's own
  drawing gestures from your controls, such as markup over a text range.
- ``AnnotationCapability/threads``, an ``AnnotationThreadsCapability``, holds replies, review
  statuses and marks. Each is an annotation of its own, written as a reply to the thread's root.

Pointer editing goes through the interaction plugin: forward pointer samples with
``InteractionCapability/dispatchPointer(_:)`` and the plugin's handlers draw, select and move
annotations under the active tool. `EmbedPDFUI`'s reader forwards only some of them; its article on
the reader says which gestures edit an annotation there.

## Measurement, stamps and redaction

Three plugins build on annotations, each with a guide of its own: <doc:Measurements>, <doc:Stamps> and
<doc:Redaction>.

A line drawn 144 points long with `intent: .value(.lineDimension)` and a scale of
`1 in = 1 ft` reads back its scale in `measure` and the label `"2.00 ft"` in `contents`.
Without the intent it stays a plain line with no value.
``MeasurementCapability/createMeasurement(_:)`` sets both for you. If you supply the scale
yourself, include its `x`, `distance` and `area` formats or the write throws
``PDFError/Code/invalidInput`` (for example, "Missing x formats").

> Warning: Applying redactions doesn't make the file safe to share. What you removed can be recovered from
> a plain save. <doc:Redaction> shows what to share instead.

## In your interface

A `PDFReaderModel` with `.tools`, one of its default features, installs the interaction and
annotation plugins, and its ready session's `tools` is a `ToolModel` over them. Give it to
`EmbedPDFUI`'s `ToolPicker` to let the user pick a drawing or markup tool; <doc:GettingStarted>
shows one above the reader.

Use ``AnnotationCapability/events`` to keep your list current. Read the affected rows again
after a change or a `.writeFailed` event. A refused change can already be on screen.
Show the error even when the editor has closed.

| ``AnnotationEvent`` | What it carries |
|---|---|
| `.created`, `.updated` | the annotation after the change, as ``AnnotationCapability/get(_:)`` returns it |
| `.deleted` | the page and the refs: the annotation's own first, then its replies and popup |
| `.writeFailed` | the affected refs and the error |
| `.reordered` | the page and all its annotations in the new order, from back to front |
| `.resynced` | the pages that were read again, or `all`, so you can list only those |

This activity list also shows which edits failed.

@Snippet(path: "EmbedPDF/Snippets/Annotations/ActivityLog")
