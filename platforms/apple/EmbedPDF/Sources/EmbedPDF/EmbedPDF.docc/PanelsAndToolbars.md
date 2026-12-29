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

Put the buttons in your own toolbar and call the capability. This one shows the zoom level and shares
the edited document:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ZoomAndShareToolbar")

``PDFViewer/save(_:mode:)`` gives you bytes, and everything after that is the platform's.
<doc:OpeningAndSaving> has `ShareLink`, `fileExporter` and printing in full.

To let buttons, menus and keys share one definition, build the toolbar from <doc:Commands>.

### Switch the tools by mode

`ToolPicker` shows the tools you name, so a mode is a different list:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ToolbarPerMode")

Change the active tool when the mode changes, as the snippet does. Otherwise the last mode's tool stays
active with no button to show it.

`ToolPicker` is a row, and a column only at the accessibility text sizes. For a column beside the pages, draw your own buttons over the
`ToolModel`:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ToolRail")

## Panels

A panel can be plain SwiftUI state: a `Bool` and an `.inspector` or a `.sheet`. The shell plugin
(``ViewerConfigBuilder/shell(_:)``) is worth its place when a command opens the panel, when each
document remembers its own, or when code far from the view has to open one. It holds which panels are
open and draws nothing.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ShellPanels")

A panel is an id you choose; there's nothing to declare. Panels opened with the same `exclusive` tag
replace each other, so one side holds one panel. Without a tag they open independently.
``ShellCapability/closeAll()`` closes every one, and leaves menus open. The state belongs to one document, and a new document
starts with nothing open, so open your default panel in the same place you start following events.

``ShellCapability/open(_:exclusive:props:)`` hands the panel something to show, as a `Codable` struct,
and ``ShellCapability/updateProps(of:props:)`` changes it while it's open. The panel reads it back with
`props(as:)` on its ``ShellSurface``.

### Open one from a command

A ``CommandDefinition`` with a `panel`, `modal` or `menu` toggles it, and its button is `active` while
it's open. So pressing its key a second time closes the panel. It doesn't put the cursor back in it:

```swift
CommandDefinition(
  id: "panel:search", labelKey: "Search", shortcuts: ["Mod+F"],
  panel: CommandPanel(id: "search", exclusive: "side", focus: true))
```

With `focus: true`, `focusRequest` on the ``ShellSurface`` is 1 once the command has opened the panel, and 0
again after it closes. Read it when the panel appears, and set your `@FocusState`. ``ShellCapability/open(_:exclusive:props:)`` has no
such option: only a command asks for focus. A command like this needs the shell plugin; without it the
command runs and nothing opens.

### Menus

``ShellCapability/openMenu(_:)``, ``ShellCapability/closeMenu(_:)`` and
``ShellCapability/toggleMenu(_:)`` keep the open state of menus you draw yourself. SwiftUI's `Menu`
keeps its own, so you rarely need them. ``ShellCapability/closeAllMenus()`` is for a click outside or Escape,
``ShellCapability/openMenus()`` lists the open ones with the topmost last, and ``ShellCapability/isMenuOpen(_:)`` asks about one.

### Remember the layout

Store the open panels and open them again next time:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/RememberTheLayout")

``ShellCapability/snapshot()`` also has the closed panels and the open menus, and
``ShellCapability/applySnapshot(_:)`` puts all of it back in one step. Use that pair within one run of
the app: the snapshot isn't `Codable`.

### Shell events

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

There's no helper that flips a menu below the selection or keeps it on screen, so clamp its position
yourself, and hide it once the selection has scrolled out of the reader. The same rectangle works for a `.popover`, which the system does place. A page's overlay isn't cut off at the page's edge, but
the next page is drawn over what sticks out.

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

In the package's reader, form fields take taps only while the default tool is active, and only if that tool enables
`form-fill`, as `pointer`, `pan` and `form-fill` do. Under ``ToolID/pan``, or even ``ToolID/formFill``, a tap on a
field does nothing unless you made that tool the default. In
a `StageReaderView` you build yourself, the pan tool scrolls only after you call
``StageCapability/registerScrollHandler(panFallback:)``. A `PDFReaderModel` with `.tools` calls it for you.

> Important: The package doesn't connect the zoom tool to anything. ``ToolID/zoom``, the `tool:zoom` command and its
> `Z` key make it the active tool, and then a drag neither zooms nor scrolls. Leave it out of your toolbar, or
> connect it yourself: <doc:ViewingPages>.

``InteractionCapability/activateTool(_:)`` switches, and
``InteractionCapability/activateDefaultTool()`` goes back to ``InteractionCapability/defaultToolID()``. ``InteractionCapability/tools()``
lists every registered tool, yours included, and ``InteractionCapability/tool(_:)`` and ``InteractionCapability/hasTool(_:)`` look one up.
``InteractionCapability/canUseTool(_:)``
says whether the document allows a tool, and `ToolModel` already grays out a button for you.

To start in the pan tool, call `activateTool(.pan)` once the document is open. Or change the default:

```swift
try await interaction.updateSettings(InteractionSettingsPatch(defaultTool: "pan"))
```

It holds for the whole viewer, and documents you open later start in it. One that's already open keeps
its tool until you call ``InteractionCapability/activateDefaultTool()``.

In the package's reader, a new default also swaps what the two tools do, because every drag under the default tool
scrolls. With `pan` as the default, form fields take taps under it, but a drag no longer moves an annotation. The
pointer tool then gets the drags and moves annotations, and form fields take no taps under it.
Long-press selection works only under the default tool too, and the reader draws selected text only then. With `pan` as
the default, people select text under `pan`, and a tap no longer clears the selection. With `activateTool(.pan)`, they
have to go back to `pointer` to select text or fill in a field.

### Hold a tool for a moment

``InteractionCapability/pushTool(_:)`` remembers the active tool and
``InteractionCapability/popTool()`` returns to it:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/HoldSpaceToPan")

Activating a tool in between forgets what was pushed.

### Add a tool

A tool is an id and the behaviors it turns on. A handler says which behaviors it answers to and gets
the pointer while such a tool is active:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/AddAPinTool")

`enables` can name built-in behaviors too, such as `link-nav` or `annotation-edit`, to keep links and editing
working under your tool. A tool on the reader gets its drags and taps like any other. Pass a
``ToolPermission`` to `registerTool` to turn its button and command off for some users. ``InteractionCapability/activateTool(_:)``
doesn't ask it, so check in your handler too.

Tools and handlers belong to one document and have no place in the configuration, so register them again for each document you open. An id that's taken throws
``PDFError/Code/conflict`` unless you pass `replace: true`. A tool's `touch`, `.draw` or `.tap`, does nothing in the package's reader: every drag
under a tool other than the default goes to the tool.

Don't act on the down alone. A drag and a pinch to zoom start with one too, and the reader can deliver a quick
tap twice, so the handler above waits for the up and skips a repeat.

For a ruler or a crop box, follow the drag: take the press in `onDown`, send on the `page` point of each `onMove`, and finish in `onUp`. Off the
pages `page` is `nil`. `onHover` is for moves with no button pressed, and the package's readers never send those. It takes a view of
yours that calls ``InteractionCapability/dispatchPointer(_:)``.

> Important: ``InteractionHandler`` methods run on the viewer's kernel thread for every sample. Return
> quickly, and never wait for the viewer or the main actor.

### The pointer's shape

``InteractionCapability/cursor()`` names the cursor to show, and `.cursorChanged` says when it changes.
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

No view here folds a toolbar that's too wide. Put yours in SwiftUI's `ViewThatFits`, with the full row first
and a shorter one after it, and move the rest into a `Menu`. Keep search, undo and the active tool out of the
menu: people look for those first.

`ToolPicker`, `SearchBar` and `HistoryControls` stack vertically at the accessibility text sizes, so
leave them room to grow.

From a keyboard, the buttons and the search field are ordinary SwiftUI controls and follow the system's keyboard navigation setting. The pages
take no focus, so give each reader a focus of its own to send it keys, as <doc:Commands> does.

The reader stays inside the safe area unless you tell it otherwise. `ignoresSafeArea()` on
`PDFReaderView` takes its search bar under the notch with it. To run only the pages to the edge,
build the reader from `StageReaderView` and give the stage padding (<doc:ViewingPages>).

A full screen reader hides your bars, and needs a button that brings them back:

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/FullScreenReader")
