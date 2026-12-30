# Annotation tools and editing

Pick a tool, change what it draws, add your own, and select, restyle, group and turn what's there.

A tool decides what the next tap or drag makes. The interaction plugin holds the active one, and the
annotation plugin registers its tools there, so both have to be in the config. Make a tool active with
``InteractionCapability/activateTool(_:)``, which throws `not-found` for an id nobody registered. For a
row of tool buttons, see `ToolPicker` in `EmbedPDFUI` and <doc:PanelsAndToolbars>.

## The built-in tools

Sizes are in points. A drag of 3 points or more draws a shape at the size you drag, instead of the size
a tap makes. A tap that lands on an existing annotation selects it, unless a shape is waiting for its
next corner.

| ``ToolID`` | What it makes | A tap makes |
|---|---|---|
| `.square`, `.circle` | a rectangle or an ellipse | 80 × 60, centred on the tap |
| `.line` | a straight line | 80 long |
| `.polygon`, `.polyline` | a closed or an open shape, one tap per corner | one corner |
| `.ink` | a pen drawing; strokes less than 800 ms apart join | nothing |
| `.inkHighlight` | a wide, straightened highlighter stroke | nothing |
| `.inkEraser` | removes ink under the drag | nothing |
| `.freeText`, `.freeTextCallout` | a text box, alone or with a line to a spot; see <doc:FreeText> | a box 180 × 40 from the tap, or one point of the callout |
| `.highlight`, `.underline`, `.strikeout`, `.squiggly` | markup over the text you drag across | nothing |
| `.insertText`, `.replaceText` | a proposed insertion, or a replacement for the text you drag across | nothing |
| `.note` | a comment icon; see <doc:Comments> | the icon, 20 × 20, centred on the tap |
| `.link` | a link area; see <doc:LinksAndActions> | nothing |
| `.stamp`, `.attachment` | an armed stamp, or a file you pick; see <doc:Stamps> | the picture, one point for each pixel, or 150 × 150 for a PDF page, smaller where the page has no room; or a paperclip, 20 × 20. Both centred on the tap |
| `.distance`, `.perimeter`, `.area`, `.calibrate` | a measurement; see <doc:Measurements> | one corner of a `.perimeter` or an `.area`, otherwise nothing |
| `.redact` | a redaction mark, over text or an area; see <doc:Redaction> | nothing |

In JSON, and wherever a tool is a string, write its id with hyphens: `ink-highlight`, `free-text`,
`free-text-callout`, `insert-text`. ``ToolID``'s `rawValue` has it.

``AnnotationToolsCapability/tools()`` lists the registered ones at run time with their subtype, cursor
and defaults, and ``AnnotationToolsCapability/tool(_:)`` gives one, or `nil`. `.pointer`, `.pan` and `.zoom` come from
the interaction plugin and make nothing.

A toolbar can come from that list. This one also has a color and a width for the active tool:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/ToolbarFromTools")

## Make your own tool

Write a tool as JSON, in the `tools` list of the annotation settings or later through
``AnnotationToolsCapability/register(toolJSON:)``:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/RegisterYourOwnTools")

`extends` copies a tool defined earlier, all but its `meta` and `preset`. The copy is of the tool as the entries above left
it, and a later change to the original doesn't reach it. Without `extends`, an id that's taken
changes that tool, and it keeps every member you leave out, those two included. With `extends`, the new tool replaces
it. Unregistering takes either back.

| Member | What it sets | When a new tool leaves it out |
|---|---|---|
| `id` | the tool's id | required |
| `extends` | the tool it starts from | it starts from nothing |
| `subtype` | the kind it makes, such as `line` | the base's, or the `id` |
| `defaults` | what it draws with: the fields of its kind, such as `color` and `strokeWidth`, over the base's | the base's |
| `flags` | the flags it starts with, such as `{"print":false}`, over the base's; see <doc:Annotations> | the base's |
| `preset` | the name its defaults are kept under. Tools with the same one share them | the `id` |
| `fieldsKind` | the kind whose properties a style panel shows for it | the base's, or the `subtype` |
| `cursor` | a CSS cursor name | the base's, or `crosshair` |
| `clickCreate` | what a tap makes, or `false` for nothing; see below | the base's, or `false` |
| `upright` | `true` to make what it places read level on a page shown turned, `false` to lay it along the page; see Rotated pages, below | the base's, or `false` |
| `ghost` | a preview before the tap: `true`, `false` or `{"opacity":0.3}` | the base's, or `false` |
| `source` | what a tool that extends `stamp` or `attachment` places: `{"kind":"bytes","source":…}` for a file it carries, see below, or `{"kind":"prompt","accept":"image/png"}` to ask your file picker for one of these types | the base's |
| `afterCreate` | what happens once it has drawn; see below | the base's, then the settings |
| `ink` | `groupStrokesMs` and `straighten`: how long strokes wait for each other, and whether they straighten | the base's |
| `selection` | what it does with selected text: `{"kind":"markup"}`, or `{"kind":"text-edit"}` with an `operation` of `insert` or `replace` | the base's, or none, and then it marks nothing |
| `enables` | a list of behavior tags, which replaces the base's | the base's, or none, and then the tool does nothing |
| `meta` | anything of yours. Read it back from `toolJson` | nothing |

Extend a built-in tool rather than start from nothing, and you never need `enables`.

`clickCreate` has one of two shapes, with lengths in points:

| For | Members | `anchor`: what lands on the tap |
|---|---|---|
| A box | `width`, `height` | `center`, the default, or `top-left` |
| A line | `length`, and `rotation` in degrees clockwise from pointing right, 0 by default | `center`, the default, `start` or `end` |

A box ignores `rotation`, and an anchor the plugin doesn't know counts as `center`. What a tap makes slides to
stay on the page. In an `upright` tool, the sides, the direction and the anchor are as your user sees the page.

A definition the plugin can't use throws `operation-failed` with the reason, such as `tool 'x' extends
'nope', which isn't defined before it`, or a default its kind doesn't take. A default can't be a place
or an identity: `box`, `vertices` and `author` are refused.

### A stamp tool with its own picture

Give a tool a `source` of kind `bytes`, and each tap places that picture without asking for a file:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/AddAFixedStampTool")

The definition carries the whole picture, so keep it small. For a set the user picks from, use the libraries in
<doc:Stamps>.

## Change and remember the defaults

Set what a built-in tool starts with in the settings, by its id. The keys of `defaults` are the fields of the tool's
kind:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/StartingDefaults")

A field the kind doesn't have, such as `fontSize` on a square, makes every open throw `operation-failed`, with the
tool and the field in its detail.

``AnnotationToolsCapability/updateDefaults(_:for:)-(AnnotationPatch,_)`` sets what a tool draws with
next, from the patch of the tool's subtype. ``AnnotationToolsCapability/defaults(for:as:)`` reads it
back typed:

@Snippet(path: "EmbedPDF/Snippets/Annotations/SetToolDefaults")

A change reaches only that tool and the tools that share its `preset`. It belongs to the open document: the next
document starts from the settings again, the change is gone when this one closes, and sync never sends it to other
people. There's no event for a change, so save the defaults where your own controls change them, or when the app
goes to the background, and put them back after each open. ``AnnotationToolsCapability/defaults(for:)`` gives JSON to store, and the string
form of `updateDefaults` takes it back:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/RememberToolDefaults")

How long pen strokes wait for each other, and whether they straighten, isn't a default. Set it with
``AnnotationToolsCapability/setInkBehavior(_:for:)``.

## What happens after drawing

By default the new annotation is selected, the tool stays active, and a new text box opens for typing.
`afterCreate` in the settings changes that for every tool, and in a tool's definition for that one:

```swift
try await annotations.updateSettings(#"{"afterCreate":{"select":false,"tool":"default"}}"#)
```

`"tool":"default"` goes back to the default tool after each annotation, and `"editText":false` leaves
a new text box closed. An annotation your code creates isn't selected.

## Shapes with many points

A polygon or a polyline takes a tap per corner. Those taps belong to the shape, even where one lands
on another annotation. A double-click ends it when your own view sends `clickCount: 2`; `EmbedPDFUI`'s
reader always sends 1, so there you need a Done button. It calls
``AnnotationDraftsCapability/finishCreationDraft()``. `.draftChanged` says when to show it: it comes with each corner, and
with `nil` once the shape is finished or dropped.

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/FinishAShape")

A callout and a distance line are made in several taps too, but Done can't finish those early. Their last tap does, so
only Cancel helps there.

``AnnotationDraftsCapability/creationDraft()`` describes the unfinished shape. Its `draftJson` has
`bounds`, `pointCount`, `minPoints` and `canFinish`, which is `true` from the third corner of a polygon
and the second of a polyline. Finishing earlier drops the shape. `finishCreationDraft()` returns the ref of
the annotation it made, or `nil` when the shape was dropped. To put the buttons beside the shape, decode `bounds`, a
rectangle in page points, mark that place in the page overlay with `StageVisiblePage`'s `localRect(_:info:)`, and put the
buttons over the reader, as the menu below does.

## Pick a file for a tap

The `.stamp` and `.attachment` tools ask for a file when nothing is armed. The viewer has no file
picker of its own: without yours, the tap does nothing. Install one for a document with
``AnnotationCapability/setFilePicker(_:)``, or one for every document with a ``ViewerFilePicker``
(<doc:LinksAndActions>). A document's own goes first:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/PickAFileToPlace")

A `nil` answer places nothing, and so does a file that arrives after the user switched tools. The
``AnnotationFilePromptRequest`` holds the `toolId`, the `subtype`, the types to `accept`, and the `page` and `point` of the
tap, so you can answer each tool in its own way, such as with a picture library of yours for `stamp`.
`setFilePicker(nil)` takes the document's picker away again, and the ``ViewerFilePicker`` is asked from then on, if you set one.

## Preview before placing

With a pointer that hovers, the `.note` and `.attachment` tools can show what a tap will place, at half
opacity. ``AnnotationDraftsCapability/hoverGhost(tool:at:on:displayRotation:zoom:)`` puts it at a point, and it comes back from ``AnnotationDraftsCapability/overlayItems(on:view:)`` with the
source `.ghost`. ``AnnotationDraftsCapability/clearGhost()`` takes it away. The reader sends no hover, so
this is for a view of your own. With `"ghost":true`, `.square`, `.circle`, `.line` and `.freeText` show one
too, and the form's field tools have one from the start. The other tools place nothing with one tap, so they have none. The preview of a `.stamp` isn't
exposed: draw your own from ``StampCapability/assetPreview(_:)`` or the picture you armed.

The preview uses the tool's defaults of the moment, so it follows a new color or width. When you send hover samples through
``InteractionCapability/dispatchPointer(_:)``, the plugin moves the preview for you, and hides it over anything that sets a
cursor of its own, such as an annotation, and when the user may not create annotations.

## The cursor

Each tool names its cursor as a CSS name, such as `crosshair`. ``InteractionCapability/cursor()`` is the
one to show now, and ``InteractionCapability/setToolCursor(_:cursors:)`` replaces names for a tool:

```swift
try await interaction.setToolCursor(.ink, cursors: ["crosshair": "pen"])
```

`cursors` replaces the `text` cursor over a page's text too, and `nil` brings the tool's own back.

Turning a name into an `NSCursor` or a pointer style is yours to do. `EmbedPDFUI`'s reader doesn't
change the pointer.

| Name | When |
|---|---|
| the tool's own, such as `default` or `crosshair` | over the page, and everywhere while a shape waits for its next tap |
| `text` | over text, with a tool that selects or marks it |
| `pointer` | over an annotation |
| `move` | over one that's selected and can be moved |
| `ns-resize`, `ew-resize`, `nwse-resize`, `nesw-resize` | over a resize handle |
| `crosshair` | over a point of a line or a shape |
| `grab` | over the rotation handle |

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/CursorOnTheMac")

## Select by hand

What a hand can do depends on which view sends the pointer samples:

| Gesture | `EmbedPDFUI`'s reader | A view of yours that sends modifiers and click counts |
|---|---|---|
| Tap an annotation | selects it | selects it |
| Tap an empty spot | clears the selection | clears the selection |
| Shift-tap | selects only that one | adds it, or takes it out |
| Drag on an empty spot | scrolls | selects what the box touches, under `.pointer`. The box has to touch the drawing itself: inside a rectangle without a fill it touches nothing |
| Drag a selected annotation | moves it under `.pan`, but not under `.pointer` | moves it |
| Double-tap a text box | no typing | starts typing |

An annotation in a group brings the whole group. Markup on text, such as a highlight, can be selected
but not moved; ``AnnotationCapability/isMovable(_:)`` tells you.

## Select in code

``AnnotationCapability/selection`` selects, and edits what's selected:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/EditTheSelection")

``AnnotationSelectionCapability/selectAll(on:)`` takes a page or the whole document, and
``AnnotationSelectionCapability/select(in:on:)`` a box on a page. Load the annotations first: only
loaded ones can be selected.

`update` and `delete` change what they may and answer an ``AnnotationBatchResult``. `update` gives each annotation only the
fields its kind has, and a new `subtype` changes only those that can become it. It gives them all the same value. For a
value that depends on each one, update them one by one. The cost is an undo step for each:

```swift
for info in try await annotations.selected() where info.canUpdate {
  guard let ink = info.ink else { continue }
  try await annotations.update(info.annotationRef, InkAnnotationPatch(strokeWidth: ink.strokeWidth * 2))
}
```

> Important: An annotation that's locked, that `editable` leaves out or that the user may not change is passed
> over without an entry in `failed`, and still appears in `applied`. A lock doesn't stop everything: `update` still
> changes the flags of a `locked` annotation, and its text unless `lockedContents` is set. Check ``AnnotationInfo/canUpdate`` or
> ``AnnotationInfo/canDelete`` before you tell the user it worked.
>
> `delete` still removes a locked reply or a locked member of a group along with what it belongs to. To keep
> those, call ``AnnotationCapability/canDelete(_:)`` for every selected annotation first: it's `false` then.

### Group, turn and duplicate

``AnnotationSelectionCapability/group()`` needs two or more on one page, and
``AnnotationSelectionCapability/canGroup()`` says whether it would work.
``AnnotationSelectionCapability/ungroup()`` breaks up every group the selection touches, and
``AnnotationSelectionCapability/canUngroup()`` says whether there's one to break up. The PDF stores a group the way Acrobat
does, so it's a group there too.
``AnnotationSelectionCapability/rotate(by:)`` turns the selection clockwise by the degrees you pass, and
``AnnotationSelectionCapability/resetRotation()`` puts it upright. What would stick out of the page after either is moved
back in by the least that does it. Several move together and keep their spacing.
``AnnotationSelectionCapability/duplicate(offset:)`` copies it 10 points right and down, or the other
way where the page ends, selects the copies, and undoes in one step, which selects the originals again. In design mode it
copies the selected form boxes too, as ``FormCapability/duplicateWidgets(_:options:)`` does. Enable a Duplicate button with
``AnnotationSelectionCapability/canDuplicate()``: it's `false` with nothing selected, without the right to create, and
when something selected is locked, because the copy would be locked too. `duplicate` itself still copies that one. Hide
the button for marks on text, where ``AnnotationCapability/isMovable(_:)`` is `false`: nobody could drag the copy off
the original.

## Show the selection, and a menu

The reader draws no outline and no handles, so without yours a user can't see what's selected. This
draws outlines in the page overlay, and a menu over the whole reader:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/MenuAboveTheSelection")

Listen for `.updated` too: a move changes the box without changing the selection. No call gives the box around several
annotations, so the sample unites theirs to place one menu.

The menu covers the place of the rotation handle, 32 points above the box. If people turn annotations by hand in your app,
put the menu further out, or below the box.

## A style panel

For annotations already selected, pass a patch to
``AnnotationSelectionCapability/update(_:)-(AnnotationPatch)``. That's enough for a panel whose controls
you choose yourself.

To build a panel from the engine's own list of controls, read
``AnnotationToolsCapability/properties(for:)`` for a tool or ``AnnotationSelectionCapability/props()``
for the selection. With several kinds selected you get the controls they share, and `mixed` names the
keys whose values differ. Each ``AnnotationProperty`` names a field and its `control`. Its
`propertyJson` repeats `key`, `control`, `label` and `labelKey`, and adds what the control needs:

| `control` | Added in `propertyJson` | Value in `valuesJson` |
|---|---|---|
| `color` | `allowsNone`, `true` when the color can be removed | a hex string such as `"#e5484d"` |
| `number` | `min`, `max`, `step` | a number |
| `choice` | `options`, each a `value`, `label` and `labelKey` | one option's `value`, or for `lineEndings` an object with one for each end: `{"start":"none","end":"open-arrow"}` |
| `flag` | nothing | `true` or `false` |
| `text` | nothing | a string |
| `textFormat` | `format`: `bold`, `italic` or `underline` | `true` or `false` |
| `link` | nothing | the link target, or `null` |

`valuesJson` is one object keyed by `key`. A value that's none is `null`, and one that isn't set is
`{"$undefined":true}`. The `borderStyle` property also has a `cloudy` member, `true` when its options
include the cloudy border. `valuesJson` can hold a companion field no property lists, such as `dashArray`
beside `borderStyle`.

When everything selected can change into the same kinds, the list starts with a choice called `subtype`: the four text
marks, or square and circle. It isn't there for a strikeout that belongs to a replacement, and a tool's list never has
it. Writing it changes the kind, as <doc:Annotations> describes. For `highlight`, send `"blendMode":"multiply"` along.

To write a value back, pass `{key: value}` as the patch of
``AnnotationSelectionCapability/update(_:)-(String)``, except for these:

- `textFormat`: call ``AnnotationSelectionCapability/toggle(_:)``. The patch reports success and changes nothing.
- `link`: call ``AnnotationSelectionCapability/updateLink(_:)``, for the same reason.
- The `cloudy` option of `borderStyle`: write `{"borderStyle":"solid","cloudyIntensity":2}`. A cloudy shape
  reads that way too, so look at `cloudyIntensity` before you show it as solid. Add
  `"cloudyIntensity":null` to every other style you write, or the cloud stays.
- `orientation`, which a form box selected in design mode has: the patch reports success and changes nothing. Turn the box
  with `rotate(by:)`, or only what's inside it with `rotation` and `box` together, as <doc:BuildingForms> shows.

A panel with a control for each, all but `link` and `orientation`:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/StylePanel")

> Important: This JSON is the engine's, so a release can add a control or a member. Skip a `control`
> you don't know instead of failing on it.

`label` is English. With the translation plugin installed, look `labelKey` up and fall back to it, as
<doc:Translations> shows:

```swift
let title = try await i18n.t(property.labelKey ?? "", fallback: property.label)
```

A `labelKey` stands for the wording, not the field. `color` is `annotation.style.stroke` on a shape,
`annotation.style.border` on a text box, `annotation.style.outline` on a redaction mark and `annotation.style.color` on a
text mark, a note or ink. Translate each one.

## Handles and snapping

Both are annotation settings, shared by every open document. The plugin does the hit testing, and you
draw, so only the sizes and switches below change how the plugin behaves. The colors and shapes under
`chrome` are for your own drawing to read.

| Setting | Default | What it does |
|---|---|---|
| `chrome.handles.size`, `chrome.handles.hitSize` | `8`, `24` | a resize handle's size, and the area that grabs it, in points on screen |
| `chrome.rotationHandle.enabled` | `true` | whether a drag from the rotation handle turns the annotation |
| `chrome.rotationHandle.offset`, `chrome.rotationHandle.hitSize` | `32`, `24` | how far out it sits, and the area that grabs it |
| `snap.alignment`, `snap.alignmentThresholdPx` | `true`, `6` | line up with other annotations and the page's edges and middle while moving, and from how close |
| `snap.rotation`, `snap.rotationAngles`, `snap.rotationThresholdDeg` | `true`, `[0,90,180,270]`, `4` | stop at these angles while turning, and from how close |

Sizes and distances are in points on screen, so handles and snapping feel the same at every zoom. Keep `hitSize` at 24 or
more, or the handles get hard to hit.

These keys change nothing by themselves. The package draws none of it, and keeps them so that your drawing and your
settings have one place:

| Key under `chrome` | Members and defaults |
|---|---|
| `accent` | `null`: the color for what's `null` below. The rotation handle takes that of `handles` |
| `outline` | `color` `null`, `style` `"solid"`, `width` `1` |
| `handles` | `shape` `"square"`, `fill` `"#ffffff"`, `stroke` `null` |
| `rotationHandle` | `size` `10`, `stalk` `true`, `fill` `null`, `stroke` `null` |
| `guides`, the lines while something snaps | `enabled` `true`, `color` `"#e91e63"`, `rotationColor` `null`, `style` `"solid"`, `width` `1.5` |
| `marquee`, the box of a drag that selects | `fill` `null`, `stroke` `null` |
| `textOutline`, around a text box being typed in | `null` |
| `readout`, the angle beside the pointer during a turn | `enabled` `true`, `background` `"rgb(0 0 0 / 0.8)"`, `color` `"#ffffff"` |

Where the plugin takes a drag depends on the kind:

| Selected | Handles | Rotation handle |
|---|---|---|
| a rectangle, ellipse, stamp or text box | the four corners and the middle of each side | yes |
| a link area, or a redaction mark over an area | the same | no |
| a line, polyline or polygon | every point. A distance line has one more at each end of its arrow line | yes |
| a callout | those of its box, the tip and the bend | no |
| ink | none | yes |
| a mark on text, a caret, a note or an attachment | none | no |
| several on one page | the corners and sides of one box around them all, if they're all rectangles, ellipses, stamps, text boxes, lines, polylines, polygons or ink; otherwise none | on that box, in the same case |

The rotation handle is above the middle of the box's top edge and turns with it. Where that would be off the page, it's
below the box.

A touch grabs a handle from twice as far: the areas above double when the sample's `pointerType` is `.touch`, which
is what `EmbedPDFUI`'s reader always sends.

A box with a side shorter than six handles on screen, 48 points at the default size, is a small one. It has only its
four corner handles. They stand outside the corners, half a handle out on each side, so that the inside still moves
the box. Near the page's edge they come back in. Draw yours there, or they won't sit where the plugin takes the drag. The box
around several follows the same rule.

This draws them for one box. It leaves out the shift near the page's edge, which is at most half a handle:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/DrawTheHandles")

```swift
try await annotations.updateSettings(
  #"{"chrome":{"rotationHandle":{"enabled":false}},"snap":{"rotationAngles":[0,45,90,135,180,225,270,315]}}"#)
```

Holding Shift moves and turns freely, in a view that sends modifiers. For a move, press it after the drag
has started: pressed before, it takes a selected annotation out of the selection, and nothing moves. Swift has no call that returns the
guide lines or the angle while something snaps, so the user feels the snap but sees no line.

## The keyboard

With the commands plugin, `annotation:delete` answers Delete and Backspace; <doc:Commands> shows how to run
it from a key press. Nothing else here has a command. Call these from key handlers of your own:

| Key people expect | Call |
|---|---|
| Command-D | ``AnnotationSelectionCapability/duplicate(offset:)``, as the menu above binds it with `keyboardShortcut` |
| Escape, while drawing or dragging | ``AnnotationDraftsCapability/cancel()``, then ``InteractionCapability/activateDefaultTool()`` to leave the tool |
| Escape, with a stamp armed | ``AnnotationDraftsCapability/disarmStamp()`` |

Leave these keys alone while someone types, in a text field of yours or in a text box on the page, when
``AnnotationDraftsCapability/editingRef()`` isn't `nil`.

## What people may change

`editable` names what may be changed by hand: `true`, `false`, or a list of kinds, spelled as the
`rawValue` of ``AnnotationSubtype``, such as `free-text`. A name it doesn't know is ignored without an
error, and that kind can't be changed.

```swift
try await annotations.updateSettings(#"{"editable":["highlight","ink"]}"#)
```

What's left out can still be selected and commented on, but it doesn't move or take typing, and a style
panel gets no properties for it. A measurement goes by its intent, such as `line-dimension`, not `line`. To turn one kind
into another by hand, both have to be in the list. `editable` is a setting of your app and changes nothing in the file, so
another app still lets people edit everything.
Swift has no call that answers whether one annotation is editable: keep the list you set.

This covers hands and `selection` calls. It doesn't change ``AnnotationInfo/canUpdate``, and your own
`update(_:_:)` still works on any annotation. To stop that too, leave the permission out; see
<doc:Permissions>.

### Locked annotations

These flags are saved in the PDF, on ``AnnotationCommonFields``, and other apps honour them:

| Flag | Selectable | What it stops |
|---|---|---|
| `locked` | yes | moving, resizing, turning and deleting by hand |
| `lockedContents` | yes | typing in it |
| `readOnly`, `hidden`, `noView` | no | everything by hand |

A lock isn't protection. ``AnnotationInfo/canUpdate`` reads `false` for a locked annotation, but
`update(_:_:)` and `delete(_:)` with its reference still go through, which is also how you unlock it.

## Rotated pages

On a page shown turned, a text box, a note, an attachment or a stamp is placed so it reads level for the
person placing it. So is what a tap with the square, circle or line tool makes. Pass `displayRotation` to the `drafts`
calls that take a point. Everything else, a drag with those three included, draws along the page.

A pointer sample from a view of your own carries the turn in the `rotation` of its `PointerPageHit`, which
``StageCapability/page(at:)`` gives you. Without it, the page counts as unturned.

The `upright` member of a tool decides which it is. It's on for the tools above, `.freeTextCallout`, `.distance`,
`.calibrate` and the form's field tools, and off for the others. A tool with `extends` takes the base's. To lay a built-in tool's
results along the page, register the change:

```swift
try await annotations.tools.register(toolJSON: #"{"id":"line","upright":false}"#)
```

> Note: Don't read `upright` from ``AnnotationToolsCapability/tools()``. In this version it's `false` for every tool,
> whatever is set, and `toolJson` leaves it out.
