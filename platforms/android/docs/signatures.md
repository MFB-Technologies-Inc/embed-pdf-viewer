# Sign, check and trust signatures

[Fill forms and handle signatures](forms-and-signatures.md) shows how to set a signer, sign a field
and validate a document. This page has the rest: what you can ask of a signing, timestamps, signing
with a service, what a verdict means and what to say about it, and whom to trust. For several people
who each sign their own part, see [Build a signing flow](signing-flow.md).

A digital signature seals the PDF's bytes as they are at that moment with a key, so a check can show whether
anything changed since, and a certificate says whose key it was. It has two parts. The mark is what people see in
the field, and only its look. The signer is the key that seals the document. A field can have a mark without a
seal, and a seal without a mark.

The samples use a started `viewer` built with `interaction()`, `form(FormConfig())` and
`signature(SignatureConfig())`, and its open `document`, from a suspend function. This one sets everything up before
anyone signs:

<!-- sample: Signatures.kt#setup -->
```kotlin
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .interaction()
        .annotation() // for the stamp plugin
        .form(FormConfig())
        .stamp(StampConfig()) // keeps people's marks, and puts one anywhere on a page
        .signature(SignatureConfig()),
)
viewer.start()
viewer.setSigner(AndroidKeyStoreSigner(alias))
viewer.setTrust(trustedCertificates(listOf(SignatureTrustedCertificate(companyRoot))))
```

`setSigner` only stores the signer. Its key is used once per signature, after the document is prepared.
`AndroidKeyStoreSigner` shows no prompt, so authenticate the user before `sign` when the key needs it. A key that
needs a prompt for every use only works with a `SignatureProvider` of your own that shows a `BiometricPrompt`, which then
appears during `sign`.

## Choose what a signing does

`mark` is the picture the field shows, as PDF, PNG or JPEG bytes. Leave it out and the field keeps
what it shows, or shows nothing. The signer details go into the file as plain text next to the
signature.

<!-- sample: Signatures.kt#sign-details -->
```kotlin
val signatures = viewer.signatures(document)
val done = signatures.sign(
    SignatureSignInput(
        field = field,
        mark = SignatureMarkSource(mark),
        signer = SignatureSignerInput(reason = "Approved", location = "Amsterdam"),
    ),
)
// The signature is sealed even when the validation data couldn't be added after it.
done.validationInfoError?.let { println("signed, but without validation data: ${it.detail}") }
return viewer.save(document, SaveMode.INCREMENTAL)
```

The signature covers your unsaved edits too, so you don't save first. Signing makes a new version
of the document, and it can't be undone. Save afterwards, incrementally.

`sign` returns a `SignatureCompletion`: the `signature`, the document's new `version` with its hash and size, its
`protection`, and `validationInfo` or `validationInfoError`. In `validationInfo`, `added` counts the new `certificates`,
`ocspResponses` and `crls`, and `documentTimestamp` is the field of the document timestamp that followed, or `null`. Read
the signatures, the form's fields and any page picture you hold again after a signing: the fields can be locked now.

`SignatureSignInput` takes these. `finish` takes the same ones except `mark`, in
`SignatureFinishOptions`, where `field` is optional too.

| Option | What it does | Left out |
|---|---|---|
| `field` | The signature field to sign. | The signature is [the document's own](#sign-without-a-field) |
| `mark` | What the field shows: `SignatureMarkSource` bytes or a `SignatureMarkAsset` from the stamp plugin. A PDF must have exactly one page: take it out of a longer one with [`extract`](document-structure.md#split-a-pdf). | The field keeps its look |
| `signer` | `name`, `reason`, `location` and `contactInfo`. | The name in the certificate |
| `certify` | A certification level, `1u` to `3u`. | An ordinary signature |
| `lock` | The fields nobody may change afterwards. | [The default lock](#lock-fields) |
| `timestampAuthority` | `SignatureCallAuthorityHttp` for another authority, or `SignatureCallAuthorityWithout`. | The one in the settings |
| `contentsSizeBytes` | The room the file reserves for the signature. | Worked out from the key |

> Important: A signature field in the PDF can ask for a certification itself. Signing it then certifies the
> document at the field's level, even without `certify` and without `doc.sign.certify`, and level 1 allows no
> more changes and no more signatures. `viewer.signatures(document).signature(field)?.seedValue?.mdp` is `1` to `3`
> for such a field. A lock the field already has can set the same levels without certifying:
> `signature(field)?.lock?.permission` is then `1` to `3`. Call `refresh()` and check both before you sign a PDF
> you didn't make.

You can't set the signing time: the engine writes the device's clock. The hash isn't an option of
`sign` either. It's the signer's, and `AndroidKeyStoreSigner` always uses SHA-256.
`prepareSignature` takes a `digest` and a `subFilter`.

There's no callback between preparing the document and calling the key. If your app has to look at
what is about to be signed, [sign in two steps](#sign-with-a-service-in-two-steps).

### Sign without a field

To sign or certify with nothing to see, as with a company seal over a finished document, leave out the `field` and the `mark`:

<!-- sample: Signatures.kt#sign-without-field -->
```kotlin
// No field and no mark: the signature shows on no page. Needs `doc.sign`.
val done = viewer.signatures(document).sign(
    SignatureSignInput(signer = SignatureSignerInput(reason = "Archived")),
)
println("signed as ${done.signature.fieldName}") // the field made for it
```

The library makes a field that shows on no page, and the verdict is the same as for any other. It needs `doc.sign` and not
`doc.forms.modify`. A `mark` without a field throws `invalid-input`. `prepareSignature` can leave out the field too, and `SignaturePrepared.field` then names the one made.

Earlier signatures can rule this out, because the new field counts as one added later. After a [lock](#lock-fields) with `ALL`, and after an
`EXCLUDE` that doesn't name the new field, it throws `operation-failed`. After a certification at level 1 it throws `permission-denied`. So in a document
that will have several signatures, make a signature field for each before the first one is signed, and sign that field.

### State the signer's email address

A signature can carry facts that the key's holder states about themselves (claimed attributes), such as an email address. Give them with the signer:

<!-- sample: Signatures.kt#sign-with-email -->
```kotlin
val done = viewer.signatures(document).sign(
    SignatureSignInput(field = field, mark = SignatureMarkSource(mark)),
    signer = AndroidKeyStoreSigner(alias),
    // Asked once as the signing starts, on the viewer's thread: return at once.
    claims = SignatureClaimsProvider { listOf(claimedEmailAddress(email)) },
)
```

`setSigner(signer, claims)` does the same for every signature that signer makes. `sign` with `claims` and no `signer` throws `invalid-input`. `claimedText` and `claimedBytes` state any other fact, named by a dotted object identifier.
Text with half of a surrogate pair throws `invalid-input`. If the provider throws, nothing is signed and the key isn't asked.

A verdict lists what the signature states in `claimedAttributes`:

<!-- sample: Signatures.kt#stated-email -->
```kotlin
val email = verdict.claimedAttributes.firstOrNull { it.oid == claimedEmailAddressOid() }?.text()
// Anyone can state any address, so never show it as checked.
val line = email?.let { "Email address stated by the signer, not verified: $it" }
```

These are the signer's own words. A valid signature proves that the holder of the key wrote them, not that they're true, and the library
verifies none of them. Say so wherever you show one, and don't look a person up by it. `claimedAttributesProblem` says why the claims
can't be read, and doesn't make the signature invalid.

### When a signing fails

| What's wrong | `sign` throws | What to do |
|---|---|---|
| The field is signed already | `operation-failed`, "already signed" in `detail` | Check `signature(field)?.signed` after `refresh()`. `finish` throws `conflict`. |
| The field is read-only | `operation-failed` | Check `form.field(field)?.readOnly`: `canSign` answers `true` for it ([issue 232]). |
| The scope doesn't allow it, or an earlier signature locked the field | `permission-denied` | Ask `canSign(field)` first. |
| The Keystore key needs the user to authenticate, or is no longer valid | `permission-denied`, the reason in `detail` | `canSign` is `true` here. Authenticate the user and sign again, or use a `SignatureProvider` for a key that needs a prompt every time. A key that's no longer valid needs replacing. |
| The person cancelled the key's prompt, and your signer throws `OPERATION_CANCELLED` for it | `operation-cancelled` | Offer to sign again. |
| A prepared signing or another `sign` is under way | `conflict` | Complete or cancel that one. |
| No signer, an unusable `mark`, or typed text the form refuses | `invalid-input` | Read `detail`. A mark is a PNG, a JPEG or a PDF of one page. |
| The key, its certificate or the timestamp authority failed, or the signature needs more room | `operation-failed` | Read `detail`. A certificate that belongs to another key fails here too. |

After any of these nothing is signed, no signing stays pending that this call started, and only typed text that was
still waiting may have been written.

Cancelling the coroutine of `sign`, `finish` or `place` stops the signing until the seal is written: nothing is
signed or pending then, and a cancel that comes before the key is asked means the key isn't used. Once writing
has started the signature lands, so call `refresh()` and read `signatures()` again before you start over.

[issue 232]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/232

### Room for the signature

The file reserves room before the key signs, and a signature that doesn't fit is refused. `sign`
and `finish` measure your key's certificate chain and work it out. Set `contentsSizeBytes`,
from 256 bytes, when a refusal's message asks for a size or when a signing service returns
large signatures. For an authority with large tokens, set `maxCmsBytes` on it instead: it's the largest token
to allow for, 10 KB when you leave it out. The room is at least 8 KiB, or 16 KiB with a timestamp authority, and what
`sign` works out goes up in steps of 4 KiB. For a service, measure a few of its signatures, with their certificates and timestamp, and
add a margin: one that doesn't fit is refused only after the service made it. The room is
written whether it's used or not, at two characters a byte: 32 KiB of room adds 64 KiB to the file.

> Important: Stay at 1 MiB (1,048,576 bytes) or less, with either setting. The engine takes up to 4 MiB, but from
> about 2 MiB the signing fails with `operation-failed` [after the key was used][issue 201]. The field stays
> unsigned and you can sign it again with less room, but a paid service or a token has spent a signature.

[issue 201]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/201

### Certify a document

The first signature can certify the document, which also says what may still change.

<!-- sample: Signatures.kt#certify -->
```kotlin
// For a viewer built with .signature(SignatureConfig(allowCertify = true)).
val signatures = viewer.signatures(document)
signatures.refresh()
// Only a document's first signature can certify it.
if (signatures.canCertify() && signatures.signatures().isEmpty()) {
    val done = signatures.sign(SignatureSignInput(field = field, mark = SignatureMarkSource(mark), certify = 2u))
    println("still allowed: ${done.protection.enforced}") // FILL
}
```

| Level | Still allowed afterwards |
|---|---|
| `1u` | Nothing, not even another signature or a document timestamp |
| `2u` | Filling in fields, signing, and changing the metadata |
| `3u` | The same, and annotations |

Level 1 also refuses validation data. The PDF standard would allow that and a document timestamp, but Acrobat
reports such a certification as invalid once anything is added, and the viewer goes by that. For a document that has
to stay [checkable for years](#keep-a-signature-checkable-for-years), certify at level 2 and, with the same
signature, [lock the fields](#lock-fields) that mustn't change. The cost is that the other fields stay open.

At every level the viewer then refuses page changes, applying redactions, attachments, the outline and
form design with `permission-denied`. A second certification, or one after an ordinary signature, is
refused too. `canCertify()` needs both the `allowCertify` setting and `doc.sign.certify`. It doesn't
look at the signatures already there, so check `signatures()` as the sample does.

### Lock fields

<!-- sample: Signatures.kt#lock -->
```kotlin
viewer.signatures(document).sign(
    SignatureSignInput(
        field = field,
        // `price` covers `price.net` and `price.total` too.
        lock = SignatureFieldLock(SignatureFieldLockAction.INCLUDE, fields = listOf("price", "currency")),
    ),
)
val locked = viewer.form(document).fields().filter { it.lockedBy != null }
println("locked: ${locked.map { it.name }}")
```

`INCLUDE` locks the named fields, `EXCLUDE` every field but those, and `ALL` every field. A name
covers the fields below it. A locked field has `lockedBy` set, `canFill` and `canSign` answer
`false` for it, and a write throws `permission-denied`, here and in other PDF apps that honor locks.

> Important: In a document that's already signed, don't lock another signature field, signed or not. The
> earlier signatures become `INVALID`, and that can't be undone. `ALL` locks them all, and so does `EXCLUDE`
> unless you name them. Use `INCLUDE` with the names of other fields. A lock the field already has in the PDF does
> this too, so call `refresh()` and look at `signature(field)?.lock` before you sign: before the first read it's
> `null` for every field.

> Important: A lock counts for fields added later too. After `ALL`, nobody else can sign, and no
> document timestamp can be added, because each needs a field that isn't locked. After `EXCLUDE` only the
> fields you named stay open. If anyone signs after this person, use `INCLUDE`.

A lock you name is exactly what is locked. Without one, a signature field in a
[group](signing-flow.md#put-fields-in-groups) locks the rest of its group, except signature fields,
and every filled-in field that is for anyone. A signature field in no group locks only those last
ones. Filled in means text that isn't empty, a checkbox or radio button that's on, a chosen option, or an image field
with a picture. `finish` locks more: see [Which fields finish locks](signing-flow.md#which-fields-finish-locks).
A signature field with a lock of its own in the PDF uses that one, and naming a different lock is
refused.

### The field's look

Create a signature field like any other, with `FormFieldFamily.SIGNATURE`; the
[signing flow](signing-flow.md#place-the-fields) has a sample. `fill` draws a mark into one without
signing, and `clearField` takes it out. Each is one step to undo. On a signed field both throw
`conflict`, because the look is part of what was signed. The viewer has no signature pad: capture
the strokes, text or picture in your own UI, and pass it as a mark.

A mark is scaled to fit the box, keeps its proportions, and stands upright when the field or its page is turned. Crop empty
margins off the picture first, or the signature looks small. A field with no width or height has no box to draw in, and
signing it with a `mark` throws `invalid-input`. The same picture in several fields is stored once in the file, so
initials on every page add little to its size.

While a mark is in it, a field's box can't be restyled: changing its colors or border with `updateWidget` throws
`invalid-input` until `clearField` takes the mark out. No typed member says that a box holds a mark, but the `fieldsJson` of
`form.widgets(field)` has `"hasMark":true`.

## Add a timestamp

A signature carries the signer's own clock. A timestamp authority vouches for the time instead, and
lets the signature be checked after the signer's certificate expires. This viewer asks for one on
every signature, and also keeps the signature
[checkable for years](#keep-a-signature-checkable-for-years).

<!-- sample: Signatures.kt#timestamps -->
```kotlin
val headers = listOf(SignatureTransportHeader("Authorization", "Bearer $token"))
val viewer = PdfViewer(
    ViewerConfigBuilder()
        .interaction()
        .form(FormConfig())
        .signature(
            SignatureConfig(
                // Every signature carries a timestamp from here on, or isn't made.
                timestampAuthority = SignatureTimestampAuthority(
                    url = "https://api.example.com/timestamp",
                    headers = headers,
                    timeoutMs = 15_000u,
                    retries = 2u,
                ),
                // After each signing: ask whether its certificates were good, and store the answers.
                revocation = SignatureRevocationRoute(url = "https://api.example.com/revocation", headers = headers),
                // Then timestamp the document, answers included.
                documentTimestamp = true,
            ),
        ),
)
viewer.start()
viewer.setSignatureTransport(HttpSignatureTransport())
viewer.setTrust(
    trustedCertificates(
        listOf(
            SignatureTrustedCertificate(
                companyRoot,
                uses = listOf(SignatureTrustUse.SIGNATURES, SignatureTrustUse.CERTIFICATION),
            ),
            SignatureTrustedCertificate(authorityRoot, uses = listOf(SignatureTrustUse.TIMESTAMPS)),
        ),
    ),
)
```

> Important: A key you put in `headers` ships inside the app, and anyone can take it out. Keep an authority's API
> key on your server: point `url` at a route of yours that adds it, as the sample does, and send only the user's own
> session token.

On a JavaScript server, `timestampRoute({ url, headers })` from `@embedpdf/core-signature/server` is that route, and
the web guide has [an example][timestamp route]. In another language, post the request's body on as
`application/timestamp-query`, and return the authority's bytes and its status unchanged: the viewer only tries
again after no answer, HTTP 429 or 5xx. Answer 504 when the authority doesn't answer. Neither route checks who is
calling, and an open one lets anyone use up your quota, so check that first.

[timestamp route]: https://www.embedpdf.com/docs/engine/forms/signatures#reach-the-authority-from-a-browser

The authority gets only a hash, never the document. `url` can also be an RFC 3161 authority that needs no
credentials, and the company that issued your signing certificate usually runs one. The timestamp goes inside the signature,
so it adds no version to the file, unlike a document timestamp. `setSignatureTransport` is required:
[Configure signature HTTP requests](forms-and-signatures.md#configure-signature-http-requests) says
what it does. `timeoutMs` is 10 seconds and `retries` 1 when you leave them out. Only a request that
got no answer is retried: a network failure, a timeout, a reply over the size limit, HTTP 429 or
5xx.

An authority is always an HTTP address: you can't give the viewer a function that returns a token. For one behind another
protocol, use a route of yours, or a [transport of your own](forms-and-signatures.md#configure-signature-http-requests)
that answers the request itself.

Two more members of `SignatureTimestampAuthority` say what to ask for. `hash` is the hash to stamp with:
`SignatureDigest.SHA256`, the default, `SHA384` or `SHA512`. `policy` is the authority's timestamp policy, an
OID as text such as `"1.3.6.1.4.1.99999.1"`, for an authority that offers several. Leave it out and the
authority chooses. Nothing checks the OID before the request, and a timestamp that comes back under another
policy or hash is refused.

A timestamp is never skipped. When the authority doesn't answer, refuses, or isn't one you trust,
the signing throws `operation-failed` and nothing is signed. Every authority must lead to your trust
anchors once you've set any, so list its root for `TIMESTAMPS`. A wrong URL or a rejected credential
fails the same way each time, so show `detail` instead of retrying forever. To sign without a
timestamp this once, pass `SignatureCallAuthorityWithout`.

## Keep a signature checkable for years

Years later, a reader also has to know that the certificates hadn't been withdrawn when the
signature was made, and their issuers may no longer say. With the `revocation` setting, each signing
asks right away and stores the answers in the file. Acrobat calls such a signature LTV enabled.

That happens after the signature is sealed, so a failure leaves the signature in the document and
`validationInfoError` in the result. Read its `detail`: it can say that a certificate was withdrawn, and the
verdict shows that only with `validationRevocation` set. `validationInfo` is what was stored. Both are `null` when
nothing was attempted, as without `doc.sign`. Add what's missing later:

<!-- sample: Signatures.kt#validation-info -->
```kotlin
val signatures = viewer.signatures(document)
signatures.refresh()
val wantsTimestamp = signatures.settings().documentTimestamp
var tried = false
// Newest first: a later signature can vouch for an earlier one once its own data is stored.
for (verdict in signatures.validate().sortedByDescending { it.signature.revisionIndex }) {
    if (verdict.signature.kind != SignatureKind.SIGNATURE) continue
    val longTerm = verdict.longTerm
    if (longTerm.enabled && (longTerm.documentTimestampedAt != null || !wantsTimestamp)) continue
    for (gap in longTerm.missing) println("${gap.certificate}: ${gap.reason}")
    if (!signatures.canAddValidationInfo()) continue
    tried = true
    try {
        signatures.addValidationInfo(verdict.signature.field)
    } catch (e: PdfException) {
        // An answer is missing and none was stored, or only the document timestamp failed.
        println("${verdict.signature.fieldName}: ${e.detail}")
    }
}
// Save after a failure too: the answers can be in the document without the timestamp.
return if (tried) viewer.save(document, SaveMode.INCREMENTAL) else null
```

`addValidationInfo` needs the `revocation` setting, trust anchors and `doc.sign`, which
`canAddValidationInfo()` checks, and a timestamp you trust that covers the signature: its own, or a later document timestamp.
The timestamp of a later signature counts only once that signature's validation data is in the file, so add
the data for the later one first, by its `field`, as the sample does. The call stores every answer
the signature needs or none. With `documentTimestamp` on, the timestamp is asked for after that, so
the call can also throw with the answers already in the document. Save then too, and call it again
for the timestamp. Without a `field` it covers every signature, and one that can't be
covered fails the whole call. The reason is only in the exception's `detail`, as text. Once a certification or a
field's lock has set level 1, it's refused.

It covers every certificate from the signer to the one you trust, and the same for the timestamp's authority. It uses
answers the file already has, asks the route for the rest, and checks each before it stores any. The data goes after the
signature, in the next save. It can't be undone, and undoing another edit leaves it there. `finish`, `completeSignature`
and a `place` that signs store it as `sign` does.

`longTerm.missing` says what the file still lacks, as a value to branch on:

| `reason` | What it means | What to do |
|---|---|---|
| `NO_TIMESTAMP` | No timestamp you trust covers the signature. | List the authority's root for `TIMESTAMPS`, and set a `timestampAuthority` before you sign. |
| `UNTRUSTED` | A certificate leads to none you trust. | Add its root to your trust anchors. |
| `NO_ANSWER` | The file has no answer about a certificate. | Read the exception's `detail`: the issuer may not have answered, or have said that it's withdrawn. |
| `REVOKED` | A certificate had been withdrawn by the time of the timestamp. | Nothing helps. |

An answer can stay missing for good: the certificate names no address to ask, its issuer doesn't know it, or its list
of withdrawn certificates (CRL) is over 1 MiB, a limit you can't change. Trying again helps when your route or the
issuer didn't answer.

A file is finished for the long term when `longTerm.enabled` is true and `documentTimestampedAt` isn't `null`. Acrobat
asks only for the first. Validators that follow the European standard ask for both. `provenAt` is the earliest trusted
time that covers the signature, or `null` without one. A document timestamp's verdict has a `longTerm` of its own, about
its authority's certificates.

With `documentTimestamp = true`, a timestamp over the whole file follows the answers and proves they
were there by then, which stricter validators ask for. It sits in an invisible signature field named
like `Timestamp1` and shows up in `signatures()` with the kind `TIMESTAMP`. The setting is the only
way to add one: there's no separate call for a document timestamp.

> Important: A signature that locks fields with `ALL` or `EXCLUDE` leaves no room for a document timestamp,
> because that needs a new signature field. The answers are stored, then the timestamp is refused, on
> every call. The lock can't be taken off afterwards, so use `INCLUDE` when you want one.

The answers always come through the `revocation` route. You can't pass in ones a signing service gave you, or
store part of a set, and no call reads back what's stored: `longTerm` in a verdict says whether it's enough.
A timestamp authority is only asked about signatures and the document, not about data of your own.

### The revocation route

The route in `revocation` runs on your server. On a JavaScript one it's `revocationRoute()` from
`@embedpdf/core-signature/server`, which speaks what follows and refuses what it has to. Its options are `maxBytes`
(2 MiB), `timeoutMs` (10000), `cache`, `lookup` and `fetch`. For a larger `maxBytes`, raise `maxReplyBytes` on
`SignatureRevocationRoute` too.

A route of your own gets a JSON POST with `kind` (`ocsp`, `crl` or `issuer`), `url`, and for `ocsp` a base64
`body`. For `ocsp`, POST the decoded `body` to the `url` as `application/ocsp-request`. For the other two, GET the
`url`. Answer 200 with the issuer's bytes as they came, or an error status and JSON holding `reason` and `message`.

> Important: The `url` comes from a certificate, and anyone can put any address in one. Have the
> route accept only `http` and `https`, refuse private and local addresses, also after a redirect, limit size and
> time, and return only what is a certificate or a revocation answer. Checking a name isn't enough: it can lead
> to a public address when you check it and a private one when you call it. Look it up once and connect to that
> address, or on Node use `pinnedFetch` and `forbiddenAddress` from the same package.

The other members of `SignatureRevocationRoute` are `headers`, `timeoutMs` (10 seconds when left out), `retries` (1) and
`maxReplyBytes` (2 MiB).

The route learns which certificate is asked about, and nothing about the document. Everyone who signs with the same
certificate asks the same question, so keep an answer until the next-update time it carries. `revocationRoute()` keeps
one for as long as the issuer's HTTP headers allow, at most 7 days, unless you pass `cache: false`.

`revocationRoute()` doesn't check who is calling either. Do that yourself in both routes, with the token from
`headers`: an open one lets anyone make your server send requests.

## Sign with a service, in two steps

When the key is on another device or in a service that returns a finished signature, prepare the
document, get the signature, then complete it. Most apps end up with a service: a certificate that Acrobat trusts without
setup comes with a key that has to stay in the provider's hardware. So for signatures strangers can check, plan for this, or for
[a signer over the provider's API](#sign-with-a-service-that-signs-a-hash).

The digest you send gives nothing away. Each signing adds 16 random bytes to the file first, so the same form with the same
answers has another digest every time, and nobody can use it to confirm a guess.

<!-- sample: Signatures.kt#two-step -->
```kotlin
val signatures = viewer.signatures(document)
// Cancelled here, the signing is given up. From here on it's yours to complete or cancel.
val prepared = signatures.prepareSignature(
    SignaturePrepareInput(field = field, mark = SignatureMarkSource(mark), contentsSizeBytes = 32_768u),
)
try {
    // Send `digest`, `algorithm` and `subFilter`. The answer is a detached CMS signature (DER).
    val cms = requestSignature(prepared)
    return try {
        signatures.completeSignature(prepared.signingId, cms)
    } catch (e: PdfException) {
        if (e.code != PdfException.Code.OPERATION_FAILED) throw e
        // A timestamp authority that didn't answer. The same CMS can go in again.
        signatures.completeSignature(prepared.signingId, cms)
    }
} catch (e: Exception) {
    // The document takes no change while a signing is pending, so give this one up.
    withContext(NonCancellable) {
        try {
            if (signatures.pending()?.signingId == prepared.signingId) signatures.cancelPending()
        } catch (failed: PdfException) {
            // For instance because the document was closed. `e` is still what went wrong.
            e.addSuppressed(failed)
        }
    }
    throw e
}
```

`cancelPending()` gives up whichever signing is pending, also one that another part of your app
prepared. Compare the id first, as the sample does. `prepareSignature` throws `conflict` when one is
pending already, and that one isn't yours to give up. If you cancel `prepareSignature` itself, the viewer gives the
signing up. One short moment is left: a cancel that comes after the answer, but before your coroutine goes on, can leave it
pending. `pending()` then still has it.

With the Compose form layer, call `session.form?.commitDrafts()` before `prepareSignature`, or text
still in an open editor isn't in what is signed. It doesn't throw for text the form refused or couldn't
write, so don't prepare while `session.form?.drafts` isn't empty.

Send the service `digest`, `algorithm` and `subFilter`. It answers with a detached CMS signature
over that digest. For the default `subFilter`, `ETSI.CAdES.detached`, the CMS must hold the
signing-certificate-v2 attribute and no signing time; pass `adbe.pkcs7.detached` for a service that
can't do that. `prepareSignature` can't measure the service's signatures. It reserves 8 KiB, or
16 KiB with a timestamp authority, so say how much you need. It doesn't know the certificate either, so
pass the signer's name in `signer`, or the signature has none. If the service timestamps its
signatures itself, pass `timestampAuthority = SignatureCallAuthorityWithout` to `prepareSignature`:
with an authority set, a CMS that already has a timestamp is refused.

When the server is your own, it needs only those three values. It signs the digest with its key and returns
the CMS, and the document never leaves the device:

- Build a detached CMS with the `digest` as its message digest. Don't hash it again.
- For `ETSI.CAdES.detached`, make it CAdES-B: add signing-certificate-v2, and leave the signing time out. For
  `adbe.pkcs7.detached`, plain PKCS #7 will do.
- Hash with the same `algorithm`, and put the signer's certificate and its issuers in.
- Check who's asking before you sign. A digest says nothing about the document, so the server vouches for who
  asked, and not for what the document says.

On a Node server, `buildDetachedCms` from the npm package `@embedpdf/core-signature` builds both kinds. The
web guide has [an example][server signing].

[server signing]: https://www.embedpdf.com/docs/engine/forms/signatures#build-the-signature-on-your-own-server

### Sign with a service that signs a hash

A service that returns a raw signature over a hash isn't a case for two steps. Implement
`SignatureSigner` over it, and `sign` builds the CMS for you:

<!-- sample: Signatures.kt#hash-service -->
```kotlin
/** Signs with a service that holds the key and signs a hash. */
class HashServiceSigner(
    private val certificates: List<ByteArray>, // DER, the signer's own first, then its issuers
    private val scope: CoroutineScope,
    private val signHash: suspend (ByteArray) -> ByteArray,
) : SignatureSigner {
    override fun certificateChain(): List<ByteArray> = certificates
    override fun algorithm(): SignatureKeyAlgorithm = SignatureKeyAlgorithm.ECDSA
    override fun digest(): SignatureDigest = SignatureDigest.SHA256

    // Called on the viewer's thread, so return at once and answer later.
    override fun sign(message: ByteArray, completion: SignatureSignCompletion) {
        scope.launch {
            try {
                val hash = MessageDigest.getInstance("SHA-256").digest(message)
                completion.finish(joinEcdsa(signHash(hash), size = 32))
            } catch (e: Exception) {
                completion.fail(e)
            }
        }
    }
}

/** Turns an ECDSA signature from DER into `r || s`, each `size` bytes: 32 for P-256, 48 for P-384. */
fun joinEcdsa(der: ByteArray, size: Int): ByteArray {
    // 0x30 and a length, then for each number 0x02, a length and its bytes.
    val input = ByteBuffer.wrap(der)
    require(input.get().toInt() == 0x30 && input.get().toInt() == input.remaining()) { "not an ECDSA signature" }
    val joined = ByteArray(2 * size)
    for (end in listOf(size, 2 * size)) {
        require(input.get().toInt() == 0x02) { "not an ECDSA signature" }
        val number = ByteArray(input.get().toInt()).also { input.get(it) }
        // DER adds a zero in front of some numbers, and drops the zeros others need.
        val digits = number.dropWhile { it == 0.toByte() }.toByteArray()
        digits.copyInto(joined, end - digits.size)
    }
    return joined
}
```

Pass it to `viewer.setSigner`, or to one call: `signatures.sign(input, signer)`. `algorithm()` has to be the one the
service really uses: `RSA_PKCS1`, `RSA_PSS` or `ECDSA`. Most services return an ECDSA signature as DER, which is
refused as it is, so convert it as above. An RSA signature goes back unchanged. `sign` may answer later from any thread. Catch
everything in it and answer `completion.fail(e)`: an exception that
gets out [stops the viewer](concepts.md#errors).

While a signing is pending, the document takes no changes and no second signing. Those throw
`conflict`; reading still works. `pending()` holds it. Complete it while the same document is open:
closing the document or ending the process loses the prepared signing, and there's no time limit
otherwise.

When `completeSignature` throws a `PdfException`, nothing is written and the signing stays pending. A
cancelled call is different: the signature may already be in. `pending()` is then `null` and `signatures()`
lists it, so read both before you start over. After `cancelPending()`, and after a call that did seal the document,
`completeSignature` with that id throws `not-found` and changes nothing. So throw away an answer that comes too late. A timestamp
authority that didn't answer can be tried again with the same CMS, so the key doesn't sign twice. A
CMS that was refused, for instance for signing another digest, will be refused again: call
`cancelPending()` and start over. Both throw `operation-failed`, and only `detail` tells them apart,
which is why the sample tries once more and then gives up. The exception is a CMS that already has a
timestamp while an authority is set: that throws `invalid-input`.

## Read the signatures

`signatures()` lists the signed fields and `unsignedFields()` the others, in document order, once
`refresh()` has read them. A `SignatureInfo` holds the field, the `kind`, the `signer` details,
the revision it sealed (`revisionIndex`), and whether it covers that whole revision (`coverage`). `docMdp` is the
certification level it declares, `null` for an ordinary signature, and `widget` says where it shows, with its `page`
and `annotation`. No verdict is in it: match the two lists by `field`, or start from `verdicts()`, whose entries
carry the `signature`. Reading takes `doc.forms.read`, which `doc.sign` alone [doesn't bring](#permissions).

`status()` says whether the signatures are read: `IDLE`, `LOADING`, `READY`, `FORBIDDEN` without that permission, or `ERROR`, so an
unsigned document isn't mistaken for one that hasn't been read. `snapshot()` has the last read in one value, `null`
before the first: the signature fields, the `protection` and the file's `revisions`.

An incremental save adds a part at the end of the file and leaves the older bytes alone. Each part is a revision, and a
signature covers every byte up to the end of its own, except the hole that holds the signature. An entry of `revisions` has
its `index`, its `end` in bytes and the `signatureIndex` that seals it, or `null`. `chainValid` beside it is false for a file
whose structure was broken or rebuilt. `coverage` is
`WHOLE_REVISION` in the normal case, `PARTIAL` for a signature that seals no revision, and `MALFORMED` when its range or
the signature can't be used.

> Important: Everything in `SignatureInfo.signer` is a claim. Whoever made the file wrote the name,
> the reason, the place and the time, and nothing checked them. Use a verdict for who signed.

## Check the signatures

The viewer checks every signature when a signed document opens, after edits, and when you change the
trust or the validation route. `verdicts()` holds the results and `validate()` checks now.

Until the first check ends, `verdicts()` and `documentVerdict()` are `null` and `hasPendingVerdicts()` is
false, and a signed file must not look unsigned then. So ask `signatures()` whether anything is signed,
and show "checking" while something is and there's no verdict, or while `hasPendingVerdicts()` is true.
`hasValidationFailed()` says that a check failed.

`validate(field)` returns the verdict of one signature. It checks them all, so it's no faster than `validate()`. `verdict(field)` is the last verdict
of one field, or `null` before the first check. Edits that follow each other share one check after a short pause, while a
new trust or a changed `validationRevocation` starts one at once.

| `summary` | What it means |
|---|---|
| `VALID` | The signed bytes are intact, later changes are allowed, and the signer leads to a certificate you trust. No certificate on the way is known to be withdrawn. |
| `VALID_UNTRUSTED` | Intact, but you don't trust the signer, or trust couldn't be determined. |
| `INVALID` | Proven wrong: the bytes or the signature don't check out, a later change isn't allowed, or a certificate had been withdrawn. |
| `INDETERMINATE` | It couldn't be checked, for instance because of an unsupported algorithm. |

The other fields say how it got there. `integrity`, `cryptography` and `modifications` are about the
document, `trust` and `revocation` about the signer. `integrity` says whether the signed bytes are unchanged, and
`cryptography` whether the signature matches its own certificate. `UNSUPPORTED` there is an algorithm the viewer can't
check, not a broken signature. `documentVerdict()` gives one answer for the
whole file, with the signature behind it in `decidedBy`, and is `null` when nothing is signed or
the first check hasn't ended.

### Show them in a panel

`PdfReader` shows no list of signatures and no status line. This one has a line for the whole file and a row for
each signature:

<!-- sample: SignaturesPanel.kt#panel -->
```kotlin
/** What the panel shows, read in one go. */
class SignatureRows(
    val signatures: List<SignatureInfo> = emptyList(),
    val verdicts: List<SignatureVerdict> = emptyList(),
    val whole: SignatureDocumentVerdict? = null,
    val checking: Boolean = false,
    val failed: Boolean = false,
)

/** One line for the whole file, then a row for each signature that leads to its box. */
@Composable
fun SignaturesPanel(viewer: PdfViewer, document: DocumentInfo) {
    val scope = rememberCoroutineScope()
    val rows by produceState(SignatureRows(), viewer, document.id) {
        attempt {
            val signatures = viewer.signatures(document)
            signatures.refresh()
            // Pending checks send no event, so read again whenever the viewer changes.
            viewer.observeStateRevisions().onStart { emit(0) }.collect {
                value = SignatureRows(
                    signatures.signatures(),
                    signatures.verdicts().orEmpty(),
                    signatures.documentVerdict(),
                    signatures.hasPendingVerdicts(),
                    signatures.hasValidationFailed(),
                )
            }
        }
    }
    if (rows.signatures.isEmpty()) return // nothing is signed: no line at all
    Column {
        BasicText(statusLine(rows))
        if (rows.failed) {
            BasicText(
                "Check again",
                Modifier.clickable { scope.launch { attempt { viewer.signatures(document).validate() } } },
            )
        }
        for (info in rows.signatures) {
            val verdict = rows.verdicts.firstOrNull { it.signature.field == info.field }
            val state = when {
                rows.checking || (verdict == null && !rows.failed) -> "Checking…"
                verdict == null -> "Couldn't be checked"
                else -> label(verdict)
            }
            val name = if (info.kind == SignatureKind.TIMESTAMP) "Document timestamp" else info.fieldName
            BasicText(
                "$name: $state",
                Modifier.clickable { scope.launch { attempt { revealSignature(viewer, document, info) } } },
            )
        }
    }
}

/** The line for the whole file. */
fun statusLine(rows: SignatureRows): String {
    val whole = rows.whole
    return when {
        rows.failed && !rows.checking -> "The check failed"
        rows.checking || whole == null -> "Checking the signatures…"
        whole.shownSummary == SignatureSummary.VALID && !whole.invalidationPredicted -> "All signatures are valid"
        else -> "${label(whole.decidedBy)}: ${whole.decidedBy.signature.fieldName}"
    }
}

/** A few words for one verdict. */
fun label(verdict: SignatureVerdict): String = when {
    verdict.invalidationPredicted -> "Invalid once saved"
    verdict.shownSummary == SignatureSummary.VALID -> "Valid"
    verdict.shownSummary == SignatureSummary.INVALID -> "Invalid"
    verdict.shownSummary == SignatureSummary.INDETERMINATE -> "Couldn't be checked"
    verdict.trust == SignatureTrustStatus.UNKNOWN -> "Nobody could say who signed"
    else -> "Signer not trusted"
}
```

`attempt` is a function of your own that catches a `PdfException` and logs it. `documentVerdict()` stays `null` for a
document with nothing signed, so the line goes away there. A tap on a row scrolls to the signature:

<!-- sample: SignaturesPanel.kt#reveal -->
```kotlin
/** Scrolls to a signature's box. False when it has none, as a document timestamp. */
suspend fun revealSignature(viewer: PdfViewer, document: DocumentInfo, signature: SignatureInfo): Boolean {
    val widget = signature.widget?.annotation ?: return false
    val box = viewer.form(document).widgetAnchor(widget) ?: return false
    if (box.bounds.width <= 0.0 || box.bounds.height <= 0.0) return false
    viewer.stage(document).reveal(box.page, StageRevealOptions(rect = box.bounds))
    return true
}
```

A signature with a field of no size, such as a document timestamp, has nowhere to go.

### Say who signed, and when

`signerName` is the name in the certificate that signed, not the one the file claims. Say "signed
by" only when the signature is valid. In every other case the name proves nothing: anyone can make
a certificate with any name, and a changed file still carries the original signer's. Two people can also have
trusted certificates with the same name, so when it matters who signed, compare the certificate itself, the
first in `path`.

<!-- sample: Signatures.kt#who-signed -->
```kotlin
val status = when {
    verdict.invalidationPredicted -> "Will be invalid once saved"
    verdict.shownSummary == SignatureSummary.VALID -> "Valid"
    verdict.shownSummary == SignatureSummary.INVALID -> "Invalid"
    verdict.shownSummary == SignatureSummary.INDETERMINATE -> "Couldn't be checked"
    // VALID_UNTRUSTED: intact, and the signer isn't one you trust, or nobody could say.
    verdict.trust == SignatureTrustStatus.UNKNOWN -> "Signer not checked"
    else -> "Signer not trusted"
}
// The certificate's name says who signed only when the file as opened and as it is now both check out.
val valid = verdict.summary == SignatureSummary.VALID && verdict.persistedSummary == SignatureSummary.VALID
val who = "${if (valid) "Signed by" else "Certificate holder:"} ${verdict.signerName ?: "unknown"}"

val stamp = verdict.timestamp?.takeIf { it.summary == SignatureSummary.VALID }
val time = stamp?.let { "Existed by ${it.stampedAt}, confirmed by ${it.authorityName ?: "an unnamed authority"}" }

// What only the file says, on lines of their own.
val claims = verdict.signature.signer
val statedName = claims.name?.takeIf { it != verdict.signerName }?.let { "Name stated in the PDF: $it" }
val statedTime = "Time by the signer's clock: ${claims.signedAt ?: "none given"}"
val lines = listOfNotNull(status, who, time, statedName, statedTime)
```

Check both summaries, as the sample does. `summary` includes unsaved edits, so an edit that puts
back what somebody changed can make it `VALID` for a file that was invalid when you opened it.
`persistedSummary` is about the file as opened, and `shownSummary` is the one to show for both.

The file's own name for the signer, `signature.signer.name`, stands on a line of its own when it differs from the
certificate's. That's ordinary: a signing service seals with its own certificate, so "Signed by Acme Ltd" above "Name
stated in the PDF: Ada Lovelace" is right, and the verdict vouches only for the first. Before the first check, leave the name
out or mark it as stated in the file, and never write "signed by".

A verdict whose `signature.kind` is `TIMESTAMP` is a document timestamp. Its `signerName` is the
authority, so write "timestamped by" there, or "Certificate holder" unless both summaries are `VALID`, as for a
signature. Its time is `timestamp.stampedAt`.

`trust` splits `VALID_UNTRUSTED` in two: `UNTRUSTED` means your sources answered and none vouches
for the signer, `UNKNOWN` that nobody could say. The viewer gives you the certificates in `path`
(DER, signer first, `null` unless trusted) and the common name or organization in `signerName`. Android's
`CertificateFactory` reads the rest:

<!-- sample: Signatures.kt#path -->
```kotlin
val factory = CertificateFactory.getInstance("X.509")
val certificates = verdict.path.orEmpty()
    .map { factory.generateCertificate(it.inputStream()) as X509Certificate }
    .distinct() // a self-signed signer you trust is in it twice
val lines = certificates.map { "${it.subjectX500Principal}, issued by ${it.issuerX500Principal}, until ${it.notAfter}" }
```

`subjectX500Principal` holds the whole name: the organization, unit, country, locality and serial number, as far as the
certificate has them. With `path` `null`, nothing else holds the certificate.

`timestamp` has a verdict of its own. Its `stampedAt` is proof only when that verdict's `summary` is
`VALID`, and it proves the signature existed by then, not that it was made at that moment. A broken
timestamp doesn't change the signature's `summary`. For a details panel it also has `authorityName`,
`authorityCertificate`, `cryptography`, `trust`, `trustProblem`, `trustReason`, `trustedThrough`, `trustGaps`, `path`,
`revocation`, `revocationAnswered` and `validationTime`, which mean the same as for a signature.

### The time a signature is judged at

Certificates are judged at the earliest trusted timestamp that covers the signature, or now without
one. A later signature's timestamp covers it only once that signature's validation data is in the file. So a signature stays `VALID` after its certificate expires if it has a timestamp you trust, and
turns `VALID_UNTRUSTED` if it doesn't. `validationTime` in the verdict says which time was used. To
judge as of today, pass `SignatureValidateRequest(validationTime = SignatureRequestedTimeNow)`. With
`SignatureRequestedTimeTimestamp` and an ISO 8601 time, every certificate is judged at that moment.
`SignatureRequestedTimeEarliestTimestamp` is the default by name.

A timestamp can't prove its own age. Its authority's certificate is judged at the time a later timestamp proves, or now
without one, so a file needs a new document timestamp before the last one's certificate expires.

### Whether a certificate was withdrawn

| `revocation` | What it means |
|---|---|
| `GOOD` | No certificate had been withdrawn at the time judged. |
| `REVOKED` | One had been, and `revocationReason` says which. A signature that is otherwise fine reads `INVALID`. |
| `UNKNOWN` | Something has no answer, or the signer isn't trusted. The summary stays as it was. |

A `VALID` signature can therefore have an `UNKNOWN` revocation. If that matters to your app, show it.
Write "not revoked" only for `GOOD` with `revocationAnswered` true: `GOOD` without an answer means
none was needed, as for a self-signed certificate you trust. Some short-lived certificates also say about
themselves that they can't be withdrawn (`noRevAvail`, or ETSI's "validity assured, short term"). Nothing is
asked about those.

The file's answers are the ones `addValidationInfo` stored, the ones a signature itself carries, and the ones Acrobat
stored. All count the same, but only until their next update. Once that has passed, judging as of now gives `UNKNOWN` for a signature that
read `GOOD`, unless `validationRevocation` fetches today's answers. When a signer leads to several certificates you
trust, a withdrawal on any of those paths gives `REVOKED`, and otherwise one path with all its answers is enough for `GOOD`.

By default the answers come from the file and checking sends nothing. Set `validationRevocation` to
ask your route for the ones the file lacks. That has a privacy cost: each check, including the one
when a document opens, tells your route and then the certificate's issuer that someone is checking
that certificate. The document itself isn't sent. The answers count for that check and aren't
stored.

### Whether it can be checked for years

`longTerm.enabled` is true when the file itself holds a trusted timestamp and a good answer for
every certificate. `missing` lists what stands in the way: `NO_TIMESTAMP`, `UNTRUSTED`, `NO_ANSWER`
or `REVOKED`, with the certificate's name. `expiresAt` is the day the last timestamp's certificate
expires. After that the timestamp is no longer trusted, and once the signer's certificate has expired
too, the signature drops to `VALID_UNTRUSTED`. `addValidationInfo` doesn't renew it: it adds another
document timestamp only when it stored new answers, or when a signature has none
over it that you trust. `documentTimestampedAt` is the last document timestamp over it that you trust, or
`null`.

### Warn before a save breaks a signature

After an ordinary signature, filling in, commenting, changing the metadata and signing keep it valid, unless the new
signature [locks another signature field](#lock-fields). Most other edits, such as rotating a page or adding a
field, are possible and break it once saved. A new signature field does it too until it's signed, so place them all
before the first signature. The viewer checks a moment after each edit:

<!-- sample: Signatures.kt#before-save -->
```kotlin
val signatures = viewer.signatures(document)
signatures.observeEvents().collect { event ->
    when (event) {
        is SignatureEventInvalidationPredicted ->
            showWarning("Saving this change breaks a signature. ${event.detail.orEmpty()}")
        // Also after an undo, when the prediction no longer holds.
        is SignatureEventValidated ->
            if (event.verdicts.none { it.invalidationPredicted }) showWarning(null)
        else -> Unit
    }
}
```

`SignatureEventInvalidationPredicted` arrives once when the prediction starts. `invalidationPredicted`
on a verdict stays true while the document would break the signature. An undo doesn't always end it: a page
turned and undone can still differ from the signed file. Look at each signature's, as the sample does: the one on
`documentVerdict` stays false when another signature was already invalid. To check only the file as opened, pass
`SignatureValidateRequest(until = SignatureModificationsBasis.PERSISTED)`.

This only warns. To have edits refused, [certify](#certify-a-document) at level 2 or 3 with the first signature. Then
hide the page tools and the form design when `viewer.allows(permission, document)` turns false, and ask again when
`SignatureEventProtectionChanged` arrives. `protection()` tells you [what is refused](#what-signatures-still-allow) before the
user tries.

## Decide whom to trust

Nothing is trusted until you say so, and Android's own certificate store isn't used. Use
`TrustAnchors` for certificates in your app and
[`trustedCertificates`](forms-and-signatures.md#trust-from-your-own-server) to limit each one.
A certificate in `TrustAnchors` vouches for signers, certifiers and timestamp authorities alike, so an authority's
root there vouches for every signer under it. Use `trustedCertificates` as soon as you list more than your own root.

A `SignatureTrustedCertificate` has three optional members: `uses`, all three when left out, `signers`, any when left
out, and `name`, which a verdict shows, the name in the certificate when left out. One entry with no readable
certificate makes `trustedCertificates` throw `invalid-input`, with the entry's number from 0 in `detail`, and the whole list is lost. So
check a server's answer entry by entry if one bad one mustn't stop the rest.

`uses` keeps a timestamp authority from vouching for signers. A certified document needs
`CERTIFICATION`: with `SIGNATURES` alone, its signer reads untrusted. `signers` trusts an issuer for
the certificates you list and no others, which suits a company seal from a public authority. A
renewed certificate is a different one, so add it too.

`trustProblem` says why a signer isn't trusted:

| `trustProblem` | `trust` | What happened |
|---|---|---|
| `NONE_CONFIGURED` | `UNKNOWN` | You set no trust anchors. |
| `SOURCE_UNAVAILABLE` | `UNKNOWN` | Nothing vouches, and a source that might have couldn't answer. |
| `SOURCE_OUT_OF_DATE` | `UNKNOWN` | The same, and what's missing is out of date. |
| `NO_PATH` | `UNTRUSTED` | The certificate doesn't lead to one you trust. Listing the signer's own certificate helps only when it's self-signed: otherwise trust its issuer, with the certificate in `signers`. |
| `OUTSIDE_DATES` | `UNTRUSTED` | A certificate wasn't valid at the time judged. |
| `OUTSIDE_LIMITS` | `UNTRUSTED` | You trust the issuer, but not for this use, signer, policy or time. |
| `NOT_FOR_SIGNING` | `UNTRUSTED` | The certificate isn't made for signing documents, such as a web server's. |
| `NOT_FOR_TIMESTAMPING` | `UNTRUSTED` | The authority's certificate isn't made only for timestamps. |
| `OTHER` | Either | Anything else. `trustReason` has words for a log. |

An anchor needn't be a root. An issuer below it works too, and a path may end at either. Listing the issuer beside its root also
helps when a PDF leaves the issuer's certificate out: the viewer fills the gap with it. The limits of every listed
certificate on a path count, not only the anchor's, so a signer under an issuer you list for `TIMESTAMPS` alone isn't trusted
through that issuer's root either.

A timestamp authority's own certificate can be the anchor for `TIMESTAMPS`. `path` is then that one certificate, and
`revocation` can stay `UNKNOWN` because its issuer isn't at hand, so prefer to list the issuer.

To trust one company seal and not its issuer's other customers, name the issuer and the seal:

<!-- sample: Signatures.kt#one-seal -->
```kotlin
viewer.setTrust(
    trustedCertificates(
        listOf(
            SignatureTrustedCertificate(
                certificate = issuer, // the public authority that issued the seal
                signers = listOf(seal), // the old and the new one while a renewal is under way
                uses = listOf(SignatureTrustUse.SIGNATURES),
                name = "Acme company seal",
            ),
        ),
    ),
)
```

The other customers then read `UNTRUSTED`, with `OUTSIDE_LIMITS` as the `trustProblem`.

### Combine several sources

<!-- sample: Signatures.kt#combine -->
```kotlin
val own = trustedCertificates(listOf(SignatureTrustedCertificate(ownRoot, name = "Acme")))
val partners = foreignTrust { request -> askPartners(request) }
viewer.setTrust(combineTrust(listOf(own, partners)))
```

The first source whose path holds is the one in `trustedThrough` and `path`, so put your own first. The other paths
still count for revocation and for `longTerm`.

Two empty answers differ. `TrustAnchors` or `combineTrust` with nothing in it counts as no trust set: `UNKNOWN`, with
`NONE_CONFIGURED`. An empty `SignatureTrustAnswer`, or `trustedCertificates` with an empty list, says no to everyone:
`UNTRUSTED`, with `NO_PATH`. A certificate from a source that can't be read becomes a gap with `NOT_UNDERSTOOD`. Alone it
makes the signer `UNKNOWN`, and another path can still make it `TRUSTED`.

### Look certificates up yourself

For anchors that live in a directory or a list on your server, write a source. It's asked for each
signature and each timestamp, off the main thread.

<!-- sample: Signatures.kt#trust-provider -->
```kotlin
val source = SignatureTrustSourceApp("Company directory")
val directory = foreignTrust { request ->
    try {
        SignatureTrustAnswer(
            anchors = findIssuers(request.certificate).map { der ->
                SignatureTrustAnchor(der, uses = listOf(SignatureTrustUse.SIGNATURES), source = source)
            },
        )
    } catch (e: IOException) {
        // "Couldn't look" and not "found nothing": the signer reads UNKNOWN instead of UNTRUSTED.
        SignatureTrustAnswer(
            anchors = emptyList(),
            missing = listOf(SignatureTrustSourceGap(source, SignatureTrustGapReason.NOT_LOADED, e.message)),
        )
    }
}
viewer.setTrust(directory)
```

The request holds the `certificate` that signed, the other `candidates` at hand, the `use`, and the
time `at` which it's judged. Three things to get right:

- Report a source you couldn't read in `missing`. An empty answer says you looked and found nothing,
  and makes the signer `UNTRUSTED`. A gap also shows in the verdict's `trustGaps`, even when another
  source vouches. An exception you don't catch counts as a gap too.
- Expect to be asked twice about one signature. An issuer can be fetched in between and arrive in
  the second request's `candidates`. `check` is the same number for all requests of one check, so
  you can answer them all from one version of your list.
- Return anchors that have expired. A signature with an old timestamp is judged at that time. The
  viewer applies `uses`, `signers`, `policies` and `periods` itself.

`atKind` says where `at` comes from: `TIMESTAMP` when a timestamp you trust proves it, `NOW` for the present. It's
never the time the document claims. With `TIMESTAMP`, and an `at` before your list's own deadline, you may still answer
from a list that has run out since. Report it in `missing` with `OUT_OF_DATE` all the same.

An answer has two more optional lists. `candidates` are certificates that can link a signer to an anchor when the PDF
lacks them. `restrictions` are certificates with limits that end no path themselves. If you return only part of a large
list, include the entries that limit an issuer on the way, in `anchors` or `restrictions`, or their limits aren't
applied.

> Note: A source that asks your server for each request sends it the signer's certificate, so the server learns who
> signed what your users open. To avoid that, download the whole set of anchors and answer from memory.

### Show what couldn't be asked

`trustGaps` in a verdict lists the sources that couldn't answer, each with a `reason`:

| `SignatureTrustGapReason` | What it means |
|---|---|
| `NOT_LOADED` | It couldn't be fetched, or was left out. |
| `OUT_OF_DATE` | It's past its date. |
| `NOT_AUTHENTIC` | Its publisher's signature doesn't hold. |
| `NOT_UNDERSTOOD` | It has a format or a restriction that can't be read. |
| `OTHER` | Anything else. Treat a value you don't know the same way. |

Show which `source` it was, and say that the result may change once it answers. `detail` is for a log:

<!-- sample: Signatures.kt#gaps -->
```kotlin
for (gap in verdict.trustGaps) println("${gap.source}: ${gap.reason} ${gap.detail.orEmpty()}")
```

To report a whole list from your own source, use a `SignatureTrustSourceTrustList` with a name people can read and
the list's identifier, such as `eu/DE`. `trustGaps` hands it back. For an anchor from an EU list, a
`SignatureTrustSourceEuTrustedList` names the `country`, `provider` and `service`, and `trustedThrough` returns it for your
UI. Set `publisherChecked = false` on it when your server checked the list's signature, because the device didn't. It's
only shown, and changes no verdict.

### Require a certificate policy

An authority can issue under several policies, each named by an OID in the certificate. To trust only
some of them, list those in `policies` on a `SignatureTrustAnchor`. `policiesOn` says which certificates have to
name one:

| `policiesOn` | Which certificates must name a policy from the list |
|---|---|
| `SignaturePoliciesOn.PATH`, the default | The signer's and every one between it and the anchor. Those in between may say "any policy" (`2.5.29.32.0`) instead. The signer's may not. |
| `SignaturePoliciesOn.SIGNER` | Only the signer's |

The anchor's own certificate isn't checked. A signer that falls short is `UNTRUSTED`, with `OUTSIDE_LIMITS`
as the `trustProblem`. Leave `policies` out to allow any: an empty list matches nothing.
`trustedCertificates` has no policies, so use a source of your own for this too.

### Use a trust list from your server

The viewer reads no trust lists, so your server picks the certificates.
[Read trust lists on a server](forms-and-signatures.md#read-trust-lists-on-a-server) has a route that picks them for each
signer. To pick them yourself instead, follow the rules here. From the EU lists, take
granted `CA/QC` services for `SIGNATURES` and `CERTIFICATION`, but only those listed for signatures
or seals, not for websites. Take granted `TSA/QTST` services for `TIMESTAMPS`. Don't drop a service
that was withdrawn: give its `SignatureTrustAnchor` a `periods` entry that ends on that day. For a
`CA/QC` service, signatures timestamped before that day stay trusted. A `TSA/QTST` service's own
timestamps stop counting on that day, unless a document timestamp from before it, by an authority you
still trust, covers them. `trustedCertificates` has no periods, so use a source
of your own for this. A period includes its `from` and ends before its `until`.

To turn a service's history into `periods`, let each record run until the next one starts. Before July 1, 2016 the lists used
other statuses: under supervision, supervision in cessation and accredited count as granted then. Those older records don't say whether they're for signatures or seals, so apply that
filter only from that date on. Report a history that's
out of order, or that you can't read, as a `NOT_UNDERSTOOD` gap and not as an anchor. An anchor matches its certificate
byte for byte, so when a listed service had its certificate reissued under the same name and key, send the new one too.

> Important: The app trusts whatever this download delivers, because nothing on the device checks the lists' own
> signatures. Fetch it over HTTPS from a server you control, and never from an address that a document or a user names.

`readEuTrustedLists` puts a list it couldn't read in `failed`. Look there before you publish the result: without
a word about it, the signers on that list read `UNTRUSTED` instead of `UNKNOWN`. Send the names to the app and answer
them as gaps, a national list only for certificates from that country. A gap in every answer turns each signer nobody
vouches for into `UNKNOWN`. Only a missing list of lists concerns every country.

For a signer the country is the one in the issuer's name, for a timestamp authority the one in its own name. The lists
write Greece as `EL` and the United Kingdom as `UK`, where certificates say `GR` and `GB`, so map those two first.

What you set with `setTrust` stays until you set something else, however old it gets. Fetch it again
about once a day, and call `setTrust` with the new certificates, which checks open documents again.
Past the list's own next-update date, stop vouching from it and report a gap with `OUT_OF_DATE`. Do the same six months
after the list was issued, even when that date is later, so keep the issue date beside your copy. The viewer applies
neither rule itself. An old copy is a risk and not only stale: it can miss that a provider was withdrawn, and keep
vouching for it.

From Adobe's list, send only the entries marked as a root as `anchors`. Send the others as `candidates` and again as
`restrictions`: leave them out, and a path through one isn't held to its limits. An entry with
anything in `notUnderstood` has a limit you can't pass on, so it vouches for nobody. When its key belongs to a certificate
on the signer's way, answer with no anchors and a `NOT_UNDERSTOOD` gap. Don't only leave it out: a path through it would
then lose the limit. When only its name is that of an issuer on the way, leave it out and report the same gap. Every other entry vouches for `SIGNATURES` and
`TIMESTAMPS`, and for `CERTIFICATION` only when Adobe allows it for certified documents. When an entry has certificate
policies, copy them into `policies`, with `SignaturePoliciesOn.SIGNER` if it says `nonExplicitProcessing` and `PATH`
otherwise. Adobe's files name no next update, so stop vouching from one 30 days after Adobe signed it, as
EmbedPDF's own list package does.

## See what changed since a signature

<!-- sample: Signatures.kt#changes -->
```kotlin
val signatures = viewer.signatures(document)
signatures.refresh()
val first = signatures.signatures().firstOrNull() ?: return null
val analysis = signatures.analyzeChanges(since = first.index.toInt())
println("${analysis.verdict} after ${first.fieldName}")
// The change that decided it.
analysis.primary?.let { println("${it.rule}: ${it.detail.orEmpty()}") }

// The file exactly as the signature sealed it: open it, or keep it as evidence.
return if (signatures.canReadRevision()) signatures.readRevision(first.field) else null
```

| `verdict` | What it means |
|---|---|
| `UNCHANGED` | Nothing changed. |
| `PERMITTED` | Something did, and the signature allows it, such as a filled field or another signature. |
| `FORBIDDEN` | A change it doesn't allow. |
| `INDETERMINATE` | Part of the file couldn't be read, so nobody can tell. |

`readRevision` returns a complete PDF, which you can open like any other, and needs `doc.download`. It takes a signature
field, so only a revision that a signature seals can be read.
There's no call for the raw signature bytes or the digest: take them from that revision with
`byteRange`, if you run your own verifier.

### What signatures still allow

`protection()` answers two questions. `enforced` is what the viewer refuses: a level when a
certification or a field lock sets one, else `null`. `judged` is what keeps the signatures valid,
and is `null` only when nothing is signed. After an ordinary signature `enforced` is `null` and
`judged` is `ANNOTATE`: the viewer lets you rotate a page, and the signature breaks. `LTA` means
nothing may change, `FILL` filling in and signing, `ANNOTATE` also comments. `fieldLocks` lists the
locks and `certification` the certifying signature.

A signed document always refuses `SaveMode.REWRITE`, with `permission-denied`. You can't turn
protection off in the native viewer.

## Keep a person's signature for next time

A person's marks are stamps in a library of the kind `signatures`. Add `annotation()` and
`stamp(StampConfig())` to the config. `strokes` are in points from the drawing's top left.

<!-- sample: Signatures.kt#personal-marks -->
```kotlin
val stamps = viewer.stamps()
val library = stamps.createLibrary(name, StampCreateLibraryOptions(kind = "signatures"))
val signature = stamps.createAsset(
    StampAddAssetInput(
        libraryId = library,
        label = "Signature",
        kind = StampAssetKind.SIGNATURE,
        mark = StampMarkInk(strokes = strokes, color = "#1a237e", strokeWidth = 2.0),
    ),
)
stamps.createAsset(
    StampAddAssetInput(
        libraryId = library,
        label = "Initials",
        kind = StampAssetKind.INITIALS,
        mark = StampMarkText(text = initials, fontFamily = "times-italic", color = "#1a237e", fontSize = 24.0),
    ),
)
```

List them for a picker with `stamps().libraries(kinds = listOf("signatures"))` and
`assets(StampAssetFilter(libraryId = library))`. An asset's `kind` tells the two apart, `SIGNATURE` or `INITIALS`, and one
library per person keeps their pair together under its name. Libraries live as long as the viewer unless you
[keep them on disk](annotations.md#place-a-stamp). `FileStampLibraryStore` doesn't encrypt them, and
a signature is worth protecting, so choose the directory with care.

<!-- sample: Signatures.kt#use-mark -->
```kotlin
if (field != null) {
    // Signs, draws or asks, by the signature mode.
    viewer.signatures(document).place(SignatureMarkAsset(assetId), SignaturePlaceTargetField(field))
} else {
    // A tap decides: into the signature or image field under it, or else a stamp on the page. It stays
    // armed until a field takes it, and a signing that fails after a tap reports nothing.
    viewer.stamps().arm(assetId, document)
}
```

`SignaturePlaceTargetFree` with a `page` and a point, `at`, puts the mark on the page as a stamp instead, centered there. A
library mark needs the stamp plugin for that, and bytes of your own the annotation plugin.

With an armed mark, a tap on a signature field signs, draws or asks, by the
[signature mode](forms-and-signatures.md#draw-a-signature-without-a-certificate), and the mark is put
away. The tool from before is active again then, so the form can be filled in at once. A tap on an image field puts it in
as the picture. A tap on a field that's signed or isn't the
user's does nothing, and the mark stays armed, so the next tap can hit the right one. A tap on an annotation selects it. Anywhere else it becomes a stamp, and the mark stays armed for the next tap until you call
`stamps().disarm(document)`. Arming needs the right to create annotations,
which a signer with only their own fields doesn't have; `place` into a field doesn't need it. A touch screen shows nothing
of where the mark will land before the tap, so highlight the field yourself, or ask before you place.

> Important: Your app isn't told when a tap with an armed mark fails to sign, for instance because the key
> needs the user to authenticate or the timestamp authority doesn't answer. The mark is put away, and no
> exception or event arrives. To sign with a certificate, let the user choose the field and call `place`, which
> throws.

Tapping a signed field doesn't show its details in the reader. If the user may sign the field and
nothing locks it, the tap makes it the target, as for an empty one, so check
`signature(field)?.signed` before you ask for a mark. To show the details, do it there, or use your own
list of signatures. `requestInspection(field)` sends `SignatureEventInspectionRequested` to whichever
part of your app shows them.

## Reference

### Events

| Event from `observeEvents()` | When |
|---|---|
| `SignatureEventSigned` | A field was signed, or a document timestamp was added. |
| `SignatureEventFilled`, `SignatureEventCleared` | A mark was drawn in or taken out. An undo sends neither. |
| `SignatureEventValidated` | Current verdicts are ready. |
| `SignatureEventProtectionChanged` | What the signatures allow changed. |
| `SignatureEventInvalidationPredicted` | An unsaved edit would break a signature. |
| `SignatureEventTargetChanged` | A field became the target of the next mark, or `null`. |
| `SignatureEventSignRequested` | A mark was placed and your app decides, in `ASK` mode or to offer a certification. |
| `SignatureEventInspectionRequested` | Your app called `requestInspection`. |

`SignatureEventValidated` carries the `verdicts` and the `documentVerdict`, so you need no second call. Storing validation
data sends no event of its own, but the check that follows it sends this one: refresh what you show about `longTerm` then.
`SignatureEventFilled` also comes when `place` puts a mark in an image field, so check the field's family before you treat it
as a drawn signature.

`isBusy()`, `hasPendingVerdicts()` and `pending()` change without an event. Read them again when
`viewer.observeStateRevisions()` emits, for instance to turn an editor off while a signing waits.

### Settings

Set them in `SignatureConfig`, change them with `updateSettings(SignatureSettingsPatch(...))` and go
back with `resetSettings()`. A patch keeps what you leave out, and `clearRevocation` and its like
remove a value. `settings()` says whether an authority or route is set but doesn't return its URL or
headers.

| Setting | What it does |
|---|---|
| `mode` | [What a mark does in a field](forms-and-signatures.md#draw-a-signature-without-a-certificate). `SIGN` by default. |
| `allowCertify` | Whether your UI offers certifying: `canCertify()` needs it, and in `SIGN` mode `place` asks your app before the first signature. Off by default. It doesn't stop `sign` with `certify`; leaving out `doc.sign.certify` does. Neither stops a [field that asks for a certification](#choose-what-a-signing-does). |
| `timestampAuthority` | Timestamps every signature. |
| `revocation` | Stores validation data after each signing. |
| `documentTimestamp` | Timestamps the document after that. Needs `timestampAuthority`. Off by default. |
| `validationRevocation` | Asks for missing answers when checking. |

There's no timestamp authority and neither route until you set one.

### Permissions

| Permission | What it allows | Ask with |
|---|---|---|
| `doc.sign` | Signing any field, or drawing a mark in it | `canSign(field)`, `canFill(field)` |
| `fields:sign:group=buyer` | The same for one group's fields | `canSign(field)`, `canFill(field)` |
| `doc.sign.certify` | Certifying | `canCertify()` |
| `doc.sign` | Adding validation data | `canAddValidationInfo()` |
| `doc.download` | Reading a signed revision | `canReadRevision()` |
| `doc.forms.read` | `refresh()`, `validate()`, `analyzeChanges()`, and every list of signatures and verdicts | `status()`, which is then `FORBIDDEN` |

`doc.sign` doesn't bring `doc.forms.read`, so list both. With `doc.sign` alone the lists stay empty and `canSign`
answers `false`. A `fields:sign:group=` entry brings it along.

If the scope has any `fields:sign` entry, those alone decide which fields the user signs, and
`doc.sign` next to them adds only validation data. See
[Permissions](concepts.md#permissions) for the scope itself.

## Test signing without a certificate authority

The library has no test authority, test signer or test trust list. Make a self-signed certificate
that allows digital signatures, pass its key and chain to
[`AndroidKeyStoreSigner(privateKey, certificates)`][`AndroidKeyStoreSigner`], and put the same
certificate in [`TrustAnchors`]. A self-signed certificate you list is trusted as it is, so the
signature reads `VALID`, and revocation `GOOD` with no answer. Leave it out of the anchors to see
`VALID_UNTRUSTED`. For lists, answer from `foreignTrust` with fixed certificates and gaps.

For failures and for the revocation route, implement `SignatureTransport` with stored replies. A
stored revocation answer works until it expires. A timestamp can't be stored: each request carries a
new random number that the reply must repeat, so send those to a test RFC 3161 authority.

To check only a certificate's path, you need a signature made with it: there's no call for the path
alone.

[`AndroidKeyStoreSigner`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-android-key-store-signer/index.html
[`TrustAnchors`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-trust-anchors/index.html
