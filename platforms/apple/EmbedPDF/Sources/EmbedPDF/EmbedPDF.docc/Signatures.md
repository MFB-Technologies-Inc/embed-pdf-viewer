# Signatures

Sign a field, save the signed PDF and check its signatures.

A mark is the picture in a box. A digital signature lets you check the bytes it covers.
You can have either without the other.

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
Supply the trusted root and expected signer certificate in DER from your own records.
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
the answer and which signature locked it.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField", slice: "checkInvoice")

If signing throws, refresh and inspect the field before trying again. If saving fails,
keep the document open and retry only `storeSignedCopy` with a new destination. Reopen
the file you successfully wrote and repeat the checks above with the field from the
completion you kept. Move `read` and the reopened-copy check into separate functions
if your app retries after `approve` returns.

Hold the copy for review if a check fails. Check any additional requirements, such as
revocation evidence, before sending it. See <doc:Signatures#Validate-signatures>.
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

> Important: A self-signed certificate proves nothing by itself. Its signatures read as `.validUntrusted` for everyone,
> the signer included, until an app has that very certificate among its trust anchors. For signatures anyone
> can check, use a certificate from an issuer they trust.
>
> This key stays on the device, also when the person moves to a new one. There they need a new key and
> certificate. Signatures already made stay as they are. Keep a self-signed old certificate among your trust anchors, or
> those signatures read as `.validUntrusted` again.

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

The device supplies the claimed signing time. A trusted timestamp can show that the
signature existed by a given time.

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

Every level refuses page changes, new or changed fields and attachments. They refuse applying redactions
too. Choose `2` over
`1` for a document that has to stay checkable for years: `1` also refuses the validation data and
document timestamps that need. The PDF standard would allow both, but Acrobat reports such a certification as invalid once
anything is added. The cost is that fields stay open, so lock the ones that matter.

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

> Warning: `.all` covers signature fields too, and so does `.exclude` for each one you don't name. On a
> document someone has already signed, such a lock makes their signature `.invalid`, although `sign`
> succeeds. Nobody can sign after it either: a signature field it covers throws `permission-denied`, and
> so does one added later. A document timestamp needs a field of its own, so that's refused as well.
> Validation data needs no field and can still be stored. Adding a signature field after such a lock is enough to make the signatures already there `.invalid`.

When several people sign, use `.include` with the fields that matter, for the last signer too. `.exclude` that names every
other signature field keeps those working, but still covers any field added later. A lock the PDF brings
does the same harm, so look at `SignatureInfo.lock` before you sign. Use `.all` only
for a document's one and only signature, with no document timestamp to follow.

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
Start the returned viewer before opening the PDF. After signing, pass the completion
to `reportEvidence` and check the verdicts before describing what the file contains.

@Snippet(path: "EmbedPDF/Snippets/Signatures/TimestampASignature")

Timestamps and revocation answers come over the network, through one transport per viewer that
you set with ``PDFViewer/setSignatureTransport(_:)``. The package ships
``URLSessionSignatureTransport``. Without a transport every request fails with no reply.

The authority and the routes are data. Set them on ``SignatureConfig``, or the authority on one call:

| Member | What it's for |
|---|---|
| `timestampAuthority` | Timestamps each signature you make. |
| `revocation` | Fetches the revocation answers stored in the file right after each signing. |
| `documentTimestamp` | Timestamps the whole document after those answers are stored. Needs `timestampAuthority`. |
| `validationRevocation` | Looks up revocation answers and missing issuer certificates whenever signatures are checked, including when a signed document opens. The answers serve that check only. |

You can use the same `SignatureRevocationRoute` for both settings.
Both need trust anchors. Setting `revocation` alone looks nothing up when
signatures are checked.

`SignatureTimestampAuthority` takes a `url` and optional `headers`. Its `hash` defaults to
`.sha256`. You can choose `.sha384` or `.sha512`. Check that `policy` is the authority's
dotted OID before signing. The viewer doesn't validate that setting before sending
the request. A typo may surface only when the request or its reply fails. Omit it to
let the authority choose. Set `maxCmsBytes` for an expected token larger than the
default 10 KiB sizing allowance.

Both the authority and revocation route default to `timeoutMs` of 10000 per attempt and
`retries` of 1. They retry only after no usable response, including a timeout, or HTTP
429 or 5xx. The route also takes `url` and `headers`. Its `maxReplyBytes` defaults to 2 MiB.

Keep API keys on your server. Authenticate callers, post the request bytes to the authority
as `application/timestamp-query` and return its status and reply unchanged. Return HTTP 504
on timeout so the viewer can retry.

The RFC 3161 query, retries and what a status means stay in the engine. The transport only posts:

- It makes one attempt per call.
- It holds the exchange to the request's `timeoutMs`, from connecting to the last byte.
- It stops reading a 2xx reply past `maxReplyBytes`.
- It answers every status as a reply. A status outside 2xx whose body runs long, breaks off or
  stalls is answered with no body.

An authority is always an address reached this way. For one that isn't, such as a service with an SDK of its own, write a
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

The signature lands first. Check `validationInfoError` even when `sign` returns a result.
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

> Warning: Opening another document in the same reader closes the previous one. Before
> switching or closing, disable new actions and call `await work.wait()`. To cancel,
> use `await work.cancelAndWait()` instead and inspect the original document from an
> uncancelled task. Review the messages and `work.completions`. Save completed
> signatures, marks and stored evidence before closing.

This example offers the action for a valid, trusted signature with a proven time and
incomplete evidence. If the signer isn't trusted, review the trust settings first.
The returned counts and the next verdict tell you what the action achieved.

Pass the snapshot's field reference and its current verdict from the panel. Set `canAdd`
only when `canAddValidationInfo()` and `canDownload(_:)` allow it and `isBusy()` is false.
Refresh those checks on viewer revisions. Pass `nil` for the verdict during a failed or
pending check. Pause edits and trust changes while adding evidence.

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignatureControls", slice: "evidence")

The `added` counts can be zero. Check `documentTimestamp` separately. After an error or
cancellation, validate again from an uncancelled task before retrying. Answers may already be stored.
Inspect `longTerm.enabled`, `missing` and `documentTimestampedAt` in the fresh verdict.
Undo doesn't remove evidence. Save the whole PDF to keep it.
See <doc:SignatureVerdicts> for the missing evidence, the time it proves and when to renew it.

The verdict's `longTerm` says where a signature stands:

| Member | What it is |
|---|---|
| `enabled` | The file holds the required evidence under your trust settings. |
| `provenAt` | The earliest trusted time that covers the signature. |
| `expiresAt` | When the last covering timestamp's certificate expires, and the proof of when gets weaker. |
| `documentTimestampedAt` | The last document timestamp over it. |
| `missing` | What stands in the way: a certificate and a `reason`, as below. |

| `reason` | What it means | What to do |
|---|---|---|
| `.noTimestamp` | No timestamp you trust covers the signature | Set a `timestampAuthority` when you sign, and trust its root |
| `.untrusted` | A certificate doesn't lead to one you trust | Check the issuer against your trust policy |
| `.noAnswer` | The file has no answer about a certificate | Read the error's `detail`: the issuer may not have answered, or have said that it's withdrawn |
| `.revoked` | A certificate was revoked by the proven time | Check the revocation time. A later withdrawal alone doesn't establish this |

An answer can stay missing if the certificate lists no address, the issuer doesn't
recognize it or a fetched revocation list exceeds 1 MiB. Swift exposes no setting for
that limit. Use `detail` for diagnostics. `missing` describes gaps in the file, which
can differ from the reason a request failed.

Check `enabled` and `documentTimestampedAt` separately. Each document timestamp has its
own `longTerm`. Passing `expiresAt` doesn't erase evidence or by itself invalidate the
signature. If trusted time evidence lapses, the default check can fall back to today.
An expired signing certificate can then leave the signature `.validUntrusted`.

A document timestamp shows up as a signature of its own, of kind `.timestamp`, in a field without a
size such as `Timestamp1`. There's no standalone timestamp or renewal call. Repeating
`addValidationInfo` with no new data and the selected signatures already covered adds no
timestamp. Check `longTerm.expiresAt` and arrange renewal separately before that date.
You can't supply your own answers, store a partial batch or enumerate the raw evidence
through this capability.

### Set up a revocation route

Before you expose the route, authenticate callers. The `headers` of
``SignatureRevocationRoute`` can carry the person's token. Allow only HTTP and HTTPS to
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

Use two steps when a service returns a complete detached CMS signature.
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

For the confirmation example below, change `.visual` to `.ask`.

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
the signature carries. Check `catalogCertification` or `protection()?.certification`
to find the document's certification. The widget, its page and its annotation can each
be absent. Match a signature to its verdict by
`verdict.signature.field`, or ask ``SignatureCapability/verdict(_:)``. ``SignatureCapability/signature(_:)`` returns
the facts of one signature field, signed or not. ``SignatureCapability/reveal(_:)`` moves the stage to a field's box, a third
of the way down the view. It does nothing for a field without a box, such as a seal's.

> Warning: Anyone can write a name in the file. Check the verdict before identifying
> the signer. See <doc:SignatureVerdicts>.

`coverage` is `.wholeRevision` for a normal signature. `.partial` and `.malformed` ones don't seal a
version of the file. Reopening, editing and saving incrementally appends a revision
and grows the file. Repeated saves of the same open document build on its base.
Saving a copy doesn't make it the viewer's loaded file. Reopen the saved bytes to
check exactly what you stored. A rewrite drops revision history and is refused on a signed document.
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
opens, after each edit and when the trust changes, and a current check publishes a `.validated` event when it succeeds. Edits in quick
succession share a check scheduled 300 ms after the last edit, while a new trust or `validationRevocation` starts one at once.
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

`summary` is one of four:

| `summary` | What it means |
|---|---|
| `.valid` | The bytes are intact, you trust the signer, and nothing changed that the signature forbids. |
| `.validUntrusted` | The signature is good, and its signer isn't one you trust, or couldn't be checked. |
| `.invalid` | There's proof: changed bytes, a signature that doesn't match, a forbidden change, or a withdrawn certificate. |
| `.indeterminate` | Something couldn't be established. |

For `.validUntrusted`, look at `trust`. `.untrusted` means the signer didn't meet your terms.
`.unknown` means nobody could say, so don't show it as a refusal. The other members answer one
question each:

| Member | What it answers |
|---|---|
| `integrity` | Are the signed bytes unchanged? |
| `cryptography` | Does the signature match its own certificate? `.unsupported` when this version can't tell. |
| `trust`, `trustProblem`, `trustReason` | Does the certificate lead to one you trust, and if not, why? |
| `trustedThrough`, `path` | Which of your sources vouches for it, through which certificates (DER, signer first)? |
| `trustGaps` | Which sources couldn't answer? |
| `modifications` | What changed since, and is it allowed? |
| `revocation`, `revocationAnswered` | Was a certificate withdrawn, and did an answer say so? |
| `timestamp` | When did an authority see it? |
| `longTerm` | Can the file prove it alone? |
| `persistedSummary`, `invalidationPredicted`, `shownSummary` | What will a save do to it? |

Use this formatter only after the panel checks below. Pass it the verdicts whose `signature.kind` is
`.signature`: a document timestamp has a verdict too, and its authority isn't a signer. In a list, call one of kind
`.timestamp` "Timestamp authority: name" with the verdict's `signerName` when `summary` and `persistedSummary` are both
`.valid`, and "Certificate holder: name" otherwise. Its time is `timestamp.stampedAt`.

@Snippet(path: "EmbedPDF/Snippets/Signatures/ReadAVerdict")

### Show them in a panel

Subscribe to `viewer.observeStateRevisions()` before the first read. Refresh signatures
once. Read the snapshot, status, validation flags, working-copy verdicts and document
verdict together initially and on each revision. If a revision arrives during the reads,
discard that display and read again. Cancel observation and clear the panel when either
the viewer or the document changes.

Match rows by `signature.field` and show document timestamps separately. With the stage
plugin, offer “Go to signature” for a widget with a page and a nonempty box. Pass the
field reference to `reveal(_:)`. For a retry, call `validate()` and show any error.

Read <doc:SignatureVerdicts> for the panel's subscriptions, row matching and navigation.
For the headline, apply these checks in order. A broken chain (`chainValid == false`) or a signed field
without a verdict makes the check incomplete. Don't give an all-clear.

| Check | What to show |
|---|---|
| A read failed, `status()` is `.error` or `.forbidden`, or `hasValidationFailed()` is true | Say the check failed or access was denied. Offer a retry when allowed. |
| The snapshot isn't ready, `hasPendingVerdicts()` is true or the document changed during the read | Show “Checking” and read again. |
| ``SignatureCapability/documentVerdict()`` is `nil` | Hide the headline only if a fresh, complete read found no signed fields. Otherwise show “Not checked”. |
| The document's `invalidationPredicted` is true | Warn that saving would invalidate a signature, even if `shownSummary` says `.valid`. |
| Otherwise | Use `shownSummary` and identify the deciding signature with `decidedBy`. |

Apply the failure and pending checks to each row. Hide old verdicts until the new check
succeeds. Check each row's `invalidationPredicted` before its `shownSummary`. When one
signature was already invalid, the document's prediction stays false even if saving
would break another. Name those fields alongside the headline.

### Who signed, and when

`signerName` comes from the certificate. A certificate anybody made for themselves can carry any
name too, so write "Signed by" only when `summary` and `persistedSummary` are both `.valid`. Trust
alone isn't enough: a file changed after signing still holds its trusted certificate. It's the certificate's common
name, or else its organization, and `nil` when it has neither or can't be read.

`signature.signer.name` is what the file claims. When it differs, or `signerName` is `nil`, show it on a line of its
own, as "Name stated in the PDF". Differing is ordinary: a signing service signs with its own certificate, so "Signed by
Acme Ltd" above "Name stated in the PDF: Ada Lovelace" is right, and the verdict vouches only for the first. Before the
first check, show no name or mark the file's the same way.

The first entry of `path` is the signer's certificate. Security reads its name and email addresses:

```swift
if let der = verdict.path?.first, let certificate = SecCertificateCreateWithData(nil, der as CFData) {
  var emails: CFArray?
  SecCertificateCopyEmailAddresses(certificate, &emails)
  print(SecCertificateCopySubjectSummary(certificate) as Any, emails as Any)
}
```

To list the certificates from the signer to the one you trust, go through the whole `path`. A self-signed signer you
trust is in it twice:

```swift
var shown: Set<Data> = []
for der in verdict.path ?? [] where shown.insert(der).inserted {
  guard let certificate = SecCertificateCreateWithData(nil, der as CFData) else { continue }
  print(SecCertificateCopySubjectSummary(certificate) as String? ?? "A certificate without a name")
}
```

iOS has no call for the organization and the country (`SecCertificateCopyValues` is macOS only), so read those with a
parser such as [swift-certificates](https://github.com/apple/swift-certificates). `path` is `nil` unless the signer is
trusted, and nothing else holds the certificate, so you can't show an untrusted signer's.

`signature.signer.signedAt` is the time claimed in the PDF. `timestamp.stampedAt` is an authority's, and
counts when `timestamp.summary` is `.valid`. It places an upper bound on when the signature value existed.
A failed signature timestamp doesn't by itself invalidate the signature. It can change
which time the viewer uses to judge the signer. `timestamp` has its own `trust`,
`trustProblem`, `trustedThrough`, `path`, `revocation`, `authorityName` and `authorityCertificate`, which say why one
doesn't count.

By default the viewer uses the earliest trusted time covering the signature, so a certificate that expired
since can still read `.valid`. That can be the signature's own timestamp, a later document timestamp, or the one in a later
signature when the file holds enough evidence about it. Without such a timestamp it's judged now. A timestamp can't prove its
own age: its authority is judged at the time a later timestamp proves, or else now, so an old one whose authority's
certificate expired needs a later one over it. `validationTime` says which time it
was. Pass `SignatureValidateRequest(validationTime: .now)` to judge everything as of today, or `.timestamp(genTime:)` with an
ISO 8601 time to judge it as of then. Check a revocation answer's validity at the time being judged. A stored
answer past its next update may no longer suffice for a check as of today.

### Revocation

`revocation` is `.good`, `.revoked` or `.unknown`, at the time the signature is judged. `.revoked`
makes an otherwise valid signature `.invalid`. If other checks are inconclusive,
the summary can still be `.indeterminate`. Inspect `revocation` separately.
`.unknown` alone doesn't prevent `.valid`. It means that a certificate has no answer that counts, or that the
signer doesn't lead to one you trust, so there's no issuer to check an answer against. Answers count from inside the
signature, from `addValidationInfo` and from Acrobat. When a signer leads to several certificates you trust, a withdrawal
on any of those paths counts. `revocationReason` says in words which certificate it was, for a log.

Show "not revoked" only when it's `.good` and `revocationAnswered` is `true`. A self-signed
certificate you trust reads `.good` with nobody asked, because nobody issued it.

Some services issue a certificate for one signature, valid for minutes, that nobody can withdraw. Such a certificate
says so itself, with "validity assured, short term", or with `noRevAvail` and no
address to ask. Nobody is asked about it, so it can read
`.good` while `revocationAnswered` is `false`.

By default the answers come from the file. Set `validationRevocation` to ask for the ones it lacks.
A lookup can disclose which certificate you're checking, even on open.

## Decide whom you trust

Trust anchors are your app's own, set with `PDFViewer.setTrust(_:)`, usually as
``TrustAnchors`` built from your organization's root certificate.

> Important: Without anchors, a good signature tops out at `.validUntrusted`. iOS can't list the
> system's root certificates (`SecTrustCopyAnchorCertificates` is macOS only), so the package
> can't validate against the system store.

``TrustAnchors`` vouches for every use under the name in each certificate, unless you pass `uses` or
a `name`. To say more, build a ``SignatureTrustPort``. ``trustedCertificates(_:)`` takes your
certificates, each with what it may vouch for (`uses`), which signers may sign under it, and the
`name` a verdict gives it in `trustedThrough`. Left out, they mean every use, any signer and the certificate's own name.
A certificate that can't be read throws `invalid-input` right there.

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

The issuer's other customers then read `.untrusted`, with `trustProblem` `.outsideLimits`. A renewed seal is a new
certificate, so list the old and the new one while both are in use. Don't list the seal's own issued certificate as an anchor: it reads `.untrusted`, because nobody could say whether it was withdrawn. Only a self-signed one is listed as
it is.

For trust from your server, trusted lists and their refresh rules, see <doc:TrustLists>.

### Trust from your own server

``foreignTrust(_:)`` asks a ``SignatureTrustProvider`` of yours for each check, so the anchors can
come from a list your app fetches:

@Snippet(path: "EmbedPDF/Snippets/Signatures/FetchTrustAnchors")

Set it with `viewer.setTrust(foreignTrust(DirectoryTrust(roots: …)))`. The provider is asked for each
signature and each timestamp, and can be asked again for the same one, with the same `check` number.
Return everything you have, or filter by the request's `use`, `at` and `certificate`. Each anchor's
limits are checked again either way. Don't drop an anchor because it expired: a signature is judged
at its timestamp.

`candidates` in the request holds the other certificates at hand, from the signature, the file and any fetched since.
`atKind` says whether `at` is a trusted timestamp's time or the present. It's never the time the signer claims. With
`.timestamp` you may still answer from a list that has run out when `at` lies before its next update. Add an
`.outOfDate` gap then. A provider that sends `certificate` to a server discloses that certificate. One that fetches the whole set
of anchors, as above, needn't send that certificate. Finding nothing isn't final either: with `validationRevocation` set, a missing issuer is fetched
and arrives in the next request's `candidates`.

The answer has two more lists. `candidates` are certificates between a signer and an anchor that the PDF may lack, and
`restrictions` are limits on certificates that end no path. If you filter, keep the entries that limit a certificate on
the way, not only those a path can end at.

A `SignatureTrustAnchor` can also carry `signers`, `policies` (OIDs the certificates must name) and
`periods`, the times it counted. `policiesOn` says which certificates have to name one of the `policies`:

| `policiesOn` | Who must name the policy |
|---|---|
| `.path`, the default | The signer's certificate and every one between it and the anchor. Those between may say "any policy" (`2.5.29.32.0`) instead |
| `.signer` | The signer's certificate alone |

The anchor's own certificate isn't checked. An empty `policies` list matches nothing, so leave it `nil` for no
limit. A signer who falls short reads `.untrusted`, with `trustProblem` `.outsideLimits`.

### Trusted lists

The EU trusted lists and Adobe's AATL are not read on the device. Read them on your server, with
`@embedpdf/core-trust-lists`. This JavaScript route reads the EU lists of three countries once a day, and answers which
of their services could vouch for one certificate:

```js
import { trustList } from '@embedpdf/core-trust-lists';
import { readEuTrustedLists } from '@embedpdf/core-trust-lists/eu';
import { publisherFetch } from '@embedpdf/core-trust-lists/server';

let snapshot = { version: 1, lists: [], failed: [] };

async function refresh() {
  const next = await readEuTrustedLists({ fetch: publisherFetch(), countries: ['DE', 'EE', 'FR'] });
  if (next.failed.length > 0) console.warn(next.failed);
  // A list that didn't load this time keeps its last good copy, until its own next update.
  const kept = snapshot.lists.filter((old) => !next.lists.some(({ list }) => list === old.list));
  snapshot = { ...next, lists: [...next.lists, ...kept] };
}
await refresh();
setInterval(refresh, 24 * 3600 * 1000);

const bytes = (base64) => new Uint8Array(Buffer.from(base64, 'base64'));

export async function POST(request) {
  const { use, at, atKind, certificate, candidates } = await request.json();
  const { anchors, missing } = await trustList(snapshot).trustAnchors({
    use, at, atKind, check: {},
    certificate: bytes(certificate),
    candidates: candidates.map(bytes),
  });
  return Response.json({
    anchors: anchors.map((anchor) => ({
      ...anchor,
      certificate: Buffer.from(anchor.certificate).toString('base64'),
    })),
    missing,
  });
}
```

In the app, a provider puts each question to it. Set it with
`viewer.setTrust(foreignTrust(ServerListTrust(route: …)))`:

@Snippet(path: "EmbedPDF/Snippets/Signatures/TrustListsFromYourServer")

A signer from a country you don't read gets a gap, so they read `.unknown`. Without `countries` it reads them all, about
33 MB. The same package's `trustListRoute` is no help here: it answers a list's raw XML, for a browser that reads it itself.
Keep the package up to date, because it holds the certificates that may sign the EU's list of lists. The cost of
asking is that your server sees the certificate of every signer checked, and that a signer reads `.unknown` offline.

> Important: The app trusts whatever this route sends. Serve it over HTTPS from an address only you control: whoever can
> change the reply decides whose signatures read as trusted.

`trustedThrough` in a verdict is the `source` you gave the anchor: here `.euTrustedList`, with the country, the provider
and the service. `publisherChecked` is `false` because the device took your server's word for the list. The other
cases are `.app(name:)` for certificates of your own, `.adobeApproved`, `.adobeEu`, `.trustList` and `.other(name:)`.

To check without a connection, send the app the certificates instead, and answer from those. What you send decides
what is trusted:

- Send a granted `CA/QC` service for signatures or seals with `.signatures` and `.certification`,
  and a granted `TSA/QTST` service with `.timestamps`. A service for website certificates vouches
  for neither.
- Send a withdrawn service too, with the `periods` it was granted for. Drop it, and signatures made
  while it was good stop being trusted. Each of its records lasts until the next one starts. A period includes its `from`
  and ends before its `until`, `nil` for no end. Before July 1, 2016 "under supervision", "supervision in cessation" and
  "accredited" count as granted. A history out of order, or one you can't read, is a `.notUnderstood` gap and not an anchor.
- Send every certificate the list gives a service that was reissued. An anchor stands for exactly the one you send.
- Send the list's next update and its issue date with it. Look for a newer list every day, not only when the next update
  is due, since a copy on the device can miss a recent withdrawal. The device trusts what it was
  given until you replace it. A list counts for six months after its issue at most, which the `nextUpdate` from
  `readEuTrustedLists` keeps to.
- When a list can't be read or is out of date, answer with a `SignatureTrustSourceGap` in `missing`,
  not with fewer anchors. A signer then reads `.unknown`, not `.untrusted`. On the server, look at `failed` in what
  `readEuTrustedLists` returns: a list that didn't load looks like one with no services. Report a missing
  national list only for a signer whose issuer is from that country, or for a timestamp whose authority is. The lists write
  Greece as `EL` and the United Kingdom as `UK`, where certificates say `GR` and `GB`. A gap on every request turns every untrusted signer
  into `.unknown`.

``trustedCertificates(_:)`` has no `periods`, so a list with withdrawn services needs a
``SignatureTrustProvider``.

Adobe's files take another function, `readAdobeTrustList` from `@embedpdf/core-trust-lists/adobe`. It returns the
entries in `lists[0].identities`, and a file it refused in `failed`. Let `trustList(snapshot, { lists: ['adobe/approved'] })`
answer from it, as the route above does for the EU's, because it applies the limits of each entry. The answer then also has `candidates` and `restrictions`, and
anchors with `policies` and `policiesOn`. The route above leaves `candidates` and `restrictions` out, and the provider all four. Add them, with
their certificates as base64 again: without them, a signer Adobe limits can read `.trusted`. In the provider, also give an
anchor whose source has the `kind` `adobe-approved` the source `.adobeApproved`.

To answer from the entries yourself instead, send them like this:

- Only an entry marked `root` is an anchor. Put any other in `candidates` and `restrictions`.
- Give each `.signatures` and `.timestamps`, and `.certification` only when it's marked `certifiedDocuments`.
- Copy `certificatePolicies` into `policies`, unless it's empty, with `policiesOn: .signer` when the entry says
  `nonExplicitProcessing` and `.path` otherwise.
- Leave `periods` out, since Adobe gives no history. Join the EU's lists with ``combineTrust(_:)`` if you need it.
- Don't leave out an entry with anything in `notUnderstood`: it has a limit your server can't read, and without the entry a
  signer it rules out can read `.trusted`. When the public key in its certificate is the signer's, or that of a certificate on the
  signer's way up, answer with no anchors and a `.notUnderstood` gap, so the signer reads `.unknown`.

An Adobe file names no next update. It counts for 30 days after Adobe signed it (`issuedAt`), so have your server refuse
an older one.

> Important: Native verdicts carry no qualified status. A `.valid` summary and a trusted signer don't make a signature a
> qualified one in EU law. `qualification` is always `nil`, also on a `timestamp`, because
> no native trust port answers it. Where qualified status matters, check the file on a JavaScript
> server, with `validateSignatures` from `@embedpdf/core-signature` and `euTrustedLists` from
> `@embedpdf/core-trust-lists/eu`, and send the app the answer.

### Why a signer isn't trusted

| `trustProblem` | `trust` | What happened |
|---|---|---|
| `.noneConfigured` | `.unknown` | You set no trust. |
| `.sourceUnavailable` | `.unknown` | Nothing vouches, and a source that might have couldn't answer. |
| `.sourceOutOfDate` | `.unknown` | The same, and every such source is out of date. |
| `.noPath` | `.untrusted` | The certificate doesn't lead to one you trust. |
| `.outsideDates` | `.untrusted` | A certificate was outside its dates when judged. |
| `.outsideLimits` | `.untrusted` | An anchor's `uses`, `signers`, `policies` or `periods` leave it out. |
| `.notForSigning` | `.untrusted` | The certificate is made for something else, such as a web server. |
| `.notForTimestamping` | `.untrusted` | The authority's certificate isn't made for timestamps alone. |
| `.other` | either | Anything else. `trustReason` has it in words, for a log. |

``TrustAnchors`` with no certificates, or `combineTrust` with no ports, counts as no trust set.
`trustedCertificates([])` says no to everyone. A provider that answers with no anchors and
nothing `missing` has said no, so the signer reads `.untrusted` with `.noPath`.

A source that fails never fails the check. The verdict lists it in `trustGaps`, with a `reason` and a
`detail`, and another source can still vouch. Show it as "couldn't ask", since the answer may change once the source works
again:

```swift
for gap in verdict.trustGaps {
  print("couldn't ask \(gap.source): \(gap.reason), \(gap.detail ?? "")")
}
```

| `reason` | What it means |
|---|---|
| `.notLoaded` | It couldn't be fetched, or was left out. |
| `.outOfDate` | It's past its date. |
| `.notAuthentic` | Its publisher's signature doesn't hold. |
| `.notUnderstood` | A format or a restriction that can't be read. An anchor from your provider that isn't a readable certificate ends up here too. |
| `.other` | Anything else. |

To report a whole list as `missing`, name it with `.trustList(name:list:)`, for Germany's with the `list` `eu/DE`.
`trustGaps` hands that back.

## See what changed since a signature

Here `data` holds the saved PDF you want to compare. If a revision read throws, the
example stops there.

@Snippet(path: "EmbedPDF/Snippets/Signatures/ReviewSignedChanges")

``SignatureCapability/analyzeChanges(since:until:)`` takes the signature's index:

| `verdict` | What it means |
|---|---|
| `.unchanged` | Nothing changed. |
| `.permitted` | The signature allows what changed, such as a filled field or another signature. |
| `.forbidden` | It doesn't, such as a rotated page. `primary` is the change that decided it. |
| `.indeterminate` | Part of the file can't be read. |

It always compares from a signature: to the document with your unsaved edits, or to the saved file with
`until: .persisted`. It can't compare two versions of the file with each other. You get the verdict and the one change that decided it,
not a list of everything that changed, and you can't ask how another certification level would judge the same changes.

``SignatureCapability/readRevision(_:)`` returns the file as that signature sealed it, a complete PDF
you can open next to the current one. It needs `doc.download`. It takes a signed field, so a revision
that no signature seals can't be read. Neither can a signature's raw CMS or the digest it covers.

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
Inspect the document and history before trying again. See <doc:UndoAndRedo#Undo-a-step>.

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

`save(mode: .rewrite)` throws `permission-denied` on a signed document, because it would remove every
signature. An incremental save preserves earlier revisions but can still record forbidden changes. There's no setting that turns the protection off.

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
