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
        // The fields load in the background. Wait for them.
        await form.RefreshAsync();

        foreach (var field in await form.GetFieldsAsync())
        {
            Console.WriteLine($"{field.Name} ({field.Family}){(field.Required ? ", required" : "")}");
        }

        // Address a field by its fully qualified name, or by its object number.
        var name = new FormFieldRef.Fqn("applicant.name");
        var result = await form.SetValueAsync(name, new FormValueInput.Value("Sample Applicant"));
        Console.WriteLine(result.Status);

        await form.SetValueAsync(new FormFieldRef.Fqn("agree"), new FormValueInput.Checked(true));
        await form.SetValueAsync(new FormFieldRef.Fqn("country"), new FormValueInput.Value("NZ"));
        #endregion
    }

    public static async Task Batch(FormCapability form)
    {
        #region batch
        FormBatchResult batch = await form.SetValuesAsync(
        [
            new(new FormFieldRef.Fqn("applicant.name"), new FormValueInput.Value("Dana Smith")),
            new(new FormFieldRef.Fqn("languages"), new FormValueInput.SelectedValues(["en", "nl"])),
            // Clear a field.
            new(new FormFieldRef.Fqn("applicant.notes"), new FormValueInput.Value(null)),
        ]);
        foreach (var failure in batch.Failed) Console.WriteLine($"{failure.FieldRef}: {failure.Error.Message}");
        #endregion
    }

    public static async Task Widgets(FormCapability form, FormFieldRef name)
    {
        #region widgets
        if (await form.GetFieldAsync(name) is { Detail: FormFieldDetail.Text text })
        {
            Console.WriteLine($"{text.Value} (at most {text.MaxLength?.ToString() ?? "any number of"} characters)");
        }

        foreach (var widget in await form.GetWidgetsAsync(name))
        {
            Console.WriteLine($"page {widget.Page.PageObjectNumber}, {widget.Bounds}");
        }
        #endregion
    }

    public static async Task Picture(FormCapability form, FormFieldRef photo, byte[] png)
    {
        #region picture
        await form.SetFieldImageAsync(photo, png);

        // Take it out again.
        await form.SetFieldImageAsync(photo, null);
        #endregion
    }

    public static async Task Check(FormCapability form)
    {
        #region check
        FormValuesValidation check = await form.ValidateValuesAsync();
        Console.WriteLine($"{check.Required.Count - check.Missing.Count} of {check.Required.Count} required fields filled in");
        foreach (var invalid in check.Invalid) Console.WriteLine($"{invalid.Field.Name}: {invalid.Message}");

        if (check.Missing is [var first, ..])
        {
            bool moved = await form.FocusAsync(first.FieldRef);
        }
        #endregion
    }

    public static async Task Controls(FormCapability form, PageRef page)
    {
        #region controls
        foreach (var item in await form.GetFillItemsAsync(page))
        {
            string control = item.Control switch
            {
                FormFillControl.Text { Multiline: true } => "a text box of several lines",
                FormFillControl.Text => "a text box",
                FormFillControl.Toggle { Radio: true } => "a radio button",
                FormFillControl.Toggle => "a check box",
                FormFillControl.Choice { List: true } => "a list",
                FormFillControl.Choice => "a drop-down",
                FormFillControl.Image => "a picture box",
                FormFillControl.Signature => "a signature box",
                _ => "a button",
            };
            Console.WriteLine($"{item.Label}: {control} at {item.Bounds}, enabled: {!item.Disabled}");
        }
        #endregion
    }

    #region focus-target
    public sealed class FocusTarget(SynchronizationContext ui, Action<bool> focusControl) : IFormFocusTarget
    {
        public bool Focus(bool select)
        {
            // Called on the kernel thread: hand over to the UI thread and return.
            ui.Post(_ => focusControl(select), null);
            return true;
        }
    }
    #endregion

    public static async Task Focus(FormCapability form, FormFillItem item, FocusTarget target)
    {
        #region focus
        if (item.AnnotationRef is not { } widget) return;
        Registration attached = await form.AttachFocusTargetAsync(widget, target);

        // In your control's own focus events:
        await form.NotifyWidgetEventAsync(item.FieldRef, widget, FormWidgetEvent.Focus);
        await form.NotifyWidgetEventAsync(item.FieldRef, widget, FormWidgetEvent.Blur);

        // For Tab and Shift+Tab, and a button that goes to the next empty field:
        await form.FocusNextAsync();
        await form.FocusNextAsync(new FormFocusNextOptions { Backward = true });
        await form.FocusNextAsync(new FormFocusNextOptions { Empty = true, Wrap = true });

        // When the control goes away:
        attached.Unregister();
        #endregion
    }

    public static async Task Autosave(FormCapability form, Func<string, Task> save, CancellationToken cancellationToken)
    {
        #region autosave
        await foreach (var e in form.ObserveEvents(cancellationToken))
        {
            switch (e)
            {
                case FormEvent.ValueChanged:
                    await save(await form.ExportValuesAsync());
                    break;
                case FormEvent.ValidationRejected rejected:
                    Console.WriteLine($"{rejected.Field.Name}: {string.Join(" ", rejected.Messages)}");
                    break;
            }
        }
        #endregion
    }

    public static async Task Settings(FormCapability form)
    {
        #region settings
        await form.UpdateSettingsAsync(new FormSettingsPatch
        {
            Fields = new FormFieldSettingsPatch { Required = "#dc2626" },
            // Take input in these kinds only. Your code still fills in the others.
            Fillable = new FormFillable.Kinds([FormFieldFamily.Text, FormFieldFamily.Checkbox]),
        });
        #endregion
    }

    public static async Task FillOnly()
    {
        #region fill-only
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Interaction()
            .Form(new FormConfig())
            .Scope(["doc.open", "doc.render", "doc.forms.read", "doc.forms.fill"])
            .Identity(new SyncIdentity("u_381") { DisplayName = "Dana Smith" })
            .Build());
        #endregion
    }

    #region kiosk
    /// <summary>One form, filled in by one person after another, in a viewer with the scope above.</summary>
    public sealed class FormKiosk(PdfViewer viewer, byte[] blankForm, Func<string, Task> send)
    {
        readonly SemaphoreSlim turn = new(1, 1); // one start or submit at a time
        DocumentInfo? document;

        /// <summary>The form on screen: draw its controls from here.</summary>
        public FormCapability? Form { get; private set; }

        /// <summary>Shows an empty form. Closing the one before drops everything typed in it.</summary>
        public async Task StartAsync()
        {
            await turn.WaitAsync();
            try { await OpenBlankAsync(); }
            finally { turn.Release(); }
        }

        async Task OpenBlankAsync()
        {
            Form?.Dispose();
            Form = null;
            if (document is { } last)
            {
                document = null;
                await viewer.CloseAsync(last);
            }

            document = await viewer.OpenAsync(blankForm);
            Form = await viewer.GetFormAsync(document);
            await Form.RefreshAsync();
        }

        /// <summary>Sends the answers and starts over, or moves to what's still wrong and answers false. Also false while another call runs.</summary>
        public async Task<bool> SubmitAsync()
        {
            // A second tap must not send the next person's empty form.
            if (!await turn.WaitAsync(0)) return false;
            try { return await SendAsync(); }
            finally { turn.Release(); }
        }

        async Task<bool> SendAsync()
        {
            if (Form is not { } form) return false;

            FormValuesValidation check = await form.ValidateValuesAsync();
            // A read-only field isn't the visitor's to fill in.
            FormField? wrong = check.Missing.FirstOrDefault(field => !field.ReadOnly) ?? check.Invalid.FirstOrDefault()?.Field;
            if (wrong is not null)
            {
                await form.FocusAsync(wrong.FieldRef);
                return false;
            }

            // When sending throws, the answers are still on screen to try again.
            await send(await form.ExportValuesAsync());
            await OpenBlankAsync();
            return true;
        }
    }
    #endregion

    public static async Task Prefill(FormCapability form)
    {
        #region prefill
        FormPrefillResult prefilled = await form.PrefillAsync();
        Console.WriteLine($"{prefilled.Applied.Count} fields filled in");
        #endregion
    }

    public static async Task Values(FormCapability form)
    {
        #region values
        // Every exportable value as JSON, and the same JSON set back.
        string values = await form.ExportValuesAsync();
        FormBatchResult result = await form.ImportValuesAsync(values);
        foreach (var skip in result.Skipped) Console.WriteLine($"{skip.Name} left alone: {skip.Reason}");

        await form.ResetAsync();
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
