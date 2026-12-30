# Signature workflows

A signature has two halves. The **mark** is what people see in the field, such as a drawn name. The
**key** seals the document, so that any later change shows. This page covers both: marks without a
key, certifying, signers who follow one another, keys held elsewhere, timestamps, and what a signed
document refuses. To sign one field with a certificate and check the result, start with
[Sign](forms-and-signatures.md#sign) and [Validate](forms-and-signatures.md#validate).

The examples take `viewer`, a viewer started with the `Interaction`, `Form` and `Signature`
plugins; `document`, an open <xref:EmbedPDF.DocumentInfo>; `signatures`, the document's
<xref:EmbedPDF.SignatureCapability>; `field`, the <xref:EmbedPDF.FormFieldRef> of an unsigned
signature field; and `signer`, an <xref:EmbedPDF.ISignatureSigner>.

> [!IMPORTANT]
> The signatures load in the background after the document opens. Until they have, a signed file
> reads as unsigned and unprotected: the lists are empty, `GetProtectionAsync` returns `null` and
> `CanFillAsync` can answer `false`. Await `RefreshAsync` after the open, before you ask, and again
> after you insert or duplicate pages, rename a field, undo or redo.

## Prepare a signature field

A signature lives in a form field. Many files already have one, and `GetUnsignedFieldsAsync` lists
those that are still open. To add one, create a form field of the signature family. Here `page` is
the <xref:EmbedPDF.PageRef> it goes on, and the box is in [page space](concepts.md#coordinates):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#prepare-field)]

Add every field before the first signature. A new field is a change that breaks an approval
signature, and a certified document refuses it. Turning a page can break one too, so straighten
scanned pages first. [Designing forms](designing-forms.md) has the tools for placing fields by hand.

## Draw a signature without a certificate

When a document only has to look signed, draw the mark and seal nothing. Here `artwork` is a PNG, a
JPEG or a one-page PDF:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#draw-mark)]

The mark is fitted into the field whole. It keeps its own proportions, and stays upright when the
field or the page is turned. For artwork in a PDF of several pages, take the page out first with
[`ExtractAsync`](document-structure.md#extract-pages) and pass those bytes. The same mark in
several fields is stored once in the file.

> [!IMPORTANT]
> A drawn mark proves nothing about who made it, or whether the document changed since. The field
> still counts as unsigned: it stays in `GetUnsignedFieldsAsync`, and `ValidateAsync` has no verdict
> for it.

`PlaceAsync` puts a mark where the user points, and what it does in a signature field depends on
<xref:EmbedPDF.SignatureConfig.Mode>:

| `SignatureMode` | A mark placed in a field |
|---|---|
| `Sign`, the default | Signs with the viewer's signer. Without one it throws `invalid-input`. While `AllowCertify` is on and nothing is signed yet, it raises `SignatureEvent.SignRequested` instead, so you can offer a certification. |
| `Visual` | Is drawn in, and nothing is sealed. |
| `Finish` | Is drawn in. [`FinishAsync`](#finish-a-signers-part) seals it later. |
| `Ask` | Isn't drawn. `SignatureEvent.SignRequested` carries the field and the mark, and your app decides. |

`GetModeAsync` reads the mode. `FillAsync` draws whatever the mode. With
<xref:EmbedPDF.SignaturePlaceTarget.Free>, `PlaceAsync` puts the mark anywhere on a page as a stamp
annotation, which needs the `Annotation` plugin.

In `Ask` mode, or when you offer a certification, answer the event. Here `askHow` shows your dialog
and returns a `SignChoice`, an enum of the sample's own. [Certifying](#certify-a-document) is one
of its choices:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#ask-first)]

The .NET viewer ships no signature pad and no dialog, so collecting the mark is your app's part.
Here `form` is the document's <xref:EmbedPDF.FormCapability>, `point` where the user clicked on
`page`, and `askForMark` shows your pad and returns the artwork, or `null` when the user cancels:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#place-on-click)]

When the pad is a panel that stays open, let `SetTargetAsync` remember which field the next mark
goes to, a signature field or an image field, and `GetTargetAsync` read it. It raises
`SignatureEvent.TargetChanged`, and a mark that lands in the field clears it.
`RequestInspectionAsync` raises `SignatureEvent.InspectionRequested` in the same way, for the panel
that shows a signed field's details. Nothing in the packages calls either one for you.

`PlaceAsync` also takes an [image field](forms-and-signatures.md#image-fields), such as a box for
initials. The mark goes in as its picture in every mode, and nothing is signed. That's one undo
step, and takes the right to fill in the field, not to sign it. Any other push button throws
`invalid-input`.

### Keep a person's signature

With the `Stamp` plugin installed, a signature can be stored and offered again. Here `strokes` holds
the lines your pad recorded, in points:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#saved-signature)]

For a picker, list `GetLibrariesAsync(["signatures"])`, with one library for each person, and tell
their signature from their initials by an asset `Name` of your own, such as `signature` and
`initials`.

<xref:EmbedPDF.StampMark> also takes [typed text or a picture](stamps.md#make-stamps).
`StampCapability.ArmAsync` arms a stored mark instead: with [pointer
input](viewing.md#pointer-touch-and-wheel) reaching the viewer, the next click on a signature field
does what the mode says. On an image field the mark goes in as its picture, on a signed or disabled
field nothing happens and the mark stays armed, and anywhere else it's placed as a stamp. Arming
needs the `Annotation` plugin too, and without it throws `permission-denied`. Set a signer or
[another mode](#choose-how-to-sign) before you arm: a click whose signing fails tells your app
nothing, and the mark is no longer armed. Once a field has taken the mark, the tool from before is
active again, so fields take input. For Escape or a cancel button, call
`StampCapability.DisarmAsync`. Fields take only a mark from a library of the `signatures` kind. A
library lives in memory unless you turn on saving with `StampCapability.PersistAsync` before you
create it.

## Choose how to sign

<xref:EmbedPDF.SignatureSignInput> holds what a signing can say:

| Member | What it sets | Left out |
|---|---|---|
| `Mark` | The artwork drawn into the field. A field with no box on any page takes none: with one, the signing fails with `operation-failed`. | The field keeps what it shows. |
| `Signer` | `Name`, `Reason`, `Location` and `ContactInfo`, written into the file as claims nobody checks. | The name is the certificate's common name. |
| `Certify` | The [certification](#certify-a-document) level, 1 to 3. | An ordinary approval signature, unless [the field asks for more](#certify-a-document). |
| `Lock` | The fields this signature [freezes](#lock-fields). | The rest of the field's group, and every filled-in field that anyone may fill. |
| `TimestampAuthority` | This signing's authority, or `SignatureCallAuthority.Without`. | The one in the settings. |
| `ContentsSizeBytes` | The room the file reserves for the signature, from 256 bytes. Stay at 1 MiB or less: the engine takes up to 4 MiB, but from just under 2 MiB the signing [fails after the key was used](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/201). | Worked out from the key and the authority: at least 8 KB, or 16 KB with an authority, rounded up to 4 KB. |

Unsaved changes become part of what is signed, so you don't have to save first. Text that sits only
in a control of yours isn't known to the viewer: set it on the field before you sign, and look at
the status. `SetValueAsync` answers `Rejected` for text the form refuses and keeps the old value,
which is what `SignAsync` would then sign.

The reserved room is written whether the signature fills it or not, at two bytes of file for each
byte of room. You rarely set it for `SignAsync`: a room too small for the key is refused before the
key is asked to sign, and the message names the size to pass.

You can't set the time of signing: it's always the device's clock. The hash is the signer's
`Digest`, and <xref:EmbedPDF.X509CertificateSigner> always uses SHA-256. Only a signing in [two
steps](#the-service-returns-a-finished-signature) takes a `Digest` of its own: `Sha256`, `Sha384`
or `Sha512`.

`SignAsync` returns a <xref:EmbedPDF.SignatureCompletion>: its `Status`, the `Signature`, the
document's `Protection` from now on, and `ValidationInfo` or `ValidationInfoError`, for [the
answers it stored](#keep-a-signature-checkable-for-years).

> [!NOTE]
> A signing can't be undone, and it empties the undo history.

To cancel, use the `CancellationToken` you passed to `SignAsync`. Before the seal it throws
`OperationCanceledException` and signs nothing. It doesn't interrupt your signer, though: the call
ends, and the document takes changes again, only once the key has answered, so close the key's own
prompt too. A seal that has started completes, so after a cancel call `RefreshAsync` and look
whether the field is signed.

### Signature settings

| <xref:EmbedPDF.SignatureConfig> | Default | What it does |
|---|---|---|
| `Mode` | `Sign` | [What placing a mark does](#draw-a-signature-without-a-certificate) |
| `AllowCertify` | `false` | Whether your interface [offers to certify](#certify-a-document) |
| `TimestampAuthority` | none | [Timestamps](#timestamp-signatures) every signature |
| `Revocation` | none | Where signings and `AddValidationInfoAsync` get [the answers they store](#keep-a-signature-checkable-for-years) |
| `DocumentTimestamp` | `false` | Adds a document timestamp over the stored answers. Needs `TimestampAuthority` |
| `ValidationRevocation` | none | Where a [check](forms-and-signatures.md#read-a-verdict) asks for the answers a file lacks |

Until you call <xref:EmbedPDF.PdfViewer.SetTimestampTrust*>, the trust from `SetTrust` also decides
which timestamp authorities count.

### Sign with nothing visible

Leave the field out and the signature shows nowhere: the viewer makes a field of its own that has no
size. That suits a company seal, or a certification you put on a file before you send it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#invisible-seal)]

It takes the `doc.sign` permission, and a `Mark` fails with `operation-failed`, because there's nowhere
to draw it. When you [sign in two steps](#sign-with-a-key-held-elsewhere), `Field` of the
<xref:EmbedPDF.SignaturePrepared> names the field that was made.

A document that others signed or certified before takes such a signature too, except after:

- A lock on `All` fields. Signing fails with `operation-failed`.
- A lock with `Exclude` that doesn't name the new field, `Signature1` or the next free number. The same.
- A certification at level 1, after which nobody may sign: `permission-denied`.

For a seal that has to follow a lock, [create its field](#prepare-a-signature-field) before the first
signature, with a rectangle of zero width and height, and name it in `Exclude`. That takes
`doc.forms.modify`. Give the field a [group](#several-signers-in-order) of its own: `FinishAsync` [can
pick it](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/212) for anyone who may sign it.

### State facts beside the key

A signer can state facts inside the signature, such as an email address or the fingerprint of a record
in your system:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#claims)]

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#sign-with-claims)]

They belong to the signer of that call. For the signer you set on the viewer, pass them as the second
argument of <xref:EmbedPDF.PdfViewer.SetSigner*>. An email address there holds ASCII only, and a text
with half of a surrogate pair is refused with `invalid-input`.

A verdict has what a signature states, also one that another app made:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#read-claims)]

> [!IMPORTANT]
> These are the signer's own words and not verified. The signature proves that the key signed them, and
> nobody checks that they are true. Say so wherever you show them, and never grant anything because of
> them.

### Give each person a key of their own

When nobody has a certificate from a provider, the app can make each person one that signs itself, and
keep it. Take `displayName` from your app's sign-in, and `password` from the system's credential store
rather than from your code:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#personal-signer)]

Pass the result to <xref:EmbedPDF.PdfViewer.SetSigner*>, or to `SignAsync` as its second argument. The
signature proves that the document hasn't changed since. It doesn't prove who signed, because nobody
checked the name. In your app everyone sees `ValidUntrusted`, the person who signed included, and
another PDF reader says something like "validity unknown". The verdict reads `Valid` only in a viewer
that has the certificate among its [trusted
certificates](forms-and-signatures.md#trust-from-your-own-server), so add it there for people who got it
from that person in a way they trust. Send them `signer.Certificate.RawData`, never the file, which
holds the key.

The certificate ends after ten years here, and the sample doesn't renew it: move the old file away
before then, so that the next start makes a new key. Once it has ended, signatures made with the old key
and no trusted timestamp read `ValidUntrusted` again. Someone who loses the file gets a new key too. Each
time, everyone who trusted the old certificate has to add the new one. For signatures that anyone can
check, use a [provider's key](#sign-with-a-key-held-elsewhere).

### What a signing can't do on .NET

Upstream's JavaScript library has two things that these packages have no call for:

- Timestamping something other than the document, or checking such a timestamp later.
- Checking a certificate by itself. The viewer judges one only as part of a signature. Use .NET's
  own `X509Chain` for the rest.

### Certify a document

The first signature in a document can certify it: the signer says which changes may follow.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#certify)]

| `Certify` | What may follow |
|---|---|
| 1 | Nothing, not even another signature or a timestamp. |
| 2 | Filling in the form, signing, and changing the title and other metadata. |
| 3 | The same, and annotations. |

Certifying from code needs the `doc.sign.certify` permission. The `AllowCertify` setting, off by
default, decides what your interface offers: `CanCertifyAsync` answers `false` without it, and with
it `PlaceAsync` in `Sign` mode asks your app first. `SignAsync` certifies either way. Certifying
after another signature fails with `operation-failed`.

> [!WARNING]
> A field in the file can ask for a certification itself. Signing it then certifies at that level,
> although you left `Certify` out, `CanCertifyAsync` is `false` and the person has no
> `doc.sign.certify`. At level 1 nobody can sign after them, and it can't be undone. When
> `SeedValue.Mdp` from `GetSignatureAsync` is 1 or higher, the field asks for it, so read that
> before you sign a file you didn't make.

Level 1 also rules out [validation data](#keep-a-signature-checkable-for-years), so choose level 2
and lock the fields when the signature has to stay checkable. The PDF standard would allow a
timestamp after level 1. The viewer refuses it because Acrobat reports the certification as invalid
once anything follows.

### Lock fields

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#lock)]

`Include` locks the fields you name, `Exclude` every other field, and `All` the whole form. When
you name a lock, only that lock applies. A field that carries a lock of its own from whoever made
the PDF keeps that one, and naming a different one is refused.

> [!IMPORTANT]
> On a second or later signature, a lock must not cover another signature field, signed or not. If it
> does, as `All` always does, the signing succeeds and the earlier signature becomes invalid, with no
> error or warning. Name the ordinary fields with `Include`, or name every other signature field in
> `Exclude`. The lock `FinishAsync` makes by itself is safe.

> [!WARNING]
> A lock also counts for fields added after it. After `All`, nobody can sign the document again. After
> `Exclude`, people can sign only in the fields you named. Anyone else gets `permission-denied`. Both
> refuse a document timestamp too, because it gets a new field of its own: even the one your own
> [settings](#keep-a-signature-checkable-for-years) ask for fails, and `ValidationInfoError` says
> so. You can't take a lock back, so when someone signs or timestamps after you, use `Include` with
> the fields to lock.

With JavaScript on, a locked total also holds the fields it's calculated from: changing one of them
throws `permission-denied` when the total would change. Leave totals out of the lock if a later
signer still fills in their numbers.

A lock can also limit the whole document. Set `Permission` on the
<xref:EmbedPDF.SignatureFieldLock> to 1, 2 or 3, with the same meaning as the levels in
[Certify a document](#certify-a-document). The engine then refuses what that level forbids, although
the signature is an ordinary approval.

> [!IMPORTANT]
> A `Permission` you set counts only on the document's first signature. On a later one the signing
> succeeds and the limit is dropped, with no error. The locked fields still lock. After signing,
> check that `Enforced` from [`GetProtectionAsync`](#what-a-signed-document-refuses) has the level
> you set, `Lta` for 1.

## Finish a signer's part

When people fill in a form and then sign it, the signature has to come last. Install the plugin
with `SignatureMode.Finish`: marks are only drawn in, and one call checks and seals the signer's
part. Here `form` is the document's <xref:EmbedPDF.FormCapability>, `askConsent` shows what the
signer agrees to, and `setBusy` turns off your button and the form's controls while the call runs:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#finish)]

`CanFinishAsync` is `true` while there's a field this person may sign and hasn't. After they
finished, and for someone who only reads, it's `false`, so hide the button then. `FocusAsync`
answers `false`, and moves nothing, for a field that has [no control
attached](forms-and-signatures.md#check-the-form) when the `Stage` plugin isn't installed. Another
part of your app can ask `IsBusyAsync`.

`FinishAsync` picks the first field in document order that the user may sign, unless
`SignatureFinishOptions.Field` names one. It writes today's date into the user's own fields with
the `date-signed` purpose, checks that every required field is filled in and passes the form's
rules, asks the key, checks the form once more, and seals. An empty signature field is always
listed in `Missing`: the user places the mark first. `ValidateValuesAsync` counts a required
signature field as filled in once it holds a mark, and never lists the date of signing, so a
counter built on it is done before anything is signed. A second mark replaces the first, so they
can redo it, and `ClearFieldAsync` takes it out again. With the `History` plugin each of those is
one undo step, until the signing empties the history.

The date is the only value it writes, in the pattern of the field's own format. Names come from
[`PrefillAsync`](forms-and-signatures.md#fill-in-what-you-know) before it, so a name the signer
changed or emptied after that stays that way.

Nothing changes unseen while it runs. Once the document is prepared, and so while the key signs,
any other change throws `conflict` until the signing ends. For a signature field in no group,
`FinishAsync` prepares again when somebody fills in or empties a field just before that, up to
three times in all, and then gives up with `conflict`. That doesn't happen when the field or your
call names a lock.

The seal locks the signer's part. For a field in a [group](#several-signers-in-order) that is the
group's other fields, and every field anyone may fill that holds a value. For a field in no group
it is every field in no group that holds a value, so what is still empty stays open for the next
person. A value is text, a box or button that is on, a chosen option, or an image field's picture.
The lock is in the PDF: other apps that respect signature locks refuse those fields too, and
nobody's scope lifts it.

`SignatureFinishOptions.Lock` chooses something else: `SignatureFinishLock.Fields` with a lock of
yours, or `SignatureFinishLock.Without` for only what a plain `SignAsync` locks. Don't choose `All`
there unless this is the document's only signature: it [makes every earlier signature
invalid](#lock-fields) and shuts out every later signer and timestamp. `Exclude` does both for the
signature fields you don't name.

`SignatureFinishOptions` also takes `Signer`, `Certify`, `TimestampAuthority` and
`ContentsSizeBytes`, which mean what they do in [`SignatureSignInput`](#choose-how-to-sign).
`FinishAsync` works in every `SignatureMode`: the mode only decides what placing a mark does before
it.

`FinishAsync` throws before it writes anything when it can't start: `not-found` with no field left
to sign, `permission-denied` for a field that isn't the user's, and `conflict` for a signed field or
while another finish or a two-step signing is open. A missing signer shows only once the form is
complete, as `invalid-input`. When the result is `Incomplete`, or the key or the authority fails,
nothing is signed, but the date it wrote stays. The next `FinishAsync` writes it again.

> [!TIP]
> Ask for consent before you call it. What the signer agrees to is your app's text, and the viewer
> shows none.

### Finish without a key

To collect drawn signatures without a certificate, set `SignatureMode.Visual`. Call `PrefillAsync`
when the signer starts, which writes their name and the date, and
`FormCapability.ValidateValuesAsync` in place of `FinishAsync` before you save. Set `Required` on
the signature fields: a drawn mark fills a required one, and one that isn't required passes empty.
Nothing is sealed, so nothing shows a later change.

## Several signers in order

Each field can belong to a group, and each person's scope says which groups they fill in and sign.
From the sender to the last check:

1. The sender [designs the form](designing-forms.md#say-who-fills-in-what), with a group for each
   signer, and saves the file.
2. Your server gives the file and a scope to the first signer, who fills in, draws and
   [finishes](#finish-a-signers-part).
3. Your server stores what they saved and hands that to the next signer.
4. After the last one, you [check that everyone signed](#check-that-everyone-signed).

The sender places one signature field for each signer, with that signer's other fields. For
initials, and every other place the signer's mark shows, use [image
fields](forms-and-signatures.md#image-fields): the one signature covers those too.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#signer-fields)]

Putting a field in a group takes `fields:set-group` for it, beside `doc.forms.modify`. Written out,
the sender's scope is:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#sender-scope)]

The sender then saves the file, and each signer opens it with a scope for their own group. The
packages draw no form controls, so the signer can't type anything until [your app draws
them](forms-and-signatures.md#draw-your-own-controls):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#signer-viewer)]

Add `doc.sign` to that scope when each signer's own signature has to [stay checkable for
years](#keep-a-signature-checkable-for-years). It lets them store validation data and a document
timestamp. Beside `fields:sign:group=...` it lets them sign no other field. Without it their signing
succeeds, stores nothing and reports no error, so whoever completes the document calls
`AddValidationInfoAsync`.

The buyer fills in, places a mark and calls `FinishAsync`. A field of the seller's refuses both with
`permission-denied`, so gate your controls on `FormCapability.CanFillAsync` and
<xref:EmbedPDF.SignatureCapability.CanSignAsync*>. `FormCapability.FocusNextAsync` with `Empty`
moves the user to what is left.

The viewer doesn't order the signers. Your server does: store the bytes that `SaveAsync` returned
with `SaveMode.Incremental`, then hand that file and the next person's scope to the next signer.
Each signature covers the ones before it, so signers can't work on copies side by side and be merged
afterwards.

Here is the whole flow in one method, from the sender's `file` to the check. In your app each turn
runs on another person's device, and the check on your server. A turn holds the signer's id, name,
group, key and artwork. `trusted` are the certificates of the issuers you trust, or the signers'
own when those are self-signed. `expected` has the certificate of each group's signer:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#whole-flow)]

> [!IMPORTANT]
> Groups decide who changes a field, not who sees it. Every signer can read every value. When one
> may not see another's answers, send separate documents.

A viewer's scope guards the interface in your app. It doesn't protect a file someone can open
elsewhere. Another PDF app shows the signers' fields as plain form fields without groups, so anyone
can fill in there what no signature has locked yet. It checks the signatures as usual. So [check
who signed](#check-that-everyone-signed) on your server before you pass it on.

### Check that everyone signed

A valid document doesn't mean that everyone signed, or that the right people did. One person can
sign every field, and two certificates can have the same name. With
[trust](forms-and-signatures.md#trust-from-your-own-server) set, check all of this to know who
signed:

- `GetUnsignedFieldsAsync` is empty, and every field you expect has a signature.
- The document verdict's `Summary` and `PersistedSummary` are `Valid`.
- Its `Coverage.Complete` is `true`: nothing was changed after the last signature.
- For each field, `Path[0]` in its verdict is the certificate of the person you expect there.
  Compare the certificate itself, not its name. `Path` is `null` when you don't trust the signer.

> [!IMPORTANT]
> This doesn't tell you what they signed. The first signer can change any page before signing, and
> between two signatures a comment or a new look for a field can cover the text. To prevent that,
> [certify](#certify-a-document) the file yourself at level 2 before you send it, and check for your
> own certificate on that field too. What a field you don't [lock](#lock-fields) shows, and its
> value, can still change.
>
> A withdrawn certificate passes while `Revocation` is `Unknown`. Set
> [`ValidationRevocation`](forms-and-signatures.md#read-a-verdict), and require `Good` with
> `RevocationAnswered` from every signer but yourself. A signer whose certificate names no address
> to ask doesn't pass that unless the file holds an answer. One whose certificate [can't be
> withdrawn](forms-and-signatures.md#read-a-verdict) passes only when another certificate on its path
> has an answer, so there `RevocationAnswered` says nothing about the signer's own.
>
> None of this is complete protection against somebody who tampers with the file on purpose. When
> much depends on it, have another validator check the file too.

## Sign with a key held elsewhere

A certificate that PDF readers trust out of the box usually comes with a key that never leaves the
provider's hardware. The provider signs for you, in one of two ways.

### The service signs a hash

Implement <xref:EmbedPDF.ISignatureSigner>. `SignAsync` runs on the thread pool, so it can wait for
a network or a PIN. `GetCertificateChain`, `Algorithm` and `Digest` run on the viewer's own thread:
have the answers ready.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#remote-signer)]

`Algorithm` is `RsaPkcs1`, `RsaPss` or `Ecdsa`. `message` holds the bytes to sign, not the
document's digest. Hash them with `Digest`, or pass them whole to a device that hashes for itself.
An RSA signature goes back as it is. An ECDSA one goes back as `r || s`, and most services answer
DER, so convert it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#ecdsa-raw)]

`SignAsync` receives no cancellation token. If the user can cancel your prompt, throw
`OperationCanceledException` from the signer, and the signing fails with `operation-cancelled`.
A key in the Windows store or a smart card with a Windows driver needs none of this:
<xref:EmbedPDF.X509CertificateSigner.FromStore*> finds it by its thumbprint.

### The service returns a finished signature

Some services take the document's digest and answer a complete CMS (PKCS #7) signature. Sign in two
steps. Here `signDigest` sends the digest and the name of its algorithm to your service:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#two-steps)]

Between the steps the document is read-only: every change throws `conflict`, and
<xref:EmbedPDF.SignatureCapability.GetPendingAsync*> names what is open. No event says that a
signing was prepared or cancelled, so read it again after your own calls. The prepared signing
lives in this open document. Closing it drops the signing, so the document has to stay open while
the service works.

`PrepareSignatureAsync` can't measure a key it doesn't know. It reserves 8192 bytes, or 16384 with
a timestamp authority. Measure a few of your service's signatures and pass `ContentsSizeBytes` with
a margin, because one that doesn't fit is refused after the service has signed.

The default profile, `ETSI.CAdES.detached`, refuses a CMS that carries a `signing-time` attribute,
and one without `signing-certificate-v2`. If your service can't do that, set `SubFilter` to
`adbe.pkcs7.detached`.

The service learns nothing from the digest. Every signing adds random bytes to the file, so nobody
can confirm a guess at the contents with it.

If the service is your own server, the [first way](#the-service-signs-a-hash) is less work: the server
answers `RSA.SignHash` and the viewer builds the CMS. Build the CMS on the server when it should
choose the certificates too. .NET's `SignedCms` can't do it from a digest, because it hashes the
content itself. In JavaScript, upstream's `@embedpdf/core-signature` can:

```ts
import { buildDetachedCms, webCryptoSigner } from '@embedpdf/core-signature';

const signer = webCryptoSigner({ privateKey, certificateChain }); // DER, the signer's own first

export const signDigest = (digest: Uint8Array) =>
  buildDetachedCms({ digest, hash: 'sha256', profile: 'cades-b', signer });
```

The profile `cades-b` goes with the default `SubFilter`, and `pkcs7` with `adbe.pkcs7.detached`.
`hash` has to match the `Digest` you prepared with, SHA-256 unless you set it. The server sees only
the digest, so it can't tell what it signs: let it sign for signed-in people only.

When `CompleteSignatureAsync` fails, nothing is written and the signing stays open, without a time
limit, until you complete it, cancel it or close the document. If a timestamp authority didn't
answer, you can call it again with the same CMS instead of cancelling as the sample does. A CMS the
engine refused, for a wrong digest, its size or its profile, will be refused again: get a new one
for the same digest, or cancel and prepare again.

With a timestamp authority set, `PrepareSignatureAsync` reserves the room for the timestamp, and
`CompleteSignatureAsync` asks the authority and adds it. If the service puts a timestamp in the CMS
itself, that fails with `invalid-input`, so prepare with `SignatureCallAuthority.Without`.

### Check once more before the key signs

`SignAsync` has no hook between preparing the document and asking the key, and a change can still
land between a check of yours and the call. Sign in two steps when that matters. After
`PrepareSignatureAsync` the document takes no change, so what you read then is what gets signed:
run your check, and call `CancelPendingAsync` if it fails. [`FinishAsync`](#finish-a-signers-part)
does this for the form's own rules.

## Timestamp signatures

The time in a signature is the signer's own clock. A timestamp authority vouches for it, and the
signature can then still be judged after the signer's certificate expires. Set the authority when
you build the viewer. Here `companyRoot` and `authorityRoot` are DER certificates, and
`sessionToken` is what your app signs in to your server with:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#timestamps)]

> [!IMPORTANT]
> An app that ships to users ships everything in `Headers` with it, and anyone can take it out. So
> don't put an authority's API key there. Point `Url` at a route on your own server and keep the
> key on that server. When the viewer itself runs on your server, `Url` can be the authority's own
> address, with the key read from the process's configuration.

The route passes the request (RFC 3161, `application/timestamp-query`) on with the key added, and
returns the authority's bytes and status as they are. When the authority doesn't answer, it answers
504, which the viewer tries again. Let only signed-in people use it, or anyone can spend your
account. `timestampRoute()` from upstream's `@embedpdf/core-signature/server` is one you can
deploy, and it leaves that check to you.

The company that issued your signing certificate usually runs an authority too. It receives only a
hash, never the document. The timestamp of a signature sits inside it, so it adds no revision to
the file, unlike a [document timestamp](#keep-a-signature-checkable-for-years). A timestamp is
never skipped: when the authority doesn't answer, or its token doesn't check out, the signing fails
and nothing is signed. Once trust is set, an authority it doesn't cover fails the signing too.
<xref:EmbedPDF.PdfViewer.SetTimestampTrust*> judges authorities apart from the rest, which you want
when your trust holds more than your own certificates. Give it only certificates that are always at
hand: a trust source that can't answer stops the signing too.

<xref:EmbedPDF.SignatureTimestampAuthority> also takes the `Hash` to stamp with: `Sha256`, the
default, `Sha384` or `Sha512`. `Policy` is the object identifier of the authority's policy to ask for,
as text such as `1.2.3.4.1`. Nothing checks it before the request, and without one the authority
chooses. A token under another policy or over another hash than you asked for fails the signing.

It has a `TimeoutMs` of 10000 by default, and `Retries`, 1 by default. A retry follows only when no
answer came or the service was busy (429 or 5xx). `MaxCmsBytes`, 10240 by default, sizes the room
for the token: raise it if your authority's are larger.
<xref:EmbedPDF.HttpClientSignatureTransport> takes an `HttpClient` of yours for a proxy or client
certificates. An authority is always asked with an RFC 3161 request over the transport, so for one
that isn't reached over HTTP, implement <xref:EmbedPDF.ISignatureTransport> and answer the request
yourself.

## Keep a signature checkable for years

Years from now a certificate's issuer no longer says whether it was withdrawn. So ask now, and keep
the answers in the file; Acrobat calls that "LTV enabled". It takes four settings: a timestamp
authority, trust, a transport, and `SignatureConfig.Revocation`, a
<xref:EmbedPDF.SignatureRevocationRoute> to a route on your server. With them, every signing stores
the answers right after the seal. The signature stands even if that fails:
`SignatureCompletion.ValidationInfoError` says why, and you can try again later:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#long-term)]

Without a field, `AddValidationInfoAsync` covers every signature, and fails if one of them can't be
covered. It collects an answer for each certificate from the signer's to the one you trust, and the
same for the timestamp authority's. It reuses the answers the file has and checks each new one
before it stores any. Each is signed by its issuer, so nobody can forge one. Stored answers can't
be undone, and undoing another change leaves them in the file. `CompleteSignatureAsync`,
`FinishAsync` and a `PlaceAsync` that signs store them as `SignAsync` does.

It needs the `doc.sign` permission: someone who may only sign their own group's fields
signs without it, and whoever completes the document adds the data for everyone.

The viewer never calls a certificate's issuer itself. The route gets a JSON `POST` with `kind`
(`ocsp`, `crl` or `issuer`), the `url` to ask, and for `ocsp` the request in base64 as `body`. It
answers 200 with the bytes the issuer sent, or an error status. `revocationRoute()` from
`@embedpdf/core-signature/server` is one you can deploy, and [upstream's
page](https://www.embedpdf.com/docs/engine/forms/signatures#reach-the-issuers-from-a-browser) lists
its options.

Beside the address, `SignatureRevocationRoute` takes `Headers` for your own sign-in, `TimeoutMs`
(10000 by default), `Retries` (1) and `MaxReplyBytes` (2 MiB). The route learns which certificate
is asked about, and nothing of the document. With one signing certificate the answers are the same
for every document, so keep each in the route for as long as its issuer allows.

A route of your own passes `ocsp` on as a `POST` of the decoded `body` with the content type
`application/ocsp-request`, and `crl` and `issuer` as a `GET`. The `url` comes out of the
certificate in the file, so whoever made the file chose it. The route has to:

- refuse private and local addresses, and check again after every redirect;
- look a host name up once and connect to the address it checked, because the name can lead
  elsewhere the next time;
- limit the size and the time;
- return nothing but OCSP responses, revocation lists and certificates;
- let only signed-in callers in, because it fetches addresses for whoever asks.

This class does all but the last:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/RevocationRoute.cs#revocation-route)]

Keep one for the whole process. In your endpoint, check the caller, read the JSON, and answer 200
with the bytes, or 502 for `null`.

Set `SignatureConfig.DocumentTimestamp` to add a **document timestamp** over the stored answers,
which a strict validator asks for. It uses the same authority, and shows up in `GetSignaturesAsync`
with the kind `Timestamp`, in an invisible signature field named `Timestamp1`, `Timestamp2` and so
on. Leave that kind out of a list of people's signatures. No call makes one by itself: it follows
validation data.

`LongTerm` in the verdict says how far a signature is:

| <xref:EmbedPDF.SignatureLongTermVerdict> | What it is |
|---|---|
| `Enabled` | The file alone holds all it takes to check the signature. |
| `ProvenAt` | The earliest trusted time that covers the signature, or `null`. |
| `DocumentTimestampedAt` | The last document timestamp over it, or `null`. |
| `ExpiresAt` | When the certificate behind the last timestamp expires. Only set while `Enabled` is `true`. |
| `Missing` | What stands in the way: a `Reason`, and the name of the `Certificate` when there is one. |

| `Reason` | What to do |
|---|---|
| `NoTimestamp` | No timestamp covers it. Set the authority before you sign: `AddValidationInfoAsync` refuses a signature without one, so .NET can't add one to it afterwards. Only a document timestamp that follows another signature's validation data covers it too. |
| `Untrusted` | The signer or the timestamp authority doesn't lead to a certificate you trust. Add it to your trust. |
| `NoAnswer` | The file has no answer about this certificate. Call `AddValidationInfoAsync`. If that fails, trying again doesn't help when the certificate names no address, when its issuer doesn't know it or says it's withdrawn, or when its list of withdrawn certificates (CRL) is over 1 MiB, which no setting changes. |
| `Revoked` | The certificate was withdrawn by then. Nothing repairs that. |

Let your code branch on these reasons. `ValidationInfoError` and an exception's `Detail` are text
for a log, though only they say why the last attempt failed. A document timestamp has a `LongTerm`
of its own, about its authority's certificates.

A file is finished when `Enabled` is `true` and `DocumentTimestampedAt` isn't `null`. The signature
doesn't become invalid at `ExpiresAt`, but the proof of when it was made gets weaker. A new document
timestamp before that day keeps it strong, and .NET has no call for that. `AddValidationInfoAsync`
adds one only when it stored new answers or a signature has none, so don't count on it to renew.
Renew on a server with upstream's `@embedpdf/core-signature`, which
[adds a document timestamp by itself](https://www.embedpdf.com/docs/engine/forms/signatures).

Storing is all or nothing: one missing answer stores none. There's also no way to hand over answers
your signing service already gave you, or to read the stored ones back. `Added` only counts them.

## Follow what happens to the signatures

`ObserveEvents` on the document's <xref:EmbedPDF.SignatureCapability> yields a
<xref:EmbedPDF.SignatureEvent>:

| Event | When |
|---|---|
| `Signed` | A field was signed, or a document timestamp was added. |
| `Filled` | A mark was drawn into a signature field, or put in an image field. |
| `Cleared` | `ClearFieldAsync` took a mark out. |
| `Validated` | A check finished. It carries the verdicts and the document's. |
| `ProtectionChanged` | [What the signatures allow](#what-a-signed-document-refuses) changed. |
| `InvalidationPredicted` | An unsaved change would [break this signature](#what-a-signed-document-refuses). |
| `TargetChanged` | `SetTargetAsync` chose the field for the next mark, or a mark that landed cleared it. |
| `SignRequested` | A mark was placed and [your app decides](#draw-a-signature-without-a-certificate). |
| `InspectionRequested` | Your app called `RequestInspectionAsync`. |

Storing validation data has no event of its own, but the check that follows raises `Validated`. An
undo or redo of a mark raises neither `Filled` nor `Cleared`: the form's `FieldUpdated` tells, or a
fresh read. A change of the settings raises nothing, so read `GetSettingsAsync` again after your own.

After `Signed`, read again whatever the signature may have changed: the signatures and their
verdicts, `GetProtectionAsync`, your `Can...Async` checks, because signing can lock fields, and the
undo button, because signing empties the history. `IsBusyAsync` is `true` while a signing, a fill
or a call that stores validation data runs. It has no event, so read it when
<xref:EmbedPDF.PdfViewer.ObserveStateRevisions*> yields.

## What a signed document refuses

<xref:EmbedPDF.SignatureCapability.GetProtectionAsync*> answers two different questions. `Enforced`
is the level the engine holds the document to, from a certification or from a [lock with a
`Permission`](#lock-fields), and `null` without either. `Judged` is what keeps the signatures valid.
Both are names for the numbers you sign with: 1 is `Lta`, 2 is `Fill` and 3 is `Annotate`. At `Lta`
this viewer refuses every change, a timestamp included. `FieldLocks` lists the locks. Here `form` is
the document's <xref:EmbedPDF.FormCapability>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#protection)]

| After | The engine refuses | What breaks a signature without being refused |
|---|---|---|
| An approval signature, with no `Permission` in its lock | `SaveMode.Rewrite` | Most changes beyond filling in, signing and annotating, such as a new field, a bookmark, an attachment or a turned page, and a redaction mark even before it's applied. So does a later signature whose [lock covers another signature field](#lock-fields), and that one isn't announced. |
| A certification, or a lock with a `Permission` that counts | The same, and what its [level](#certify-a-document) forbids | A later signature whose [lock covers another signature field](#lock-fields), at level 2 an [action](actions.md) that hides or shows a field, and at level 3 a redaction mark. |
| A field lock | The same, and writing the locked fields | As for an approval signature. |

A refusal throws `permission-denied`. <xref:EmbedPDF.PdfViewer.AllowsAsync*> already counts what a
certification forbids, so show your page, annotation and design tools only while it answers `true`.
The engine lets the other breaking changes through and raises
`SignatureEvent.InvalidationPredicted`, once for each signature it would break, but not for a lock
on another signature field. This protection can't be turned off on .NET. Show a warning for as long
as the `InvalidationPredicted` of any verdict is `true`. Here `showWarning` shows it in your
interface, or hides it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#warn-before-save)]

With the `History` plugin, the person can take edits back with your app's own undo, one at a time,
and the warning goes away once that helped.

An undo doesn't always repair the signature. It does after a new or changed field or a redaction
mark. After a bookmark, an attachment or a turned page, the saved file can still be invalid although
the change is gone. Close the document without saving then, and open the last saved file again.

Redact before anyone signs. A signed document refuses the save that drops old content, so what you
removed stays in the file: see [Signed documents](redaction.md#signed-documents).

## Permissions

| Permission | What it allows | Ask with |
|---|---|---|
| `doc.sign` | Signing or drawing into any signature field | `CanSignAsync`, `CanFillAsync` |
| `fields:sign:group=...` | The same, for one group's fields | `CanSignAsync`, `CanFinishAsync` |
| `doc.sign.certify` | Certifying, with the `AllowCertify` setting on | `CanCertifyAsync` |
| `doc.sign` | Validation data and document timestamps | `CanAddValidationInfoAsync` |
| `doc.download` | The bytes a signature sealed | `CanReadRevisionAsync` |

`CanSignAsync` and `CanFillAsync` answer for the scope and the locks. They don't say whether a signer
is set, and they stay `true` for a field that is already signed, so look at
<xref:EmbedPDF.SignatureInfo.Signed> too. See
[Permissions](permissions.md) for the scope grammar.

## When signing fails

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#errors)]

| Code | What happened |
|---|---|
| `invalid-input` | No signer, a negative `Certify`, or a `Mark` that isn't a PNG, a JPEG or a one-page PDF. Adding validation data without a revocation route or trust. |
| `permission-denied` | The scope doesn't allow it, or a certification or lock forbids it. |
| `conflict` | A two-step signing is open. For `FinishAsync` and `FillAsync` also a field that is already signed. |
| `not-found` | No such field, or no prepared signing with that id. |
| `operation-cancelled` | Your signer threw `OperationCanceledException`. |
| `operation-failed` | The engine refused the signature or the timestamp, a `Certify`, `Permission` or `ContentsSizeBytes` is too large, `SignAsync` got a field that is already signed or is read-only ([`CanSignAsync` is still `true`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/232) for that one), the authority didn't answer, or the signer threw something else. A `Certify` or a `Permission` of 0 counts as left out, but a `Certify` of 0 still needs `doc.sign.certify`. |

An authority that is down and one that refuses both arrive as `operation-failed`. `Detail` tells
them apart for a log, but it's text and may change, so don't parse it: offer to try again in both
cases. A signer that throws a <xref:EmbedPDF.PdfException> of its own keeps its code.

## Test without a certificate authority

A certificate that signs itself is enough for tests, and .NET makes one:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/SignatureWorkflows.cs#test-signer)]

There's no test timestamp authority, certificate authority or trust list in the package. Implement
<xref:EmbedPDF.ISignatureTransport> to answer with recorded replies, and pass your own certificates
to <xref:EmbedPDF.TrustAnchors>.
