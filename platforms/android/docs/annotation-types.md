# Annotation types

What each kind of annotation is made of: its fields, their defaults, and the parts that catch people
out. [Annotations](annotations.md) covers the calls every kind shares, such as `create`, `update`
and `delete`. The examples here need the `interaction` and `annotation` plugins, and use a started
`viewer`, an open `document` and a `page` ref in a suspend function.

## The kinds

| Kind | Draft | Tool |
|---|---|---|
| Highlight, underline, squiggly underline, strikeout | `HighlightAnnotationDraft`, `UnderlineAnnotationDraft`, `SquigglyAnnotationDraft`, `StrikeoutAnnotationDraft` | `HIGHLIGHT`, `UNDERLINE`, `SQUIGGLY`, `STRIKEOUT` |
| Caret, where text should go in | `CaretAnnotationDraft` | `INSERT_TEXT`; `REPLACE_TEXT` adds a strikeout |
| Rectangle, ellipse | `SquareAnnotationDraft`, `CircleAnnotationDraft` | `SQUARE`, `CIRCLE` |
| Line, open path, closed shape | `LineAnnotationDraft`, `PolylineAnnotationDraft`, `PolygonAnnotationDraft` | `LINE`, `POLYLINE`, `POLYGON` |
| Freehand drawing | `InkAnnotationDraft` | `INK`, `INK_HIGHLIGHT` |
| Text box, callout | `FreeTextAnnotationDraft` | `FREE_TEXT`, `FREE_TEXT_CALLOUT` |
| Note icon | `NoteAnnotationDraft` | `NOTE`, see [Comments and reviews](comments.md) |
| Link | `LinkAnnotationDraft` | `LINK` |
| Redaction mark | `RedactionAnnotationDraft` | `REDACT`, see [Redact a document](redaction.md) |
| Stamp | none, `drafts.placeStamp` | `STAMP`, see [Use stamps](stamps.md) |
| Attached file | none, `drafts.createAttachment` | `ATTACHMENT` |

Each draft has a patch of the same name, such as `CircleAnnotationPatch`, and stamps and attached
files have one too. The measuring tools make lines, polylines and polygons with a scale: see
[Measure on a page](measurements.md).

The engine draws what you create here. What another app drew stays as it is until you change how the annotation looks,
and from then on the engine draws it.

`list()` also returns kinds you can't create, such as a sound or a 3D model. Their `subtype` is
`AnnotationSubtype.UNSUPPORTED`. You get their position and common fields, and can't change them, although `canUpdate` says `true`. They stay in the PDF untouched when you save. A
note's popup window is listed as `POPUP`. Form fields are never in the list: read them with
[`viewer.form(document)`](forms-and-signatures.md).

## Fields every kind has

`contents` is the comment, and for a text box the text itself. The rest is in `common`:

<!-- sample: AnnotationTypes.kt#common -->
```kotlin
viewer.annotations(document).create(
    SquareAnnotationDraft(
        box = Rect(36.0, 36.0, 540.0, 720.0),
        contents = Nullable.Value("Drawing frame"),
        common = AnnotationCommonFields(
            nm = Nullable.Value(frameId),
            subject = Nullable.Value("Frame"),
            locked = true,
            print = false,
        ),
    ),
    page,
)
```

| Field | What it is |
|---|---|
| `nm` | The annotation's name, unique on its page. You get a fresh one if you leave it out. It can't change after the create: a typed patch leaves it out, and a new name in a JSON patch throws `invalid-input`. |
| `subject` | A short title, which some PDF apps show above the comment |
| `reply` | The annotation this one answers, or is grouped with: see [Comments and reviews](comments.md) |
| `groupId` | The group of people it belongs to, for [permissions by group](permissions.md#groups). Leave it out for your own group. You can change it later but not remove it. |

The others are flags. `print` is on for a new annotation and the rest are off.

| Flag | Effect when on |
|---|---|
| `print` | It prints with the page. An annotation without it shows on screen only. |
| `hidden` | It isn't shown or printed |
| `noView` | It isn't shown on screen, but may print |
| `invisible` | It isn't shown by an app that doesn't know its kind |
| `readOnly` | People can't select or change it |
| `locked` | People can't move, restyle or delete it, and can still select it |
| `lockedContents` | People can't change its text, or make it bold, italic or underlined |
| `noZoom`, `noRotate` | Meant to keep its size as the page zooms in past 100%, or stay upright as the page turns. Taps follow them here, but the picture of the page [doesn't](#note-and-file-icons) |
| `toggleNoView` | Some events turn `noView` around |

Flags stop people, not code: see [What people may change](annotations.md#what-people-may-change).
The Android library doesn't print, so `print` counts in the app that prints your file. Annotations from other apps can
have it off, so set it on those that should be on paper.

In a PDF that's tagged for screen readers, an annotation can have a place in the document's structure. Its
`fieldsJson` gives it as `structurePosition`: a list of positions, one for each level of the tree from the top, so
sorting by it gives the reading order. It's `null` for an annotation that isn't tagged, and every one you add here
is like that. You can't set it.

### Note and file icons

Notes and attached files placed with a tool have `noZoom` and `noRotate` on. Other apps then draw the icon at
one size, upright. The pictures of the pages here draw it larger as the page zooms in, like everything else, while
the part that takes a tap keeps its size, at the icon's top left, whatever the flags say. So past 100% a tap can
miss an icon it's on. When a tap selects nothing, pass its point to `viewer.annotations(document).hitTest`, which
goes by the icon as drawn, and select what it returns.

## Style fields

Each kind's draft has the ones that apply to it.

| Field | What it is | Default from code |
|---|---|---|
| `color` | The line, or the mark on text | `#ff0000`; `#ffff00` for a highlight, a note and an attached file; `#000000` for an underline, a squiggly line, a strikeout and a text box's border |
| `interiorColor` | The fill, or the fill of a closed line ending | none |
| `opacity` | 0 to 1, for the whole annotation | 1 |
| `strokeWidth` | The line's width in points | 1 |
| `borderStyle` | `SOLID` or `DASHED` | `SOLID` |
| `dashArray` | Dash and gap lengths in points. It shows only with `borderStyle = DASHED`: on a `SOLID` border it's kept and draws nothing. Don't clear it on a dashed border: the engine then draws 3 on and 3 off, but Acrobat draws the line solid. | `[3, 3]` when dashed |
| `cloudyIntensity` | How large the bumps of a cloudy border are, above 0, usually 1 or 2. `Nullable.Clear` makes it straight again. The border is always solid, whatever `borderStyle` says. Rectangles, ellipses, polygons and text boxes only. A text box keeps the value, but its border is drawn as a plain line. | no cloud |
| `rotation` | Degrees clockwise as you see it on the page, like every `rotation` in the library | none |
| `blendMode` | How it mixes with the page under it | `NORMAL`; `MULTIPLY` for a highlight, so the text stays readable. A `NORMAL` highlight paints over the words: give it an `opacity` of about 0.4. |

A color has no transparency of its own, so use `opacity`. On a shape, `color = Nullable.Clear`
leaves out the line, and `color` reads `null`. The shape keeps its `strokeWidth`: the fill stops where the middle of the
line would be, and a new color brings the line back. Ink without a color draws nothing. `strokeWidth = 0.0` leaves the
line out of closed shapes only, and a line or a polyline can still draw as a hairline. A file from another app can read
back a `beveled` or `inset` border, which is drawn solid and which you can't write.

> Note: These defaults are for a draft you create from code. The tools have their own, brighter
> ones: `SQUARE` draws a `#e5484d` line 6 points wide. To start a draft from a tool's style, pass
> `tool = ToolId.SQUARE` to `create`. What the draft sets still wins.

## Mark text

The easy way is from the user's selection, as in
[Create, read and update annotations](annotations.md#create-read-and-update-annotations). That needs
the `selection` plugin and `doc.text.select`. It doesn't need the right to copy text, unless you
also keep the words:

<!-- sample: AnnotationTypes.kt#keep-text -->
```kotlin
val annotations = viewer.annotations(document)
// Read it first: createFromSelection clears the selection. Needs doc.text.copy.
val quoted = viewer.selection(document).readText()
for (ref in annotations.drafts.createFromSelection(ToolId.HIGHLIGHT)) {
    annotations.update(ref, HighlightAnnotationPatch(contents = Nullable.Value(quoted)))
}
```

From code, `quadPoints` takes one `Quad` per line of text, so a single highlight can cover a whole
paragraph. An empty list throws `invalid-input`. The mark's `rect` is the box around them all. Take them from a search hit's segments or from `selection.segments(page)`. If you build
one yourself, `upperLeft` and `upperRight` are the start and end of the line's top edge as the text
reads, and `lowerLeft` and `lowerRight` those of its bottom edge. You read them back that way too, whatever order the
app that made the mark used.

A mark doesn't follow its text and can't be dragged. To cover other words, send new `quadPoints` in
a patch. They replace the old ones.

### Suggest a change to the text

A caret marks where words should go in, and its `contents` are the words. To suggest a replacement,
`REPLACE_TEXT` strikes the selected text out and puts a caret after it:

<!-- sample: AnnotationTypes.kt#suggest -->
```kotlin
val annotations = viewer.annotations(document)
// Strikes the text out and puts a caret after it. The ref is the caret's.
for (ref in annotations.drafts.createFromSelection(ToolId.REPLACE_TEXT)) {
    annotations.update(ref, CaretAnnotationPatch(contents = Nullable.Value(newWords)))
}
```

The two are one group, so people select and delete them together. Neither can be moved. `ToolId.INSERT_TEXT` makes
only the caret, at the end of the selection. Nothing changes the page's own text: a suggestion is a
comment for whoever edits the original.

Without a selection, create the parts yourself. The two intents and the strikeout's `reply` are what make PDF apps
treat them as one suggestion:

<!-- sample: AnnotationTypes.kt#suggest-from-code -->
```kotlin
val annotations = viewer.annotations(document)
// An insertion: a caret that stands at the bottom of the line, centered between the two letters.
annotations.create(
    CaretAnnotationDraft(box = Rect(at.x - 4, at.y - 8, 8.0, 8.0), contents = Nullable.Value("not ")),
    page,
)
// A replacement: a caret with the new words at the end of the old ones, and the old ones struck out.
val end = oldText.lowerRight
val caret = annotations.create(
    CaretAnnotationDraft(
        box = Rect(end.x - 4, end.y - 8, 8.0, 8.0),
        intent = Nullable.Value(AnnotationCaretIntent.REPLACE),
        contents = Nullable.Value(newWords),
    ),
    page,
)
annotations.create(
    StrikeoutAnnotationDraft(
        quadPoints = listOf(oldText),
        intent = Nullable.Value(AnnotationStrikeoutIntent.STRIKEOUT_TEXT_EDIT),
        common = AnnotationCommonFields(reply = Nullable.Value(AnnotationReply(caret, AnnotationReplyType.GROUP))),
    ),
    page,
)
```

The caret carries the suggestion: its words, author, replies and review states. The strikeout is only a part of it.
In the PDF the strikeout has `/IRT` with `/RT /Group` and `/IT /StrikeOutTextEdit`, and the caret has `/IT /Replace`.

## Draw shapes and lines

<!-- sample: AnnotationTypes.kt#shapes -->
```kotlin
val annotations = viewer.annotations(document)
val red = AnnotationColor("#d0021b")
// Filled, with no line around it: Clear removes the color a shape has by default.
annotations.create(
    CircleAnnotationDraft(
        box = Rect(72.0, 72.0, 120.0, 80.0),
        color = Nullable.Clear,
        interiorColor = Nullable.Value(AnnotationColor("#ffe9a8")),
        opacity = 0.5,
    ),
    page,
)
annotations.create(
    LineAnnotationDraft(
        start = Point(220.0, 72.0),
        end = Point(320.0, 140.0),
        color = Nullable.Value(red),
        strokeWidth = 2.0,
        // interiorColor fills a closed ending.
        interiorColor = Nullable.Value(red),
        lineEndings = AnnotationLineEndings(AnnotationLineEnding.NONE, AnnotationLineEnding.CLOSED_ARROW),
    ),
    page,
)
// Dashes of 6 points with gaps of 3.
annotations.create(
    PolylineAnnotationDraft(
        vertices = listOf(Point(72.0, 200.0), Point(140.0, 240.0), Point(220.0, 200.0)),
        borderStyle = AnnotationBorderStyle.DASHED,
        dashArray = Nullable.Value(listOf(6.0, 3.0)),
    ),
    page,
)
// A cloudy border, as reviewers draw around a revision.
annotations.create(
    PolygonAnnotationDraft(
        vertices = listOf(Point(260.0, 200.0), Point(400.0, 200.0), Point(400.0, 290.0), Point(260.0, 290.0)),
        cloudyIntensity = Nullable.Value(2.0),
    ),
    page,
)
```

A polyline needs at least 2 points and a polygon at least 3. Read from a file, their points and those of ink keep the file's order. An empty dash list throws
`invalid-input`. The line of a rectangle or an ellipse is drawn inside its `box`, so a thicker one doesn't make the
shape bigger.

The line endings are `SQUARE`, `CIRCLE`, `DIAMOND`, `OPEN_ARROW`, `CLOSED_ARROW`, `BUTT`, `SLASH`,
`REVERSED_OPEN_ARROW`, `REVERSED_CLOSED_ARROW` and `NONE`. `interiorColor` fills the square, circle,
diamond and closed arrows. Without it they're outlines. `BUTT` is a short line across the end, `SLASH` a slanted one,
and the reversed arrows point back along the line. Endings grow with the line: the sides of an arrowhead are 9 times
the `strokeWidth` long. A line or polyline has none unless you set `lineEndings`. A patch sets both ends at once, so
repeat the one you keep.

Two intents are only labels for other apps and draw nothing: `AnnotationLineIntent.LINE_ARROW`, where the arrowhead
comes from `lineEndings`, and `AnnotationPolygonIntent.POLYGON_CLOUD`, where the bumps come from `cloudyIntensity`.

For readers who know PDF: the points are `/L`, `/Vertices` and `/InkList`, the endings `/LE`, the fill `/IC`, and a
cloud `/BE` with `/RD`. An empty `/C` is a shape without a line.

### Draw ink from points

If your app records a pen itself, pass the strokes:

<!-- sample: AnnotationTypes.kt#ink -->
```kotlin
viewer.annotations(document).create(
    InkAnnotationDraft(
        inkList = strokes, // one list of page-space points per stroke
        color = Nullable.Value(AnnotationColor("#1f6feb")),
        strokeWidth = 3.0,
    ),
    page,
)
```

`strokeWidth` has to be above 0 here. Ink has no fill, and no pressure: a stroke has one width. It's drawn as a smooth
curve along its points, with round ends, and a stroke of one point as a dot. An empty `inkList`, or a stroke without
points, throws `invalid-input`.

For a highlighter stroke, start from the highlighter tool:

<!-- sample: AnnotationTypes.kt#ink-highlighter -->
```kotlin
viewer.annotations(document).create(
    InkAnnotationDraft(inkList = strokes, intent = Nullable.Value(AnnotationInkIntent.INK_HIGHLIGHT)),
    page,
    tool = ToolId.INK_HIGHLIGHT, // its color, width and blend mode
)
```

### Turned shapes

`rotation` turns a shape clockwise about its middle, as it shows on the page. `box` is the shape
before the turn. `rect`, which the typed drafts and patches don't take, is the upright rectangle around the result,
line width and cloud included. So use `box` to resize, and `rect` to place something beside it. `Nullable.Clear`
straightens a shape where it is. The file keeps the box and the angle in `/EMBD_Metadata`, and counts the angle
counterclockwise there, as PDF does.

At a quarter turn you can also create a rectangle, an ellipse, a text box or a caret by where it stands:

<!-- sample: AnnotationTypes.kt#turned-box -->
```kotlin
// Stands 40 wide and 160 high. JSON only: the typed drafts take the `box` before the turn.
viewer.annotations(document).create(
    """{"subtype": "square", "rect": {"x": 100, "y": 100, "width": 40, "height": 160}, "rotation": 90}""",
    page,
)
```

The engine works out the `box`. At any other angle than 0, 90, 180 or 270 a create without a `box` throws
`invalid-input`, because many boxes stand in the same `rect`. When you give both, the `box` counts. A stamp can't be created from
JSON: [`placeStamp`](stamps.md#place-a-picture) takes a center and a `rotation`.

Lines, polylines, polygons and ink take a `rotation` too, about the middle of the box around their points. They read back
with their points before the turn, and no call gives the points as the page
shows them. After another app has moved a turned one, its points read as drawn and its `rotation` is `null`. To get those, turn each point clockwise by `rotation` about the middle of the box around all of the
annotation's points, the strokes of an ink drawing taken together. With that middle at (cx, cy) and the angle r, a point
(x, y) lands at cx + (x - cx) cos r - (y - cy) sin r and cy + (x - cx) sin r + (y - cy) cos r. `cos` and `sin` in
Kotlin take radians, so convert the degrees first.

## Text boxes

<!-- sample: AnnotationTypes.kt#text-box -->
```kotlin
val box = viewer.annotations(document).create(
    FreeTextAnnotationDraft(
        box = Rect(72.0, 72.0, 200.0, 48.0),
        contents = Nullable.Value("Approved for construction"),
        fontFamily = "times-bold",
        fontSize = 14.0,
        fontColor = AnnotationColor("#0b3d2e"), // the text
        color = AnnotationColor("#2e7d32"), // the border
        interiorColor = Nullable.Value(AnnotationColor("#e8f5e9")), // the fill
        textAlign = AnnotationTextAlignment.CENTER,
        verticalAlign = AnnotationVerticalAlignment.MIDDLE,
    ),
    page,
)
```

The three colors are easy to mix up: `fontColor` is the text, `color` the border and `interiorColor`
the fill. In a callout `color` is the line and its ending as well. You get black 12 point Helvetica, left and top aligned, in a 1 point black border and no
fill. `strokeWidth = 0.0` removes the border.

The text starts twice the border's width inside the box and wraps there. Text that doesn't fit is
cut off, in the file too, and the box doesn't grow. `\n` starts a new line, and `contents` reads back with `\n` for each.

`textAlign` is `LEFT`, `CENTER`, `RIGHT` or `JUSTIFY`, and `verticalAlign` is `TOP`, `MIDDLE` or `BOTTOM`. `JUSTIFY`
shows here, but PDF apps that ignore rich text show it left aligned. PDF has no field for `verticalAlign`, so another app
shows the text where it's drawn here, and moves it to the top once somebody edits the box there.

To let people type on the page, see
[Edit free text on the page](annotations.md#edit-free-text-on-the-page).

### Fonts

`fontFamily` takes one of these 14 names. Any other throws `invalid-input`.

| Family | Names |
|---|---|
| Helvetica | `helvetica`, `helvetica-bold`, `helvetica-oblique`, `helvetica-bold-oblique` |
| Times | `times-roman`, `times-bold`, `times-italic`, `times-bold-italic` |
| Courier | `courier`, `courier-bold`, `courier-oblique`, `courier-bold-oblique` |
| Symbols | `symbol`, `zapf-dingbats` |

The library draws them with fonts of its own, so they look the same on every device. Every PDF app has them, so nothing
is embedded in the file, and there's no setting for how much of a font to embed.

The same names go for redaction labels and form fields. For a font picker, take the names
and their labels from `tools.properties(ToolId.FREE_TEXT)`: they're the `options` in the `propertyJson` of
its `fontFamily` property. [Set tool defaults and build a style
panel](annotations.md#set-tool-defaults-and-build-a-style-panel) shows how to read them.

> Important: You can't add a font of your own, and there's no fallback font. A character the font
> doesn't have is drawn as an empty box. These fonts have no Hebrew, Arabic, Chinese, Japanese or
> Korean, so new text in those scripts comes out as boxes. `contents` keeps the real text, and no
> call tells you which characters are missing.

If your users write in those scripts, draw the text with Android and
[place it as a picture](stamps.md#place-a-picture). It looks right everywhere, but nobody can edit
it as text.

The library also can't list the fonts a document has or say whether their license allows editing. A
run of [rich text](#style-part-of-the-text) can name a TrueType or OpenType font that's embedded in
the document. It's used only if:

- its license flags allow editing
- it still has its Unicode character table, which many PDFs leave out of the fonts they embed
- it has every character of all the text in the box that asks for that font in the same weight and slant

Otherwise all of that text is drawn in another font, usually Helvetica, and no call tells you. This is easy to run into
when somebody edits a box from another app. Most PDFs embed only the characters they use, so one new letter can send the
whole box to Helvetica.

A bold or italic run needs the bold or italic face of that font in the document too. If only the regular one is
embedded, the run is drawn in that, neither bold nor italic.

New text is drawn without kerning or ligatures, as Acrobat draws the text of annotations, and there's no setting to turn
them on.

Text that's already on the page is another matter. An embedded font draws as it should. For one the
PDF only names, the viewer uses a built-in font for the standard names, and otherwise a device font
that matches the name, or a built-in one when none does. Chinese, Japanese and Korean then depend on
the device, and on the PDF saying which of them it uses. A character the substitute lacks is drawn
from a stand-in for Arial, and left blank if that lacks it too. There's no setting for this. If you
make the PDFs, embed their fonts.

### Callouts

A callout is a text box with a line to the spot it's about.

<!-- sample: AnnotationTypes.kt#callout -->
```kotlin
val annotations = viewer.annotations(document)
val callout = annotations.create(
    FreeTextAnnotationDraft(
        box = Rect(300.0, 80.0, 160.0, 40.0),
        contents = Nullable.Value("Check this dimension"),
        // From the point it's about, over a bend, to the box.
        calloutLine = Nullable.Value(
            AnnotationCalloutLine.Kneed(from = Point(180.0, 200.0), knee = Point(260.0, 100.0), to = Point(300.0, 100.0)),
        ),
        lineEnding = Nullable.Value(AnnotationLineEnding.OPEN_ARROW),
    ),
    page,
)

// A plain box again: both members, in one patch.
annotations.update(
    callout,
    FreeTextAnnotationPatch(
        intent = Nullable.Value(AnnotationFreeTextIntent.FREE_TEXT),
        calloutLine = Nullable.Clear,
    ),
)
```

`AnnotationCalloutLine.Straight` leaves out the bend. When you move or turn the box without giving a
line, the end at the box follows it.

`box` is only the text box, and `rect` takes in the line and its arrow too. `lineEnding` is drawn at the point the
callout is about, and there's none by default.

A draft with a `calloutLine` gets the callout intent by itself. To turn a plain box into a callout later, send both in
one patch: `calloutLine`, and `intent = Nullable.Value(AnnotationFreeTextIntent.FREE_TEXT_CALLOUT)`. The line without
that intent throws `invalid-input`. `freeText.intent` tells the two apart: `free-text-callout` or `free-text`. A box
another app made as a typewriter reads `free-text-typewriter` and keeps it. You can't create one.

### Style part of the text

`richText` holds paragraphs, and each paragraph holds runs of text with their own style:

<!-- sample: AnnotationTypes.kt#rich-text -->
```kotlin
val annotations = viewer.annotations(document)
annotations.update(
    ref,
    FreeTextAnnotationPatch(
        richText = AnnotationRichText(
            paragraphs = listOf(
                AnnotationRichText.Paragraph(
                    listOf(
                        AnnotationRichText.Run("Do "),
                        AnnotationRichText.Run(
                            "not",
                            mapOf("weight" to JsonPrimitive(700), "color" to JsonPrimitive("#d0021b")),
                        ),
                        AnnotationRichText.Run(" scale this drawing"),
                    ),
                ),
            ),
        ),
    ),
)

for (paragraph in annotations.get(ref)?.freeText?.richText?.paragraphs.orEmpty()) {
    for (run in paragraph.runs) println("${run.text}: ${run.style.orEmpty()}")
}
```

A run lists only what differs from the box. The optional `body` is the style of the whole box, and a
paragraph can have `properties` of its own. `freeText.fontFamily` and `fontSize` read the box's style, whatever single
runs use. Acrobat keeps styled text the same way, so it shows the same bold, colors and sizes.

| Key | Value | Where |
|---|---|---|
| `family` | one of the [14 names](#fonts), which sets weight and slant too, a common name such as `Arial` or `Times New Roman`, or the family name of a font in the document, such as `Roboto`. Any other draws in Helvetica and still reads back as you wrote it. | body, run |
| `weight` | 700 for bold, 400 for regular | body, run |
| `italic` | `true` or `false` | body, run |
| `size` | points | body, run |
| `color` | `"#rrggbb"` | body, run |
| `decoration` | `["underline"]`, `["line-through"]` or both | body, run |
| `script` | `"normal"`, `"sub"` or `"super"` | body, run |
| `letterSpacing` | extra points after each character, 0 for normal | body, run |
| `horizontalScale` | how wide the letters are, as a factor: 1 for normal | body, run |
| `align` | `"left"`, `"center"`, `"right"` or `"justify"` | body, paragraph |
| `dir` | the reading direction, `"ltr"` or `"rtl"` | body, paragraph |

What a change through `annotations.update` does to the styles depends on what you send:

| You send | The text | The styles |
|---|---|---|
| `contents` | is replaced | the box's style stays, the runs' styles are gone |
| `richText` without `body` | is replaced | the box's style stays, the runs are the new ones |
| `richText` with `body` | is replaced | all new. A key you leave out of `body` goes back to its default. |
| `fontFamily`, `fontSize`, `fontColor`, `textAlign` | stays | changes the box. A run with a style of its own keeps it. |

If one patch has both, `fontFamily`, `fontSize`, `fontColor` and `textAlign` win over the same keys in `body`.
`selection.update` with a font, size or color for the whole box also removes the one that single words
had.

For readers who know PDF: `contents` is `/Contents`, `richText` is `/RC` and `/DS`, the border color is in `/DA`, the
fill is `/C`, a callout's line is `/CL`, and `verticalAlign` is in `/EMBD_Metadata`.

### Turned text boxes

`rotation` works as it does for shapes. Acrobat turns text boxes by quarters only: it shows another
angle, but may straighten the box when somebody edits it there.

## Links

A link annotation is an area people can tap. To put a link on an existing highlight or shape
instead, which a tap doesn't follow under the default tool, see [Attach a link](annotations.md#attach-a-link).

<!-- sample: AnnotationTypes.kt#links -->
```kotlin
val annotations = viewer.annotations(document)
annotations.create(
    LinkAnnotationDraft(
        rect = Rect(72.0, 100.0, 180.0, 16.0),
        // The top left corner of the view, at twice the size.
        target = AnnotationLinkTarget.Goto(PageDestinationXyz(chapter, x = 0.0, y = 240.0, zoom = 2.0)),
    ),
    page,
)
annotations.create(
    LinkAnnotationDraft(
        rect = Rect(72.0, 124.0, 180.0, 16.0),
        target = AnnotationLinkTarget.Uri("https://example.com/terms"),
    ),
    page,
)
```

A new link has no border or color, so nothing on the page shows where it is. The destinations:

| Destination | Shows |
|---|---|
| `PageDestinationFit(page)` | the whole page |
| `PageDestinationXyz(page, x, y, zoom)` | that point at the top left. `zoom` is a factor: 1.5 is 150%. |
| `PageDestinationFitH(page, y)`, `PageDestinationFitV(page, x)` | the page's full width from `y` down, or its full height from `x` on |
| `PageDestinationFitR(page, x, y, width, height)` | that area |
| `PageDestinationFitB(page)`, `PageDestinationFitBh(page, y)`, `PageDestinationFitBv(page, x)` | like `Fit`, `FitH` and `FitV`, fitted to the page's content instead of the page. This viewer uses the whole page for them. |

The coordinates are those of the page the link goes to. A page the document doesn't have throws `not-found`. `null` for a coordinate or a zoom keeps what the reader has now. `AnnotationLinkTarget.Named` takes
`NEXT_PAGE`, `PREVIOUS_PAGE`, `FIRST_PAGE` or `LAST_PAGE`.

To make a link do nothing, patch it with `LinkAnnotationPatch(target = Nullable.Clear)`. The area stays. A draft always
needs a target.

A link in a file can also run a script, start a program or open another file. The engine keeps such
a link and never runs it. Moving or editing the link keeps the action too. A new `target` replaces all of it, with any
steps that followed the first. You can't create one, and a copy or an import leaves the action out. What
your app does with a tapped link is in [Handle links and actions](links-and-actions.md). Links need
the same permissions as other annotations.

## Attached files

<!-- sample: AnnotationTypes.kt#attach -->
```kotlin
val annotations = viewer.annotations(document)
val ref = annotations.drafts.createAttachment(
    AnnotationAttachmentFile(
        bytes = csv,
        name = "loads.csv",
        mimeType = "text/csv",
        description = "Load table for this floor",
    ),
    point = Point(500.0, 60.0),
    page = page,
)
annotations.update(
    ref,
    FileAttachmentAnnotationPatch(icon = AnnotationFileAttachmentIcon.GRAPH, color = AnnotationColor("#1f6feb")),
)

val file = annotations.get(ref)?.fileAttachment?.file
println("${file?.name}, ${file?.sizeBytes} bytes")
val bytes = annotations.drafts.readAttachment(ref)
```

The file needs a name. `mimeType` and `description` are optional, and the type is never guessed: without one,
`file.mimeType` reads `null`. For one the user picked, `AnnotationAttachmentFile(resolver, uri)` reads it,
up to 64 MiB. From code, the icon is 24 by 24 points with `point` at its top left. The `ATTACHMENT`
tool places one of 20 by 20 with the tap in its middle. Zoomed in, it's drawn larger than
[the part that takes a tap](#note-and-file-icons). It's
one of `PAPERCLIP`, `PUSH_PIN`, `GRAPH` and `TAG`, a yellow paperclip unless you change it, and an
icon it doesn't know from another app reads as `PUSH_PIN`.

`file` also has the MIME type, the description, an MD5 and two dates. `createdAt` is when it was attached, and
`modifiedAt` is `null` for a file attached here. Files from other apps often
leave the dates out, and they're `null` then. `fileAttachment.file` is `null` itself when another app attached no file,
so check it first. `readAttachment` needs `doc.download`. Attaching needs
the right to create annotations, not `doc.attachments.modify`.

A button that saves the file where the user says:

<!-- sample: AnnotationTypes.kt#save-attached -->
```kotlin
@Composable
fun SaveAttachedFile(session: PdfReaderModel.Session, ref: AnnotationRef) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult // the user backed out
        scope.launch {
            try {
                val bytes = session.viewer.annotations(session.document).drafts.readAttachment(ref)
                withContext(Dispatchers.IO) {
                    val out = context.contentResolver.openOutputStream(uri, "wt") ?: throw IOException("can't write $uri")
                    out.use { it.write(bytes) }
                }
            } catch (e: PdfException) {
                Log.w("Reader", e.detail) // no doc.download, say. The new file stays empty.
            } catch (e: IOException) {
                Log.w("Reader", "not saved", e)
            }
        }
    }
    BasicText(
        "Save file",
        Modifier
            .clickable {
                scope.launch {
                    try {
                        val file = session.viewer.annotations(session.document).get(ref)?.fileAttachment?.file ?: return@launch
                        // The name comes from the PDF and can hold a path: keep the last part.
                        save.launch(file.name.substringAfterLast('/').substringAfterLast('\\').ifBlank { "attachment" })
                    } catch (e: PdfException) {
                        Log.w("Reader", e.detail)
                    } catch (e: ActivityNotFoundException) {
                        Log.w("Reader", "no app for choosing a file", e) // some managed devices
                    }
                }
            }
            .padding(12.dp),
    )
}
```

The name, type and description can change, but only as JSON:
`annotations.update(ref, """{"file": {"name": "loads-2.csv", "mimeType": "text/csv"}}""")`. Send all you want to
keep: a member you leave out of `file` is removed, as the description is here, and without `name` the call throws
`invalid-input`.

You can't replace the bytes: delete the annotation and attach the new file. `duplicate` copies an
attachment with its file, up to [50 MiB](import-export.md#limits). The file keeps its name and dates, and the icon is
drawn anew, in this library's look. To copy one into another document,
[export it and import it there](import-export.md).

A PDF can also hold files that belong to the document and not to a page. The attachment plugin's
`files()` lists both, and each entry's `home` says which it is. See
[Read and add attachments](document-structure.md#read-and-add-attachments).

## Draw a page without its annotations

Pass `includeAnnotations = false` when you render: see
[What the picture includes](viewing.md#what-the-picture-includes). You can't render one annotation
as an image, nor the states of a check box or radio button: draw those yourself from the field's value. For a drawing of annotations alone, make a one-page PDF of those on a page, as
[Get a stamp's drawing](stamps.md#get-a-stamps-drawing) does. Its `createAsset` takes several refs,
of any kind, and needs the `stamp` plugin and `doc.download`.
