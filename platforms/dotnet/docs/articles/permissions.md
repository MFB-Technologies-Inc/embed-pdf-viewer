# Permissions

A document can open with less than full power: a reader who may look but not copy, a reviewer who
may change only their own comments, a signer who fills in only their own fields. Each thing a person
may do is a permission, a string such as `doc.download`, and the list you give a viewer is its
scope. The engine checks each call against it, with [one exception](#applying-redactions-isnt-checked).

The examples take `viewer`, a started <xref:EmbedPDF.PdfViewer>, and `document`, an open
<xref:EmbedPDF.DocumentInfo>.

## Choose a scope

Set <xref:EmbedPDF.PdfViewerOptions.Scope> when you create the viewer. This one shows pages and
finds text, and nothing else:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Permissions.cs#read-only)]

There's no separate read-only switch: a scope without the permissions that write is one. For a
viewer that fills in forms and changes nothing else, add `doc.forms.fill`, and `doc.download` if
the person may save the result. Tell people why the tools are missing. Here `showLabel` shows a
text beside the document:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Permissions.cs#view-only)]

These checks ask about every field, so they're `false` too for somebody who may fill in [one group's
fields](#let-each-signer-fill-in-their-own-fields). Ask about each field there.

Build and test your app with the scope your users get. Without one, a viewer allows nearly
everything, and a check you forgot doesn't show.

A scope is fixed once the viewer exists, and every document it opens gets the same one.
<xref:EmbedPDF.OpenDocumentOptions> has no scope of its own. If two documents need different rights,
or the person changes, create one viewer per scope. The cost is a second engine with a thread and
documents of its own.

A string that doesn't parse, such as `doc.dowload`, throws `invalid-input` when you open a
document, not when you create the viewer. A typo in the first word isn't caught: `dco.download`
reads as the permission of a plugin called `dco`, so the document opens and the right is missing.

> [!NOTE]
> Always include `doc.open`, but don't rely on leaving it out to block a file. The .NET viewer
> opens a document without it, and only `AllowsAsync(DocumentPermission.Open)` says no.

## The PDF's own restrictions

A PDF protected with an owner password can forbid printing, copying or changes. Whether those flags
count depends on the scope:

| Scope | What a person may do |
|---|---|
| `null`, the default | What the file's flags allow, plus what no flag governs: saving, importing with original authors, writing form scripts, submitting, certifying, and putting annotations and fields in any group |
| `["pdf.permissions"]` | Only what the file's flags allow. No flag covers saving, so `SaveAsync` is refused |
| A list without `pdf.permissions` | Exactly the list. The file's flags are ignored |
| `["*"]` | Everything. The file's flags are ignored |

Entries add up, so a permission you name is granted whatever the flags say:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Permissions.cs#override-flags)]

`pdf.permissions` stands for these permissions, following what Acrobat allows on the same file:

| The file allows | You get |
|---|---|
| Anything | `doc.open`, `doc.render`, `doc.text.select`, `doc.text.search`, `doc.annotate.read`, `doc.forms.read` |
| Printing | `doc.print`, and `doc.print.high` if it allows full quality |
| Copying content | `doc.text.copy`, `doc.content.copy` |
| Changing the document | `doc.pages.modify`, `doc.pages.assemble`, `doc.redact`, `doc.metadata.modify`, `doc.attachments.modify`, `doc.outline.modify`, `doc.forms.fill`, `doc.sign` |
| Commenting | `doc.annotate.modify`, `doc.forms.fill`, `doc.sign` |
| Changing and commenting | All of those, and `doc.forms.modify` |
| Filling in fields | `doc.forms.fill`, `doc.sign` |
| Assembling pages | `doc.pages.assemble`, `doc.outline.modify` |

A file that isn't encrypted allows all of it. So does one opened with its owner password. A document
that's still locked allows nothing, `doc.open` included, so ask again after
<xref:EmbedPDF.PdfViewer.UnlockAsync*>.

## Every permission

`doc.render` includes `doc.render.thumbnail`, `doc.annotate.modify` includes `doc.annotate.read`,
`doc.forms.modify` includes `doc.forms.fill`, and both include `doc.forms.read`.

| Permission | What it allows | Ask with |
|---|---|---|
| `doc.open` | Opening the document | `AllowsAsync` |
| `doc.render` | Pictures of pages | `RenderCapability.CanRenderAsync` |
| `doc.render.thumbnail` | Thumbnails only | `RenderCapability.CanRenderThumbnailAsync` |
| `doc.text.select` | Selecting text | `SelectionCapability.CanSelectAsync` |
| `doc.text.search` | Finding text, without the words around it | `SearchCapability.CanSearchAsync` |
| `doc.text.copy` | Reading the text itself, search snippets included | `SelectionCapability.CanCopyAsync` |
| `doc.content.copy` | The snapshot tool, with `doc.render` | `RenderCapability.CanSnapshotAsync` |
| `doc.download` | Saving, exporting annotations or form fields, downloading attached files, extracting pages, making a stamp from annotations, reading a signed revision | `PdfViewer.CanDownloadAsync` |
| `doc.download.flattened` | Nothing yet: .NET has no flattened save | |
| `doc.print` | Running a document's own print action. [The viewer doesn't print](known-gaps.md#output) | `AllowsAsync` |
| `doc.print.high` | Nothing yet: your print code can read it to choose a resolution | `AllowsAsync` |
| `doc.pages.assemble` | Inserting, moving, turning, copying and deleting pages. Copying them from another open document needs `doc.download` too | `PageEditCapability.CanEditAsync` |
| `doc.pages.modify` | Changing what's drawn on a page. Applying redactions needs it | `RedactionCapability.CanApplyAsync` |
| `doc.annotate.read` | Seeing annotations | `AnnotationCapability.CanReadAsync` |
| `doc.annotate.modify` | Creating, changing and deleting any annotation, and setting a page's measuring scale | `CanCreateAsync`, `CanUpdateAsync`, `CanDeleteAsync` |
| `doc.annotate.import` | Importing annotations with their original authors, together with `doc.annotate.modify` | `AllowsAsync` |
| `doc.forms.read` | Seeing fields and their values | `FormCapability.CanReadAsync` |
| `doc.forms.fill` | Filling in any field | `FormCapability.CanFillAsync` |
| `doc.forms.modify` | Designing the form | `FormCapability.CanDesignAsync` |
| `doc.forms.import` | Importing fields with who made them | `FormCapability.CanRestoreAttributionAsync` |
| `doc.forms.script` | Writing scripts, submit buttons and web links into fields. It doesn't decide whether scripts run | `FormCapability.CanWriteScriptsAsync` |
| `doc.forms.submit` | Submitting a form. It doesn't stop your own [submit handler](actions.md#receive-form-submissions), so check it there | `AllowsAsync` |
| `doc.metadata.modify` | Changing the title, the author and other metadata | `MetadataCapability.CanUpdateAsync` |
| `doc.attachments.modify` | Adding and removing attached files. Removing one pinned to a page takes the right to delete its annotation instead | `AttachmentCapability.CanAddAsync`, `CanRemoveAsync` |
| `doc.outline.modify` | Editing the outline | `OutlineCapability.CanEditAsync` |
| `doc.redact` | Applying redactions, with `doc.pages.modify` and `doc.annotate.modify` | `RedactionCapability.CanApplyAsync` |
| `doc.sign` | Signing, and drawing into a signature field. A field [can ask for a certification](signature-workflows.md#certify-a-document), which this permission then allows. Add `doc.forms.read`, or there are no fields to choose from | `SignatureCapability.CanSignAsync` |
| `doc.sign.certify` | Certifying the document, with `doc.sign` | `SignatureCapability.CanCertifyAsync`, which stays `false` until the `AllowCertify` setting is on |

Marking a redaction, placing a stamp and drawing a measurement each make an annotation, so they need
the right to create one. <xref:EmbedPDF.DocumentPermission> has a constant for each name in the table.

No other permission includes `doc.annotate.import`, `doc.forms.import`, `doc.forms.script` or
`doc.sign.certify`. A list has to name them, or be `["*"]`. Give the first one with care: it lets
the holder add annotations in someone else's name. And give `doc.forms.script` only to people you
would let write code for your users: a script or a submit button in a field works for everyone who
opens the file later. It can change what they type, and in another PDF app it can send their
answers to any address. The default scope, `null`, has it. The right to put an annotation or a
field in another group isn't included either: see `set-group`
[below](#let-people-change-only-their-own-annotations).

### Applying redactions isn't checked

> [!WARNING]
> `ApplyAsync`, `ApplyPagesAsync` and `ApplyAllAsync` don't check `doc.redact` or
> `doc.pages.modify`. Someone who may only comment can mark a page and apply the mark, which removes
> its content for good, and the same goes for a certified document. It's a defect in the engine. Only
> <xref:EmbedPDF.RedactionCapability.CanApplyAsync*> gives the right answer, so ask it before every
> apply, and leave the `Redaction` plugin out of a viewer whose user may not redact.

## Say who the person is

<xref:EmbedPDF.PdfViewerOptions.Identity> names the person every document opens as. Its
<xref:EmbedPDF.SyncIdentity.DisplayName> becomes the author of the annotations they make, its
<xref:EmbedPDF.SyncIdentity.UserId> is what "their own" is checked against, and its
<xref:EmbedPDF.SyncIdentity.GroupId> is the group their annotations go in. Like the scope, it's
fixed for the viewer's lifetime. No call gives either one back, so keep the values you passed if
your interface shows them.

A form field doesn't take the person's group: a new one is in none. Name its group in
`CreateAsync`, or call `FormCapability.SetDesignGroupAsync` before people place fields with [the
tools](designing-forms.md#say-who-fills-in-what).

The type's name comes from [sync](sync.md), but you don't need sync to use it. A saved file keeps the
user id on each annotation, so a person's annotations are still theirs the next time you open the
file with the same `UserId`.

## Let people change only their own annotations

An annotation permission can say whose annotations it covers:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Permissions.cs#own-annotations)]

The form is `annotations:<action>:<whose>`:

| Part | Values |
|---|---|
| Action | `create`, `update`, `delete`, `set-group`, or `*` for all four |
| Whose | `self`, `all`, `group=<id>`, or `createdBy=<user id>`. `set-group` takes only `all` and `group=<id>` |

All three parts are required: `annotations:create` alone is an invalid scope, and
`annotations:create:all` or `annotations:create:self` is what drawing needs.

An action you spell out this way replaces `doc.annotate.modify` for that action only. So
`["doc.annotate.modify", "annotations:update:self"]` creates and deletes any annotation, and updates
only the person's own. `group=legal` covers the annotations in that group. To update or delete
those, the person doesn't have to be a member. To create one, the `GroupId` of their `Identity` has
to be `legal`. To cover several groups, add one entry for each.

`set-group` is the right to put an annotation in a group other than the person's own, and
`doc.annotate.modify` doesn't include it. Without `annotations:set-group:group=tax` or
`annotations:set-group:all`, creating one with the group `tax` throws `permission-denied`. Assigning
a form field to a group needs `fields:set-group` the same way, next to `doc.forms.modify`.

> [!IMPORTANT]
> `:self` matches nothing without an `Identity`. The document opens without an error, and every
> check answers `false`.

Somebody else's annotation can still be selected, read and answered. The tools just don't move,
resize or erase it. So ask about the annotation, not the permission, before you show an edit
control:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Permissions.cs#per-annotation)]

Here `AllowsAsync(DocumentPermission.AnnotateModify)` is `false`, because the scope holds only
narrower rights. `CanUpdateAsync` answers for one annotation, and `CanCreateAsync` for new ones.

## Let each signer fill in their own fields

A form field can belong to a group, as [Designing forms](designing-forms.md#say-who-fills-in-what)
shows, and a field permission names the group:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Permissions.cs#fill-one-group)]

The form is `fields:<action>:<which>`, where the action is `fill`, `sign`, `set-group` or `*`, and
which is `all` or `group=<id>`. `fields:fill` replaces `doc.forms.fill`, and `fields:sign` replaces
`doc.sign`. With `group=<id>`, a field in no group is refused, and one assigned to anyone is
allowed. Any `fields:` entry lets the person read the whole form: groups limit what they change,
never what they see. They don't narrow design either, so leave `doc.forms.modify` and
`pdf.permissions` out of a signer's scope.

No call lists the groups a person may fill in, sign or assign. Ask `FormCapability.CanFillAsync`
and `SignatureCapability.CanSignAsync` about a field, and `FormCapability.CanSetGroupAsync` about a
group.

## Check before you act

Each capability answers for its own actions, with the scope, the identity and the document's own
state taken together. Show a control when its check is `true`, and ask again when the selection, the
document or its signatures change. For a permission no capability asks about, use
<xref:EmbedPDF.PdfViewer.AllowsAsync*>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Concepts.cs#permissions)]

A refused call throws <xref:EmbedPDF.PdfException> with `permission-denied`. Its `Detail` names the
missing permission in a sentence for your logs, and there's no property to read it from. Errors that
arrive in an event, such as <xref:EmbedPDF.AnnotationEvent.WriteFailed>, carry a
<xref:EmbedPDF.PluginErrorInfo>, whose `Permission` holds the name when there is one.

Two things don't throw. A list the person may not read comes back empty: without
`doc.annotate.read`, `ListAsync` returns no annotations. And an annotation tool they may not use
still activates, but draws nothing. A [tool of your
own](commands-and-panels.md#make-a-tool-of-your-own) has to check for itself. Disable its button
when <xref:EmbedPDF.InteractionCapability.CanUseToolAsync*> is `false`.

[Commands](commands-and-panels.md) do these checks for you. They hide or disable what the person may
not do. Turning a command or a tool off only changes the interface. Your own code can still make the
call, so use the scope for what must not happen.

## What signatures forbid

A certified document says which changes may follow, and that binds everyone, `["*"]` included,
except for [applying redactions](#applying-redactions-isnt-checked). Such a refusal is
`permission-denied` too, and every check above already counts it. After an ordinary signature the
engine refuses only a rewriting save and lets other edits through, even the ones that break the
signature. [Signature workflows](signature-workflows.md#what-a-signed-document-refuses) has the
levels, the field locks and how to warn before an edit.

## A scope doesn't protect the file

The checks run in your app's process, next to the file's bytes. They keep your interface and your
code honest, and they can't stop a person who has the PDF from opening it in another program. To keep
something from a person, don't send it to them. Decide on your server who gets the file, and check
what they send back there: for synced annotations, the server or the receiving copy names
[the author and their scope](sync.md#check-whose-change-it-is).
