using System.Globalization;
using System.Text.Json;
using EmbedPDF;

namespace DocsSamples;

public static class DesigningForms
{
    public static async Task Create(FormCapability form, PageRef page)
    {
        #region create
        var name = await form.CreateAsync(new FormCreateFieldInput(
            FormFieldFamily.Text, "applicant.name", page, new PdfRect(72, 120, 200, 24))
        {
            Purpose = "name",
            Placeholder = "Full name",
        });

        // The settings the input has no member for go in a patch.
        await form.UpdateAsync(name.FieldRef, new FormFieldPatch
        {
            Required = true,
            MaxLength = 80,
            AlternateName = "Your full name",
        });
        #endregion
    }

    public static async Task CreateJson(FormCapability form, PageRef page)
    {
        #region create-json
        // Bounds are { x, y, width, height } in page points from the top left.
        string draft = JsonSerializer.Serialize(new
        {
            kind = "text",
            name = "applicant.notes",
            multiline = true,
            widgets = new[]
            {
                new
                {
                    page = new { kind = "objectNumber", objectNumber = page.PageObjectNumber },
                    rect = new { x = 72, y = 160, width = 300, height = 80 },
                },
            },
        });
        FormField notes = await form.CreateAsync(draft);
        #endregion
    }

    public static async Task JsonFields(FormCapability form, PageRef page)
    {
        #region json-fields
        string on = $$"""{ "kind": "objectNumber", "objectNumber": {{page.PageObjectNumber}} }""";

        // A whole radio group in one step. Once a button is chosen, one always is.
        await form.CreateAsync($$"""
            {
              "kind": "radio", "name": "delivery", "noToggleToOff": true,
              "widgets": [
                { "page": {{on}}, "rect": { "x": 72, "y": 400, "width": 16, "height": 16 }, "exportValue": "mail" },
                { "page": {{on}}, "rect": { "x": 72, "y": 424, "width": 16, "height": 16 }, "exportValue": "pickup" }
              ]
            }
            """);

        // Six cells with one character in each.
        await form.CreateAsync($$"""
            {
              "kind": "text", "name": "code", "comb": true, "maxLength": 6,
              "widgets": [{ "page": {{on}}, "rect": { "x": 72, "y": 452, "width": 120, "height": 24 } }]
            }
            """);

        // A button with its text, its look and what a click does.
        await form.CreateAsync($$"""
            {
              "kind": "pushbutton", "name": "clear",
              "widgets": [{
                "page": {{on}}, "rect": { "x": 72, "y": 488, "width": 120, "height": 28 },
                "caption": "Clear the form", "fontSize": 11, "color": "#6b7280", "interiorColor": "#e5e7eb",
                "actions": { "activate": { "type": "reset-form", "fields": null, "exclude": false } }
              }]
            }
            """);
        #endregion
    }

    public static async Task Choices(FormCapability form, PageRef page)
    {
        #region choices
        var country = await form.CreateAsync(new FormCreateFieldInput(
            FormFieldFamily.Combobox, "country", page, new PdfRect(72, 260, 140, 24))
        {
            Options = [new("New Zealand", "NZ"), new("Netherlands", "NL")],
        });

        // A radio group is one field with a widget per choice.
        var plan = await form.CreateAsync(new FormCreateFieldInput(
            FormFieldFamily.Radio, "plan", page, new PdfRect(72, 300, 18, 18))
        {
            ExportValue = "monthly",
        });
        await form.AddWidgetAsync(plan.FieldRef, new FormWidgetPlacement
        {
            Page = page,
            Bounds = new PdfRect(172, 300, 18, 18),
            ExportValue = "yearly",
        });
        #endregion
    }

    public static async Task Image(FormCapability form, PageRef page, byte[] logo)
    {
        #region image
        // A button with a picture on it.
        var button = await form.CreateAsync(new FormCreateFieldInput(
            FormFieldFamily.Pushbutton, "logo", page, new PdfRect(400, 40, 100, 40))
        {
            Layout = FormWidgetLayout.Image,
        });
        await form.SetButtonImageAsync(button.FieldRef, logo);

        // An image field: the person filling in the form chooses the picture.
        var photo = await form.CreateAsync(new FormCreateFieldInput(
            FormFieldFamily.Pushbutton, "photo", page, new PdfRect(400, 100, 120, 90))
        {
            TakesImage = true,
            // Without it the picture is saved and never shows.
            Layout = FormWidgetLayout.Image,
            Placeholder = "Add a photo",
        });
        #endregion
    }

    public static async Task Look(FormCapability form, FormField field)
    {
        #region look
        if (field.Widgets is [{ AnnotationRef: { } widget }, ..])
        {
            await form.UpdateWidgetAsync(widget, """
                {
                  "color": "#1f2a44", "interiorColor": "#f5f7ff", "strokeWidth": 1,
                  "fontSize": 11, "textAlign": "center",
                  "rect": { "x": 72, "y": 120, "width": 240, "height": 24 }
                }
                """);
        }
        #endregion
    }

    public static async Task Change(FormCapability form, FormFieldRef country)
    {
        #region change
        FormField changed = await form.UpdateAsync(country, new FormFieldPatch
        {
            // Replaces every option.
            Options = [new("New Zealand", "NZ"), new("Netherlands", "NL"), new("Norway", "NO")],
            Clear = [FormFieldPatchKey.AlternateName, FormFieldPatchKey.Placeholder],
        });
        #endregion
    }

    public static async Task Date(FormCapability form, PageRef page)
    {
        #region date
        var date = await form.CreateAsync(new FormCreateFieldInput(
            FormFieldFamily.Text, "signed_on", page, new PdfRect(72, 340, 100, 24))
        {
            Purpose = "date-signed",
            Format = new FormFieldFormat.Date("yyyy-mm-dd"),
        });
        #endregion
    }

    #region date-text
    /// <summary>Writes a date the way a field's pattern says, such as "dd/mm/yyyy".</summary>
    public static string DateText(DateTime date, string pattern)
    {
        // In a PDF pattern mm is the month and MM the minutes. In .NET it's the other way round.
        string format = string.Concat(pattern.Select(c => c switch { 'm' => 'M', 'M' => 'm', _ => c }));
        // The form reads month names in English. A single letter alone needs the % in .NET.
        return date.ToString(format.Length == 1 ? "%" + format : format, CultureInfo.InvariantCulture);
    }
    #endregion

    public static async Task WriteDate(FormCapability form, FormField field, DateTime picked)
    {
        #region write-date
        if (field.Format is FormFieldFormat.Date { Pattern: var pattern })
        {
            FormSetValueResult result = await form.SetValueAsync(field.FieldRef, new FormValueInput.Value(DateText(picked, pattern)));
            Console.WriteLine(result.Status);
        }
        #endregion
    }

    public static async Task Turn(FormCapability form, AnnotationRef widget)
    {
        #region turn
        if (await form.GetWidgetAnchorAsync(widget) is { Bounds: var at })
        {
            // The same middle, with the sides swapped: the box stays and the text in it turns.
            await form.UpdateWidgetAsync(widget, JsonSerializer.Serialize(new
            {
                rotation = 90,
                box = new
                {
                    x = at.X + (at.Width - at.Height) / 2,
                    y = at.Y + (at.Height - at.Width) / 2,
                    width = at.Height,
                    height = at.Width,
                },
            }));
        }
        #endregion
    }

    public static async Task Scripts(FormCapability form, FormFieldRef subtotal, FormFieldRef total)
    {
        #region scripts
        if (await form.CanWriteScriptsAsync())
        {
            await form.UpdateAsync(total, """
                {
                  "actions": {
                    "calculate": {
                      "type": "javascript",
                      "script": "event.value = Number(this.getField('subtotal').value) + 25;"
                    }
                  }
                }
                """);
            // The subtotal has a calculation of its own: it runs before the total.
            await form.ReorderCalculationsAsync([subtotal], new FormCalculationPosition.Before(total));
        }
        #endregion
    }

    public static async Task Amount(FormCapability form, FormFieldRef price)
    {
        #region amount
        // Two decimals, a comma between the thousands, a minus sign, and the euro sign in front.
        await form.UpdateAsync(price, """
            {
              "actions": {
                "format": { "type": "javascript", "script": "AFNumber_Format(2, 0, 0, 0, '€ ', true);" }
              }
            }
            """);
        #endregion
    }

    public static async Task DesignMode(InteractionCapability interaction, FormCapability form)
    {
        #region design-mode
        await interaction.ActivateToolAsync(ToolId.FormEdit);
        bool designing = await form.IsDesigningAsync();

        // Place a text field with the next tap or drag. Tools without a constant take their id.
        await interaction.ActivateToolAsync(ToolId.FormText);
        await interaction.ActivateToolAsync("signer-initials");

        // Back to filling in.
        await interaction.ActivateToolAsync(ToolId.Pointer);
        #endregion
    }

    public static async Task CustomTool(PdfViewer viewer, byte[] bytes)
    {
        #region custom-tool
        // The settings hold for documents opened after this one.
        var first = await viewer.OpenAsync(bytes);
        using (var form = await viewer.GetFormAsync(first))
        {
            await form.UpdateSettingsAsync(new FormSettingsPatch
            {
                ToolsJson = """
                    [{
                      "id": "employee-number", "extends": "form-text",
                      "field": { "maxLength": 6, "required": true },
                      "clickCreate": { "width": 90, "height": 24 }
                    }, {
                      "id": "due-date", "extends": "form-text",
                      "field": { "format": { "kind": "date", "pattern": "dd/mm/yyyy" } }
                    }, {
                      "id": "signer-date-signed",
                      "field": { "format": { "kind": "date", "pattern": "dd/mm/yyyy" } }
                    }]
                    """,
            });
        }
        await viewer.CloseAsync(first);

        var document = await viewer.OpenAsync(bytes);
        using var interaction = await viewer.GetInteractionAsync(document);
        await interaction.ActivateToolAsync("employee-number");
        #endregion
    }

    public static async Task AlongPage(PdfViewer viewer, DocumentInfo document)
    {
        #region along-page
        using var annotations = await viewer.GetAnnotationAsync(document);
        using var tools = annotations.GetTools();
        await tools.RegisterAsync("""{ "id": "form-text", "upright": false }""");
        #endregion
    }

    public static async Task Groups(FormCapability form, IReadOnlyList<FormFieldRef> buyerFields)
    {
        #region groups
        await form.SetGroupsAsync(
        [
            new FormGroupInput("buyer") { Label = "Dana Smith", Color = "#0055aa" },
            new FormGroupInput("seller") { Label = "Ari Cole" },
        ]);

        // Fields placed with a tool from now on are the seller's. For fields anyone may fill, call
        // SetDesignAssignmentAsync(new FormFieldAssignment.Anyone()) instead. CreateAsync ignores both.
        if (await form.CanSetGroupAsync("seller")) await form.SetDesignGroupAsync("seller");

        // Give fields that exist to a signer, or to whoever signs first.
        await form.AssignAsync(buyerFields, new FormFieldAssignment.Group("buyer"));
        var anyone = new FormFieldAssignment.Anyone();
        if (await form.CanAssignAsync(anyone))
        {
            await form.AssignAsync([new FormFieldRef.Fqn("reference")], anyone);
        }
        #endregion
    }

    public static async Task SenderToolbar(FormCapability form, InteractionCapability interaction)
    {
        #region sender-toolbar
        // A button per signer, in the signer's color. Turn it off when this person may not place fields for them.
        foreach (FormGroup group in await form.GetGroupsAsync())
        {
            bool enabled = await form.CanSetGroupAsync(group.Id);
            Console.WriteLine($"{group.Label ?? group.Id}: {group.Color}, enabled: {enabled}");
        }

        // A click on a signer, then on "Signature": the next tap on the page places a field for the buyer.
        await form.SetDesignGroupAsync("buyer");
        await interaction.ActivateToolAsync("signer-signature");
        #endregion
    }

    public static async Task Copies(FormCapability form, FormFieldRef email, FormFieldRef initials, PageRef next, IReadOnlyList<PageInfo> pages)
    {
        #region copies
        // A new field, email_2, on another page.
        FormDuplicateResult copy = await form.DuplicateAsync([email], new FormDuplicateOptions { Page = next });

        // An empty box for initials on every page.
        if (await form.CanRepeatAsync(initials))
        {
            await form.RepeatAsync(initials, new FormRepeatOptions(new FormRepeatPages.All()));
        }

        // Or on some pages only, here 3 to 8.
        var some = pages.Skip(2).Take(6).Select(info => info.Page).ToList();
        await form.RepeatAsync(email, new FormRepeatOptions(new FormRepeatPages.Listed(some)));
        #endregion
    }

    public static async Task Remove(FormCapability form, FormField field, FormFieldRef old)
    {
        #region remove
        // The field and every widget.
        await form.DeleteAsync(old);

        // One widget of several. The answer is the field without it.
        if (field.Widgets is [{ AnnotationRef: { } widget }, _, ..])
        {
            FormField? left = await form.DeleteWidgetAsync(widget);
        }
        #endregion
    }

    public static async Task Panel(FormCapability form)
    {
        #region panel
        // The one field selected in design mode; null when none is, or several are.
        if (await form.GetSelectedFieldAsync() is { FieldRef: var field } && await form.GetFieldSettingsAsync(field) is { } panel)
        {
            using var values = JsonDocument.Parse(panel.ValuesJson);
            // "assignment" is also in the list, and says the same as "groupId" and more.
            foreach (var property in panel.Properties.Where(p => p.Key != "groupId"))
            {
                bool set = values.RootElement.TryGetProperty(property.Key, out var value);
                Console.WriteLine($"{property.Label} ({property.Control}): {(set ? value.ToString() : "not set")}");
            }

            // When someone turns a switch or leaves a text box, write the value under the property's Key.
            await form.UpdateAsync(field, JsonSerializer.Serialize(new Dictionary<string, object?> { ["required"] = true }));
        }
        #endregion
    }

    public static async Task Repair(FormCapability form)
    {
        #region repair
        var snapshot = await form.GetSnapshotAsync();
        if (snapshot is not null && (snapshot.NeedsAppearances || snapshot.Fields.Any(f => f.Recovered)))
        {
            string report = await form.RepairAsync(bakeAppearances: true);
        }
        #endregion
    }

    public static async Task Bundle(FormCapability template, FormCapability target)
    {
        #region bundle
        string bundle = await template.ExportAsync();

        FormImportResult result = await target.ImportAsync(
            bundle, """{ "pages": "by-position", "attribution": "stamp", "values": false }""");
        Console.WriteLine($"{result.Fields.Count} fields copied, left out: {result.DroppedJson}");
        #endregion
    }
}
