# Commands

Give each action one id, with its label, state and shortcut, and run it from a button, a menu, a
palette or a key.

Install the commands plugin with ``ViewerConfigBuilder/commands(_:)`` and get the registry with
``PDFViewer/commands()``. The registry belongs to the viewer. Most calls take
the document to act on and use the active one when you leave it out.

You don't need commands for a toolbar with a few buttons: call the capability and be done. They
earn their place once the same action shows in several places, or has to be turned off, translated
or bound to a key.

## Show a command

Start with zoom, undo and redo. The reader already installs the stage. Add history, the
registry and both standard command lists when you create the reader.

```swift
import EmbedPDF
import EmbedPDFUI

let model = PDFReaderModel(configure: {
  $0.history().commands().standardCommands([.stage, .history])
})
```

For each ready session, keep one `DocumentCommands(session: session)` in the document's
model. Put `CommandBar(actions: actions, formatShortcut: shortcutLabel)` in the toolbar.
Give the bar `.id(ObjectIdentifier(session.reader))`. Two viewers can use the same document id.

Use the same shortcut labels in the toolbar, shortcut sheet and command palette.

@Snippet(path: "EmbedPDF/Snippets/Commands/KeyboardShortcuts", slice: "formatter")

Read ``CommandsCapability/commands(document:)`` for a list or
``CommandsCapability/resolve(_:document:)`` for one button. Each ``ResolvedCommand``
gives you the current label and state. Leave hidden commands out and disable buttons that
can't run. There's no command change stream. Subscribe to ``PDFViewer/observeStateRevisions()``
before the first read and read again on each revision.

On a tap, pass the id and document to `execute`. Handle rejections and thrown errors.
`.executed` means the command ran. Undo and redo can still fail or skip changes. Before
enabling them, run `HistoryModel.task()` for the reader and show its `error` and `notice`
(<doc:UndoAndRedo>). Keep the document open until the work finishes.

The view's `.task` stops reading when the toolbar goes away. The document model finishes
a command even if you leave the screen and refuses a second start while it's busy.

@Snippet(path: "EmbedPDF/Snippets/Commands/CommandToolbar")

A scroll is a revision too, so compare before you redraw. Give VoiceOver the shortcut and any
`disabledReason` in the accessibility hint. For an icon, use the label as its name and tooltip.
The packaged outline and attachment rows have no tooltip for a long name. If you truncate one in
your own panel, show it in full with `.help(_:)`.

Give the menu the same reader identity and pass `{ actions.run($0) }` for `run`.
A `Toggle` draws a check mark for an active command.

@Snippet(path: "EmbedPDF/Snippets/Commands/CommandMenu")

| Member | Use it for |
|---|---|
| `label` | the button's title, already translated. A `tool:` command's is the tool's id, such as `free-text-callout`, unless the translation plugin is installed: <doc:Translations> |
| `enabled`, `disabledReason` | graying it out, and the sentence that says why, when there is one |
| `visible` | leaving it out |
| `active`, `pressable` | a pressed look; `pressable` says the command is a toggle at all |
| `icon`, `iconAccent` | your own artwork |
| `shortcuts` | a hint in the menu |
| `menu` | the id of the menu to show, as a submenu when this command is itself a menu item |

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
button yourself. With the `.interaction` list, even an unknown `tool:<id>` matches the family.
It resolves to a hidden command and execution returns `.rejected(reason: .hidden)` unless you
supply your own definition.

## Define a command

A ``CommandDefinition`` with a ``CommandHandler`` is a command of yours. `run` does the work in
a `Task` of its own. The other closures decide how to display it. Here `commands` comes from
`viewer` and `document` is an open document. The action logs a request for review.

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

A hook that reads a property of your app can leave the button stale. The viewer can reuse its
answer until viewer state changes. Send the values together as JSON with
``CommandsCapability/setAppState(_:)``. A new value replaces the viewer's command state.
Every hook receives it as `appStateJson`.

### Give a tool a shortcut

The `.interaction` list gives each registered tool a `tool:<id>` command. Add a translation
under `commands.tool.<id>` for its label. To add a shortcut, supply the whole command, including
the action and the hooks. With i18n installed, translate `Pin` or use `commands.tool.pin`
as the key.

Use the reader under “Keyboard shortcuts” below. Keep one `PinTool` for that reader and
pass it to `ReaderKeys`. In its ready branch, put
`PinControls(session: session, follow: followPin, pin: pin)` from <doc:PanelsAndToolbars>
and the key-handling content in a `VStack`. Move `.id(ObjectIdentifier(session.reader))`
to the stack. The controls install the tool and handler before registering the command.
Command-Shift-K selects Pin. Cancel Pin leaves the shortcut ready to use again.

Make these three edits to pass the tool to the controls.

1. In `KeyboardReaderScreen`, add `@State private var pin = PinTool()` after `let url: URL`.
2. Replace `.modifier(ReaderKeys(model: model))` with `.modifier(ReaderKeys(model: model, pin: pin))`.
3. In `ReaderKeys`, add `let pin: PinTool` after `let model: PDFReaderModel`.

This example owns the viewer's command state. To combine it with the toolbar mode in
<doc:PanelsAndToolbars>, define one `Codable` type for both. Have both commands decode
that type and one owner publish the complete value whenever either part changes.
Make the Review selection optional so you can hide that command during a switch
without clearing Pin's state. Refresh when permissions change independently of a tool switch. When the
controls disappear or the document closes, `followPin` unregisters the command before
the controls remove the tool.

@Snippet(path: "EmbedPDF/Snippets/Commands/PinCommand")

The Boolean closures on ``CommandHandler`` can't throw. If decoding `appStateJson` fails, return
`false`. That disables the button for `enabled`, clears its check mark for `active` and hides it
for `visible`. Disable a temporary action such as Copy with nothing selected. Hide or turn off a
command a user may never run, and enforce that restriction in the action too.

### Keep a command for the life of a screen

Prefix your own ids, as in `review:approve`, to avoid collisions with future standard commands.
The viewer keeps the handler and what it captures, including a screen's model. Keep the
``Registration`` and call ``Registration/unregister()`` when the screen goes away. Dropping it
leaves the command installed.

`register` also takes a list under one registration. A conflict partway through can leave earlier
commands installed without returning a registration to remove them. Register individually if
you need to undo a partial installation.

For “Delete 3 pages”, supply the count in your view. Swift command labels have no parameter
slots. To change a label in the palette and menus too, register the full definition again
with a new `labelKey` and `replace: true`. With translations installed, supply the new string
and check for a translation under the id, which takes precedence (<doc:Translations>).

A command can also open a panel, a menu or a sheet. See <doc:PanelsAndToolbars>.

### Replace a standard command

Registering an id that's taken throws ``PDFError/Code/conflict``, unless you pass `replace: true`. A
generated `tool:<id>` lets you register your own definition once without `replace: true`.
Explicit definitions such as `tool:pointer`, `tool:pan`, `tool:zoom` and, with the `.render` list,
`tool:snapshot` still need it.
The replacement is a whole new command: nothing carries over, its shortcuts included.
``Registration/unregister()`` brings a standard command back. A previous definition of your own
is gone. To keep a translated standard label, reuse its key, such as
`commands.document.download`, with the i18n plugin installed.

@Snippet(path: "EmbedPDF/Snippets/Commands/DefineACommand", slice: "replace")

By default, the standard commands hide when the user may not download or print. Check
permission in the replacement. This example takes your tracked save and print functions.
Return `false` for an unconfirmed save and throw on failure. Install the pair once for the
viewer. Keep both registrations so you can remove the commands.

@Snippet(path: "EmbedPDF/Snippets/Commands/SaveAndPrintCommands")

## Standard commands

The commands plugin can install ready-made commands for the other plugins' actions, for your menus,
buttons and command palette. Name the lists you want with
``ViewerConfigBuilder/standardCommands(_:)``, beside
``ViewerConfigBuilder/commands(_:)``, and give the viewer a ``StandardCommandsPlatform`` for the
clipboard. This example leaves files to a ``ViewerFileSaver``. Supply the PDF bytes as `data`.

> Warning: The standard download keeps the original PDF in the saved copy. Before sharing
> a file that must omit earlier content, follow <doc:OpeningAndSaving> and verify the copy.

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

The rotation commands turn the view. To turn pages in the file, see <doc:Pages>.

A list doesn't install its plugin. Choose the lists for the plugins you install. Here's what to
check when a button is missing or gray.

| Command | What it needs |
|---|---|
| Page, zoom step, undo or redo | Another page or step in that direction |
| `selection:copy`, `annotation:delete` | A selection the user may copy or delete |
| `tool:<id>` | A registered tool the user can use |
| `snapshot:copy`, `snapshot:save`, `snapshot:clear` | A snapshot |
| `document:download` | An open document the user may download |

`annotation:delete` discards the batch result. To delete exactly what the user confirmed,
follow “Delete by reference” in <doc:AnnotationTools>. A selection can change while you
check permissions. Use `annotations.selection.delete()` only if you can keep the selection
fixed from confirmation through deletion. Check your `editable` rules and
`annotations.canDelete(_:)` for each target first. Inspect `applied` and `failed`, then
read the annotations back. A skipped item can appear in `applied`.

`document:print` never prints, because printing isn't implemented. For an open document it's hidden by
default, and shows disabled when the `notAllowed` setting in ``CommandsSettings`` is `.disable`. With
no document, or one that's still loading, locked or failed, it can still show. Leave it out of your
menus by its id.

> Important: Without ``PDFViewer/setCommandsPlatform(_:)``, a copy throws
> ``PDFError/Code/invalidInput``. `document:download` and `snapshot:save` throw
> ``PDFError/Code/unsupported`` when nobody saves files: neither that platform nor a ``ViewerFileSaver``.

### Store what a command saves

`document:download` and `snapshot:save` hand their file to your ``ViewerFileSaver``. Set it with
``PDFViewer/setPlatform(_:)``. With `PDFReaderModel`, set it on `session.viewer` as soon as the
session is ready, before enabling saves. Repeat for each new viewer. The saver runs off the viewer thread.
Present dialogs on `@MainActor` and keep the main thread free while you await the save.

> Warning: Check both `context.kind` and `context.documentId` before writing to a document's
> destination. A `.snapshot` can otherwise overwrite the PDF. The standard download saves
> incrementally, including the original PDF. Check that the destination may receive it
> before uploading. If you need a rewrite, replace the command and use `.rewrite`
> every time. A later incremental download can put the original revisions back.

The command waits for your saver. Throw to fail it. Both `.saved` and `.cancelled` give an
`.executed` command. Call ``PDFViewer/saveDocument(_:mode:)`` directly to tell them apart.
Leave your own unsaved-changes flag alone for both commands. A snapshot doesn't save the
document, and edits can arrive during a download. To clear the flag, have a replacement
command use `changes.save(session, mode:)` from <doc:OpeningAndSaving>. Keep the document open on `false` or error.
See that guide for pending edits and the checks before closing.

Include `.document` in `standardCommands(_:)` when you create the reader. If you already
use a viewer platform, add the saver to it. Calling `setPlatform(_:)` replaces the platform
and can drop queued messages and addresses.

The suggested `name` ends in `.pdf` for a document (`document.pdf` without a name). A snapshot
adds the page number, as in `Report p2.png`. This saver uploads only one document. Give it a
dedicated HTTPS address where a completed PUT confirms storage. Replace the example URL
with that address. The saver refuses redirects. Pass `network` a dedicated session authenticated
for the document's owner, with isolated cookie storage. You can start with
`URLSession(configuration: .ephemeral)`. Sign in as shown in
<doc:OpeningAndSaving#Fetch-documents-yourself>. Keep that session with the account that opened
the document.

Serialize uploads to that address so an older copy can't arrive last. Create one `DocumentUpload`
for the ready session and keep it in the document model. Its initializer installs the saver once.
Call `download()` and show `message`. Route every upload to that address through the same model.

A fresh ephemeral configuration keeps cookies in a private, in-memory store.
Your app calls `network.finishTasksAndInvalidate()` after the last upload finishes, even if
the document closed earlier.

@Snippet(path: "EmbedPDF/Snippets/Commands/UploadFromACommand")

A ``StandardCommandsPlatform`` takes precedence for these commands. Pass `savesFiles: false`
to ``PDFViewer/setCommandsPlatform(_:savesFiles:)`` as in the clipboard sample to leave files to the
``ViewerFileSaver``. The commands platform's `saveFile(bytes:fileName:contentType:)` runs on the
viewer thread. Returning counts as saved, even if a write you started fails later. It can't
report cancellation. Throw to fail the command.

### Add commands for other actions

For an action outside the standard lists, register a command with a `run` handler. Use
the document named by `context.documentId`. Check permissions and the current selection
again in `run`. Compare batch results with what you asked to change. Throw on incomplete
work so callers can report it and refresh before retrying.

Your app presents menus, shortcut help, full screen and panels (<doc:PanelsAndToolbars>).
To open a file, pick it and call `viewer.open`. Cancelling the wait doesn't stop an open
from `Data`. Check the status and close an unwanted tab with `viewer.close(_:)` when it's
safe to discard (<doc:OpeningAndSaving>).

| Action | What to call |
|---|---|
| Arrange pages | In `stage.updateSettings(_:)` use `.odd` for pairs, `.even` for a separate cover or `StageSpreadMode.none` for single pages. Use `layout: .horizontal` to scroll sideways and `flow: .paged` for one spread at a time (<doc:ViewingPages>). |
| Zoom or jump | Use `stage.fitAutomatic()` or `stage.zoomTo(.level(level: 1.5))` for 150% within the zoom limits. Pass a `PageRef` to `stage.goToPage(_:)` or a zero-based index to `stage.goToPageIndex(_:)` (<doc:ViewingPages>). |
| Find | Focus the field, pass a `SearchQuery` to `search.search(_:from:)` and use `nextHit()` or `previousHit()` (<doc:Text>). |
| Organize pages | On `pageEdit`, pass page references to `select(_:)`, `rotate(_:by:)`, `duplicate(_:at:)` or `deletePages(_:)`. After `insertBlank(_:)` or `insert(contentsOf:options:)`, use `pageEdit.select(result.inserted)` to select the new pages. Save the bytes from `extract(_:)` (<doc:Pages>). |
| Edit bookmarks | Use `outline.create(_:options:)` for a sibling or child, `update(_:_:)` to rename or retarget and `delete(_:)` to remove. Show or hide children with `expandAll()` or `collapseAll()` (<doc:Outline>). |
| Manage files | Use `attachments.add(_:)` or `remove(_:)`. Save the bytes from `download(_:)`. With annotations, `reveal(_:)` selects a page's file annotation and scrolls to it with a stage. It does nothing for document attachments. For an annotation use `annotations.drafts.readAttachment(_:)` (<doc:AttachmentsAndMetadata>). |
| Review comments | On `annotations.threads`, use `setStatus(_:of:)`, `reply(to:_:)` or `deleteThread(_:)`. Check `deleted` and `failed` (<doc:Comments>). |
| Mark selected text | Activating `tool:highlight` can mark selected text immediately. To keep the current tool, call `annotations.drafts.createFromSelection(tool: .highlight)` and check the returned marks. You can also use `.underline` or `.strikeout` (<doc:Annotations>). |
| Group or copy marks | Check selection and locks. On `annotations.selection` check `canGroup()`, `canUngroup()` or `canDuplicate()` before `group()`, `ungroup()` or `duplicate(offset:)`. Verify the group or copies afterward (<doc:AnnotationTools>). |
| Change style or link | Read `annotations.selection.props()` and check results from `update(_:)` or `updateLink(_:)`. Clearing a target leaves the link area. See <doc:AnnotationTools> for edits with their own operations. |
| Put a stamp away | Call `annotations.drafts.disarmStamp()` or, for a library stamp, `stamps.disarm(in:)` (<doc:Stamps>). |

For <doc:BuildingForms>, install forms and annotations and check `doc.forms.modify`.
Activate `.formEdit` to enter design mode or `.pointer` to leave it. The interaction list
provides `tool:form-edit` and `tool:pointer` when available. Check `form.isDesigning()`
before rotating selected boxes with `annotations.selection.rotate(by: 90)`. Check which
turned. Locked boxes can stay in place.

For <doc:Measurements>, call `measurement.startCalibration()`. After two points, read
`calibrationRequest()`. Pass its page and endpoints, the known length and unit to
`calibrate(_:options:)`. Check the page reports and annotation failures.

For <doc:Signatures>, `signatures.refresh()` reads the snapshot and `signatures.signatures()`
lists signed fields. `verdicts()` gives the last results or `nil` before validation.
Call `validate()` for a new assessment. See <doc:SignatureVerdicts> before displaying the results.

> Warning: Applying redactions is irreversible. Confirm the pending marks and their pages
> before calling `redaction.apply(_:)` for approved references or `applyAll()` for all pending
> marks. Check that the returned scope covers every approved mark and every intended page
> reports `.applied`. Verify the saved copy before sharing (<doc:Redaction>).

## Keyboard shortcuts

The registry binds no keys by itself. Two views in `EmbedPDFUI` bind their own: `HistoryControls` takes
Command-Z and Shift-Command-Z, and `AttachmentPanel` Shift-Command-O. Pass each key press to
``CommandsCapability/matchStroke(_:isMac:inTextField:)``, which finds the command for the active
document. Give each shortcut one owner. For example, leave Command-Z to `HistoryControls`
or handle it here. Follow history events for skipped changes and failures as in <doc:UndoAndRedo>.

Give `KeyboardReaderScreen` the identity `.id(url)` and save edits before changing files.
This reader takes every key on key-down, including keys it doesn't use. It ignores repeats
and drops strokes while busy. Give each reader its own focus state. Leave typing to text
fields. If you route their keys through the registry, pass `inTextField: true` so these
commands don't match.

This reader binds Delete and Backspace to the current selection. If deletion needs
confirmation, omit `.annotation` from the command lists and use “Delete by reference”
in <doc:AnnotationTools>.

@Snippet(path: "EmbedPDF/Snippets/Commands/KeyboardShortcuts", slice: "reader")

A shortcut is modifiers and a key joined with `+`, such as `Mod+Shift+A`. The modifiers are `Mod`,
`Ctrl` or `Control`, `Meta`, `Cmd` or `Command`, `Alt` or `Option`, and `Shift`; `Mod` is Command when
`isMac` is `true`, which suits a hardware keyboard on an iPad too. Use key names such as `ArrowRight`, `Escape` and `Enter`. An unknown modifier makes `register` throw.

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
wrote them, `Mod+=` and all, and the package has no formatter for them. For
`isMac: true`, show `Mod` as ⌘, `Ctrl` as ⌃, `Alt` as ⌥ and `Shift` as ⇧. The list includes
commands you've turned off. Resolve each for the document and skip hidden or refused commands.
Use `shortcutLabel` from the toolbar example. Give `ShortcutsSheet(session: session)` the
same `.id(ObjectIdentifier(session.reader))` as the toolbar. The sheet rebuilds the list
on viewer revisions, including changes to the language or available commands.

@Snippet(path: "EmbedPDF/Snippets/Commands/KeyboardShortcuts", slice: "sheet")

## A command palette

``CommandsCapability/search(_:document:)`` returns the visible commands whose label or id contains
the text, ignoring case in the label. An empty query returns all of them. Pass `shortcutLabel`
from the toolbar above for `formatShortcut`. From the same `DocumentCommands`, pass
`actions.session`, `actions.running`, `actions.failure` and `actions.run`. Bind `query` to text you keep
with the reader while the sheet is closed. Present a fresh sheet for each reader with
`.id(ObjectIdentifier(session.reader))`. Dismissal after `.executed` says only that the command ran.

@Snippet(path: "EmbedPDF/Snippets/Commands/CommandPalette")

## Turn commands off

Turn off a command by id or a whole category. This hides the command and makes `execute`
return `.rejected(reason: .hidden)`. Its shortcut can report a refusal. Another command
sharing that shortcut can still take it.

@Snippet(path: "EmbedPDF/Snippets/Commands/DefineACommand", slice: "off")

A category covers the ones under it, so `review` also covers `review.approve`. ``CommandsCapability/disableCommand(_:)`` and
``CommandsCapability/enableCommand(_:)`` take one command, which stays off while one of its categories is.
``CommandsCapability/disabledCategories()`` and ``CommandsCapability/disabledCommands()`` list what you turned off, and
``CommandsCapability/isCategoryDisabled(_:)`` and ``CommandsCapability/isCommandDisabled(_:)`` answer for one, the second also when a category did it.
``CommandsCapability/setDisabledCategories(_:)`` and ``CommandsCapability/setDisabledCommands(_:)``
replace the whole list, and `disabledCategories` and `disabledCommands` in ``CommandsSettingsPatch``
do the same through ``CommandsCapability/updateSettings(_:)``. The builder has no place for these, so
turn commands off right after ``PDFViewer/start()``. <doc:Permissions> has a snippet that does.

> Warning: Hiding or disabling a command changes the command interface. Direct calls still
> run subject to the capability's checks. Enforce your restrictions there too, for example
> by narrowing the scope or leaving out the plugin.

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
On `.executionFailed`, branch on `error.code`. The error also has a `message`, the originating
`capability` and an optional `permission`.
