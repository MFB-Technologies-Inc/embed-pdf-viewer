using GF = uniffi.epdf_ffi;
using GO = uniffi.epdf_plugin_form;

namespace EmbedPDF;

internal static partial class Ffi
{
    internal static FormFieldRef ToPublic(GF.FormFieldRef r) => r switch
    {
        GF.FormFieldRef.ObjectNumber n => new FormFieldRef.ObjectNumber(WireInteger.ToInt(n.FieldObjectNumber, "field object number")),
        GF.FormFieldRef.Fqn f => new FormFieldRef.Fqn(f.Name),
        _ => throw Unknown(r),
    };

    internal static GF.FormFieldRef ToFfi(FormFieldRef r) => r switch
    {
        FormFieldRef.ObjectNumber n => new GF.FormFieldRef.ObjectNumber(WireInteger.ToUInt32(n.FieldObjectNumber, "field object number")),
        FormFieldRef.Fqn f => new GF.FormFieldRef.Fqn(f.Name ?? throw new ArgumentException("A field name is required.")),
        null => throw new ArgumentException("A field ref is required."),
        _ => throw Unknown(r),
    };

    internal static GF.FormFieldFamily ToFfi(FormFieldFamily f) => (GF.FormFieldFamily)(int)Defined(f, "field family");

    internal static GO.FormValidation ToFfi(FormValidation v) => (GO.FormValidation)(int)Defined(v, "form validation");

    internal static GO.FormWidgetEvent ToFfi(FormWidgetEvent e) => (GO.FormWidgetEvent)(int)Defined(e, "widget event");

    internal static GO.FormFillable ToFfi(FormFillable f) => f switch
    {
        FormFillable.All => new GO.FormFillable.All(),
        FormFillable.None => new GO.FormFillable.None(),
        FormFillable.Kinds k => new GO.FormFillable.Kinds([.. (k.Families ?? throw new ArgumentException("Kinds needs its families.")).Select(ToFfi)]),
        _ => throw Unknown(f),
    };

    internal static FormFillable ToPublic(GO.FormFillable f) => f switch
    {
        GO.FormFillable.All => new FormFillable.All(),
        GO.FormFillable.None => new FormFillable.None(),
        GO.FormFillable.Kinds k => new FormFillable.Kinds([.. k.Families.Select(x => (FormFieldFamily)(int)x)]),
        _ => throw Unknown(f),
    };

    internal static FormSettings ToPublic(GO.FormSettings s) => new(
        (FormValidation)(int)s.Validation, new FormFocusSettings(s.Focus.Color),
        new FormFieldSettings(s.Fields.Border, s.Fields.Background, s.Fields.Color, s.Fields.Tint,
            s.Fields.TintColor, s.Fields.AnyoneTintColor, s.Fields.Placeholder, s.Fields.Required),
        ToPublic(s.Fillable), s.ToolsJson);

    internal static GO.FormSettingsPatch ToFfi(FormSettingsPatch p) => new(
        p.Validation is { } v ? ToFfi(v) : null,
        p.Focus is { } f ? new GO.FormFocusSettingsPatch(f.Color, f.ClearColor) : null,
        p.Fields is { } x ? new GO.FormFieldSettingsPatch(x.Border, x.ClearBorder, x.Background, x.Color, x.Tint,
            x.TintColor, x.ClearTintColor, x.AnyoneTintColor, x.ClearAnyoneTintColor, x.Placeholder, x.Required, x.ClearRequired) : null,
        p.Fillable is { } fill ? ToFfi(fill) : null,
        p.ToolsJson is { } tools ? WellFormed(tools, "tools") : null);

    internal static FormFieldPanelSettings ToPublic(GO.FormFieldPanelSettings s) => new(
        [.. s.Properties.Select(p => new FormSettingProperty(
            p.Key, (FormSettingControl)(int)p.Control, p.Label, p.LabelKey, p.Min, p.Free, p.Options,
            p.Trimmed, p.MaxLength is { } m ? WireInteger.ToInt(m, "max length") : null,
            p.Assignments is { } a ? [.. a.Select(ToPublic)] : null, p.FormatKinds, p.DatePatterns, p.TimePatterns))],
        s.ValuesJson);

    internal static FormFieldAssignment ToPublic(GO.FormFieldAssignment a) => a switch
    {
        GO.FormFieldAssignment.Group g => new FormFieldAssignment.Group(g.GroupId),
        GO.FormFieldAssignment.Anyone => new FormFieldAssignment.Anyone(),
        GO.FormFieldAssignment.Unassigned => new FormFieldAssignment.Unassigned(),
        _ => throw Unknown(a),
    };

    internal static GO.FormFieldAssignment ToFfi(FormFieldAssignment a) => a switch
    {
        FormFieldAssignment.Group g => new GO.FormFieldAssignment.Group(g.GroupId ?? throw new ArgumentException("A group assignment needs its group.")),
        FormFieldAssignment.Anyone => new GO.FormFieldAssignment.Anyone(),
        FormFieldAssignment.Unassigned => new GO.FormFieldAssignment.Unassigned(),
        null => throw new ArgumentException("An assignment is required."),
        _ => throw Unknown(a),
    };

    static GO.FormFieldAssignment? ToFfiOrNull(FormFieldAssignment? a) => a is null ? null : ToFfi(a);

    internal static FormValuesValidation ToPublic(GO.FormValuesValidation v) => new(
        v.Valid, Fields(v.Missing), Fields(v.Required), [.. v.Invalid.Select(i => new FormInvalidValue(ToPublic(i.Field), i.Message))]);

    internal static FormPrefillResult ToPublic(GO.FormPrefillResult r) => new(
        [.. r.Applied.Select(ToPublic)], [.. r.Skipped.Select(s => new FormPrefillSkip(ToPublic(s.FieldRef), (FormPrefillSkipReason)(int)s.Reason))],
        [.. r.Failed.Select(f => new FormBatchFailure(f.FieldRef is { } x ? ToPublic(x) : null, f.Name, ToPublic(f.Error)))]);

    static IReadOnlyList<FormChoiceOption> Options(GO.FormChoiceOption[] options) => [.. options.Select(o => new FormChoiceOption(o.Label, o.Value, o.Selected))];

    internal static FormFieldDetail ToPublic(GO.FormFieldDetail d) => d switch
    {
        GO.FormFieldDetail.Text t => new FormFieldDetail.Text(t.Value, t.DefaultValue, t.MaxLength is { } m ? WireInteger.ToInt(m, "max length") : null, t.Multiline, t.Password, t.Comb),
        GO.FormFieldDetail.Checkbox c => new FormFieldDetail.Checkbox(c.Checked, c.ExportValue, c.HasValuesList),
        GO.FormFieldDetail.Radio r => new FormFieldDetail.Radio(r.Value, r.RadiosInUnison, r.NoToggleToOff, r.HasValuesList),
        GO.FormFieldDetail.Combobox c => new FormFieldDetail.Combobox(c.Value, c.DefaultValue, c.Edit, Options(c.Options)),
        GO.FormFieldDetail.Listbox l => new FormFieldDetail.Listbox(l.SelectedValues, l.MultiSelect, Options(l.Options)),
        GO.FormFieldDetail.Pushbutton p => new FormFieldDetail.Pushbutton(p.HasImage, p.TakesImage),
        GO.FormFieldDetail.Signature s => new FormFieldDetail.Signature(s.Signed),
        GO.FormFieldDetail.Unknown u => new FormFieldDetail.Unknown(u.RawValue),
        _ => throw Unknown(d),
    };

    internal static FormFieldFormat? ToPublic(GO.FormFieldFormat? f) => f switch
    {
        null => null,
        GO.FormFieldFormat.Date d => new FormFieldFormat.Date(d.Pattern),
        GO.FormFieldFormat.Time t => new FormFieldFormat.Time(t.Pattern),
        GO.FormFieldFormat.Other => new FormFieldFormat.Other(),
        _ => throw Unknown(f),
    };

    internal static GO.FormFieldFormat? ToFfi(FormFieldFormat? f) => f switch
    {
        null => null,
        FormFieldFormat.Date d => new GO.FormFieldFormat.Date(d.Pattern ?? throw new ArgumentException("A date format needs its pattern.")),
        FormFieldFormat.Time t => new GO.FormFieldFormat.Time(t.Pattern ?? throw new ArgumentException("A time format needs its pattern.")),
        FormFieldFormat.Other => new GO.FormFieldFormat.Other(),
        _ => throw Unknown(f),
    };

    internal static RecordAccent? ToPublic(GF.RecordAccent? a) => a is null ? null : new(a.Color, a.Strength, a.Setting);

    internal static RecordPlaceholder? ToPublic(GF.RecordPlaceholder? p) => p is null ? null : new(p.Text, p.Color, p.Align);

    internal static RecordOutline? ToPublic(GF.RecordOutline? o) => o is null ? null : new(o.Color);

    internal static FormGroup ToPublic(GO.FormGroup g) => new(g.Id, g.Label, g.Color);

    internal static IReadOnlyList<FormGroup> Groups(GO.FormGroup[] groups) => [.. groups.Select(ToPublic)];

    internal static GO.FormGroupInput ToFfi(FormGroupInput g) => new(g.Id ?? throw new ArgumentException("A group needs its id."), g.Label, g.Color);

    internal static FormWidgetAnchor ToPublic(GO.FormWidgetAnchor a) => new(ToPublic(a.Page), ToPublic(a.Bounds));

    internal static FormField ToPublic(GO.FormField f) => new(
        ToPublic(f.FieldRef), f.Name, (FormFieldFamily)(int)f.Family, f.Recovered, f.ReadOnly, f.Required, f.NoExport, f.AlternateName, f.MappingName,
        f.GroupId, ToPublic(f.Assignment), f.Placeholder,
        f.LockedBy is { } l ? new FormFieldSignatureLock(WireInteger.ToInt(l.SignatureIndex, "signature index"), (FormFieldLockSource)(int)l.Source) : null,
        f.Purpose, ToPublic(f.Format), ToPublic(f.Detail),
        [.. f.Widgets.Select(w => new FormWidget(
            w.AnnotationRef is { } a ? ToPublic(a) : null, WireInteger.ToInt(w.ObjectNumber, "widget object number"), w.Page is { } p ? ToPublic(p) : null,
            w.Toggle is { } t ? new FormToggleWidget(t.OnState, t.ExportValue, t.Checked) : null))],
        f.FieldsJson);

    internal static FormField? ToPublicOrNull(GO.FormField? f) => f is null ? null : ToPublic(f);

    internal static IReadOnlyList<FormField> Fields(GO.FormField[] fields) => [.. fields.Select(ToPublic)];

    internal static FormSnapshot ToPublic(GO.FormSnapshot s) => new(
        (FormKind)(int)s.FormKind, s.NeedsAppearances, Fields(s.Fields), [.. s.CalculationOrder.Select(r => r is null ? null : ToPublic(r))], s.WidgetsJson);

    internal static FormWidgetRecord ToPublic(GO.FormWidgetRecord w) => new(
        ToPublic(w.AnnotationRef), ToPublic(w.Page), ToPublic(w.Bounds), w.Layout is { } l ? (FormWidgetLayout)(int)l : null, w.FieldsJson);

    internal static FormFieldUpdateResult ToPublic(GO.FormFieldUpdateResult r) => new(ToPublic(r.Field), [.. r.Widgets.Select(ToPublic)]);

    internal static GO.FormWidgetLayout? ToFfi(FormWidgetLayout? l) => l is { } layout ? (GO.FormWidgetLayout)(int)Defined(layout, "layout") : null;

    internal static GO.FormCalculationPosition ToFfi(FormCalculationPosition p) => p switch
    {
        FormCalculationPosition.Start => new GO.FormCalculationPosition.Start(),
        FormCalculationPosition.End => new GO.FormCalculationPosition.End(),
        FormCalculationPosition.Before b => new GO.FormCalculationPosition.Before(ToFfi(b.Field)),
        FormCalculationPosition.After a => new GO.FormCalculationPosition.After(ToFfi(a.Field)),
        _ => throw Unknown(p),
    };

    internal static GO.FormValueInput ToFfi(FormValueInput v) => v switch
    {
        FormValueInput.Value x => new GO.FormValueInput.Value(x.Text),
        FormValueInput.Checked c => new GO.FormValueInput.Checked(c.IsChecked),
        FormValueInput.SelectedValues s => new GO.FormValueInput.SelectedValues([.. Arguments.NoNullElements(s.Values ?? throw new ArgumentException("Selected values are required."), "values")]),
        null => throw new ArgumentException("A value is required."),
        _ => throw Unknown(v),
    };

    internal static FormValueInput ToPublic(GO.FormValueInput v) => v switch
    {
        GO.FormValueInput.Value x => new FormValueInput.Value(x.ValueValue),
        GO.FormValueInput.Checked c => new FormValueInput.Checked(c.CheckedValue),
        GO.FormValueInput.SelectedValues s => new FormValueInput.SelectedValues(s.Values),
        _ => throw Unknown(v),
    };

    internal static FormFillItem ToPublic(GO.FormFillItem i) => new(
        ToPublic(i.FieldRef), WireInteger.ToInt(i.AnnotObjectNumber, "annotation object number"), i.AnnotationRef is { } a ? ToPublic(a) : null,
        ToPublic(i.Bounds), ToPublic(i.Frame), i.Rotation, i.GroupId, ToPublic(i.Assignment), i.CanFill, i.Yours, i.Required, i.Empty,
        i.Purpose, ToPublic(i.Format), i.Placeholder, (FormPlaceholderAlign)(int)i.PlaceholderAlign, i.Hint, ToPublic(i.Accent),
        i.LookJson, i.Disabled, i.Label, i.Control switch
        {
            GO.FormFillControl.Text t => new FormFillControl.Text(t.Value, t.Multiline, t.Password, t.MaxLength is { } m ? WireInteger.ToInt(m, "max length") : null, t.Comb),
            GO.FormFillControl.Toggle t => new FormFillControl.Toggle(t.Radio, t.Checked, t.ExportValue,
                t.InGroup is { } g ? new FormGroupPosition(WireInteger.ToInt(g.Position, "group position"), WireInteger.ToInt(g.Size, "group size")) : null),
            GO.FormFillControl.Choice c => new FormFillControl.Choice(c.List, c.Edit, c.Multi, Options(c.Options), c.Selected),
            GO.FormFillControl.Button => new FormFillControl.Button(),
            GO.FormFillControl.Signature s => new FormFillControl.Signature(s.Signed),
            GO.FormFillControl.Image m => new FormFillControl.Image(m.HasImage),
            _ => throw Unknown(i.Control),
        });

    internal static FormWidgetHit ToPublic(GO.FormWidgetHit h) => new(
        WireInteger.ToInt(h.AnnotObjectNumber, "annotation object number"), ToPublic(h.Field), ToPublic(h.Bounds), ToPublic(h.Frame), h.Rotation, h.ImageBox);

    internal static GO.FormWidgetPlacement ToFfi(FormWidgetPlacement p) => new(p.Page is { } page ? ToFfi(page) : null, p.Bounds is { } b ? ToFfi(b) : null, p.ExportValue, ToFfi(p.Layout));

    internal static FormCommitResult ToPublic(GO.FormCommitResult r) => new((FormCommitStatus)(int)r.Status, r.Scripted, r.Diagnostics, r.Error);

    internal static FormBatchResult ToPublic(GO.FormBatchResult r) => new(
        [.. r.Applied.Select(ToPublic)], [.. r.Skipped.Select(s => new FormBatchSkip(s.Name, s.Reason))],
        [.. r.Failed.Select(f => new FormBatchFailure(f.FieldRef is { } x ? ToPublic(x) : null, f.Name, ToPublic(f.Error)))]);

    internal static GO.FormFilter? ToFfi(FormFilter? f) => f is null ? null : new(f.Family is { } family ? ToFfi(family) : null, f.Page is { } p ? ToFfi(p) : null, f.Name);

    static GO.FormChoiceOptionInput[]? ToFfi(IReadOnlyList<FormChoiceOptionInput>? options) => options is null ? null :
        [.. Arguments.NoNullElements(options, "options").Select(o => new GO.FormChoiceOptionInput(o.Label ?? throw new ArgumentException("An option needs its label."), o.Value ?? throw new ArgumentException("An option needs its value.")))];

    internal static GO.FormCreateFieldInput ToFfi(FormCreateFieldInput i) => new(
        ToFfi(i.Family), i.Name ?? throw new ArgumentException("A field needs its name."), ToFfi(i.Page), ToFfi(i.Bounds), ToFfi(i.Options), i.ExportValue,
        i.Purpose, ToFfi(i.Format), i.GroupId, ToFfiOrNull(i.Assignment), i.Placeholder, i.TakesImage, ToFfi(i.Layout));

    internal static GO.FormFieldPatch ToFfi(FormFieldPatch p) => new(
        p.Name, p.ReadOnly, p.Required, p.NoExport, p.AlternateName, p.MappingName, p.DefaultValue, WireInteger.ToUInt32(p.MaxLength, "max length"),
        ToFfi(p.Options), p.Purpose, ToFfi(p.Format), p.GroupId, ToFfiOrNull(p.Assignment), p.Placeholder, p.TakesImage, [.. (p.Clear ?? []).Select(k => (GO.FormFieldPatchKey)(int)Defined(k, "patch key"))]);

    internal static GO.FormDuplicateOptions ToFfi(FormDuplicateOptions? o) =>
        new(o?.Page is { } page ? ToFfi(page) : null, o?.Offset is { } offset ? ToFfiOffset(offset) : null, o?.Values ?? false);

    internal static FormDuplicateResult ToPublic(GO.FormDuplicateResult r) =>
        new(Fields(r.Fields), [.. r.Widgets.Select(ToPublic)], r.WidgetsJson, r.DroppedJson);

    internal static GO.FormRepeatOptions ToFfi(FormRepeatOptions o) => new(
        (o.Pages ?? throw new ArgumentNullException(nameof(o), "Repeat options need their pages.")) switch
        {
            FormRepeatPages.All => new GO.FormRepeatPages.All(),
            FormRepeatPages.Listed l => new GO.FormRepeatPages.Pages([.. (l.Pages ?? throw new ArgumentException("Listed pages are required.")).Select(ToFfi)]),
            var other => throw new ArgumentException($"Unknown repeat pages: {other}."),
        },
        o.As is { } a ? (GO.FormRepeatAs)(int)Defined(a, "repeat as") : null);

    internal static FormRepeatResult ToPublic(GO.FormRepeatResult r) =>
        new(Fields(r.Fields), [.. r.Widgets.Select(ToPublic)], r.WidgetsJson, r.DroppedJson);

    internal static FormImportResult ToPublic(GO.FormImportResult r) => new(Fields(r.Fields), r.RefMapJson, r.DroppedJson);

    internal static FormActivationResult ToPublic(GO.FormActivationResult r) => r switch
    {
        GO.FormActivationResult.Form f => new FormActivationResult.Committed(ToPublic(f.Result)),
        GO.FormActivationResult.Dispatched => new FormActivationResult.Dispatched(),
        _ => throw Unknown(r),
    };

    internal static GO.FormFocusOptions? ToFfi(FormFocusOptions? o) => o is null ? null : new(o.Select, o.Widget is { } w ? ToFfi(w) : null);

    internal static GO.FormFocusNextOptions? ToFfi(FormFocusNextOptions? o) => o is null ? null : new(o.Backward, o.Empty, o.Wrap, o.From is { } f ? ToFfi(f) : null);

    internal static FormEvent ToPublic(GO.FormEvent e) => e switch
    {
        GO.FormEvent.FocusChanged f => new FormEvent.FocusChanged(ToPublicOrNull(f.Field), f.Widget is { } w ? ToPublic(w) : null),
        GO.FormEvent.ValueChanged v => new FormEvent.ValueChanged(ToPublic(v.Field), v.OriginJson),
        GO.FormEvent.FieldCreated c => new FormEvent.FieldCreated(ToPublic(c.Field), c.OriginJson),
        GO.FormEvent.FieldUpdated u => new FormEvent.FieldUpdated(ToPublic(u.Field), u.OriginJson),
        GO.FormEvent.FieldDeleted d => new FormEvent.FieldDeleted(ToPublic(d.FieldRef), d.OriginJson),
        GO.FormEvent.ValidationRejected r => new FormEvent.ValidationRejected(ToPublic(r.Field), r.Messages),
        GO.FormEvent.Resynced => new FormEvent.Resynced(),
        GO.FormEvent.DesignGroupChanged d => new FormEvent.DesignGroupChanged(d.GroupId, ToPublic(d.Assignment)),
        GO.FormEvent.GroupsChanged g => new FormEvent.GroupsChanged(Groups(g.Groups)),
        _ => throw Unknown(e),
    };

    internal static FormSubmission ToPublic(GO.FormSubmission s) => new(ToPublic(s.Entries), s.Url, s.Method, s.Format);
}
