namespace EmbedPDF;

/// <summary>A form field, by its object number or its fully qualified name.</summary>
public abstract record FormFieldRef
{
    private protected FormFieldRef() { }

    /// <summary>The field's PDF object number.</summary>
    /// <param name="FieldObjectNumber">The object number.</param>
    public sealed record ObjectNumber(int FieldObjectNumber) : FormFieldRef;

    /// <summary>The field's fully qualified name, such as <c>address.city</c>.</summary>
    /// <param name="Name">The name.</param>
    public sealed record Fqn(string Name) : FormFieldRef;
}

/// <summary>A field's kind.</summary>
public enum FormFieldFamily
{
    /// <summary>A text field.</summary>
    Text,
    /// <summary>A checkbox.</summary>
    Checkbox,
    /// <summary>A radio group.</summary>
    Radio,
    /// <summary>A combo box.</summary>
    Combobox,
    /// <summary>A list box.</summary>
    Listbox,
    /// <summary>A push button.</summary>
    Pushbutton,
    /// <summary>A signature field.</summary>
    Signature,
    /// <summary>A field type this build does not model.</summary>
    Unknown,
}

/// <summary>Whether the document's form scripts run.</summary>
public enum FormValidation
{
    /// <summary>Run keystroke, validate, calculate and format scripts (needs the actions plugin with scripting on).</summary>
    Scripts,
    /// <summary>Run none.</summary>
    None,
}

/// <summary>What kind of form a document has.</summary>
public enum FormKind
{
    /// <summary>No form.</summary>
    None,
    /// <summary>An AcroForm.</summary>
    Acroform,
    /// <summary>An XFA form.</summary>
    Xfa,
}

/// <summary>What a widget activation's commit did.</summary>
public enum FormCommitStatus
{
    /// <summary>The value changed.</summary>
    Applied,
    /// <summary>It was already that value.</summary>
    Unchanged,
    /// <summary>A script or rule refused it.</summary>
    Rejected,
    /// <summary>It failed.</summary>
    Failed,
}

/// <summary>What setting a value did.</summary>
public enum FormSetValueStatus
{
    /// <summary>The value changed.</summary>
    Applied,
    /// <summary>It was already that value.</summary>
    Unchanged,
    /// <summary>A script or rule refused it.</summary>
    Rejected,
}

/// <summary>The control a field-settings property shows.</summary>
public enum FormSettingControl
{
    /// <summary>A text box.</summary>
    Text,
    /// <summary>A checkbox.</summary>
    Flag,
    /// <summary>A number.</summary>
    Number,
    /// <summary>An option list editor.</summary>
    Options,
    /// <summary>One choice of several.</summary>
    Choice,
    /// <summary>Several choices.</summary>
    Choices,
    /// <summary>Who fills the field in: one of <see cref="FormSettingProperty.Assignments"/>.</summary>
    Assignment,
    /// <summary>A date or a time format: one of <see cref="FormSettingProperty.FormatKinds"/>, with its patterns.</summary>
    Format,
}

/// <summary>A pointer or focus event on a widget, for its scripts.</summary>
public enum FormWidgetEvent
{
    /// <summary>The pointer entered.</summary>
    CursorEnter,
    /// <summary>The pointer left.</summary>
    CursorExit,
    /// <summary>A press.</summary>
    MouseDown,
    /// <summary>A release.</summary>
    MouseUp,
    /// <summary>The widget gained focus.</summary>
    Focus,
    /// <summary>The widget lost focus.</summary>
    Blur,
}

/// <summary>An optional field member a <see cref="FormFieldPatch"/> clears.</summary>
public enum FormFieldPatchKey
{
    /// <summary>The alternate name (tooltip).</summary>
    AlternateName,
    /// <summary>The export mapping name.</summary>
    MappingName,
    /// <summary>The default value.</summary>
    DefaultValue,
    /// <summary>The maximum length.</summary>
    MaxLength,
    /// <summary>The purpose: the field has none.</summary>
    Purpose,
    /// <summary>The format: the field has none, and loses the two scripts it was made of.</summary>
    Format,
    /// <summary>The group: the field is in none.</summary>
    GroupId,
    /// <summary>The placeholder: the field has none.</summary>
    Placeholder,
}

/// <summary>
/// How a push button's widget lays out its caption and its picture (<c>/MK /TP</c>): the seven
/// layouts of ISO 32000-2 Table 192. Every other widget has none.
/// </summary>
public enum FormWidgetLayout
{
    /// <summary>The caption alone.</summary>
    Caption,
    /// <summary>The picture alone.</summary>
    Image,
    /// <summary>The caption below the picture.</summary>
    CaptionBelow,
    /// <summary>The caption above the picture.</summary>
    CaptionAbove,
    /// <summary>The caption to the right of the picture.</summary>
    CaptionRight,
    /// <summary>The caption to the left of the picture.</summary>
    CaptionLeft,
    /// <summary>The caption over the picture.</summary>
    CaptionOver,
}

/// <summary>Which fields a user may fill.</summary>
public abstract record FormFillable
{
    private protected FormFillable() { }

    /// <summary>Every field.</summary>
    public sealed record All : FormFillable;

    /// <summary>No field.</summary>
    public sealed record None : FormFillable;

    /// <summary>Fields of these kinds.</summary>
    /// <param name="Families">The kinds.</param>
    public sealed record Kinds(IReadOnlyList<FormFieldFamily> Families) : FormFillable;
}

/// <summary>The focus ring.</summary>
/// <param name="Color">Its colour, or <see langword="null"/> for none.</param>
public sealed record FormFocusSettings(string? Color);

/// <summary>How fields are drawn while filling.</summary>
/// <param name="Border">The border colour, or <see langword="null"/> for none.</param>
/// <param name="Background">The background colour.</param>
/// <param name="Color">The highlight colour.</param>
/// <param name="Tint">How strongly a field shows its tint (its group's colour, <paramref name="AnyoneTintColor"/> or <paramref name="TintColor"/>), from 0 (not at all) to 1.</param>
/// <param name="TintColor">The tint of a field in no group, a CSS colour; <see langword="null"/> leaves such a field untinted.</param>
/// <param name="AnyoneTintColor">The tint of a field anyone fills in; <see langword="null"/> gives it <paramref name="TintColor"/>.</param>
/// <param name="Placeholder">The colour of what an empty field shows.</param>
/// <param name="Required">The edge of a required field of the user's that is still empty; <see langword="null"/> shows none.</param>
public sealed record FormFieldSettings(
    string? Border, string Background, string Color, double Tint, string? TintColor, string? AnyoneTintColor, string Placeholder, string? Required);

/// <summary>The form plugin's settings.</summary>
/// <param name="Validation">Whether scripts run.</param>
/// <param name="Focus">The focus ring.</param>
/// <param name="Fields">How fields are drawn.</param>
/// <param name="Fillable">Which fields may be filled.</param>
/// <param name="ToolsJson">The field tools as the app changed or added them, entry by entry, as JSON (<c>FormToolInput[]</c>); read when a document opens.</param>
public sealed record FormSettings(FormValidation Validation, FormFocusSettings Focus, FormFieldSettings Fields, FormFillable Fillable, string ToolsJson);

/// <summary>A change to the focus ring. Null members keep their value.</summary>
public sealed record FormFocusSettingsPatch
{
    /// <summary>The colour.</summary>
    public string? Color { get; init; }

    /// <summary>Removes the colour.</summary>
    public bool ClearColor { get; init; }
}

/// <summary>A change to how fields are drawn. Null members keep their value.</summary>
public sealed record FormFieldSettingsPatch
{
    /// <summary>The border colour.</summary>
    public string? Border { get; init; }

    /// <summary>Removes the border.</summary>
    public bool ClearBorder { get; init; }

    /// <summary>The background colour.</summary>
    public string? Background { get; init; }

    /// <summary>The highlight colour.</summary>
    public string? Color { get; init; }

    /// <summary>How strongly a field shows its tint, from 0 to 1. A NaN or an infinity is <see cref="PdfErrorCode.InvalidInput"/>.</summary>
    public double? Tint { get; init; }

    /// <summary>The tint of a field in no group.</summary>
    public string? TintColor { get; init; }

    /// <summary>Removes the tint of a field in no group.</summary>
    public bool ClearTintColor { get; init; }

    /// <summary>The tint of a field anyone fills in.</summary>
    public string? AnyoneTintColor { get; init; }

    /// <summary>Removes the tint of a field anyone fills in: it takes <see cref="TintColor"/>.</summary>
    public bool ClearAnyoneTintColor { get; init; }

    /// <summary>The colour of what an empty field shows.</summary>
    public string? Placeholder { get; init; }

    /// <summary>The edge of a required field of the user's that is still empty.</summary>
    public string? Required { get; init; }

    /// <summary>Removes that edge.</summary>
    public bool ClearRequired { get; init; }
}

/// <summary>A change to the form settings. Null members keep their value.</summary>
public sealed record FormSettingsPatch
{
    /// <summary>Whether scripts run.</summary>
    public FormValidation? Validation { get; init; }

    /// <summary>The focus ring.</summary>
    public FormFocusSettingsPatch? Focus { get; init; }

    /// <summary>How fields are drawn.</summary>
    public FormFieldSettingsPatch? Fields { get; init; }

    /// <summary>Which fields may be filled.</summary>
    public FormFillable? Fillable { get; init; }

    /// <summary>The whole list of field tools, as JSON (<c>FormToolInput[]</c>); what is no list is <see cref="PdfErrorCode.InvalidInput"/>.</summary>
    public string? ToolsJson { get; init; }
}

/// <summary>One property a field's settings panel shows.</summary>
/// <param name="Key">The member it edits.</param>
/// <param name="Control">Its control.</param>
/// <param name="Label">Its label.</param>
/// <param name="LabelKey">Its label's translation key.</param>
/// <param name="Min">A number's minimum.</param>
/// <param name="Free">Whether a choice takes values outside its options.</param>
/// <param name="Options">A choice's options.</param>
/// <param name="Trimmed">A text control whose value is trimmed (the placeholder).</param>
/// <param name="MaxLength">The longest a text control's value may be, in characters.</param>
/// <param name="Assignments">An <see cref="FormSettingControl.Assignment"/> control's choices, in order.</param>
/// <param name="FormatKinds">A <see cref="FormSettingControl.Format"/> control's kinds (<c>date</c>, <c>time</c>).</param>
/// <param name="DatePatterns">A <see cref="FormSettingControl.Format"/> control's standard date patterns.</param>
/// <param name="TimePatterns">A <see cref="FormSettingControl.Format"/> control's standard time patterns.</param>
public sealed record FormSettingProperty(
    string Key, FormSettingControl Control, string Label, string LabelKey, double? Min, bool? Free, IReadOnlyList<string>? Options,
    bool? Trimmed, int? MaxLength, IReadOnlyList<FormFieldAssignment>? Assignments, IReadOnlyList<string>? FormatKinds,
    IReadOnlyList<string>? DatePatterns, IReadOnlyList<string>? TimePatterns);

/// <summary>A field's settings panel.</summary>
/// <param name="Properties">Its properties.</param>
/// <param name="ValuesJson">Their values, as JSON.</param>
public sealed record FormFieldPanelSettings(IReadOnlyList<FormSettingProperty> Properties, string ValuesJson);

/// <summary>An option of a choice field.</summary>
/// <param name="Label">What it shows.</param>
/// <param name="Value">Its export value.</param>
/// <param name="Selected">Whether it is selected.</param>
public sealed record FormChoiceOption(string Label, string Value, bool Selected);

/// <summary>An option to give a choice field.</summary>
/// <param name="Label">What it shows.</param>
/// <param name="Value">Its export value.</param>
public sealed record FormChoiceOptionInput(string Label, string Value);

/// <summary>A field's kind-specific state.</summary>
public abstract record FormFieldDetail
{
    private protected FormFieldDetail() { }

    /// <summary>A text field.</summary>
    public sealed record Text(string Value, string DefaultValue, int? MaxLength, bool Multiline, bool Password, bool Comb) : FormFieldDetail;

    /// <summary>A checkbox.</summary>
    /// <param name="Checked">Whether it is on.</param>
    /// <param name="ExportValue">The value it has when on.</param>
    /// <param name="HasValuesList">Whether the field names its values in a list (<c>/Opt</c>) rather than by its buttons' on-states.</param>
    public sealed record Checkbox(bool Checked, string ExportValue, bool HasValuesList) : FormFieldDetail;

    /// <summary>A radio group.</summary>
    /// <param name="Value">The value of the button that is on.</param>
    /// <param name="RadiosInUnison">Whether buttons of one value go on together.</param>
    /// <param name="NoToggleToOff">Whether one button always stays on.</param>
    /// <param name="HasValuesList">Whether the field names its values in a list (<c>/Opt</c>) rather than by its buttons' on-states.</param>
    public sealed record Radio(string Value, bool RadiosInUnison, bool NoToggleToOff, bool HasValuesList) : FormFieldDetail;

    /// <summary>A combo box.</summary>
    public sealed record Combobox(string Value, string DefaultValue, bool Edit, IReadOnlyList<FormChoiceOption> Options) : FormFieldDetail;

    /// <summary>A list box.</summary>
    public sealed record Listbox(IReadOnlyList<string> SelectedValues, bool MultiSelect, IReadOnlyList<FormChoiceOption> Options) : FormFieldDetail;

    /// <summary>A push button.</summary>
    /// <param name="HasImage">Whether it holds a picture (<see cref="FormCapability.SetButtonImageAsync"/> puts one in or takes it out).</param>
    /// <param name="TakesImage">Whether it is an image field, whose press asks for a picture (<see cref="FormCapability.SetFieldImageAsync"/>).</param>
    public sealed record Pushbutton(bool HasImage, bool TakesImage) : FormFieldDetail;

    /// <summary>A signature field.</summary>
    public sealed record Signature(bool Signed) : FormFieldDetail;

    /// <summary>A field type this build does not model.</summary>
    public sealed record Unknown(string RawValue) : FormFieldDetail;
}

/// <summary>A checkbox's or radio button's states.</summary>
/// <param name="OnState">Its on appearance state.</param>
/// <param name="ExportValue">Its export value.</param>
/// <param name="Checked">Whether it is on.</param>
public sealed record FormToggleWidget(string OnState, string ExportValue, bool Checked);

/// <summary>One widget of a field.</summary>
/// <param name="AnnotationRef">Its annotation.</param>
/// <param name="ObjectNumber">Its object number.</param>
/// <param name="Page">Its page.</param>
/// <param name="Toggle">Its toggle states, for a checkbox or radio button.</param>
public sealed record FormWidget(AnnotationRef? AnnotationRef, int ObjectNumber, PageRef? Page, FormToggleWidget? Toggle);

/// <summary>
/// A text field's or a dropdown's format: a date or a time with its pattern,
/// or <see cref="Other"/> for any other format script. A write takes a date
/// or a time; <see cref="Other"/> is read, never written, and a write of it
/// is <see cref="PdfErrorCode.InvalidInput"/>.
/// </summary>
public abstract record FormFieldFormat
{
    private protected FormFieldFormat() { }

    /// <summary>A date.</summary>
    /// <param name="Pattern">Its pattern, such as <c>yyyy-mm-dd</c>.</param>
    public sealed record Date(string Pattern) : FormFieldFormat;

    /// <summary>A time.</summary>
    /// <param name="Pattern">Its pattern, such as <c>HH:MM</c>.</param>
    public sealed record Time(string Pattern) : FormFieldFormat;

    /// <summary>A format script that is neither.</summary>
    public sealed record Other : FormFieldFormat;
}

/// <summary>Who fills a field in: one group's signers, every signer (initials and a date beside each signature), or no one in particular.</summary>
public abstract record FormFieldAssignment
{
    private protected FormFieldAssignment() { }

    /// <summary>One group's signers.</summary>
    /// <param name="GroupId">The group.</param>
    public sealed record Group(string GroupId) : FormFieldAssignment;

    /// <summary>Every signer.</summary>
    public sealed record Anyone : FormFieldAssignment;

    /// <summary>No one in particular.</summary>
    public sealed record Unassigned : FormFieldAssignment;
}

/// <summary>Which lock of a signature covers a field.</summary>
public enum FormFieldLockSource
{
    /// <summary>The signature's FieldMDP lock.</summary>
    FieldMdp,
    /// <summary>The <c>/Lock</c> of the field it signed.</summary>
    Lock,
}

/// <summary>The signed signature that locked a field: a fill is refused under the <c>protect</c> policy, a sign always.</summary>
/// <param name="SignatureIndex">The signature's index in the signature plugin's list.</param>
/// <param name="Source">Which of its locks covers the field.</param>
public sealed record FormFieldSignatureLock(int SignatureIndex, FormFieldLockSource Source);

/// <summary>A form field.</summary>
/// <param name="FieldRef">The reference the field calls take for it.</param>
/// <param name="Name">Its fully qualified name, such as <c>billing.name</c>.</param>
/// <param name="Family">Which kind of control it is: text, checkbox, radio group, combo box, list box, push button, signature, or a type this build doesn't model.</param>
/// <param name="Recovered">The field was found only through a page's <c>/Annots</c>, not the form's field tree.</param>
/// <param name="ReadOnly">The field's read-only flag is set.</param>
/// <param name="Required">The field's required flag is set.</param>
/// <param name="NoExport">The field's no-export flag is set: a submit leaves it out.</param>
/// <param name="AlternateName">Its <c>/TU</c>, the tooltip and accessible name, or <see langword="null"/>.</param>
/// <param name="MappingName">Its <c>/TM</c>, the name its value exports under, or <see langword="null"/>.</param>
/// <param name="GroupId">Its group, the shorthand of <paramref name="Assignment"/>: <see langword="null"/> for anyone and for no one in particular.</param>
/// <param name="Assignment">Who fills it in.</param>
/// <param name="Placeholder">What it shows while it is empty, as its author wrote it, or <see langword="null"/>.</param>
/// <param name="LockedBy">The signed signature that locked it, or <see langword="null"/>.</param>
/// <param name="Purpose">What its value means (<c>email</c>, <c>date-signed</c>, a name the app chose), or <see langword="null"/>.</param>
/// <param name="Format">A text field's or a dropdown's format, or <see langword="null"/>.</param>
/// <param name="Detail">Its kind's own state: a text field's value, a checkbox's state, a choice field's options.</param>
/// <param name="Widgets">The boxes it shows in, on its pages.</param>
/// <param name="FieldsJson">The engine's whole field record, as JSON: attribution, the value entries and the actions this record doesn't type.</param>
public sealed record FormField(
    FormFieldRef FieldRef, string Name, FormFieldFamily Family, bool Recovered, bool ReadOnly, bool Required, bool NoExport,
    string? AlternateName, string? MappingName, string? GroupId, FormFieldAssignment Assignment, string? Placeholder, FormFieldSignatureLock? LockedBy,
    string? Purpose, FormFieldFormat? Format, FormFieldDetail Detail, IReadOnlyList<FormWidget> Widgets, string FieldsJson);

/// <summary>A document's form.</summary>
/// <param name="FormKind">What kind it is.</param>
/// <param name="NeedsAppearances">Whether the file asks viewers to draw appearances.</param>
/// <param name="Fields">Its fields.</param>
/// <param name="CalculationOrder">The calculation order; a null entry is a field the engine could not resolve.</param>
/// <param name="WidgetsJson">Its widgets, as JSON.</param>
public sealed record FormSnapshot(FormKind FormKind, bool NeedsAppearances, IReadOnlyList<FormField> Fields, IReadOnlyList<FormFieldRef?> CalculationOrder, string WidgetsJson);

/// <summary>What a validation found.</summary>
/// <param name="Valid">Whether every required field has a value.</param>
/// <param name="Missing">The required fields without one.</param>
/// <param name="Required">Every required field of yours, empty or not, in page order.</param>
public sealed record FormValidationResult(bool Valid, IReadOnlyList<FormField> Missing, IReadOnlyList<FormField> Required);

/// <summary>A field whose value one of its own rules refuses.</summary>
/// <param name="Field">The field.</param>
/// <param name="Message">What the rule says, or <see langword="null"/> for a rule that refuses without a word.</param>
public sealed record FormInvalidValue(FormField Field, string? Message);

/// <summary>What <see cref="FormCapability.ValidateValuesAsync"/> found: what a validation finds, and the values a rule refuses.</summary>
/// <param name="Valid">Nothing is missing and no value is refused.</param>
/// <param name="Missing">The required fields of yours that are empty.</param>
/// <param name="Required">Every required field of yours.</param>
/// <param name="Invalid">The fields of yours whose value a rule refuses, in page order.</param>
public sealed record FormValuesValidation(bool Valid, IReadOnlyList<FormField> Missing, IReadOnlyList<FormField> Required, IReadOnlyList<FormInvalidValue> Invalid);

/// <summary>Why <see cref="FormCapability.PrefillAsync"/> left a field.</summary>
public enum FormPrefillSkipReason
{
    /// <summary>It holds a value.</summary>
    Filled,
    /// <summary>The app has nothing for its purpose.</summary>
    NoValue,
    /// <summary>Anyone fills it in: a name or an address is one signer's.</summary>
    ForAnyone,
}

/// <summary>A field <see cref="FormCapability.PrefillAsync"/> left.</summary>
public sealed record FormPrefillSkip(FormFieldRef FieldRef, FormPrefillSkipReason Reason);

/// <summary>What <see cref="FormCapability.PrefillAsync"/> did.</summary>
public sealed record FormPrefillResult(IReadOnlyList<FormFieldRef> Applied, IReadOnlyList<FormPrefillSkip> Skipped, IReadOnlyList<FormBatchFailure> Failed);

/// <summary>A purpose the form plugin knows.</summary>
/// <param name="Id">The word a field carries as its purpose.</param>
/// <param name="Label">What it is called, in the viewer's language.</param>
public sealed record FormPurpose(string Id, string Label);

/// <summary>What the form layer does now.</summary>
public enum FormLayerMode
{
    /// <summary>Fields take input.</summary>
    Fill,
    /// <summary>Design mode: the widgets are lent to the annotation plugin.</summary>
    Design,
    /// <summary>The active tool fills nothing in: fields show and take no input.</summary>
    Show,
}

/// <summary>Where a placeholder sits across its box.</summary>
public enum FormPlaceholderAlign
{
    /// <summary>At the left.</summary>
    Left,
    /// <summary>In the middle.</summary>
    Center,
    /// <summary>At the right.</summary>
    Right,
}

/// <summary>A widget annotation as the form editor reads it.</summary>
/// <param name="AnnotationRef">Its annotation.</param>
/// <param name="Page">Its page.</param>
/// <param name="Bounds">Its box, page space.</param>
/// <param name="Layout">A push button's layout of its caption and picture; <see langword="null"/> for every other widget.</param>
/// <param name="FieldsJson">Its members, as JSON.</param>
public sealed record FormWidgetRecord(AnnotationRef AnnotationRef, PageRef Page, PdfRect Bounds, FormWidgetLayout? Layout, string FieldsJson);

/// <summary>What <see cref="FormCapability.SetButtonImageAsync"/> wrote.</summary>
/// <param name="Field">The field now.</param>
/// <param name="Widgets">The widgets it drew again.</param>
public sealed record FormFieldUpdateResult(FormField Field, IReadOnlyList<FormWidgetRecord> Widgets);

/// <summary>Where calculations move to in the calculation order.</summary>
public abstract record FormCalculationPosition
{
    private protected FormCalculationPosition() { }

    /// <summary>First.</summary>
    public sealed record Start : FormCalculationPosition;

    /// <summary>Last.</summary>
    public sealed record End : FormCalculationPosition;

    /// <summary>Just before a field.</summary>
    public sealed record Before(FormFieldRef Field) : FormCalculationPosition;

    /// <summary>Just after a field.</summary>
    public sealed record After(FormFieldRef Field) : FormCalculationPosition;
}

/// <summary>A value to give a field.</summary>
public abstract record FormValueInput
{
    private protected FormValueInput() { }

    /// <summary>Text, or a choice's value; <see langword="null"/> clears it.</summary>
    /// <param name="Text">The value.</param>
    public sealed record Value(string? Text) : FormValueInput;

    /// <summary>A checkbox's state.</summary>
    /// <param name="IsChecked">On or off.</param>
    public sealed record Checked(bool IsChecked) : FormValueInput;

    /// <summary>A list box's selection.</summary>
    /// <param name="Values">The selected values.</param>
    public sealed record SelectedValues(IReadOnlyList<string> Values) : FormValueInput;
}

/// <summary>One value of a batch.</summary>
/// <param name="FieldRef">The field.</param>
/// <param name="Value">Its value.</param>
public sealed record FormValueEntry(FormFieldRef FieldRef, FormValueInput Value);

/// <summary>The control a widget fills with.</summary>
public abstract record FormFillControl
{
    private protected FormFillControl() { }

    /// <summary>A text box.</summary>
    public sealed record Text(string Value, bool Multiline, bool Password, int? MaxLength, bool Comb) : FormFillControl;

    /// <summary>A checkbox or radio button.</summary>
    /// <param name="Radio">It's a radio button; otherwise a checkbox.</param>
    /// <param name="Checked">It's on.</param>
    /// <param name="ExportValue">What the form data holds while it's on.</param>
    /// <param name="InGroup">A radio button's place among its group's buttons in Tab's order, or <see langword="null"/>.</param>
    public sealed record Toggle(bool Radio, bool Checked, string ExportValue, FormGroupPosition? InGroup) : FormFillControl;

    /// <summary>A combo or list box.</summary>
    public sealed record Choice(bool List, bool Edit, bool Multi, IReadOnlyList<FormChoiceOption> Options, IReadOnlyList<string> Selected) : FormFillControl;

    /// <summary>A push button.</summary>
    public sealed record Button : FormFillControl;

    /// <summary>A signature field.</summary>
    public sealed record Signature(bool Signed) : FormFillControl;

    /// <summary>A box of an image field: a press makes it the target of a picture.</summary>
    /// <param name="HasImage">The field holds a picture.</param>
    public sealed record Image(bool HasImage) : FormFillControl;
}

/// <summary>Where a radio button comes among its group's buttons: <paramref name="Position"/> of <paramref name="Size"/>, from 1.</summary>
/// <param name="Position">Its place.</param>
/// <param name="Size">How many buttons the group has.</param>
public sealed record FormGroupPosition(int Position, int Size);

/// <summary>The colour a record shows in beside its own look, and how strongly: a form field's tint. Never written into the PDF.</summary>
/// <param name="Color">A CSS colour.</param>
/// <param name="Strength">From 0 to 1, the form's <see cref="FormFieldSettings.Tint"/>.</param>
/// <param name="Setting">The setting the colour is the value of, by its path (<c>form.fields.tintColor</c>), for a colour that is one; <see langword="null"/> for a group's.</param>
public sealed record RecordAccent(string Color, double Strength, string? Setting = null);

/// <summary>What a lent record shows while it holds nothing, from its lender: an empty form field's placeholder. Never written into the PDF.</summary>
/// <param name="Text">A few words.</param>
/// <param name="Color">The colour they are written in.</param>
/// <param name="Align">Where they sit across the box (<c>left</c>, <c>center</c>, <c>right</c>); <see langword="null"/> where the record aligns its text.</param>
public sealed record RecordPlaceholder(string Text, string Color, string? Align);

/// <summary>The edge a lent record shows when it has no border and no accent, from its lender: a form field in design mode. Never written into the PDF.</summary>
/// <param name="Color">A CSS colour, or <see langword="null"/> for the lender's default edge.</param>
public sealed record RecordOutline(string? Color);

/// <summary>A widget to fill, as a page's fill layer lists it.</summary>
/// <param name="FieldRef">The field the widget fills, as the field calls take it.</param>
/// <param name="AnnotObjectNumber">The widget annotation's object number.</param>
/// <param name="AnnotationRef">The widget's annotation, or <see langword="null"/> when its field doesn't list it.</param>
/// <param name="Bounds">The rect the widget stands in, page space; for a turned widget it holds the turned frame.</param>
/// <param name="Frame">The frame its contents are laid out in before its turn, page space; <paramref name="Bounds"/> for an unturned widget.</param>
/// <param name="Rotation">Its quarter turn: 0, 90, 180 or 270 degrees clockwise about the middle of <paramref name="Frame"/>.</param>
/// <param name="GroupId">Its field's group, or <see langword="null"/>.</param>
/// <param name="Assignment">Who fills its field in.</param>
/// <param name="CanFill">The session may fill the field in, whatever <see cref="FormSettings.Fillable"/> says, and no signature locked it.</param>
/// <param name="Yours">The field is the user's to fill in now: only such a box shows its tint, its edge and its placeholder.</param>
/// <param name="Required">The field is required.</param>
/// <param name="Empty">The field holds no value.</param>
/// <param name="Purpose">What its field's value means, or <see langword="null"/>.</param>
/// <param name="Format">A text field's or a dropdown's format, or <see langword="null"/>.</param>
/// <param name="Placeholder">What the box shows while it is empty and <paramref name="Yours"/>: the field's own placeholder, else its purpose's label; or <see langword="null"/>.</param>
/// <param name="PlaceholderAlign">Where the placeholder sits across the box.</param>
/// <param name="Hint">A sentence about the field for people, or <see langword="null"/>.</param>
/// <param name="Accent">The box's tint while it is <paramref name="Yours"/>, or <see langword="null"/>.</param>
/// <param name="LookJson">The widget's own look (border, background, text style), as JSON.</param>
/// <param name="Disabled">Draw the box but don't take input: the field is read-only, the session may not fill it, or filling is turned off.</param>
/// <param name="Label">Its accessible name. A radio button's names its option too (<c>Plan: monthly</c>), and a field of a labeled group or of anyone ends with whose it is (<c>Return by, Anyone</c>).</param>
/// <param name="Control">The control it fills with.</param>
public sealed record FormFillItem(
    FormFieldRef FieldRef, int AnnotObjectNumber, AnnotationRef? AnnotationRef, PdfRect Bounds, PdfRect Frame, double Rotation,
    string? GroupId, FormFieldAssignment Assignment, bool CanFill, bool Yours, bool Required, bool Empty, string? Purpose, FormFieldFormat? Format,
    string? Placeholder, FormPlaceholderAlign PlaceholderAlign, string? Hint, RecordAccent? Accent, string LookJson, bool Disabled, string Label,
    FormFillControl Control);

/// <summary>The widget under a point.</summary>
/// <param name="AnnotObjectNumber">Its object number.</param>
/// <param name="Field">Its field.</param>
/// <param name="Bounds">The rect it stands in, page space.</param>
/// <param name="Frame">Its frame before its turn, page space.</param>
/// <param name="Rotation">Its quarter turn, degrees clockwise.</param>
/// <param name="ImageBox">The box is an image field's.</param>
public sealed record FormWidgetHit(int AnnotObjectNumber, FormField Field, PdfRect Bounds, PdfRect Frame, double Rotation, bool ImageBox);

/// <summary>One of the document's groups as people see them.</summary>
/// <param name="Id">The id its fields carry as <see cref="FormField.GroupId"/>.</param>
/// <param name="Label">Who the group is, or <see langword="null"/> when the app gave it no label.</param>
/// <param name="Color">The CSS colour its fields show in: the app's, else one of eight by the group's place in the list.</param>
public sealed record FormGroup(string Id, string? Label, string Color);

/// <summary>One of the document's groups as the app names it with <see cref="FormCapability.SetGroupsAsync"/>.</summary>
/// <param name="Id">The id its fields carry, and the one the permissions name.</param>
public sealed record FormGroupInput(string Id)
{
    /// <summary>Who the group is, for people.</summary>
    public string? Label { get; init; }

    /// <summary>A CSS colour; left out, the group gets one of eight by its place.</summary>
    public string? Color { get; init; }
}

/// <summary>Where UI attaches to one box of a field: its page and where the box stands, following the box as it is moved in design mode.</summary>
/// <param name="Page">Its page.</param>
/// <param name="Bounds">Where it stands, page space.</param>
public sealed record FormWidgetAnchor(PageRef Page, PdfRect Bounds);

/// <summary>Where a new widget goes.</summary>
public sealed record FormWidgetPlacement
{
    /// <summary>Its page.</summary>
    public PageRef? Page { get; init; }

    /// <summary>Its box, page space.</summary>
    public PdfRect? Bounds { get; init; }

    /// <summary>A checkbox's or radio button's export value.</summary>
    public string? ExportValue { get; init; }

    /// <summary>A push button's layout; left out, <see cref="FormWidgetLayout.Caption"/>. <see cref="PdfErrorCode.InvalidInput"/> for any other kind.</summary>
    public FormWidgetLayout? Layout { get; init; }
}

/// <summary>A widget added to a field.</summary>
/// <param name="Field">The field now.</param>
/// <param name="WidgetJson">The widget, as JSON.</param>
public sealed record FormWidgetAdded(FormField Field, string WidgetJson);

/// <summary>What committing a value did.</summary>
public sealed record FormCommitResult(FormCommitStatus Status, bool Scripted, IReadOnlyList<string> Diagnostics, string? Error);

/// <summary>What setting a value did.</summary>
/// <param name="Field">The field now.</param>
/// <param name="Status">What happened.</param>
public sealed record FormSetValueResult(FormField Field, FormSetValueStatus Status);

/// <summary>A value a batch could not set.</summary>
public sealed record FormBatchFailure(FormFieldRef? FieldRef, string? Name, PluginErrorInfo Error);

/// <summary>A value a batch skipped.</summary>
/// <param name="Name">The field name.</param>
/// <param name="Reason">Why.</param>
public sealed record FormBatchSkip(string Name, string Reason);

/// <summary>What a batch of values did.</summary>
public sealed record FormBatchResult(IReadOnlyList<FormFieldRef> Applied, IReadOnlyList<FormBatchSkip> Skipped, IReadOnlyList<FormBatchFailure> Failed);

/// <summary>Which fields <see cref="FormCapability.GetFieldsAsync"/> returns.</summary>
public sealed record FormFilter
{
    /// <summary>Only this kind.</summary>
    public FormFieldFamily? Family { get; init; }

    /// <summary>Only fields with a widget on this page.</summary>
    public PageRef? Page { get; init; }

    /// <summary>Only this name.</summary>
    public string? Name { get; init; }
}

/// <summary>A new field and its first widget.</summary>
/// <param name="Family">Its kind.</param>
/// <param name="Name">Its name.</param>
/// <param name="Page">Its widget's page.</param>
/// <param name="Bounds">Its widget's box, page space.</param>
public sealed record FormCreateFieldInput(FormFieldFamily Family, string Name, PageRef Page, PdfRect Bounds)
{
    /// <summary>A choice field's options.</summary>
    public IReadOnlyList<FormChoiceOptionInput>? Options { get; init; }

    /// <summary>A checkbox's or radio button's export value.</summary>
    public string? ExportValue { get; init; }

    /// <summary>What its value means.</summary>
    public string? Purpose { get; init; }

    /// <summary>A text field's or a dropdown's date or time format.</summary>
    public FormFieldFormat? Format { get; init; }

    /// <summary>The group that fills it in, the shorthand of <see cref="Assignment"/>; <see cref="PdfErrorCode.PermissionDenied"/> for a group the session may not put a field in.</summary>
    public string? GroupId { get; init; }

    /// <summary>Who fills it in; left out, <see cref="GroupId"/>'s, else no one in particular. <see cref="PdfErrorCode.InvalidInput"/> beside <see cref="GroupId"/>, and for anyone on a signature field.</summary>
    public FormFieldAssignment? Assignment { get; init; }

    /// <summary>What it shows while it is empty, 1 to 256 characters; a blank one is <see cref="PdfErrorCode.InvalidInput"/>.</summary>
    public string? Placeholder { get; init; }

    /// <summary><see langword="true"/> makes a push button an image field; <see cref="PdfErrorCode.InvalidInput"/> for any other kind.</summary>
    public bool? TakesImage { get; init; }

    /// <summary>A push button's widget layout; left out, <see cref="FormWidgetLayout.Caption"/>. <see cref="PdfErrorCode.InvalidInput"/> for any other kind.</summary>
    public FormWidgetLayout? Layout { get; init; }
}

/// <summary>A change to a field. Null members keep their value.</summary>
public sealed record FormFieldPatch
{
    /// <summary>Its partial name.</summary>
    public string? Name { get; init; }
    /// <summary>Read-only.</summary>
    public bool? ReadOnly { get; init; }
    /// <summary>Required.</summary>
    public bool? Required { get; init; }
    /// <summary>Left out of the PDF's submit actions. <see cref="FormCapability.ExportValuesAsync"/> still includes it.</summary>
    public bool? NoExport { get; init; }
    /// <summary>The alternate name (tooltip).</summary>
    public string? AlternateName { get; init; }
    /// <summary>The export mapping name.</summary>
    public string? MappingName { get; init; }
    /// <summary>The default value.</summary>
    public string? DefaultValue { get; init; }
    /// <summary>A text field's maximum length, 0 or more.</summary>
    public int? MaxLength { get; init; }
    /// <summary>A choice field's options.</summary>
    public IReadOnlyList<FormChoiceOptionInput>? Options { get; init; }
    /// <summary>What its value means.</summary>
    public string? Purpose { get; init; }
    /// <summary>A text field's or a dropdown's date or time format, with the two scripts it is made of.</summary>
    public FormFieldFormat? Format { get; init; }
    /// <summary>The group that fills it in; <see cref="PdfErrorCode.PermissionDenied"/> for a group the session may not put a field in.</summary>
    public string? GroupId { get; init; }
    /// <summary>Who fills it in; <see cref="PdfErrorCode.InvalidInput"/> beside <see cref="GroupId"/> or a group clear, and for anyone on a signature field.</summary>
    public FormFieldAssignment? Assignment { get; init; }
    /// <summary>What it shows while it is empty, 1 to 256 characters.</summary>
    public string? Placeholder { get; init; }
    /// <summary>Whether a push button is an image field.</summary>
    public bool? TakesImage { get; init; }
    /// <summary>The optional members to clear.</summary>
    public IReadOnlyList<FormFieldPatchKey>? Clear { get; init; }
}

/// <summary>How <see cref="FormCapability.DuplicateAsync"/> and <see cref="FormCapability.DuplicateWidgetsAsync"/> copy.</summary>
public sealed record FormDuplicateOptions
{
    /// <summary>The page the copied widgets go on. Left out, each goes on its original's page.</summary>
    public PageRef? Page { get; init; }

    /// <summary>How far each copied widget moves, in page points: <c>X</c> to the right, <c>Y</c> down. A NaN or an infinity is <see cref="PdfErrorCode.InvalidInput"/>.</summary>
    public PdfPoint? Offset { get; init; }

    /// <summary>Whether a new field gets its original's value. Left <see langword="false"/>, it starts empty.</summary>
    public bool Values { get; init; }
}

/// <summary>What a duplicate made.</summary>
/// <param name="Fields">The fields made, and each field that got a new button, as they are now.</param>
/// <param name="Widgets">The new widgets; for <see cref="FormCapability.DuplicateWidgetsAsync"/>, in the order of the widgets given.</param>
/// <param name="WidgetsJson">The new widgets as the engine wrote them, a JSON array in the same order.</param>
/// <param name="DroppedJson">What was left out and why, as JSON.</param>
public sealed record FormDuplicateResult(IReadOnlyList<FormField> Fields, IReadOnlyList<AnnotationRef> Widgets, string WidgetsJson, string DroppedJson);

/// <summary>The pages <see cref="FormCapability.RepeatAsync"/> puts a field on.</summary>
public abstract record FormRepeatPages
{
    private protected FormRepeatPages() { }

    /// <summary>Every page of the document.</summary>
    public sealed record All : FormRepeatPages;

    /// <summary>These pages, in this order.</summary>
    /// <param name="Pages">The pages.</param>
    public sealed record Listed(IReadOnlyList<PageRef> Pages) : FormRepeatPages;
}

/// <summary>What each page gets from <see cref="FormCapability.RepeatAsync"/>.</summary>
public enum FormRepeatAs
{
    /// <summary>One more widget of the field.</summary>
    Boxes,
    /// <summary>A new field of its own, named as a copy is, with no value.</summary>
    Fields,
}

/// <summary>How <see cref="FormCapability.RepeatAsync"/> repeats a field.</summary>
/// <param name="Pages">The pages the field goes on, required as upstream's <c>pages</c> is: <see cref="FormRepeatPages.All"/> or a list.</param>
public sealed record FormRepeatOptions(FormRepeatPages Pages)
{
    /// <summary>What each page gets. Left out, what the field holds says which.</summary>
    public FormRepeatAs? As { get; init; }
}

/// <summary>What a repeat made.</summary>
/// <param name="Fields">As boxes, the field as it is now; as fields, the new fields, page by page. Empty when no page got anything.</param>
/// <param name="Widgets">The new widgets, page by page.</param>
/// <param name="WidgetsJson">The new widgets as the engine wrote them, a JSON array in the same order.</param>
/// <param name="DroppedJson">What was left out and why, as JSON.</param>
public sealed record FormRepeatResult(IReadOnlyList<FormField> Fields, IReadOnlyList<AnnotationRef> Widgets, string WidgetsJson, string DroppedJson);

/// <summary>What an import created.</summary>
/// <param name="Fields">The new fields.</param>
/// <param name="RefMapJson">Bundle refs to new refs, as JSON.</param>
/// <param name="DroppedJson">What the import left out and why, as JSON.</param>
public sealed record FormImportResult(IReadOnlyList<FormField> Fields, string RefMapJson, string DroppedJson);

/// <summary>What a click on a widget did.</summary>
public abstract record FormActivationResult
{
    private protected FormActivationResult() { }

    /// <summary>A check box or radio button: its click script ran, if it has one. The click itself doesn't change the value; set that with <see cref="FormCapability.SetValueAsync"/>.</summary>
    /// <param name="Result">What the script changed; <see cref="FormCommitStatus.Unchanged"/> without one.</param>
    public sealed record Committed(FormCommitResult Result) : FormActivationResult;

    /// <summary>The click went to the widget's actions.</summary>
    public sealed record Dispatched : FormActivationResult;
}

/// <summary>How <see cref="FormCapability.FocusAsync"/> focuses.</summary>
public sealed record FormFocusOptions
{
    /// <summary>Selects the field's text.</summary>
    public bool Select { get; init; }

    /// <summary>The widget to focus, for a field with several.</summary>
    public AnnotationRef? Widget { get; init; }
}

/// <summary>How <see cref="FormCapability.FocusNextAsync"/> moves.</summary>
public sealed record FormFocusNextOptions
{
    /// <summary>Backward in tab order.</summary>
    public bool Backward { get; init; }

    /// <summary>Only to an empty field.</summary>
    public bool Empty { get; init; }

    /// <summary>Wraps around at the end.</summary>
    public bool Wrap { get; init; }

    /// <summary>Where to start; the focused field when left out.</summary>
    public FormFieldRef? From { get; init; }
}

/// <summary>Something the form plugin did.</summary>
public abstract record FormEvent
{
    private protected FormEvent() { }

    /// <summary>Focus moved.</summary>
    public sealed record FocusChanged(FormField? Field, AnnotationRef? Widget) : FormEvent;

    /// <summary>A value changed.</summary>
    public sealed record ValueChanged(FormField Field, string OriginJson) : FormEvent;

    /// <summary>A field was created.</summary>
    public sealed record FieldCreated(FormField Field, string OriginJson) : FormEvent;

    /// <summary>A field changed.</summary>
    public sealed record FieldUpdated(FormField Field, string OriginJson) : FormEvent;

    /// <summary>A field was deleted.</summary>
    public sealed record FieldDeleted(FormFieldRef FieldRef, string OriginJson) : FormEvent;

    /// <summary>A script or rule refused a value.</summary>
    public sealed record ValidationRejected(FormField Field, IReadOnlyList<string> Messages) : FormEvent;

    /// <summary>The form was re-read from the engine.</summary>
    public sealed record Resynced : FormEvent;

    /// <summary>Who fields placed with a tool are for changed.</summary>
    /// <param name="GroupId">The group now, the shorthand of <paramref name="Assignment"/>, or <see langword="null"/> for none.</param>
    /// <param name="Assignment">Who they are for now.</param>
    public sealed record DesignGroupChanged(string? GroupId, FormFieldAssignment Assignment) : FormEvent;

    /// <summary>Who the document's groups are changed.</summary>
    /// <param name="Groups">The groups as <see cref="FormCapability.GetGroupsAsync"/> gives them now.</param>
    public sealed record GroupsChanged(IReadOnlyList<FormGroup> Groups) : FormEvent;
}

/// <summary>
/// A view's text input for a widget: the form plugin moves keyboard focus
/// to it. Called on the kernel thread; a throw is logged and dropped, and
/// disposing the viewer there throws <see cref="InvalidOperationException"/>.
/// </summary>
public interface IFormFocusTarget
{
    /// <summary>
    /// Whether the control takes the cursor now, asked each time the cursor is
    /// about to move: <see langword="false"/> for a box that holds nothing to
    /// focus (a signature field nobody here can sign), so focus and Tab pass
    /// over its field. A throw counts as <see langword="true"/>.
    /// </summary>
    bool TakesCursor() => true;

    /// <summary>
    /// Take keyboard focus; <paramref name="select"/> selects its text.
    /// <see langword="false"/> when nothing took it after all, and the cursor
    /// passes over the box. A throw counts as <see langword="true"/>.
    /// </summary>
    bool Focus(bool select);
}

/// <summary>A submit of a document's form, from <see cref="FormCapability.ObserveSubmits"/>.</summary>
/// <param name="Entries">The fields and their values.</param>
/// <param name="Url">Where the document asks to send them, or <see langword="null"/> when it names no address. The PDF's author wrote it: check it before you send anything there.</param>
/// <param name="Method">The HTTP method, <c>post</c> or <c>get</c>.</param>
/// <param name="Format">The format, <c>html</c>, <c>fdf</c>, <c>xfdf</c> or <c>pdf</c>.</param>
public sealed record FormSubmission(IReadOnlyList<FormSubmissionEntry> Entries, string? Url, string Method, string Format);
