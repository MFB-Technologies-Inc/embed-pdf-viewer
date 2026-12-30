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

    public static async Task Select(FormCapability form, AnnotationCapability annotations, StageCapability stage, PageRef page, FormField field)
    {
        using var selection = annotations.GetSelection();

        #region field-list
        // The list, by page. A field on no page is in none of the groups.
        var byPage = (await form.GetFieldsAsync())
            .SelectMany(f => f.Widgets, (f, widget) => (Field: f, Widget: widget))
            .Where(entry => entry.Widget is { Page: not null, AnnotationRef: not null })
            .ToLookup(entry => entry.Widget.Page);

        // A click on a field of the list, in design mode: select its first box and scroll to it.
        if (field.Widgets.FirstOrDefault()?.AnnotationRef is { } box && await form.GetWidgetAnchorAsync(box) is { } anchor)
        {
            await selection.SelectAsync([box]);
            await stage.RevealAsync(anchor.Page, new StageRevealOptions { Rect = anchor.Bounds });
        }
        #endregion

        #region select-new
        // A field made from code isn't selected. In design mode, select its box, or one you added.
        var made = await form.CreateAsync(new FormCreateFieldInput(FormFieldFamily.Text, "reference", page, new PdfRect(72, 72, 160, 24))
        {
            Assignment = new FormFieldAssignment.Anyone(), // whoever signs first fills it in
        });
        await selection.SelectAsync(made.Widgets.Select(widget => widget.AnnotationRef).OfType<AnnotationRef>());
        #endregion

        #region duplicate-selected
        // "Duplicate" for the selected boxes: the copies stand beside them, and are selected.
        var copies = await form.DuplicateWidgetsAsync(await selection.GetRefsAsync(), new FormDuplicateOptions { Offset = new PdfPoint(12, 12) });
        await selection.SelectAsync(copies.Widgets);
        #endregion

        #region assign-selected
        // "For Dana": every selected field, in one step.
        var chosen = await form.GetSelectedFieldsAsync();
        await form.AssignAsync(chosen.Select(f => f.FieldRef), new FormFieldAssignment.Group("buyer"));
        #endregion
    }
}
