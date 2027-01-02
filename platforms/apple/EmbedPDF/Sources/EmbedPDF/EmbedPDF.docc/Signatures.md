# Signatures

Sign a field, save the signed PDF and check its signatures.

To check a PDF you received, start at <doc:Signatures#Validate-signatures>. To explain the
result, use <doc:SignatureVerdicts>. To add a handwritten mark without a certificate, start at
<doc:Signatures#Draw-a-signature-without-a-certificate>.

A mark is the picture in a box. A digital signature lets you check the bytes it covers.
You can have either without the other. To sign, you need a private key and a certificate
that ties the matching public key to a name. The viewer reports the result of
checking a signature in a verdict.

The signature plugin needs the form plugin, which needs interaction. ``PDFViewer/signatures(for:)``
gives you a ``SignatureCapability`` over one document. Call ``SignatureCapability/refresh()`` before
you read it. Require a non-`nil` snapshot and `.ready` status. Until the first read lands,
the lists are empty. Refresh before relying on them after a rename, page insertion or
duplication, undo or redo. Treat a missing plugin, a denied or failed read and an
incomplete snapshot as unknown.

For a signer to see existing annotations, include `doc.annotate.read`.
A scope that lists permissions needs `doc.forms.read` beside `doc.sign`, or a `fields:` rule, which brings it along.
Without it `refresh()` throws `permission-denied`, ``SignatureCapability/status()`` is `.forbidden` and the lists stay
empty.

For a document that several people sign in turn, start with <doc:SigningFlow>.

## Sign a field

> Warning: Save the whole PDF after signing. The signed bytes become the new base. A layer
> saved with ``PDFViewer/saveLayer(_:)`` holds only later changes and won't open over the
> original PDF. Keep the document open until you've stored the bytes from
> ``PDFViewer/save(_:mode:)``. Reopen that copy before starting a new layer.
> See <doc:OpeningAndSaving>.

> Important: Signing can leave every answer editable. Before signing, check the field's
> `lock` and choose an explicit lock if the defaults below leave required answers open.
> A permitted edit to an unlocked field needn't invalidate a signature.

This invoice has one text answer, `total` (`125.00`), and one empty signature box, `approval`.
Pause edits until you've checked the saved copy. Saving needs `doc.download`. This
example has no open editors. With live editors, use `FormLayerModel.sign(_:with:)`
or `finish(_:with:)` in `EmbedPDFModels` to commit drafts first. Calling the capability
directly can seal older values.

Import `EmbedPDF` and `Foundation`. Define the save step separately so you can retry it
without signing again. Choose a new file URL for each attempt.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField", slice: "store")

The next five pieces define `approve`. Call it once with the PDF bytes, a PNG mark and your signer.
A trust anchor is a certificate your app accepts as the end of a chain of certificates.
For this example, use the root as the anchor. Supply the root and the expected signer's
certificate from your own records, both in DER (binary certificate format).
Have your app retain the viewer and document in `keepOpen` and the completion in
`keepResult`, even if a later step throws.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField", slice: "startInvoice")

Read the accepted total and select the signature field by name. Use this same check
when you reopen the copy.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField", slice: "readInvoice")

Sign once and lock the total. This example expects a box without a PDF lock or a
certification requirement.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField", slice: "signInvoice")

Check the completion before saving. Evidence collection can fail after signing.
This configuration requests no extra evidence.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField", slice: "saveInvoice")

Reopen the file in the same viewer with the same trust settings. Check who signed,
the answer and which signature locked it. The verdict's `summary` covers the working
copy, and `persistedSummary` covers the loaded bytes. Require both to be `.valid`.
Check that saving won't invalidate the signature and that the first certificate in
the trusted chain (`path`) matches the signer you expected.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField", slice: "checkInvoice")

If signing throws, refresh and inspect the field before trying again. If saving fails,
keep the document open and retry only `storeSignedCopy` with a new destination. Reopen
the file you successfully wrote and repeat the checks above with the field from the
completion you kept. Move `read` and the reopened-copy check into separate functions
if your app retries after `approve` returns.

Hold the copy for review if a check fails. Before sending it, check any additional
requirements, such as evidence that the issuer hasn't withdrawn (revoked) the certificate.
See <doc:Signatures#Validate-signatures>.
When you're done with both documents, call `try await viewer.destroy()`.

The mark fits whole in the field's box. Crop empty margins so it doesn't look small.
Use a PNG, JPEG or one-page PDF. For a multi-page PDF, extract the page with
``PageEditCapability/extract(_:)``. See <doc:Stamps> if a Core Graphics PDF is refused.
Omit the mark to keep the field's appearance. Signing includes unsaved edits already in
the document and clears undo history. Saving can't tell you whether every edit arrived.

``SignatureCapability/sign(_:with:)`` uses the signer you pass, or the viewer's from
``PDFViewer/setSigner(_:)``. That one is asked for its certificates and key only when someone signs, so set it once at the
start, also before the person has unlocked it. ``KeychainSigner`` signs with a `SecKey` and its certificate chain, so a
Keychain or Secure Enclave key stays where it is. Build one from a `SecIdentity` your app imported,
or from a key and its certificates, leaf first. This makes one from a PKCS#12 file:

@Snippet(path: "EmbedPDF/Snippets/Signatures/ImportASigningIdentity")

To give each person a key of their own, make it on the device and leave it in the Keychain:

@Snippet(path: "EmbedPDF/Snippets/Signatures/MakeAPersonsKey")

This example requests a device-only Keychain item. That setting controls migration.
Whether you can export a Keychain key depends on how you made it. A Secure Enclave
private key can't be exported. `KeychainSigner` signs through the key reference.

On macOS this Keychain takes a signed app with the Keychain Sharing capability. Without the entitlement, as in a plain
command-line tool, making the key throws `errSecMissingEntitlement` (-34018).

The certificate is up to you, since the package has no call that makes one. Send the public key (`SecKeyCopyPublicKey`)
to your server, and have your organization's authority issue it. Or build a self-signed one on the device, with a library
such as Apple's [swift-certificates](https://github.com/apple/swift-certificates). Give it a key usage of digital
signature. Store the certificate, and return the same one next time.

> Important: For a self-signed certificate, verify the owner's identity before you trust
> that certificate as an anchor. Without that trust an otherwise valid signature can read
> as `.validUntrusted`. See <doc:SignatureVerdicts#Read-a-verdict>. For signatures others
> can check, use a certificate from an issuer they trust.
>
> This key stays on the device, also when the person moves to a new one. There they need a new key and
> certificate. Signatures already made stay as they are. Keep a self-signed old certificate among your trust anchors, or
> those signatures can read as `.validUntrusted` again.

> Note: ``KeychainSigner`` runs no Keychain query of its own and sets no access control. Any
> prompt at signing time comes from the access control the item already has.

`sign` and `prepareSignature` first try to write the form plugin's pending text.
A rejection stops signing. `FormLayerModel` can restore refused text in a loaded, enabled
editor, so another attempt can throw `invalid-input` again. Use `lastRejection` to find the
`field` and ``FormCapability/focus(_:options:)`` to request focus. If it returns `false`,
help the person find the field. Correct or clear the text and check the accepted value.
Don't rely on Escape or on a draft surviving page unload.

Cancelling the task doesn't dismiss a key prompt or interrupt a running signer.
Dismiss your own prompt and have the signer answer even after cancellation. Wait for the
call to settle. Pending text may already be written and the key may have signed.
Cancellation before the seal stops it. Once sealing starts, cancellation can't undo it.

`sign` and `completeSignature` return a `SignatureCompletion`, and `.signed` from `finish` carries one: the `signature`, the
document's new `version`, its `protection`, and optional `validationInfo` and `validationInfoError`. `validationInfo` counts the certificates and
revocation answers that were `added`, and names the field of a `documentTimestamp` that followed.
Check `status` for `.completed` or a replay (`.alreadyCompleted`), and check
`signature.signed` and the field before reporting success. Inspect both validation members
even after a successful seal. A `finish` result of `.incomplete` needs attention to its missing or invalid fields.

### Options

`SignatureSignInput` takes all but the last two rows, and `SignaturePrepareInput`, for signing in
two steps, takes them all:

| Member | What it is | Left out |
|---|---|---|
| `field` | The signature field. It can't be signed yet, nor read-only: signing one throws `operation-failed`, even if `canSign(_:)` answers `true`. | The engine makes one that shows nowhere, see "Seal a document" |
| `mark` | The picture its box shows. | The box as it is |
| `signer` | `name`, `reason`, `location` and `contactInfo`, written into the file. | The certificate's name. With `SignaturePrepareInput` no name, so pass one |
| `certify` | `1`, `2` or `3`: certify the document. | Not certified, unless the field asks for it |
| `lock` | The fields this signature locks. | The PDF's lock or the default under “Lock fields”. See <doc:SigningFlow> |
| `timestampAuthority` | `.http(authority:)` for this call, or `.without` for no timestamp. | The setting |
| `contentsSizeBytes` | The room reserved for the signature. | Worked out |
| `digest` | `.sha256`, `.sha384` or `.sha512`. `sign` and `finish` use what the signer's `digest()` says, always `.sha256` for `KeychainSigner`. | `.sha256` |
| `subFilter` | `"ETSI.CAdES.detached"` or `"adbe.pkcs7.detached"`. | `"ETSI.CAdES.detached"` |

The device supplies the claimed signing time. A timestamp authority signs a statement
that it saw a hash by a particular time. A trusted timestamp can show that the signature
existed by then.

### Room for the signature

The file reserves room before the key signs. When the certificate gives a size bound,
`sign` measures the chain, claims and a stand-in for the key's longest signature.
Measuring doesn't ask the key to sign. Automatic sizing uses 4 KiB steps with a minimum
of 8 KiB, or 16 KiB with an authority. If the measured signature alone exceeds your
`contentsSizeBytes`, `sign` throws `operation-failed` before signing. Leave room for
the timestamp too.

`prepareSignature` doesn't know who will sign, so it reserves 8 KiB, or 16 KiB with a timestamp authority, unless you say
otherwise. Pass more when your service returns large signatures, with timestamps or a long chain in them. The least
is 256 bytes, and the file grows by two bytes for each one, used or not: 16 KiB of room
adds 32 KiB. To choose a number, measure a few of the service's signatures and add a margin. One that doesn't fit is refused
after the service made it, and perhaps charged for it.

> Warning: Stay at 1 MiB (`1_048_576`) or less. The engine takes up to 4 MiB, but from about 2 MiB signing throws
> `operation-failed` after the key was used
> ([#201](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/201)). The field stays unsigned, so you can try
> again with less, but a signature from a paid service is spent.

## Certify a document

The first signature can certify the document. Set `SignatureConfig(allowCertify: true)`
and the viewer's signer first. This example locks `invoice` and every
field whose fully qualified name starts with `invoice.`, such as `invoice.total`.
Check the names before signing. Assigning a field to a group called `invoice` doesn't
give it that name. Pass the field reference from the refreshed signature snapshot.

@Snippet(path: "EmbedPDF/Snippets/Signatures/CertifyAndLock")

Keep the completion even if the protection differs from what you requested. Check
`signature.signed`, `signature.field` and `protection.fieldLocks`. Match the certification's
`signatureIndex` to `signature.index` and check `protection.certification?.permission`
for level 2. If a check fails, inspect and save the current document separately before
deciding what to do. Don't sign again to repeat a check.

| `certify` | What may still change |
|---|---|
| `1` | Nothing, not even another signature or a timestamp. |
| `2` | Filling in the form, signing, and the title and other metadata. |
| `3` | Filling in the form, signing, comments, and the title and other metadata. |

Certification blocks page edits, form design, attachments and applying redactions.
Choose `2` if you need to add validation data or document timestamps later. Level `1`
blocks both. If the viewer detects either addition, it reports the certification as invalid.
For these additions it follows Acrobat's verdict, although ISO 32000-2 allows them.

Lock the answers that matter. Leave buttons that hide or show fields out of a form you
certify at level `2`. A Hide action can run with fill permission, but saving a change to
the field's visibility flags breaks that certification.

Certifying after someone has signed throws `operation-failed`.
``SignatureCapability/canCertify()`` checks `allowCertify` in ``SignatureConfig`` and the
`doc.sign.certify` permission, but not whether the person may sign or
someone already has. Offer it only while ``SignatureCapability/canSign(_:)`` is `true` for the field and
``SignatureCapability/signatures()`` is empty.

> Important: `allowCertify` guards your interface, not the call. `sign` with a `certify` level
> checks only the permission. To keep a user from certifying, leave `doc.sign.certify` out of the
> viewer's scope. A field in the PDF can still ask for it: when its `seedValue?.mdp` is 1 to 3,
> signing it certifies the document whatever the scope says, so check that before you sign.

## Lock fields

A signature can restrict later edits to fields. `SignatureFieldLock` takes an
`action`: `.include` locks the fields you name, `.exclude` all the others, `.all` every one. A name
covers the fields under it, so `"invoice"` locks `invoice.total`.

Check `SignatureInfo.lock` first. If the PDF supplies a lock, signing applies it alone.
A different `lock` in your call is refused. Otherwise, pass your own lock or let `sign`
choose named fields from the form. It locks the other fields in the signer's group except
signature fields, plus every filled `.anyone` field. Empty `.anyone` fields stay open until
the first default signing after they're filled. With no group and no filled `.anyone`
fields, the default locks nothing. A document timestamp adds no field lock.
Nonempty text, a checked box or radio button, a selected option and a button with an
image count as filled. A signature field with a drawn mark doesn't.
For an ungrouped field, `finish` can supply its own lock on filled fields outside groups.
See <doc:SigningFlow>.

A lock's `permission` can limit the whole document at the same levels as `certify`.
The engine counts the PDF lock of any signed field, including a later signer's.
Other apps that honor PDF locks can read the lock from the file.

Check `canFill(_:)` and `canSign(_:)` again as soon as signing ends. Both return `false`
for a locked signature field. Writing a locked field throws `permission-denied`.
Signing can succeed even if a subsequent read fails. Refresh both the form and
signature capabilities and require `.ready` before relying on the checks or a new
`FormField.lockedBy` value.

> Warning: Before signing, check whether the proposed lock covers another signature
> field. That can break an earlier signature without an `.invalidationPredicted` warning.
> The event covers unsaved edits. Signing installs the signed bytes immediately.

Use `.include` for the answers that matter, even for the last signer. Check a lock
supplied by the PDF too. `.all` covers signature fields, and `.exclude` covers those
you leave off its list. Signing a covered field throws `permission-denied`. A lock can
also cover a new field's name and prevent a seal or document timestamp. Reserve `.all`
for a single signature with no document timestamp to follow. Validation data alone
needs no field. See <doc:SignatureVerdicts#See-what-changed-since-a-signature>.

## Timestamp a signature

For long-term checks, set `timestampAuthority` when each signer signs. The authority receives a
hash of the signature value. Its token goes inside the signature without adding another
PDF revision. You can't add, remove or replace that token through the viewer later.
If you chose the wrong authority, you need a new signing.

Configure trust before signing. A consistent token alone doesn't identify a trusted
authority. ``PDFViewer/setTimestampTrust(_:)`` limits which authorities the viewer accepts
for both signature and document timestamps it requests. Otherwise it uses the viewer's
general trust. Without either, it doesn't require a trusted authority at signing.
Use locally available anchors if your trust provider can be offline.

A revocation answer reports a certificate's status. A lookup can disclose
which certificate you're checking. This example requests answers after
signing. With `validationRevocation`, a lookup can also happen when a
document opens.

As with any private request, keep cookies and credentials separate for each account.
Supply a `SignatureTransport` that accepts only the two configured HTTPS endpoints and refuses
redirects. Implement `post(request:completion:)`. Start the request and return without waiting.
Enforce `timeoutMs` and `maxReplyBytes` as described below. Answer once with
`replied(status:body:)`, `timedOut()`, `tooLarge()` or `failed(message:)`. Keep private request
data out of the failure message.

Start the returned viewer before opening the PDF. After signing, pass the
completion to `reportEvidence` and check the verdicts before describing
what the file contains.

@Snippet(path: "EmbedPDF/Snippets/Signatures/TimestampASignature")

Set one transport per viewer with ``PDFViewer/setSignatureTransport(_:)``
for timestamps and revocation answers. Without a transport every request fails
with no reply.

The authority and the routes are data. Set them on ``SignatureConfig``, or the authority on one call:

| Member | What it's for |
|---|---|
| `timestampAuthority` | Requests a timestamp unless you override the setting for that signature. |
| `revocation` | Requests revocation evidence to store after signing. Check `validationInfo` and `validationInfoError` below. |
| `documentTimestamp` | Requests a document timestamp when new evidence was stored or a selected signature lacks document timestamp coverage. Needs `timestampAuthority`. |
| `validationRevocation` | Can look up revocation answers and missing issuer certificates during validation, including when a signed document opens. The answers serve that check only. |

You can use the same `SignatureRevocationRoute` for both settings.
Both need trust anchors. Setting `revocation` alone looks nothing up when
signatures are checked.

`SignatureTimestampAuthority` takes a `url` and optional `headers`. Its `hash` defaults to
`.sha256`. You can choose `.sha384` or `.sha512`. Check that `policy` is the authority's
dotted object identifier (OID) before signing. The viewer doesn't validate that setting before sending
the request. A typo may surface only when the request or its reply fails. Omit it to
let the authority choose. Set `maxCmsBytes` for an expected token larger than the
default 10 KiB sizing allowance.

Both the authority and revocation route default to `timeoutMs` of 10000 per attempt and
`retries` of 1. They retry only after no usable response, including a timeout, or HTTP
429 or 5xx. The route also takes `url` and `headers`. Its `maxReplyBytes` defaults to 2 MiB.

Keep API keys on your server. Authenticate callers, post the request bytes to the authority
as `application/timestamp-query` and return its status and reply unchanged. Return HTTP 504
on timeout so the viewer can retry.

The engine prepares the RFC 3161 query or the revocation request, decides what
the status means and handles retries. Make one attempt per call to
`post(request:completion:)`.

Check `request.url` against your approved endpoints. Send `request.body` unchanged
in an HTTP POST. Set `Content-Type` to `request.contentType`, then apply
`request.headers` in order, setting each header's `name` to its `value`.
The content type is `application/timestamp-query` for a timestamp and
`application/json` for a revocation request.

- Apply `request.timeoutMs` milliseconds to the whole exchange. Call `timedOut()`
  if the deadline passes without a usable reply.
- Stop reading a 2xx reply past `request.maxReplyBytes` and call `tooLarge()`.
- For a complete reply, call `replied(status:body:)` with the HTTP status and
  response bytes. For a status outside 2xx, keep the status and pass an empty
  body if it exceeds the limit, breaks off or stalls until the deadline.
- Call `failed(message:)` if you refuse the request, the connection fails before
  a reply arrives, or a 2xx reply breaks off before its body is complete.
  For a timeout, call `timedOut()` instead. Keep private data out of the message.

For an authority with its own SDK instead of an HTTP endpoint, write a
transport that answers the RFC 3161 request itself.

> Note: On iOS, a cleartext `http://` authority or route also needs App Transport Security to
> allow it.

### When the authority fails

An RFC 3161 refusal or a token with the wrong hash algorithm, digest, nonce or requested
policy stops signing without a retry. Retrying the timestamp request reuses the signature
value. A new `sign` call can ask the key to sign again, so check the field and the cause
of the failure first.

If the requested signature timestamp fails, `sign` throws `operation-failed` before sealing.
``PDFError`` gives you `detail` for diagnosis. Limit retries and check the address,
credentials, policy and trust settings first. Use `timestampAuthority: .without` only
if you accept a signature without its own timestamp.

## Keep a signature checkable for years

An issuer may stop answering after a certificate expires. Set `revocation` to collect
answers while they're available. Set `documentTimestamp` to cover the stored evidence
with a separate timestamp. It uses the viewer's configured `timestampAuthority`.

The signature lands first. An incremental save appends new answers after the signed
revision, leaving the signed bytes intact. Check the verdict again after reopening the
file. See <doc:Signatures#Certify-a-document> for the level `1` restriction.

Check `validationInfoError` even when `sign` returns a result.
With an error and `validationInfo` together, the answers step completed but the document
timestamp failed. Two `nil` values can mean the step was skipped, for example without
`doc.sign`. `completeSignature` and a `place` that signs follow the same sequence.

To try later, use ``SignatureCapability/addValidationInfo(_:)``. It needs `doc.sign`,
trust anchors and `revocation`. ``SignatureCapability/canAddValidationInfo()`` checks
those three. You also need trusted time evidence for the signature. Pass one signed
field, omit it for all signatures, or call once per field for a subset. If you rely on
a later signature's timestamp, store that signature's evidence first. Only evidence
available in the file can support that use, and the viewer must be able to verify the later
signature, its certificate binding and the revocation evidence for both paths.

An issuer can report certificate status individually through the Online Certificate Status
Protocol (OCSP) or publish a certificate revocation list (CRL).
The viewer checks signed replies for the signer and timestamp authority paths.
An authorized responder can sign an OCSP reply on the issuer's behalf. Before writing,
the viewer checks the proposed evidence again using what a reader would have. An added
issuer can reveal a path showing revocation. If any selected signature lacks the required
evidence, the collection fails with `operation-failed` before storing the batch.

Give each ready reader session its own `SignatureWork(session:)`. It lets only one of the
four controls act at a time and keeps the results when a control disappears.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignatureControls", slice: "session")

Keep `work` with the reader model. Show `SignatureControls(work: work) { … }` alongside
`PDFReaderView`. Inside it, pass the same `work` to the evidence, drawing, confirmation
and undo controls. The list keeps each result visible after its button disappears.
Use a new `SignatureWork` for each open document, even if another viewer uses the same
document ID. The view uses that instance to keep selections separate.
Pause other edits and history commands while `work.running` or `work.needsReview` is true.
Keep cancel and review actions outside the disabled controls. Call either wait method
from a separate task, never from the operation or a callback it needs to finish.

> Warning: Opening another document in the same reader closes the previous one.
> Disable new actions before switching or closing. Call `await work.wait()`.
> To stop an action before it submits a change, call `await work.cancelAndWait()`.
> This example lets a change already submitted finish. Answer any open key prompt.
>
> Check the original document, the messages and `work.completions`. If
> `work.needsReview` is true, keep the document open until you've established
> the outcome of the undo. Call `work.reviewed()` only after that check.
> Save completed signatures, marks and stored evidence before closing.

This example offers the action for a valid, trusted signature with a proven time and
incomplete evidence. If the signer isn't trusted, review the trust settings first.
`addValidationInfo` returns the counts and the new document timestamp's
field, if any. Validate again or wait for `.validated` to read `longTerm`.

Pass the snapshot's field reference and its current verdict from the panel
(<doc:SignatureVerdicts#Show-them-in-a-panel>). Set `canAdd`
only when `canAddValidationInfo()` and `canDownload(_:)` allow it and `isBusy()` is false.
Refresh those checks on viewer revisions. Pass `nil` for the verdict during a failed or
pending check. Pause edits and trust changes while adding evidence.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignatureControls", slice: "evidence")

The `added` counts can be zero. Check `documentTimestamp` separately. After an error or
cancellation, validate again from an uncancelled task before retrying. Answers may already be stored.
Inspect `longTerm.enabled`, `missing` and `documentTimestampedAt` in the fresh verdict.
Undo doesn't remove evidence. Save the whole PDF to keep it.

For the evidence a verdict reports, what can still be missing and when to renew it,
see <doc:SignatureVerdicts#Keep-a-signature-checkable-for-years>.

A document timestamp shows up as a signature of its own, of kind `.timestamp`, in a field without a
size such as `Timestamp1`. There's no standalone timestamp or renewal call. Repeating
`addValidationInfo` with no new data and the selected signatures already covered adds no
timestamp. Check `longTerm.expiresAt` and arrange renewal separately before that date.
You can't supply your own answers, store a partial batch or enumerate the raw evidence
through this capability.

### Set up a revocation route

Before you expose the route, authenticate callers. In the app, check the HTTPS destination
before sending credentials and refuse redirects. The `headers` of
``SignatureRevocationRoute`` can carry the person's token. On the server, allow only HTTP and HTTPS to
public destinations. Use a supported server HTTP client and resolver, connect only to
checked addresses and repeat the checks on redirects. Isolate the route from private
networks if your runtime can't enforce those checks.

When the certificate supplies an address, the app uses your route. The engine posts
JSON containing `kind` (`"ocsp"`, `"crl"` or `"issuer"`), the `url` to ask, and for
`"ocsp"` the request in base64 as `body`. Pass `"ocsp"` on as a POST of the decoded `body`, with the content type
`application/ocsp-request`, and the other two as a GET. Answer `200` with the bytes you got, or an error status.

Limit time and size, and return only OCSP responses, revocation lists and certificates.
If you raise the server's response limit, raise `maxReplyBytes` to match. That doesn't
raise the 1 MiB limit for storing a revocation list.
Your route sees which certificate you're checking. Cache replies only as long as the issuer
allows.

## Sign in two steps

Use two steps when a service returns a complete signature in Cryptographic Message
Syntax (CMS) format. A detached CMS holds the signature separately from the PDF bytes
it covers.
A check before `sign` can miss an intervening edit. For a final review, commit drafts,
prepare the signing and check the values while the document is read-only. Cancel if you
can't verify them. Give this operation exclusive use of the document. Before preparing,
refresh and check that no signing is pending. Keep that exclusive access through recovery.

Send `digest` and `algorithm` from the prepared result. That request needs no PDF bytes.
The service chooses the certificates and any claimed attributes. Have it authorize the
request independently. A digest alone doesn't tell it what it's signing.

There's no separate CMS preflight call. ``SignatureCapability/completeSignature(_:cms:)``
takes `signingId` and the CMS. Keep `expectedVersion` for your records. The viewer passes
it back internally and the engine rejects a mismatch. Completion checks the reserved
size, format, digest algorithm, prepared digest and signature against the certificate.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignInTwoSteps")

While ``SignatureCapability/pending()`` names a signing, writes, `sign` and `finish` give
`conflict`. Saving now omits the pending signature. The signing can wait while the document
stays open. ``SignatureCapability/cancelPending()`` releases it. Closing the document or
quitting discards it.

If the service timestamps the CMS, prepare with `timestampAuthority: .without`.
Requesting another timestamp at completion gives `invalid-input`. Completion rejects a timestamp it finds
invalid for this signature. An uncheckable token can pass. The signing trust check for
a requested timestamp doesn't apply to the service's token. Validate afterwards and
require `timestamp?.summary == .valid` before relying on its time.

### Recover a pending signing

Keep exclusive use of the open document. Wait for the call to finish. After cancellation,
use an uncancelled task for these checks. Stop if a read fails.

1. If a preliminary check stopped you before `prepareSignature`, leave any existing signing alone.
2. If `prepareSignature` throws `operation-cancelled`, the viewer cancels any preparation
   it couldn't deliver. `pending()` can still name it briefly. Check again on viewer revisions.
   If a signing remains, establish who owns it. Don't complete or cancel it
   just because the field matches.
3. If preparation returned a result, keep it. After a service or completion error, including
   cancellation, refresh signatures. Require a complete snapshot and `.ready` status.
   Check the field you passed in, or the prepared result's `field` for a generated one.
   A generated field may exist only in the candidate until sealing. Stop if you can't
   account for the field.
4. Check `signed` before starting over. A cancelled completion may have sealed the field.
   If so, inspect the signature, save the document and validate the copy.
5. Otherwise compare `pending()?.signingId` with the ID you kept. Stop on a different ID.
   If yours still waits, retry with a suitable CMS you kept, obtain one if the service
   returned none, or await `cancelPending()`. Report cleanup errors. Check that `pending()`
   is `nil` before resuming edits.

| Result | What to do |
|---|---|
| `operation-failed` requesting a timestamp | Fix the cause. Retry with the same CMS if the signing still waits. |
| CMS refused before sealing | The signing stays pending. Get a corrected CMS or cancel. |
| CMS too large | Cancel and prepare again. `detail` suggests `contentsSizeBytes` or says the maximum is exceeded. The new digest needs a new signature. |
| `not-found` | This session can't complete that ID. Check the field and `pending()` before deciding whether to retry, cancel or start over. |

The default `ETSI.CAdES.detached` rejects a CMS with a signing-time attribute or without
`signing-certificate-v2`. For a service that requires the PKCS#7 profile, prepare with
`subFilter: "adbe.pkcs7.detached"`.

### A service that signs a hash

A service that returns the bare signature, not a CMS, fits ``SignatureSigner`` instead. The engine
builds the CMS, and you use `sign` and `finish` as with a local key:

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignWithAHashService")

Every call arrives on the viewer's thread, so return at once and finish later. `algorithm()` is `.rsaPkcs1`, `.rsaPss` or
`.ecdsa`, whichever the service signs with. An ECDSA answer is `r` and `s` side by side, not the DER that most services
send. An RSA signature needs no converting:

```swift
completion.finish(signature: try await signHash(Data(SHA256.hash(data: message))))
```

### Facts the key holder states

`name`, `reason` and `location` are written by whoever has the document open. A signature can also hold facts its key
signs, called claimed attributes, such as an email address your server checked. Pass them beside the key:

@Snippet(path: "EmbedPDF/Snippets/Signatures/StateFacts")

Give each kind of fact one dotted OID. For your own, generate a UUID once. Append its unsigned
decimal value to `2.25.` and reuse that OID. The viewer requires no registration.
`SignatureClaimedAttribute.emailAddress(_:)` takes 1 to 255 printable ASCII characters.
Use `text(_:oid:)` for other text and
`bytes(_:oid:)` for data such as a record fingerprint. The helpers reject malformed
OIDs, empty text, empty addresses and empty data with `invalid-input`.

For another type, use `SignatureClaimedAttribute(oid:values:)`. Supply at least one value,
each a single DER element. Invalid encodings or repeated OIDs can stop signing with
`invalid-input` before the key signs. The CMS stores the facts in input order in
`signer-attributes-v2` (ETSI EN 319 122-1 §5.2.6.1). Values within one fact are sorted
in DER set order.

``PDFViewer/setSigner(_:claims:)`` sets facts for the viewer's signer, and setting a signer without any drops them. For facts that change,
write a ``SignatureClaimsProvider``. It's asked once per signing, on the viewer's thread, so have the answer ready.

A verdict lists them in `claimedAttributes`. When they can't be read, the list is empty and `claimedAttributesProblem` says why.
Treat them as public and permanent. Use a fingerprint in place of a private record.

> Warning: These are the signer's own words, and nobody verified them. Anyone with a certificate can state any email
> address, and no `summary` says whether it's true. Say so where you show one. Rely on one only when the
> certificate belongs to someone you know checks it.

They need the default format, `ETSI.CAdES.detached`. When a service returns the finished CMS, it has to state them itself, and
``SignatureCapability/completeSignature(_:cms:)`` takes none.

## Draw a signature without a certificate

Set `SignatureConfig(mode: .visual)` to draw a mark without sealing the document.
With `.forms` in `PDFReaderModel`, a tap on an enabled signature or image box sets the
target. ``SignatureCapability/events`` delivers `.targetChanged`. A signed field can
still be a target. Before asking for a mark, check the field's `family`, refresh and
require `signature(_:)` to return an unsigned field you can fill.

Recheck the document, target and mode after the picker returns. Pass the image or
single-page PDF to ``SignatureCapability/place(_:at:)`` and check the result below.
A successful fill or signing clears its matching target. A request alone doesn't. On dismissal, clear your target with
``SignatureCapability/setTarget(_:)`` and `nil`. Tapping the same target again sends
no new event.

Create the reader with the stamp plugin and visual mode. Create or load the library
in this reader's viewer.

```swift
let reader = PDFReaderModel(
  features: [.all, .forms],
  configure: {
    $0.stamp(StampConfig())
      .signature(SignatureConfig(mode: .visual))
  })
```

The picker below works in `.visual` mode. For the confirmation example,
change `.visual` to `.ask` and use `AskingScreen` in place of the picker.
Once it is listening, arm a saved mark as described in
<doc:Signatures#Keep-a-persons-signatures> and tap an unsigned signature box.

Pass the signature asset ID from `makeMarks` under “Keep a person's signatures” to this
picker. Keep the document, target and mode fixed during placement. Only `.filled` for
that field confirms the drawing. If you get `.signed`, inspect the completion in
`work.completions` and save the document.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignatureControls", slice: "picker")

The form layer writes no "Sign here" in an empty box. To a person who may sign it, it shows the field's `placeholder`,
or else the label of its `purpose`, and VoiceOver reads a button with the field's description or name. Set a
`placeholder` when you create the field, or draw a label over the box in your page overlay (<doc:FormsAndSignatures>).

> Important: An image field takes the picture in any mode, replacing an existing one.
> Ask for a picture separately if you support image fields.

``SignatureMode`` decides what `place` does with a mark in a field:

| Mode | A mark placed in a field |
|---|---|
| `.sign`, the default | Signs with the viewer's signer. Without one it throws ``PDFError/Code/invalidInput`` ("no signer: set one on the viewer first"). With `allowCertify` and nothing signed yet, `.signRequested` arrives instead, so you can offer to certify. |
| `.visual` | Is drawn in, and nothing is sealed. |
| `.finish` | Is drawn in. ``SignatureCapability/finish(_:with:)`` seals it later. |
| `.ask` | Isn't drawn. `.signRequested` arrives, and your app decides. |

With `.ask`, subscribe to `.signRequested` before accepting marks. Keep the requested
field and mark together.
Allow one request at a time and pause other edits until the person answers. This view
uses the form model to commit drafts before signing. Dismissal clears a matching picker
target. If the view disappears before you answer, choose the mark again.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignatureControls", slice: "confirmation")

``SignatureCapability/fill(_:with:)`` draws a mark in whatever the mode, and
``SignatureCapability/clearField(_:)`` takes it out and redraws the box.
Clearing leaves an unrelated PDF appearance alone. Each is one step to undo until the document is signed, and an
undo brings back the mark it took out or replaced. `place` with `.free` puts the mark on a
page as a stamp, and needs the annotation plugin.

A mark is scaled up or down to fit the box, keeps its proportions, and turns with the field. A field without a size has
no box to draw in, and signing it with a `mark` throws `invalid-input`. A field with an empty box signed without a mark
shows nothing on the page. The same picture can share one drawing across
signature marks, stamps and button images.

While a field holds a mark, its box can't be restyled: ``FormCapability/updateWidget(_:_:)`` throws `invalid-input`
until `clearField` takes the mark out. No typed member says that it holds one, but the `fieldsJson` of
``FormCapability/widget(_:)`` has `"hasMark":true`.

`place(_:at:)` says what it did: `.signed(field:result:)`, `.filled(field:)`, `.requested(field:)` when your app decides, or
`.placed(annotation:)` for a stamp. An image field takes the right to fill it in, not `doc.sign`, answers `.filled` in every
mode, and is one step to undo too. Any other push button throws `invalid-input`.

> Important: A drawn mark proves nothing about who made it or whether the document changed since. The
> field still counts as unsigned: it stays in ``SignatureCapability/unsignedFields()`` and
> ``SignatureCapability/validate(_:)-(SignatureValidateRequest)`` has no verdict for it.

Changing only the appearance of an unsigned, unlocked signature field can preserve
earlier approvals and level `2` or `3` certifications. Signing that field later with
the same mark or a new one is a separate change. Check the earlier signatures again
as described in <doc:SignatureVerdicts#See-what-changed-since-a-signature>.

To add a signature field to a document that has none, create one of family `.signature`, as
<doc:BuildingForms> shows.

## Seal a document

A company's seal over a finished document needs no place on a page. Leave out `field`, and the engine makes one in the same
step as the signature:

@Snippet(path: "EmbedPDF/Snippets/Signatures/SealADocument")

Keep the completion. Check `signature.signed`, the protection and both evidence members.
Save with `storeSignedCopy` and validate the reopened file.

The engine tries `Signature1` through `Signature1000` and uses the first name it can
create. If none works, signing fails.
Read `signature.fieldName` from the result. The field has no size and shows nowhere. A timestamp, facts, a `lock` and `certify` work as with a field of
your own. It takes `doc.sign`: the right to sign one group's fields isn't enough. With a `mark` it throws `operation-failed`, since there's nothing to
draw it in. A document certified at level `2` or `3` takes the seal, and one certified at level `1` refuses it. So does one with a signature that locks with `.all`, or with an
`.exclude` that doesn't name the new field.
``SignatureCapability/prepareSignature(_:)`` works without a field too, and its result names the one it made.

If a lock blocks the generated name, the engine's refusal can name the locking
signature field in `detail`. Check `protection()` for locks before retrying.

If you know a seal will follow such a lock, create a signature field of zero width and height before anyone signs, and name
it in the `.exclude`. That takes `doc.forms.modify`.

A seal field that waits is an open signature field like any other. Leave it out of every group, and give the people who
sign before it a `fields:sign` entry for their own group. For anyone who may sign every field, ``SignatureCapability/finish(_:with:)``
without a `field` can pick the seal's field, which nobody can see, and answer `.incomplete`. Pass `field` there. For them
``SignatureCapability/canFinish()`` also stays `true` until the seal is signed.

## Keep a person's signatures

The package has no signature pad and no typed-signature picker: draw those yourself. It does store
what they produce. A stamp library of kind `"signatures"` holds one person's marks:

@Snippet(path: "EmbedPDF/Snippets/Signatures/KeepAPersonsSignature")

Name an asset `initials` for initials. Every other name counts as a signature.
This example uses `signature`. An uploaded picture goes in as `.image(bytes:)`, a PDF
page as `.pdf(bytes:pageIndex:)`. To offer them again, read
``StampCapability`` for `libraries(kinds: ["signatures"])` and the assets of each. The library lives
in memory until you persist it with a ``FileStampLibraryStore``; see <doc:Stamps>.

Use `arm(_:in:targetWidth:)` on `StampCapability` with the asset ID and the open document.
If asset creation fails, check the library before retrying. Earlier additions can remain.

Only an armed asset from a library of kind `"signatures"` goes into a field on a tap.
On an enabled, unsigned signature field the mode decides what happens. On an enabled image
field the mark replaces any picture already there. Both disarm the tool and bring the
previous tool back. A signed or disabled box consumes the tap and leaves the mark armed.

A tap can select an existing annotation instead of placing a stamp. An ordinary
push button isn't an image target. Outside design mode a stamp can land over the button
without running its action. On open page space each tap places another stamp. Call `disarm(in:)` after the first,
or when the person changes their mind.

Use `.ask` or `.finish` to make the signing call yourself and show any error.

## Read the signatures

``SignatureCapability/signatures()`` lists every signed field as a `SignatureInfo`, and
``SignatureCapability/unsignedFields()`` the ones still open. Both follow document field order,
which can differ from signing order. Check the intended field and permission before choosing one.
For a widget, use `FormCapability.field(forWidget:)` first and pass its `fieldRef` to
signature reads that take a `FormFieldRef`. Stop if the field is missing.

`signer` holds the name, reason, location and time the file states.
`kind` distinguishes a signature from a document timestamp. `docMdp` is the permission
the signature carries. `catalogCertification` and `protection()?.certification` describe
the current file. See <doc:TrustLists#Answer-requests-from-the-viewer> for how the
viewer chooses between approval and certification when checking trust.

The widget, its page and its annotation can each be absent. Match a signature to its verdict by
`verdict.signature.field`, or ask ``SignatureCapability/verdict(_:)``. ``SignatureCapability/signature(_:)`` returns
the facts of one signature field, signed or not. ``SignatureCapability/reveal(_:)`` moves the stage to a field's box, a third
of the way down the view. It does nothing for a field without a box, such as a seal's.

> Warning: Anyone can write a name in the file. Check the verdict before identifying
> the signer. See <doc:SignatureVerdicts>.

`coverage` is `.wholeRevision` for a normal signature. `.partial` and `.malformed` ones don't seal a
version of the file. Reopening, editing and saving incrementally appends a revision
and grows the file. Repeated saves of the same open document build on its base.
Saving a copy doesn't make it the viewer's loaded file. Reopen the saved bytes to
check exactly what you stored. A rewrite drops revision history. The viewer refuses it when it
detects a protected signature.
``SignatureCapability/snapshot()`` lists the `revisions`, each with its end and any signature that
seals it, beside the signature fields and the protection. Its `chainValid` is `false` for a file whose structure was
broken or rebuilt.

| Call | What it tells |
|---|---|
| ``SignatureCapability/status()`` | `.idle`, `.loading`, `.ready`, `.forbidden` or `.error`, so an unsigned document isn't mistaken for one that hasn't been read |
| ``SignatureCapability/mode()`` | What placing a mark does now, for the label of a button |
| ``SignatureCapability/target()`` | The field the next mark goes to |
| ``SignatureCapability/isBusy()`` | `true` while signing, filling or storing validation data, for disabling the buttons |
| ``SignatureCapability/settings()`` | The settings, but only whether an authority, a route or a trust is set. ``SignatureCapability/resetSettings()`` goes back to the ones you registered |

## Validate signatures

This example prints diagnostics for one newly opened file. Before accepting a document,
check every expected signed field and its certificate. An empty list won't tell you a
field was deleted. Repeat the check if edits or trust settings change during validation.

Here `data` holds the bytes of a signed PDF, and `rootCertificateDER` is the DER encoding of the
root certificate you trust, such as your organization's:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/ValidateSignatures")

``SignatureCapability/validate(_:)-(SignatureValidateRequest)`` judges every signature and answers a
``SignatureVerdict`` for each. You rarely have to call it: a signed document is checked when it
opens and after each edit. A successful current check publishes a `.validated` event.
Edits in quick succession share a check scheduled 300 ms after the last edit.
Changing trust or `validationRevocation` starts a check immediately if a check is
running, pending or failed, or the viewer already has verdicts.
``SignatureCapability/validate(_:_:)`` runs the same check over all signatures and returns
one verdict. An unsigned or unknown field gives `not-found`.
``SignatureCapability/verdict(_:)`` returns a field's last
verdict, `nil` before the first check.
``SignatureCapability/verdicts()`` is `nil` until the first one.

``SignatureCapability/documentVerdict()`` reads the whole document's verdict from every signature's,
and each `.validated` event carries it too. A trust change marks every verdict pending:
``SignatureCapability/hasPendingVerdicts()`` is `true` until the check under the new trust ends with
a `.validated` event. ``SignatureCapability/hasValidationFailed()`` is `true` when a check failed and
there are no current verdicts; `validate` tries again. If a repeat check fails while the verdicts you
have are still current, they stay and the flag stays `false`.

### Read a verdict

For the four summaries, the checks behind them and how to label a signature,
see <doc:SignatureVerdicts#Read-a-verdict>.

### Show them in a panel

For subscriptions, matching fields to verdicts and clearing outdated results,
see <doc:SignatureVerdicts#Show-them-in-a-panel>.

Read the snapshot, status, validation flags, verdicts and document verdict
together. Discard the results if the document or trust settings change during
the read. Match each signed field to exactly one verdict by `signature.field`,
including document timestamps. Apply the first matching row below.

| Check | What to show |
|---|---|
| A read failed, `status()` is `.error` or `.forbidden`, or `hasValidationFailed()` is true | Say the check failed or access was denied. Offer a retry when allowed. |
| `status()` is `.loading`, `hasPendingVerdicts()` is true, a `validate()` call your app started is still running and the document verdict is `nil`, or the document or trust settings changed during the read | Show “Checking” and read again. |
| The snapshot is missing or the status still isn't `.ready` | Show “Unknown” and retry the read. |
| `chainValid` is false | Show “Unknown”. |
| There are no signed fields, no verdict rows and no document verdict | Show “No signatures”. |
| There are signed fields, no verdict rows and ``SignatureCapability/documentVerdict()`` is `nil` | Show “No result yet”. |
| Verdict rows without a document verdict, a document verdict without rows, or missing, duplicate or unexpected rows | Show “Unknown”. Refresh and check again. |
| The document's `invalidationPredicted` is true | Warn that saving would invalidate a signature, even if `shownSummary` says `.valid`. |
| Otherwise | Use `shownSummary` and identify the deciding signature with `decidedBy`, subject to the evidence checks in <doc:SignatureVerdicts>. |

Apply the failure and pending checks to each row. Hide old verdicts until the new check
succeeds. Check each row's `invalidationPredicted` before its `shownSummary`. When one
signature was already invalid, the document's prediction stays false even if saving
would break another. Name those fields alongside the headline.

### Who signed, and when

For certificate names, claimed attributes and trusted signing times, see
<doc:SignatureVerdicts#Identify-the-signer>.

### Revocation

A `.valid` summary can leave revocation unknown. When withdrawal matters,
require `.good` and `revocationAnswered` for each signer and each timestamp
authority you rely on. A signature's `timestamp` has its own results.
Withhold a valid headline until every row meets your requirements. Show
“Unknown” for missing or outdated evidence and keep explicit failures visible.

Only describe the whole file as covered when the document verdict's
`coverage.complete` is true. A permitted edit can leave unsigned bytes.
See <doc:SignatureVerdicts#Revocation>.

## Decide whom you trust

Trust anchors are your app's own, set with `PDFViewer.setTrust(_:)`, usually as
``TrustAnchors`` built from your organization's root certificate.

> Important: Without anchors, a good signature tops out at `.validUntrusted`. iOS can't list the
> system's root certificates (`SecTrustCopyAnchorCertificates` is macOS only), so the package
> can't validate against the system store.

By default, ``TrustAnchors`` allows signatures, certification and timestamps.
Set `uses` to limit those uses. A `name` changes only the label in
`trustedThrough`.

For separate limits on each certificate, build a ``SignatureTrustPort`` with
``trustedCertificates(_:)``. Each entry can limit `uses` and `signers`.
Omit those limits to allow every use and any signer under that certificate.
Without a `name`, the verdict uses the certificate's own name.
An unreadable certificate passed to `trustedCertificates(_:)` throws
`invalid-input`.

``combineTrust(_:)`` joins ports. `trustedThrough` names the first that vouches, so put your own certificates first. The
other paths still count for revocation.

An anchor needn't be a root. The certificate of an issuer below it works too, and trusts only what that issuer signed. An
issuer among your certificates also fills the link to its root when the PDF leaves it out. The limits of every listed
certificate on a path count, not only the anchor's: a signer under an issuer you list for `.timestamps` alone isn't trusted
through that issuer's root either.

A timestamp authority's own certificate can be listed for `.timestamps`. The timestamp's `path` is then that one
certificate, and its `revocation` can read `.unknown` when the issuer isn't at hand, so prefer to list the issuer.

`uses` keeps a timestamp authority's root from vouching for signers. `.signatures` doesn't cover a
signature that certifies the document: add `.certification` for that. Name `signers` when the anchor
is a public issuer and only your own certificate under it should count:

@Snippet(path: "EmbedPDF/Snippets/Signatures/TrustOneSeal")

With this setup, the issuer's other customers read `.untrusted`, with `trustProblem`
`.outsideLimits`. A renewed seal has a new certificate. List both while both are in use.
An issued seal certificate alone can't establish trust. List its issuer and restrict
`signers` as above. For a self-signed seal, list the seal itself.

### Trust from your own server

Use a ``SignatureTrustProvider`` for a directory or a server that chooses
issuers for each signer.

> Important: Your server's reply decides whom the viewer trusts. Use an
> HTTPS address you control. The trusted-list example sends your server
> the signer's or timestamp authority's certificate and the other certificates
> at hand. Fetching a whole directory can avoid disclosing those certificates.

See <doc:TrustLists#Choose-what-your-server-supplies> for both providers,
their limits and how to report an incomplete answer.

### Trusted lists

Check the EU trusted lists and Adobe's files on your server. Read
<doc:TrustLists#Choose-what-your-server-supplies> before installing the
provider. The EU example sends certificates to your server. Adobe's files
need additional restrictions. For the server route and refresh rules,
see <doc:TrustLists#Refresh-and-store-the-EU-lists-on-your-server>.

> Important: A trusted signer and a `.valid` signature don't establish qualified
> status. Native verdicts leave `qualification` as `nil`. See
> <doc:TrustLists#Check-qualified-status-on-your-server> for the server check.

### Why a signer isn't trusted

For `trustedThrough`, `trustProblem`, missing sources and the reasons a
check can stay unknown, see
<doc:SignatureVerdicts#Why-a-signer-isnt-trusted>.

## See what changed since a signature

To compare a signature with the working copy or saved bytes and open the
revision it sealed, see <doc:SignatureVerdicts#See-what-changed-since-a-signature>.

### Warn before an edit breaks a signature

An approval signature can leave page rotation available even when saving the rotation
would break the signature. With the default check, `summary` is
the working-copy result, `persistedSummary` the result for the loaded bytes. When an edit would break a
signature, `invalidationPredicted` turns `true` and an `.invalidationPredicted` event names the
field. Warn then, and offer undo. Enable history with
`PDFReaderModel(features: [.all, .forms], configure: { $0.history() })`.

Subscribe before editing starts. Use `.invalidationPredicted` for a one-time alert
when a field first faces that risk. For the banner, pass all current
working-copy rows from the panel, including the initial read and each fresh `.validated`
update. Pass `nil` while a check is pending, failed or incomplete. Silence doesn't tell
you it's safe to save. Read `history.canUndo()` on each viewer revision and pass `false`
if the read fails.

Pause edits and other history commands during undo. Subscribe to `history.events`
before calling `undo()`. The call submits the step. Wait for `.undone` or `.undoFailed`
and check how many operations were skipped. This example waits up to five seconds
for confirmation. If the wait ends without an answer, the outcome is unknown.
The undo control calls `work.requireReview()`, which sets `work.needsReview` and blocks
new actions. See <doc:UndoAndRedo#Undo-a-step>.

Start with no other undo in progress. To catch a late answer, have the reader
subscribe separately to `history.events` before submission and keep listening
even if the view disappears. After `await work.wait()`, check for that undo's
result (`redo == false`) and inspect the document and history. A change can
appear before the engine answers. Once you've confirmed the outcome, call
`work.reviewed()` on the same instance. If you can't establish the outcome,
leave the controls disabled. To start over, ask permission to discard unsaved
edits and reopen the last saved copy in a new session.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignatureControls", slice: "warning")

Undo affects the latest edit, which may be a different one. Even turning a page back
can leave a difference. Refresh signatures and check the latest verdicts after undo
and before saving, with editing paused.
If risk remains, offer to reopen the saved file. Ask first because that drops every
unsaved change. Keep a copy of the original before overwriting it.

Check for failure, pending results and predicted invalidation before using
`shownSummary`. It stays `.invalid` for a file that was already broken when it opened,
even when an unsaved edit hides the damage. To judge the saved file alone, pass
`SignatureValidateRequest(until: .persisted)`.

## What signatures forbid

``SignatureCapability/protection()`` returns `nil` before the first read.
Wait for a successful refresh. `enforced` is the strictest level set by certification and
the PDF lock permissions of all signed fields, or `nil` if none set a level.
`judged` is the level used to assess changes, `.annotate` after a plain signature without
such a limit.
`fieldLocks` lists what each signature locked, which the engine refuses too.

| Level | What may still happen |
|---|---|
| `.annotate` | Filling in, signing, comments and metadata. |
| `.fill` | Filling in, signing and metadata. |
| `.lta` | Nothing. |

A call that goes past `enforced` throws `permission-denied`, whatever the user's scope. For all of them
``PDFViewer/allows(_:in:)`` answers `false`. The gap between the two levels is yours to handle: hide
the page tools once something is signed, or warn. To have the edits refused, certify at level `2` or `3` with the
first signature. `certification` then holds the certifying signature's index and its level. It's
`nil` for a document that isn't certified.

`save(mode: .rewrite)` throws `permission-denied` when the viewer detects a protected
signature. A rewrite would invalidate it. An incremental save preserves earlier revisions but can
still record forbidden changes. There's no setting that turns the protection off.

## Events

``SignatureCapability/events`` delivers these. After `.signed`, read again the form's fields, the verdicts, `protection()`
and whatever you enabled from ``PDFViewer/allows(_:in:)``, since a signature can forbid edits that were allowed before.

| Event | When |
|---|---|
| `.signed` | Check `result.signature.kind` before counting a signer. Document timestamps also emit this event. Wait for follow-up work before saving. |
| `.filled`, `.cleared` | A mark was drawn in, also in an image field, or taken out of a signature field. Not for an undo or redo: read the field again on ``HistoryCapability/events``. |
| `.validated` | A check published verdicts. After storing evidence, look for updated `longTerm` values. |
| `.invalidationPredicted` | An unsaved edit would break a signature. |
| `.protectionChanged` | What the signatures allow changed. |
| `.targetChanged` | A tap chose a field for the next mark, or `nil` cleared it. |
| `.signRequested` | Your app decides what to do with a proposed mark. |
| `.inspectionRequested` | Your app called ``SignatureCapability/requestInspection(_:)``. |

The form layer doesn't ask for an inspection when a signed field is tapped. To show a signature's
details on a tap, find the field under the point yourself and call `requestInspection(_:)`, or open
your panel directly.

Change the settings of ``SignatureConfig`` later with
``SignatureCapability/updateSettings(_:)``. In a `SignatureSettingsPatch`, a member you leave out
stays as it is, and `clearRevocation` and its siblings remove one. The settings are the viewer's, so
every open document follows. By default `mode` is `.sign`, `allowCertify` and `documentTimestamp` are `false`, and
`timestampAuthority`, `revocation` and `validationRevocation` are unset.

``SignatureCapability/hasPendingVerdicts()``, ``SignatureCapability/isBusy()`` and ``SignatureCapability/pending()``
change without an event. Read them again on ``PDFViewer/observeStateRevisions()``.

## Permissions

| To | The scope needs | Ask first |
|---|---|---|
| Read and check signatures | `doc.forms.read` | ``FormCapability/canRead()`` |
| Sign, or draw a mark in a field | `doc.sign`, or `fields:sign` for the field | ``SignatureCapability/canSign(_:)``, ``SignatureCapability/canFill(_:)`` |
| Certify | `doc.sign.certify` as well | ``SignatureCapability/canCertify()`` and ``SignatureCapability/canSign(_:)`` |
| Store validation data and add a document timestamp | `doc.sign` | ``SignatureCapability/canAddValidationInfo()`` |
| Read a signed revision | `doc.download` | ``SignatureCapability/canReadRevision()`` |

Without a scope, the PDF's own permissions, certifications and locks still apply.
<doc:Permissions> has the rest.

## When signing fails

| Code | What happened |
|---|---|
| `invalid-input` | No signer is set, the form refuses text still in an editor, the mark isn't a PNG, a JPEG or a one-page PDF, or a setting is missing. |
| `permission-denied` | The scope, a certification or a lock refuses it. |
| `conflict` | A two-step signing waits, another `finish` runs, or the field you fill or clear is signed. |
| `not-found` | There's no such field, nothing left to finish, or the signing already ended. From `FormLayerModel`, also typed text for a field that can't be changed. |
| `operation-failed` | The field is already signed, the room is too small, or the authority or the key failed. |
| `operation-cancelled` | The task was cancelled. |

A signature that doesn't verify against its certificate or the prepared bytes is refused
before sealing with `operation-failed`. Read `detail` and check that the certificate
belongs to the key. For other failures, check the field and pending signing before retrying. <doc:Concepts> explains ``PDFError``.

## Test signing

The package ships no test certificate authority and no test trust lists. Make a self-signed
certificate once with `openssl`, sign with it through ``KeychainSigner``, and pass the same
certificate to ``TrustAnchors``. Check for `.valid` and inspect `revocation` and `revocationAnswered`. For
timestamps, write a ``SignatureTransport`` that answers from `openssl ts`, so tests need no network.
Generate a fresh reply for each new query. It must echo the query's random nonce,
so a recorded token won't do.
There's no call that checks a certificate path by itself: validate a signed file instead.
