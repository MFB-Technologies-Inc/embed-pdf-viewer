# Commands and panels

There's no toolbar, menu or side panel in the .NET packages: you draw those. Five plugins hold the
state behind them, so your views stay thin and a button, a menu item and a shortcut agree.

| Plugin | Capability | What it holds |
|---|---|---|
| `Commands` | <xref:EmbedPDF.CommandsCapability> | Named actions with a label, a shortcut, and whether each can run now |
| `Shell` | <xref:EmbedPDF.ShellCapability> | Which panels and menus are open, per document |
| `ViewManager` | <xref:EmbedPDF.ViewManagerCapability> | Panes side by side, each with its own tabs |
| `I18n` | <xref:EmbedPDF.I18nCapability> | Languages, and the text for each key |
| `Feedback` | <xref:EmbedPDF.FeedbackCapability> | Haptics, for a device that has them |

Install only what you use. An app with one toolbar and one side panel may not need any of them:
[the models](binding-models.md) already drive undo, search and tools. They pay off when several
places offer the same action.

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer> with the plugin installed,
`document`, an open <xref:EmbedPDF.DocumentInfo>, and `commands`, the viewer's
<xref:EmbedPDF.CommandsCapability>.

## Install the standard commands

The commands plugin starts empty. `StandardCommands` fills it with ready-made commands for the other
plugins' actions. A few of them need a clipboard, which your app gives through an
<xref:EmbedPDF.IStandardCommandsPlatform>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#commands-platform)]

Two of them store a file. Give that to [your viewer
platform](opening-and-saving.md#save-through-your-own-dialog), which can show a dialog and answer when it's
done. Name the lists you want, and pass `clipboard` and `appPlatform` to the viewer:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#standard-commands)]

> [!IMPORTANT]
> Without `SetCommandsPlatform`, a copy throws `invalid-input`. Without a platform that saves files,
> `document:download` and `snapshot:save` throw `unsupported`. When storing a file fails, the command throws
> your exception's message as a <xref:EmbedPDF.PdfException>, so show it.

Your platform gets the document as a PDF from `document:download`, and a picture of part of a page from
`snapshot:save`. The <xref:EmbedPDF.SaveFileContext> says which, and from which document, so look at its
`Kind` before you store the bytes as the document. A download suggests the document's `Name`, with `.pdf`
added when it's missing, or `document.pdf` without one, and a snapshot adds the page number, as in
`Report p2.png`.

An app that needs no dialog can store files in `SaveFile` instead: call `SetCommandsPlatform` without
`savesFiles: false`. The viewer calls it on its own thread and waits. Returning says that the file is
stored, and an exception fails the command and leaves the document unsaved. So write the file before
you return, and never hand the bytes to another task there: a failure after that is lost, and the
document counts as saved. It has no way to say that the user canceled, so a dialog belongs in the viewer platform.
`contentType` is `application/pdf` for the document and `image/png` for a
snapshot.

`Mod` in a shortcut is Command on a Mac and Ctrl elsewhere. The platform column says which member of
your platform the command calls. `SaveFile` stands for `SaveFileAsync` of your viewer platform when
that one saves the files.

| List | Command | Label | Shortcuts | Platform |
|---|---|---|---|---|
| `Stage` | `zoom:in` | Zoom in | `Mod+=`, `Mod+NumpadAdd` | |
| | `zoom:out` | Zoom out | `Mod+-`, `Mod+NumpadSubtract` | |
| | `zoom:fit-width` | Fit width | | |
| | `zoom:fit-page` | Fit page | | |
| | `page:next` | Next page | `ArrowRight` | |
| | `page:previous` | Previous page | `ArrowLeft` | |
| | `page:first` | First page | `Home` | |
| | `page:last` | Last page | `End` | |
| | `view:rotate-clockwise` | Rotate clockwise | | |
| | `view:rotate-counterclockwise` | Rotate counterclockwise | | |
| `Interaction` | `tool:pointer` | Select | `V` | |
| | `tool:pan` | Pan | `H` | |
| | `tool:zoom` | Marquee zoom | `Z` | |
| | `tool:<id>` | the tool's name | | |
| `Selection` | `selection:copy` | Copy | `Mod+C` | `CopyTextAsync` |
| `Annotation` | `annotation:delete` | Delete | `Delete`, `Backspace` | |
| | `annotation:disarm-stamp` | Cancel stamp | `Escape`, while a stamp waits to be placed | |
| `History` | `history:undo` | Undo | `Mod+Z` | |
| | `history:redo` | Redo | `Mod+Shift+Z`, `Mod+Y` | |
| `Render` | `tool:snapshot` | Snapshot | | |
| | `snapshot:copy` | Copy | `Mod+C` | `CopyImageAsync` |
| | `snapshot:save` | Save image | | `SaveFile` |
| | `snapshot:clear` | Clear snapshot | `Escape` | |
| `Document` | `document:download` | Download | `Mod+S` | `SaveFile` |
| | `document:print` | Print | `Mod+P` | |

`tool:<id>` stands for every other tool the document has, such as `tool:highlight` or a tool of your
own. Tool labels come from the [`I18n` plugin](#translate-your-interface). Without it a tool's label
is its id, `pointer`, while the other commands keep their English labels. The two rotate commands
turn [the view](viewing.md#rotate-the-view), not the pages in the file.

To [rename or translate](#add-and-change-text) a command, add a text for its key. That's `commands.`
and the id with a dot for the colon: `commands.page.next`, or `commands.tool.pan`. Five differ:
`commands.zoom.fitWidth`, `commands.zoom.fitPage`, `commands.view.rotateClockwise`,
`commands.view.rotateCounterclockwise` and `commands.annotation.disarmStamp`.

A list doesn't install its plugin. Without the plugin its commands are there, but disabled or
hidden. With it, a command is enabled while it has something to do: selected text your user may copy, a
snapshot, selected annotations they may delete, a step to undo, or another page or zoom step in that
direction.

> [!NOTE]
> `document:print` never prints, because there's no printing in the .NET packages. It's hidden for
> an open document, and shows disabled when [`NotAllowed`](#turn-commands-off) is `Disable`. Leave
> it out of your menus by its id. To print, save the document and hand the bytes to your platform's
> own printing.

To put your own printing behind the command, [replace it](#replace-a-standard-command). `printAsync` is
the method your Print button and [your UI handler's
`Print`](actions.md#handle-web-links-alerts-and-printing) call too:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#print-command)]

With `I18n` installed, write `commands.document.print` instead of `Print` there to keep the translated
label. Your version loses the permission check of the standard one, so ask
`AllowsAsync(DocumentPermission.Print, document)` in `printAsync`.

## Draw a toolbar

A <xref:EmbedPDF.ResolvedCommand> is a command as it stands now for one document, with everything a
button shows:

| Member | On the button |
|---|---|
| `Label` | Its text or tooltip, in the current language |
| `Icon` | An icon name, such as `zoom-in`. No artwork ships, so map it to your own |
| `IconAccent` | CSS colors for the icon, on a command of yours that sets them |
| `Enabled` | Whether a click would run it |
| `Active` | Whether it shows as on: the active tool, the zoom mode in use, an open panel |
| `Pressable` | Whether it's a toggle, so assistive technology should announce `Active` |
| `Visible` | Whether to draw it at all |
| `Shortcuts` | Keys to show beside it, as written in the table above |
| `DisabledReason` | A sentence for a tooltip, for a command [ruled out](#turn-commands-off) by the document or a lock |

Give assistive technology the shortcut and the `DisabledReason` too, through your framework's
accessibility properties of the button.

These are the icon names to map: `zoom-in`, `zoom-out`, `fit-width`, `fit-page`, `next-page`,
`previous-page`, `first-page`, `last-page`, `rotate-clockwise`, `rotate-counterclockwise`, `copy`,
`delete`, `undo`, `redo`, `download`, which `snapshot:save` has too, and `print`. A `tool:` command's
icon is the tool's id. `snapshot:clear` and `annotation:disarm-stamp` have none.

Any change in the viewer can change a button, so resolve again after each state revision. `show` is
your method that rebuilds the buttons, and `stop` a token you cancel when the toolbar goes away:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#toolbar)]

Started on the UI thread, this calls `show` there. The cost is one read of every command per
revision, scrolling included, though the stream skips revisions a slow reader missed. Compare
before you rebuild, or call `ResolveAsync` for the few ids a small toolbar has. It answers `null` for an
id nobody registered, so hide that button.

For a toolbar per mode, such as reading and reviewing, keep the mode in your own state with the command
ids each one shows. Nothing in the packages switches a mode. Go back to the default tool when it
changes, or a tool whose button is gone stays active:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#modes)]

To switch modes from a shortcut too, register [a command of your own](#add-your-own-command) for each,
such as `mode:review`, with the mode in the app state for its `active` hook.

`Shortcuts` come as `Mod+Shift+Z`, which isn't how people read keys. This writes them the way the
platform does, for a tooltip or a menu:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#shortcut-text)]

## Run a command

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#run-command)]

A command that can't run is an answer, not an exception. A run that fails throws its own error.
`argsJson` passes a JSON value to a command of yours. Leave `document` out to mean the viewer's
active document. Cancelling the token doesn't stop a command that has started. `CanExecuteAsync` says
whether a run would start now, and `HasCommandAsync`, `GetCommandAsync` and `GetCommandIdsAsync` say
what's registered.

`ObserveEvents` on the capability reports `Executed` and `ExecutionFailed` for every command,
wherever it was run from, which suits a usage log. Both have the `CommandId` and the `DocumentId`. The
first also has the `ArgsJson` it was run with, and the second the `Error`. A rejected one reports
nothing.

### Find a command by name

`SearchAsync` takes what your user typed in a command palette, here `query`, and returns the visible
commands whose label or id contains it. An empty query returns them all:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#palette)]

Commands that can't run now are in the result too, so grey out the ones whose `Enabled` is `false`.

## Handle the keyboard

The packages listen to no keys. Build a <xref:EmbedPDF.CommandKeyStroke> from your framework's key
event and ask which command it means. `editing` is whether a text field has focus:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#match-stroke)]

`Key` is a web key name: the character for a letter or a sign, else a name such as `ArrowLeft`,
`Home`, `Delete`, `Escape` or `Backspace`. `Code` is the physical key and matters only for the
keypad: `NumpadAdd`. Translate your framework's names once, in one table.

When commands share keys, one that can run now wins, so `Mod+C` copies a snapshot when there's no
text selection. When several can, it's the first one registered, and the standard commands come
before all of yours. To take a key from one of those, turn the standard command off or
[replace it](#replace-a-standard-command). A match with a `Refusal` is one this document or your settings rule out for good. A
match without one can still be only disabled for now, and `ExecuteAsync` then answers `Rejected`.

With `inTextField: true` nothing matches, so `Backspace` in an editor doesn't delete the selected
annotation.

The answer is for the viewer's active document, so make the one your user is in active first. Two
viewers in a window each have their own commands: send a key only to the one whose view has the focus.

> [!NOTE]
> The answer arrives after your key handler has returned, so it can't decide whether to mark the
> event handled. Decide from the list `GetShortcutsAsync` gave you earlier: handle the event when
> its keys are in it. The same list fills a shortcuts help window. It also has the commands that
> are refused or turned off, so leave out each one `GetRefusalAsync` gives a reason for.

## Add your own command

A command of yours sits beside the standard ones, in the same toolbar, palette and shortcuts. Here
`approve` is your own method:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#own-command)]

A shortcut is one key name after any of `Mod`, `Ctrl`, `Meta`, `Alt` and `Shift`, joined by `+`. `Ctrl`
is the Control key on a Mac too. List several to give a command more than one. `RegisterAsync` also
takes a list of definitions, and disposing its one registration removes them all.

The hooks read the app state, one JSON value you hand the plugin whenever yours changes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#app-state)]

`run` is called on the thread pool and may take its time, call the viewer and throw. The others,
`enabled`, `active`, `visible`, `iconAccent` and `locked`, run on the viewer's own thread: answer at
once from what you hold, and never wait for a viewer call there. One that throws counts as no: not
enabled, not active, not visible, no accent, no lock.

> [!IMPORTANT]
> Hooks are asked again only after something in the viewer changes. One that reads a field of your
> own keeps its old answer in the toolbar until then. Put what it depends on in the app state:
> `SetAppStateAsync` is itself a change, so every toolbar that follows revisions updates.

`LabelKey` is the label as it stands while the `I18n` plugin isn't installed. With it, the label is
the text for the command's id or for `LabelKey`, and the bare id when no language has either, so
[add the text](#add-and-change-text).

A label has no slot for a value, such as the count in "Approve (3)". Draw the value beside the label
in your own button. If the palette has to show it too, register the command again with
`replace: true` and a new `LabelKey`, or with `I18n` installed, add a new text for the command's id.

A definition can't name a permission either, so a command of yours stays enabled for a person who
may not do what it does. The `enabled` hook can't wait for the viewer either, so have it look in the
app state:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#command-permission)]

Then ask for each document you open and put the answer there. `mayApprove` is your own list of
document ids. Change it from one thread only, and take an id out when its document closes:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#command-permission-document)]

A `locked` hook returns a <xref:EmbedPDF.CommandSettingLock> while the choice is made elsewhere, by
your administrator say. The command then stays visible and shows its state, but can't run. Its
`ReasonKey` names a text of yours for the `DisabledReason`, instead of `commands.locked.default`.

The viewer keeps the handler, and what its delegates capture, until you dispose the registration or
the viewer.

### Replace a standard command

Registering an id that's taken throws `conflict` unless you pass `replace: true`. Your definition
then stands in whole, its shortcuts and categories included, until you dispose the registration:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#replace-command)]

## Turn commands off

Each command has categories, and turning one off takes its commands out of every toolbar and palette
at once. Their keys stop running them, but still match, with a `Refusal`. A standard command's
category is the part of its id before the colon, so `tool:snapshot` is in `tool` and not in
`snapshot`. A category covers those under it: `review` covers a `review.approve` of yours.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#turn-off)]

`EnableCategoryAsync` and `EnableCommandAsync` turn them on again. `SetDisabledCategoriesAsync` and
`SetDisabledCommandsAsync` replace the whole list, and so do the same names in
<xref:EmbedPDF.CommandsSettingsPatch>. For a settings screen, `GetDisabledCategoriesAsync` and
`GetDisabledCommandsAsync` read what's off, and `IsCategoryDisabledAsync` and `IsCommandDisabledAsync`
ask about one.

`GetRefusalAsync` says why a command won't run whatever the moment: `TurnedOff`, `Locked`, or
`NotAllowed` when the document or your scope doesn't allow `document:download`, `document:print` or
`tool:snapshot`. It's `null` for one that's only disabled right now, such as undo with nothing to
undo. Those three are hidden by default when they aren't allowed, and `NotAllowedMode.Disable` greys
them out instead, with the sentence in `DisabledReason`. Any other command the person has no right
to stays visible and disabled, and gives no reason.

> [!IMPORTANT]
> This changes your interface, not what the viewer permits. Code can still call
> `history.UndoAsync()` with the command off. To forbid an action, narrow the
> [scope](concepts.md#permissions).

## Switch tools

The pointer hub, <xref:EmbedPDF.InteractionCapability>, holds one active tool per document. Its own
tools are `Pointer`, the default, `Pan` and `Zoom`. The render plugin adds `Snapshot`, and
[the drawing tools](drawing-tools.md) come from the annotation plugin. A picker can use the `tool:`
commands or bind [`ToolModel`](binding-models.md#bind-a-tool-picker).

Push a tool to hold it for a moment, such as panning while Space is down. Here `interaction` is the
document's hub:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#hold-tool)]

To open documents with another tool, set `DefaultTool` through `UpdateSettingsAsync`. It applies to
documents opened afterwards and to `ActivateDefaultToolAsync`, not to the tool in use.

The hub's reads are `GetToolsAsync` for every tool, `GetToolAsync` for one or `null`, `HasToolAsync`,
`GetActiveToolIdAsync` and `GetDefaultToolIdAsync`.

### Make a tool of your own

A tool is an id, a cursor and tags, and a handler takes the gestures of the tools whose tag it
knows. This one drops a pin:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#pin-tool)]

Register both for each document, with `handler` a `PinHandler`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#register-tool)]

A tool id that's taken throws `conflict`, unless you pass `replace: true`.

A tool you drag with, such as a ruler, keeps the point where the drag began and follows it in `OnMove`.
`OnHover` gets the moves with no button down, for a preview at the pointer. `show` draws the line over
the page, and `hide` takes it away:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#ruler-tool)]

The tool puts nothing on the page: that's your view's work. Keep each pin's page and point, and place
the pins again whenever the camera moves, so they stay on their spot through a scroll, a zoom or a
turn. `show` replaces the markers you drew before:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#show-pins)]

With the `Interaction` list, your tool gets a `tool:pin` command, whose label is the bare id until
you add a text for `commands.tool.pin`. It has no shortcut. For one, register a command of your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#tool-command)]

Go back to the default tool before you unregister yours. The hub doesn't, and the document is left
with an active tool nobody handles. Your page view has to [send pointer
events](viewing.md#pointer-touch-and-wheel) for any of this to run.

When only some users may use the tool, pass `permission` to `RegisterToolAsync`. `CanUseToolAsync`
and the `tool:pin` command follow it, but it doesn't stop the tool: `ActivateToolAsync` still turns
it on and your handler still gets the gestures. Check again in the handler.

`ObserveEvents` on the hub follows it all:

| Event | When |
|---|---|
| `ToolChanged`, with `ToolId` and `PreviousToolId` | A tool was activated, also the one that was active already |
| `GestureStarted`, `GestureEnded`, `GestureCancelled`, with the `ToolId`, the `Page` it began on and the `PointerType` | A handler took a gesture, and how it finished |
| `CursorChanged` | The pointer should look different: map the CSS name in `Cursor` to your framework's |

Switching tools in the middle of a gesture drops it: no `GestureEnded` or `GestureCancelled` comes,
and the handler gets neither `OnUp` nor `OnCancel`. Holding Space can do that. Treat `ToolChanged`
as the end of any gesture.

A tool's cursor shows while the pointer is over a page. `SetToolCursorAsync` swaps one cursor name
for another, for a cursor picture of your own, also on a built-in tool. `CursorChanged` then carries your
name, and `null` brings the tool's own back:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#tool-cursor)]

A cursor that shows a value, such as the pen's color, takes a new call whenever the value changes.

## Track open panels

The shell plugin remembers which panels are open. Use it when a command, a shortcut or another
panel opens one, or when you want the layout back later. For a single panel one button toggles, a
`bool` of your own is enough.

A panel is any id you choose. Panels that share an `exclusive` name close each other, so "left" and
"right" give one on each side, and a panel without a name stays open beside them all. Props are a
small JSON object for the panel to read. Here they're a record with its source-generated context,
and `threadId` is the comment thread to show:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#panel-props)]

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#panels)]

The state belongs to the document and goes when it closes. A document starts with no panel open, so open
yours after each open, or [put a layout back](#remember-the-layout). Opening an open panel again replaces its
props and `exclusive` name, so leaving them out clears them. `UpdatePropsAsync` changes the props
alone.

`CloseAsync("comments")` closes a panel, `ToggleAsync("comments", exclusive: "left")` is a button that
opens and closes it, and `CloseAllAsync` closes every panel of the document and leaves the menus.
`ListOpenSurfacesAsync` gives the panels that are open.

`ObserveEvents` reports each change of what's open:

| Event | When |
|---|---|
| `SurfaceOpened`, with the props | A closed panel opened |
| `SurfaceClosed` | A panel closed, by itself or for an exclusive one |
| `MenuOpened`, `MenuClosed` | The same for menus |

> [!NOTE]
> New props for an open panel, and a request to focus it, raise no event. Read the surface again
> on <xref:EmbedPDF.PdfViewer.ObserveStateRevisions*> to follow those.

### Open a panel from a command

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#panel-command)]

The command shows as `Active` while the panel is open. Set `Menu` to toggle a menu, or `Modal` for a
surface in the `modal` exclusive group. Without the `Shell` plugin, such a command runs and does
nothing.

`Focus` raises the surface's `FocusRequest` each time it opens. When the number rises, move the
keyboard focus into the panel, to its search field say. It's 0 again once the panel closes, so reset
the number you remember then. `OpenAsync` has no focus argument, so only a
command can ask for it. The command toggles all the same: a second press of its shortcut closes the
panel, also with `Focus`. To keep a Find panel open and go back to its field, give a command of your own a
`run` that calls `OpenAsync` and focuses the field.

Menus are a stack beside the panels, for menus you draw yourself: `OpenMenuAsync`, `CloseMenuAsync`,
and `CloseAllMenusAsync` for a click outside. `ListOpenMenusAsync` has the open ones in the order they
opened, the one on top last. Your framework's own menus need none of it.

### Remember the layout

A snapshot is plain data. Here `shell` is one document's capability, and `other` the one to restore
into:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#panel-layout)]

## Show documents side by side

The view manager sorts the viewer's open documents into panes, each a strip of tabs with one
showing. The first document you open creates a pane, and each later one joins the focused pane. Here
`left` and `right` are two open documents:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#panes)]

You draw each pane as a tab strip over a page view. These are the calls behind it:

| Call | What it does |
|---|---|
| `SplitPaneAsync` | Moves a document into a new pane beside the focused one, or beside `from`, and focuses it |
| `CreatePaneAsync` | Adds a pane at the end, empty or with the documents you pass moved into it, and focuses it |
| `RemovePaneAsync` | Removes a pane and closes nothing. Its documents go to `movingDocumentsTo`, or else to the focused pane, or to the last one left if this one had the focus |
| `MovePaneAsync` | Puts a pane at another place in the order |
| `SetFocusedPaneAsync` | Records which pane your user is in; `null` is none |
| `SetActiveDocumentAsync` | Shows another of the pane's tabs |
| `MoveDocumentAsync` | Moves a tab inside its pane, or from one pane to another |
| `AddDocumentAsync` | Puts an open document in a pane, and takes it out of the one it was in |
| `RemoveDocumentAsync` | Takes a tab out without closing the document, which then has no tab. The next time a document opens or closes, it comes back in the focused pane |
| `ListPanesAsync`, `GetPaneAsync` | Every pane in order, or one, `null` for an unknown id |
| `GetPaneOrderAsync`, `GetFocusedPaneIdAsync` | Only the ids, and only the one with the focus |

A document that closes leaves its pane by itself. The pane stays, empty, until you
remove it. `ObserveEvents` reports `PaneCreated`, `PaneRemoved`, `FocusChanged` and `DocumentMoved`,
and none for a changed active tab, so read the panes again on a state revision.

Opening a document adds a tab and doesn't show it: the pane stays on the tab it had. To show the new
one, call `SetActiveDocumentAsync` with it and the pane `GetPaneOfDocumentAsync` gives.

While a document opens it's in its pane under a temporary id, such as `pending:2`, and
`DocumentMoved` comes for that id and again for the real one. Rebuild your tabs from
`ListPanesAsync` instead of keeping them by the ids in the events. An open that
[fails](opening-and-saving.md#open-a-document) keeps its tab under the temporary id, and stays the
viewer's active document, until you close it with `CloseAsync`.

> [!IMPORTANT]
> A pane's active document and the viewer's own are separate. When your user moves to another pane or
> tab, also call <xref:EmbedPDF.PdfViewer.SetActiveAsync*>, or a shortcut acts on the document they
> just left. An open is the other way around: it makes the new document the viewer's active one, so
> until you show its tab a shortcut acts on a document your user can't see.

No call throws for an id the view manager doesn't know, and most ignore it. `SetFocusedPaneAsync`,
`CreatePaneAsync`, `SplitPaneAsync` and `AddDocumentAsync` don't check: an unknown pane becomes the
focused one, and a closed document comes back as a tab. Check that the document is still open first.

## Translate your interface

The `I18n` plugin turns a key into text in the current language. It's one per viewer and works
before a document opens, so it can translate your password prompt too. Here `assembly` holds your
language files:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#languages)]

A language is a <xref:EmbedPDF.LocalePack>. In a file it's JSON, with the keys nested or dotted:

```json
{
  "code": "ar",
  "name": "العربية",
  "direction": "rtl",
  "translations": {
    "review:approve": "موافقة",
    "review": { "title": "مراجعة" }
  }
}
```

Embed `Locales/ar.json` in a project whose root namespace is `MyApp`, and its resource name starts
with the `MyApp.Locales.` above. Implement <xref:EmbedPDF.ILocaleLoader> to fetch files from
somewhere else, and `LocalePack.FromJson` reads such a file, for `RegisterLocaleAsync` too. A code in both
`Locales` and `LazyLocales` shows the texts of its pack until its file has loaded, which then replaces
them. The viewer starts in `Locale`, or in the fallback language when you leave that out.

> [!NOTE]
> The member is `direction`. A file that says `dir` loads without complaint and reads left to right.

### What comes translated

EmbedPDF has its own text for the standard commands, the tools, and a form field's purpose, in
English, Dutch, German, French, Spanish, Simplified Chinese, Swedish and Japanese. Register a pack
with one of those codes, even with no translations in it, and the labels follow. A dialect counts,
so `nl-BE` reads Dutch, while `zh-TW` doesn't read Simplified Chinese.

The ink eraser and the form button tool have no name in any of them. Neither do the sentences that
say why a command is refused, which stay English around a translated label. Add these keys to your
packs: `commands.tool.ink-eraser`, `commands.tool.form-button`, `commands.turnedOff`,
`commands.notAllowed.default` and `commands.locked.default`. The last three take the command's name
as `{label}`. For one permission, `commands.notAllowed.doc-download`, `commands.notAllowed.doc-print` and
`commands.notAllowed.doc-content-copy` come before the default. An error's `Detail` is English too, and
meant for your logs.

For a language of your own, translate [the commands and tools](#install-the-standard-commands) you
show, `outline.untitled` for a bookmark without a name, and if you show a field's purpose,
`form.purposes.name`, `.email`, `.organization`, `.organization-title`, `.date-signed`, `.signature`
and `.initials`, `form.hints.date-signed` and `form.anyone`.

### Switch the language

.NET has the user's language in `CurrentUICulture`. Match it to what you have, from the exact culture
to its parents:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#pick-language)]

`SetLocaleAsync` completes when the language is ready to use, after loading its file the first time.
Until then, and when the file doesn't load, the current language stays. A code you haven't
registered or listed throws `not-found`, a pack that doesn't load `operation-failed`, and a switch
that a newer one overtakes `operation-cancelled`. The `code` in a file has to be the one you listed,
or the call never returns. Its token counts only before the switch starts. To stop one that's loading,
switch to the language you want to stay in. After a failed load, the same call tries again.

A language picker lists `GetLocalesAsync`, each with its `Direction` and whether it's `Loaded`, and marks
the one `GetLocaleAsync` gives. A lazy language shows its code as its `Name` until it has
loaded, so keep the names of those yourself. `GetLoadingLocaleAsync` gives the one on its way, for a
spinner.

`UpdateSettingsAsync` changes the language, the fallback language and the list of packs while your app
runs, and `ResetSettingsAsync` goes back to your <xref:EmbedPDF.I18nConfig>. A reset doesn't undo a
`SetLocaleAsync`, which leaves the settings alone.

`ObserveEvents` reports `LocaleChanged`, with `Locale` and `PreviousLocale`, and `LocaleLoadFailed`,
with `Locale` and `Error`. A switch is also a state revision, so
a toolbar that follows those relabels itself. Text you fetched with `TranslateAsync` is a plain
string, so fetch it again on `LocaleChanged`.

### Add and change text

`count` is the number of comments:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#strings)]

A number named `count` picks the plural form by the language's own rules, from `one`, `other` and the
forms other languages have, such as `few`. `{name}` slots take the other parameters, and one without
a value stays as written, so you notice it.

Your text wins over EmbedPDF's for the same key. A key is looked up in the current language, then in
the fallback language, then `fallback` is used, and the key itself comes last. A key with neither
text nor fallback is reported once on standard error. The fallback language is `en` until you set
`FallbackLocale`. A lazy one is loaded as the viewer starts, and a switch waits for it. When it can't
load, the others show without it. `HasKeyAsync` says whether the current or the fallback language has a
key, to find the ones you missed.

`AddTranslationsAsync` needs the language registered or listed as lazy, `en` included, and throws
`not-found` otherwise. Its keys are dotted, not nested. To add a whole language later, use
`RegisterLocaleAsync`. Disposing the
registration it returns removes the language again. Switch to another one first: the viewer stays in
a language you remove, with your own texts for it gone.

### Right to left

`GetDirectionAsync` is the current language's direction: use it to mirror your toolbar and panels.
Don't mirror the pages, whose coordinates and layout don't depend on it. A right-to-left document
[says so itself](viewing.md#layout), whatever language your interface is in.

## Theme your views

The engine paints pages, and your views paint what's around and over them: the page's shadow, the
search highlights, the selection. The color settings are a shared place to keep those choices. They
hold CSS strings and paint nothing. Here `search` is a <xref:EmbedPDF.SearchCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/CommandsAndPanels.cs#theme)]

| Setting | For | Default |
|---|---|---|
| `Accent` on <xref:EmbedPDF.ViewerSettings> | Handles, outlines, anything without a color of its own | `#3858e9` |
| `PageBackground` | A page before its picture arrives | `#ffffff` |
| `PageShadow` | Around each page | `0 6px 18px rgb(0 0 0 / 0.18)` |
| `Highlight.Color` on <xref:EmbedPDF.SearchSettings> | Search hits | `#ffd500` |
| `Highlight.ActiveColor` | The active hit | `#ff9632` |
| `Highlight.BlendMode` | How hits mix with the page | `Multiply` |
| `Color` on <xref:EmbedPDF.SelectionSettings> | Selected text | none: your theme's |
| `Handles.Color` | The selection's touch handles | none: the accent |
| `Handles.Shadow` | The shadow of those handles | `0 1px 4px rgb(0 0 0 / 0.35)` |
| `Snapshot.BoxLook` on <xref:EmbedPDF.RenderSettings> | The snapshot tool's box | none: the accent |

Form fields have [settings of their own](forms-and-signatures.md). The values aren't checked, so a
typo surfaces only where you parse it. If you don't share colors between views, skip all this and
use your framework's own theming.

None of it reaches the file. An annotation's color is saved in the PDF and looks the same in every
reader. A dark theme darkens your interface and not the pages, which the engine draws as the
document says, with no dark or inverted rendering.

## Give haptic feedback

On a device with haptics, implement <xref:EmbedPDF.IPlatformFeedback> over your platform's API and
pass it as `Provider` in the <xref:EmbedPDF.FeedbackConfig>. The viewer calls it by itself in one
case: a long press that selects a word calls `Selection()`. The rest is for your own use, through
`SelectionAsync`, `ImpactAsync` and `NotifyAsync` on the capability.

Its members run on the viewer's own thread, so hand the call to your UI thread and return. Without a
provider every call does nothing, which is right for a desktop.
