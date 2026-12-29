# Drawing tools

The `Annotation` plugin brings the tools your users draw, type and measure with. The packages ship no
views, so your app draws the toolbar and forwards the pointer, and the plugin does the rest.
Install `Interaction` beside `Annotation`.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, `document`, an open
<xref:EmbedPDF.DocumentInfo>, `annotations`, its <xref:EmbedPDF.AnnotationCapability>, and `page`, the
<xref:EmbedPDF.PageRef> of one of its pages.

## Activate a tool

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#activate)]

<xref:EmbedPDF.Models.ToolModel> does the same for a toolbar you bind to, with the active tool and
the usable ones as properties.

| Tool | A drag makes | A click makes |
|---|---|---|
| `Square`, `Circle` | A shape of that size | One of 80 by 60 points |
| `Line` | A line | One 80 points long |
| `Polygon`, `Polyline` | | One corner; a double-click finishes |
| `Ink`, `InkHighlight` | A stroke | |
| `InkEraser` | [Erases ink](annotations.md#erasing-ink) | The same |
| `FreeText` | A text box, open for typing | One of 180 by 40 points, open for typing |
| `FreeTextCallout` | | Three clicks: what it points at, the bend, the text box |
| `Highlight`, `Underline`, `Strikeout`, `Squiggly` | A mark on the text it passes | A double-click marks a word |
| `InsertText`, `ReplaceText` | A caret after the text, with a strikeout for a replacement | A double-click does the same for a word |
| `Note`, `Stamp`, `Attachment` | The same as a click | An icon of 20 by 20 points for a note or a file, or a picture of its own size: a point for each pixel, or 150 by 150 points for a PDF |
| `Link` | A link area | |
| `Redact` | A mark, see [Redaction](redaction.md) | A double-click marks a word |
| `Distance`, `Perimeter`, `Area`, `Calibrate` | See [Measure](#measure) | |

A clicked shape, icon or picture has its middle on the click, and a text box its top left corner.

A press on an annotation that's already there selects or moves it instead, so a shape can't be
started on top of one. A shape with no fill counts only on its line, until it's selected. The
exceptions are `InkEraser`, `Calibrate`, `Zoom` and `Snapshot`, and the later clicks of a shape
that's already begun.

A link drawn with the `Link` tool leads nowhere yet: its `Target` is `null`. Ask your user for the
target when `Created` comes, and set it with `UpdateLinkAsync` on the selection.

Activating a tool that marks text, such as `Underline`, marks the text that's selected at that
moment, and clears the selection. The button then changes the document as it's pressed.

The text markup tools need the `Selection` plugin. `Stamp` and `Attachment` ask your app for the
bytes, see [Let the tool ask for a file](stamps.md#let-the-tool-ask-for-a-file).

### Forward the pointer

A tool sees only what your view sends it. <xref:EmbedPDF.Models.StageReaderModel> forwards presses,
moves and releases when you [report them to it](viewing.md#with-stagereadermodel), but never a
double-click. For those, and in a view of your own, send every press, move and release to the hub,
moves with no button down included. The text markup tools also need each page's [text
loaded](viewing.md#with-stagereadermodel) before the press. `onPage` is the point in page space and
`pixelsPerPoint` how large the page is drawn:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#forward-pointer)]

Give `Scale`, `Zoom` and `Rotation`. The tools use them to size what can be grabbed, and to place
text and stamps upright on a page that's shown turned.

`GetCursorAsync` on <xref:EmbedPDF.InteractionCapability> names the pointer shape to show, by its CSS
name such as `crosshair`. Map it to your framework's cursors, and ask again on
<xref:EmbedPDF.InteractionEvent.CursorChanged>. These are the names to map:

| Name | When |
|---|---|
| `default` | The default tool over an empty part of the page, and the text markup tools |
| `text` | Over text that can be selected |
| `crosshair`, `copy` | A tool that draws, and `Stamp` |
| `pointer`, `move` | Over an annotation, and over a selected one that can move |
| `nwse-resize`, `nesw-resize`, `ns-resize`, `ew-resize` | Over a handle that resizes, by the direction it pulls |
| `grab`, `grabbing` | Over the handle that turns the selection, and with the hand tool, `grabbing` while it drags |
| `zoom-in`, `zoom-out` | The zoom tool, `zoom-out` while Alt is down |

While a polygon, polyline, callout or distance is being made, the tool's own name stays, also over an
annotation.

[A tool of your own](#make-a-tool) can have any name as its `cursor`, such as `my-pen`, for which your
map shows a picture.

#### On a touch screen

Set `PointerType` to `PointerKind.Touch`. The areas that grab a handle are then twice as wide.

One finger can't both draw and scroll. `Touch` on each tool from `GetToolsAsync` on
<xref:EmbedPDF.InteractionCapability> says which it's for: with `Draw`, send its drag to the hub, and
with `Tap` or `null`, let the drag scroll and send only a tap. `Note`, `Stamp` and `Attachment` are
`Tap`, and the other drawing tools `Draw`. Keep two fingers for scrolling and zooming whatever the
tool, or your user can't move the page while drawing. If a second finger lands after the first has
begun to draw, send `PointerPhase.Cancel` for the first.

With the default tool, a finger scrolls unless it lands on something it can drag. Before you start to
scroll, ask `WouldClaimTouchAsync` with the press: it answers `true` on a handle of the selection and
on a selected annotation that can move.

### What the packages don't draw

> [!IMPORTANT]
> .NET can't read the shape that a tool is drawing, the ghost of a stamp before the click or the
> selection's handles. Your user sees a new annotation once the page is rendered again. To show
> feedback during a drag, draw it from the pointer events you forward. The guide lines and the angle
> while a drag or a turn snaps can't be read either. If a jump nobody can explain is worse than no
> snapping, turn `snap` off in the [settings](#what-happens-after-drawing).

The handles are there even though nothing draws them, also while a drawing tool is active. Draw yours
where a press finds them. A press anywhere else on the selection moves it, if it can move:

| Selected | Where its resize handles are |
|---|---|
| Square, circle, text box, stamp | At the corners and the middle of the sides of the `Box` in its details, turned clockwise by `Rotation` about the middle. A callout's line has them too, on its tip and its knee |
| Link, area redaction mark | At the corners and the middle of the sides of its `Rect` |
| Line, polyline, polygon | On each point, [where it's drawn](annotations.md#draw-shapes) |
| Ink, note, attached file | None: they move but don't resize |
| Highlight and other text marks, caret, redaction mark over text | None: they stay on their text |
| Several annotations | Around the one rectangle that holds them all, when every one of them can be resized in a group: notes, attached files, text marks, carets, callouts, links and redaction marks can't |

One more handle turns the selection: a square, circle, line, polyline, polygon, ink drawing, stamp or
text box without a callout, or several of those together. It's 32 units on screen beyond the middle
of the top edge, and turns with the box. When that spot is off the page, it's as far below the bottom
edge, and when both are, at the page's edge. `chrome.rotationHandle` turns it off or moves it.

When a side of a box is shorter than six handles on screen, 48 units by default, the box has only its
four corner handles. They stand half a handle outside it, or less at the edge of the page, and a press
on the corner itself moves the annotation. The rectangle around several annotations follows the same
rule. The handle sizes are in the [settings](#what-happens-after-drawing).

These are the eight points of a selected rectangle in viewport units. `stage` is its
<xref:EmbedPDF.StageCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#handles)]

A polygon or polyline lasts over many clicks, so give it Done and Cancel buttons. Here
`showDoneAndCancel` takes whether to show them and whether to enable Done, and `stop` ends the loop:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#draft-buttons)]

And when your user presses one:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#finish-draft)]

To put them beside the shape, take the rectangle `bounds` from the same JSON. It's in page space, so turn
it into viewport units with `PageRectToViewportAsync`, again on each `DraftChanged` and `CameraChanged`.

Escape is yours to handle, because no standard command does. Call `CancelAsync` on the drafts, which
drops a drag or an unfinished shape, and then `ActivateDefaultToolAsync`.

> [!IMPORTANT]
> A polygon can finish from three corners and a polyline from two. Finishing earlier drops the
> corners. In this version `FinishCreationDraftAsync` returns `null` even when it made the shape, so
> don't go by the result: a new shape arrives as <xref:EmbedPDF.AnnotationEvent.Created>. Switching
> to another tool drops an unfinished shape too, and a save leaves it out.

## Change what a tool draws

A tool has defaults, the style of the next annotation it makes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#defaults)]

Every document has its own, and they're gone when it closes. They aren't in the PDF, and sync doesn't
send them. To remember them, store the JSON. Here
`tools` is `annotations.GetTools()`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#remember-defaults)]

No event reports a change of defaults, so save them where you change them. Set style only: a box or
an id in the JSON is accepted without an error and has no use there.

`CreateAsync` ignores the tools unless you name one:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#create-with-tool)]

The new annotation isn't selected, also with a tool, unless you pass `Select = true` in the options.

### Make a tool

A tool of your own extends a built-in one. This is a red arrow:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#register)]

These are a note with its question already in it, and a yellow text box without a border:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#more-tools)]

A text box drawn by hand always starts empty, whatever `contents` its tool's defaults hold. For one with
fixed words, such as "Approved", make [a stamp](stamps.md) or pass the tool to `CreateAsync`.

To have it in every document from the start, put the same object in the `tools` list of the settings
JSON you pass as `Annotation` in <xref:EmbedPDF.PdfViewerOptions>. `RegisterAsync` reaches one
document only. A tool that extends one it can't find, or sets a default its kind doesn't have, throws
`operation-failed`. The same list gives the built-in tools a look of your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#startup-defaults)]

| Member | What it sets | Left out |
|---|---|---|
| `id` | The tool's id | Required |
| `extends` | The tool to start from, defined earlier. Everything but its `meta` and `preset` is copied | Starts from nothing |
| `subtype` | The kind of annotation it makes, such as `line` | The base's, or the `id` |
| `defaults` | The fields a new annotation starts with, over the base's | The base's |
| `flags` | The [flags](annotations.md#flags) it starts with, such as `{"print": false}` | The base's |
| `preset` | The name its defaults are kept under. Tools with the same one share them | The `id` |
| `fieldsKind` | The kind whose properties a style panel shows | The base's, or the `subtype` |
| `cursor` | The CSS name `GetCursorAsync` answers while it's active | The base's, or `crosshair` |
| `clickCreate` | What a click makes, see below | The base's, or `false` for nothing |
| `ghost` | A preview under the pointer: `true`, `false` or `{"opacity": 0.3}`. .NET [can't read it](#what-the-packages-dont-draw), so it shows nothing until you draw one | The base's, or `false` |
| `upright` | `true` turns what it places to read level on a page that's shown turned; `false` lays it along the page | The base's, or `false` |
| `afterCreate` | [What happens after drawing](#what-happens-after-drawing) | The base's, then the settings |
| `source` | What a stamp or attachment tool places: `{"kind": "bytes", "source": {"$bytes": "…"}}` with the file as base64, or `{"kind": "prompt", "accept": "image/png,image/jpeg"}` to ask your app, with the file types to offer | The base's |
| `ink` | `groupStrokesMs` and `straighten`, see [Join and straighten ink](#join-and-straighten-ink) | The base's |
| `selection` | What it does with selected text: `{"kind": "markup"}`, or `{"kind": "text-edit"}` with an `operation` of `insert` or `replace` | The base's, or none, and then the tool marks nothing |
| `enables` | A list of behavior tags, which replaces the base's | The base's, or none, and then the tool does nothing |
| `meta` | Anything of yours, such as a label for a toolbar | Nothing |

An entry without `extends` whose `id` is taken changes that tool, and every member it leaves out keeps
its value, `preset` and `meta` too. With `extends` it replaces the tool. `Unregister` on its registration
puts the tool back as it was. The entries apply in order, and `extends` copies the base as it is at that
moment: a later change to the base doesn't reach the copy.

Extend a built-in tool rather than start from nothing, and you never need `enables`. A tool that marks
text and starts from nothing needs `selection` as well as the tags `text-select` and `annotation-edit`.

`clickCreate` takes one of two shapes, with lengths in points:

| For | Members | `anchor`: what lands on the click |
|---|---|---|
| A box | `width`, `height` | `center`, the default, or `top-left` |
| A line | `length`, and `rotation` in degrees clockwise from pointing right, 0 by default | `center`, the default, `start` or `end` |

A box ignores `rotation`, and an anchor it doesn't know counts as `center`. What a click makes slides
to stay on the page. A press that moves less than 3 points counts as a click.

`upright` is on for the built-in shapes, lines, text boxes, callouts, stamps, notes, attached files,
`Distance` and `Calibrate`, and for the form's field tools. It's off for `Polygon`, `Polyline`, `Perimeter`,
`Area`, ink, text marks, `Link` and `Redact`. With it on, the sides, the direction and the anchor of
`clickCreate` are as your user sees the page.

`GetToolsAsync` lists the tools with their `Cursor` and `Subtype`, and `ToolJson` holds `meta` and
`ghost`. Don't read `Upright` there: in this version it's `false` for every tool, whatever is set.
`GetToolAsync` gives one by its id, or `null`.

A toolbar can come from that list. Give the tools you want in it a label in `meta`, with a list like this
as the `Annotation` settings, and make a button for each one that has it. `addButton` is your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#toolbar-labels)]

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#toolbar-from-tools)]

A tool that isn't a drawing at all, with a handler you write, is [a tool of your
own](commands-and-panels.md#make-a-tool-of-your-own).

### What happens after drawing

By default the new annotation is selected, a new text box opens for typing, and the tool stays
active. `afterCreate` changes that for one tool, as above, or for all of them:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#settings)]

| Setting | Default | What it does |
|---|---|---|
| `afterCreate.select` | `true` | Selects what was drawn |
| `afterCreate.tool` | `"stay"` | `"default"` goes back to the default tool |
| `afterCreate.editText` | `true` | Opens a new text box for typing |
| `snap.alignment` | `true` | A dragged annotation lines up with the edges and the middle of the others and of the page |
| `snap.alignmentThresholdPx` | `6` | How near that has to be, in units on screen, so it feels the same at every zoom |
| `snap.rotation` | `true` | A turn stops at `snap.rotationAngles`, the quarters |
| `snap.rotationThresholdDeg` | `4` | How near a turn has to be, in degrees |
| `editable` | `true` | Which kinds the user may change: a list of subtypes, or `false` for none. A measurement counts by its intent: `line-dimension`, `polyline-dimension` or `polygon-dimension`, so `line` leaves distances out |
| `chrome.handles.hitSize` | `24` | How large the area around a handle is that grabs it |
| `chrome.rotationHandle` | on, `offset` 32 | The handle that turns the selection |

A list of angles replaces the default one: `{"snap":{"rotationAngles":[0,45,90,135,180,225,270,315]}}`
also stops at 45 degrees. Holding Shift during a drag or a turn switches snapping off, once you pass
the modifiers with [each pointer sample](#forward-the-pointer).

The rest of `chrome` does nothing by itself. It's a place for the look of what your app draws, read from
`GetSettingsAsync`. Sizes and widths are units on screen, the same at every zoom:

| Member of `chrome` | Default |
|---|---|
| `accent` | `null`: a color of yours |
| `outline`, around the selection | `style` `solid`, `width` 1, and a `color` of `null` for the accent |
| `handles` | `shape` `square`, `size` 8, `fill` `#ffffff`, and a `stroke` of `null` for the accent |
| `rotationHandle` | `size` 10, `stalk` `true`, `fill` and `stroke` `null` |
| `guides`, the snap lines | `color` `#e91e63`, `style` `solid`, `width` 1.5, `rotationColor` `null` |
| `marquee`, the rectangle that selects | `fill` and `stroke` `null` |
| `textOutline`, around the text being edited | `null` |
| `readout`, a value during a drag | `background` `rgb(0 0 0 / 0.8)`, `color` `#ffffff` |

Keep both `hitSize` members at 24 or more for a finger. The rectangle your user drags to select can't be
read, like the rest of [what the packages don't draw](#what-the-packages-dont-draw), so draw it from your
own pointer events.

Your user can still select a kind that isn't `editable` and comment on it. Its style panel is empty.
[Changing a kind](annotations.md#change-its-kind) by hand takes both kinds in the list. The setting isn't
in the PDF; the flag [`Locked`](annotations.md#flags) is, and holds in other apps too.

`editable` holds back the user and the calls on the selection, not the capability's own
`UpdateAsync` and `DeleteAsync`. A selection call that updates, turns, deletes or links skips a kind
that isn't editable and still lists it in `Applied`; duplicating and grouping skip nothing.
`CanUpdateAsync` and `CanDeleteAsync` don't look at the setting, so check it yourself.

### Join and straighten ink

Strokes drawn within 800 ms of each other become one annotation. The highlighter also straightens
strokes that are nearly straight, and the pen doesn't. Change the wait or the straightening for
either:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#ink-behavior)]

A longer wait keeps a signature or a word in one piece. The cost is that the stroke isn't an
annotation until the wait is over; `FinishInkDraftAsync` on the drafts ends it early.

## Build a style panel

The selection tells you which controls fit it and what they show:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#style-panel)]

`UpdateAsync` gives each annotation the properties its kind has and skips the others without an error. To
give each its own value, such as another end for each line, go through `GetSelectedAsync` on the
capability and call the capability's `UpdateAsync` for each. That makes an undo step for each.

With several kinds selected, the panel has only the properties all of them share, such as `opacity`.
`Mixed` names the properties on which the selected annotations differ. `Label` is English. The built-in
languages of the `I18n` plugin don't have these keys, so [add your own
text](commands-and-panels.md#add-and-change-text) and ask for it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#translate-labels)]

A key names the wording and not the field: `color` has another one on a rectangle than on a text box or a
redaction mark. `UpdateAsync` doesn't restyle [a locked
annotation](annotations.md#flags), and doesn't list it in `Failed`.

| `Control` | In `PropertyJson` | Value |
|---|---|---|
| `color` | `allowsNone`: the color can be removed | A string such as `"#e5484d"`, or `null` for none |
| `number` | `min`, `max`, `step` | A number |
| `choice` | `options`, each a `value`, `label` and `labelKey` | An option's `value`. `lineEndings` has a `start` and an `end` |
| `flag` | | `true` or `false` |
| `text` | | A string |
| `textFormat` | `format`: `bold`, `italic` or `underline` | `true` or `false`. Change it with `ToggleAsync` |
| `link` | | The link target, or `null`. Change it with `UpdateLinkAsync` |

`UpdateAsync` ignores the last two and still reports success, so send them to the call the table
names. They can't be set as a tool's defaults either: for bold or italic new text boxes, choose a
bold or italic `FontFamily`.

Three fields make one border, and `ValuesJson` has all of them: `borderStyle`, `dashArray` and
`cloudyIntensity`. For a dashed line send `{"borderStyle":"dashed","dashArray":[6,3]}`. One option of
`borderStyle` can be read but not written: `cloudy`. Set `cloudyIntensity` instead, as
in `{"borderStyle":"solid","cloudyIntensity":1}`, and take the clouds away with
`"cloudyIntensity":null`. As a tool's default `cloudy` is accepted without an error, and then every
shape the tool draws is refused with a `WriteFailed`.

`subtype`, on text marks, rectangles and ellipses, is a choice of [the kinds they can
become](annotations.md#change-its-kind). A strikeout in a suggested replacement doesn't have it. For
form fields, leave out `orientation`: writing it here [does
nothing](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/186), so
[turn the widget](designing-forms.md#style-move-and-turn-a-widget) instead.

`{"$undefined":true}` is the value of a property nobody has set. Skip a control you don't know: a
release can add one. With nothing selected, `GetPropertiesAsync` on the tools gives the same for a
tool's defaults, and `UpdateDefaultsAsync` takes the change. It raises no event, so the panel reads the
defaults again after its own change.

## Text boxes

A text box is a free text annotation. It has three colors, which are easy to mix up:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#text-box)]

Without these, the border and the text are black and there's no background. `Color` can't be `null`
here, so for no border set `StrokeWidth` to 0. The border can be dashed. A `CloudyIntensity` is kept
but the border is drawn plain. `Opacity` fades border, background and text together.

The text starts twice the border's width inside the box and wraps there. Text that doesn't fit is cut
off; the box doesn't grow. A `\n` in `Contents` starts a new line, and `Contents` reads back with one for
each line and paragraph. A text box can have a `Rotation`, but some PDF readers show quarter turns only,
and Acrobat straightens any other angle when someone edits the text there.

`TextAlign` is `Left`, the default, `Center`, `Right` or `Justify`, and `VerticalAlign` is `Top`, the
default, `Middle` or `Bottom`. The PDF standard has no field for the second, so another app may move the
text to the top when it redraws the box. A box another app made as a typewriter reads the intent
`free-text-typewriter` and keeps it through your changes. You can't create one.

### Fonts

`FontFamily` takes one of the 14 fonts every PDF reader has, spelled as here:

| Font | Names |
|---|---|
| Helvetica | `helvetica`, `helvetica-bold`, `helvetica-oblique`, `helvetica-bold-oblique` |
| Times | `times-roman`, `times-bold`, `times-italic`, `times-bold-italic` |
| Courier | `courier`, `courier-bold`, `courier-oblique`, `courier-bold-oblique` |
| Symbols | `symbol`, `zapf-dingbats` |

Any other name throws `invalid-input`, `Arial` and `times` included, and the viewer has no way to
register a font. Text is drawn without kerning or ligatures, as Acrobat draws annotation text, and no
setting turns them on. The packages bring their own faces for these fonts, so text looks the same on
Windows, macOS and Linux.

A box from another app can read a `FontFamily` that isn't in the list. Show it in your picker as the
current choice, one that can't be picked again, and leave `FontFamily` out of the patch to keep it.

> [!IMPORTANT]
> These fonts cover Western European text. Letters outside it, such as Polish `ł`, Czech `ř`, Greek,
> Cyrillic, Hebrew, Arabic and Chinese, are stored in the annotation but don't draw as letters on
> the page. No error tells you. [Known gaps](known-gaps.md#fonts) says what you can do instead.

### Callouts

A callout is a text box with a line to what it's about:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#callout)]

A straight line has no bend: <xref:EmbedPDF.AnnotationCalloutLine.Straight>. `LineEnding` is drawn at
the first point, the one the callout is about, and there's none unless you set it. The line takes the
border's `Color`. `Box` is the text box alone, while `Rect` takes in the line and the arrow too. A
`Rotation` turns only the text box, and the end of the line moves to where it now meets the box.

A draft with a `CalloutLine` gets the callout intent by itself. To turn a plain box into a callout,
patch `CalloutLine` and `Intent` together: the line without `FreeTextCallout` throws `invalid-input`.
To turn a callout into a plain box, patch `CalloutLine` to
`JsonNullable<AnnotationCalloutLine>.Null` and `Intent` to `FreeText` together.

### Style words

`RichText` holds paragraphs, and each paragraph runs of text that share a style. Here `box` is the
text box's ref:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#rich-text)]

| Key | Value |
|---|---|
| `weight` | 100 to 900; 400 is regular and 700 bold |
| `italic` | `true` or `false` |
| `family`, `size`, `color` | A font name, points, `"#rrggbb"` |
| `decoration` | A list of `"underline"` and `"line-through"` |
| `letterSpacing`, `horizontalScale` | Extra points between letters; 1 is normal width |
| `script` | `"sub"`, `"super"` or `"normal"` |
| `align`, `dir` | `"left"`, `"center"`, `"right"` or `"justify"`; `"ltr"` or `"rtl"`. On `Body` and a paragraph's `Properties` only |
| `lineHeight`, `textIndent` | Points, on `Body` and a paragraph's `Properties` only |
| `margins` | An object with `top`, `right`, `bottom` and `left` in points, on `Body` and a paragraph's `Properties` only |

`family` takes the names `FontFamily` does, common names for the same fonts, and the family name of a
font the PDF embeds. `Arial` draws as Helvetica, `Times New Roman` and `serif` as Times, and `Courier
New` and `monospace` as Courier. `Roboto` draws in Roboto when the document embeds it. Any other name
is stored and draws as Helvetica, and no error says so.

An embedded font has limits. It has to be a TrueType or OpenType font with a Unicode table, so Type 1,
CFF and Type 3 fonts don't work. Its license has to allow editing, and it needs every character of the
text, or all of the text draws as Helvetica. Many PDFs embed only the characters they use, so a word
can work and the next one not. When only its regular face is embedded, bold and italic runs draw as
regular. No call lists the fonts a document embeds or says which of these a font fails, so offer the 14
names, and an embedded family only in files you made yourself.

> [!NOTE]
> The keys aren't CSS. `font-weight` and other names the engine doesn't know are dropped without an
> error.

`Body` is the style of the whole box, and a run holds what differs from it. Setting `FontFamily`,
`FontSize` or `FontColor` changes the body, so a word with its own color keeps it. Setting `Contents`
replaces the text and drops the style of every word. Reading works the same way: `FontFamily`, `FontSize`
and `FontColor` in the details are those of the box, and the words with a style of their own are in
`RichText`, which every text box has.

Leave `Body` out of a `RichText` you write, as above, and the box keeps its style. A `Body` you send
replaces all of it: a key you leave out goes back to its default. With only `size` in it, red
justified text turns black and left aligned. To change one thing about the whole box, patch
`FontSize`, `FontColor` or `TextAlign` instead. When you send one of those together with a `Body`, it
wins over the same key there.

`AnnotationTextAlignment.Justify` is stored in the rich text, because the plain field every reader
knows has no value for it. An app that ignores the rich text shows the box left aligned.

### Edit text on the page

Your app shows the editor, and the plugin says when. With the default tool, a double-click on a text
box starts editing, and so does drawing a new one. `showEditor` puts your framework's text box over
the annotation and `hideEditor` takes it away. If your view goes through `StageReaderModel`, which
[can't send a double-click](viewing.md#with-stagereadermodel), call `BeginTextEditAtAsync` with the
point instead:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#text-editing)]

`drafts` is `annotations.GetDrafts()`. While your user types:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#type-text)]

The plugin writes the text after a quarter of a second without typing, when editing ends, and before a
save, an export or another change. Pressing elsewhere on the page ends editing.

Give your editor a font of the system that's close to the box's `FontFamily`: Helvetica or Arial,
Times or Times New Roman, Courier or Courier New. Its size is `FontSize` times the pixels one point
takes on screen. Nothing gives you the engine's own font or line breaks while your user types, so a
line can break elsewhere once you draw the page again after `EndTextEditAsync`. `zoom` is the units on
screen that one point takes, and `style` sets the font of your editor:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#editor-look)]

For a formatting toolbar, report what's selected in your editor. `selection` is
`annotations.GetSelection()`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#format-words)]

With a range, `ToggleAsync` styles those words, and with no text selection the whole box. Ctrl+B,
Ctrl+I and Ctrl+U in your editor are yours to bind to it. `UpdateAsync` on the selection treats
`fontFamily`, `fontSize` and `fontColor` the same way. Without a range it changes all the text, words with
a color of their own too, which `FontColor` in the capability's `UpdateAsync` leaves alone. Opacity,
border and the like always change the whole box. A style for a range goes out with the text being typed,
after the same quarter of a second.

`GetPropsAsync` follows the editor too. With words selected it describes those: `bold` is `true` when all
of them are, and `Mixed` lists what they differ on. At a bare cursor it gives the style of the text before
it, and without an editor it looks at all the text, so a box with one bold word has `bold` in `Mixed`.

> [!IMPORTANT]
> `DraftContentsAsync` sends plain text and drops the style of every word, so the next key your user
> presses undoes the formatting. A style toggled at a bare caret is lost the same way. Let your
> users format once they've finished typing, or keep the runs in your own editor and write them
> with `RichText`.

An editor that keeps its own runs doesn't call `DraftContentsAsync` at all. When it closes, `runs` holds
its text piece by piece, with `"\n"` where a paragraph ends:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#save-runs)]

The cost is that a save before the editor closes misses what was typed, so close it first. Keep the runs
in your app until the update has succeeded, or a failed one loses them.

## Measure

Install the `Measurement` plugin with `Measurement = new MeasurementConfig()`. The `Distance`,
`Perimeter`, `Area` and `Calibrate` tools need it. They're in the tool list without it too, and
`CanUseToolAsync` allows them, but they draw nothing: leave them out of your toolbar then.

`Distance` takes a drag along the length and then a click
where its line should sit; the drag alone makes nothing. `Perimeter` and `Area` take a click for each
corner and a double-click to finish.

### Set the scale

A page has a scale: how long a length on paper is in reality. Without one the measurements use
`DefaultScale` from <xref:EmbedPDF.MeasurementConfig>: `new MeasurementDefaultScale.Metric()`, which is
1:1 in meters and what you get when you set nothing, `Imperial()` for 1:1 in feet, or `Measure` with a
<xref:EmbedPDF.PdfMeasurement> of your own. A scale in the PDF comes before it.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#scale)]

`CalibrateAsync` sets the scale of the line's own page. Two points that are the same, or a length that
isn't above 0, throw `invalid-input`. For a set of drawings at one scale, pass
`new MeasurementCalibrateOptions { ApplyTo = new MeasurementPageTarget.All() }`. Besides `All` and
`Page` there's `Pages`, which takes a list and writes it as one change.

`GetPresetsAsync` lists the presets, or your own from <xref:EmbedPDF.MeasurementConfig>. Built in are
`metric-1`, `metric-10`, `metric-20`, `metric-50`, `metric-100` and `metric-200`, for 1:1 to 1:200 in
meters, `imperial-quarter` for 1/4 in = 1 ft and `imperial-eighth` for 1/8 in = 1 ft. They take account
of a page with a `UserUnit`, as large drawings can have. `GetUnitsAsync`
and `GetAreaUnitsAsync` list the units: `pt`, `mm`, `cm`, `m`, `km`, `in`, `ft`, `yd` and `mi`, the
square of each, such as `m2`, and `ha` and `acre`. The number in `SetPrecisionAsync` is a power of
ten: 1 for whole units, 10 for one decimal, 100 for two, the default, up to 1,000,000,000. Any other
throws `operation-failed`. A label shows all its decimals, such as `3.00 m`, as Acrobat does.
`GetPageScaleAsync` reads the scale a page has, as soon as the document is open: `EnsureLoadedAsync` only
checks that the page exists. For a badge in your toolbar, show `Measure.Ratio`, such as `1:100`. It's only
text for people, and no value is worked out from it. `SetScaleAsync` writes a
<xref:EmbedPDF.PdfMeasurement> to other pages, such as the `Measure` it read.

For a ratio that isn't in the list, add a preset of your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#own-ratio)]

Feet and inches take two number formats, one for each part of the label. The easy way there is to
set a scale and change how it reads:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#feet-and-inches)]

A label then reads `2 ft 1 5/16 in`, and `2 ft 0 in` for a whole number of feet. A length just short of
one can read `1 ft 12 in`. Set
this last: `SetUnitAsync` replaces both formats, and `SetPrecisionAsync` turns the inches into
decimals.

To build a <xref:EmbedPDF.PdfMeasurement> from nothing, pass `rectilinear` as its subtype; no other
can be written. The `Conversion` in `X` is how many of its units one page point is, and those in
`Distance` and `Area` go on from there, so 1 keeps the unit. Give all three, or the call throws.

The scale is saved in the PDF, where other readers find it. A new scale recalculates the page's
measurements in the same undo step. The report has the ones it changed in `UpdatedJson`, those it couldn't
in `Failed`, and those it left alone in `Skipped`, with a reason: `NoAuthority`, `Locked`,
`ForeignMeasure` or `Unavailable`. To leave them all as they are, pass options with
`Recalculate = false`: each measurement holds its own copy of the scale it was made with.

A map's scale, or one of a kind the engine doesn't know, stays in the file but can't be computed. An
annotation you read with one can be sent back as it is. A new one throws `invalid-input`.

`Source` on the answer of `GetPageScaleAsync` says where a page's scale comes from:

| `Source` | Meaning |
|---|---|
| `Owned` | It was set with this viewer |
| `Foreign` | Another app wrote it, and it covers the middle of the page |
| `Default` | The page has neither, so `DefaultScale` applies |

`ClearScaleAsync` takes away an `Owned` scale only, so the page goes back to another app's scale if
it has one.

> [!IMPORTANT]
> Clearing also recalculates the page's measurements at `DefaultScale`, even when the page goes back
> to another app's scale. A wall of 1,270 mm at 1:25 then reads 0.05 m. Pass `Recalculate = false` to
> keep the labels as they are, or undo the clear.

A page from another app can have several scales, each for a region, such as a plan with an enlarged
detail. What the user draws takes the scale of the region its first point is in, and the last one in
the file where regions overlap. `MeasureDistanceAsync`, `MeasureAreaAsync` and
`CreateMeasurementAsync` don't look at regions: they use the scale `GetPageScaleAsync` returns, so
the same line can read `50.00 cm` drawn and `5.00 m` from code. No call lists the regions. Setting a
scale covers the whole page, details included, and recalculates the measurements in all of them. The
exception is a region another app added after you first set the page's scale: it stays on top. Clear
the scale with `Recalculate = false` and set it again to cover that one too.

To let your user draw the known length, start the calibration tool. `askLength` shows your dialog and
returns `null` when they cancel:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#calibration-tool)]

### Read and make measurements

`measurement` is the capability from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#measure)]

A measurement is a line, polyline or polygon with a dimension `Intent` and a `Measure`, which is how
you recognize one in `ListAsync`. `CreateMeasurementAsync` takes two points for a `Distance`, two or
more for a `Perimeter` and three or more for an `Area`, and any other number throws `invalid-input`.
It uses the look of the matching tool, line, arrows and label place included, so [change that tool's
defaults](#change-what-a-tool-draws) to change it. For one measurement with a look of its own, create the
annotation yourself:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#own-measurement)]

`CreateMeasurementAsync` returns the new annotation's ref as JSON, which only `ReadoutAsync` takes.
To change or delete the annotation, find it with `ListAsync` or on its `Created` event.
`ReadoutAsync` also takes the <xref:EmbedPDF.AnnotationRef> or <xref:EmbedPDF.AnnotationInfo> of a
measurement that's already there. A perimeter is the length of the open path; close it yourself by
repeating the first point. The label `MeasureDistanceAsync` and `MeasureAreaAsync` give is the one the
measurement would get there. A perimeter has no such call, so add up the distances. An area's `Readout`
also has `Perimeter`, the length around it as a label. When there's no value, `Reason` says why:

| `Reason` | Meaning |
|---|---|
| `NotDimension` | The annotation isn't a measurement |
| `NoMeasure`, `NoScale` | It has no scale |
| `ForeignMeasure` | Its scale is of a kind the engine keeps but can't compute, such as a map's |
| `NoDistanceFormat`, `NoAreaFormat`, `InvalidFormat` | Its scale lacks a usable unit |
| `InvalidGeometry` | The shape has no area, such as one whose edges cross |

No call formats a number of your own, such as the total of several walls, the way a scale does, so
write that text yourself. Each `Readout.Value` is in the unit of that annotation's own scale, which
can differ from the page's and from the next annotation's. Its scale is `Measure` in the details,
such as `Line` or `Polygon` on <xref:EmbedPDF.AnnotationInfo>, and the unit is the `Unit` of the first
entry in `Distance`, or in `Area` for an area. Add up only values with the same unit: a sum of meters
and centimeters is wrong, and no error says so.

To show the value of the measurement your user selects:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#selected-readout)]

Otherwise a measurement is an annotation like any other: it moves, takes a style and is deleted the same
way, and other PDF apps show it with its label.

The label is the annotation's `Contents`. The engine writes it, and rewrites it when the shape or the
scale changes, so text you set there doesn't stay. A new style or flag leaves it alone, so a label another
app wrote stays until then. A patch says how it's shown. Here `distance` is
the ref of a distance measurement:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/DrawingTools.cs#caption)]

| Field | On | What it does | On a new measurement |
|---|---|---|---|
| `CaptionEnabled` | All | Draws the label on the page | `true` |
| `CaptionPosition` | Distance | `Inline` breaks the line around the label. `Top` puts it beside the line: above one drawn from left to right, below one drawn from right to left. On a line too short for it, the label stands beside the line either way | `Inline` |
| `CaptionOffset` | Distance | Moves the label `Along` the line and away from it, in points | None |
| `CaptionCenter` | Perimeter, area | Puts the label's middle `At` a point on the page, or `Automatic` | `Automatic` |
| `Leader` | Distance | Lines from the two measured points, in points. `Length` is how far off the measured points the line stands, and a negative one puts it on the other side. `Extension` is how far they run past the line, and `Offset` the gap they leave at the points | 12, 5 and 0. With the tool, the click after the drag sets `Length` |

`CaptionEnabled = false` hides the label and keeps the place you gave it. `null` for `CaptionOffset` puts a
distance's label back in its own place. On a perimeter or an area, `null` for `CaptionEnabled` removes the
label and its place together, and one without a label reads `null` there, where a line reads `false`. A
place you set moves and turns with the whole shape, and stays when single points change.

`Extension` and `Offset` can't be negative. An ordinary line takes these fields too, with its own
`Contents` as the caption. There, `CaptionEnabled` starts as `false` and it has no leader.

`CanMeasureAsync` answers whether the user may draw a measurement on a page. `CanCalibrateAsync` needs
`doc.annotate.modify`, since a scale changes the page and not one annotation.

### Follow the scale

`ObserveEvents` on the capability tells your toolbar when to read the scale again:

| Event | When |
|---|---|
| `ScaleChanged` | A call set or cleared a page's scale. It comes once for each page, with the report |
| `CalibrationRequested` | The user drew the line of a known length. `GetCalibrationRequestAsync` returns the same request until it's answered |
| `CalibrationCompleted` | A calibration finished. `GetLastReportsAsync` says whether a page was refused |
| `CalibrationDismissed` | You dismissed the request |

> [!NOTE]
> Undoing a scale change puts the scale and the labels back, but raises no `ScaleChanged`. Read the
> scale again after an undo or a redo.

`IsBusyAsync` answers `true` while a change is being written, for a spinner. `GetLastReportsAsync`
returns the reports of the last change, for a panel that opens after it.
