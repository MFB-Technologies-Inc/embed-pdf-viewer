# Annotations

Read, create and change annotations with typed drafts and patches: text markup, shapes, notes, links
and attached files.

An annotation is a standard PDF mark on top of the page's own content. Acrobat and other PDF apps show it and can
edit it, and changing or deleting one leaves the page under it alone. ``PDFViewer/save(_:mode:)`` writes annotations,
comments and stamps into the PDF. They're kept nowhere else, unless you sync or export them.

The engine draws each annotation and stores that picture, its appearance, in the PDF, so other apps show the same. What
another app drew stays as it is until you change how the annotation looks. From then on the engine draws it.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Annotations/CreateAndEditAnnotations")

The annotation plugin needs interaction. Reach it with ``PDFViewer/annotations(for:)``.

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

> Important: Listing gets slow with thousands of annotations: about a second for 1,000 and 19 for 4,000, spread over
> 100 pages on a Mac. List only the pages you show, with ``AnnotationFilter``. When you need them all, read the
> JSON of ``AnnotationCapability/export(refs:pages:)``, which took 0.2 seconds for 4,000.

``AnnotationCapability/get(_:)``,
``AnnotationCapability/list(_:)``,
``AnnotationCapability/selected()`` and
``AnnotationCapability/hitTest(at:on:)`` return
``AnnotationInfo``. It types what the engine keeps as text: `createdAt` and `modifiedAt` are
`Date?`, the subtype is an ``AnnotationSubtype``, colors are ``AnnotationColor``, and every
subtype except popup and widget has typed members of its own. `record` gives the generated
``AnnotationRecord`` back when you need a field the typed layer doesn't have.

A list is in drawing order, the bottom annotation first. ``AnnotationFilter`` narrows it to pages, or to
a subtype by the `rawValue` of its ``AnnotationSubtype``, such as `"free-text"`. Another spelling finds
nothing and doesn't throw. A list can hold more than what your users drew:

- Replies and review verdicts, which are hidden notes. A list for people should start from
  ``AnnotationThreadsCapability/threads()``.
- The popups another app saved.
- Kinds the engine has no reader for, such as sound or 3D. They read as
  ``AnnotationSubtype/unsupported``, and a save keeps them.

Form fields aren't in it. Their widgets belong to the form plugin: <doc:FormsAndSignatures>.

A document's annotations load by themselves when it opens, and later changes arrive on their own. Until they're in,
a list is empty: ``AnnotationCapability/whenSynced()`` waits for them.
``AnnotationCapability/status()`` tells without waiting: `idle`, `loading`, `ready`, `forbidden` when the user may not
read annotations, or `error`. ``AnnotationCapability/refresh()`` re-reads every annotation from the engine and waits
for it.

``AnnotationCapability/hitTest(at:on:)`` takes a point in page space and returns the topmost annotation there, or `nil`.
The handles of the selected one count as part of it. A shape without a fill answers only on its line, and hidden and
read-only annotations never do.

A list of your own reads again after each event, and jumps to a row with ``StageCapability/reveal(_:options:)``. The
same loop tells the user about an edit that wasn't saved:

@Snippet(path: "EmbedPDF/Snippets/Annotations/ListAnnotations")

## Create and edit

Every subtype the engine creates from a field bag has a typed draft, such as
``SquareAnnotationDraft``, ``LineAnnotationDraft`` or ``FreeTextAnnotationDraft``, and a patch
to match. A patch changes only the members you set. Stamps and file attachments have a patch
only, because creating one needs image or file bytes:
``AnnotationDraftsCapability/placeStamp(_:at:targetWidth:)`` and
``AnnotationDraftsCapability/createAttachment(_:at:on:)`` take those.

`create` ignores the style your user picked for a tool, and leaves the selection alone. Pass `tool:` to
fill in what the draft leaves out from that tool's defaults, and `select: true` to select the result.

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
"Checked " and a bold "twice" reads back `"Checked twice"` in `contents`. A line drawn 144 points
long with `intent: .value(.lineDimension)` and a scale of `1 in = 1 ft` reads back its scale in `measure` and
the label the engine works out from it, `"2.00 ft"`, in `contents`. Without the intent it stays a plain line
with no value. ``MeasurementCapability/createMeasurement(_:)`` sets both for you.

> Important: Each write is checked against the engine's schema. A scale needs its `x`, `distance`
> and `area` formats, or the write throws ``PDFError/Code/invalidInput`` ("Missing x formats").
> And `contents` passed beside `richText` has to equal its plain text, or it's refused the same
> way.

A link and a stamp have no `blendMode`. The engine writes a blend mode while it draws an
appearance, and it draws neither.

### Fields every kind has

``AnnotationCommonFields`` goes in a draft's or a patch's `common`:

| Member | What it is |
|---|---|
| `nm` | The annotation's name, unique on its page. The engine makes one. You can choose it in a draft, but one the page already has throws ``PDFError/Code/invalidInput`` and creates nothing. In a typed patch it's ignored, and in a JSON patch another name throws. |
| `subject` | A short label that PDF apps show with the comment. `.null` clears it. |
| `reply` | The annotation this one answers, or is grouped with. Both have to be on one page. |
| The flags | See Flags, below |

The page can't change. To put an annotation on another page, duplicate it there and delete the first.

In a tagged PDF, `structurePosition` in ``AnnotationInfo/fieldsJSON`` says where the annotation sits in the document's
logical structure, as a list of numbers. It's `null` for one that isn't tagged. The engine works it out, so
you can't write it.

### Change, move and clear

@Snippet(path: "EmbedPDF/Snippets/Annotations/ChangeAnnotations")

A member that can be empty is a ``Nullable``: `.null` clears it, and `nil`, or leaving it out, keeps it. A member you set
is replaced whole. Send all the points, dashes, line endings or rich text, not only what changed.

You can also change one key of ``AnnotationInfo/fieldsJSON`` and send all of it back. What reads the same is left alone, and
what only the engine writes, such as `ref`, `author` and the dates, is ignored:

```swift
var fields = try JSONSerialization.jsonObject(with: Data(info.fieldsJSON.utf8)) as? [String: Any] ?? [:]
fields["opacity"] = 0.5
let json = String(decoding: try JSONSerialization.data(withJSONObject: fields), as: UTF8.self)
try await annotations.update(info.annotationRef, json)
```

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

A `rect` of another size stretches the drawing. The line and its endings keep their size, so the `rect` you read afterwards
can differ a little from the one you sent. The `rect` as you read it changes nothing. One beside a new `box`, one without
a width or a height, or another size on a drawing
turned by anything but a quarter turn, throws ``PDFError/Code/invalidInput``.

No call works out the `box` or the points that put an annotation at a rectangle of your choice. To place a
copy somewhere, duplicate it, then set the copy's `rect` this way.

### Change the kind

Highlight, underline, squiggly and strikeout can become one another, and so can square and circle. The
annotation keeps its ref, replies, author and place in the order. Only a JSON update does it, because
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

``AnnotationCapability/duplicate(_:options:)`` copies annotations inside the document, by an offset, to
another page, or both. All the copies are one step to undo. A copy has the original's look, text, flags,
file and link, but its own ref and name, you as its author, and today's dates.

Without an `offset` in ``AnnotationDuplicateOptions``, a copy lies exactly on its original, where nobody sees it. The
offset is in page points. On another page, a copy keeps its distance from the page's top left corner. `select: true`
selects the copies.

Ask ``AnnotationCapability/canDuplicate(_:)`` before you offer a Duplicate button. It's `false` for an empty list, when the
user may not create annotations, and when one of them is locked or of a kind that can't be copied. `duplicate` itself
does copy a locked one, and the copy is locked too.

The `annotations` of the ``AnnotationDuplicateResult`` are in the order you named the originals, and a ref named twice is
copied twice.

Replies and verdicts don't come along, unless you name them. Copied with what they belong to, they point at the copy, so a
whole group makes a group of its own. A member of a group copied alone stands
alone. `droppedJson` lists what the engine had to leave out, as
`"[]"` when that's nothing: a kind it doesn't know, a popup without its annotation, or one field, such as a link's action
it can't create or a map's scale. <doc:ImportingAnnotations> has the reasons. An annotation from another app that the engine
can't make again, such as a text box in Calibri or a stamp without a picture, makes the whole call throw
``PDFError/Code/invalidInput`` instead; <doc:ImportingAnnotations> lists the usual ones. A single file over 50 MB can't be copied, and neither can more than 10,000
annotations or 50 MB in one call.

``AnnotationSelectionCapability/duplicate(offset:)`` copies what's selected, 10 points down and to the
right (or up and left where the page ends), and selects the copies. To carry annotations to another document, or store them apart from the
PDF, export them: <doc:ImportingAnnotations>.

Creating from the `fieldsJSON` of an annotation isn't a copy. Its `nm` comes along, which the page already has, so the call
throws ``PDFError/Code/invalidInput``, as it does for a kind or a value the engine can't write. A form field's box isn't copied by `duplicate` either: it throws
``PDFError/Code/invalidInput`` in design mode and ``PDFError/Code/notFound`` outside it. Use
``FormCapability/duplicateWidgets(_:options:)``, or `duplicate(offset:)` on a selection made in design mode.

### Delete

``AnnotationCapability/delete(_:history:)`` takes an annotation's replies, verdicts, popup and link with
it, and the parts grouped under it. One undo brings all of it back.

### When a change shows

A change shows at once and goes to the engine behind it. The call returns when the engine has taken it,
and ``AnnotationCapability/isPending(_:)`` says whether one is still on its way. When the engine refuses,
the change is taken back, the call throws, and `.writeFailed` arrives on
``AnnotationCapability/events``, which also covers what your user did by hand.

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

A dashed line takes both members, such as `borderStyle: .dashed, dashArray: [6, 3]`. With `dashArray` alone the line stays
solid, and keeps the pattern for when you make it `.dashed`. A pattern needs at least one length and none below 0, or
the call throws ``PDFError/Code/invalidInput``. Don't set it to `.null` on a dashed line: the engine then draws 3 on and 3
off, but Acrobat draws a solid line.

An ``AnnotationColor`` is `#rrggbb` and never holds transparency; that's what `opacity` is for. A highlight with
`blendMode: .normal` paints over the text, so give it an `opacity` of about 0.4 to keep the text readable.

## Mark text

A mark takes one ``Quad`` for each line it covers, and at least one, or the call throws ``PDFError/Code/invalidInput``. A
search match has them ready:

@Snippet(path: "EmbedPDF/Snippets/Annotations/MarkSearchMatches")

Pass the quads as you get them. Their corners are named as the text stands, so `upperLeft` is the start
of the letters' top edge even in turned text. Other apps store the corners in other orders, and the engine sorts them as it
reads. A mark over three lines is one annotation with three quads.
To move it to other text, patch `quadPoints`, which replaces them all.

For the text the user has selected, one call does it:

```swift
let marks = try await annotations.drafts.createFromSelection(tool: .highlight)
```

It makes one annotation on each page the selection covers (`.insertText`, below, makes one in all), with the tool's style, and returns an empty
list when nothing is selected. It skips pages whose text isn't loaded, without an error, so call
``SelectionCapability/ensureLoaded(_:)`` for each page before you mark a selection made in code, such as after
`selectAll()`. With dozens of pages, the returned list can leave out some of the new annotations, so read
``AnnotationCapability/list(_:)`` to find them all. It needs the selection plugin.

`tool:` takes a text-marking tool of your own too. The call clears the text selection; `clear: false` keeps it.

A mark stores where the text is, not what it says. If you want the words later, put them in `contents`
when you create it. PDF apps then show them as the mark's comment. For that, create the marks yourself from the selection's
quads:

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

A polyline needs two points and a polygon three. A polygon closes itself.

The line of a square or circle is drawn inside its `box`, so a thicker one doesn't make the shape bigger. Ink is drawn as a
smooth curve along its points, with round ends, and a stroke of one point as a dot. It needs a `strokeWidth` above 0 and at
least one stroke, none of them empty, and it has no `interiorColor`. Anything else throws ``PDFError/Code/invalidInput``.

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
  because a line or
  polyline can still draw as a hairline. A shape from another app whose file gives no color reads `nil`.
- Cloudy: `cloudyIntensity`, usually 1 or 2, on a square, circle or polygon. The bumps stick out past
  `box`, and `rect` makes room for them. They're always solid, so a dash pattern does nothing here. A polygon's
  `.polygonCloud` intent is a label and draws none.
- Turned: `rotation`, in degrees clockwise about the middle. Give the box or the points as they are
  before the turn, and move a turned shape by those too. `.null` straightens it. See Turned shapes, below.
- Highlighter: ink with `intent: .value(.inkHighlight)`, a wide `strokeWidth`, a light color and
  `blendMode: .multiply`. The intent is a label; the other three make the look.

A shape from another app can read `beveled` or `inset` as its border style. It draws solid, and you can't
set either one.

For readers who know PDF: the points are `/L`, `/Vertices` and `/InkList`, the endings `/LE`, the fill `/IC`, and a cloud
is `/BE` with `/RD`. The turn, and the box before it, are in `/EMBD_Metadata`, where the angle counts counterclockwise as PDF
angles do. A suggestion is `/IRT` with `/RT /Group`, `/IT /Replace` on the caret and `/IT /StrikeOutTextEdit` on the
strikeout.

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

## Attach a file

A file attachment is an icon on the page that holds a file:

@Snippet(path: "EmbedPDF/Snippets/Annotations/AttachFileToPage")

The icon is 24 points square with its top left corner at the point you give. ``FileAttachmentAnnotationPatch``
changes its `icon` (`.graph`, `.pushPin`, `.paperclip`, `.tag`), color, opacity and `rect`. A new one is a
yellow paperclip, and an icon from another app that isn't one of the four reads as `.pushPin`.

You can't replace the bytes of an attached file. Attach the new file and delete the old annotation. The
file's name can't be empty, and `rawModifiedAt` is `nil` for a file attached here.

The `name` is the only thing an ``AnnotationAttachmentFile`` needs besides the bytes. `mimeType` and `description`, which PDF
apps show beside the file, are optional, and the type is never guessed. ``AnnotationInfo/fileAttachment`` has the `file` with
its `sizeBytes`, its `md5` and its `rawCreatedAt`, which is when you attached it. A copy of the annotation keeps the file's
name, type, description and dates, and is drawn with the engine's own icon even where another app drew the original's.

The name, type and description can change, but only as JSON. Send all you want to keep, because a key you leave out is
removed, and without `name` the call throws ``PDFError/Code/invalidInput``:

```swift
try await annotations.update(
  attached, #"{"file":{"name":"totals-may.csv","mimeType":"text/csv","description":"May"}}"#)
```

These buttons attach a file the user picks, and save an attached one:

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
| `toggleNoView` | Flips `noView` while the pointer is over it |
| `locked` | People can't move, resize or delete it |
| `lockedContents` | People can't change its text |
| `readOnly` | People can't change it at all |
| `noZoom`, `noRotate` | Keeps its size, or stays upright, when the page doesn't |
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
it.

``AnnotationInfo/author`` is a name to show. The ids that permissions go by are in
``AnnotationInfo/fieldsJSON``: `userId` for the owner, `createdBy` and `modifiedBy`.
``AnnotationInfo/groupID`` is the owner's group of people, which has nothing to do with annotations
grouped on the page.

## Permissions

Reading takes `doc.annotate.read`, and ``AnnotationCapability/canRead()`` asks for it.
`doc.annotate.modify` allows everything else on every annotation. For less than that, give a viewer a
scope with an action and a filter:

@Snippet(path: "EmbedPDF/Snippets/Annotations/OwnAnnotationsOnly")

The actions are `create`, `update` and `delete`, and the filter is required: `annotations:create` alone
makes every open throw ``PDFError/Code/invalidInput``. `:self` covers what the viewer's own `userId` owns, so it needs an
identity with one. `:group=legal` covers a group's, and `:all` everybody's. <doc:Permissions> has the full
list.

| To do this | A user needs |
|---|---|
| Mark text | `annotations:create` and `doc.text.select`. Copying isn't needed. |
| Put the marked words in `contents` | `doc.text.copy` as well, to read them |
| Copy annotations | `annotations:create` |
| Attach a file | `annotations:create`, not `doc.attachments.modify` |
| Read an attached file, or export annotations | `doc.download` |

``AnnotationInfo/canUpdate`` and ``AnnotationInfo/canDelete`` answer for one annotation, for enabling
your buttons. They count the flags too: a locked annotation says `false`. Your code can still change it,
because flags bind people and permissions bind both.

## Links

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
``AnnotationThreadsCapability/clearLink(_:)`` removes it. Neither does anything on a link annotation.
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
``AnnotationCapability/updateSettings(_:)`` changes them while the app runs, in every open document.
``AnnotationCapability/resetSettings()`` goes back to what you built the viewer with. A key the engine
doesn't know is kept and does nothing, so check your spelling.

| Key | What it does | Default |
|---|---|---|
| `tools` | Changes the built-in tools or adds your own: <doc:AnnotationTools> | `[]` |
| `afterCreate` | After a tool draws: `select` the result, whether the `tool` stays active (`"stay"` or `"default"`), and `editText` to start typing in a new text box | `true`, `"stay"`, `true` |
| `editable` | What people may change by hand: `true`, `false`, or a list of subtypes | `true` |
| `snap`, `chrome` | Snapping, and the sizes and look of the handles | on |

<doc:AnnotationTools> goes through each one.

## Render and export

A page image has its annotations drawn in. For the page without them, render it with
`RenderPageOptions(includeAnnotations: false)`; <doc:Rendering> has the rest.

There's no call that renders one annotation as an image, or lists its rollover and pressed looks. To get
a few annotations as a PDF, make them a stamp and take its bytes:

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

``AnnotationCapability`` covers the document's annotations as a whole, and hands out four parts:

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

> Warning: Applying redactions doesn't make the file safe to share. What you removed can be recovered from
> a plain save. <doc:Redaction> shows what to share instead.

## In your interface

A `PDFReaderModel` with `.tools`, one of its default features, installs the interaction and
annotation plugins, and its ready session's `tools` is a `ToolModel` over them. Give it to
`EmbedPDFUI`'s `ToolPicker` to let the user pick a drawing or markup tool; <doc:GettingStarted>
shows one above the reader.

| ``AnnotationEvent`` | What it carries |
|---|---|
| `.created`, `.updated` | the annotation after the change, as ``AnnotationCapability/get(_:)`` returns it |
| `.deleted` | the page and the refs: the annotation's own first, then its replies and popup |
| `.reordered` | the page and all its annotations in the new order, from back to front |
| `.resynced` | the pages that were read again, or `all`, so you can list only those |

This list of what happened is built from the first three:

@Snippet(path: "EmbedPDF/Snippets/Annotations/ActivityLog")

For a list or an inspector of your own, use the ``AnnotationCapability`` itself. Read the rows with
``AnnotationCapability/list(_:)``, read them again after `.created`, `.updated`, `.deleted`,
`.reordered` and `.resynced` on ``AnnotationCapability/events``, and edit with
``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)``. `AnnotationModel`
in `EmbedPDFModels` holds only whether the user may read and create annotations, for enabling your
controls.
