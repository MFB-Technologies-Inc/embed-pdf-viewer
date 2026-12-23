# Forms and signatures

Fill a document's form fields, design new ones, and validate and sign its signatures with a key
in the Keychain.

Here `data` holds the bytes of a PDF with a form, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/FillAForm")

## Fill a form

The form plugin needs interaction. ``PDFViewer/form(for:)`` gives you a ``FormCapability`` over
the document's AcroForm. ``FormCapability/fields(_:)`` lists the fields, and
``FormCapability/setValue(_:for:)`` writes one and answers the field and its widgets as they
read after the write. ``FormCapability/setValues(_:)`` writes several at once.

A value the form's own validation refuses comes back in the result rather than as a throw, so
check its status.

## Design fields

The typed calls create fields, add widgets and change them. For what the typed layer doesn't
cover yet, three overloads take the engine's own JSON payload:
``FormCapability/create(draftJSON:)``, ``FormCapability/update(_:patchJSON:)`` and
``FormCapability/addWidget(to:placementJSON:)``.

In a patch, a member you leave out keeps its value, and an explicit `null` removes a nullable
one. A field script is written as `{"type":"javascript","script":"event.value = 7"}` inside its
event, not in the read tree's `root` wrapper. Malformed JSON, or JSON that isn't an object,
throws ``PDFError/Code/invalidInput`` before anything changes.

``FormCapability/fieldSettings(_:)`` returns a field's settings panel: typed descriptors for its
family, with the current values as JSON.

## Validate signatures

Here `data` holds the bytes of a signed PDF, and `rootCertificateDER` is the DER encoding of the
root certificate you trust, such as your organization's:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/ValidateSignatures")

The signature plugin needs form. ``SignatureCapability/validate(_:)-(SignatureValidateRequest)``
judges every signature and answers a ``SignatureVerdict`` for each.

Trust anchors are your app's own, set with `PDFViewer.setTrust(_:)`, usually as
``TrustAnchors`` built from your organization's root certificate.

> Important: Without anchors, a good signature tops out at `.validUntrusted`. iOS can't list the
> system's root certificates (`SecTrustCopyAnchorCertificates` is macOS only), so the package
> can't validate against the system store.

What the document lets you do still follows the scope you gave the viewer.

``SignatureCapability/documentVerdict()`` reads the whole document's verdict from every signature's,
and each `.validated` event carries it too. A trust change marks every verdict pending:
``SignatureCapability/hasPendingVerdicts()`` is `true` until the check under the new trust ends with
a `.validated` event. ``SignatureCapability/hasValidationFailed()`` is `true` when a check failed and
there are no current verdicts; `validate` tries again. If a repeat check fails while the verdicts you
have are still current, they stay and the flag stays `false`.

## Trust from your own server

``TrustAnchors`` vouches for every use under the name in each certificate. To say more, build a
``SignatureTrustPort``. ``trustedCertificates(_:)`` takes your certificates, each with what it may
vouch for (`uses`), which signers may sign under it, and the `name` a verdict gives it in
`trustedThrough`. ``combineTrust(_:)`` joins ports, and ``foreignTrust(_:)`` asks a
``SignatureTrustProvider`` of yours for each check, so the anchors can come from a list your app
fetches. Set the port with `PDFViewer.setTrust(_:)`.

The EU trusted lists and Adobe's AATL are not read on the device. Read them on your server, with
upstream's `readEuTrustedLists` or behind its `trustListRoute`, and send your app the certificates
to pass to ``trustedCertificates(_:)``. A verdict then names your app as the source, not the list.

> Important: Native verdicts carry no qualified status. `qualification` is always `nil`, because
> no native trust port answers it. Use the web viewer where qualified status matters.

``PDFViewer/setTimestampTrust(_:)`` sets apart which timestamp authorities may timestamp what this
viewer seals. Without it the signing trust decides. Set it when your trust holds more than your own
certificates, so a list's authorities don't stamp your seals.

## Sign

``SignatureCapability/sign(_:with:)`` seals a field with the signer you pass, or the viewer's
from ``PDFViewer/setSigner(_:)``. ``KeychainSigner`` signs with a `SecKey` and its certificate
chain, so a Keychain or Secure Enclave key stays where it is. Build one from a `SecIdentity` your
app imported, or from a key and its certificates, leaf first.

> Note: ``KeychainSigner`` runs no Keychain query of its own and sets no access control. Any
> prompt at signing time comes from the access control the item already has.

``SignatureCapability/finish(_:with:)`` seals a signer's part as the last step of a flow where
marks were drawn in first, and ``SignatureCapability/canFinish()`` says whether a part is left
to seal. A part with a field still empty comes back as `.incomplete`, naming the fields, and
nothing is signed.

`sign` writes the form plugin's pending text before signing, and `prepareSignature` writes it
before preparing the digest. Both calls refuse if the form rejects the text. `finish` also writes
the text. If the form rejects a value, `finish` returns `.incomplete(missing:invalid:)` and adds
no signature.

> Important: The form layer in `EmbedPDFUI` keeps its own drafts, which the form plugin doesn't
> know about. Called directly, `sign` or `finish` seals the value a field held before its editor
> opened. Sign through `FormLayerModel.sign(_:with:)` or `finish(_:with:)` in `EmbedPDFModels`
> instead: each commits the drafts first, and stops before anything is sealed when one doesn't
> land.

## Draw a signature without a certificate

To put a picture of a signature in a field and seal nothing, set the mode to `.visual`:

@Snippet(path: "EmbedPDF/Snippets/FormsAndSignatures/DrawAVisualSignature")

`mark` is the bytes of a PDF or an image. In a `PDFReaderModel` reader with `.forms`, a tap on a
signature box makes that field the target, and ``SignatureCapability/events`` delivers
`.targetChanged` with it. Ask for the mark then, and pass it to
``SignatureCapability/place(_:at:)``. Placing it clears the target, which arrives as `.targetChanged`
with `nil`. When the user cancels instead, call ``SignatureCapability/setTarget(_:)`` with `nil`
yourself: a tap on the box that's already the target reports nothing.

> Important: A tap on an image field makes it the target too, and `place` puts the mark in as its
> picture whatever the mode. That's why the snippet reads the field's `family` before it asks, and
> passes over anything but a signature field. To fill image fields as well, ask for a picture there.

``SignatureMode`` decides what `place` does with a mark in a field:

| Mode | A mark placed in a field |
|---|---|
| `.sign`, the default | Signs with the viewer's signer. Without one it throws ``PDFError/Code/invalidInput`` ("no signer: set one on the viewer first"). |
| `.visual` | Is drawn in, and nothing is sealed. |
| `.finish` | Is drawn in. ``SignatureCapability/finish(_:with:)`` seals it later. |
| `.ask` | Isn't drawn. `.signRequested` arrives, and your app decides. |

``SignatureCapability/fill(_:with:)`` draws a mark in whatever the mode, and
``SignatureCapability/clearField(_:)`` takes it out again.

> Important: A drawn mark proves nothing about who made it or whether the document changed since. The
> field still counts as unsigned: it stays in ``SignatureCapability/unsignedFields()`` and
> ``SignatureCapability/validate(_:)-(SignatureValidateRequest)`` has no verdict for it.

## Timestamps and revocation

Timestamps and revocation answers come over the network, through one transport per viewer that
you set with ``PDFViewer/setSignatureTransport(_:)``. The package ships
``URLSessionSignatureTransport``. Without a transport every request fails with no reply.

The authority and the routes are data. Set them on ``SignatureConfig``, or the authority on one call
(`SignatureSignInput.timestampAuthority`):

| Member | What it's for |
|---|---|
| `timestampAuthority` | Timestamps each signature you make. |
| `revocation` | Fetches the revocation answers stored in the file right after each signing. |
| `validationRevocation` | Looks up revocation answers and missing issuer certificates whenever signatures are checked, including when a signed document opens. The answers serve that check only. |

Both revocation routes need trust anchors. Setting `revocation` alone looks nothing up when
signatures are checked.

The RFC 3161 query, retries and what a status means stay in the engine. The transport only posts:

- It makes one attempt per call.
- It holds the exchange to the request's `timeoutMs`, from connecting to the last byte.
- It stops reading a 2xx reply past `maxReplyBytes`.
- It answers every status as a reply. A status outside 2xx whose body runs long, breaks off or
  stalls is answered with no body.

> Note: On iOS, a cleartext `http://` authority or route also needs App Transport Security to
> allow it.
