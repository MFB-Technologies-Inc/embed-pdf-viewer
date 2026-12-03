# Forms and signatures

The `Form` plugin reads and fills a document's form fields, and `Signature` signs and validates
its signature fields. `Form` needs `Interaction`, and `Signature` needs both:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#options)]

The rest of the examples take `viewer`, a viewer started with those options, and `document`, an
open <xref:EmbedPDF.DocumentInfo>.

## Fill a form

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#fill)]

A <xref:EmbedPDF.FormFieldRef> names a field by its fully qualified name, the dotted path a form
designer gave it, or by its object number. The value you set matches the field's family: text for
a text field, `Checked` for a check box, `SelectedValues` for a list or combo box. To set several
fields as one change, use `SetValuesAsync`.

The field names here, `applicant.name`, `agree` and `country`, are examples. List the fields of
your own document with `GetFieldsAsync` to find its names.

## Export and import values

Here `form` is the <xref:EmbedPDF.FormCapability> from above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#values)]

`ExportValuesAsync` writes every exportable value as JSON, and `ImportValuesAsync` takes the same
JSON back, so you can keep a user's answers apart from the PDF and fill a fresh copy later.
`ResetAsync` returns every field to its default, or only the fields you name.

## Sign

Here `pfxPath` is a PKCS #12 file holding a certificate and its private key, and `pfxPassword`
its password:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#sign)]

The signer holds the private key. Pass one to `SignAsync`, or set one
for every document with <xref:EmbedPDF.PdfViewer.SetSigner*>. <xref:EmbedPDF.X509CertificateSigner>
signs with a certificate you load. For a key in a hardware token or a remote service, implement
<xref:EmbedPDF.ISignatureSigner>: its `SignAsync` runs on the thread pool, so it may take its
time.

When the signer throws, `SignAsync` fails with the signer's own error and leaves nothing pending.

> [!IMPORTANT]
> Save a signed document with `SaveMode.Incremental`. An incremental save appends after the signed
> bytes. Each signature still needs to pass validation, including any limits on later changes.
> A signed document refuses `SaveMode.Rewrite` with `permission-denied`.

## Validate

Here `signatures` is the <xref:EmbedPDF.SignatureCapability> from above, and `trustedPem` the PEM
text of the certificates you trust:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/FormsAndSignatures.cs#validate)]

Each verdict reports the document's integrity since signing and the signer's trust separately,
and sums them up in `Summary`.

> [!NOTE]
> Without trust anchors, a good signature tops out at `SignatureSummary.ValidUntrusted`: the bytes
> are intact, but the viewer can't tell who signed them. Set anchors with
> <xref:EmbedPDF.PdfViewer.SetTrust*>, or implement <xref:EmbedPDF.ISignatureTrust> to answer
> from your own store.
