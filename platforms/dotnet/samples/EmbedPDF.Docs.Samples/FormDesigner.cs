using EmbedPDF;

namespace DocsSamples;

public static class FormDesigner
{
    #region designed-fields
    /// <summary>What to draw over one box in design mode. The colors are CSS colors.</summary>
    /// <param name="Bounds">Where the box stands, in page points.</param>
    /// <param name="Item">Its <c>Frame</c> and <c>Rotation</c>, for a turned box, and its <c>Label</c>.</param>
    /// <param name="Tint">Fill the box with this color, <paramref name="Strength"/> strong.</param>
    /// <param name="Edge">Draw a thin line around the box in this color.</param>
    /// <param name="Placeholder">Write this text in the box.</param>
    public sealed record DesignedField(
        PdfRect Bounds, FormFillItem Item, string? Tint, double Strength, string? Edge, RecordPlaceholder? Placeholder);

    /// <summary>The boxes of a page as a designer should see them; none outside design mode.</summary>
    public static async Task<IReadOnlyList<DesignedField>> DesignedFieldsAsync(
        FormCapability form, AnnotationCapability annotations, PageRef page)
    {
        var fields = new List<DesignedField>();
        if (!await form.IsDesigningAsync()) return fields;

        foreach (var item in await form.GetFillItemsAsync(page))
        {
            // ListAsync leaves form boxes out, so ask for each one.
            if (item.AnnotationRef is not { } widget || await annotations.GetAsync(widget) is not { } box) continue;

            // Without a border or a tint the page shows nothing here. An outline with no color takes yours.
            string? edge = box.Accent?.Color ?? (box.Outline is { } outline ? outline.Color ?? "#2563eb" : null);
            fields.Add(new(box.Rect, item, box.Accent?.Color, box.Accent?.Strength ?? 0, edge, box.Placeholder));
        }
        return fields;
    }
    #endregion

    #region designer
    /// <summary>The state behind a form designer. Your buttons and panels call it and show what it reports.</summary>
    public sealed class Designer(PdfViewer viewer, FormCapability form, InteractionCapability interaction)
    {
        /// <summary>The palette: a button per tool, with the text to show on it.</summary>
        public static IReadOnlyList<(ToolId Tool, string Text)> Palette { get; } =
        [
            (ToolId.FormEdit, "Select"), (ToolId.FormText, "Text"), (ToolId.FormCheckbox, "Check box"),
            (ToolId.FormRadio, "Radio button"), (ToolId.FormCombobox, "Drop-down"), (ToolId.FormSignature, "Signature"),
        ];

        /// <summary>The switch between designing and filling in.</summary>
        public Task SetDesigningAsync(bool on) =>
            on ? interaction.ActivateToolAsync(ToolId.FormEdit) : interaction.ActivateDefaultToolAsync();

        /// <summary>A palette button.</summary>
        public Task PickAsync(ToolId tool) => interaction.ActivateToolAsync(tool);

        /// <summary>
        /// Calls <paramref name="show"/> now and after every change, until you cancel: whether the switch is on,
        /// the tool whose button to mark, and the field for your settings panel, null unless one field is selected.
        /// </summary>
        public async Task FollowAsync(Func<bool, ToolId, FormField?, Task> show, CancellationToken stop = default)
        {
            // Turning or restyling a box sends no event, so follow the viewer's state instead.
            var changes = viewer.ObserveStateRevisions(stop);
            await ShowAsync();
            await foreach (var _ in changes) await ShowAsync();

            async Task ShowAsync() =>
                await show(await form.IsDesigningAsync(), await interaction.GetActiveToolIdAsync(), await form.GetSelectedFieldAsync());
        }
    }
    #endregion
}
