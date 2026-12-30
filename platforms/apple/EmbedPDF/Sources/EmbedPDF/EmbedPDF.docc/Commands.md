# Commands

Give each action one id, with its label, state and shortcut, and run it from a button, a menu, a
palette or a key.

Install the commands plugin with ``ViewerConfigBuilder/commands(_:)`` and get the registry with
``PDFViewer/commands()``. The registry belongs to the viewer, not to a document, so most calls take
the document to act on and use the active one when you leave it out.

You don't need commands for a toolbar with a few buttons: call the capability and be done. They
earn their place once the same action shows in several places, or has to be turned off, translated
or bound to a key.

## Standard commands

The commands plugin can install ready-made commands for the other plugins' actions, for your menus,
buttons and command palette. Name the lists you want with
``ViewerConfigBuilder/standardCommands(_:)``, beside
``ViewerConfigBuilder/commands(_:)``, and give the viewer a ``StandardCommandsPlatform`` for the
clipboard and the files:

@Snippet(path: "EmbedPDF/Snippets/Plugins/RunStandardCommands")

| List | Commands | Category |
|---|---|---|
| `.stage` | `zoom:in`, `zoom:out`, `zoom:fit-width`, `zoom:fit-page` | `zoom` |
| | `page:next`, `page:previous`, `page:first`, `page:last` | `page` |
| | `view:rotate-clockwise`, `view:rotate-counterclockwise` | `view` |
| `.interaction` | `tool:pointer`, `tool:pan`, `tool:zoom`, and `tool:<id>` for every other registered tool | `tool` |
| `.selection` | `selection:copy` | `selection` |
| `.annotation` | `annotation:delete` | `annotation` |
| `.history` | `history:undo`, `history:redo` | `history` |
| `.render` | `tool:snapshot` | `tool` |
| | `snapshot:copy`, `snapshot:save`, `snapshot:clear` | `snapshot` |
| `.document` | `document:download`, `document:print` | `document` |

Each is enabled only when it can do something: `selection:copy` with a selection the user may copy, `annotation:delete` with a selected
annotation they may delete, undo and redo with a step to take, the snapshot commands with a snapshot, and the page and zoom commands
while there's another page or zoom step in that direction.

A list doesn't install its plugin. Without the plugin its commands are there but disabled or
hidden, so name only the lists whose plugins you install.

`document:print` never prints, because printing isn't implemented. For an open document it's hidden by
default, and shows disabled when the `notAllowed` setting in ``CommandsSettings`` is `.disable`. With
no document, or one that's still loading, locked or failed, it can still show. Leave it out of your
menus by its id.

> Important: Without ``PDFViewer/setCommandsPlatform(_:)``, a copy throws
> ``PDFError/Code/invalidInput``. `document:download` and `snapshot:save` throw
> ``PDFError/Code/unsupported`` when nobody saves files: neither that platform nor a ``ViewerFileSaver``.

### Store what a command saves

`document:download` and `snapshot:save` hand their file to your ``ViewerFileSaver``, which you set with
``PDFViewer/setPlatform(_:)``. The command waits for it. When it returns `.saved`, the command is `.executed`, and the document has no unsaved changes. When it throws,
the command throws and the changes stay unsaved. For a user who cancels, return `.cancelled`: the command is `.executed` then too, and
the changes stay unsaved. To tell the two apart, call ``PDFViewer/saveDocument(_:mode:)`` instead of the command. It returns `.saved` or `.cancelled`.
If you keep a flag for unsaved changes, clear it for this command too, as <doc:OpeningAndSaving> shows.

> Warning: Check `context.kind` before you store the bytes as the document. It's `.document` for the document and `.snapshot`
> for a snapshot, and a snapshot can overwrite the PDF otherwise. The `name` is the document's name, ending in `.pdf`, or
> `document.pdf` without one. A snapshot's is that name with the page number, such as `Report p2.png`.

This one uploads:

@Snippet(path: "EmbedPDF/Snippets/Commands/UploadFromACommand")

A ``StandardCommandsPlatform`` has a `saveFile(bytes:fileName:contentType:)` of its own, and it goes first for these commands. Pass
`savesFiles: false` to ``PDFViewer/setCommandsPlatform(_:savesFiles:)``, as the first sample does, to leave files to the ``ViewerFileSaver``. An app
that saves there already can stay as it is, but it runs on the viewer's thread and has two limits. Returning counts
as saved, so a write that you start there and that fails later leaves the document marked as saved. And it can't say that the user cancelled.
Throw to fail the command.

## Show a command

``CommandsCapability/commands(document:)`` and ``CommandsCapability/resolve(_:document:)`` give a
``ResolvedCommand``: what a button needs right now. There's no stream of command changes. Read again
after each ``PDFViewer/observeStateRevisions()``, as this toolbar does:

@Snippet(path: "EmbedPDF/Snippets/Commands/CommandToolbar")

A scroll is a revision too, so the read runs often. Compare before you redraw, as the snippet does.

In a menu, a `Toggle` draws the check mark of a command that's on:

@Snippet(path: "EmbedPDF/Snippets/Commands/CommandMenu")

| Member | Use it for |
|---|---|
| `label` | the button's title, already translated. A `tool:` command's is the tool's id, such as `free-text-callout`, unless the translation plugin is installed: <doc:Translations> |
| `enabled`, `disabledReason` | graying it out, and the sentence that says why, when there is one |
| `visible` | leaving it out |
| `active`, `pressable` | a pressed look; `pressable` says the command is a toggle at all |
| `icon`, `iconAccent` | your own artwork |
| `shortcuts` | a hint in the menu |
| `menu` | the menu it opens, when it opens one |

`icon` is only a name, such as `zoom-in`. The package ships no artwork for it, so map the names you
use to SF Symbols or images of your own. The standard commands use these:

| Commands | `icon` |
|---|---|
| `zoom:in`, `zoom:out`, `zoom:fit-width`, `zoom:fit-page` | `zoom-in`, `zoom-out`, `fit-width`, `fit-page` |
| `page:next`, `page:previous`, `page:first`, `page:last` | `next-page`, `previous-page`, `first-page`, `last-page` |
| `view:rotate-clockwise`, `view:rotate-counterclockwise` | `rotate-clockwise`, `rotate-counterclockwise` |
| `selection:copy`, `snapshot:copy` | `copy` |
| `annotation:delete`, `history:undo`, `history:redo` | `delete`, `undo`, `redo` |
| `document:download`, `snapshot:save` | `download` |
| `document:print` | `print` |
| `tool:<id>` | the tool's id |
| `snapshot:clear` | none |

### Look one up

``CommandsCapability/commandIds()`` lists every id, ``CommandsCapability/hasCommand(_:)`` checks one, and
``CommandsCapability/command(_:)`` gives its definition. ``CommandsCapability/canExecute(_:document:)`` says whether it exists and is
enabled and visible right now. ``CommandsCapability/resolve(_:document:)`` is `nil` for an id that no command has, so hide that
button yourself.

## Define a command

A ``CommandDefinition`` with a ``CommandHandler`` is a command of yours. `run` is its work, in a
`Task` of its own, and the other closures answer how it shows:

@Snippet(path: "EmbedPDF/Snippets/Commands/DefineACommand", slice: "define")

``CommandsCapability/execute(_:document:args:)`` returns `.executed`, or `.rejected` with
`.notFound`, `.disabled` or `.hidden`. It asks the hooks again when it's called, so a button that's a
moment out of date can't run a disabled command. If `run` throws, ``CommandsCapability/events``
reports `.executionFailed` and `execute` throws a ``PDFError``: yours if `run` threw one, `operation-cancelled`
for a `CancellationError`, otherwise `operation-failed`. The bytes you pass as `args` reach `run` as
`argsJson`. Cancelling the task that waits in `execute` doesn't stop `run`.

> Important: `enabled`, `active`, `visible`, `iconAccent` and `locked` run on the viewer's kernel
> thread. Answer from state you already have. A hook that
> waits for the main actor stalls the engine.

State the hooks need from your app goes in with ``CommandsCapability/setAppState(_:)``, as JSON. Each
call replaces the whole value, every hook gets it as `appStateJson`, and the commands are worked out
again.

A label is a fixed string or a translation key, with no slot for a value. For "Delete 3 pages", take
the command's state and write that label yourself. <doc:Translations> says how a label is looked up.

A command can also open a panel, a menu or a sheet instead of running code. That's
<doc:PanelsAndToolbars>.

`register` also takes a list, under one ``Registration``. A tool you register gets a `tool:<id>` command by itself. Give it a label with
the string `commands.tool.<id>` (<doc:Translations>), or a shortcut by registering a command of your own under that id.

### Replace a standard command

Registering an id that's taken throws ``PDFError/Code/conflict``, unless you pass `replace: true`. The
`tool:<id>` commands are different: yours replaces one without an
error, apart from `tool:pointer`, `tool:pan`, `tool:zoom` and, with the `.render` list, `tool:snapshot`.
The replacement is a whole new command: nothing carries over, its shortcuts included.
``Registration/unregister()`` brings a standard command back.

@Snippet(path: "EmbedPDF/Snippets/Commands/DefineACommand", slice: "replace")

Download and print are worth replacing: one to save your own way, the other because the standard one never prints. The standard ones also
hide when the user may not download or print. A replacement doesn't, so ask ``PDFViewer/allows(_:in:)`` before you print. With your print
code in a function, the command, its key and your button all call the same one:

@Snippet(path: "EmbedPDF/Snippets/Commands/SaveAndPrintCommands")

## Keyboard shortcuts

The package binds none of these keys. Two views in `EmbedPDFUI` bind their own: `HistoryControls` takes
Command-Z and Shift-Command-Z, and `AttachmentPanel` Shift-Command-O. Pass each key press to
``CommandsCapability/matchStroke(_:isMac:inTextField:)``, which finds the command for the active
document, and run what it returns:

@Snippet(path: "EmbedPDF/Snippets/Commands/KeyboardShortcuts")

SwiftUI wants to know at once whether you took the key, and the match is a call to the engine, so the
sample takes every key the reader sees. The cost is that nothing behind it gets a key you don't use.
Don't put it around a view with a text field. Two readers on screen each need a focus state of their own, so that a key goes only to
the one with the focus. If you do handle keys while text is being edited, pass
`inTextField: true`: then none of your commands match.

A shortcut is modifiers and a key joined with `+`, such as `Mod+Shift+A`. The modifiers are `Mod`,
`Ctrl` or `Control`, `Meta`, `Cmd` or `Command`, `Alt` or `Option`, and `Shift`; `Mod` is Command when
`isMac` is `true`, which suits a hardware keyboard on an iPad too. Keys have the names the web gives
them, such as `ArrowRight`, `Escape` and `Enter`. An unknown modifier makes `register` throw.

| Shortcut | Command |
|---|---|
| `Mod+=`, `Mod+-`, and `Mod+NumpadAdd`, `Mod+NumpadSubtract` | `zoom:in`, `zoom:out` |
| `ArrowRight`, `ArrowLeft`, `Home`, `End` | `page:next`, `page:previous`, `page:first`, `page:last` |
| `V`, `H`, `Z` | `tool:pointer`, `tool:pan`, `tool:zoom` |
| `Mod+C` | `selection:copy`, or `snapshot:copy` when that's the one that can run |
| `Delete`, `Backspace` | `annotation:delete` |
| `Mod+Z` | `history:undo` |
| `Mod+Shift+Z`, `Mod+Y` | `history:redo` |
| `Mod+S`, `Mod+P` | `document:download`, `document:print` |
| `Escape` | `snapshot:clear` |

`tool:zoom` and its `Z` key turn on a tool that does nothing until you add a handler: <doc:PanelsAndToolbars>.

The two `Numpad` shortcuts match only a ``CommandKeyStroke`` with its `code` set. SwiftUI's `KeyPress`
doesn't have one, so the sample can't zoom in with the keypad's plus key.

When several commands share a stroke, the first one that can run wins, in the order they were registered. The standard
commands always come before yours, so yours gets a key such as `Mod+S` only while the standard one can't run. To take
the key for good, turn the standard command off, or register yours under its id with `replace: true`. A match can carry a `refusal`, for a
command that's turned off, not allowed or locked: show its `message` instead of running it.

On the Mac you can also give a menu item SwiftUI's `keyboardShortcut` and call `execute` from it. The
menu then shows the keys, and you keep them in step yourself.

### List the shortcuts

``CommandsCapability/shortcuts()`` pairs each shortcut with its command's id. The strings are as you
wrote them, `Mod+=` and all, and the package has no formatter for them:

@Snippet(path: "EmbedPDF/Snippets/Commands/KeyboardShortcuts", slice: "sheet")

## A command palette

``CommandsCapability/search(_:document:)`` returns the visible commands whose label or id contains
the text, ignoring case in the label. An empty query returns all of them.

@Snippet(path: "EmbedPDF/Snippets/Commands/CommandPalette")

## Turn commands off

Turn off a command by its id or a whole category. It disappears everywhere at once: `visible` is
`false`, `execute` returns `.rejected(reason: .hidden)`, and its key gets a refusal.

@Snippet(path: "EmbedPDF/Snippets/Commands/DefineACommand", slice: "off")

A category covers the ones under it, so `review` also covers `review.approve`. ``CommandsCapability/disableCommand(_:)`` and
``CommandsCapability/enableCommand(_:)`` take one command, which stays off while one of its categories is.
``CommandsCapability/disabledCategories()`` and ``CommandsCapability/disabledCommands()`` list what you turned off, and
``CommandsCapability/isCategoryDisabled(_:)`` and ``CommandsCapability/isCommandDisabled(_:)`` answer for one, the second also when a category did it.
``CommandsCapability/setDisabledCategories(_:)`` and ``CommandsCapability/setDisabledCommands(_:)``
replace the whole list, and `disabledCategories` and `disabledCommands` in ``CommandsSettingsPatch``
do the same through ``CommandsCapability/updateSettings(_:)``. The builder has no place for these, so
turn commands off right after ``PDFViewer/start()``. <doc:Permissions> has a snippet that does.

> Warning: This changes what people see, not what the engine allows. Your code, and any view that
> calls a capability directly, can still do it. To stop the action itself, leave the plugin out or
> narrow the scope.

## Why a command is refused

``CommandsCapability/refusal(_:document:)`` says why a command can't run by rule, with a sentence to
show:

| Reason | Meaning | How it shows |
|---|---|---|
| `.turnedOff` | you turned it off | hidden |
| `.notAllowed` | the document or the scope forbids it | hidden, or disabled with a reason when `notAllowed` is `.disable` |
| `.locked` | a `locked` hook returned a ``CommandSettingLock`` | disabled with a reason |

Only three standard commands check a permission this way: `document:download`, `document:print` and
`tool:snapshot`. The others are just disabled, with no reason. A command of yours can't declare a permission: answer it in `enabled`
from state you hold, or let the capability in `run` throw ``PDFError/Code/permissionDenied``.

The sentences are English in every language the package ships. Translate them under the keys
`commands.turnedOff`, `commands.notAllowed.default` and `commands.locked.default`; `{label}` is the
command's label. A sentence for one permission comes first when there is one: `commands.notAllowed.doc-download`,
`commands.notAllowed.doc-print` or `commands.notAllowed.doc-content-copy`. A ``CommandSettingLock`` can name its own in `reasonKey`.

A locked command shows disabled whatever `notAllowed` says, and still reads as `active` when its `active` hook says so.

## Follow what ran

``CommandsCapability/events`` yields `.executed` and `.executionFailed`, each with the command's id
and the document's. `.executed` has the `argsJson` it ran with too. A refused command yields neither.
