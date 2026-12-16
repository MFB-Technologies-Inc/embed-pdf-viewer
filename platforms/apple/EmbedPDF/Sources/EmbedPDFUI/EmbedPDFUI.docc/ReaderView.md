# The reader in one view

Show a PDF with search, text selection, tools, links and form input in one SwiftUI view.

Here the screen takes `data`, the bytes of the PDF to show, from whoever presents it:

@Snippet(path: "EmbedPDF/Snippets/ReaderView/ReaderScreen")

## What the reader shows

`PDFReaderModel` starts a viewer, opens one document at a time and builds the models a reader
shows. ``PDFReaderView`` draws its phase: nothing while it's idle, a progress view while it
loads, a password prompt for a protected document, the error's detail after a failure, and for a
ready document a ``StageReaderView``, with a ``SearchBar`` above it when the model has
`.search`.

The model's `open`, `unlock(password:)` and `close()` never throw. The outcome is its `phase`:
`.idle`, `.loading`, `.locked`, `.ready` with a `Session`, or `.failed` with the `PDFError`. A
wrong password leaves the document locked and puts the reason in `unlockError`, which the prompt
shows under its field. A call made while an earlier open is still loading supersedes it.

## Pick the features

`PDFReaderModel(features:)` picks what the reader offers beyond showing and scrolling pages:
`.search`, `.selection`, `.tools` and `.links`, which together are `.all`, the default, plus
`.forms`, which isn't part of `.all`. Each feature installs only the plugins it needs:

| Feature | Plugins | Session model |
|---|---|---|
| `.search` | search | `search` |
| `.selection` | interaction, selection | `selection` |
| `.tools` | interaction, annotation | `tools`, `overlay` |
| `.links` | interaction, link | none: taps reach `onLinkActivation` |
| `.forms` | interaction, form, signature | `form` |

Every reader also installs the render and stage plugins. With `.tools`, the interaction plugin
registers the `pointer`, `pan` and `zoom` tools and the annotation plugin registers its drawing
and markup tools, such as `ink`, `highlight`, `square`, `freeText` and `note`. The annotation
plugin is already there, so `configure:` doesn't need to add it.

The `Session` in a ready phase holds the models for the open document: `reader`, and `search`,
`selection`, `tools`, `overlay` and `form` when their feature is on, plus the `viewer`, the
`document` and its `pages`. A session belongs to one document, so read it from `phase` each time
rather than keeping one.

## Touch

On a ready document, a drag pans, a pinch zooms and a double tap zooms.

- With `.selection`, a long press and then a drag selects text, and a tap clears the selection.
- With `.links`, a tap on a link activates it, and the outcome reaches `onLinkActivation`. The
  reader moves to a link inside the document itself; opening a `.uri` is your app's job. `.links`
  needs no other feature: the reader loads each page's links when the page first comes into
  view.
- With `.tools`, while a tool other than the default is active, a drag goes to that tool instead
  of the pan, and text selection is off until the default tool is back.
- With `.forms`, a tap on a field's box goes to the field, unless a tool other than the default
  is active.

> Note: Long-press selection costs the pan two things. With `.selection` a pan begins only once
> the finger has moved more than 10 points, so the first 10 points of a drag don't scroll; the
> pan starts from where the drag crossed, so the page doesn't jump. And a still touch or a tap no
> longer stops a fling. A reader without `.selection` pans from touch-down and stops a fling
> where the touch lands.

## Search and tools

The view scrolls to each search hit the bar reports active. Each page shows the hits with a
``SearchHighlightOverlay``, under the text selection and your page overlay, and there's no switch
to turn it off.

The view places no tool picker, because which tools to offer is your app's choice. Give
`Session.tools` to a ``ToolPicker`` where your layout wants one:

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/AddAToolPicker")

A tool the reader's plugins don't register, such as a form tool without `.forms`, shows a
disabled button.

With `.tools`, `session.overlay` is an `AnnotationOverlayModel`. The view runs its `start()` and
lays an ``AnnotationOverlay`` over each page, above the form layer and below your page overlay. It
draws a stroke or shape while you make it. After a commit it keeps drawing it until the page image
shows the new render, so the mark never blinks out. In a ``StageReaderView`` of your own, lay
`AnnotationOverlay(info:model:visiblePage:)` over each page with `session.overlay` and run its
`start()` once yourself. A model you build yourself takes
`revision: { reader.presentedRevision(for: $0) }`, the revision each page image shows, which
`StageReaderView` records as each render lands.

Each annotation change reads every page the overlay shows again, a commit on another page
included. Selection handles and a live move, resize or rotate aren't drawn by the overlay: they
show once the page re-renders. A form-field tool's preview draws without the field's tint or
placeholder.

> Important: ``PDFReaderView`` runs the reader's and the search bar's `task()`, and the form
> layer's and the annotation overlay's `start()`. Don't run them again.

## Add plugins

The features cover search, selection, tools, links and forms. For any other plugin, pass
`configure:`. It gets the `ViewerConfigBuilder` the model prepared for its features and returns
the one to start the viewer with, as `PDFReaderModel(configure: { $0.history().outline() })`. The
model calls it for each viewer it starts. Reach the added capabilities through the session's
viewer, as `session.viewer.history(for: session.document)`.

> Warning: Turning off a plugin a feature needs, as `{ $0.selection(false) }` does with
> `.selection` on, makes every open end in `.failed` with that capability's `unsupported` error.
> Leave the feature out of `features` instead.

## Your own page overlay

``PDFReaderView/init(model:pageOverlay:onLinkActivation:)`` lays your view over each visible page,
above the text selection, the form layer and the annotation overlay, in the page's frame with its
origin at the page's top left. Your overlay's own gestures take a touch before the reader's drag
and before text selection.

## Form input

`PDFReaderModel(features: [.all, .forms])` gives a reader that takes form input. `.forms`
installs the form plugin, the signature plugin and the interaction plugin (the pointer hub), and
the ready `Session` gets a `FormLayerModel` in `form`. Without `.forms`, `session.form` is `nil`.
A `configure` that leaves the signature plugin out still opens; a tap on a signature or image box
then does nothing.

The view lays a ``FormLayer`` over each page, between the text selection and your page overlay.
With `.tools` the annotation overlay sits between the form layer and your page overlay, so a
stroke drawn over a field shows.
The page image paints the fields. The layer draws only the viewer's highlighting over each widget
(its tint, edge and placeholder) and a control over its box:

- A tap toggles a checkbox or radio, runs a button's action, opens an editor on a text box, a
  menu on a dropdown and a popover on a list box.
- Typed text commits on Return, on Done, or when the editor loses the cursor. In a single-line
  box, Return ends the edit. Picking a tool mid-edit closes the editor and still commits its
  text, except the Pan tool and the form plugin's own `form-fill` tool, which leave the editor
  open.
- A tap on a signature or image box makes it the target of the next mark or picture. The target
  arrives as `SignatureEvent.targetChanged` on the session's signature events.
- For VoiceOver each box carries the field's label, and a text or choice box its value.

A box takes a tap over at least 44 points each way where there's room, centred on it, but never
more than halfway to its neighbour and never past the page's edge. Without that, a 13-point
checkbox at a phone's fitted zoom never takes a tap. The cost is that a touch up to 15.5 points
outside a small box lands on the box instead of the page under it. While a tool other than the
default is active, the layer passes every touch on.

`PDFReaderView` keeps a tap in one of those areas off the page. If you lay a ``FormLayer`` over your
own ``StageReaderView``, pass ``FormLayer/takesTap(at:on:info:model:passesTouches:)`` as its
`overlayTakesTap`. Without it, a double tap on a box also zooms, and a link under the box opens.

A tap or a double tap in a box's tap area goes to the box alone. It follows no link, clears no
text selection and doesn't zoom, so a double tap on a checkbox presses it twice. A long press
there belongs to the box too and starts no text selection: to select text right beside a small
box, press a few points further away. Beside the editor of a text box that is being edited, a
long press selects text as usual. A box near the page's edge gets a smaller tap area, since
the distance to the edge limits it on all four sides. One that touches the edge takes a tap only
on itself.

After a commit the box keeps showing the typed text until the page image shows it. A
`FormLayerModel` you build yourself needs the page's revisions for that: pass
`presentedRevision: { reader.presentedRevision(for: $0) }` and
`renderRevision: { reader.renderRevision(for: $0) }`. Without them, a text committed while an
earlier commit's image is being drawn shows its old value until the next image. The same happens
if you draw the page images yourself and call only `pageRendered(_:)`: call the reader's
`pagePresented(_:revision:)` first, as `StageReaderView` does.

The layer shows no errors. `session.form?.error` holds the latest failure of a write, a focus
move, a signature or image target, or a press whose action couldn't be started, and
`session.form?.lastRejection` the latest value the form's validation refused.

> Important: Text in an editor that's still open is a draft the document doesn't hold yet. Call
> `await session.form?.commitDrafts()` before you save or export; it writes every pending draft
> and returns once the writes land. The reader does the same before its next open or `close()`.
> Sign through `session.form?.sign(_:with:)` or `finish(_:with:)`, which commit the drafts first,
> rather than through the signature capability directly. A draft that doesn't land stops the
> signing before anything is sealed: text the form refuses throws `invalid-input` and shows in
> `lastRejection`, and a write that fails throws its own error and shows in `error`. Either way
> the text stays as the draft, except in a disabled box or on an unloaded page.

The layer costs engine reads. Each write reads every loaded page's widgets again, each draft
written costs a value write and a read of every loaded page, and each stage revision, a scroll
included, reads the layer mode and settings.
