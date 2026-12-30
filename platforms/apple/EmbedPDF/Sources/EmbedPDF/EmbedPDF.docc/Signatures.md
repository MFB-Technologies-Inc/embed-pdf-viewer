# Signatures

Sign a document's signature fields, keep the signatures checkable for years, and tell a reader
which ones hold.

A signature seals the PDF as it was at that moment, so a check can show whether anything changed since. It has two
parts: the mark is the picture people see in the box, and the signer is the key that seals the document. Each can be
there without the other.

The signature plugin needs the form plugin, which needs interaction. ``PDFViewer/signatures(for:)``
gives you a ``SignatureCapability`` over one document. Call ``SignatureCapability/refresh()`` before
you read it: until the first read lands, its lists are empty. Call it again before
you rely on them: they miss renamed fields, and fields that arrive with inserted or duplicated pages
or come back with an undo or redo.

A scope that lists permissions needs `doc.forms.read` beside `doc.sign`, or a `fields:` rule, which brings it along.
Without it `refresh()` throws `permission-denied`, ``SignatureCapability/status()`` is `.forbidden` and the lists stay
empty.

For a document that several people sign in turn, start with <doc:SigningFlow>.

## Sign a field

Here `data` holds the bytes of a PDF with an empty signature field, `markBytes` a picture of the
signature, and `privateKey` and `certificates` the signer's key and its chain:

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignAField")

The mark is a PNG, a JPEG or a one-page PDF, fitted whole into the field's box. A PDF you draw with Core
Graphics can be refused; the note in <doc:Stamps> says why and what to do. Leave the mark out and the
box keeps the look it has. A PDF with several pages is refused: open it and take the page out with
``PageEditCapability/extract(_:)``. Unsaved changes become part of what is signed, so you don't save first.
You do save afterwards: the open document becomes the signed file, a new version, and only
``PDFViewer/save(_:mode:)`` hands you its bytes. Signing also empties the document's undo history.

``SignatureCapability/sign(_:with:)`` uses the signer you pass, or the viewer's from
``PDFViewer/setSigner(_:)``. That one is asked for its certificates and key only when someone signs, so set it once at the
start, also before the person has unlocked it. ``KeychainSigner`` signs with a `SecKey` and its certificate chain, so a
Keychain or Secure Enclave key stays where it is. Build one from a `SecIdentity` your app imported,
or from a key and its certificates, leaf first. This makes one from a PKCS#12 file:

@Snippet(path: "EmbedPDF/Snippets/Signatures/ImportASigningIdentity")

To give each person a key of their own, make it on the device and leave it in the Keychain:

@Snippet(path: "EmbedPDF/Snippets/Signatures/MakeAPersonsKey")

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

> Important: The form layer in `EmbedPDFUI` keeps its own drafts, which the form plugin doesn't
> know about. Called directly, `sign` or `finish` seals the value a field held before its editor
> opened. Sign through `FormLayerModel.sign(_:with:)` or `finish(_:with:)` in `EmbedPDFModels`
> instead: each commits the drafts first, and stops before anything is sealed when one doesn't
> land.

`sign` and `prepareSignature` write the form plugin's own pending text before they sign, and refuse
when the form rejects it. Signing through `FormLayerModel` then throws `invalid-input` each time until the person changes the
text. Its `lastRejection` names the `field`, and ``FormCapability/focus(_:options:)`` puts the cursor there.

Cancelling the task stops a signing until the seal starts. The document isn't sealed then, though the key may have
signed already and pending text may be written. A seal that has started lands.

`sign` and `completeSignature` return a `SignatureCompletion`, and `.signed` from `finish` carries one: the `signature`, the
document's new `version`, its `protection`, and `validationInfo` or `validationInfoError`. `validationInfo` counts the certificates and
revocation answers that were `added`, and names the field of a `documentTimestamp` that followed.

### Options

`SignatureSignInput` takes all but the last two rows, and `SignaturePrepareInput`, for signing in
two steps, takes them all:

| Member | What it is | Left out |
|---|---|---|
| `field` | The signature field. It can't be signed yet, nor read-only: signing one throws `operation-failed`, though `canSign(_:)` answers `true`. | The engine makes one that shows nowhere, see "Seal a document" |
| `mark` | The picture its box shows. | The box as it is |
| `signer` | `name`, `reason`, `location` and `contactInfo`, written into the file. | The certificate's name. With `SignaturePrepareInput` no name, so pass one |
| `certify` | `1`, `2` or `3`: certify the document. | Not certified, unless the field asks for it |
| `lock` | The fields this signature locks. | The rest of its group, see <doc:SigningFlow> |
| `timestampAuthority` | `.http(authority:)` for this call, or `.without` for no timestamp. | The setting |
| `contentsSizeBytes` | The room reserved for the signature. | Worked out |
| `digest` | `.sha256`, `.sha384` or `.sha512`. `sign` and `finish` use what the signer's `digest()` says, always `.sha256` for `KeychainSigner`. | `.sha256` |
| `subFilter` | `"ETSI.CAdES.detached"` or `"adbe.pkcs7.detached"`. | `"ETSI.CAdES.detached"` |

You can't set the time of signing. The device's clock writes it, and only a
timestamp proves it.

### Room for the signature

The file reserves room for the signature before the key signs. `sign` measures it from the signer's
certificates and key, in steps of 4 KB: at least 8 KB, or 16 KB with a timestamp authority. When your own
`contentsSizeBytes` can't hold the key's signature, `sign` throws `operation-failed` before the key is used, and the
message names the size to pass.

`prepareSignature` doesn't know who will sign, so it reserves 8 KB, or 16 KB with a timestamp authority, unless you say
otherwise. Pass more when your service returns large signatures, with timestamps or a long chain in them. The least
is 256 bytes, and the file grows by two bytes for each one, used or not: 16 KB of room
adds 32 KB. To choose a number, measure a few of the service's signatures and add a margin. One that doesn't fit is refused
after the service made it, and perhaps charged for it.

> Warning: Stay at 1 MiB (`1_048_576`) or less. The engine takes up to 4 MiB, but from about 2 MiB signing throws
> `operation-failed` after the key was used
> ([#201](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/201)). The field stays unsigned, so you can try
> again with less, but a signature from a paid service is spent.

## Certify a document

The first signature can certify the document, which says what may change afterwards:

@Snippet(path: "EmbedPDF/Snippets/Signatures/CertifyAndLock")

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

A signature can lock fields, so nobody changes what the signer saw. `SignatureFieldLock` takes an
`action`: `.include` locks the fields you name, `.exclude` all the others, `.all` every one. A name
covers the fields under it, so `"invoice"` locks `invoice.total`.

On the document's first signature, its `permission` limits the whole document as `certify` does, with
the same levels. On a later signature it changes nothing the engine enforces.

Writing a locked field throws `permission-denied`, `canFill(_:)` answers `false` for it, and
`FormField.lockedBy` says which signature locked it. A field whose PDF gives it a lock of its own
(`SignatureInfo.lock`) applies that one, and a different `lock` in your call is refused. The lock is written in the PDF, so
other apps that follow signature locks keep the fields read-only too.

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

A timestamp authority vouches that the signature existed by a given time. Without one, a verdict has
only the signer's own clock, and the signature stops being trusted when its certificate expires. The authority gets
only a hash, never the document. The company that issued your signing certificate usually runs one. Its timestamp goes inside the signature, so, unlike a document
timestamp, it adds no version to the file.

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

Both revocation routes need trust anchors. Setting `revocation` alone looks nothing up when
signatures are checked.

`SignatureTimestampAuthority` takes a `url`, and `headers` for an API key. An attempt may take
`timeoutMs` (10000 by default), and `retries` (1) more follow when no answer came, or a 5xx or 429
status. `hash` is `.sha256` unless you choose
`.sha384` or `.sha512`. `policy` is the OID of the policy you want the authority to use, its own choice by default, and a
timestamp under another one is refused. `maxCmsBytes` reserves room for a token over 10 KB.
A `SignatureRevocationRoute` takes `url`, `headers`, `timeoutMs` and `retries` with the same defaults, and `maxReplyBytes`
(2 MiB).
A key in `headers` ships inside your app, and `URLSession` sends it along when the authority redirects
to another host. An `Authorization` header is the exception: any redirect drops it, so the authority may answer
as if you sent no key. Prefer a route of your own that adds it. On a JavaScript server that's
`timestampRoute({ url, headers })` from upstream's `@embedpdf/core-signature/server`. In another language, post the
bytes on as `application/timestamp-query`, and pass the reply back unchanged, with its status. Answer `504` when the
authority doesn't, so the engine tries again. Neither checks who is calling, and anyone who finds the route can use it,
so check that first.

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

``PDFViewer/setTimestampTrust(_:)`` sets apart which timestamp authorities may timestamp what this
viewer seals. Without it the signing trust decides. Set it when your trust holds more than your own
certificates, so a list's authorities don't stamp your seals. Give it certificates your app carries, not a list it
has to fetch: when the trust can't answer, the signing fails just as when it says no.

### When the authority fails

Nothing is signed without the timestamp you asked for. `sign` throws `operation-failed` when the
authority doesn't answer, refuses, or isn't one you trust, and the field stays unsigned. The code is
the same for all three and ``PDFError`` carries no machine-readable reason, so show `detail` and let
the person try again. Without `setTrust(_:)` or ``PDFViewer/setTimestampTrust(_:)`` any authority is accepted, and
its timestamp then reads as untrusted. To sign without a timestamp, call again with `timestampAuthority: .without`.

## Keep a signature checkable for years

A certificate's issuer won't answer questions about it forever. With `revocation` set, each signing
asks now and stores the answers in the file. With `documentTimestamp` too, a timestamp then covers
the answers, which is the strongest form a signed PDF has.

The signature lands first. When an answer is missing, `sign` still returns, with
`validationInfoError` in its result, and ``SignatureCapability/addValidationInfo(_:)`` tries again
later. It's all or nothing: one missing answer stores none. When only the document timestamp failed, the answers are
stored, and `validationInfo` is set beside the error. When this person may not store answers, or `certify: 1` rules
them out, nothing is asked and nothing is reported: `validationInfo` and `validationInfoError` are both `nil`.

`addValidationInfo` needs `doc.sign`, trust anchors, the
`revocation` setting, and a timestamp you trust on the signature.
``SignatureCapability/canAddValidationInfo()`` checks the first three. Pass `addValidationInfo` one field, or
nothing for every signature, which fails when one of them can't be covered. It covers each certificate from
the signer to the one you trust, and the same for the timestamp's authority. It uses the answers the file
holds and checks each new one before it stores any. The data goes after the signature, in the next save. It
can't be undone, and undoing another edit leaves it there. `completeSignature`, and a `place` that signs,
store the data as `sign` does.

The verdict's `longTerm` says where a signature stands:

| Member | What it is |
|---|---|
| `enabled` | The file alone holds all it takes to check the signature, at a time you trust. |
| `provenAt` | The earliest trusted time that covers the signature. |
| `expiresAt` | When the last covering timestamp's certificate expires, and the proof of when gets weaker. |
| `documentTimestampedAt` | The last document timestamp over it. |
| `missing` | What stands in the way: a certificate and a `reason`, as below. |

| `reason` | What it means | What to do |
|---|---|---|
| `.noTimestamp` | No timestamp you trust covers the signature | Set a `timestampAuthority` when you sign, and trust its root |
| `.untrusted` | A certificate doesn't lead to one you trust | Add its root to your trust anchors |
| `.noAnswer` | The file has no answer about a certificate | Read the error's `detail`: the issuer may not have answered, or have said that it's withdrawn |
| `.revoked` | A certificate was withdrawn | Nothing |

`addValidationInfo` fails for the same reasons, and then stores nothing. An answer can stay missing for good: the
certificate names no address, its issuer doesn't know it, or its revocation list is over 1 MiB, a limit you can't
change. Whether an address didn't answer or the answer was bad, and which address it was, is only in the error's
`detail`, as text for a log. To tell people what the file still lacks, validate
and read `missing`. It doesn't say why the call failed: a certificate that was withdrawn a moment ago is named only in
`detail`.

@Snippet(path: "EmbedPDF/Snippets/Signatures/AddVerificationInformation")

A file is finished when `enabled` is `true` and `documentTimestampedAt` isn't `nil`. Acrobat asks only for the first.
Validators that follow the European standard ask for both. A document timestamp's verdict has a `longTerm` of its own,
about its authority's certificates.

A document timestamp shows up as a signature of its own, of kind `.timestamp`, in a field without a
size such as `Timestamp1`. There's no call that adds one alone: it only follows validation data that
no timestamp covers yet. So Swift can't renew a finished file before `expiresAt`, and a repeated
`addValidationInfo` adds nothing. Renew on your server, with upstream's `@embedpdf/core-signature`.

Three related calls of the web version don't exist here either. You can't pass in answers a signing service gave
you, or store only some of them. You can't read the certificates and answers a file holds, only what `longTerm` says about them.
And you can't timestamp anything but a signature or the document, or check such a timestamp later.

A certificate names its issuer's address, which your app doesn't call directly. The engine posts
JSON to your route instead: `kind` (`"ocsp"`, `"crl"` or `"issuer"`), the `url` to ask, and for
`"ocsp"` the request in base64 as `body`. Pass `"ocsp"` on as a POST of the decoded `body`, with the content type
`application/ocsp-request`, and the other two as a GET. Answer `200` with the bytes you got, or an error status.
The addresses come out of a file someone sent you, so refuse private and local ones, after every redirect too. A name
can lead to a public address when you check it and a private one when you call it, so connect to the address you
checked. Limit size and time, and pass back only OCSP responses, revocation lists and certificates. On a JavaScript
server, `revocationRoute()` from `@embedpdf/core-signature/server` does all of this. Its options are `maxBytes` (2 MiB),
`timeoutMs` (10000), `cache`, `lookup` and `fetch`, and `pinnedFetch` and
`forbiddenAddress` beside it help with a route of your own. Who may call the route is yours to check:
the `headers` of ``SignatureRevocationRoute`` can carry the person's token.

The route learns which certificate is asked about, and nothing about the document. Everyone who signs with one certificate
asks the same question, so keep each answer until the time its issuer gives. `revocationRoute()` keeps one in memory for as long as the
issuer's HTTP headers allow, at most 7 days, unless you pass `cache: false`.

## Sign in two steps

A certificate that Acrobat trusts by itself comes with a key that has to stay in the provider's hardware, so the provider
signs. It learns nothing about the document from the digest: every signing adds 16 random bytes to the file, so it can't
even confirm a guess.

When a service holds the key and returns a finished signature, prepare the document, send the digest
out, and complete it with the CMS that comes back:

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignInTwoSteps")

Between the two calls the document is read-only: a write, `sign` and `finish` all throw `conflict`.
You can still save it, and get the unsigned file. ``SignatureCapability/pending()`` returns the
signing that waits. It waits without a time limit, but only while the document stays open.
``SignatureCapability/cancelPending()`` gives it up, and so does closing the document or quitting the app.

A `timestampAuthority` is asked when you call `completeSignature`, which adds the timestamp to your CMS. If the service
timestamps its signatures itself, prepare with `timestampAuthority: .without`, or the CMS is refused with `invalid-input`.

| ``SignatureCapability/completeSignature(_:cms:)`` throws | What to do |
|---|---|
| `operation-failed`, the timestamp authority failed | The signing still waits. Call again with the same CMS. |
| `operation-failed`, the CMS is refused | The same CMS is refused again. Get another, or cancel. |
| `not-found` | The signing was completed or cancelled. |

The default format, `ETSI.CAdES.detached`, refuses a CMS that carries the signing-time attribute
or lacks `signing-certificate-v2`. For a service that always sends one like that, pass `subFilter: "adbe.pkcs7.detached"`.

When your own server holds the key, it can build the CMS from the digest you send. On a JavaScript server,
`buildDetachedCms({ digest, hash: 'sha256', profile: 'cades-b', signer })` from upstream's
`@embedpdf/core-signature` returns one that fits the default format. `digest` is the one you prepared, and `hash` has to be what
`prepared.algorithm` names. Use the `pkcs7` profile for
`adbe.pkcs7.detached`. Have the server decide for itself what it signs: a digest says nothing about the document.

This is also how to run a last check before the key signs. `sign` has no hook for one, so prepare,
read what you need from the document, then complete or cancel.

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

`SignatureClaimedAttribute.emailAddress(_:)` takes ASCII only, and `SignatureClaimedAttribute.bytes(_:oid:)` states bytes, such as
the fingerprint of a record. Each kind needs an OID of its own, once per signature. A fact that can't be written throws `invalid-input` before the
key is asked. ``PDFViewer/setSigner(_:claims:)`` sets facts for the viewer's signer, and setting a signer without any drops them. For facts that change,
write a ``SignatureClaimsProvider``. It's asked once per signing, on the viewer's thread, so have the answer ready.

A verdict lists them in `claimedAttributes`. When they can't be read, the list is empty and `claimedAttributesProblem` says why.
Everyone who has the PDF can read them and nobody can take them out, so state a record's fingerprint and not the record.

> Warning: These are the signer's own words, and nobody verified them. Anyone with a certificate can state any email
> address, and no `summary` says whether it's true. Say so where you show one. Rely on one only when the
> certificate belongs to someone you know checks it.

They need the default format, `ETSI.CAdES.detached`. When a service returns the finished CMS, it has to state them itself, and
``SignatureCapability/completeSignature(_:cms:)`` takes none. On a JavaScript server, `buildDetachedCms()` in upstream's
`@embedpdf/core-signature` 3.10.0 or later takes them from the signer's `claimedAttributes`.

## Draw a signature without a certificate

To put a picture of a signature in a field and seal nothing, set the mode to `.visual`:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/DrawAVisualSignature")

`mark` is the bytes of a PDF or an image. In a `PDFReaderModel` reader with `.forms`, a tap on a
signature box makes that field the target, and ``SignatureCapability/events`` delivers
`.targetChanged` with it. Ask for the mark then, and pass it to
``SignatureCapability/place(_:at:)``. Placing it clears the target, which arrives as `.targetChanged`
with `nil`. When the user cancels instead, call ``SignatureCapability/setTarget(_:)`` with `nil`
yourself: a tap on the box that's already the target reports nothing.

The form layer writes no "Sign here" in an empty box. To a person who may sign it, it shows the field's `placeholder`,
or else the label of its `purpose`, and VoiceOver reads a button with the field's description or name. Set a
`placeholder` when you create the field, or draw a label over the box in your page overlay (<doc:FormsAndSignatures>).

> Important: A tap on an image field makes it the target too, and `place` puts the mark in as its
> picture whatever the mode. That's why the snippet reads the field's `family` before it asks, and
> passes over anything but a signature field. To fill image fields as well, ask for a picture there.

``SignatureMode`` decides what `place` does with a mark in a field:

| Mode | A mark placed in a field |
|---|---|
| `.sign`, the default | Signs with the viewer's signer. Without one it throws ``PDFError/Code/invalidInput`` ("no signer: set one on the viewer first"). With `allowCertify` and nothing signed yet, `.signRequested` arrives instead, so you can offer to certify. |
| `.visual` | Is drawn in, and nothing is sealed. |
| `.finish` | Is drawn in. ``SignatureCapability/finish(_:with:)`` seals it later. |
| `.ask` | Isn't drawn. `.signRequested` arrives, and your app decides. |

With `.ask` you can show a dialog of your own first, then sign with the mark or only draw it in:

@Snippet(path: "EmbedPDF/Snippets/Signatures/AskBeforeSigning")

``SignatureCapability/fill(_:with:)`` draws a mark in whatever the mode, and
``SignatureCapability/clearField(_:)`` takes it out again. Each is one step to undo until the document is signed, and an
undo brings back the mark it took out or replaced. `place` with `.free` puts the mark on a
page as a stamp, and needs the annotation plugin.

A mark is scaled up or down to fit the box, keeps its proportions, and turns with the field. A field without a size has
no box to draw in, and signing it with a `mark` throws `invalid-input`. A field with an empty box signed without a mark
shows nothing on the page. The same picture in several fields is stored once in the file.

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

The field has no size, so it shows nowhere, and the result has its name. A timestamp, facts, a `lock` and `certify` work as with a field of
your own. It takes `doc.sign`: the right to sign one group's fields isn't enough. With a `mark` it throws `operation-failed`, since there's nothing to
draw it in. A document certified at level `2` or `3` takes the seal, and one certified at level `1` refuses it. So does one with a signature that locks with `.all`, or with an
`.exclude` that doesn't name the new field.
``SignatureCapability/prepareSignature(_:)`` works without a field too, and its result names the one it made.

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

An asset named `initials` counts as initials, and any other name as a signature. An uploaded picture
goes in as `.image(bytes:)`, a PDF page as `.pdf(bytes:pageIndex:)`. To offer them again, read
``StampCapability`` for `libraries(kinds: ["signatures"])` and the assets of each. The library lives
in memory until you persist it with a ``FileStampLibraryStore``; see <doc:Stamps>.

An armed mark follows the person's next tap. On an empty signature or image field they may fill, it
goes in as the mode says and is disarmed. The tool from before comes back, so the form takes input again. On a signed field, or one that isn't theirs, nothing
happens and it stays armed. Anywhere else on a page it becomes a stamp, and it stays armed there too, so
every further tap adds one. Call `disarm(in:)` after the first, or when they change their mind.

> Important: In `.sign` mode your app isn't told when such a tap fails to sign, for instance because the key or the
> timestamp authority failed. The mark is put away and nothing arrives
> ([#167](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/167)). Use `.ask` or `.finish`, so that your
> own code makes the call and can show the error.

## Read the signatures

``SignatureCapability/signatures()`` lists every signed field as a `SignatureInfo`, and
``SignatureCapability/unsignedFields()`` the ones still open. `signer` holds the name, reason,
location and time the file states. `kind` tells a signature from a document timestamp, `docMdp` is the level of one that
certifies, and `widget` has its `page` and `annotation`. There's no verdict in it: match the two by
`verdict.signature.field`, or ask ``SignatureCapability/verdict(_:)``. ``SignatureCapability/signature(_:)`` returns
the facts of one signature field, signed or not. ``SignatureCapability/reveal(_:)`` moves the stage to a field's box, a third
of the way down the view. It does nothing for a field without a box, such as a seal's.

> Warning: Those details are claims. Nobody checks them, and anyone can write any name there. Show the
> verdict's name instead, as "Who signed, and when" describes.

`coverage` is `.wholeRevision` for a normal signature. `.partial` and `.malformed` ones don't seal a
version of the file. Each save after a signing adds a version at the end of the file, and a signature covers every byte of
its own version. ``SignatureCapability/snapshot()`` lists them in `revisions`, each with where it ends and the signature that
seals it, beside the signature fields and the protection. Its `chainValid` is `false` for a file whose structure was
broken or rebuilt.

| Call | What it tells |
|---|---|
| ``SignatureCapability/status()`` | `.loading`, `.ready`, `.forbidden` or `.error`, so an unsigned document isn't mistaken for one that hasn't been read |
| ``SignatureCapability/mode()`` | What placing a mark does now, for the label of a button |
| ``SignatureCapability/target()`` | The field the next mark goes to |
| ``SignatureCapability/isBusy()`` | `true` while a signing or a fill runs, for disabling the buttons |
| ``SignatureCapability/settings()`` | The settings, but only whether an authority, a route or a trust is set. ``SignatureCapability/resetSettings()`` goes back to the ones you registered |

## Validate signatures

Here `data` holds the bytes of a signed PDF, and `rootCertificateDER` is the DER encoding of the
root certificate you trust, such as your organization's:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/ValidateSignatures")

``SignatureCapability/validate(_:)-(SignatureValidateRequest)`` judges every signature and answers a
``SignatureVerdict`` for each. You rarely have to call it: a signed document is checked when it
opens, after each edit and when the trust changes, and each check ends with a `.validated` event. Edits in quick
succession share one check, a moment after the last, while a new trust or `validationRevocation` starts one at once.
``SignatureCapability/validate(_:_:)`` checks a single field, and ``SignatureCapability/verdict(_:)`` returns a field's last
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

This turns one into words a person can rely on. Pass it the verdicts whose `signature.kind` is
`.signature`: a document timestamp has a verdict too, and its authority isn't a signer. In a list, call one of kind
`.timestamp` "Timestamp authority: name" with the verdict's `signerName` when `summary` and `persistedSummary` are both
`.valid`, and "Certificate holder: name" otherwise. Its time is `timestamp.stampedAt`.

@Snippet(path: "EmbedPDF/Snippets/Signatures/ReadAVerdict")

### Show them in a panel

The package ships no signatures panel and no status bar. This panel has one line for the whole file, and a row for each
signature that says what its verdict says and scrolls to its box:

@Snippet(path: "EmbedPDF/Snippets/Signatures/SignaturesPanel")

``SignatureCapability/documentVerdict()`` is `nil` for a document with nothing signed, so there the line goes away.
Its `decidedBy` is the verdict that decided the whole.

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

`signature.signer.signedAt` is the signer's own clock. `timestamp.stampedAt` is an authority's, and
counts when `timestamp.summary` is `.valid`. It proves the signature existed by then, not that it was
made at that moment. A broken timestamp doesn't change the signature's own `summary`. `timestamp` has its own `trust`,
`trustProblem`, `trustedThrough`, `path`, `revocation`, `authorityName` and `authorityCertificate`, which say why one
doesn't count.

A signer is judged at the earliest time a trusted timestamp proves, so a certificate that expired
since still reads `.valid`. That can be the signature's own timestamp, a later document timestamp, or the one in a later
signature when the file holds enough evidence about it. Without such a timestamp it's judged now. A timestamp can't prove its
own age: its authority is judged at the time a later timestamp proves, or else now, so an old one whose authority's
certificate expired needs a later one over it. `validationTime` says which time it
was. Pass `SignatureValidateRequest(validationTime: .now)` to judge everything as of today, or `.timestamp(genTime:)` with an
ISO 8601 time to judge it as of then. A stored revocation answer
counts only until its next update. Once that has passed, a signature that read `.good` from the file reads `.unknown`, unless
`validationRevocation` asks the issuers.

### Revocation

`revocation` is `.good`, `.revoked` or `.unknown`, at the time the signature is judged. `.revoked`
makes the summary `.invalid`. `.unknown` changes nothing. It means that a certificate has no answer that counts, or that the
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
The cost is privacy: it tells the certificate's issuer that someone is checking that signature, each
time a signed document opens.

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
`.outOfDate` gap then. A provider that sends `certificate` to a server tells it who signed. One that fetches the whole set
of anchors, as above, tells it nothing. Finding nothing isn't final either: with `validationRevocation` set, a missing issuer is fetched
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

The EU trusted lists and Adobe's AATL are not read on the device. Read them on your server, with upstream's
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
> no native trust port answers it. Use the web viewer where qualified status matters, or check the file on a JavaScript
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

A plain signature doesn't stop anyone from editing. You can turn a page after signing and save it,
and other PDF apps then report the document as changed. So checks count your unsaved edits: `summary` is
what a save would give, `persistedSummary` what the file says now. When an edit would break a
signature, `invalidationPredicted` turns `true` and an `.invalidationPredicted` event names the
field. Warn then, and offer undo. Put this modifier on a reader made with
`PDFReaderModel(features: [.all, .forms], configure: { $0.history() })`: `.forms` brings the signature plugin, and Undo needs the history one:

@Snippet(path: "EmbedPDF/Snippets/Signatures/WarnBeforeASaveBreaksASignature")

The event comes once for each signature, when the risk starts. To keep a warning on screen, read `invalidationPredicted` in the verdicts
of each `.validated` event, as the banner does. Both come from the check that follows an edit, so a moment after it.

Undo doesn't always end the risk. It does for a new page or a new form field, but a page turned and turned back can still differ from the signed
file. Undo also takes back the last change, which may be a later one than the one that broke the signature. That's why the banner
keeps its Undo button until a check finds no risk, and offers the saved file too when a check after an undo still finds one. Opening that file
drops every unsaved change, so ask first. If you save over the original, keep a copy from before the change, because that's
the file to open again.

Label with `shownSummary`. It stays `.invalid` for a file that was already broken when it opened,
even when an unsaved edit hides the damage. To judge the saved file alone, pass
`SignatureValidateRequest(until: .persisted)`.

## What signatures forbid

``SignatureCapability/protection()`` answers two questions. `enforced` is the level the engine holds
everyone to. Only a certification or the first signature's lock `permission` sets it, and it's `nil` otherwise.
`judged` is what keeps the signatures valid in other apps, `.annotate` after a plain signature.
`fieldLocks` lists what each signature locked, which the engine refuses too.

| Level | What may still happen |
|---|---|
| `.annotate` | Filling in, signing, comments and metadata. |
| `.fill` | Filling in, signing and metadata. |
| `.lta` | Nothing. |

A call that goes past `enforced` throws `permission-denied`, whatever the user's scope. For all of them
``PDFViewer/allows(_:in:)`` answers `false`. The gap between the two levels is yours to handle: hide
the page tools once something is signed, or warn. To have the edits refused, certify at level `2` or `3` with the
first signature: a plain one stops nobody. `certification` then holds the certifying signature's index and its level. It's
`nil` for a document that isn't certified.

`save(mode: .rewrite)` throws `permission-denied` on a signed document, because it would remove every
signature. The default save keeps them. There's no setting that turns the protection off.

## Events

``SignatureCapability/events`` delivers these. After `.signed`, read again the form's fields, the verdicts, `protection()`
and whatever you enabled from ``PDFViewer/allows(_:in:)``, since a signature can forbid edits that were allowed before.

| Event | When |
|---|---|
| `.signed` | A field was sealed, by any code that has this document open. It doesn't say who signed. Save the document. |
| `.filled`, `.cleared` | A mark was drawn in, also in an image field, or taken out of a signature field. Not for an undo or redo: read the field again on ``HistoryCapability/events``. |
| `.validated` | A check ended, with every verdict and the document's. One also follows once validation data is stored, with the new `longTerm`. |
| `.invalidationPredicted` | An unsaved edit would break a signature. |
| `.protectionChanged` | What the signatures allow changed. |
| `.targetChanged` | A tap chose a field for the next mark, or `nil` cleared it. |
| `.signRequested` | A mark was placed in a field, and your app decides what happens. |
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
| Store validation data | `doc.sign` | ``SignatureCapability/canAddValidationInfo()`` |
| Read a signed revision | `doc.download` | ``SignatureCapability/canReadRevision()`` |

Without a scope, the viewer may do all of it, unless the PDF's own flags refuse `doc.sign`.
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

None of these leaves a half-signed document behind. <doc:Concepts> explains ``PDFError``.

## Test signing

The package ships no test certificate authority and no test trust lists. Make a self-signed
certificate once with `openssl`, sign with it through ``KeychainSigner``, and pass the same
certificate to ``TrustAnchors``. The verdict reads `.valid`, with `revocation` `.good`. For
timestamps, write a ``SignatureTransport`` that answers from `openssl ts`, so tests need no network.
There's no call that checks a certificate path by itself: validate a signed file instead.
