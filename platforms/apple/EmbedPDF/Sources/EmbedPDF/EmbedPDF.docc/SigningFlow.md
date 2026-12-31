# Signing with several people

Give each signer their own fields in one PDF. Have the buyer fill in and sign the contract,
then give the seller the file the buyer signed. Each signature covers the earlier signatures.
You can't merge two copies signed side by side.

Your server keeps the latest file, decides whose turn it is and supplies that person's scope.
Keep the list of expected fields and each signer's certificate there too.
See <doc:Signatures> for keys, timestamps and verdicts.

## Give each signer a group

> Warning: Every signer can read every answer. If the buyer mustn't see the seller's answers,
> use separate documents. Groups control writes in this viewer. Your server must check that
> the file returned is the one it sent with only the changes it authorized for that signer.

Finish page edits before placing fields. Turn a sideways scan upright in the PDF first.
Moving, adding, deleting or turning pages or creating fields after signing can break earlier
signatures, even when the viewer allows the edit. Certification can forbid those edits.

Give each signer one signature field. For initials or a mark in several places, add image
fields that the same signature will cover. Use radio buttons for “Yes” and “No”. In a checkbox
field with several boxes, tapping “No” can check “Yes” (<doc:FormsAndSignatures>).

This sender starts with a blank contract in `data`. The first page needs free space for the
two columns, from 40 to 500 points across and 528 to 684 points down. Work on a copy. If a
later call fails, fields created earlier can still be there.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/PrepareAContract")

Before inviting the buyer, reopen the saved bytes. Check both groups, the required fields,
the date formats and the position of every box against the template. Inspect the pages too.
A save can succeed with a field missing or in the wrong place. Keep the original until you've
stored and checked the new file.

### What the PDF keeps

The PDF keeps each field's assignment, purpose, format, `placeholder` and required flag, along
with answers, pictures and signatures. The field's `/EMBD_Metadata` dictionary stores the group
or the “anyone” flag. Both travel in a form bundle too (<doc:FormData>). Other readers can
ignore assignments and treat these as ordinary form fields. Signature locks are separate.

Call ``FormCapability/setGroups(_:)`` after opening the document on each device, before showing
it. Otherwise fields can first appear without their signer's color. Keep the labels and colors
on your server. Each call replaces the whole list for this open document. An empty list clears
your choices. It writes nothing to the PDF and needs no permission.

For a legend, read ``FormCapability/groups()`` again on `.groupsChanged`. Each `FormGroup` has
an `id`, an optional `label` and a `color`. Your groups come first in your order, then any others
in first field order without labels. Without explicit colors, the first eight positions get
different colors and the ninth repeats the first. Keep the same order across devices or assign
colors yourself.

### Who fills a field in

Choose a `FormField.assignment` for each answer. A signature lock can still prevent a write.

| Assignment | Who can fill it in |
|---|---|
| `.group(groupId:)` | Someone with fill rights for this group |
| `.anyone` | Anyone with any fill rights, including the sender. Unavailable for signatures and `date-signed` fields |
| `.unassigned` | Someone with fill rights across the form |

Pass either `groupId` or `assignment` to `FormCreateFieldInput` or `FormFieldPatch`. Both together
throw `invalid-input`. With neither, a new field is `.unassigned` even if your identity has a
group. Read `assignment` to distinguish `.anyone` from `.unassigned`. Both have a `nil` group ID.

``FormCapability/assign(_:to:)`` checks permissions and all the fields before writing. An
ineligible field in a request for `.anyone` causes `invalid-input` for the whole request.
You still need permission for the assignment even when a field already has it.
The call skips the write for that field. Check all returned assignments.
``FormCapability/moveToGroup(_:groupID:)`` takes a group ID or `nil` to remove the group.
The sender needs `fields:set-group:all` to assign `.anyone`.

For placement by hand, open a reader with `.forms` and `.tools`. Use the design overlay in
<doc:BuildingForms> so the sender can see borderless signer fields. Pass the palette the
groups and the IDs for which ``FormCapability/canSetGroup(_:)`` returns true. Start `placing`
at false and disable the page until it's true. Give the palette the document's identity with
`.id(session.document.id)` and clear the selection when the document changes.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/PlaceSignerFields")

``FormCapability/setDesignGroup(_:)`` affects subsequent placements with tools such as
``ToolID/signerSignature``. Check the created field's assignment before placing another.
If another control changes the group, stop placement and update the palette on
`.designGroupChanged`. See <doc:BuildingForms> for tool defaults and field purposes.

## Open it for one signer

> Warning: Include `doc.annotate.read` in every signer's scope. Without it, pages can omit
> existing text boxes, notes and stamps without an error. Check the permission before showing
> the contract. Stop if the signer can't see the pages they're about to sign.

Start with `doc.open`, `doc.render`, `doc.annotate.read` and `doc.forms.read`. Add rights for
this person's work. Leave `doc.forms.modify` and `pdf.permissions` out of signer scopes. The
first allows deleting fields and removing group assignments. The second can grant the first
through the PDF's permissions. See <doc:Permissions>.

| Scope | What it allows |
|---|---|
| `fields:fill:group=buyer` | Fill buyer and shared fields |
| `fields:sign:group=buyer` | Draw in and sign buyer signature fields |
| `doc.download` | Save the signed PDF |
| `doc.sign` | Store validation data. Without a field signing rule it also allows signing across groups |
| `doc.forms.modify` and `fields:set-group:group=buyer` | Place and assign buyer fields as the sender. Add `doc.annotate.modify` to move boxes |

Open once per signing session. This example expects the blank eight-field contract above,
with the groups from your server. It stops on a failed open, missing plugin, incomplete read
or unexpected prefill result. A locked file needs unlocking first. Keep the returned model
while the person works. Use a new view identity for each session. Reopening on every appearance can replace their drafts.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/SignAsTheBuyer")

Show the reader only after checking the name and date. `prefill()` leaves existing answers alone.
``SyncIdentity`` has no email address. For an email field, use `setValue(_:for:)`, check for
`.rejected` and compare the stored text with the address. See <doc:FormData>.

### What a signer can't do

A single write to someone else's field throws `permission-denied`. ``FormCapability/setValues(_:)``
can write other entries and list that one in `failed`. A calculation can still update a total
in another group when scripts run. Without JavaScript the total won't update automatically.
Check totals independently (<doc:LinksAndActions>).

Before offering Reset, show which answers it will replace. An unrestricted `reset()` reaches
read-only fields such as prefilled terms and unlocked shared answers, whoever entered them.
Pictures and drawn marks stay. Pass only the fields the person chose and check their defaults
afterwards. Naming a locked field or another signer's field throws `permission-denied`.

## Guide them to what's left

After refreshing both capabilities, require `.ready` on each. A missing field, a failed read
or an empty list during loading tells you nothing about completion. Ask
``FormCapability/canFill(_:)`` about each ordinary field. The form layer disables controls
the signer can't use.

Use ``FormCapability/validate()`` for progress. Its `required` and `missing` lists cover this
person's required inputs, including shared ones. A required signature needs a mark.
A `date-signed` field never counts, even if required. Supply the result and
``SignatureCapability/canFinish()`` to the bar below. Update both on viewer state revisions.
On a failed read, hide the bar and offer to refresh.

`canFinish()` looks for any unsigned field the person may sign. It's false for a viewer with
no signing rights and after the person's last field is signed. Hide Finish in both cases.
For the intended field also check `signature(_:)` for `signed` and the form field for
`readOnly`. ``SignatureCapability/canSign(_:)`` checks rights and locks and can still return
true for a signed field.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/GuideASigner", slice: "bar")

Put the bar below the reader. Have Next run `nextMissing` and display its answer. Only text
boxes take the cursor in the built-in layer. For a choice or signature, scroll to the box.
For optional fields too, ``FormCapability/focusNext(_:)`` with
`FormFocusNextOptions(empty: true, wrap: true)` skips other signers' fields. With no target
it can return false. Even true can mean a scroll is pending. Check `focusedField()`.

To make the tag a button, give it the same Next action. Show it only with a current missing
field and one of its boxes. Remove it when nothing is missing or the read fails.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/TagTheNextField")

### Collect the mark

On `.targetChanged`, check the field against your expected signer and assignment. A tap on an
image field requests a picture too. For a signature, open your pad and keep the field's own
`fieldRef`. Use the same document and target when the pad returns. In `.finish` mode another
mark replaces the first. Ask before replacing it.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/GuideASigner", slice: "mark")

Only `.filled` for that field confirms placement here. Check the picture on the page.
If placement fails or returns another result, inspect the field before retrying.
<doc:Signatures> covers keeping signatures and initials for reuse.

On cancellation, clear the target with `setTarget(nil)` if it's still the same one. Restore
keyboard and accessibility focus to the control that opened the pad if it still accepts focus.
Check the result of `focus(_:options:)` and where the cursor arrived. For a signature button
in your own interface, restore focus there directly.

## Finish

> Warning: Sign last. Signing clears undo history. The default group lock can leave even
> empty fields uneditable, and answers added later to open fields aren't part of this signature.
> Check the lock before asking for consent.

### Choose what to lock

A signature field's PDF `/Lock` determines its lock. A request must agree with it. Otherwise,
an explicit `lock: .fields(lock:)` in `SignatureFinishOptions` replaces the default. Include
the signer's own fields if they should lock too.

| Without a specified lock | What locks |
|---|---|
| `sign` or `finish` on a grouped signature | All non-signature fields in that group, including the signing date, plus every filled `.anyone` field |
| `sign` on an ungrouped signature | Filled `.anyone` fields only. With none filled it locks nothing |
| `finish` on an ungrouped signature | Filled fields without a group, including filled `.anyone` fields, except signatures |

Nonempty text, a checked box or radio button, a selected option and a button picture count.
An empty shared field stays open until the first default signing after someone fills it.
`.without` leaves the choice to `sign`. It doesn't remove the group lock. Readers that honor
PDF locks keep the locked fields read-only.

> Warning: Use `.include` for a custom lock, even on the last signature. A lock covering other
> signature fields can invalidate earlier signatures or prevent later signatures and document
> timestamps. Check `.all` and `.exclude` carefully. See <doc:Signatures>.

### Review and consent

Before the person taps Finish, let them correct their answers. On tap, disable editing and other
document writes through saving. Check ``SignatureCapability/isBusy()`` and `pending()` too.
Commit drafts and resolve refused or failed edits. Check the mark with the signer. Keep a record
of earlier failures as in <doc:FormData>. A later success can clear the layer's last error.
Require a successful `validateValues()` with `valid` true. Show missing and invalid fields
for correction. Check the stored answers against the edits and show the person the pages
with those answers. Keep the corresponding `snapshot()` for the final comparison. If anything changes, repeat the review.

Supply your own consent text and wait for an explicit yes. The viewer asks nothing.
Call `finishReviewedContract` with the reviewed snapshot and the signature's object ref only
after consent. Keep the document open until the operation settles. Run one action at a time
and cancel and await outstanding work before replacing the reader.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/GuideASigner", slice: "finish")

In a reader, `FormLayerModel.finish(_:with:)` commits layer drafts first. A refused draft stops
it. Don't bypass that failure by calling ``SignatureCapability/finish(_:with:)`` directly.
The capability knows only the form plugin's own drafts. It works in every ``SignatureMode``.
The `.finish` mode controls what placing a mark does. Other options are `signer` for the name,
reason and location, `certify`, `timestampAuthority` and `contentsSizeBytes` (<doc:Signatures>).

### Check the result before saving

1. The capability picks `field`, or the first unsigned field in document order the person may
   sign. A missing, signed or forbidden target, another finish or a pending signing stops it
   before it writes a date. The layer may already have committed text.
2. It updates eligible `date-signed` text fields and dropdowns together in one undo step.
   Rules see today's local date in the field's pattern or `yyyy-mm-dd` (<doc:FieldFormats>).
   It writes pending plugin text and checks the answers and mark. It doesn't run `prefill()`
   or restore a name someone cleared.
3. After resolving the key it checks the day again and updates dates if midnight passed while
   it waited. It writes pending plugin text again before preparation. Don't rely on this for
   new edits in a SwiftUI editor.
4. Preparation blocks writes with `conflict`. The plugin checks the prepared form again.
   For an ungrouped signature, a change in which fields need locking can force another
   preparation, up to three attempts in all. This retry doesn't apply with a lock on the
   field or a lock choice in the call.
5. The key signs. The engine obtains any requested signature timestamp, seals the file and
   attempts any configured validation data.

On `.incomplete(missing:invalid:)`, nothing was sealed. The helper throws `Incomplete` with both
lists. The chosen signature appears in `missing` without a mark even if optional.
The date can already be written. Show both lists
and send the person back to the fields before asking again.

On `.signed`, keep the returned `SignatureCompletion` and call `saveSignedContract` for the signed bytes. Check
`validationInfo` and `validationInfoError` separately. With `revocation` set in ``SignatureConfig``,
a signer without `doc.sign` can get two `nil` values and no stored answers. Use
``SignatureCapability/addValidationInfo(_:)`` where you have permission. If you add evidence,
save again. If saving fails, keep the signed document open and retry saving.

| `finish` throws | Check before proceeding |
|---|---|
| `not-found` | Check for a missing field, no eligible field left or a layer write to an unavailable field |
| `permission-denied` | Check the named field, locks and scope |
| `conflict` | Check for an existing signature, another finish, a pending signing or repeated changes |
| `invalid-input` | Check draft refusals and the signer. Without a viewer signer or one in the call, the first form check can still return `.incomplete` before the missing signer is reported |
| `operation-failed` | Check the key, timestamp authority and form scripts |
| `operation-cancelled` | Wait for the operation to settle and check the field before retrying |

A failed one-step `sign` or `finish` doesn't park a signing for you to complete. An existing
two-step signing can still block edits. Refresh both capabilities and check the signature,
marks, dates and answers. Writes can remain, and cancellation can arrive too late to stop a
seal. If the field is signed, recover the signed bytes. Never retry signing on a guess.

## Hand it to the next signer

Keep the previous file until your server accepts the new bytes. Reopen them, check the actual
answers, expected signature, certificate and locks, and confirm the seller's fields are still
open. On a failed check or an uncertain upload, resolve that version before sending another.

Open the buyer's accepted file with the seller's identity, scope and key. Repeat the opening
checks for the seller, expecting the buyer's signature this time. Set the same groups again,
fill the seller's fields, collect their mark and repeat review, consent, finish and save.
For certification by the first signer, choose level `2` and include `.certification` in the
trust anchor's `uses`. Level `1` prevents another signature.

Validate the returned file on your side with your own trust anchors (<doc:Signatures>).
The example expects two approvals and a dictionary of known DER certificates keyed by field
name. The seller's permitted changes can read as `.permitted` on the buyer's signature.

@Snippet(path: "EmbedPDF/Snippets/SigningFlow/SignAsTheSeller")

Compare each expected field's verdict and first certificate in `path`. Two signers can share
a `signerName`, and one person can sign multiple fields. An empty
``SignatureCapability/unsignedFields()`` misses deleted fields and doesn't rule out broken
signatures. Stop on missing, pending or failed checks. When much depends on the contract,
also use an independent validator. One viewer's check alone can't rule out every deliberate
alteration.

### A form with no groups

Use `doc.forms.fill` and `doc.sign` instead of the two group entries. With the default
`finish` lock, empty fields and other signature fields stay open. A second person can fill in
the rest and sign their own field. Make sure fields intended for later aren't required of
the first person.

### Without a key

For a drawn mark alone, use `SignatureConfig(mode: .visual)`. Make the signature required
or an empty one passes. Call `prefill()` for the date while the field is empty. It records the
day of that call. Commit drafts and check the stored answers and mark. Accept only when
``FormCapability/validateValues()`` reports nothing missing or invalid. Save and keep the
accepted file. No signature lock results, and a drawn mark proves neither who made it nor
whether the file changed later.
