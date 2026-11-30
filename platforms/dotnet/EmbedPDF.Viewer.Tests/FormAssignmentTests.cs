using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>
/// The 2026-11-30 catch-up's form surface (CU-C8), through the native engine:
/// a field's assignment (#1166), placeholder (#1173), lock (#1168) and image
/// field (#1177); assigning fields and the design assignment; design mode and
/// the layer's mode; the purposes; the value checks and prefill; a picture put
/// into an image field through the plugin (#1178); the new look settings and
/// settings controls; and a lent widget's placeholder and outline.
/// </summary>
public sealed class FormAssignmentTests
{
    static async Task<(PdfViewer Viewer, DocumentInfo Document, FormCapability Form, PageRef Page)> Opened()
    {
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "", Form = new FormConfig() });
        var document = await viewer.OpenAsync(Fixture.Data("report"));
        var form = await viewer.GetFormAsync(document);
        await form.RefreshAsync();
        var page = (await viewer.GetPagesAsync(document))[0].Page;
        return (viewer, document, form, page);
    }

    static FormCreateFieldInput Field(FormFieldFamily family, string name, PageRef page, double y, double height = 24) =>
        new(family, name, page, new PdfRect(40, y, 120, height));

    static readonly FormFieldAssignment Anyone = new FormFieldAssignment.Anyone();
    static readonly FormFieldAssignment Unassigned = new FormFieldAssignment.Unassigned();

    [Fact]
    public async Task AssignmentPlaceholderAndImageFieldAreWrittenReadAndSaved()
    {
        var (viewer, document, form, page) = await Opened();
        await using var _v = viewer;
        var initials = await form.CreateAsync(Field(FormFieldFamily.Text, "initials", page, 60) with
        {
            Assignment = Anyone,
            Placeholder = "Your initials",
        });
        Assert.Equal(Anyone, initials.Assignment);
        Assert.Null(initials.GroupId);
        Assert.Equal("Your initials", initials.Placeholder);
        Assert.Null(initials.LockedBy);
        var dana = await form.CreateAsync(Field(FormFieldFamily.Text, "dana", page, 100) with
        {
            Assignment = new FormFieldAssignment.Group("dana"),
        });
        Assert.Equal(new FormFieldAssignment.Group("dana"), dana.Assignment);
        Assert.Equal("dana", dana.GroupId);
        var photo = await form.CreateAsync(Field(FormFieldFamily.Pushbutton, "photo", page, 140, 90) with
        {
            TakesImage = true,
            Layout = FormWidgetLayout.Image,
        });
        Assert.Equal(new FormFieldDetail.Pushbutton(false, true), photo.Detail);
        // A blank placeholder is refused.
        var blank = await Assert.ThrowsAsync<PdfException>(() =>
            form.UpdateAsync(initials.FieldRef, new FormFieldPatch { Placeholder = "  " }));
        Assert.Equal(PdfErrorCode.InvalidInput, blank.Code);
        var patched = await form.UpdateAsync(initials.FieldRef, new FormFieldPatch { Placeholder = "Initial here" });
        Assert.Equal("Initial here", patched.Placeholder);
        var cleared = await form.UpdateAsync(dana.FieldRef, new FormFieldPatch { Assignment = Unassigned });
        Assert.Equal(Unassigned, cleared.Assignment);
        var saved = await viewer.SaveAsync(document);
        var reopened = await viewer.OpenAsync(saved);
        using var again = await viewer.GetFormAsync(reopened);
        await again.RefreshAsync();
        var found = await again.GetFieldAsync(initials.FieldRef);
        Assert.Equal(Anyone, found?.Assignment);
        Assert.Equal("Initial here", found?.Placeholder);
        Assert.Equal(Unassigned, (await again.GetFieldAsync(dana.FieldRef))?.Assignment);
        Assert.Equal(new FormFieldDetail.Pushbutton(false, true), (await again.GetFieldAsync(photo.FieldRef))?.Detail);
        var none = await again.UpdateAsync(initials.FieldRef, new FormFieldPatch { Clear = [FormFieldPatchKey.Placeholder] });
        Assert.Null(none.Placeholder);
    }

    [Fact]
    public async Task FieldsAreAssignedAndTheDesignAssignmentIsSetAndAnnounced()
    {
        var (viewer, _, form, page) = await Opened();
        await using var _v = viewer;
        var field = await form.CreateAsync(Field(FormFieldFamily.Text, "name", page, 60));
        var events = form.ObserveEvents();
        Assert.Equal(Unassigned, await form.GetDesignAssignmentAsync());
        Assert.True(await form.CanAssignAsync(Anyone));
        await form.SetDesignAssignmentAsync(Anyone);
        Assert.Equal(Anyone, await form.GetDesignAssignmentAsync());
        Assert.Null(await form.GetDesignGroupAsync());
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(10));
        FormEvent.DesignGroupChanged? changed = null;
        await foreach (var e in events.WithCancellation(timeout.Token))
        {
            if (e is FormEvent.DesignGroupChanged d) { changed = d; break; }
        }
        Assert.Equal(new FormEvent.DesignGroupChanged(null, Anyone), changed);
        var assigned = await form.AssignAsync([field.FieldRef], new FormFieldAssignment.Group("ari"));
        Assert.Equal(new FormFieldAssignment.Group("ari"), Assert.Single(assigned).Assignment);
        var signature = await form.CreateAsync(Field(FormFieldFamily.Signature, "sign_here", page, 120));
        var refused = await Assert.ThrowsAsync<PdfException>(() => form.AssignAsync([signature.FieldRef], Anyone));
        Assert.Equal(PdfErrorCode.InvalidInput, refused.Code);
        Assert.Equal(Unassigned, (await form.GetFieldAsync(signature.FieldRef))?.Assignment);
    }

    [Fact]
    public async Task TheLayerSaysItsModeAndTheLentWidgetItsPlaceholderAndOutline()
    {
        var (viewer, document, form, page) = await Opened();
        await using var _v = viewer;
        var field = await form.CreateAsync(Field(FormFieldFamily.Text, "initials", page, 60) with { Placeholder = "Your initials" });
        var widget = field.Widgets[0].AnnotationRef!;
        Assert.False(await form.IsDesigningAsync());
        Assert.Equal(FormLayerMode.Fill, await form.GetLayerModeAsync());
        using var interaction = await viewer.GetInteractionAsync(document);
        using var annotations = await viewer.GetAnnotationAsync(document);
        await interaction.ActivateToolAsync(ToolId.FormEdit);
        Assert.True(await form.IsDesigningAsync());
        Assert.Equal(FormLayerMode.Design, await form.GetLayerModeAsync());
        await annotations.RefreshAsync();
        var lent = await annotations.GetAsync(widget);
        Assert.Equal("Your initials", lent?.Placeholder?.Text);
        Assert.NotNull(lent?.Outline);
        var purposes = await form.GetPurposesAsync();
        Assert.Equal(
            new[] { "name", "email", "organization", "organization-title", "date-signed", "signature", "initials" },
            purposes.Select(p => p.Id));
        Assert.All(purposes, p => Assert.False(string.IsNullOrEmpty(p.Label)));
    }

    [Fact]
    public async Task ValuesAreValidatedAndPrefilled()
    {
        var (viewer, _, form, page) = await Opened();
        await using var _v = viewer;
        var field = await form.CreateAsync(Field(FormFieldFamily.Text, "email", page, 60) with { Purpose = "email" });
        await form.UpdateAsync(field.FieldRef, new FormFieldPatch { Required = true });
        var plain = await form.ValidateAsync();
        Assert.Contains(plain.Required, f => f.FieldRef == field.FieldRef);
        Assert.Contains(plain.Missing, f => f.FieldRef == field.FieldRef);
        var checkedValues = await form.ValidateValuesAsync();
        Assert.False(checkedValues.Valid);
        Assert.Equal(plain.Required.Select(f => f.FieldRef), checkedValues.Required.Select(f => f.FieldRef));
        Assert.Empty(checkedValues.Invalid);
        // The session has no identity: nothing to prefill the email with.
        var prefilled = await form.PrefillAsync();
        Assert.Empty(prefilled.Applied);
        Assert.Empty(prefilled.Failed);
    }

    [Fact]
    public async Task AnImageFieldFillsAsAnImageBoxAndTakesAPictureThroughThePlugin()
    {
        var (viewer, _, form, page) = await Opened();
        await using var _v = viewer;
        var photo = await form.CreateAsync(Field(FormFieldFamily.Pushbutton, "photo", page, 200, 90) with
        {
            TakesImage = true,
            Placeholder = "Add a photo",
        });
        var initials = await form.CreateAsync(Field(FormFieldFamily.Text, "initials", page, 60) with
        {
            Assignment = Anyone,
            Placeholder = "Your initials",
        });
        var items = await form.GetFillItemsAsync(page);
        var image = items.Single(i => i.FieldRef == photo.FieldRef);
        Assert.Equal(new FormFillControl.Image(false), image.Control);
        var text = items.Single(i => i.FieldRef == initials.FieldRef);
        Assert.Equal(Anyone, text.Assignment);
        Assert.True(text.Yours && text.Empty);
        Assert.Equal("Your initials", text.Placeholder);
        Assert.Equal("#0891b2", text.Accent?.Color);
        Assert.Equal("form.fields.anyoneTintColor", text.Accent?.Setting);
        var hit = await form.GetWidgetAtAsync(page, new PdfPoint(image.Bounds.X + 10, image.Bounds.Y + 10));
        Assert.True(hit?.ImageBox);
        var filled = await form.SetFieldImageAsync(photo.FieldRef, Fixture.Data("tiny.png"));
        Assert.Equal(new FormFieldDetail.Pushbutton(true, true), filled.Detail);
        var refused = await Assert.ThrowsAsync<PdfException>(() => form.SetFieldImageAsync(initials.FieldRef, Fixture.Data("tiny.png")));
        Assert.Equal(PdfErrorCode.InvalidInput, refused.Code);
        var emptied = await form.SetFieldImageAsync(photo.FieldRef, null);
        Assert.Equal(new FormFieldDetail.Pushbutton(false, true), emptied.Detail);
    }

    [Fact]
    public async Task TheLookSettingsChangeAndThePanelOffersAssignmentAndFormat()
    {
        var (viewer, _, form, page) = await Opened();
        await using var _v = viewer;
        var fields = (await form.GetSettingsAsync()).Fields;
        Assert.Null(fields.TintColor);
        Assert.Equal("#0891b2", fields.AnyoneTintColor);
        Assert.Equal("rgb(31 42 68 / 0.55)", fields.Placeholder);
        Assert.Null(fields.Required);
        Assert.Equal("[]", (await form.GetSettingsAsync()).ToolsJson);
        await form.UpdateSettingsAsync(new FormSettingsPatch
        {
            Fields = new FormFieldSettingsPatch { TintColor = "#123456", ClearAnyoneTintColor = true, Placeholder = "gray", Required = "crimson" },
            ToolsJson = """[{"id":"form-text","clickCreate":{"width":90,"height":20}}]""",
        });
        var settings = await form.GetSettingsAsync();
        Assert.Equal("#123456", settings.Fields.TintColor);
        Assert.Null(settings.Fields.AnyoneTintColor);
        Assert.Equal(("gray", "crimson"), (settings.Fields.Placeholder, settings.Fields.Required));
        Assert.Contains("form-text", settings.ToolsJson);
        var notAList = await Assert.ThrowsAsync<PdfException>(() => form.UpdateSettingsAsync(new FormSettingsPatch { ToolsJson = "{}" }));
        Assert.Equal(PdfErrorCode.InvalidInput, notAList.Code);
        var field = await form.CreateAsync(Field(FormFieldFamily.Text, "when", page, 60));
        var panel = await form.GetFieldSettingsAsync(field.FieldRef);
        var assignment = Assert.Single(panel!.Properties, p => p.Control == FormSettingControl.Assignment);
        Assert.Contains(Anyone, assignment.Assignments!);
        Assert.Contains(Unassigned, assignment.Assignments!);
        var format = Assert.Single(panel.Properties, p => p.Control == FormSettingControl.Format);
        Assert.Equal(new[] { "date", "time" }, format.FormatKinds!);
        Assert.NotEmpty(format.DatePatterns!);
        var placeholder = Assert.Single(panel.Properties, p => p.Key == "placeholder");
        Assert.True(placeholder.Trimmed);
        Assert.Equal(256, placeholder.MaxLength);
    }
}
