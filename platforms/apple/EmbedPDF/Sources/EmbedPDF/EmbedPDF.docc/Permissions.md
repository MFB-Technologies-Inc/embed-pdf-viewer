# Permissions

Decide what people may do with the documents a viewer opens, check before you offer an action, and
know what the PDF itself and its signatures forbid.

A viewer opens every document with one scope: a list of strings, set with
``ViewerConfigBuilder/scope(_:)`` and fixed when you create the viewer. The engine checks it on every
call but one that changes the document: applying redactions (<doc:Redaction>). A few reads ask for nothing
either: the title and other metadata, the outline, and the names of attached files. This one lets people read, search and copy, and nothing else:

@Snippet(path: "EmbedPDF/Snippets/Permissions/OpenForReadingOnly")

> Warning: A scope limits what this viewer does, not what the person can. The file is already on
> their device, and another app opens it without your scope. Keep a document they mustn't have on
> your server, and check on the server any change that matters.

## Pick a scope

| Scope | What it allows |
|---|---|
| `nil`, the default | What the PDF's own flags allow, plus what no flag governs: downloading, importing annotations and form fields with their authors, form scripts, submitting forms, certifying, and giving annotations and fields to any group |
| `["*"]` | Everything, whatever the PDF's flags say |
| `["pdf.permissions"]` | Only what the PDF's flags allow. Even an unprotected file can't be saved |
| A list of names | Those, and what they include |
| `[]` | Nothing but opening the file and reading its page count and sizes, metadata, outline and the names of attached files |

Names add up. A name you list is granted even where the PDF's flags refuse it, so
`["pdf.permissions", "doc.print"]` allows printing a file that forbids it.

Annotation and field rules, such as `annotations:update:self`, are the exception: they narrow. For the
actions a rule names, it replaces what `doc.annotate.modify`, `doc.forms.modify`, `doc.forms.fill`,
`doc.sign` or `pdf.permissions` would grant. Actions no rule names keep the broad right.

A name the engine doesn't know fails every open with ``PDFError/Code/invalidInput``, and `detail`
quotes it. The exception is a name shaped like a plugin's own permission, such as `my-plugin.view`,
which is accepted.

There's no scope for a single document. Create one viewer per scope when documents need different
rights. No call reads the scope or the user's groups back, so keep the values you passed.

Build and test with the scope your users will get. The default one allows nearly everything, so a refusal you
didn't handle shows up only after release.

## Every permission and its check

Ask ``PDFViewer/allows(_:in:)`` about a permission to decide whether a toolbar shows an action. Ask
the capability's own `can` call when there is one: it knows about the item, the plugin's settings and
the document's signatures too. `DocumentPermission` has a constant for each name.

An answer holds for that moment. It changes when another annotation is selected, when one is locked or when a signature
is added, so ask again on each element of ``PDFViewer/observeStateRevisions()``. A call can still be refused after a
check said yes, so handle its error too. These buttons follow their checks:

@Snippet(path: "EmbedPDF/Snippets/Permissions/FollowTheChecks")

| Permission | Allows | Check |
|---|---|---|
| `doc.open` | Nothing extra: any scope opens a document. List it so the scope says what it means | |
| `doc.render` | Page images. Includes `doc.render.thumbnail` | ``RenderCapability/canRender()`` |
| `doc.render.thumbnail` | Thumbnails only | ``RenderCapability/canRenderThumbnail()`` |
| `doc.text.select` | Where the text is, for selecting | ``SelectionCapability/canSelect()`` |
| `doc.text.copy` | The text itself | ``SelectionCapability/canCopy()`` |
| `doc.text.search` | Searching. Snippets need `doc.text.copy` too | ``SearchCapability/canSearch(snippets:)`` |
| `doc.content.copy` | Part of a page as an image. A snapshot needs `doc.render` too | ``RenderCapability/canSnapshot()`` |
| `doc.download` | Saving, and everything else that hands out bytes: attached files, extracted pages, annotation bundles, signed revisions, stamps made from annotations | ``PDFViewer/canDownload(_:)`` |
| `doc.download.flattened` | Nothing yet: no call here makes a flattened copy | |
| `doc.print`, `doc.print.high` | Printing at 150 or 300 DPI. The package doesn't print, so check these before your own print code runs | ``PDFViewer/allows(_:in:)`` |
| `doc.pages.modify` | Changing page content. Applying redactions needs it | ``RedactionCapability/canApply()`` |
| `doc.pages.assemble` | Adding, moving, rotating and deleting pages | ``PageEditCapability/canEdit()`` |
| `doc.forms.read` | Fields and their values | ``FormCapability/canRead()`` |
| `doc.forms.fill` | Filling fields. Includes `doc.forms.read` | ``FormCapability/canFill(_:)`` |
| `doc.forms.modify` | Creating, changing and deleting fields. Moving or restyling their boxes needs `doc.annotate.modify` or `annotations:update:all` too: a box has no author, so a `self` rule gives no right to it. Includes `doc.forms.fill` | ``FormCapability/canDesign()`` |
| `doc.forms.import` | Creating fields that keep who made them and when | ``FormCapability/canRestoreAttribution()`` |
| `doc.forms.script` | Writing scripts, submit buttons and links into fields. It doesn't govern running them | ``FormCapability/canWriteScripts()`` |
| `doc.forms.submit` | Nothing by itself: your ``ActionSubmitHandler`` is called without it. Check it there if you use it | ``PDFViewer/allows(_:in:)`` |
| `doc.annotate.read` | Seeing annotations | ``AnnotationCapability/canRead()`` |
| `doc.annotate.modify` | Creating, changing and deleting anyone's annotations. Includes `doc.annotate.read` | ``AnnotationCapability/canUpdate(_:)``, ``AnnotationCapability/canDelete(_:)`` |
| `doc.annotate.import` | Importing annotations under their original authors | ``PDFViewer/allows(_:in:)`` |
| `annotations:create` | Creating annotations. A question to ask, not a scope to grant: see the next section | ``AnnotationCapability/canCreate()`` |
| `doc.metadata.modify` | Changing the title, author and custom metadata | ``MetadataCapability/canUpdate()`` |
| `doc.attachments.modify` | Adding and removing attached files | ``AttachmentCapability/canAdd()``, ``AttachmentCapability/canRemove(_:)`` |
| `doc.outline.modify` | Editing the outline | ``OutlineCapability/canEdit()`` |
| `doc.redact` | Applying redactions, with `doc.pages.modify` and `doc.annotate.modify`. The apply doesn't check, so ask first | ``RedactionCapability/canApply()`` |
| `doc.sign` | Signing | ``SignatureCapability/canSign(_:)`` |
| `doc.sign.certify` | Certifying | ``SignatureCapability/canCertify()``, which also needs `allowCertify` in ``SignatureConfig`` and doesn't look at the signatures already there: <doc:Signatures> |

No PDF flag grants `doc.download`, `doc.download.flattened`, `doc.annotate.import`,
`doc.forms.import`, `doc.forms.script`, `doc.forms.submit` or `doc.sign.certify`, and no other name
includes them. They take `nil`, `*`, or their own name. So a scope with `doc.annotate.modify` still
can't restore the authors of imported annotations. Give `doc.annotate.import` and `doc.forms.import` only to code
you trust: whoever has them can write in anyone's name, and nothing checks it.

`doc.forms.script` is apart from `doc.forms.modify` because a script reaches other people. It runs for everyone who
fills in the form later, and can change what they type or hide a field. In another PDF app, a script or a submit button
can send their answers anywhere. The default scope, `nil`, grants it, so name the permissions of people who may design a
form but not put code in it.

A refused call throws ``PDFError/Code/permissionDenied``. A thrown ``PDFError`` has no field for the
permission that was missing, only `detail`, whose wording can change. The errors that arrive in
events do: `PluginErrorInfo.permission`, on an annotation's `.writeFailed` for example.

A tool is quieter. ``InteractionCapability/activateTool(_:)`` accepts a tool the scope doesn't allow,
and drawing with it then makes nothing and throws nothing. Disable the button when
``InteractionCapability/canUseTool(_:)`` is `false`.

## Let people edit only their own annotations

An annotation rule reads `annotations:<action>:<whose>`:

- The action is `create`, `update`, `delete`, `set-group` or `*`.
- Whose is `all`, `self`, `group=<id>` or `createdBy=<user id>`. `set-group` takes only `all` and
  `group=<id>`.

`self` compares the annotation's user id with the `userId` you give
``ViewerConfigBuilder/identity(_:)``. Without an identity it matches nothing, so nobody can create an
annotation either. Any annotation rule includes `doc.annotate.read`.

@Snippet(path: "EmbedPDF/Snippets/Permissions/EditYourOwnComments")

Leave `doc.annotate.modify` out of such a scope, and `pdf.permissions`, which grants it for most files.
A rule narrows only the action it names: with `["pdf.permissions", "annotations:update:self"]` people
can still delete everyone's annotations. If you do need the broad name, use `annotations:*:self`.

Under such a rule someone else's annotation can still be selected and answered, but not moved, resized or restyled.

In a list, read ``AnnotationInfo/canUpdate`` and ``AnnotationInfo/canDelete`` from each row. They also
cover locked and read-only annotations. For the buttons of a comment thread, <doc:Comments> has the
checks.

> Important: `userId` is text in the PDF. It keeps honest people out of each other's comments, and a
> person who edits the file elsewhere can write any id. Check the author on your server for anything
> you rely on, as <doc:SyncingAnnotations> shows.

## Limit form fields to a group

A field rule reads `fields:<action>:<which>`, where the action is `fill`, `sign`, `set-group` or `*`,
and which is `all` or `group=<id>`. There's no `self`: fields belong to groups, not to people. Any
field rule includes `doc.forms.read`.

@Snippet(path: "EmbedPDF/Snippets/Permissions/FillYourGroupsFields")

A field nobody assigned matches only `fields:fill:all`, or `doc.forms.fill` in a scope without a
`fields:fill` rule, so a buyer in this
sample can't fill the rest of the form. A field assigned to `.anyone` can be filled by everyone who
may fill some field. Assigning fields takes `doc.forms.modify` plus the right to use that group;
``FormCapability/canAssign(_:)`` answers for both. The user's own group, the assignment a field already has, and
taking a field out of its group need no `fields:set-group`. Without a `fields:fill` rule, `doc.forms.modify`
also includes filling every field, so give it only to whoever prepares the form.

> Warning: Leave `pdf.permissions` out of a signer's scope too, beside the group rules. For most files it grants
> `doc.forms.modify`, so the signer could delete any field or take it out of its group, and it grants
> `doc.annotate.modify`. The default scope, `nil`, does the same.

## Identity and groups

``SyncIdentity`` says who opens the documents:

- `userId` is what `self` and `createdBy=` compare. It's stored with each annotation the person makes.
- `displayName` is the author name annotations show.
- `groupId` is the group new annotations go into, so `group=<id>` rules find them. A person needs no
  `set-group` right for their own group. Moving an annotation to another group takes
  `annotations:set-group:group=<id>` for the new one, and no call takes an annotation out of its group. Form fields
  don't get this group: one you create without a group is unassigned.
- `groups` lists every group they belong to, and no rule reads it. Write out each group's rules in the
  scope.

A `group=buyer` rule doesn't check that the person is in that group. You decide that when you write
their scope, from your own authenticated session.

## What the PDF's own flags allow

An encrypted PDF carries flags its author set. `pdf.permissions`, and so the default scope, follows
them. Opening, rendering, selecting and searching text, and reading annotations and fields are
always allowed; each flag adds the rest:

| The flag that allows | Grants |
|---|---|
| Copying content | `doc.text.copy`, `doc.content.copy` |
| Printing | `doc.print` |
| High-quality printing, with printing | `doc.print.high` |
| Changing the document | `doc.pages.modify`, `doc.pages.assemble`, `doc.redact`, `doc.metadata.modify`, `doc.attachments.modify`, `doc.outline.modify`, `doc.forms.fill`, `doc.sign` |
| Assembling | `doc.pages.assemble`, `doc.outline.modify` |
| Commenting | `doc.annotate.modify`, `doc.forms.fill`, `doc.sign` |
| Filling in forms | `doc.forms.fill`, `doc.sign` |
| Changing and commenting together | `doc.forms.modify` |

A PDF without encryption has no flags, so all of these are granted. So does one opened with its owner
password: every restriction is lifted.

Your scope can override the flags, with `["*"]` or by naming a permission. Whether you should is
between you and the document's author. No call changes or removes a file's password or its flags.

## What signatures forbid

Some signatures limit what may change afterwards, and the engine holds everyone to that, `["*"]`
included. ``SignatureCapability/protection()`` says what applies: `certification`, `fieldLocks`, and
`enforced`, the changes still allowed. It's `nil` until the signatures are read, which doesn't mean
unrestricted: call ``SignatureCapability/refresh()`` first. ``SignatureEvent`` has `.protectionChanged` for when a
signature changes the answer.

| The document has | Refused for everyone |
|---|---|
| An ordinary approval signature | Only a ``PDFViewer/save(_:mode:)`` with `.rewrite`, which would void the signature |
| A certification, or a field lock with a permission level | Page edits, and changes to attachments, the outline, field designs and field scripts |
| The same at level 2 (forms and signing) | Those, and creating, changing or importing annotations |
| The same at level 1 (no changes) | Those, and filling, importing fields, metadata and signing |

A refusal is ``PDFError/Code/permissionDenied``, and the checks above already answer `false`, except ``SignatureCapability/canCertify()``, and
``PDFViewer/canDownload(_:)`` for a save with `.rewrite`. Applying
redactions is the exception again: it goes through, so ask ``RedactionCapability/canApply()``. A
field locked by a signature can't be filled or signed, also when `enforced` is `nil`. An approval
signature allows other edits, but that doesn't mean they leave it valid: <doc:Signatures> covers how
changes after a signing are judged.

## Turn features off

There are three switches, and only the scope is a rule:

- A plugin you leave out of the config isn't there. Its accessor throws
  ``PDFError/Code/unsupported``.
- `PDFReaderModel`'s `Features` in `EmbedPDFModels` choose what the ready-made reader shows. Leaving
  one out removes its buttons.
- Commands can be turned off by id or by category. That removes their buttons and menu entries. It
  doesn't stop your code calling the capability behind them.

@Snippet(path: "EmbedPDF/Snippets/Permissions/TurnCommandsOff")

``CommandsCapability/setDisabledCategories(_:)`` takes whole groups out, and a parent category takes
its children with it. When the scope refuses `document:download`, `document:print` or
`tool:snapshot`, that command is hidden, and other commands are only disabled. With `notAllowed` set to
`.disable` those three stay visible and disabled, and ``CommandsCapability/refusal(_:document:)`` has a
`message` for its tooltip. A command turned off is always hidden. <doc:Commands> has the rest.

### Read-only

There's no read-only switch. Use the scope at the top of this page, and leave the features that edit
out of your reader. Tell people too, or the missing buttons look like a fault:

@Snippet(path: "EmbedPDF/Snippets/Permissions/ViewOnlyLabel")

For a form people may fill in but not annotate, add `doc.forms.fill`. Add
`doc.download` as well if they may keep the result, since saving needs it.
