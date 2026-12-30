# Permissions

A viewer's scope is the list of things its user may do. A call outside it is refused with
`permission-denied`, with one exception: signing a field that asks for a certification
[certifies the document](signatures.md#choose-what-a-signing-does), even without `doc.sign.certify`. This page has the full list, the scopes for some common roles, and what to do about buttons
that would be refused.

Build and test with the scope your users will get. The default allows nearly everything, so a missing entry, or a button
without a check, only shows up after release.

You set the scope once, on the config, and it holds for every document that viewer opens:

<!-- sample: Permissions.kt#read-only -->
```kotlin
val model = PdfReaderModel(
    // No TOOLS and no FORMS, so there is no control for either.
    features = setOf(
        PdfReaderModel.Feature.SEARCH,
        PdfReaderModel.Feature.SELECTION,
        PdfReaderModel.Feature.LINKS,
    ),
    configure = { builder ->
        builder.scope(
            listOf(
                DocumentPermission.OPEN,
                DocumentPermission.RENDER,
                DocumentPermission.TEXT_SEARCH,
                DocumentPermission.TEXT_SELECT,
                DocumentPermission.TEXT_COPY,
                // Without these the pages render with no annotations and no field values.
                DocumentPermission.ANNOTATE_READ,
                DocumentPermission.FORMS_READ,
            ).map { it.value },
        )
    },
)
```

Leave the scope out and the user gets [what the PDF itself allows](#what-the-pdf-allows), and the
rights no PDF can grant, such as saving, importing and certifying.

> Important: The scope guards the viewer, not the file. Your app holds the PDF's bytes, so anyone who
> gets at them can open them in another app with none of these limits. If someone must never see a
> page or a value, don't send it to their device: check their rights on your server and send only
> what they may have.

## Every permission

Each constant is on [`DocumentPermission`]. A scope takes strings, so pass its `value`. `ANNOTATIONS_CREATE`
is the exception: it's a question for `allows` only. In a scope, write `annotations:create:all` or
`annotations:create:self`. The last
column is how you ask whether the user has it for the document at hand. Where there's no better
question, ask `viewer.allows(permission, document)`.

| Permission | Lets the user | Ask with |
| --- | --- | --- |
| `doc.open` | Open the document and list its pages. Leaving it out doesn't stop an open | `allows` |
| `doc.render` | See pages. Includes `doc.render.thumbnail` | `render.canRender()` |
| `doc.render.thumbnail` | See thumbnails only | `render.canRenderThumbnail()` |
| `doc.text.select` | Select text, and get where the text is | `selection.canSelect()` |
| `doc.text.copy` | Read and copy the text | `selection.canCopy()` |
| `doc.text.search` | Search. Snippets around a match also need `doc.text.copy` | `search.canSearch()`, `canSearch(snippets = true)` |
| `doc.content.copy` | Take part of a page as a picture, with `doc.render` | `render.canSnapshot()` |
| `doc.download` | Save the file, attached files, a signed revision, a stamp's drawing or a page extract. Export annotations (with `doc.annotate.read`) or form fields, and send edits through sync | `viewer.canDownload(document)`, `attachments.canDownload()`, `pageEdit.canExtract()` |
| `doc.download.flattened` | Get flattened copies of pages | `allows` |
| `doc.print` | Print | `allows` |
| `doc.print.high` | Print at full quality | `allows` |
| `doc.pages.modify` | Change what's drawn on a page | `redaction.canApply()` |
| `doc.pages.assemble` | Rotate, move, delete and insert pages | `pageEdit.canEdit()` |
| `doc.redact` | Apply redactions, with `doc.pages.modify` and `doc.annotate.modify`. Without all three the apply throws `permission-denied` | `redaction.canApply()` |
| `doc.annotate.read` | See annotations | `annotations.canRead()` |
| `doc.annotate.modify` | Create, change and delete anyone's annotations | `annotations.canCreate()`, `canUpdate(ref)`, `canDelete(ref)` |
| `doc.annotate.import` | Import annotations under their original authors, and [edit in server order](sync.md#let-a-server-order-the-edits) | `allows` |
| `doc.forms.read` | See form fields and their values | `form.canRead()` |
| `doc.forms.fill` | Fill in fields | `form.canFill(ref)` |
| `doc.forms.modify` | Create, change and delete fields. Moving, resizing or restyling a field's box also takes `doc.annotate.modify` or `annotations:update:all`. A box records no author, so a `self` entry gives no right over it | `form.canDesign()` |
| `doc.forms.import` | Keep who made each field when restoring them, with `doc.forms.modify` | `form.canRestoreAttribution()` |
| `doc.forms.script` | Write scripts, submit buttons and links into fields, with `doc.forms.modify` | `form.canWriteScripts()` |
| `doc.forms.submit` | Nothing in this library. It [doesn't guard your submit handler](links-and-actions.md#handle-a-pdf-you-cant-trust), and nothing here delivers a form to a server | `allows` |
| `doc.metadata.modify` | Change the title, author and other metadata | `metadata.canUpdate()` |
| `doc.attachments.modify` | Add and remove attached files | `attachments.canAdd()`, `canRemove(file)` |
| `doc.outline.modify` | Change the outline | `outline.canEdit()` |
| `doc.sign` | Sign any field | `signatures.canSign(field)` |
| `doc.sign.certify` | Certify with `certify`. A field that [asks for it](signatures.md#choose-what-a-signing-does) certifies without this | `signatures.canCertify()` |

`*` grants everything, and `pdf.permissions` whatever [the PDF allows](#what-the-pdf-allows). A
misspelled `doc.` entry isn't skipped: every open fails with `invalid-input`. So does a single word, such as
`download`. Leave out the `doc.` from a name that still has a dot, as in `annotate.modify`, and the entry
counts as a plugin's permission, so it grants nothing and nothing tells you.

A few permissions bring others along. `doc.render` includes `doc.render.thumbnail`. `doc.annotate.modify` and any `annotations:` entry include
`doc.annotate.read`. `doc.forms.modify` includes filling, and filling or any `fields:` entry includes
`doc.forms.read`. Nothing else does: `doc.print.high` doesn't include `doc.print`, and `doc.download`
doesn't include `doc.download.flattened`.

The Android library has no call that prints or flattens. Those permissions still answer `allows`,
for the printing your app does itself, and a document's own print action or script reaches your handler
only with `doc.print`. The standard `document:print` command is refused even with `doc.print`, because the
library has no printer to send it to.
[Replace it](commands-and-tools.md#replace-a-built-in-command) with a command that prints the saved bytes.

`doc.forms.script` guards writing a script, not running one. A form's scripts run without it, but one
you write into a field runs for everyone who opens the file later. That's why `doc.forms.modify` doesn't include it: a
script can change what those people type or hide a field, and in another PDF app a script or a submit button can send
their answers to any address. Give it only to people you would let write code for your users. The default scope has it.

Links are read apart from the other annotations when the viewer has no annotation plugin. They can then
be listed and followed without `doc.annotate.read`.

`doc.annotate.import` lets the user record annotations under somebody else's name. An import that
records them under the user's own needs only the right to create. Taking in
[other people's edits](sync.md) counts as the first kind and needs `doc.annotate.modify` too, so a
scope with only `annotations:` entries can't receive them.

[`DocumentPermission`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-document-permission/index.html

## Narrow annotations and fields

`doc.annotate.modify` covers everyone's annotations. To cover only some, use an entry of the form
`annotations:<action>:<whose>`:

| Part | Values |
| --- | --- |
| Action | `create`, `update`, `delete`, `set-group`, or `*` for all four |
| Whose | `all`, `self`, `createdBy=<user id>`, `group=<group id>` |

For form fields it's `fields:<action>:<which>`, with the actions `fill`, `sign`, `set-group` and `*`,
and `all` or `group=<group id>`. A field has no owner, so `self` isn't valid there. `set-group` isn't
about owners either, and takes only `all` or `group=`.

Entries narrow one action at a time. As soon as any `annotations:` entry covers an action, those
entries alone decide it and `doc.annotate.modify` no longer counts for it. So
`doc.annotate.modify` with `annotations:update:self` changes only the user's own annotations, and
still deletes anyone's. The same goes for `doc.forms.fill` and `fields:fill:`, and for `doc.sign` and
`fields:sign:`. `*` beats every narrower entry, so never put it beside one.

### Let people change only their own annotations

<!-- sample: Permissions.kt#own-annotations -->
```kotlin
val model = PdfReaderModel(
    configure = { builder ->
        builder
            // `self` compares this userId with the one stored on each annotation.
            .identity(SyncIdentity(userId = userId, displayName = displayName))
            .scope(
                listOf(
                    DocumentPermission.OPEN.value,
                    DocumentPermission.RENDER.value,
                    DocumentPermission.TEXT_SELECT.value,
                    DocumentPermission.TEXT_SEARCH.value,
                    DocumentPermission.FORMS_READ.value,
                    DocumentPermission.DOWNLOAD.value,
                    // Create, change and delete their own; read everyone's.
                    "annotations:*:self",
                ),
            )
    },
)
```

`self` compares ids, so it needs an identity with a `userId`. Without one every
open fails with the code `invalid-input`: `PdfViewer.open` throws, and a `PdfReaderModel` ends in `Phase.Failed`. An annotation that doesn't record
a user id, such as one made in another PDF app, belongs to nobody and stays read-only here. See
[Set the author](annotations.md#set-the-author) for what gets recorded.

Ask about one annotation with `canUpdate(ref)`. It also answers `false` for a locked one.
`allows(DocumentPermission.ANNOTATE_MODIFY)` can't tell you: it doesn't know which annotation you
mean. In the reader, somebody else's annotation can still be selected and answered, but it shows no handles and can't be moved,
resized or restyled.

The drawing eraser asks for `doc.annotate.modify`, so it's disabled under this scope, even over the
user's own ink. A delete button of your own can still remove one of their drawings.

### Let a group fill in only its fields

<!-- sample: Permissions.kt#group-fields -->
```kotlin
val config = ViewerConfigBuilder()
    .identity(SyncIdentity(userId = userId, groupId = "buyer", groups = listOf("buyer")))
    .scope(
        listOf(
            DocumentPermission.OPEN.value,
            DocumentPermission.RENDER.value,
            DocumentPermission.ANNOTATE_READ.value, // to show the notes, stamps and text boxes
            DocumentPermission.DOWNLOAD.value,
            "fields:fill:group=buyer",
            "fields:sign:group=buyer",
        ),
    )
```

The scope names the group whose fields the user may fill in. It isn't checked against the identity,
so `fields:fill:group=buyer` fills the buyer's fields whoever the user is. Decide the group on your
server, and build the scope from that. A field in no group matches only `fields:fill:all`, and a
field marked as anyone's can be filled in by whoever may fill in some field.

Keep `doc.annotate.read` in. Without it the pages leave out the notes, stamps and text boxes already in
the PDF, and people sign without having seen them.

Leave `pdf.permissions` out of a signer's scope. The `fields:fill:` and `fields:sign:` entries still
decide who fills in and signs what, but if you name only one of the two, the PDF's flags can grant
the other for every field: allowing changes, annotating or filling in is each enough for both
`doc.forms.fill` and `doc.sign`. A PDF that allows changes and annotating also grants
`doc.forms.modify`, so the user could change or delete the fields themselves.
[Open it for a signer](signing-flow.md#open-it-for-a-signer) has the whole config.

Show what the user can fill in by asking about each field:

<!-- sample: Permissions.kt#fillable-fields -->
```kotlin
val form = viewer.form(document)
form.refresh()
// Asks about each field, so it covers the group, a signature's lock and the scope at once.
return form.fields().filter { form.canFill(it.fieldRef) }
```

### Groups

`groupId` on the `SyncIdentity` is the group new annotations go in. `groups` lists every group the
user belongs to, but no permission check reads it: only the scope decides whose records they may
touch.

Putting a record in another group is a right of its own. The user's own `groupId` is always
allowed. Any other needs `annotations:set-group:all` or `annotations:set-group:group=<group id>`, and
`fields:set-group:` likewise for a field. Marking a field as anyone's needs `fields:set-group:all`.
`doc.annotate.modify` and `doc.forms.modify` don't include it. Ask `form.canSetGroup` before you show
a picker. [The signing flow](signing-flow.md#put-fields-in-groups) puts groups to work.

## What the PDF allows

A PDF can say what its readers may do, and an entry of `pdf.permissions` grants just that. It always
includes opening, pages and thumbnails, selecting and searching text, and seeing annotations and
fields. The rest depends on the flags in the file:

| The PDF allows | The scope gets |
| --- | --- |
| Copying (bit 5) | `doc.text.copy`, `doc.content.copy` |
| Printing (bit 3) | `doc.print`, and `doc.print.high` if it also allows full quality (bit 12) |
| Changing the document (bit 4) | `doc.pages.modify`, `doc.redact`, `doc.metadata.modify`, `doc.attachments.modify` |
| Changing (bit 4) or assembling (bit 11) | `doc.pages.assemble`, `doc.outline.modify` |
| Annotating (bit 6) | `doc.annotate.modify` |
| Changing, annotating or filling in forms (bit 4, 6 or 9) | `doc.forms.fill`, `doc.sign` |
| Changing and annotating (bits 4 and 6) | `doc.forms.modify` |

A PDF that isn't encrypted allows all of them. Opening one with its owner password does too.

No flag in a PDF grants `doc.download`, `doc.download.flattened`, `doc.annotate.import`,
`doc.forms.import`, `doc.forms.script`, `doc.forms.submit` or `doc.sign.certify`. The default scope
names them, along with `annotations:set-group:all` and `fields:set-group:all`. If you write
`listOf("pdf.permissions")` yourself, the user can't save until you add `doc.download`.

Entries only add. A permission you name is granted whatever the PDF says, so
`listOf("pdf.permissions", "doc.text.copy")` copies text out of a file that forbids it. There's no
entry that takes something away: to leave annotating out, list what you do want.

A signature can take rights away again, `*` included. A certified document, or one with a
[field lock](signatures.md#lock-fields) whose `permission` counts, refuses page edits, applying redactions, and changes
to attachments, the outline and the form's design. A `permission` is 1 to 3, and 1 and 2 refuse more. It counts on the
first signature, and on a later one only if the lock was already in the PDF. A lock without a `permission` refuses
only writing to the fields it covers. Every signed document refuses `doc.download.flattened`.
`allows` and the `can` calls already count that. See
[What signatures still allow](signatures.md#what-signatures-still-allow).

## Read-only documents

The scope at the top of this page is the usual read-only one. A user under it can't save either,
since `doc.download` isn't there. Without `doc.annotate.read` and `doc.forms.read` the pages still
render, but with no annotations and no field values, so leave those out only on purpose.

For a form that people fill in but don't mark up, add `DocumentPermission.FORMS_FILL` and
`DocumentPermission.DOWNLOAD`, and put `PdfReaderModel.Feature.FORMS` in `features`.

`features` and the scope are separate. `features` chooses which plugins the reader installs and
which controls it draws. The scope chooses what's allowed. A feature the scope refuses can leave a
control that does nothing useful, and a right without its feature is still there for your code.

Tell people why the tools are missing, or it looks like a fault:

<!-- sample: PermissionScreens.kt#view-only -->
```kotlin
/** Says why there are no tools, for a person who may only read this document. */
@Composable
fun ViewOnlyLabel(viewer: PdfViewer, document: DocumentInfo) {
    val viewOnly by produceState(false, viewer, document.id) {
        attempt {
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                value = listOf(
                    DocumentPermission.ANNOTATIONS_CREATE,
                    DocumentPermission.FORMS_FILL,
                    DocumentPermission.SIGN,
                    DocumentPermission.PAGES_ASSEMBLE,
                ).none { viewer.allows(it, document) }
            }
        }
    }
    if (viewOnly) BasicText("View only")
}
```

`FORMS_FILL` and `SIGN` ask about every field. For a scope with `fields:` entries, ask about each field instead:
`form.canFill(field)` for filling in, `signatures.canSign(field)` for signing.

## One document at a time

A scope belongs to the viewer. `open` takes none, and you can't change it later. For two documents
with different rights, or after the user signs in, make a second viewer with its own scope. Each
viewer keeps its own documents, so close the first when you're done with it. For a user whose role changed:

<!-- sample: PermissionScreens.kt#change-role -->
```kotlin
/** Opens the same document again under the person's new rights. The caller closes the viewer it returns. */
suspend fun reopenWithScope(old: PdfViewer, document: DocumentInfo, name: String, scope: List<String>): PdfViewer {
    // Before anything else, so no edit is lost. It needs doc.download in the old scope.
    val bytes = old.save(document, SaveMode.INCREMENTAL)
    val viewer = PdfViewer(ViewerConfigBuilder().interaction().annotation().scope(scope))
    try {
        viewer.start()
        viewer.open(bytes, name = name)
    } catch (e: Throwable) {
        viewer.close()
        throw e
    }
    old.close() // or close(document), when others are open in it
    return viewer
}
```

The undo history starts over in the new viewer.

No call returns the scope or the identity a viewer was built with. For a "you can" list, ask
`viewer.allows(permission, document)` for each `DocumentPermission` you want to show, or keep the list you passed to
`scope()`.

## Find out what's missing

Ask before you act. An exception tells you less than the question does: [`PdfException`] has a
`code`, and only the text of its `detail` names the missing permission, as in
`annotation.create requires annotations:create`. It's written for your log. A refusal by the scope and
one by a signature both arrive as `permission-denied`. The errors that come through events, such as
`AnnotationEventWriteFailed`, do have a `permission`.

Pointer tools don't throw at all. A drag with a tool the user may not use draws nothing and saves
nothing. So ask `interaction.canUseTool(id)` before you offer a tool. The reader's tool picker
does, and disables the ones that would fail. The snapshot tool is the exception:
`canUseTool(ToolId.SNAPSHOT)` is always `true`, so ask `render.canSnapshot()`. Forbidding snapshots doesn't stop a
screen capture. For that, set `FLAG_SECURE` on the window.

The answers can change while a document is open, when it's unlocked or signed, and with the annotation that's selected.
Ask again when [`observeStateRevisions()`](concepts.md#watch-events-and-handle-errors) emits, as these buttons do:

<!-- sample: PermissionScreens.kt#follow-checks -->
```kotlin
/** Drawing tools, and a delete button for the selected annotation, each on only while it would work. */
@Composable
fun AnnotationBar(viewer: PdfViewer, document: DocumentInfo) {
    val scope = rememberCoroutineScope()
    var canDraw by remember(document.id) { mutableStateOf(false) }
    var deletable by remember(document.id) { mutableStateOf<AnnotationRef?>(null) }
    LaunchedEffect(viewer, document.id) {
        attempt {
            val annotations = viewer.annotations(document)
            // Selecting, locking, unlocking and signing all change the answers.
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                canDraw = annotations.canCreate()
                deletable = annotations.selected().singleOrNull()?.annotationRef?.takeIf { annotations.canDelete(it) }
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        for ((label, tool) in listOf("Draw" to ToolId.INK, "Box" to ToolId.SQUARE)) {
            BasicText(
                label,
                Modifier.clickable(enabled = canDraw) {
                    scope.launch { attempt { viewer.toolSwitcher(document).activateTool(tool) } }
                },
            )
        }
        val ref = deletable
        BasicText(
            "Delete",
            Modifier.clickable(enabled = ref != null) {
                // The answer can be out of date by now, so a refusal is still possible.
                scope.launch { attempt { ref?.let { viewer.annotations(document).delete(it) } } }
            },
        )
    }
}
```

`attempt` is a function of your own that catches a `PdfException` and logs it. A call can still be refused after a check
said yes, so handle its error too.

[`PdfException`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-pdf-exception/index.html

## Hide or disable commands

In a toolbar you build from commands, the download command and the snapshot tool are hidden when the
scope refuses them, and the print command always is for an open document. You can show them disabled instead, with the reason.
For the snapshot tool that takes the `RENDER` list: with `INTERACTION` alone, its button stays enabled.
Other commands don't say what they need: a tool the user may not use is just disabled, and so are
`snapshot:copy`, `snapshot:save` and `snapshot:clear` while there's no snapshot. You can also turn
commands off for reasons of your own:

<!-- sample: Permissions.kt#turn-off-commands -->
```kotlin
val commands = viewer.commands()
commands.setDisabledCommands(listOf("document:download", "tool:snapshot"))
commands.setDisabledCategories(listOf("snapshot")) // copy, save and clear, not the tool
// A command the session isn't allowed to run is hidden by default. Show it disabled instead.
commands.updateSettings(CommandsSettingsPatch(notAllowed = NotAllowedMode.DISABLE))

commands.refusal("document:download", document)?.let { refusal ->
    println("${refusal.reason}: ${refusal.message}") // TURNED_OFF, and a sentence for the user
}
```

`refusal` says why a command is off, and is `null` for one that could run or is only unavailable right
now. [Say why a command can't run](commands-and-tools.md#say-why-a-command-cant-run) has the reasons,
and [Turn features off](commands-and-tools.md#turn-features-off) the categories.

This changes the interface and nothing else. With `document:download` turned off, the user still
has `doc.download`, and your own code can still make the call. To forbid something, leave it out of the
scope.
