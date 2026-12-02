using EmbedPDF;

namespace DocsSamples;

public static class FormsAndSignatures
{
    public static async Task Options()
    {
        #region options
        // Form needs Interaction; Signature needs Interaction and Form.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Interaction()
            .Form(new FormConfig())
            .Signature(new SignatureConfig())
            .Build());
        #endregion
    }

    public static async Task Fill(PdfViewer viewer, DocumentInfo document)
    {
        #region fill
        using var form = await viewer.GetFormAsync(document);

        foreach (var field in await form.GetFieldsAsync())
        {
            Console.WriteLine($"{field.Name} ({field.Family}){(field.Required ? ", required" : "")}");
        }

        // Address a field by its fully qualified name, or by its object number.
        var name = new FormFieldRef.Fqn("applicant.name");
        var result = await form.SetValueAsync(name, new FormValueInput.Value("Ada Lovelace"));
        Console.WriteLine(result.Status);

        await form.SetValueAsync(new FormFieldRef.Fqn("agree"), new FormValueInput.Checked(true));
        await form.SetValueAsync(new FormFieldRef.Fqn("country"), new FormValueInput.SelectedValues(["NZ"]));
        #endregion
    }

    public static async Task Values(FormCapability form)
    {
        #region values
        // Every exportable value as JSON, and the same JSON set back.
        string values = await form.ExportValuesAsync();
        await form.ImportValuesAsync(values);

        await form.ResetAsync();
        #endregion
    }

    public static async Task Sign(PdfViewer viewer, DocumentInfo document, string pfxPath, string pfxPassword)
    {
        #region sign
        using var signatures = await viewer.GetSignaturesAsync(document);

        // The signer holds the private key. Pass it to the call, or set one for every document
        // with viewer.SetSigner.
        using var signer = X509CertificateSigner.FromPkcs12File(pfxPath, pfxPassword);
        var completion = await signatures.SignAsync(new SignatureSignInput(new FormFieldRef.Fqn("Signature1")), signer);
        Console.WriteLine($"{completion.Status}: {completion.Signature.FieldName}");

        // Save a signed document incrementally: that keeps every signature valid, and a rewrite
        // of a signed document is refused.
        byte[] signed = await viewer.SaveAsync(document, SaveMode.Incremental);
        #endregion
    }

    public static async Task Validate(PdfViewer viewer, SignatureCapability signatures, IEnumerable<string> trustedPem)
    {
        #region validate
        // The anchors validation trusts. Without them every verdict tops out at ValidUntrusted.
        viewer.SetTrust(TrustAnchors.FromPem(trustedPem));

        foreach (var verdict in await signatures.ValidateAsync())
        {
            Console.WriteLine($"{verdict.Signature.FieldName}: {verdict.Summary}, integrity {verdict.Integrity}, trust {verdict.Trust}");
        }
        #endregion
    }
}
