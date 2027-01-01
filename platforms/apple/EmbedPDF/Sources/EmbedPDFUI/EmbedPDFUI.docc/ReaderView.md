# The reader in one view

Show a PDF with search, text selection, tools, links and form input in one SwiftUI view.

For screens that take a file URL, give the screen `.id(url)` where you present it. Save edits
before switching files.

`DataReaderScreen` takes `data`, the PDF's bytes, and uses them as its identity. Give it a
separate ID if two files can have identical bytes. Supply `askToOpen` to show the full address
and the ASCII host name before opening an external link. Open it only after the user agrees. The
article on links and actions shows how to check destinations.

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
shows under its field. The screens for nothing open and for a failure have no button, so add yours from the phase:

@Snippet(path: "EmbedPDF/Snippets/ReaderView/ScreensPerPhase")

The model creates its own viewer. To use an existing viewer, start with <doc:Components>.
Save your edits before opening another document or calling `close()`. A new open supersedes a
pending open. `close()` sets the phase to `.idle` and attempts to destroy the viewer. An open
that supersedes the close before it runs can reuse that viewer. Release sessions and
capabilities you no longer need.

The bar and the screens around it are fixed. ``PDFReaderView`` has no parameter that adds, removes or
moves a control, and none for colors; the `EmbedPDF` article on theming has what you can recolor. Put
your own controls around the view, or build the same screen from its parts (<doc:Components>). A reader with the default features
gets what a later version adds to `.all`. One you build from parts gets only the views you add.

No setting changes the size of the search bar's buttons: they're SwiftUI controls, sized by the system.

It looks the same at every width. There's no size class or breakpoint in it, so arrange your toolbar and
panels for iPhone and iPad yourself. It stays inside the safe area unless you tell SwiftUI otherwise.

On a phone, put the main tools within thumb's reach. This example moves the same bar above the
pages at 600 points, a breakpoint you choose. Pass the reader as `pages` and your controls as `bar`.

@Snippet(path: "EmbedPDF/Snippets/ReaderView/AdaptiveBar")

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

Every reader installs render and stage. With `.tools`, interaction registers `pointer`, `pan` and
`zoom`, and annotation adds tools such as `ink`, `square`, `freeText` and `note`. You can omit
`annotation()` in `configure:`. For `highlight`, `underline`, `strikeout`, `squiggly`, `insertText`,
`replaceText` and `redact`, include `.selection` too. Without the selection plugin those tools
aren't registered, even for a redaction you draw as a box.

Without `.tools` the reader has no annotation editor. The page image still shows annotations
the session may read.

`features` and `configure` are fixed once the model is made. To add tools while the app runs, such as after an upgrade, make a new
model and open the document in it.

The `Session` in a ready phase holds the models for the open document: `reader`, and `search`,
`selection`, `tools`, `overlay` and `form` when their feature is on, plus the `viewer`, the
`document` and its `pages`. A session belongs to one document, so read it from `phase` each time
rather than keeping one.

## Touch

On a ready document, a drag pans, a pinch zooms around the point where it started, and a double tap zooms.

- With `.selection`, a long press and then a drag selects text, and a tap clears the selection under
  the `pointer` tool.
- With `.links`, a tap on a link activates it, and the outcome reaches `onLinkActivation`. The
  reader moves to a link inside the document itself;
  your app decides whether to open a `.uri`. Check its scheme and ask the user to confirm the
  destination. The address comes from the PDF. With a `ViewerURIOpener` set on the viewer, that one
  gets the address and you get `.openedUri`, which needs nothing. `.links`
  needs no other feature: the reader loads each page's links when the page first comes into
  view. The reader doesn't mark links, and VoiceOver and the keyboard can't reach them. The `EmbedPDF`
  article on links and actions lays a button over each one.
- With `.tools`, while a tool other than the default is active, a drag goes to that tool instead
  of the pan, and text selection is off until the default tool is back. One finger draws, then, and
  two fingers zoom but don't scroll. To let people scroll while they draw, offer the `pan` tool beside
  the pen. The reader draws no handles, but a finger can still drag one from up
  to 24 points away, twice the reach that `hitSize` sets.
- With `.forms`, a tap on a field's box goes to the field, unless the active tool doesn't fill
  forms, such as a pen.

> Note: Long-press selection costs the pan two things. With `.selection` a pan begins only once
> the finger has moved more than 10 points, so the first 10 points of a drag don't scroll; the
> pan starts from where the drag crossed, so the page doesn't jump. And a still touch or a tap no
> longer stops a fling. A reader without `.selection` pans from touch-down and stops a fling
> where the touch lands.

## Select, move and resize annotations

With `.tools`, a tap on an annotation selects it under the default `pointer` tool, and a tap on empty
page clears the selection. Under `pointer` a drag always pans the page, so it can't move anything.
Offer the `pan` tool in your picker for that: while it's active, a drag that starts on an annotation
moves it, a drag from an edge or corner of a selected one resizes it, and a drag on empty page pans.

Most tools that draw or place annotations do the same with a drag that starts on an annotation: it
moves that annotation, and nothing is drawn. An ink stroke begun on top of a square drags the square.
Use `pan` for edits without drawing.
The ink eraser and the calibration line (`calibrate`) work over annotations. Like `zoom` and
`snapshot`, they leave `annotation-edit` off.

If you route touches yourself, call `try await interaction.wouldClaimTouch(sample)` on the
document's `InteractionCapability` with the initial `PointerSample` before starting a scroll.
Give the tool the gesture if it answers `true`. With annotation editing active, a handle
qualifies, as does a hit on a selected annotation when the whole selection can move.
If the check fails, cancel the gesture.

A selected annotation that can turn has one more handle, 32 points out from its edge, and a drag that
starts there rotates it. The reader doesn't draw that handle either, so a pan begun at that spot turns the
annotation instead. Turn it off if you don't draw one:

```swift
PDFReaderModel(configure: {
  $0.annotation(settingsJSON: #"{"chrome":{"rotationHandle":{"enabled":false}}}"#)
})
```

The reader draws nothing around a selected annotation, so without an outline of your own the user
can't tell what's selected. Listen for `.selectionChanged` and `.updated` on the document's
`AnnotationCapability.events`, read `selected()`, and draw a box in the page overlay at
`page.localRect(info.rect, info: pageInfo)`. Handles you draw at its corners are only a picture: give
them `allowsHitTesting(false)`, so the drag reaches the tool under them.

A move or a resize shows once the page image redraws, not while the finger moves. You can also edit
from your own controls: `AnnotationCapability.selection` updates, rotates, duplicates and deletes what's
selected. A markup that sits on text, such as a highlight, can be selected but not moved.

## Select and copy with a mouse

On the Mac the reader takes the same gestures: press, hold and then drag to select text. A plain drag
pans. For selection on a plain drag, build the reader yourself and use a ``TextSelectionOverlay`` with
`activation: .drag`; <doc:Components> describes it.

The reader doesn't handle Command-C and has no context menu. Add both around it:

@Snippet(path: "EmbedPDF/Snippets/ReaderView/CopySelectedText")

The button is disabled while nothing is selected, so it leaves Command-C to the search field. While
text is selected on the page, the button can take the shortcut from the field.

On iOS there's no edit menu over selected text, and no place to add an item to one: the selection is
the package's, not the system's. Show a button of your own while `session.selection?.rects` isn't
empty.

## Return to where the reader was

Read the position with `StageCapability.viewpoint()` and pass it back in `goToPageIndex(_:options:)`.
It holds the page's index, a spot on that page and the zoom. None of these types is `Codable`, so copy
the values into a type of your own:

@Snippet(path: "EmbedPDF/Snippets/ReaderView/RestoreAPosition")

The position uses a spot on the page, so it works in a window of another size. Restore it after
the password prompt and once the reader shows its first page. Wait for restoration to finish
before replacing the saved position.

This example saves one position per local file URL when the scene leaves the foreground.
Switching files or closing a screen in the foreground doesn't save it. If you need that too,
await `savePosition()` before changing the screen's identity. Keep the same reader open until it
finishes. For private file names, use an opaque document ID as the storage key.

A page index stops matching once pages are
added, moved or removed before it. If the user can change stage settings, such as the page layout,
store the ones you offer and set them with `updateSettings(_:)` before you restore the position.
The fractions across and down the page refer to the way it's turned. Save `viewRotation()` too
and call `setViewRotation(_:)` before returning to that spot.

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
draws a stroke or shape while you make it. After a commit it holds the drawing until the displayed
revision changes or a two-second timer expires. Another hold on that page restarts the timer.
If the timer expires first, the mark disappears until the page redraws.

In a ``StageReaderView`` of your own, lay
`AnnotationOverlay(info:model:visiblePage:)` over each page with `session.overlay` and run its
`start()` once yourself. A model you build yourself takes
`revision: { reader.presentedRevision(for: $0) }`, the revision each page image shows, which
`StageReaderView` records as each render lands.

Each annotation change reads every page the overlay shows again, a commit on another page
included. The overlay never draws selection handles, and it doesn't draw a move, resize or rotate
while it happens: the result shows once the page re-renders. A form-field tool's preview draws
without the field's tint or placeholder.

> Important: ``PDFReaderView`` runs the reader's and the search bar's `task()`, and the form
> layer's and the annotation overlay's `start()`. Don't run them again.

## Add plugins

The features cover search, selection, tools, links and forms. For any other plugin, pass
`configure:`. It gets the `ViewerConfigBuilder` the model prepared for its features and returns
the one to start the viewer with, as `PDFReaderModel(configure: { $0.history().outline() })`. The
model calls it for each viewer it starts. Reach the added capabilities through the session's
viewer, as `session.viewer.history(for: session.document)`.

> Warning: Turning off a plugin a feature needs, as `{ $0.selection(false) }` does with
> `.selection` on, can give you `.failed` with `unsupported` when the model builds the session after
> opening or unlocking.
> Leave the feature out of `features` instead.

## Your own page overlay

``PDFReaderView/init(model:pageOverlay:onLinkActivation:)`` lays your view over each visible page,
above the text selection, the form layer and the annotation overlay, in the page's frame with its
origin at the page's top left. Your overlay's own gestures take a touch before the reader's drag
and before text selection. Convert a page rectangle with `localRect(_:info:)` on the
`StageVisiblePage`, and a point back with `pagePoint(_:info:)`. The overlay is one upright layer: `localRect(_:info:)` counts the
page's turn, but a view that should turn with the page is yours to rotate.

Give the overlay only the pins for the open file. Page references can repeat in other files.

@Snippet(path: "EmbedPDF/Snippets/ReaderView/PinsOnPages")

> Important: A tap on a button in the page overlay also reaches the page
> ([#237](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/237)). It can clear the selection, select an
> annotation or open a link, so a menu that acts on the selection often finds nothing. Put buttons in an `.overlay` over
> the whole ``PDFReaderView``, or build the reader from ``StageReaderView`` and claim their place with `overlayTakesTap`.

For a menu, the page overlay holds only a clear view that marks the place. The `EmbedPDF` articles on text and on annotation
tools each have one that does this.

SwiftUI can miss a change of `@State` that only the overlay's closure reads. Capture the value, as in
`{ [next] page, session in`, and the overlay is drawn again.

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
  menu on a dropdown and a popover on a list box. In a checkbox field with several boxes, such as
  "Yes" and "No", a tap on any of them checks the first, so give people a radio group instead.
- Typed text commits on Return, on Done, or when the editor loses the cursor. In a single-line
  box, Return ends the edit. The layer gives Tab and Escape no
  meaning of their own: on iOS the Previous and Next buttons over the keyboard move between text boxes, and
  from a hardware keyboard you can call ``FormLayerModel/focusNext(backward:)`` yourself. Picking a tool mid-edit closes the editor and still commits its
  text, except the Pan tool and the form plugin's own `form-fill` tool, which leave the editor
  open.
- A tap on a signature or image box makes it the target of the next mark or picture. The target
  arrives as `SignatureEvent.targetChanged` on the session's signature events.
- For VoiceOver each box carries the field's label, and a text or choice box its value.

A box takes a tap over at least 44 points each way where there's room, centred on it, but never
more than halfway to its neighbour and never past the page's edge. The 44 points are the minimum of
Apple's Human Interface Guidelines. The cost is that a touch up to 15.5 points outside a small box
lands on the box instead of the page under it. While the active tool doesn't fill forms, the
layer passes every touch on.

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

> Important: Pause input before saving, exporting or signing. Await any field writes your app
> started. Text in an open editor can still be a draft. Call `await session.form?.commitDrafts()`
> to finish the layer's pending text drafts. It gives you no list of failures and doesn't wait
> for every button or choice action. Check `draft(for:)` on each edited box. A later write can
> clear `error` or `lastRejection`.
>
> If you need to know when every change has finished, use controls that await and check each
> `FormCapability.setValue(_:for:)` result.
>
> A disabled box or an unloaded page can lose the failed text. Keep the answers you need and
> compare them with `FormCapability.value(of:)`. For a checkbox with several boxes, check
> each widget's `toggle?.checked` against the intended answer. Resolve any differences first.
> Another open or `close()` attempts a commit but doesn't save the file.
>
> Sign through `session.form?.sign(_:with:)` or `finish(_:with:)` to commit drafts before signing.
> A rejection these calls detect throws `invalid-input`. A failed write they detect throws its
> own error. The next call retries retained drafts unless newer text has replaced them.

The layer costs engine reads. Each write reads every loaded page's widgets again, each draft
written costs a value write and a read of every loaded page, and each stage revision, a scroll
included, reads the layer mode and settings.
