# Permissions

Decide what people may do with the documents a viewer opens, check before you offer an action, and
know what the PDF itself and its signatures forbid.

> Warning: Never combine `"*"` with narrower rules. In `["*", "annotations:update:self"]`,
> `"*"` wins. The scope allows edits to everyone's annotations. Signature restrictions still apply.

A viewer uses one scope for every document. Set it with
``ViewerConfigBuilder/scope(_:)`` when you create the viewer. The engine checks it on every
call that changes the document. Some reads need no grant, including metadata, the outline
and document attachment names. This scope allows reading, searching and copying. Install the search
and selection plugins to use those features.

Here `data` holds a PDF's bytes. The example checks permissions without displaying a page.
Add `.render(RenderConfig())` to render pages and `.form(FormConfig())` to read the form.

@Snippet(path: "EmbedPDF/Snippets/Permissions/OpenForReadingOnly")

> Warning: A scope limits what this viewer does, not what the person can. The file is already on
> their device, and another app opens it without your scope. Keep a document they mustn't have on
> your server, and check on the server any change that matters.

## Pick a scope

| Scope | What it allows |
|---|---|
| `nil`, the default | The PDF's grants plus the rights no flag governs, including download, import attribution, form scripts, form submission, certification and group assignment. You still need the other rights for each operation below |
| `["*"]` | Everything, whatever the PDF's flags say |
| `["pdf.permissions"]` | Only what the PDF's flags allow. Even an unprotected file can't be saved |
| A list of names | Those, and what they include |
| `[]` | Nothing but opening the file and reading its page count and sizes, metadata, outline and the names of document attachments |

Names add up. A name you list is granted even where the PDF's flags refuse it, so
`["pdf.permissions", "doc.print"]` allows printing a file that forbids it.

Without `"*"`, a rule like `annotations:update:self` replaces the broad grant for its action.
This applies to rights from `doc.annotate.modify`, `doc.forms.modify`, `doc.forms.fill`,
`doc.sign` and `pdf.permissions`. Actions no rule names keep their broad rights.

A name the engine doesn't know fails every open with ``PDFError/Code/invalidInput``, and `detail`
quotes it. The exception is a name shaped like a plugin's own permission, such as `my-plugin.view`,
which is accepted.

There's no scope for a single document. Create one viewer per scope when documents need different
rights. No call reads the scope or the user's groups back, so keep the values you passed.

Build and test with the scope your users will get. The default one allows nearly everything, so a refusal you
didn't handle shows up only after release.

## Every permission and its check

Ask ``PDFViewer/allows(_:in:)`` about a broad permission. `DocumentPermission` has a constant
for each name. For an individual item, use the capability's own check.

A broad check can't decide an individual case. With only `annotations:update:self` and
`fields:fill:group=buyer`, `allows(.annotateModify, in:)` and `allows(.formsFill, in:)` both
answer `false`. A broad grant can also return `true` while a narrower rule excludes an item.
Ask `canUpdate(_:)` for that annotation or `canFill(_:)` for that field.

``FormCapability/canFill(_:)`` checks the field's assignment and signature locks. For a signature
field, ask ``SignatureCapability/canSign(_:)`` instead. Before enabling input, also check the
field's `readOnly` flag and the form's `fillable` setting.

Check again on each element of ``PDFViewer/observeStateRevisions()``. Selection, locks and
signatures can change the answer. Handle a refusal even after a successful check.

Enable interaction and annotations. Keep one `AnnotationActions(session: session)` per
ready session until its action finishes. Delete acts on one selected annotation.

@Snippet(path: "EmbedPDF/Snippets/Permissions/FollowTheChecks")

Each row describes one permission. Check all the rights an action needs. For example, including
annotations in a page image or thumbnail needs `doc.annotate.read` and including form fields
needs `doc.forms.read`, in addition to the rendering permission.

| Permission | What it covers | Check |
|---|---|---|
| `doc.open` | Opening needs no grant, even with `[]`. Enforce access before you give the viewer the file | |
| `doc.render` | Page images. Includes `doc.render.thumbnail` | ``RenderCapability/canRender()`` |
| `doc.render.thumbnail` | Thumbnails only | ``RenderCapability/canRenderThumbnail()`` |
| `doc.text.select` | Where the text is, for selecting | ``SelectionCapability/canSelect()`` |
| `doc.text.copy` | The text itself. Copying a selection also needs `doc.text.select` to make the selection | ``SelectionCapability/canCopy()`` |
| `doc.text.search` | Searching. Snippets need `doc.text.copy` too | ``SearchCapability/canSearch(snippets:)`` |
| `doc.content.copy` | Part of a page as an image. A snapshot needs `doc.render` too | ``RenderCapability/canSnapshot()`` |
| `doc.download` | Saving and exporting files, including attachments, extracted pages, signed revisions and stamps made from annotations. Page attachments and annotation bundles also need `doc.annotate.read` and field bundles need `doc.forms.read` | ``PDFViewer/canDownload(_:)`` |
| `doc.download.flattened` | Nothing yet: no call here makes a flattened copy | |
| `doc.print`, `doc.print.high` | The package has no printer. Check `doc.print` for 150 DPI and list both for 300 DPI. `doc.print.high` alone omits basic printing | ``PDFViewer/allows(_:in:)`` |
| `doc.pages.modify` | Changing page content. Applying redactions also needs `doc.redact` and `doc.annotate.modify` | ``RedactionCapability/canApply()`` |
| `doc.pages.assemble` | Adding, duplicating, moving, rotating and deleting pages. Inserting pages from another open document also needs `doc.download` on that document. Open both documents in the same ``PDFViewer``. | ``PageEditCapability/canEdit()`` here and ``PageEditCapability/canExtract()`` on the source document |
| `doc.forms.read` | Reading fields, their values and signatures | ``FormCapability/canRead()`` |
| `doc.forms.fill` | Filling fields other than signature fields, subject to `fields:fill` rules. Includes `doc.forms.read` | ``FormCapability/canFill(_:)`` |
| `doc.forms.modify` | Creating, changing and deleting fields. Includes `doc.forms.fill`. Check assignments, scripts and existing boxes separately | ``FormCapability/canDesign()`` |
| `doc.forms.import` | Restoring a field bundle's original authors and dates. Import also needs `doc.forms.modify` | ``FormCapability/canRestoreAttribution()`` |
| `doc.forms.script` | Writing scripts, submit buttons and links into fields with `doc.forms.modify`. It doesn't govern running them | ``FormCapability/canWriteScripts()`` |
| `doc.forms.submit` | Nothing by itself: your ``ActionSubmitHandler`` is called without it. Check it there if you use it | ``PDFViewer/allows(_:in:)`` |
| `doc.annotate.read` | Seeing annotations | ``AnnotationCapability/canRead()`` |
| `doc.annotate.modify` | Creating, changing and deleting annotations, subject to the rules for each action and group. Includes `doc.annotate.read` | ``AnnotationCapability/canUpdate(_:)``, ``AnnotationCapability/canDelete(_:)`` |
| `doc.annotate.import` | Restoring original annotation authors. Import with attribution also needs `doc.annotate.modify` and permission to create annotations | ``PDFViewer/allows(_:in:)`` |
| `annotations:create` | A check for creation in your own group, not a scope name. Creating in another group also needs creation and assignment rights there. See the next section for scope rules | ``AnnotationCapability/canCreate()`` |
| `doc.metadata.modify` | Changing the title, author and custom metadata | ``MetadataCapability/canUpdate()`` |
| `doc.attachments.modify` | Adding and removing document attachments. A page attachment uses the annotation's creation or deletion rights instead | ``AttachmentCapability/canAdd()``, ``AttachmentCapability/canRemove(_:)`` |
| `doc.outline.modify` | Editing the outline | ``OutlineCapability/canEdit()`` |
| `doc.redact` | Applying redactions, with `doc.pages.modify` and `doc.annotate.modify`. Without all three the apply throws | ``RedactionCapability/canApply()`` |
| `doc.sign` | Signing without a field needs `doc.sign`. Rules for `fields:sign` can grant or narrow permission to sign a field. Include `doc.forms.read` to read signatures | ``SignatureCapability/canSign(_:)`` for a field |
| `doc.sign.certify` | Certifying also needs permission to sign and no earlier signatures. Check both separately | ``SignatureCapability/canCertify()`` checks this right and `allowCertify` in ``SignatureConfig``. See <doc:Signatures> |

`canDesign()` checks only `doc.forms.modify`. Moving or restyling an existing field box also
requires permission to update that annotation. Handle a refusal even if `canDesign()` returned `true`.
Without an applicable rule, `doc.annotate.modify` covers it. An update rule replaces that grant.
For example, `annotations:update:all` covers the box, but `annotations:update:self` alone misses
an ownerless box. See <doc:BuildingForms>.

No PDF flag grants `doc.download`, `doc.download.flattened`, `doc.annotate.import`,
`doc.forms.import`, `doc.forms.script`, `doc.forms.submit` or `doc.sign.certify`, and no other name
includes them. They take `nil`, `*`, or their own name. Give `doc.annotate.import` and
`doc.forms.import` only to trusted importers. With the other rights above, they can write in
anyone's name. The viewer doesn't verify the author.

Grant `doc.forms.script` separately from `doc.forms.modify`. If scripts run, they can change
what people type, hide fields or exclude them from printing. A script or submit button can
send answers outside the app if the reader permits it. The default scope grants script
authoring. List permissions explicitly for designers who shouldn't write code.

A refused operation can throw ``PDFError/Code/permissionDenied``. A thrown ``PDFError`` has no field for the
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
``ViewerConfigBuilder/identity(_:)``. Without an identity every open throws
``PDFError/Code/invalidInput``. Any annotation rule includes `doc.annotate.read`.

Here `data` holds a PDF with at least one page. Alex adds a note to a copy and another reader
checks whether they can delete it.

@Snippet(path: "EmbedPDF/Snippets/Permissions/EditYourOwnComments")

Leave `doc.annotate.modify` out of such a scope, and `pdf.permissions`, which grants it for most files.
A rule narrows only the action it names: with `["pdf.permissions", "annotations:update:self"]` people
can still delete everyone's annotations. If you do need the broad name, use `annotations:*:self`.

With `annotations:*:self`, people can select and reply to someone else's annotation, but
can't move, resize or restyle it.

For `annotations:create:group=buyer`, set the viewer identity's `groupId` to `buyer`.
The plugin checks your own group before creating an annotation. Copies also go into your
group, so a rule covering the original might no longer cover the copy.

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

Here `data` holds a form with at least one non-signature field. The first viewer prepares a copy. The second opens that copy with the buyer's permissions and checks the non-signature fields.

@Snippet(path: "EmbedPDF/Snippets/Permissions/FillYourGroupsFields")

The buyer's fill permission covers non-signature fields assigned to `buyer` or `.anyone`.
Read-only fields and signature locks can still prevent a fill.
Unassigned fields need `fields:fill:all` or a broad fill grant without a narrower fill rule.

Assigning fields takes `doc.forms.modify` and permission for the requested assignment.
Check ``FormCapability/canAssign(_:)``. Your own default group and `.unassigned` need no
`fields:set-group` rule. Another group needs a rule covering it. `.anyone` requires permission
to assign to every group.

A field update can repeat the existing assignment without a new group permission.
`assign(_:to:)` and `moveToGroup(_:groupID:)` check the requested assignment even when
the field already has it.

Without a narrower fill rule, `doc.forms.modify` grants fill permission for non-signature fields.
Signature locks still apply.
Signing still needs its own permission. Give design rights only to whoever prepares the form.

> Warning: Leave `pdf.permissions` out of a signer's scope too, beside the group rules. For most files it grants
> `doc.forms.modify`, so the signer could delete any field or take it out of its group, and it grants
> `doc.annotate.modify`. The default scope, `nil`, does the same.

## Identity and groups

``SyncIdentity`` says who opens the documents:

- `userId` is what `self` and `createdBy=` compare. It's stored with each annotation the person makes.
- `displayName` is the author name annotations show.
- `groupId` is the group new annotations go into, so `group=<id>` rules find them. A person needs no
  `set-group` right for their own group. Moving an annotation to another group takes permission
  to update it and a rule covering the new group, such as `annotations:set-group:group=<id>`.
  No call takes an annotation out of its group. A form field you create without a group is unassigned.
- `groups` lists every group they belong to, and no rule reads it. Write out each group's rules in the
  scope.

For existing annotations and fields, `group=buyer` matches the item's group. Check membership
in your authenticated session before granting the rule.

## What the PDF's own flags allow

An encrypted PDF carries flags its author set. `pdf.permissions`, and so the default scope, follows
them. Opening, rendering, selecting and searching text, and reading annotations and fields are
always allowed under `pdf.permissions`. Even when copying is forbidden, you can search and
select. Leave snippets out of the search and disable Copy.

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

A PDF without encryption has no flags. It grants all the rights in the table, as does a PDF
opened with its owner password. Signature restrictions still apply.

Your scope can override the flags, with `["*"]` or by naming a permission. Whether you should is
between you and the document's author. No call changes or removes a file's password or its flags.

## What signatures forbid

> Warning: Saving a redaction mark can invalidate an approval signature or a level 3
> certification even before you apply it. Levels 1 and 2 block marking. Level 3 permits
> marking but blocks applying. Wait for validation to finish and check each signature's
> `invalidationPredicted` before saving. If validation fails, stop. If it predicts damage,
> undo the mark and check again. See <doc:Signatures> and <doc:Redaction>.

Some signatures limit what may change afterwards, and the engine holds everyone to that, `["*"]`
included. ``SignatureCapability/protection()`` says what applies: `certification`, `fieldLocks`, and
`enforced`, the changes still allowed. It's `nil` until the signatures are read, which doesn't mean
unrestricted. Call ``SignatureCapability/refresh()`` and check that `status()` is `.ready`.
``SignatureEvent`` has `.protectionChanged` for when a signature changes the answer.

| What the viewer detects | Refused for everyone |
|---|---|
| An ordinary approval signature | Only a ``PDFViewer/save(_:mode:)`` with `.rewrite`, which would void the signature |
| A certification, or a field lock with a permission level | Page edits, applying redactions, and changes to attachments, the outline, field designs and field scripts |
| The same at level 2 (forms and signing) | Those, and creating, changing or importing annotations |
| The same at level 1 (no changes) | Those, and filling, importing fields, metadata and signing |

A refusal is ``PDFError/Code/permissionDenied``. Check the operation as a whole. For example,
``SignatureCapability/canCertify()`` doesn't check earlier signatures, and
``PDFViewer/canDownload(_:)`` doesn't check whether a `.rewrite` save is allowed.
A field locked by a signature can't be filled or signed, also when `enforced` is `nil`. An approval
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

There's no read-only switch. Use the scope at the top of this page and leave editing features out of
your reader. For a screen that always opens documents read-only, show a fixed “View only” label.

The example below checks whether the person may add annotations. Use it when that's the only edit
your screen offers. It needs the interaction and annotation plugins. If you leave `.tools` out of
`PDFReaderModel.Features`, add the plugins in the model's `configure` closure with
`$0.interaction().annotation()`. The label disappears if the permission check fails.

If you offer other edits, check them too, including `canFill(_:)` or `canSign(_:)` for each field.

@Snippet(path: "EmbedPDF/Snippets/Permissions/ViewOnlyLabel")

For a form people may fill in but not annotate, add `doc.forms.fill`. Add
`doc.download` as well if they may keep the result, since saving needs it.
