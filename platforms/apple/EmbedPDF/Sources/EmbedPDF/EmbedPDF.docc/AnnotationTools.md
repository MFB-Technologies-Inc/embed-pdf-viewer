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
| `.note` | a comment icon; see <doc:Comments> | the icon |
| `.link` | a link area; see <doc:LinksAndActions> | nothing |
| `.stamp`, `.attachment` | an armed stamp, or a file you pick; see <doc:Stamps> | the picture or a paperclip |
| `.distance`, `.perimeter`, `.area`, `.calibrate` | a measurement; see <doc:Measurements> | one corner of a `.perimeter` or an `.area`, otherwise nothing |
| `.redact` | a redaction mark, over text or an area; see <doc:Redaction> | nothing |

In JSON, and wherever a tool is a string, write its id with hyphens: `ink-highlight`, `free-text`,
`free-text-callout`, `insert-text`. ``ToolID``'s `rawValue` has it.

``AnnotationToolsCapability/tools()`` lists the registered ones at run time with their subtype, cursor
and defaults. `.pointer`, `.pan` and `.zoom` come from the interaction plugin and make nothing.

## Make your own tool

Write a tool as JSON, in the `tools` list of the annotation settings or later through
``AnnotationToolsCapability/register(toolJSON:)``:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/RegisterYourOwnTools")

`extends` copies a tool defined earlier, all but its `meta`. An id that's taken changes that tool.
Unregistering takes the change back.

| Member | What it sets |
|---|---|
| `id`, `extends` | the tool's id, and the tool it starts from |
| `defaults` | what it draws with: the fields of its kind, such as `color` and `strokeWidth` |
| `cursor` | a CSS cursor name |
| `clickCreate` | what a tap makes: `{"width":120,"height":40,"anchor":"center"}` (or `"top-left"`), `{"length":80,"rotation":0}` for a line, or `false` for nothing |
| `upright` | `true` to make it read level on a page shown turned |
| `ghost` | a preview before the tap: `true`, `false` or `{"opacity":0.3}` |
| `source` | for a tool that extends `stamp`: the picture it places; see below |
| `afterCreate` | what happens once it has drawn; see below |
| `meta` | anything of yours. Read it back from `toolJson` |

A definition the plugin can't use throws `operation-failed` with the reason, such as `tool 'x' extends
'nope', which isn't defined before it`, or a default its kind doesn't take. A default can't be a place
or an identity: `box`, `vertices` and `author` are refused.

### A stamp tool with its own picture

Give a tool a `source` of kind `bytes`, and each tap places that picture without asking for a file:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/AddAFixedStampTool")

The definition carries the whole picture, so keep it small. For a set the user picks from, use the libraries in
<doc:Stamps>.

## Change and remember the defaults

``AnnotationToolsCapability/updateDefaults(_:for:)-(AnnotationPatch,_)`` sets what a tool draws with
next, from the patch of the tool's subtype. ``AnnotationToolsCapability/defaults(for:as:)`` reads it
back typed:

@Snippet(path: "EmbedPDF/Snippets/Annotations/SetToolDefaults")

Tools that share a `preset` share their defaults. The plugin forgets them when the viewer is destroyed,
and there's no event for a change, so save them where your own controls change them, or when the app
goes to the background. ``AnnotationToolsCapability/defaults(for:)`` gives JSON to store, and the string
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
``AnnotationDraftsCapability/finishCreationDraft()``:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/FinishAShape")

``AnnotationDraftsCapability/creationDraft()`` describes the unfinished shape. Its `draftJson` has
`bounds`, `pointCount`, `minPoints` and `canFinish`, which is `true` from the third corner of a polygon
and the second of a polyline. Finishing earlier drops the shape.

> Note: `finishCreationDraft()` returns `nil` even when it made the shape. The new annotation is
> selected, so read it from ``AnnotationCapability/selected()``.

## Pick a file for a tap

The `.stamp` and `.attachment` tools ask for a file when nothing is armed. The viewer has no file
picker of its own: without yours, the tap does nothing. Install one with
``AnnotationCapability/setFilePicker(_:)``:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/PickAFileToPlace")

A `nil` answer places nothing, and so does a file that arrives after the user switched tools.

## Preview before placing

With a pointer that hovers, the `.note` and `.attachment` tools can show what a tap will place, at half
opacity. ``AnnotationDraftsCapability/hoverGhost(tool:at:on:displayRotation:zoom:)`` puts it at a point, and it comes back from ``AnnotationDraftsCapability/overlayItems(on:view:)`` with the
source `.ghost`. ``AnnotationDraftsCapability/clearGhost()`` takes it away. The reader sends no hover, so
this is for a view of your own. With `"ghost":true`, `.square`, `.circle`, `.line` and `.freeText` show one
too. The other tools place nothing with one tap, so they have none. The preview of a `.stamp` isn't
exposed: draw your own from ``StampCapability/assetPreview(_:)`` or the picture you armed.

## The cursor

Each tool names its cursor as a CSS name, such as `crosshair`. ``InteractionCapability/cursor()`` is the
one to show now, and ``InteractionCapability/setToolCursor(_:cursors:)`` replaces names for a tool:

```swift
try await interaction.setToolCursor(.ink, cursors: ["crosshair": "pen"])
```

Turning a name into an `NSCursor` or a pointer style is yours to do. `EmbedPDFUI`'s reader doesn't
change the pointer.

## Select by hand

What a hand can do depends on which view sends the pointer samples:

| Gesture | `EmbedPDFUI`'s reader | A view of yours that sends modifiers and click counts |
|---|---|---|
| Tap an annotation | selects it | selects it |
| Tap an empty spot | clears the selection | clears the selection |
| Shift-tap | selects only that one | adds it, or takes it out |
| Drag on an empty spot | scrolls | selects what the box touches, under `.pointer` |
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

`update` and `delete` change what they may and answer an ``AnnotationBatchResult``.

> Important: An annotation that's locked, that `editable` leaves out or that the user may not change is passed
> over without an entry in `failed`, and still appears in `applied`. A lock doesn't stop everything: `update` still
> changes the flags of a `locked` annotation, and its text unless `lockedContents` is set. Check ``AnnotationInfo/canUpdate`` or
> ``AnnotationInfo/canDelete`` before you tell the user it worked.
>
> `delete` still removes a locked reply or a locked member of a group along with what it belongs to. To keep
> those, call ``AnnotationCapability/canDelete(_:)`` for every selected annotation first: it's `false` then.

### Group, turn and duplicate

``AnnotationSelectionCapability/group()`` needs two or more on one page, and
``AnnotationSelectionCapability/canGroup()`` says whether it would work. The group is saved in the PDF.
``AnnotationSelectionCapability/rotate(by:)`` turns the selection clockwise by the degrees you pass, and
``AnnotationSelectionCapability/resetRotation()`` puts it upright.
``AnnotationSelectionCapability/duplicate(offset:)`` copies it 10 points right and down, or the other
way where the page ends, selects the copies, and undoes in one step.

## Show the selection, and a menu

The reader draws no outline and no handles, so without yours a user can't see what's selected. This
draws both an outline and a menu in the page overlay:

@Snippet(path: "EmbedPDF/Snippets/AnnotationTools/MenuAboveTheSelection")

Listen for `.updated` too: a move changes the box without changing the selection.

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

To write a value back, pass `{key: value}` as the patch of
``AnnotationSelectionCapability/update(_:)-(String)``, except for these:

- `textFormat`: call ``AnnotationSelectionCapability/toggle(_:)``. The patch reports success and changes nothing.
- `link`: call ``AnnotationSelectionCapability/updateLink(_:)``, for the same reason.
- The `cloudy` option of `borderStyle`: write `{"borderStyle":"solid","cloudyIntensity":2}`. A cloudy shape
  reads that way too, so look at `cloudyIntensity` before you show it as solid. Add
  `"cloudyIntensity":null` to every other style you write, or the cloud stays.
- `orientation`, which a form box selected in design mode has: the patch reports success and changes nothing.

> Important: This JSON is the engine's, so a release can add a control or a member. Skip a `control`
> you don't know instead of failing on it.

`label` is English. With the translation plugin installed, look `labelKey` up and fall back to it, as
<doc:Translations> shows:

```swift
let title = try await i18n.t(property.labelKey ?? "", fallback: property.label)
```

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

A touch grabs a handle from twice as far: the areas above double when the sample's `pointerType` is `.touch`, which
is what `EmbedPDFUI`'s reader always sends.

A box with a side shorter than six handles on screen, 48 points at the default size, is a small one. It has only its
four corner handles. They stand outside the corners, half a handle out on each side, so that the inside still moves
the box. Near the page's edge they come back in. Draw yours there, or they won't sit where the plugin takes the drag.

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
| Command-D | ``AnnotationSelectionCapability/duplicate(offset:)`` |
| Escape, while drawing or dragging | ``AnnotationDraftsCapability/cancel()`` |
| Escape, with a stamp armed | ``AnnotationDraftsCapability/disarmStamp()`` |

## What people may change

`editable` names what may be changed by hand: `true`, `false`, or a list of kinds, spelled as the
`rawValue` of ``AnnotationSubtype``, such as `free-text`. A name it doesn't know is ignored without an
error, and that kind can't be changed.

```swift
try await annotations.updateSettings(#"{"editable":["highlight","ink"]}"#)
```

What's left out can still be selected and commented on, but it doesn't move or take typing, and a style
panel gets no properties for it. A measurement goes by its intent, such as `line-dimension`, not `line`.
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
