# Annotations

Read, create and edit annotations with typed drafts and patches, then measure, stamp and redact
with the plugins built on them.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Annotations/CreateAndEditAnnotations")

The annotation plugin needs interaction. Reach it with ``PDFViewer/annotations(for:)``.

## Read

``AnnotationCapability/get(_:)``,
``AnnotationCapability/list(_:)``,
``AnnotationCapability/selected()`` and
``AnnotationCapability/hitTest(at:on:)`` return
``AnnotationInfo``. It types what the engine keeps as text: `createdAt` and `modifiedAt` are
`Date?`, the subtype is an ``AnnotationSubtype``, colors are ``AnnotationColor``, and every
subtype except popup and widget has typed members of its own. `record` gives the generated
``AnnotationRecord`` back when you need a field the typed layer doesn't have.

``AnnotationCapability/refresh()`` re-reads every annotation from the engine and waits for it.

## Create and edit

Every subtype the engine creates from a field bag has a typed draft, such as
``SquareAnnotationDraft``, ``LineAnnotationDraft`` or ``FreeTextAnnotationDraft``, and a patch
to match. A patch changes only the members you set. Stamps and file attachments have a patch
only, because creating one needs image or file bytes.

The typed layer leaves out popup and widget. The JSON field bag,
``AnnotationCapability/update(_:_:history:)-(AnnotationRef,String,Bool)``, still takes those.

Three members repeat across the drafts and patches:

- `common` is an ``AnnotationCommonFields``: the name, subject, flags, reply and group every kind
  shares.
- `richText` is an ``AnnotationRichText`` of styled runs, on every kind but link and widget.
- `measure` is the ``PdfMeasurement`` scale of a dimension, on lines, polygons and polylines.

Rich text sets `contents` to its plain text. A free-text note written with the rich text
"Checked " and a bold "twice" reads back `"Checked twice"` in `contents`. A line drawn 144 points
long with a scale of `1 in = 1 ft` reads back its scale in `measure` and the label the engine
works out from it, `"18.00 ft"`, in `contents`.

> Important: Each write is checked against the engine's schema. A scale needs its `x`, `distance`
> and `area` formats, or the write throws ``PDFError/Code/invalidInput`` ("Missing x formats").
> And `contents` passed beside `richText` has to equal its plain text, or it's refused the same
> way.

A link and a stamp have no `blendMode`. The engine writes a blend mode while it draws an
appearance, and it draws neither.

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
in the JSON field bag, or in what you pass to `updateDefaults`, is dropped without an error.
Registering a tool with an `author` in its `defaults` is refused. Editing somebody else's
annotation leaves their name on it. An import keeps names too:
``AnnotationCapability/import(_:optionsJSON:)`` writes each annotation's `author` as the bundle has
it.

## Links

A link target is an ``AnnotationLinkTarget``: `.goto` with a ``PageDestination``, `.uri`, or
`.named`. A `.goto` destination is in page space, measured from the top left of the destination
page's visible box with y pointing down.

``AnnotationThreadsCapability/linkTarget(_:)`` reads the link attached to an annotation, and
``AnnotationThreadsCapability/setLink(_:on:)-(AnnotationLinkTarget,_)`` writes one. Reach the
threads part through ``AnnotationCapability/threads``. ``LinkCapability`` takes the same type in
``LinkCapability/resolve(_:)``, ``LinkCapability/activate(_:)-(AnnotationLinkTarget)`` and
``LinkCapability/label(for:)-(AnnotationLinkTarget)``.

## Edit free text on the page

The engine keeps the state of a text edit, and your app supplies the editor. No view in `EmbedPDFUI`
draws one, `PDFReaderView` included. Listen for `.editingChanged` on ``AnnotationCapability/events``:
show an editor over the annotation it names, and take the editor down when it names none.

@Snippet(path: "EmbedPDF/Snippets/Annotations/EditFreeText")

An edit starts in one of two ways:

- The user places a box with the `freeText` tool. The engine begins the edit itself, so a reader
  that offers this tool needs an editor, or the user gets an empty box and nowhere to type.
- Your app calls ``AnnotationDraftsCapability/beginTextEdit(_:)``, from a button for the selected
  annotation, say. A double tap in the reader zooms and never starts an edit.

> Important: Placing a box in an `EmbedPDFUI` reader with a quick tap can end the edit as soon as it
> starts, because the reader can pass such a tap to the engine twice. The empty box stays, selected.
> Keep a button that calls ``AnnotationDraftsCapability/beginTextEdit(_:)`` for the selected
> annotation, as the snippet does. Dragging out the box, or a slightly longer press, keeps the edit
> open.

Send the whole text to ``AnnotationDraftsCapability/draftContents(_:of:)`` on each keystroke. The
annotation takes it at once, and the engine writes it after a 250 ms pause in typing or when the edit
ends. ``AnnotationDraftsCapability/endTextEdit()`` ends it, and so does any tap that reaches the page,
inside the box or outside it.

That's why the snippet lays its editor over the whole reader and not in the page overlay, whose taps
go on to the page too: there, tapping to move the cursor would close the editor. In a
`StageReaderView` of your own you can keep the editor in the overlay and claim its taps with
`overlayTakesTap`.

To style part of the text, report the editor's selection with
``AnnotationDraftsCapability/setTextSelection(_:in:)``, in UTF-16 units as `NSRange` counts them. Then
``AnnotationSelectionCapability/toggle(_:)`` applies to that range instead of the whole box.
A `UITextView` or `NSTextView` gives you the range directly. SwiftUI's `TextEditor` reports its
selection only from iOS 18 and macOS 15.

> Important: `draftContents` replaces the text as plain text. The next keystroke you send drops the
> styling of single words, including styling the box had before the edit. A format on the whole box
> stays. Style a range once the typing is done, or write styled text with
> ``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)`` and the `richText`
> of a ``FreeTextAnnotationPatch``.

> Note: The page image still draws the annotation while it's edited, so give the editor an opaque
> background. The editor in the snippet uses the system font at its own size, not the annotation's.

## Tool defaults and style panels

``AnnotationToolsCapability/updateDefaults(_:for:)-(AnnotationPatch,_)`` sets what a tool draws with
next, from the patch of the tool's subtype. ``AnnotationToolsCapability/defaults(for:as:)`` reads it
back typed:

@Snippet(path: "EmbedPDF/Snippets/Annotations/SetToolDefaults")

For the annotations already selected, pass the same kind of patch to
``AnnotationSelectionCapability/update(_:)-(AnnotationPatch)``. Those calls are enough for a panel
whose controls you choose yourself.

To build a panel from the engine's own list of controls, read
``AnnotationToolsCapability/properties(for:)`` for a tool or ``AnnotationSelectionCapability/props()``
for the selection. Each ``AnnotationProperty`` names a field and its `control`. Its `propertyJson`
repeats `key`, `control`, `label` and `labelKey`, and adds what the control needs:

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

> Important: This JSON is the engine's, so a release can add a control or a member. Skip a `control`
> you don't know instead of failing on it.

## The parts of the capability

``AnnotationCapability`` covers the document's annotations as a whole, and hands out four parts:

- ``AnnotationCapability/selection``, an ``AnnotationSelectionCapability``, selects and edits the
  selected annotations. The select calls return at once. `update`, `delete` and `updateLink`
  answer an ``AnnotationBatchResult`` rather than throw for one that failed. The other calls that
  change annotations, such as `rotate` and `group`, throw.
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

Three plugins build on annotations.

``MeasurementCapability`` keeps page scales and calibration and reads out distances and areas.
It needs interaction and annotation.

``StampCapability`` keeps workspace stamp libraries, opened on an engine thread of their own.
Placing a stamp needs annotation. ``FileStampLibraryStore`` keeps libraries on disk between
launches.

``RedactionCapability`` marks regions, by area, page, search match or text selection, then
applies them. It needs annotation. ``RedactionCapability/markMatches(_:on:)`` honours a cancel:
it aborts the search, or stops between marks and keeps the ones it made.

> Warning: After you apply redactions, save with `.rewrite`, as `viewer.save(document, mode: .rewrite)`.
> The default incremental save keeps the original bytes at the start of the file, so what you removed
> can still be recovered from it. A signed document refuses a rewrite, so redact before anyone signs.

## In your interface

A `PDFReaderModel` with `.tools`, one of its default features, installs the interaction and
annotation plugins, and its ready session's `tools` is a `ToolModel` over them. Give it to
`EmbedPDFUI`'s `ToolPicker` to let the user pick a drawing or markup tool; <doc:GettingStarted>
shows one above the reader.

For a list or an inspector of your own, use the ``AnnotationCapability`` itself. Read the rows with
``AnnotationCapability/list(_:)``, read them again after `.created`, `.updated`, `.deleted`,
`.reordered` and `.resynced` on ``AnnotationCapability/events``, and edit with
``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)``. `AnnotationModel`
in `EmbedPDFModels` holds only whether the user may read and create annotations, for enabling your
controls.
