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
        /// <summary>Keeps its text, for when the page comes back into view.</summary>
        void Hide();
        void Focus(bool selectAll);
    }

    /// <summary>A text box over one text field. Call its methods on the UI thread too, and make one for each fill item whose control is a <c>FormFillControl.Text</c>.</summary>
    public sealed class TextFieldControl(
        PdfViewer viewer, FormCapability form, StageCapability stage, PageRef page, AnnotationRef widget, ITextBox box, SynchronizationContext ui)
        : IFormFocusTarget
    {
        volatile FormFillItem? item;
        string shown = "";   // what the box last got from the field; this and the next three are used on the UI thread
        bool editing;
        bool ended;
        int visit;

        /// <summary>Keeps the text box on its field until you cancel, which is what to do when the page goes away.</summary>
        public async Task RunAsync(CancellationToken stop)
        {
            var changes = viewer.ObserveStateRevisions(stop);
            Registration? attached = null;
            try
            {
                // Before attaching, because the form then asks TakesCursor at once.
                await ShowAsync();
                attached = await form.AttachFocusTargetAsync(widget, this, stop);
                // Covers a new value, an undo, a changed design or setting, and a scroll.
                await foreach (var _ in changes) await ShowAsync();
            }
            finally
            {
                attached?.Unregister();
                ui.Post(_ => { ended = true; box.Hide(); }, null);
            }
        }

        async Task ShowAsync(bool overTyped = false)
        {
            var found = (await form.GetFillItemsAsync(page)).FirstOrDefault(i => i.AnnotationRef == widget);
            item = found;
            // Null when the field is gone, or the stage doesn't show its page.
            PdfRect? place = found is null ? null : await stage.PageRectToViewportAsync(page, found.Bounds);
            double zoom = await stage.GetZoomLevelAsync();
            ui.Post(_ =>
            {
                if (ended || place is not { } rect || found?.Control is not FormFillControl.Text text) { box.Hide(); return; }
                box.Place(rect, zoom);
                // Leave what somebody is typing alone.
                if (editing && !overTyped) return;
                shown = text.Value;
                box.Show(shown, text.MaxLength, found.Placeholder, !found.Disabled);
            }, null);
        }

        /// <summary>Call it when the text box gets the cursor.</summary>
        public async Task EnterAsync()
        {
            editing = true;
            visit++;
            if (item is { } field) await form.NotifyWidgetEventAsync(field.FieldRef, widget, FormWidgetEvent.Focus);
        }

        /// <summary>Call it for Enter. The cursor and the text stay, also when the field refuses the text.</summary>
        public async Task CommitAsync(string typed)
        {
            // Compared with the field and not with the box, because an undo may have changed the field since.
            if (item is { Control: FormFillControl.Text { Value: var now } } && typed == now) return;
            await WriteAsync(typed);
        }

        async Task WriteAsync(string typed)
        {
            if (item is not { } field) return;
            var result = await form.SetValueAsync(field.FieldRef, new FormValueInput.Value(typed));
            if (result.Status != FormSetValueStatus.Rejected) shown = typed;
        }

        /// <summary>Call it for Escape: the field's own text comes back, and the cursor stays. Wait for it before you take the cursor away, or the typed text is written.</summary>
        public async Task RevertAsync()
        {
            await ShowAsync(overTyped: true);
            var shownNow = new TaskCompletionSource();
            ui.Post(_ => shownNow.SetResult(), null); // ShowAsync only posts the text, so wait until the box has it
            await shownNow.Task;
        }

        /// <summary>Call it when the text box loses the cursor, from the event itself: the next box's EnterAsync comes after it.</summary>
        public async Task LeaveAsync(string typed)
        {
            int left = visit;
            // Start both before the first await, so that they reach the form in this order and ahead of the next
            // box's EnterAsync. A blur told after that focus counts as the person's, also when a script moved the cursor.
            var written = typed != shown ? WriteAsync(typed) : Task.CompletedTask;
            var told = item is { } field ? form.NotifyWidgetEventAsync(field.FieldRef, widget, FormWidgetEvent.Blur) : Task.CompletedTask;
            try
            {
                await Task.WhenAll(written, told);
            }
            finally
            {
                // Unless the cursor came back while the text was written.
                if (left == visit)
                {
                    editing = false;
                    // The field may have refused the text or cut it, so show what it holds now.
                    await ShowAsync();
                }
            }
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

        // The small button that empties a text box and keeps the cursor in it. A TextFieldControl doesn't refresh
        // while somebody types, so call its RevertAsync after this.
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
        string blank = await AnswersAsync();
        await foreach (var e in form.ObserveEvents(stop))
        {
            switch (e)
            {
                // A picture that was put in or taken out is a FieldUpdated.
                case FormEvent.ValueChanged or FormEvent.FieldUpdated:
                    enableClear(await AnswersAsync() != blank);
                    break;
                case FormEvent.FocusChanged { Field: var field }:
                    showQuestion(string.IsNullOrEmpty(field?.AlternateName) ? field?.Name : field.AlternateName);
                    break;
            }
        }

        async Task<string> AnswersAsync()
        {
            // A text field that was emptied exports as "", and one nobody touched isn't there at all.
            var values = JsonNode.Parse(await form.ExportValuesAsync())!.AsObject()
                .Select(value => $"{value.Key}: {value.Value?.ToJsonString()}").Where(line => !line.EndsWith(": \"\""));
            // The export has no pictures.
            var pictures = (await form.GetFieldsAsync())
                .Where(field => field.Detail is FormFieldDetail.Pushbutton { TakesImage: true, HasImage: true }).Select(field => field.Name);
            return string.Join('\n', values.Concat(pictures));
        }
    }
    #endregion
}
