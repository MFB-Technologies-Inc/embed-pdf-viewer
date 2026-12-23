# Fill forms and handle signatures

Use [`FormCapability`] to list fields, set values, and validate them. Enable `interaction`
(the [pointer hub](plugins.md#the-pointer-hub)), then `form`, and add `signature` for [`SignatureCapability`] to work with signatures. The ready-made
[Compose reader](compose-reader.md#enable-form-input) can handle touches and editors for you.

[`FormCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-form-capability/index.html
[`SignatureCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-signature-capability/index.html

## Fill and validate fields

Build a `config` with form and signature support, then pass it to `PdfViewer`.

<!-- sample: FormsAndSignatures.kt#config -->
```kotlin
// Forms need the pointer hub; signatures need forms.
val config = ViewerConfigBuilder()
    .interaction()
    .form(FormConfig())
    .signature(SignatureConfig())
    .build()
```

In a suspend function, use the started `viewer` and open `document`. Use the names that
`form.fields()` lists to address the fields you need to change.

<!-- sample: FormsAndSignatures.kt#fill -->
```kotlin
val form = viewer.form(document)
// The fields load on demand: refresh reads them and waits.
form.refresh()
for (field in form.fields()) {
    val kind = if (field.detail is FormFieldDetailText) "text" else field.family.name.lowercase()
    println("${field.name} ($kind)${if (field.readOnly) ", read-only" else ""}")
}

// A field's full name, as `fields()` lists it, addresses it.
val result = form.setValues(
    listOf(
        FormValueEntry(FormFieldRefFqn("applicant.name"), FormValueInputValue("Example applicant")),
        FormValueEntry(FormFieldRefFqn("applicant.subscribe"), FormValueInputChecked(true)),
    ),
)
// A batch is best effort: each field is applied, skipped or failed on its own.
for (failure in result.failed) println("${failure.name}: ${failure.error.message}")
for (skip in result.skipped) println("${skip.name} skipped: ${skip.reason}")
```

`form.setValue(value, ref)` writes one field and returns it as it reads after the write. A value the
form's own validation refuses doesn't throw: the result's `status` is `FormSetValueStatus.REJECTED`
and the field keeps its old value, so check it. `setValues` doesn't run each field's keystroke and
validation scripts. Call `validateValues()` afterwards to check them.

Use the started `viewer` and open `document` in a suspend function to check required fields,
formatting, and validation scripts before exporting values as JSON by fully qualified name.

<!-- sample: FormsAndSignatures.kt#values -->
```kotlin
val form = viewer.form(document)
form.refresh()
// The form's own rules: required fields, and its format and validate scripts.
val check = form.validateValues()
if (!check.valid) {
    for (field in check.missing) println("${field.name} is required")
    for (invalid in check.invalid) println("${invalid.field.name}: ${invalid.message.orEmpty()}")
    return null
}
// Plain values by full name, as JSON; importValues takes the same.
return form.exportValues()
```

## Design fields

In a suspend function, use the started `viewer` and open `document` to add a text field to
`page`. The box is in page space. `canDesign()` says whether the document and the viewer's scope
allow it.

<!-- sample: FormsAndSignatures.kt#design -->
```kotlin
val form = viewer.form(document)
if (!form.canDesign()) return null
val field = form.create(
    FormCreateFieldInput(
        family = FormFieldFamily.TEXT,
        name = "applicant.email",
        page = page,
        bounds = Rect(x = 72.0, y = 200.0, width = 240.0, height = 24.0),
        placeholder = "name@example.com",
    ),
)
// A patch changes the members it sets and keeps the rest.
return form.update(field.fieldRef, FormFieldPatch(required = true, maxLength = 120u))
```

`form.addWidget` puts the same field on another page or in another place, and `form.delete`
removes it with every widget. `form.fieldSettings(ref)` describes a settings panel for the field,
with its current values as JSON.

For what the typed layer doesn't cover, `create`, `update` and `addWidget` also take the engine's
own JSON. In a JSON patch, a member you leave out keeps its value and an explicit `null` removes a
nullable one. A field script goes inside its event as
`{"type":"javascript","script":"event.value = 7"}`. Malformed JSON, or JSON that isn't an object,
throws `invalid-input` before anything changes.

## Sign with an Android Keystore key

Create or import a private key and certificate chain in the Android Keystore. Set the signer on
your `viewer` with the key's `alias`. Android Keystore performs the signing operation using
that key.

<!-- sample: FormsAndSignatures.kt#keystore-signer -->
```kotlin
// The alias names a key the app generated or imported into the Keystore, with its certificate chain.
// It throws `not-found` when the alias holds no private key.
viewer.setSigner(AndroidKeyStoreSigner(alias))
```

> Note: The signer shows no prompt of its own. If the key needs user authentication, authenticate
> the user before signing, or it fails with `permission-denied`. For a key that needs a prompt for
> every use, pass a `SignatureProvider` that shows a `BiometricPrompt` over the `Signature`.

Use the started `viewer` and open `document` from a suspend function after setting the signer.
The `artwork` bytes are the mark's appearance and can be PDF, PNG, or JPEG.

<!-- sample: FormsAndSignatures.kt#sign -->
```kotlin
val signatures = viewer.signatures(document)
// Reads the signature fields and waits.
signatures.refresh()
val field = signatures.unsignedFields().firstOrNull()?.field ?: return null
// The mark is the field's appearance: PDF, PNG or JPEG bytes. The signer is the viewer's, from setSigner.
val done = signatures.sign(SignatureSignInput(field = field, mark = SignatureMarkSource(artwork)))
println("signed ${done.signature.fieldName}")
// Save incrementally: a rewrite would break the signature, and a signed document refuses one.
return viewer.save(document, SaveMode.INCREMENTAL)
```

To validate signatures, pass your Android `context`, started `viewer`, and open `document` to
this suspend function. Bundle the PEM trust anchor at `trust/root-ca.pem` in your app's assets.

<!-- sample: FormsAndSignatures.kt#validate -->
```kotlin
// Without anchors a good signature reads VALID_UNTRUSTED; the system's roots aren't consulted.
val anchors = withContext(Dispatchers.IO) { TrustAnchors.fromAssets(context.assets, listOf("trust/root-ca.pem")) }
viewer.setTrust(anchors)
val signatures = viewer.signatures(document)
signatures.refresh()
for (verdict in signatures.validate()) {
    println("${verdict.signature.fieldName}: ${verdict.summary}")
}
```

`signatures.hasValidationFailed()` is true when a check failed and there are no verdicts for the
current document and trust. Call `validate()` to try again. If that call fails while there are
current verdicts, it throws and the flag stays false.

## Trust from your own server

The native viewer doesn't download or parse the EU trusted lists or the Adobe Approved Trust
List (AATL). Read them on your server instead, for example with upstream's
`readEuTrustedLists` or `trustListRoute`, and send the app the certificates to trust. Pass
them to `trustedCertificates`, which takes each certificate with the uses it may vouch for,
the signers allowed under it (`signers`, any when left out) and the name a verdict shows, and set the port with `viewer.setTrust`. Several sources combine
with `combineTrust`, and a source the app asks itself goes through `foreignTrust`.

<!-- sample: FormsAndSignatures.kt#trust-from-server -->
```kotlin
// Your server reads the lists and answers with the DER certificates to trust.
val certificates = withContext(Dispatchers.IO) { fetchAnchors() }
viewer.setTrust(
    trustedCertificates(
        certificates.map { der ->
            SignatureTrustedCertificate(der, uses = listOf(SignatureTrustUse.SIGNATURES), name = "EU trusted lists")
        },
    ),
)
val signatures = viewer.signatures(document)
signatures.refresh()
signatures.validate()
val verdict = signatures.documentVerdict()
println("${verdict?.shownSummary}, trusted through ${verdict?.decidedBy?.trustedThrough}")
```

`trustedThrough` is then a `SignatureTrustSourceApp` with the `name` you gave, not a
`SignatureTrustSourceEuTrustedList`, because the certificates came from your app.

A trust change marks the held verdicts out of date at once: `hasPendingVerdicts()` reads
true until the check that follows publishes a `Validated` event. `documentVerdict()` gives
the one summary to show for the whole file.

These anchors make a signature trusted. They don't make it qualified. Native verdicts carry
no qualified status: the native viewer doesn't run the EU qualification procedure, so
`qualification` is always `null`. Show a qualified status only where your server worked it
out.

`viewer.setTimestampTrust(port)` sets apart which timestamp authorities may timestamp what this
viewer signs, starting with the next signing. Without it the signing trust decides. Set it when
your trust holds more than your own certificates, so an authority from a list doesn't stamp your
signatures.

## Draw a signature without a certificate

To put a picture of a signature in a field and seal nothing, install the signature plugin with
`SignatureMode.VISUAL`. In a `PdfReaderModel` with `Feature.FORMS`, pass
`configure = { it.signature(SignatureConfig(mode = SignatureMode.VISUAL)) }`. A tap on a signature
box then makes that field the target, and this suspend function asks for the mark and places it.
`askForMark` returns PDF, PNG or JPEG bytes, or `null` when the user cancels.

<!-- sample: FormsAndSignatures.kt#visual-signature -->
```kotlin
// For a viewer built with .signature(SignatureConfig(mode = SignatureMode.VISUAL)).
val signatures = viewer.signatures(document)
check(signatures.mode() == SignatureMode.VISUAL)
signatures.observeEvents().collect { event ->
    // Placing a mark clears the target, which arrives as a null field.
    val field = (event as? SignatureEventTargetChanged)?.field ?: return@collect
    val mark = askForMark(field)
    if (mark == null) {
        // Without this, a second tap on the same box reports nothing.
        signatures.setTarget(null)
    } else {
        try {
            signatures.place(SignatureMarkSource(mark), SignaturePlaceTargetField(field))
        } catch (e: PdfException) {
            println("the mark wasn't placed: ${e.detail}")
            signatures.setTarget(null)
        }
    }
}
```

`SignatureMode` decides what `place` does with a mark in a field:

| Mode | A mark placed in a field |
|---|---|
| `SIGN`, the default | Signs with the viewer's signer. Without one it throws `invalid-input`. With the `allowCertify` setting on, a mark sends `SignatureEventSignRequested` instead for as long as no field in the document is signed. |
| `VISUAL` | Is drawn in, and nothing is sealed. |
| `FINISH` | Is drawn in. `finish` seals it later. |
| `ASK` | Isn't drawn. `SignatureEventSignRequested` arrives, and your app decides. |

A tap on an image field makes it the target too, and `place` puts the mark in as its picture
whatever the mode. If your form has image fields, check which kind `askForMark` was given.

`signatures.fill(field, mark)` draws a mark in whatever the mode, and `signatures.clearField(field)`
takes it out again.

> Important: A drawn mark proves nothing about who made it or whether the document changed since.
> The field still counts as unsigned: it stays in `unsignedFields()`, and `validate()` has no
> verdict for it.

## Finish a signer's part

With `SignatureMode.FINISH`, the user fills the fields and draws marks first, and one call seals
the result. Set a signer on the viewer, then use the started `viewer` and open `document` in a
suspend function.

<!-- sample: FormsAndSignatures.kt#finish -->
```kotlin
val signatures = viewer.signatures(document)
signatures.refresh()
if (!signatures.canFinish()) return null
when (val result = signatures.finish()) {
    is SignatureFinishResultSigned -> return viewer.save(document, SaveMode.INCREMENTAL)
    is SignatureFinishResultIncomplete -> {
        // Nothing was signed.
        for (field in result.missing) println("${field.name} is empty")
        for (invalid in result.invalid) println("${invalid.field.name}: ${invalid.message.orEmpty()}")
        return null
    }
}
```

A required field that's still empty, or a signature field with no mark in it, comes back in
`missing`, and nothing is signed. With the Compose form layer, call `session.form?.finish()`
instead, as [described below](#save-or-sign-with-open-editors).

## Configure signature HTTP requests

Set `viewer.setSignatureTransport(HttpSignatureTransport())` alongside your signer and trust
anchors when your signing or validation configuration uses a timestamp or revocation route. Set those routes
on `SignatureConfig`: `timestampAuthority` for timestamps, `revocation` for the answers stored in
the file after each signing, and `validationRevocation` for the lookups made whenever signatures are
checked. That includes the check when a signed document opens, not only `validate()`. Both
revocation routes need trust anchors. Without a transport every request fails with no reply, so
signing with a `timestampAuthority` fails. `SignatureSignInput` takes a timestamp authority for one
signing.
Use `viewer.setTrust(TrustAnchors.fromAssets(context.assets, listOf("trust/our-ca.pem")))`
with your asset path. The transport uses `HttpURLConnection` and sends one POST per request.
The engine handles retries, delays, status interpretation, and error text.

`timeoutMs` covers connecting, sending, and reading. A successful response larger than
`maxReplyBytes` reports `tooLarge`. A response outside the 2xx range still reports
`replied` with its status. If that response exceeds the limit, breaks off, or is still
arriving at the deadline, the body is omitted. Each request completes once.

> Note: Add the app's network permission and allow cleartext traffic to the route's host if
> you use `http://`. See [Package your app](getting-started.md#package-your-app).

## Save or sign with open editors

An open Compose field editor holds a draft. Call `session.form?.commitDrafts()` from a
coroutine before saving or exporting. It waits for each write and reads all loaded widgets
after each draft it writes. The reader flushes drafts before a new `open` or `close` replaces
the document.

For signing, call `session.form?.sign(input, signer)` or
`session.form?.finish(options, signer)`. These calls first commit the layer's drafts and
then sign. The signature capability itself flushes form plugin drafts. Compose editor
drafts reach the plugin after you commit them.

> Important: A refused draft throws `invalid-input` and appears in `lastRejection`. A failed
> write throws its own error and appears in `error`. Both keep the draft, except in a disabled
> box or on an unloaded page. Either failure stops signing before it seals anything.
