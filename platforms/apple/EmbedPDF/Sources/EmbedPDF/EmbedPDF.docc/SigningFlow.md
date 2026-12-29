# Signing with several people

Give each signer their own fields in one document, open it for one of them at a time, and seal each
part as they finish.

A signing flow has a sender, who places the fields, and signers, who each open the same document in
turn. Your server holds the document between them, decides whose turn it is, and hands each device
its scope. The package does the part on the device. Read <doc:Signatures> first for keys, timestamps
and verdicts.

## Give each signer a group

A field belongs to a group, and each signer gets one. This places the fields for a buyer and a
seller:

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/PrepareAContract")

Add `fields:set-group:all` to the sender's scope when some fields are for anyone. ``FormCapability/canSetGroup(_:)`` says
whether the sender may put fields in a group.

``FormCapability/setGroups(_:)`` names the groups for your interface: a label, and a color the form
layer tints their fields with. The PDF stores only each field's `groupId`. Labels and colors last as
long as the open document, so keep the list on your server and set it again on every device. Do that right after the open,
before the form is on screen, or the fields first show without their signer's color. Each call replaces the
whole list, an empty one clears it, and none needs a permission, since nothing is written.

``FormCapability/groups()`` returns every `FormGroup` with its `id`, its `label` and the `color` its fields show in,
which makes a legend. Read it again on `.groupsChanged`. A group you didn't name but the PDF's fields are in is there
too, with a color and no label.

The `purpose` of a text field says what goes in it. `prefill()` writes the signer's name and the
date from it, and `finish` writes the day of signing into each `date-signed` field the signer
may fill, over any date already in it. The purposes are `name`, `email`, `organization`, `organization-title`, `date-signed`, `signature` and
`initials`. To let the sender place fields by hand, set the group new ones get with
``FormCapability/setDesignGroup(_:)`` and activate a tool such as ``ToolID/signerSignature``. Turn off the signers this
user may not place fields for. In the current version the reader draws nothing over the fields while you place them, and
these tools' fields have no border of their own, so nobody can see them. <doc:BuildingForms> has an overlay that shows
each field and its signer's color.
<doc:BuildingForms> covers the tools and the field options. This screen has a button for each signer and for each kind
of field:

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/PlaceSignerFields")

Give each signer one signature field, since that's where their digital signature goes. For initials, or their mark in
more places, use image fields, which that one signature covers. The signer draws in the signature and initials boxes.
The name and the date are written for them, and your app writes an email address.

Turn, move, add and delete pages, and place every field, before the first signature. Turn a scan that was saved sideways
before you place fields on it, so they stand upright for the signer. A page change or a
new field afterwards breaks the signatures already made, and nothing stops it unless the first one
certified the document.

### What the PDF keeps

The file holds each field's group, purpose, format, `placeholder` and whether it's required, with the values, pictures and
signatures. The labels and colors of the groups are only in your app. Other PDF apps ignore the groups: they show plain
form fields that anyone can fill in, and check the signatures as they check any.

### Who fills a field in

`FormField.assignment` is one of three:

| Assignment | Who may fill it in |
|---|---|
| `.group(groupId:)` | The signer of that group. |
| `.anyone` | Every signer, until one fills it in and signs. A signature field can't have it, and neither can one whose purpose is `date-signed`: both belong to one signer. |
| `.unassigned` | Only someone whose scope reaches every field, such as the sender. |

``FormCapability/assign(_:to:)`` changes it, and ``FormCapability/moveToGroup(_:groupID:)`` moves
fields to a group, or out of any with `nil`. `assign` returns the fields as they are now. With `.anyone` and a field in the
list that can't have it, it throws `invalid-input` and changes none.

When you create a field, pass `groupId` or `assignment`, as in `FormCreateFieldInput(…, assignment: .anyone)`. The same goes
for a `FormFieldPatch`. Both together throw `invalid-input`. With neither, a new field is `.unassigned`, even when your own
identity has a `groupId`. Read `assignment` to tell `.anyone` from `.unassigned`: `groupId` is `nil` for both.

## Open it for one signer

The scope says which group the signer is. This opens the contract as the buyer, fills in the buyer's
fields and signs:

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/SignAsTheBuyer")

| The scope holds | So this person can |
|---|---|
| `fields:fill:group=buyer` | Fill in the buyer's fields, and those for anyone. |
| `fields:sign:group=buyer` | Draw in and sign the buyer's signature fields. |
| `doc.forms.modify` and `fields:set-group:group=buyer` | Place fields and assign them to the buyer. For a sender, who needs `doc.annotate.modify` too to move them. |
| `doc.download` | Save the signed file. |
| `doc.sign` | Store validation data, which the group scope doesn't cover. Beside a `fields:sign` entry it adds no field to sign; without one, it signs them all. |

Leave `doc.forms.modify` and `pdf.permissions` out of a signer's scope. The first lets them delete any field or take it out
of its group, and the second grants the first for most files. <doc:Permissions> has the details.

If you set `revocation` in ``SignatureConfig`` so signatures stay checkable for years, a signer
without `doc.sign` can't store the answers, and the result doesn't say so: its `validationInfo` and
`validationInfoError` are both `nil`. Store them where you hold that permission, with
``SignatureCapability/addValidationInfo(_:)``.

> Important: Groups decide who writes a field, not who reads it. Every signer sees every value. When
> one mustn't see another's answers, give each signer a document of their own. The scope also binds
> only this viewer: your server must check that the file it gets back is the one it sent plus this
> person's signature.

``SyncIdentity`` carries a name but no email address, so `prefill()` skips an `email` field. Write it
with `setValue(_:for:)`.

### What a signer can't do

Filling in someone else's field throws `permission-denied`. ``FormCapability/setValues(_:)`` writes
the fields it may and lists the others in `failed`, and `reset()` puts every field
this signer may fill in back to its default, or empties it, except pictures and drawn signatures. That includes read-only fields in the signer's group,
such as terms you filled in for them, and `.anyone` fields that no signature has locked, whoever filled them in.
To spare those, pass only the fields the signer types in. A list that names someone else's field or a locked one throws
`permission-denied`, where `reset()` skips them.

A total that a script calculates may belong to another group, or to none. With JavaScript on
(<doc:LinksAndActions>), writing the price updates the total too, though the signer may not write the total itself. Without it
nothing updates the total, and including it in `setValues(_:)` puts it in `failed`.

There's no call that sums up a person's rights. Ask per field, as your interface needs it:
``FormCapability/canFill(_:)`` for a value, ``SignatureCapability/canSign(_:)`` for a signature and
``SignatureCapability/canFinish()`` for the Finish button. The form layer already leaves boxes the
signer can't fill in inert.

## Guide them to what's left

``FormCapability/validate()`` returns the `required` fields this signer may fill in or sign, those for
`.anyone` included, and the ones still `missing`, which makes a counter. A `date-signed` field is in neither list,
because `finish` fills it in. A required signature field counts as missing until a mark is drawn in it. This
puts the reader over a bar with Next and Finish:

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/GuideASigner")

To point at the field on the page, pin a tag to it. This one stays beside the first field that's missing:

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/TagTheNextField")

Don't send people a contract with a checkbox field that has several boxes, such as "Yes" and "No". A tap on
"No" checks "Yes", and they'd sign that. Use a radio group: <doc:FormsAndSignatures>.

Two things to know about Next. The cursor only goes into a text box, so for a signature, a checkbox
or a choice the bar scrolls the field into view instead. And
``FormCapability/focusNext(_:)`` with `FormFocusNextOptions(empty: true, wrap: true)` moves to the
next empty text field by itself, but returns `false` when no form layer shows the document. It passes over the other
signers' fields.

A signature field that becomes the target sends `.targetChanged`. Show your signature pad then, and
pass what it draws to ``SignatureCapability/place(_:at:)``. In `.finish` mode the mark is only drawn
in, so the signer can still change it. <doc:Signatures> shows how to keep a person's signature and
initials for the next field.

## Finish

Let each signer fill in everything first, and sign once, last. A signature seals the document as it is, and
`finish` locks the signer's own fields with it: signed too early, those that hold a value can't be corrected, and in a form with groups
the empty ones can't be filled in either. What's filled in afterwards, in a field that's still open, isn't part of what they signed.

Ask for consent before you call ``SignatureCapability/finish(_:with:)``, since nothing undoes it. In
a reader with a form layer, call `FormLayerModel.finish(_:with:)`, which also writes text still in an
open editor. Disable the reader while it runs, as the sample above does.
``SignatureCapability/isBusy()`` also answers for a signing that another part of your app started. `finish` does
this, in order:

1. Picks the signature field: `field` in its options, or the first one this person may sign and
   hasn't.
2. Writes the day of signing and any pending text.
3. Checks the form: required fields, values, and that the signature has a mark.
4. Prepares the document, and checks the form again. `.incomplete` can still come here.
5. Asks the signer for its signature, and for a timestamp when you set an authority.
6. Stores validation data when you set `revocation`.

An edit made before step 4 is part of what's checked and signed. In a form without groups, a field filled in or emptied
under it makes `finish` prepare again, up to three times in all, before it throws `conflict`. From then until the document is signed, every other change
to it throws `conflict`.

The day is the only value `finish` writes, in the field's own pattern, or as `yyyy-mm-dd` without one. Names come from
`prefill()`, which it doesn't run: a name the signer emptied stays empty.

`finish` works in every ``SignatureMode``. `.finish` only keeps a mark from sealing the moment it's placed. The other
members of `SignatureFinishOptions` are `signer`, for the name, reason and location, `certify`, `timestampAuthority` and
`contentsSizeBytes`, as for `sign` in <doc:Signatures>.

`.incomplete(missing:invalid:)` means the check found something: nothing is signed, and you send the
person to those fields. `.signed` carries the result. Save the document then.

Finishing locks the signer's part, so later signers can't change it: every other field in the group
except its signature fields, and every `.anyone` field that holds a value. In a form without groups it
locks the fields that belong to no group and hold a value. Text that isn't empty, a checked box or radio button, a chosen
option and a button with a picture count as a value. A signature field whose PDF gives it a lock of its own keeps that one.
The lock is written in the PDF, so other apps that follow signature locks keep these fields read-only too. Pass `lock: .fields(lock:)` in
`SignatureFinishOptions` to choose others. `.without` doesn't unlock anything in a form with groups: it
leaves the choice to `sign`, which locks the rest of the group and every filled `.anyone` field too. An empty `.anyone` field stays
open for the next signer.

> Warning: The lock that `finish` makes by itself is safe for the other signers. One of your own may not be.
> `.all`, or an `.exclude` that leaves out a signature field, makes the earlier signatures `.invalid`,
> and refuses every later signer and document timestamp. Use `.include` instead, for the last
> person who signs too. See
> <doc:Signatures>.

| `finish` throws | What happened |
|---|---|
| `not-found` | There's no field left that this person may sign. |
| `permission-denied` | The field you named isn't theirs to sign. |
| `conflict` | The field you named is already signed, another `finish` or a two-step signing is under way, or the form kept changing. |
| `invalid-input` | No signer is set, or the form refuses text that was still in an editor. |
| `operation-failed` | The key or the timestamp authority failed, or a field's script didn't run to its end, which stops `finish` before anything is signed. |
| `operation-cancelled` | The task was cancelled. |

`FormLayerModel`'s `finish` first writes the text still in an editor. When that write fails, it throws the
write's error instead, such as `not-found` for a field that can't be changed.

The marks and values stay in the document after any of these, so the person can try again.

> Note: The form is checked before the signer is asked for. A viewer without one answers
> `.incomplete` for as long as a field is missing, and throws `invalid-input` only once the form is
> complete. By then the date is written.

## Hand it to the next signer

Send the saved bytes to your server, and give the next person that file with their own scope and
identity. Nothing else carries over. Their device sets the same groups, their fields are still open,
and the earlier ones are locked. This signs the seller's part, and then checks the finished file with a viewer of your
own:

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/SignAsTheSeller")

Each signature seals the file as it was, and the next signer's work reads as `.permitted` for the
earlier ones, so all of them stay `.valid`. To check that on your side, validate the file as
<doc:Signatures> describes. Everyone has signed when each signature field you placed
has a verdict that is `.valid` and was made with that signer's own certificate: compare the first entry of its
`path` with the certificate you know for them. `signerName` isn't enough, since two people can share a name, and in
another app one person can sign every field.

An empty ``SignatureCapability/unsignedFields()`` doesn't show that everyone has signed: it also leaves out broken
signatures and fields somebody deleted.

If the first signer certifies the document, use level `2`, and add `.certification` to your trust
anchor's `uses` when you check the file. Level `1` allows no other signature.

### A form with no groups

One signer needs none of this. Leave the groups out, put `doc.forms.fill` and `doc.sign` in the
scope in place of the two group entries, and `finish` still checks the form, signs and locks what was
filled in.

### Without a key

When a drawn signature is enough, use `SignatureConfig(mode: .visual)` and no signer. `finish` needs a key, so do its
other steps yourself: call `prefill()`, and accept the form only when ``FormCapability/validateValues()`` finds nothing
missing or invalid. Mark the signature field as required, or an empty one passes. The day it writes is the day you call it, if the field is still empty, and nothing gets locked. A
drawn mark proves neither who made it nor whether the document changed later, so keep the file you accepted.
