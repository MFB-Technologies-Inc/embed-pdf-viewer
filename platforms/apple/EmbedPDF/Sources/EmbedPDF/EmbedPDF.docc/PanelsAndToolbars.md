# Panels and toolbars

Build the controls around the pages: a toolbar, side panels, a menu at the selection, and tools of
your own.

The package draws the pages and a few panels. The layout around them is your app's, in SwiftUI,
UIKit or AppKit. This is what ships and what you build:

| Ships, in `EmbedPDFUI` | You build |
|---|---|
| `SearchBar`, `ToolPicker`, `HistoryControls` | the toolbar they sit in |
| `ThumbnailStrip`, `OutlinePanel`, `AttachmentPanel` | panels for comments, styles, stamps, signatures, redaction and measurement |
| `FormLayer`, `TextSelectionOverlay` | a menu over a selection, a style panel, a page organizer |

A panel you build yourself starts from the capability: <doc:Comments>, <doc:Annotations>,
<doc:Stamps>, <doc:Signatures>, <doc:Redaction>, <doc:Measurements>, and <doc:Pages> for an organizer.

## A toolbar

This screen owns one document. Before reusing it for another file, save or discard the edits.
Give each file its own screen with `.id(url)`. The screen opens its URL only while the model is
idle, so returning to it keeps your edits.

Put the buttons in your toolbar and call the capability. This one shows the zoom level and
shares the edited PDF. The default reader has no form editors. Finish pending edits before
sharing.

The system requests the PDF bytes when it prepares the transfer. Edits after the tap can be
included. For a copy fixed at the tap, prepare the bytes first.

> Warning: This incremental copy includes the original PDF, even after you remove content.
> If earlier content must stay private, follow <doc:OpeningAndSaving> and verify the saved
> copy before sharing.

Keep one `SharedPDF` with the open reader. The toolbar can disappear and return while the
system prepares the transfer. Keep the document open and the reader alive until it finishes.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ZoomAndShareToolbar")

``PDFViewer/save(_:mode:)`` gives you bytes, and everything after that is the platform's.
<doc:OpeningAndSaving> has `ShareLink`, `fileExporter` and printing in full.

For a floating bar, put the zoom level beside the page number in an `.overlay`. Reserve the
bar's height in the stage padding so the first page can scroll clear of it (<doc:ViewingPages>).

To let buttons, menus and keys share one definition, build the toolbar from <doc:Commands>.

### Switch the tools by mode

A mode chooses which buttons `ToolPicker` shows. Plugins, commands and shortcuts keep their
own permissions. Check the active tool before changing the row. Otherwise the previous
tool can stay active after its button disappears. For Fields, check
`form.canDesign()` before switching and `form.isDesigning()` afterward. Tapping the active
tool returns to the default, so check design mode again before editing fields.

If text is selected, choosing Highlight can mark it immediately. The tool model reports
activation errors. Watch for `.writeFailed` to catch failed edits (<doc:Annotations>).

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ToolbarPerMode")

Put both examples in the same file. Open `ModesReaderScreen(url: url, install: registerReview)`.
The bar registers `mode:review` for the ready reader. Run it from a menu as in <doc:Commands>
and show any refusal or error. The picker and command both wait for `choose`. A second
switch fails while the first is changing tools or publishing the mode.

The bar owns this viewer's command state. Each time it appears, it selects the pointer,
checks that field design is off and publishes Read. The command checks the document and
reader before switching. If a switch leaves the tool or published state uncertain, the bar
hides its tools and offers Return to Read. The command goes away with the bar or document.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ReviewMode")

`ToolPicker` is a row, and a column only at the accessibility text sizes. For a column beside the pages, draw your own buttons over the
`ToolModel`. Highlight can mark selected text as soon as you tap it.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ToolRail")

## Panels

A panel can be plain SwiftUI state: a `Bool` and an `.inspector` or a `.sheet`. The shell plugin
(``ViewerConfigBuilder/shell(_:)``) is worth its place when a command opens the panel, when each
document remembers its own, or when code far from the view has to open one. It holds which panels are
open and draws nothing. Add `.outline().shell()` in the reader model's `configure` closure.
Show these buttons for a ready session. Give `SidePanels(session: session)` the modifier
`.id(ObjectIdentifier(session.reader))` to discard the previous panel models when you switch.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ShellPanels")

Choose a panel id for each panel. Each document starts with none open. Give panels on one
side the same nonempty `exclusive` tag. Opening one closes the other. Untagged panels open
independently. ``ShellCapability/closeAll()`` leaves menus open.

To start with Comments open, subscribe to shell events and call
`try await shell.open("comments", exclusive: "side")` when there's room beside the pages.
On a phone, let the user open the sheet.

Check `shell.isOpen("comments")` or read `open` on the optional `shell.surface("comments")`.
Calling ``ShellCapability/open(_:exclusive:props:)`` again replaces the tag and props, clearing
either you omit. Use ``ShellCapability/updateProps(of:props:)`` to change the props alone.
Pass a `Codable`, `Sendable` value that encodes to a JSON object, such as a struct with
a `threadID` property. Read it with `props(as:)` on the ``ShellSurface``. Refresh the panel
yourself when its props change while it's open.

`toggle` takes the same group and props when opening a closed panel. This button opens comments
at the selected thread or closes the panel if it's already open. Give the button the same
reader identity as the panel. Decode the props as `[String: String]`.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ThreadButton")

### Open one from a command

By default, a ``CommandDefinition`` with a `panel`, `modal` or `menu` toggles it and is `active` while
it's open. So pressing its key a second time closes the panel. It doesn't put the cursor back in it:

```swift
import EmbedPDF

let find = CommandDefinition(
  id: "panel:search", labelKey: "Search", shortcuts: ["Mod+F"],
  panel: CommandPanel(id: "search", exclusive: "side", focus: true))
```

With `focus: true`, `focusRequest` on the ``ShellSurface`` is 1 once the command has opened the panel, and 0
again after it closes. Read it when the panel appears, and set your `@FocusState`. ``ShellCapability/open(_:exclusive:props:)`` has no
such option: only a command asks for focus. A command like this needs the shell plugin; without it the
command runs and nothing opens.

For Find to focus an already open panel, give the command a `run` handler instead of a panel
target. Open the panel if needed, then increment a request counter in your view model on the
main actor, even when the panel was already open. Reset the counter when the panel closes.
Give the field the panel's reader identity. On iOS 18 and macOS 15 or later, select the
query so typing replaces it.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/FocusSearch")

Give a custom sheet or overlay keyboard focus when it opens. Let Escape or your Back button
close it and return focus to the button that opened it.

### Menus

``ShellCapability/openMenu(_:)``, ``ShellCapability/closeMenu(_:)`` and
``ShellCapability/toggleMenu(_:)`` keep the open state of menus you draw yourself. SwiftUI's `Menu`
keeps its own, so you rarely need them. ``ShellCapability/closeAllMenus()`` is for a click outside or Escape,
``ShellCapability/openMenus()`` lists the open ones with the topmost last, and ``ShellCapability/isMenuOpen(_:)`` asks about one.

A menu command's `menu` names the submenu to draw inside another menu. Its `pressable` is
`false`. Unless you override `active`, it follows the open menu. On a custom button, announce
that state as expanded or collapsed to VoiceOver.

### Remember the layout

Store the open panels with the file and open them again next time. Here `data` holds the PDF.
A document id is local to a viewer, so use your own file identifier for storage.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/RememberTheLayout")

``ShellCapability/snapshot()`` also has the closed panels and the open menus, and
``ShellCapability/applySnapshot(_:)`` puts all of it back in one step. Use that pair within one run of
the app. The snapshot isn't `Codable`. It omits `focusRequest`, so restoring a layout doesn't
ask for keyboard focus.

### Shell events

Each event carries the `id` of the panel or menu that changed.

| ``ShellEvent`` | When |
|---|---|
| `.surfaceOpened` | a panel that was closed opened; new props on an open one say nothing. It has the panel's `id`, and its props through `props(as:)` |
| `.surfaceClosed` | a panel closed, one replaced by its `exclusive` neighbor included |
| `.menuOpened`, `.menuClosed` | a menu opened or closed |

## A menu over a selection

The reader has a page overlay: your view over each visible page, in the page's frame. Convert the
selection's rectangle with `localRect(_:info:)` and put a clear view there, so it follows every scroll
and zoom. Put the menu itself in an overlay over the whole reader, at that view's place. In the page overlay, a tap on a
button also reaches the page and clears the selection before the button's action reads it. <doc:Text> has one over selected text, and <doc:AnnotationTools> one over a selected
annotation.

The reader clips the overlay at the reader's edge. Each page can draw past its own edges,
where later pages can cover it. Position the menu in reader coordinates with `.position`.
This function tries above the visible selection, flips below it and stays inside the bounds
you give it. On `nil`, hide the menu. If the selection is still visible but there's too little
room, offer the actions in your toolbar or use a `.popover` for system placement.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/PlaceMenu")

For a form field, ``FormCapability/widgetAnchor(_:)`` gives the box's page and rectangle.

> Note: The reader doesn't use the system's text selection, so iOS shows no edit menu over selected
> text, and there's no place to add an item to one. Draw your own menu, as above. On the Mac, add a `contextMenu`.

## Tools in the interface

The interaction plugin holds one active tool per document. The hub and the render plugin bring these
four, and <doc:AnnotationTools> covers the rest:

| Tool | A drag | Also does |
|---|---|---|
| ``ToolID/pointer`` | selects text, where the reader sends it drags | selects annotations, follows links |
| ``ToolID/pan`` | scrolls, or moves the annotation it starts on | selects annotations, follows links |
| ``ToolID/zoom`` | nothing, until you add a handler | see the note below |
| ``ToolID/snapshot`` | takes that part of the page as an image | a click takes the whole page (<doc:Rendering>) |

In the package's reader, form fields take taps while the active tool enables
`form-fill`, as `pointer`, `pan` and `form-fill` do. In
a `StageReaderView` you build yourself, the pan tool scrolls only after you call
``StageCapability/registerScrollHandler(panFallback:)``. A `PDFReaderModel` with `.tools` calls it for you.

> Important: The package doesn't connect the zoom tool to anything. ``ToolID/zoom``, the `tool:zoom` command and its
> `Z` key make it the active tool, and then a drag neither zooms nor scrolls. Leave it out of your toolbar, or
> connect it yourself: <doc:ViewingPages>.

``InteractionCapability/activateTool(_:)`` switches, and
``InteractionCapability/activateDefaultTool()`` goes back to ``InteractionCapability/defaultToolID()``. ``InteractionCapability/tools()``
lists tools in registration order, built-ins first. Replacing one moves it to the end.
``InteractionCapability/tool(_:)`` and ``InteractionCapability/hasTool(_:)`` look one up.
``InteractionCapability/canUseTool(_:)``
returns `false` for an unknown tool or one you can't use. `ToolModel` grays out unavailable tools
but lets you tap the active one to return to the default.

To start in the pan tool, call `activateTool(.pan)` once the document is open. Or change the default:

```swift
import EmbedPDF

func setDefaultPan(_ interaction: InteractionCapability) async throws {
  try await interaction.updateSettings(InteractionSettingsPatch(defaultTool: "pan"))
}
```

It holds for the whole viewer, and documents you open later start in it. One that's already open keeps
its tool until you call ``InteractionCapability/activateDefaultTool()``.

In the package's reader, a new default also swaps what the two tools do, because every drag under the default tool
scrolls. With `pan` as the default, a drag no longer moves an annotation. The
pointer tool then gets the drags and moves annotations.
Long-press selection works only under the default tool too, and the reader draws selected text only then. With `pan` as
the default, people select text under `pan`, and a tap no longer clears the selection. With `activateTool(.pan)`, they
have to go back to `pointer` to select text.

### Hold a tool for a moment

``InteractionCapability/pushTool(_:)`` remembers the active tool and
``InteractionCapability/popTool()`` returns to it. With `.tools` enabled, apply
`.modifier(SpaceToPan(session: session)).id(ObjectIdentifier(session.reader))` to your reader. Reserve
Space for this control only when you're outside a text field. This example owns the tool
stack while the key is down. It waits for the previous observer before accepting another
press. If the previous tool was removed, register it again or activate a usable tool to
clear the stack. Choose Retry Space to pan to resume keyboard handling.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/HoldSpaceToPan")

Activating a tool in between forgets what was pushed. Even a temporary switch drops the
current gesture. The old handler can get neither `onUp` nor `onCancel`, with no end or cancel
event. Clear any preview on `.toolChanged` too.

### Add a tool

A tool is an id and the behaviors it turns on. Of the handlers enabled for it, the hub
asks higher priorities first, breaking ties in registration order. The first to accept
`onDown` gets the drag.

Import `EmbedPDF`, `EmbedPDFUI` and `SwiftUI`. This handler reports a tap in page points.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/AddAPinTool", slice: "handler")

### Install the tool in a reader

With `.tools` enabled, keep one `PinTool` in the model that owns the ready session. Put
`PinControls(session: session, pin: pin)` beside `PDFReaderView`. Give the controls
`.id(ObjectIdentifier(session.reader))`. Use a separate `PinTool` for each reader.

Choose Pin and tap a page. The console shows the page and the position in page points
from the top left of the unrotated page. Pin stays active for another placement. Cancel Pin
returns to the default, or to the pointer if the default is Pin or unavailable.

Closing the document ends the event stream. Leaving the screen cancels the wait. Cleanup
waits for a switch to finish, leaves Pin and removes both registrations. If it fails, keep
the same `PinTool` until `try await pin.remove()` succeeds or the document closes.
Finish any temporary tool pushes before removing Pin.

To select Pin by key, see <doc:Commands>. Put the controls in the same file as the handler.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/AddAPinTool", slice: "controls")

To keep other handlers available, include their tags in `enables`. Use `text-select` for text
selection, `scroll` for panning, `annotation-edit` for editing marks, `form-fill` for fields and
`link-nav` for links. Omit those tags to leave those behaviors out. Your handler can still
compete with one that accepts the tool by id. Install the corresponding plugins and check
which gestures your view forwards.

Pass a ``ToolPermission`` to `registerTool` to turn its button and command off for some users.
``InteractionCapability/activateTool(_:)`` doesn't ask it, so check in your handler too. Before
removing the active tool, call `activateDefaultTool()` with a different, registered default.
Removing the registration alone leaves the old tool id active.

Register tools and handlers for each document. Registering a tool under an existing id
throws ``PDFError/Code/conflict`` unless you pass `replace: true`. Keep each handler's
registration and remove it before installing the handler again.

A tool's `touch`, `.draw` or `.tap`, does nothing in the package's reader: every drag
under a tool other than the default goes to the tool. In your own view, you can use `.draw`
to send one finger to the tool and two to scrolling and zooming. For `.tap` or `nil`, send taps
as clicks and let drags scroll. Your view decides. The hub doesn't route touches by this field.

Wait for the release. A drag and a pinch also start with a press. The reader can deliver
a quick tap twice. This example filters a matching synthesized tap after a forwarded
gesture. The filter is a heuristic. Confirm each placement if every tap matters.

### Measure a drag

Register a tool with `enables: ["ruler"]` and its handler as for the pin above. This ruler
reports distances in page points. Between pages, `sample.page` is `nil`. The last sample on release
sets the reading. A point off the page or on a different page clears it. Send readings to
your view on the main actor. For real-world units, see <doc:Measurements>.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/Ruler")

`onHover` is for moves with no button pressed. The package's readers never send these. Use a
view that calls ``InteractionCapability/dispatchPointer(_:)``.

> Important: ``InteractionHandler`` methods run on the viewer's kernel thread for every sample. Return
> quickly, and never wait for the viewer or the main actor.

### The pointer's shape

``InteractionCapability/cursor()`` names the cursor to show, and `.cursorChanged` says when it changes.
While hovering over your handle, call
`try await interaction.claimCursor("app.handle", cursor: "crosshair", priority: 10)`.
The highest priority wins. Release your claim on exit or removal with
`try await interaction.claimCursor("app.handle", cursor: nil)`. Switching tools clears all
claims, so claim again on the next hover.

No view in the package applies it, so on the Mac the pointer stays as it is until you map the names to
`NSCursor`. <doc:AnnotationTools> covers changing a tool's names.

### Tool events

| ``InteractionEvent`` | When |
|---|---|
| `.toolChanged` | a tool was made active, also when it already was. It has the `toolId` and the `previousToolId` |
| `.gestureStarted`, `.gestureEnded`, `.gestureCancelled` | a handler took a press, and how it ended. They have the `toolId`, the `pointerType`, and the `page` it began on, `nil` between pages |
| `.cursorChanged` | the cursor's name changed |

## iPhone, iPad and Mac

`PDFReaderView` looks the same at every width: the search bar on top and the pages under it. It has no
size classes or breakpoints of its own, so what moves on a narrow screen is your decision. Two things
do most of the work. SwiftUI shows an `.inspector` as a sheet on an iPhone, and a
`NavigationSplitView` collapses. Sheets need nothing special: put an `OutlinePanel` or a
`ThumbnailStrip` in one and dismiss it from `onActivation` or `onSelect`.

In a sheet, a vertical `ThumbnailStrip` uses 96-point thumbnails and 8 points of padding on
each side. Set the strip's width with `.frame(width: 120)` as above. For wider thumbnails,
build your column with `ThumbnailCell` and pass `size:`.

No view here folds a toolbar that's too wide. Put your variants in `ViewThatFits`, widest
first. Hide visible labels first, keeping the names for VoiceOver. Fold related buttons into
a `Menu`, then move lower-priority groups into More. Keep search, undo and the active tool
visible. Use the same resolved commands in the bar and the menu (<doc:Commands>).

The reader has no primary input flag. A device with a touchscreen can also have a pointer.
Use your app's input preference to choose control sizes, for example
`.controlSize(prefersTouch ? .large : .regular)`. Update it when the user switches input.

`ToolPicker`, `SearchBar` and `HistoryControls` stack vertically at the accessibility text sizes, so
leave them room to grow.

From a keyboard, the buttons and the search field are ordinary SwiftUI controls and follow the system's keyboard navigation setting. The pages
take no focus, so give each reader a focus of its own to send it keys, as <doc:Commands> does.

The reader stays inside the safe area unless you tell it otherwise. `ignoresSafeArea()` on
`PDFReaderView` takes its search bar under the notch with it. To run only the pages to the edge,
build the reader from `StageReaderView` and give the stage padding (<doc:ViewingPages>).

A full screen reader hides your bars, and needs a button that brings them back:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/FullScreenReader")
