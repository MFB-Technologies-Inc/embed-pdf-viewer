using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>
/// The 2026-12-01 catch-up's form surface (CU-C7), through the native engine:
/// repeating a field onto more pages as boxes or as fields (#1190, D-1),
/// whether a field can be repeated, and a toggle field's <c>HasValuesList</c>.
/// </summary>
public sealed class FormRepeatTests
{
    static async Task<(PdfViewer Viewer, DocumentInfo Document, FormCapability Form, IReadOnlyList<PageRef> Pages)> Opened()
    {
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions { Interaction = true, Annotation = "", Form = new FormConfig(), History = true });
        var document = await viewer.OpenAsync(Fixture.Data("report"));
        var form = await viewer.GetFormAsync(document);
        await form.RefreshAsync();
        var pages = (await viewer.GetPagesAsync(document)).Select(p => p.Page).ToList();
        return (viewer, document, form, pages);
    }

    static FormCreateFieldInput Field(FormFieldFamily family, string name, PageRef page, double y) =>
        new(family, name, page, new PdfRect(40, y, 90, 30));

    [Fact]
    public async Task ATextFieldRepeatsOntoEveryPageAsBoxesAndUndoes()
    {
        var (viewer, document, form, pages) = await Opened();
        await using var _v = viewer;
        Assert.True(pages.Count > 2);
        var text = await form.CreateAsync(Field(FormFieldFamily.Text, "repeat_me", pages[0], 60));
        Assert.True(await form.CanRepeatAsync(text.FieldRef));
        var result = await form.RepeatAsync(text.FieldRef, new FormRepeatOptions(new FormRepeatPages.All()) { As = FormRepeatAs.Boxes });
        Assert.Equal(pages.Count - 1, result.Widgets.Count);
        Assert.Equal(pages.Count, Assert.Single(result.Fields).Widgets.Count);
        Assert.Equal("[]", result.DroppedJson);
        Assert.Equal(pages.Count, (await form.GetFieldAsync(text.FieldRef))!.Widgets.Count);
        using var history = await viewer.GetHistoryAsync(document);
        await history.UndoAsync();
        var widgets = (await form.GetFieldAsync(text.FieldRef))!.Widgets.Count;
        for (var i = 0; i < 250 && widgets != 1; i++)
        {
            await Task.Delay(20);
            widgets = (await form.GetFieldAsync(text.FieldRef))!.Widgets.Count;
        }
        Assert.Equal(1, widgets);
    }

    [Fact]
    public async Task AnImageFieldRepeatsAsFieldsOntoTheListedPages()
    {
        var (viewer, _, form, pages) = await Opened();
        await using var _v = viewer;
        var photo = await form.CreateAsync(Field(FormFieldFamily.Pushbutton, "photo", pages[0], 100) with { TakesImage = true });
        PageRef[] listed = [pages[1], pages[2]];
        var result = await form.RepeatAsync(photo.FieldRef, new FormRepeatOptions(new FormRepeatPages.Listed(listed)) { As = FormRepeatAs.Fields });
        Assert.Equal(2, result.Fields.Count);
        Assert.Equal(2, result.Widgets.Count);
        foreach (var (copy, page) in result.Fields.Zip(listed))
        {
            Assert.NotEqual(photo.FieldRef, copy.FieldRef);
            Assert.Equal(page, Assert.Single(copy.Widgets).Page);
            Assert.Equal(new FormFieldDetail.Pushbutton(false, true), copy.Detail);
        }
    }

    [Fact]
    public async Task ASignatureFieldCannotRepeatAndARadioGroupSaysWhetherItListsItsValues()
    {
        var (viewer, _, form, pages) = await Opened();
        await using var _v = viewer;
        var signature = await form.CreateAsync(Field(FormFieldFamily.Signature, "sign_here", pages[0], 140));
        Assert.False(await form.CanRepeatAsync(signature.FieldRef));
        var refused = await Assert.ThrowsAsync<PdfException>(() => form.RepeatAsync(signature.FieldRef, new FormRepeatOptions(new FormRepeatPages.All())));
        Assert.Equal(PdfErrorCode.InvalidInput, refused.Code);
        var radio = await form.CreateAsync(Field(FormFieldFamily.Radio, "choice", pages[0], 180) with { ExportValue = "A" });
        // A group made here names its values by its buttons' on-states.
        Assert.False(Assert.IsType<FormFieldDetail.Radio>(radio.Detail).HasValuesList);
    }

    [Fact]
    public void RepeatNeedsItsPagesNamed()
    {
        // Upstream's `pages` is required: no default for the options, no options without pages.
        var repeat = typeof(FormCapability).GetMethod(nameof(FormCapability.RepeatAsync))!;
        var options = repeat.GetParameters().Single(p => p.ParameterType == typeof(FormRepeatOptions));
        Assert.False(options.HasDefaultValue);
        Assert.Null(typeof(FormRepeatOptions).GetConstructor(Type.EmptyTypes));
        Assert.Equal([typeof(FormRepeatPages)], typeof(FormRepeatOptions).GetConstructors()
            .Where(c => c.GetParameters().All(p => p.ParameterType != typeof(FormRepeatOptions)))
            .Single().GetParameters().Select(p => p.ParameterType));
    }

    [Fact]
    public async Task RepeatWithoutPagesThrowsBeforeAnythingIsSent()
    {
        var (viewer, _, form, pages) = await Opened();
        await using var _v = viewer;
        var text = await form.CreateAsync(Field(FormFieldFamily.Text, "repeat_me", pages[0], 60));
        await Assert.ThrowsAsync<ArgumentNullException>(() => form.RepeatAsync(text.FieldRef, null!));
        await Assert.ThrowsAsync<ArgumentNullException>(() => form.RepeatAsync(text.FieldRef, new FormRepeatOptions(null!)));
        Assert.Single((await form.GetFieldAsync(text.FieldRef))!.Widgets);
    }
}
