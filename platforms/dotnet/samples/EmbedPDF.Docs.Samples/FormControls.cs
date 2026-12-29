using System.Text.Json.Nodes;
using EmbedPDF;

namespace DocsSamples;

public static class FormControls
{
    public static async Task Reading(FormCapability form, PageRef page, PdfPoint clicked)
    {
        #region reading
        switch (await form.GetStatusAsync())
        {
            case ResourceStatus.Ready: break; // The list is the truth now, also when it's empty.
            case ResourceStatus.Forbidden: Console.WriteLine("You may not read this form."); return;
            case ResourceStatus.Error: Console.WriteLine("The form couldn't be read."); return;
            default: Console.WriteLine("Loading…"); return;
        }

        // Some fields only: of one kind, on one page or with one name.
        var signatureFields = await form.GetFieldsAsync(new FormFilter { Family = FormFieldFamily.Signature });
        var onThisPage = await form.GetFieldsAsync(new FormFilter { Page = page });

        // The field under a click, in page points.
        if (await form.GetWidgetAtAsync(page, clicked) is { } hit) Console.WriteLine($"{hit.Field.Name} at {hit.Bounds}");
        #endregion
    }

    #region text-control
    /// <summary>What the class below needs from a text box of your UI toolkit. All of it is called on the UI thread.</summary>
    public interface ITextBox
    {
        /// <summary>Stands at <paramref name="place"/>, in the stage's viewport. Its font size and borders are scaled by <paramref name="zoom"/>.</summary>
        void Place(PdfRect place, double zoom);
        void Show(string text, int? maxLength, string? placeholder, bool enabled);
        void Hide();
        void Focus(bool selectAll);
    }

    /// <summary>A text box over one text field. Make one for each fill item whose control is a <c>FormFillControl.Text</c>.</summary>
    public sealed class TextFieldControl(
        PdfViewer viewer, FormCapability form, StageCapability stage, PageRef page, AnnotationRef widget, ITextBox box, SynchronizationContext ui)
        : IFormFocusTarget
    {
        FormFillItem? item;
        volatile bool editing;

        /// <summary>Keeps the text box on its field until you cancel, which is what to do when the page goes away.</summary>
        public async Task RunAsync(CancellationToken stop)
        {
            var changes = viewer.ObserveStateRevisions(stop);
            Registration attached = await form.AttachFocusTargetAsync(widget, this, stop);
            try
            {
                await ShowAsync();
                // Covers a new value, an undo, a changed design or setting, and a scroll.
                await foreach (var _ in changes) await ShowAsync();
            }
            finally
            {
                attached.Unregister();
                ui.Post(_ => box.Hide(), null);
            }
        }

        async Task ShowAsync()
        {
            var found = (await form.GetFillItemsAsync(page)).FirstOrDefault(i => i.AnnotationRef == widget);
            item = found;
            // Null when the field is gone, or the stage doesn't show its page.
            PdfRect? place = found is null ? null : await stage.PageRectToViewportAsync(page, found.Bounds);
            double zoom = await stage.GetZoomLevelAsync();
            ui.Post(_ =>
            {
                if (place is not { } rect || found?.Control is not FormFillControl.Text text) { box.Hide(); return; }
                box.Place(rect, zoom);
                // Leave what somebody is typing alone.
                if (!editing) box.Show(text.Value, text.MaxLength, found.Placeholder, !found.Disabled);
            }, null);
        }

        /// <summary>Call it when the text box gets the cursor.</summary>
        public async Task EnterAsync()
        {
            editing = true;
            if (item is { } field) await form.NotifyWidgetEventAsync(field.FieldRef, widget, FormWidgetEvent.Focus);
        }

        /// <summary>Call it when the text box loses the cursor, and for Enter. For Escape, pass null: the old text comes back.</summary>
        public async Task LeaveAsync(string? typed)
        {
            if (item is not { Control: FormFillControl.Text text } field) return;
            try
            {
                if (typed is not null && typed != text.Value) await form.SetValueAsync(field.FieldRef, new FormValueInput.Value(typed));
            }
            finally
            {
                // The field may have refused the text or cut it, so show what it holds now.
                editing = false;
                await ShowAsync();
            }
            await form.NotifyWidgetEventAsync(field.FieldRef, widget, FormWidgetEvent.Blur);
        }

        // The form moves the cursor here, for Tab and FocusAsync.
        bool IFormFocusTarget.TakesCursor() => item is { Disabled: false };

        bool IFormFocusTarget.Focus(bool select)
        {
            ui.Post(_ => box.Focus(select), null);
            return true;
        }
    }
    #endregion

    #region calendar
    /// <summary>
    /// Opens your calendar at the date field with the cursor, and closes it when the cursor leaves. <paramref name="open"/> gets
    /// the field's place in the viewport and the call for the day that was picked.
    /// </summary>
    public static async Task FollowDateFieldsAsync(
        FormCapability form, StageCapability stage, Action<PdfRect, Func<DateTime, Task>> open, Action close, CancellationToken stop)
    {
        await foreach (var e in form.ObserveEvents(stop))
        {
            if (e is not FormEvent.FocusChanged focus) continue;

            if (focus is { Field: { Format: FormFieldFormat.Date { Pattern: var pattern }, ReadOnly: false } field, Widget: { } widget }
                && await form.GetWidgetAnchorAsync(widget) is { } anchor
                && await stage.PageRectToViewportAsync(anchor.Page, anchor.Bounds) is { } place)
            {
                open(place, day => form.SetValueAsync(field.FieldRef, new FormValueInput.Value(DesigningForms.DateText(day, pattern))));
            }
            else
            {
                close();
            }
        }
    }
    #endregion

    #region next-tag
    /// <summary>Keeps a "Sign here" tag beside the next required field that's still empty. <paramref name="show"/> gets null when there's none in view.</summary>
    public static async Task FollowNextFieldAsync(
        PdfViewer viewer, FormCapability form, StageCapability stage, Action<PdfRect?> show, CancellationToken stop)
    {
        var changes = viewer.ObserveStateRevisions(stop);
        await ShowAsync();
        await foreach (var _ in changes) await ShowAsync();

        async Task ShowAsync()
        {
            PdfRect? place = null;
            if (await NextAsync(form) is { } next && await form.GetWidgetsAsync(next.FieldRef) is [var widget, ..])
            {
                place = await stage.PageRectToViewportAsync(widget.Page, widget.Bounds);
            }
            show(place);
        }
    }

    /// <summary>The first required field this person still has to fill in. Pass its FieldRef to FocusAsync when the tag is pressed.</summary>
    public static async Task<FormField?> NextAsync(FormCapability form) =>
        (await form.ValidateAsync()).Missing.FirstOrDefault(field => !field.ReadOnly);
    #endregion

    public static async Task Others(FormCapability form, FormFillItem item, Func<Task<byte[]?>> pickFile)
    {
        #region other-controls
        // A switch instead of a check box: what to do when it's flipped.
        if (item.Control is FormFillControl.Toggle { Radio: false } toggle)
        {
            await form.SetValueAsync(item.FieldRef, new FormValueInput.Checked(!toggle.Checked));
        }

        // The small button that empties a text box and keeps the cursor in it.
        if (item.Control is FormFillControl.Text)
        {
            await form.SetValueAsync(item.FieldRef, new FormValueInput.Value(null));
            await form.FocusAsync(item.FieldRef);
        }

        // A picture box. Beside it, offer "Remove" while HasImage is true: that's SetFieldImageAsync with null.
        if (item.Control is FormFillControl.Image && await pickFile() is { } picture)
        {
            await form.SetFieldImageAsync(item.FieldRef, picture);
        }
        #endregion
    }

    #region front-desk
    /// <summary>Beside the kiosk's form: whether Clear has anything to clear, and the question the visitor is at.</summary>
    public static async Task FollowKioskAsync(
        FormCapability form, Action<bool> enableClear, Action<string?> showQuestion, CancellationToken stop)
    {
        string blank = Answers(await form.ExportValuesAsync());
        await foreach (var e in form.ObserveEvents(stop))
        {
            switch (e)
            {
                case FormEvent.ValueChanged:
                    enableClear(Answers(await form.ExportValuesAsync()) != blank);
                    break;
                case FormEvent.FocusChanged { Field: var field }:
                    showQuestion(string.IsNullOrEmpty(field?.AlternateName) ? field?.Name : field.AlternateName);
                    break;
            }
        }

        // A text field that was emptied exports as "", and one nobody touched isn't there at all.
        static string Answers(string values) => string.Join('\n', JsonNode.Parse(values)!.AsObject()
            .Select(value => $"{value.Key}: {value.Value?.ToJsonString()}").Where(line => !line.EndsWith(": \"\"")));
    }
    #endregion
}
