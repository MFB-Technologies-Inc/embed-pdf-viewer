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

## Links

A link target is an ``AnnotationLinkTarget``: `.goto` with a ``PageDestination``, `.uri`, or
`.named`. A `.goto` destination is in page space, measured from the top left of the destination
page's visible box with y pointing down.

``AnnotationThreadsCapability/linkTarget(_:)`` reads the link attached to an annotation, and
``AnnotationThreadsCapability/setLink(_:on:)-(AnnotationLinkTarget,_)`` writes one. Reach the
threads part through ``AnnotationCapability/threads``. ``LinkCapability`` takes the same type in
``LinkCapability/resolve(_:)``, ``LinkCapability/activate(_:)-(AnnotationLinkTarget)`` and
``LinkCapability/label(for:)-(AnnotationLinkTarget)``.

## The parts of the capability

``AnnotationCapability`` covers the document's annotations as a whole, and hands out four parts:

- ``AnnotationCapability/selection``, an ``AnnotationSelectionCapability``, selects and edits the
  selected annotations. The select calls return at once; the calls that change annotations
  answer an ``AnnotationBatchResult`` rather than throw for one that failed.
- ``AnnotationCapability/tools``, an ``AnnotationToolsCapability``, reads and writes each tool's
  defaults. Tools that share a preset share their defaults.
- ``AnnotationCapability/drafts``, an ``AnnotationDraftsCapability``, drives the plugin's own
  drawing gestures from your controls, such as markup over a text range.
- ``AnnotationCapability/threads``, an ``AnnotationThreadsCapability``, holds replies, review
  statuses and marks. Each is an annotation of its own, written as a reply to the thread's root.

Pointer editing goes through the interaction plugin: forward pointer samples with
``InteractionCapability/dispatchPointer(_:)`` and the plugin's handlers draw, select and move
annotations under the active tool.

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

## In your interface

A `PDFReaderModel` with `.tools`, one of its default features, installs the interaction and
annotation plugins, and its ready session's `tools` is a `ToolModel` over them. Give it to
`EmbedPDFUI`'s `ToolPicker` to let the user pick a drawing or markup tool; <doc:GettingStarted>
shows one above the reader. `AnnotationModel` in `EmbedPDFModels` reads and edits a document's
annotations for a list or an inspector of your own: make it from
``PDFViewer/annotations(for:)``.
