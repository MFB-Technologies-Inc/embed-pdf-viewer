package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_form.FormEventListener
import uniffi.epdf_plugin_form.FormHandle
import uniffi.epdf_plugin_form.FormSubmitListener

/**
 * The form plugin's live settings, shared by every document: whether writes run the form's scripts
 * (`validation`), the cursor ring's color (`focus`), how fields look (`fields`), which families
 * take input (`fillable`), and the app's field tools as JSON (`toolsJson`).
 *
 * `toolsJson` is read when a document opens, so a change to it reaches the next document you open,
 * not the ones already open.
 */
public typealias FormSettings = uniffi.epdf_plugin_form.FormSettings
/**
 * A partial [FormSettings] for [FormCapability.updateSettings].
 *
 * A `null` member leaves that setting as it is. `toolsJson` replaces the whole tool list, and
 * anything other than a JSON array throws [PdfException.Code.INVALID_INPUT].
 */
public typealias FormSettingsPatch = uniffi.epdf_plugin_form.FormSettingsPatch
/**
 * The color of the ring around the field the cursor is in, a CSS color, or `null` when none is
 * set. It's for controls of your own: the ready-made form layer doesn't draw it.
 */
public typealias FormFocusSettings = uniffi.epdf_plugin_form.FormFocusSettings
/**
 * A change to [FormFocusSettings]: `color` sets the ring's color, and `clearColor` sets it back to
 * `null`.
 */
public typealias FormFocusSettingsPatch = uniffi.epdf_plugin_form.FormFocusSettingsPatch
/**
 * How the viewer paints fields over the PDF's own look, as CSS colors: the edge of a field with no
 * border of its own and no tint (`border`), what's behind the text of one with no background while
 * the user types (`background`, which `PdfReader` doesn't use), its text and check mark where it has
 * no color (`color`), the tint of the user's fields and how
 * strongly it shows (`tint`, 0 to 1), the placeholder's color, and the edge of a required field
 * that's still empty (`required`, `null` for none). None of it is written into the PDF.
 */
public typealias FormFieldSettings = uniffi.epdf_plugin_form.FormFieldSettings
/**
 * A change to [FormFieldSettings]. A `null` member leaves that setting as it is; each `clear` flag
 * sets its nullable color back to `null` and wins over a value given beside it. A `tint` that isn't
 * finite throws [PdfException.Code.INVALID_INPUT].
 */
public typealias FormFieldSettingsPatch = uniffi.epdf_plugin_form.FormFieldSettingsPatch
/**
 * Which fields take input: [FormFillableAll], [FormFillableNone], or only the families in
 * [FormFillableKinds]. It's for the people using your app: a field it leaves out draws as a
 * read-only field does and takes no input, but your code can still fill it in with
 * [FormCapability.setValue].
 */
public typealias FormFillable = uniffi.epdf_plugin_form.FormFillable
/**
 * A [FormFillable]: every family takes input.
 */
public typealias FormFillableAll = uniffi.epdf_plugin_form.FormFillable.All
/**
 * A [FormFillable]: no field takes input from the user.
 */
public typealias FormFillableNone = uniffi.epdf_plugin_form.FormFillable.None
/**
 * A [FormFillable]: only the families in `families` take input.
 */
public typealias FormFillableKinds = uniffi.epdf_plugin_form.FormFillable.Kinds

/**
 * A field's settings panel, as [FormCapability.fieldSettings] gives it: the controls for its family
 * (`properties`) and their current values as one JSON object (`valuesJson`), keyed by each
 * control's `key`.
 */
public typealias FormFieldPanelSettings = uniffi.epdf_plugin_form.FormFieldPanelSettings
/**
 * One control of a field's settings panel, with its `key`, control kind, limits and choices
 * (`min`, `options`, `maxLength`, `assignments`, the date and time patterns). The `label` is in
 * English. Use `labelKey` to localize it in your UI. Members that don't apply to the control are
 * `null`.
 */
public typealias FormSettingProperty = uniffi.epdf_plugin_form.FormSettingProperty
/**
 * The kind of control a settings-panel property draws: free text, an on/off flag, a number, an
 * options list, one choice or several, who fills the field in (`ASSIGNMENT`), or a date or time
 * format (`FORMAT`).
 */
public typealias FormSettingControl = uniffi.epdf_plugin_form.FormSettingControl
/**
 * What [FormCapability.validate] found, from what the form shows now.
 *
 * `required` is every required field the user fills in, empty or not, in page order, and `missing`
 * the empty ones among them. `valid` is `true` when `missing` is empty. A field a signature locked,
 * another signer's field and a `date-signed` field are in neither list.
 */
public typealias FormValidationResult = uniffi.epdf_plugin_form.FormValidationResult
/**
 * How a field is addressed: [FormFieldRefObjectNumber], or [FormFieldRefFqn] with its fully
 * qualified name, such as `billing.name`, for a field the PDF stores as a direct object or one you
 * know by name.
 */
public typealias FormFieldRef = uniffi.epdf_ffi.FormFieldRef
/**
 * A [FormFieldRef]: the field's object number in the PDF.
 */
public typealias FormFieldRefObjectNumber = uniffi.epdf_ffi.FormFieldRef.ObjectNumber
/**
 * A [FormFieldRef]: the field's fully qualified name, such as `billing.name`.
 */
public typealias FormFieldRefFqn = uniffi.epdf_ffi.FormFieldRef.Fqn
/**
 * What kind of control a field is: text, checkbox, radio, combobox (dropdown), listbox, push
 * button, signature, or `UNKNOWN` for a field type this build doesn't model.
 */
public typealias FormFieldFamily = uniffi.epdf_ffi.FormFieldFamily
/**
 * Installs the form plugin: `ViewerConfig(interaction = true, form = FormConfig())`. `validation`
 * sets whether writes run the form's scripts; `null` is `SCRIPTS`.
 */
public typealias FormConfig = uniffi.epdf_plugin_form.FormConfig
/**
 * Whether a write runs the document's keystroke, validate, calculate and format scripts
 * (`SCRIPTS`) or skips form validation (`NONE`). The engine still rejects values a field can't
 * hold.
 *
 * `SCRIPTS` needs the actions plugin with JavaScript on. Without it, only date and time formats are
 * checked.
 */
public typealias FormValidation = uniffi.epdf_plugin_form.FormValidation
/**
 * The kind of form a document holds: `NONE`, `ACROFORM`, or `XFA`.
 */
public typealias FormKind = uniffi.epdf_plugin_form.FormKind
/**
 * The whole form at once: its kind, whether the PDF asks viewers to draw field appearances
 * (`needsAppearances`), every field, the calculation order (`/CO`), and every widget's row as JSON.
 *
 * A `null` in `calculationOrder` keeps the place of an entry that names a field the form doesn't
 * have.
 */
public typealias FormSnapshot = uniffi.epdf_plugin_form.FormSnapshot
/**
 * One field of the form: its ref and full name, its family and flags, who fills it in, the
 * signature that locked it, its purpose and format, the family's own state in `detail`, and its
 * widgets.
 *
 * `fieldsJson` is the engine's whole field record as JSON, for the members this record doesn't
 * type, such as its actions.
 */
public typealias FormField = uniffi.epdf_plugin_form.FormField

/** A text field's or a dropdown's format: a date or a time with its pattern, or [FormFieldFormatOther] (read, never written). */
public typealias FormFieldFormat = uniffi.epdf_plugin_form.FormFieldFormat
/**
 * A [FormFieldFormat]: a date, with its pattern.
 */
public typealias FormFieldFormatDate = uniffi.epdf_plugin_form.FormFieldFormat.Date
/**
 * A [FormFieldFormat]: a time, with its pattern.
 */
public typealias FormFieldFormatTime = uniffi.epdf_plugin_form.FormFieldFormat.Time
/**
 * A [FormFieldFormat]: a format the plugin reads but doesn't model. It's never written.
 */
public typealias FormFieldFormatOther = uniffi.epdf_plugin_form.FormFieldFormat.Other

/** One of the document's groups as people see them: its id, label and the CSS color its fields show in. */
public typealias FormGroup = uniffi.epdf_plugin_form.FormGroup

/** One of the document's groups as the app names it with [FormCapability.setGroups]. */
public typealias FormGroupInput = uniffi.epdf_plugin_form.FormGroupInput

/** Where a radio button comes among its group's buttons in Tab's order. */
public typealias FormGroupPosition = uniffi.epdf_plugin_form.FormGroupPosition

/** Where UI attaches to one box of a field: its page and where the box stands. */
public typealias FormWidgetAnchor = uniffi.epdf_plugin_form.FormWidgetAnchor

/** Who fills a field in: one group's signers, every signer, or no one in particular. */
public typealias FormFieldAssignment = uniffi.epdf_plugin_form.FormFieldAssignment
/**
 * A [FormFieldAssignment]: one group's signers, by `groupId`.
 */
public typealias FormFieldAssignmentGroup = uniffi.epdf_plugin_form.FormFieldAssignment.Group
/**
 * A [FormFieldAssignment]: every signer.
 */
public typealias FormFieldAssignmentAnyone = uniffi.epdf_plugin_form.FormFieldAssignment.Anyone
/**
 * A [FormFieldAssignment]: no one in particular.
 */
public typealias FormFieldAssignmentUnassigned = uniffi.epdf_plugin_form.FormFieldAssignment.Unassigned

/** The signed signature that locked a field, and which of its locks covers it. */
public typealias FormFieldSignatureLock = uniffi.epdf_plugin_form.FormFieldSignatureLock
/**
 * Which lock of a signature covers a field: the signature's field lock (FieldMDP, `FIELD_MDP`), or
 * the `/Lock` of the signature field it signed (`LOCK`).
 */
public typealias FormFieldLockSource = uniffi.epdf_plugin_form.FormFieldLockSource

/** What [FormCapability.validateValues] found: the required fields, and the values a rule refuses. */
public typealias FormValuesValidation = uniffi.epdf_plugin_form.FormValuesValidation
/**
 * A field whose value one of its own rules refuses, with what the rule says: its script's alert, or
 * the plugin's own date or time check. `message` is `null` for a rule that refuses without a word.
 */
public typealias FormInvalidValue = uniffi.epdf_plugin_form.FormInvalidValue

/** What [FormCapability.prefill] did, and why it left each field it left. */
public typealias FormPrefillResult = uniffi.epdf_plugin_form.FormPrefillResult
/**
 * A field [FormCapability.prefill] left alone, and why.
 */
public typealias FormPrefillSkip = uniffi.epdf_plugin_form.FormPrefillSkip
/**
 * Why [FormCapability.prefill] left a field: it already holds a value (`FILLED`), the app has
 * nothing for its purpose (`NO_VALUE`), or anyone fills it in (`FOR_ANYONE`), so it isn't one
 * signer's name or address.
 */
public typealias FormPrefillSkipReason = uniffi.epdf_plugin_form.FormPrefillSkipReason

/** A purpose the form plugin knows, with its label in the viewer's language. */
public typealias FormPurpose = uniffi.epdf_plugin_form.FormPurpose

/** What the form layer does now: fill, design or show. */
public typealias FormLayerMode = uniffi.epdf_plugin_form.FormLayerMode

/** Where a placeholder sits across its box. */
public typealias FormPlaceholderAlign = uniffi.epdf_plugin_form.FormPlaceholderAlign

/** What a lent record shows while it holds nothing, and its edge in design mode; never written into the PDF. */
public typealias RecordPlaceholder = uniffi.epdf_ffi.RecordPlaceholder
/**
 * A lent record's edge when it has no border and no accent (a form widget in design mode); never
 * written into the PDF.
 */
public typealias RecordOutline = uniffi.epdf_ffi.RecordOutline

/** A record's tint and how strongly it shows; never written into the PDF. */
public typealias RecordAccent = uniffi.epdf_ffi.RecordAccent
/**
 * The family's own half of a [FormField]: a text field's value and flags, a checkbox's or radio
 * group's state, a dropdown's or list's options and choice, whether a push button holds a picture
 * or takes one (an image field), whether a signature field is signed, or the raw value of a field
 * type this build doesn't model.
 */
public typealias FormFieldDetail = uniffi.epdf_plugin_form.FormFieldDetail
/**
 * A [FormFieldDetail]: a text field's value and default, its length limit, and whether it's
 * multiline, a password or a comb.
 */
public typealias FormFieldDetailText = uniffi.epdf_plugin_form.FormFieldDetail.Text
/**
 * A [FormFieldDetail]: whether a checkbox is checked, and the export value it holds while it is.
 */
public typealias FormFieldDetailCheckbox = uniffi.epdf_plugin_form.FormFieldDetail.Checkbox
/**
 * A [FormFieldDetail]: a radio group's chosen export value, whether buttons that share an export
 * value turn on and off together, and whether one button must stay chosen.
 */
public typealias FormFieldDetailRadio = uniffi.epdf_plugin_form.FormFieldDetail.Radio
/**
 * A [FormFieldDetail]: a dropdown's value and default, whether it takes typed text (`edit`), and
 * its options.
 */
public typealias FormFieldDetailCombobox = uniffi.epdf_plugin_form.FormFieldDetail.Combobox
/**
 * A [FormFieldDetail]: a list's chosen option values, whether it takes several, and its options.
 */
public typealias FormFieldDetailListbox = uniffi.epdf_plugin_form.FormFieldDetail.Listbox
/**
 * A [FormFieldDetail]: whether a push button holds a picture now (`hasImage`), and whether it takes
 * one (`takesImage`, an image field).
 */
public typealias FormFieldDetailPushbutton = uniffi.epdf_plugin_form.FormFieldDetail.Pushbutton
/**
 * A [FormFieldDetail]: whether a signature field is signed.
 */
public typealias FormFieldDetailSignature = uniffi.epdf_plugin_form.FormFieldDetail.Signature
/**
 * A [FormFieldDetail]: a field type this build doesn't read, with its raw value.
 */
public typealias FormFieldDetailUnknown = uniffi.epdf_plugin_form.FormFieldDetail.Unknown
/**
 * One place a field shows, as the field lists it: its annotation ref and page, and a checkbox's or
 * radio button's on-state in `toggle`.
 *
 * `annotationRef` and `page` are `null` for a widget on no page, and `annotationRef` too for one
 * the PDF stores as a direct object.
 */
public typealias FormWidget = uniffi.epdf_plugin_form.FormWidget
/**
 * A widget's annotation row: its ref, its page, where it stands in page space (`bounds`, top-left
 * origin, y down), a push button's caption and picture layout, and the whole row as JSON
 * (`fieldsJson`).
 */
public typealias FormWidgetRecord = uniffi.epdf_plugin_form.FormWidgetRecord

/**
 * How a push button's widget lays out its caption and its picture (`/MK /TP`): the seven layouts
 * of ISO 32000-2 Table 192. [uniffi.epdf_plugin_form.FormWidgetRecord.layout] is `null` for every other widget.
 */
public typealias FormWidgetLayout = uniffi.epdf_plugin_form.FormWidgetLayout

/** What [FormCapability.setButtonImage] wrote: the field now, and the widgets it drew again. */
public typealias FormFieldUpdateResult = uniffi.epdf_plugin_form.FormFieldUpdateResult
/**
 * Where [FormCapability.reorderCalculations] puts fields in the calculation order: at the
 * [FormCalculationPositionStart] or the [FormCalculationPositionEnd], or
 * [FormCalculationPositionBefore] or [FormCalculationPositionAfter] a field that isn't one of the
 * fields that move. A position names a neighbor, never an index that another change could shift.
 */
public typealias FormCalculationPosition = uniffi.epdf_plugin_form.FormCalculationPosition
/**
 * A [FormCalculationPosition]: the start of the calculation order.
 */
public typealias FormCalculationPositionStart = uniffi.epdf_plugin_form.FormCalculationPosition.Start
/**
 * A [FormCalculationPosition]: the end of the calculation order.
 */
public typealias FormCalculationPositionEnd = uniffi.epdf_plugin_form.FormCalculationPosition.End
/**
 * A [FormCalculationPosition]: just before `field`, which mustn't be one of the fields that move.
 */
public typealias FormCalculationPositionBefore = uniffi.epdf_plugin_form.FormCalculationPosition.Before
/**
 * A [FormCalculationPosition]: just after `field`, which mustn't be one of the fields that move.
 */
public typealias FormCalculationPositionAfter = uniffi.epdf_plugin_form.FormCalculationPosition.After
/**
 * A checkbox's or radio button's state: the name of its on-state, what the form data holds while
 * it's checked (`exportValue`, what [FormCapability.setValue] takes for a radio group), and whether
 * it's checked now.
 */
public typealias FormToggleWidget = uniffi.epdf_plugin_form.FormToggleWidget
/**
 * One option of a dropdown or a list: what people see (`label`), what the form data holds when it's
 * chosen (`value`), and whether it's chosen.
 */
public typealias FormChoiceOption = uniffi.epdf_plugin_form.FormChoiceOption
/**
 * An option you give a dropdown or a list when you create or update its field: what people see
 * (`label`) and what the form data holds (`value`).
 */
public typealias FormChoiceOptionInput = uniffi.epdf_plugin_form.FormChoiceOptionInput
/**
 * A value to write, and the shape [FormCapability.value] reads one in.
 *
 * [FormValueInputValue] is a text field's text, or a radio group's, a dropdown's or a checkbox's
 * choice by export value; `null` clears it. [FormValueInputChecked] turns a checkbox on or off.
 * [FormValueInputSelectedValues] is a list's chosen option values.
 */
public typealias FormValueInput = uniffi.epdf_plugin_form.FormValueInput
/**
 * A [FormValueInput]: a text field's text, or a choice by export value; `null` clears it.
 */
public typealias FormValueInputValue = uniffi.epdf_plugin_form.FormValueInput.Value
/**
 * A [FormValueInput]: a checkbox on or off.
 */
public typealias FormValueInputChecked = uniffi.epdf_plugin_form.FormValueInput.Checked
/**
 * A [FormValueInput]: a list's chosen option values.
 */
public typealias FormValueInputSelectedValues = uniffi.epdf_plugin_form.FormValueInput.SelectedValues
/**
 * One field and the value to write into it, for [FormCapability.setValues].
 */
public typealias FormValueEntry = uniffi.epdf_plugin_form.FormValueEntry
/**
 * One widget as a fill control draws it. `frame` is the frame the contents are laid out in;
 * `bounds` is where the widget stands on its page, in page space (top-left origin, y down), and
 * `rotation` the quarter turn between them.
 */
public typealias FormFillItem = uniffi.epdf_plugin_form.FormFillItem
/**
 * The control a [FormFillItem] draws: a text box with its value and flags, a checkbox or radio
 * button ([FormFillControlToggle], with a radio button's place in its group), a dropdown or list
 * ([FormFillControlChoice]), a push button, a signature box, or an image field's box
 * ([FormFillControlImage]).
 */
public typealias FormFillControl = uniffi.epdf_plugin_form.FormFillControl
/**
 * A [FormFillControl]: a text box, with its value, its length limit, and whether it's multiline, a
 * password or a comb.
 */
public typealias FormFillControlText = uniffi.epdf_plugin_form.FormFillControl.Text
/**
 * A [FormFillControl]: a checkbox or a radio button (`radio`), whether it's checked (for a
 * checkbox with several boxes, whether any of them is), its export
 * value, and a radio button's place in its group.
 */
public typealias FormFillControlToggle = uniffi.epdf_plugin_form.FormFillControl.Toggle
/**
 * A [FormFillControl]: a dropdown, or a list (`list`), with whether it takes typed text or several
 * choices, its options and what's chosen.
 */
public typealias FormFillControlChoice = uniffi.epdf_plugin_form.FormFillControl.Choice
/**
 * A [FormFillControl]: a push button.
 */
public typealias FormFillControlButton = uniffi.epdf_plugin_form.FormFillControl.Button
/**
 * A [FormFillControl]: a signature box, and whether it's signed.
 */
public typealias FormFillControlSignature = uniffi.epdf_plugin_form.FormFillControl.Signature
/**
 * A [FormFillControl]: an image field's box, and whether it holds a picture.
 */
public typealias FormFillControlImage = uniffi.epdf_plugin_form.FormFillControl.Image
/**
 * The widget under a point, with its field; `frame` and `rotation` as on [FormFillItem].
 */
public typealias FormWidgetHit = uniffi.epdf_plugin_form.FormWidgetHit
/**
 * Where a field's new widget goes, for [FormCapability.addWidget]: a page, a box in page space
 * (top-left origin, y down), a checkbox's or radio button's export value, and a push button's
 * layout.
 *
 * If you omit `page`, the widget goes on the page of the field's last placed widget. If you omit
 * `bounds`, it goes next in line after the field's widgets on that page. Give `bounds` when the
 * field has no widget on that page, and give both `page` and `bounds` when it has no placed
 * widget. Missing required placement is refused with [PdfException.Code.INVALID_INPUT].
 * A `layout` for a field that isn't a push button is refused.
 */
public typealias FormWidgetPlacement = uniffi.epdf_plugin_form.FormWidgetPlacement
/**
 * What an `addWidget` call made: the field as it is now, and its new widget's row as the engine
 * wrote it, as JSON (`widgetJson`).
 */
public typealias FormWidgetAdded = uniffi.epdf_plugin_form.FormWidgetAdded
/**
 * What a write through the form's scripts did: `APPLIED`, `UNCHANGED`, `REJECTED` when a script
 * refused the value, or `FAILED` when a script failed while it ran.
 */
public typealias FormCommitStatus = uniffi.epdf_plugin_form.FormCommitStatus
/**
 * A write through the document's scripts: its status, whether any script ran (`scripted`), what the
 * scripts said (`diagnostics`), and the error message of a script that failed.
 */
public typealias FormCommitResult = uniffi.epdf_plugin_form.FormCommitResult
/**
 * What [FormCapability.setValue] did: `APPLIED`, `UNCHANGED` when the write changed nothing in the
 * document, or `REJECTED` when the form's own validation refused it.
 */
public typealias FormSetValueStatus = uniffi.epdf_plugin_form.FormSetValueStatus
/**
 * What [FormCapability.setValue] resolves: the field as it is now, and what the write did.
 *
 * A refused value is a result, not an error: `status` is `REJECTED`, the field keeps its old value,
 * and [FormCapability.observeEvents] sends [FormEventValidationRejected]. The alert of a script
 * that refused goes to [ActionUiHandler].
 */
public typealias FormSetValueResult = uniffi.epdf_plugin_form.FormSetValueResult
/**
 * What a batch write did, field by field: the fields it wrote (`applied`), the names it passed over
 * (`skipped`, from [FormCapability.importValues] only), and the entries that failed, each with its
 * own error.
 *
 * One entry failing doesn't stop the rest. When the engine refuses the whole write, every entry it
 * would have written is in `failed`.
 */
public typealias FormBatchResult = uniffi.epdf_plugin_form.FormBatchResult
/**
 * A batch entry that failed, with its error. `fieldRef` names the entry for
 * [FormCapability.setValues]; `name` names it for [FormCapability.importValues], which addresses
 * fields by full name.
 */
public typealias FormBatchFailure = uniffi.epdf_plugin_form.FormBatchFailure
/**
 * A name [FormCapability.importValues] passed over, and a sentence saying why: the form has no such
 * field, the session may not fill it in, or the field can't take the value.
 */
public typealias FormBatchSkip = uniffi.epdf_plugin_form.FormBatchSkip
/**
 * Which fields [FormCapability.fields] returns: those of one family, with a widget on one page, or
 * with one full name. A `null` member matches every field, and a field must match every member you
 * give.
 */
public typealias FormFilter = uniffi.epdf_plugin_form.FormFilter
/**
 * A new field with one widget, for [FormCapability.create]: its family, full name, page and box in
 * page space (top-left origin, y down), and the settings the field starts with.
 *
 * Give `groupId` or `assignment`, not both: both throw [PdfException.Code.INVALID_INPUT], and so do
 * [FormFieldAssignmentAnyone] on a signature field and a blank `placeholder`. `takesImage` and
 * `layout` are refused for a field that isn't a push button. For the engine's whole draft, with
 * scripts and actions, use the `create(draftJson)` overload.
 */
public typealias FormCreateFieldInput = uniffi.epdf_plugin_form.FormCreateFieldInput
/**
 * A change to a field, for [FormCapability.update]. A `null` member leaves that setting as it is,
 * and a key in `clear` removes it.
 *
 * Setting and clearing the same member throws [PdfException.Code.INVALID_INPUT], and so do
 * `assignment` beside `groupId` or a `GROUP_ID` clear, and [FormFieldAssignmentAnyone] on a
 * signature field. `name` renames only the field's own segment of its dotted name.
 */
public typealias FormFieldPatch = uniffi.epdf_plugin_form.FormFieldPatch
/**
 * A field setting a [FormFieldPatch] removes through its `clear` list. Clearing `FORMAT` also
 * removes the two scripts the format is made of, and clearing `GROUP_ID` puts the field in no
 * group.
 */
public typealias FormFieldPatchKey = uniffi.epdf_plugin_form.FormFieldPatchKey
/**
 * What [FormCapability.import] did: the fields it made, each imported field's ref in the bundle and
 * in this document (`refMapJson`), and what it left out and why (`droppedJson`), both as JSON.
 */
public typealias FormImportResult = uniffi.epdf_plugin_form.FormImportResult
/**
 * How [FormCapability.duplicate] and [FormCapability.duplicateWidgets] copy: the page the copies go
 * on (`null` keeps each on its original's page), how far they move in page points (`x` right, `y`
 * down), and whether a new field gets its original's value (`false` starts it empty).
 */
public typealias FormDuplicateOptions = uniffi.epdf_plugin_form.FormDuplicateOptions
/**
 * What a duplicate made: the new fields, and each field that got a new radio button, as they are
 * now; the new widgets, and their rows as JSON in the same order; and what was left out and why, as
 * JSON.
 */
public typealias FormDuplicateResult = uniffi.epdf_plugin_form.FormDuplicateResult
/**
 * How [FormCapability.repeat] repeats a field: the pages, and what each page gets. The member is
 * `repeatAs` because `as` is a Kotlin keyword.
 */
public typealias FormRepeatOptions = uniffi.epdf_plugin_form.FormRepeatOptions
/**
 * The pages a field is repeated onto: every page ([FormRepeatPagesAll]), or these, in this order
 * ([FormRepeatPagesList]).
 */
public typealias FormRepeatPages = uniffi.epdf_plugin_form.FormRepeatPages
/**
 * A [FormRepeatPages]: every page of the document.
 */
public typealias FormRepeatPagesAll = uniffi.epdf_plugin_form.FormRepeatPages.All
/**
 * A [FormRepeatPages]: the pages in `pages`, in that order.
 */
public typealias FormRepeatPagesList = uniffi.epdf_plugin_form.FormRepeatPages.Pages
/**
 * What each page gets: one more box of the field (`BOXES`), or a new field of its own (`FIELDS`).
 */
public typealias FormRepeatAs = uniffi.epdf_plugin_form.FormRepeatAs
/**
 * What [FormCapability.repeat] made. As `BOXES`, `fields` holds the field as it is now; as
 * `FIELDS`, the new fields, page by page. `fields` is empty when no page got anything. The new
 * widgets come page by page, with their rows as JSON in the same order, and `droppedJson` says what
 * was left out and why.
 */
public typealias FormRepeatResult = uniffi.epdf_plugin_form.FormRepeatResult
/**
 * Which path handled [FormCapability.activate], the actions plugin
 * ([FormActivationResultDispatched]) or the form's script path ([FormActivationResultForm]).
 */
public typealias FormActivationResult = uniffi.epdf_plugin_form.FormActivationResult
/**
 * A [FormActivationResult] from the form's script path. Check `result` for the outcome. It can
 * report `UNCHANGED` when there's no script controller or no action to run.
 */
public typealias FormActivationResultForm = uniffi.epdf_plugin_form.FormActivationResult.Form
/**
 * A [FormActivationResult] handled by the actions plugin, including a refusal or failure.
 * Follow [ActionsCapability.observeEvents] for the outcome.
 */
public typealias FormActivationResultDispatched = uniffi.epdf_plugin_form.FormActivationResult.Dispatched
/**
 * A confirmed change to the form, from [FormCapability.observeEvents].
 *
 * [FormEventValueChanged], [FormEventFieldCreated] and [FormEventFieldUpdated] carry a
 * [FormField]. [FormEventFieldDeleted] carries the removed field's `fieldRef`. All four carry
 * who made the change (`originJson`, as JSON).
 * [FormEventFocusChanged] says which field and box the cursor is in now, `null` when it left the
 * form. [FormEventValidationRejected] says that a value was refused.
 * [FormEventResynced] says the whole form was read again. [FormEventDesignGroupChanged] and
 * [FormEventGroupsChanged] follow [FormCapability.setDesignGroup],
 * [FormCapability.setDesignAssignment] and [FormCapability.setGroups].
 */
public typealias FormEvent = uniffi.epdf_plugin_form.FormEvent
/**
 * A [FormEvent]: the cursor moved to `field` and its box `widget`, or left the form (both `null`).
 */
public typealias FormEventFocusChanged = uniffi.epdf_plugin_form.FormEvent.FocusChanged
/**
 * A [FormEvent]: a field's value changed, with the field and who changed it.
 */
public typealias FormEventValueChanged = uniffi.epdf_plugin_form.FormEvent.ValueChanged
/**
 * A [FormEvent]: a field was created, with the field and who created it.
 */
public typealias FormEventFieldCreated = uniffi.epdf_plugin_form.FormEvent.FieldCreated
/**
 * A [FormEvent]: a field's settings changed, with the field and who changed them.
 */
public typealias FormEventFieldUpdated = uniffi.epdf_plugin_form.FormEvent.FieldUpdated
/**
 * A [FormEvent]: a field was deleted, with its ref and who deleted it.
 */
public typealias FormEventFieldDeleted = uniffi.epdf_plugin_form.FormEvent.FieldDeleted
/**
 * A [FormEvent]: a value for `field` was refused. `messages` has the reason when the viewer's own
 * check of a date or time refused it. When a PDF script did, it holds only the script's warnings for
 * developers, if any, and the script's alert goes to [ActionUiHandler].
 */
public typealias FormEventValidationRejected = uniffi.epdf_plugin_form.FormEvent.ValidationRejected
/**
 * A [FormEvent]: the whole form was read again.
 */
public typealias FormEventResynced = uniffi.epdf_plugin_form.FormEvent.Resynced
/**
 * A [FormEvent]: the group or the assignment fields placed with a tool get changed.
 */
public typealias FormEventDesignGroupChanged = uniffi.epdf_plugin_form.FormEvent.DesignGroupChanged
/**
 * A [FormEvent]: the document's groups changed, after [FormCapability.setGroups].
 */
public typealias FormEventGroupsChanged = uniffi.epdf_plugin_form.FormEvent.GroupsChanged
/**
 * How [FormCapability.focus] puts the cursor in a field: `select` selects a text box's text, so
 * typing replaces it, and `widget` picks one box of a field that shows in several places. `null` is
 * the field's first box that takes the cursor, in Tab's order.
 */
public typealias FormFocusOptions = uniffi.epdf_plugin_form.FormFocusOptions
/**
 * How [FormCapability.focusNext] moves, as Tab does: `backward`, to `empty` fields only, `wrap`
 * round from the last field to the first, and `from` a field you name instead of the one the cursor
 * is in.
 */
public typealias FormFocusNextOptions = uniffi.epdf_plugin_form.FormFocusNextOptions

/**
 * A mounted control's cursor target, lent to [FormCapability.attachFocusTarget].
 * Both calls come on the viewer's kernel thread: answer at once, and never
 * wait there. `takesCursor()` is asked each time the cursor is about to
 * move; `false`, for a box that holds nothing to focus (a signature field
 * nobody here can sign), makes focus and Tab pass over its field.
 * `focus(select)` posts to the main thread to move the cursor and answers
 * `false` when nothing will take it, and the cursor passes over the box.
 */
public typealias FormFocusTarget = uniffi.epdf_plugin_form.FormFocusTarget
/**
 * A pointer or focus event on a widget, for [FormCapability.notifyWidgetEvent]: the pointer
 * entering or leaving it, a press going down or coming up, and the box taking or losing focus. Each
 * runs the widget's matching `/AA` action.
 */
public typealias FormWidgetEvent = uniffi.epdf_plugin_form.FormWidgetEvent

/**
 * A document's AcroForm. Get one with [PdfViewer.form]; the viewer needs
 * `ViewerConfig(interaction = true, form = FormConfig())`. It keeps the
 * viewer alive. Operations that need the document fail with `instance-closed`
 * after it closes. [observeEvents] completes.
 *
 * Each change that started (a value, a field, a widget, an import, a repair)
 * lands even when the caller is cancelled, and the caller then sees its
 * cancellation rather than the result (see the
 * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
 * @sample com.embedpdf.samples.fillAForm
 */
public class FormCapability internal constructor(
    private val handle: FormHandle,
    /**
     * The viewer this capability belongs to. A model that follows the
     * capability reads the viewer's state revisions through it.
     */
    public val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): FormSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: FormSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * The required fields the user fills in, and the ones still empty, from what the form shows
     * now.
     *
     * It answers at once and runs no script: a value that came in through [importValues] or
     * [setValues] isn't checked against its field's rules. Use [validateValues] for that before you
     * submit.
     *
     * @return the required fields in page order, and the empty ones among them; see
     *   [FormValidationResult].
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun validate(): FormValidationResult = viewer.call { handle.validate() }

    /**
     * Whether the session has `doc.forms.import`: an import that keeps who created each field
     * (`"attribution": "restore"`, the default in [import]) needs it beside `doc.forms.modify`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canRestoreAttribution(): Boolean = viewer.call { handle.canRestoreAttribution() }

    /**
     * Whether the session has `doc.forms.script`. Authoring JavaScript, SubmitForm or URI actions
     * for a field or widget needs it alongside `doc.forms.modify`, including when those actions
     * are children in an action tree. Running a form's existing scripts doesn't require it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canWriteScripts(): Boolean = viewer.call { handle.canWriteScripts() }

    /** Reveals a fillable field and asks its mounted control for the cursor. */
    public suspend fun focus(field: FormFieldRef, options: FormFocusOptions? = null): Boolean =
        viewer.call { handle.focus(field, options) }

    /**
     * Moves the cursor to the next field, as Tab does, bringing it into view on whatever page it
     * is.
     *
     * It goes on from the field `options.from` names, the box the cursor is in, or the one it was
     * in last. Fields the user can't fill in are passed over, and a radio group is one Tab stop
     * per page.
     *
     * @param options the direction, whether to stop only at empty fields, whether to wrap round at
     *   the end, and where to start. `null` moves forward from the cursor without wrapping.
     * @return `false` when there's no such field, no control takes the cursor, or the target is
     *   off-screen and there's no stage to reveal it. Focus can stay where it is.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun focusNext(options: FormFocusNextOptions? = null): Boolean = viewer.call { handle.focusNext(options) }

    /**
     * The field the cursor is in, or `null` when it's in none.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun focusedField(): FormField? = viewer.call { handle.focusedField() }

    /**
     * Moves the cursor to the next or previous button of a radio group, as the arrow keys do, and
     * chooses it.
     *
     * The buttons go round in Tab's order. The viewer attempts to write the button's export value
     * first, then dispatches the button's action even if the write was refused. The write and
     * action happen after this returns. Their errors don't reach you here.
     *
     * @param widget the radio button the cursor is on now.
     * @param backward `true` moves to the previous button, as the up and left arrows do.
     * @return `false` when [widget] isn't a radio button that takes input, its group has fewer than
     *   two buttons, or the next button's control didn't take the cursor.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun moveInGroup(widget: AnnotationRef, backward: Boolean = false): Boolean =
        viewer.call { handle.moveInGroup(widget, backward) }

    /**
     * Lends [widget]'s mounted control to the form, which calls [target] when
     * the field takes focus. [target] runs on the kernel thread: arrange the
     * control update without waiting there. The form keeps it until the
     * registration is unregistered or the document closes.
     */
    public suspend fun attachFocusTarget(widget: AnnotationRef, target: FormFocusTarget): Registration =
        Registration(viewer.call { handle.attachFocusTarget(widget, target) })

    /**
     * Tells the form that a control of yours saw a pointer or focus event on a widget, so the
     * widget's own `/AA` action for it runs.
     *
     * `FOCUS` and `BLUR` also tell the form where the cursor is, and the first `FOCUS` starts the
     * form's script engine. The action runs after this returns: its results come through the
     * actions plugin's events, never as an error here. Without the actions plugin, only the focus
     * is noted.
     *
     * When the cursor goes from one widget to another, send the `BLUR` of the first before the `FOCUS`
     * of the second. A `FOCUS` ends what the form remembers about who moved the cursor, so a `BLUR` after it
     * counts as the user's. Starting the calls in that order is enough: you don't have to wait for the first.
     *
     * @param field the field the widget belongs to.
     * @param widget the widget the event happened on.
     * @param event what happened.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun notifyWidgetEvent(field: FormFieldRef, widget: AnnotationRef, event: FormWidgetEvent) {
        viewer.call { handle.notifyWidgetEvent(field, widget, event) }
    }

    /**
     * The whole form at once, or `null` before it's first read and while the session may not read
     * it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun snapshot(): FormSnapshot? = viewer.call { handle.snapshot() }

    /**
     * Whether the form is read: idle, loading, ready, forbidden (the session may not read it), or
     * in error after a read failed.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun status(): ResourceStatus = viewer.call { handle.status() }

    /**
     * Reads the whole form again from the engine, and returns once it's read. [observeEvents] sends
     * [FormEventResynced].
     *
     * Cancelling the calling coroutine cancels the wait and throws its `CancellationException`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed, or the read's error when it fails.
     */
    public suspend fun refresh() {
        viewer.callCancellable { token -> handle.refresh(token) }
    }

    /**
     * One field as the form holds it now, or `null` for a field the form doesn't have or before the
     * form is read.
     *
     * @param ref the field, by object number or full name.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun field(ref: FormFieldRef): FormField? = viewer.call { handle.field(ref) }

    /** The field [widget] belongs to. */
    public suspend fun field(widget: AnnotationRef): FormField? = viewer.call { handle.fieldForWidget(widget) }

    /**
     * Every field of the form, or the ones that match [filter], in the form's order. Empty before
     * the form is read.
     *
     * @param filter a family, a page or a full name to match; every member you give must match. A
     *   page the document doesn't have matches no field. `null` returns every field.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun fields(filter: FormFilter? = null): List<FormField> = viewer.call { handle.fields(filter) }

    /**
     * One widget's annotation row, or `null` for an annotation that's no widget of this form.
     *
     * @param ref the widget annotation.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun widget(ref: AnnotationRef): FormWidgetRecord? = viewer.call { handle.widget(ref) }

    /** The field's widget annotation rows, in the field's order. */
    public suspend fun widgets(field: FormFieldRef): List<FormWidgetRecord> = viewer.call { handle.fieldWidgets(field) }

    /**
     * The field whose widgets make up the entire annotation selection.
     * Returns `null` for an empty selection, a non-widget annotation, or widgets
     * from different fields.
     */
    public suspend fun selectedField(): FormField? = viewer.call { handle.selectedField() }

    /**
     * Moves [fields] to [position] in the calculation order and answers the
     * new order.
     */
    public suspend fun reorderCalculations(fields: List<FormFieldRef>, position: FormCalculationPosition): List<FormFieldRef?> =
        viewer.callCancellable { token -> handle.reorderCalculations(fields, position, token) }

    /** [patchJson] is the engine's open `FormWidgetPatch` JSON payload. */
    public suspend fun updateWidget(widget: AnnotationRef, patchJson: String): FormWidgetRecord =
        viewer.callCancellable { token -> handle.updateWidget(widget, patchJson, token) }

    /**
     * Deletes a widget from its page and field; a detached widget has no
     * remaining field.
     */
    public suspend fun deleteWidget(widget: AnnotationRef): FormField? =
        viewer.callCancellable { token -> handle.deleteWidget(widget, token) }

    /**
     * Puts [image] in every widget of a push button, or with `null` takes it out (the engine's
     * `doc.forms.setButtonImage`): a PNG, a JPEG or a one-page PDF, fitted whole inside each
     * widget's border and shown as each widget's [uniffi.epdf_plugin_form.FormWidgetRecord.layout] says. It goes straight
     * to the engine as one change, outside the history's undo ([HistoryCapability.undo]), so an
     * undo after it steps back over the change before it, not the picture. The form hears it as
     * an update. It is filling in, gated by the fill permission or the field's group. Refused with
     * `invalid-input` for a field of another family, `permission-denied` for one a signature locked
     * or the session may not fill, `not-found` for one the form doesn't have.
     */
    public suspend fun setButtonImage(field: FormFieldRef, image: ByteArray?): FormFieldUpdateResult =
        viewer.callCancellable { token -> handle.setButtonImage(field, image, token) }

    /**
     * Puts a picture (a PNG, a JPEG or a one-page PDF) into an image field, or with `null` takes
     * it out: the plugin's `setButtonImage`. It is filling in: one change, one step to undo,
     * gated by the right to fill the field in. Refused with `invalid-input` for a push button
     * that takes no image ([uniffi.epdf_plugin_form.FormFieldDetail.Pushbutton.takesImage]) and any other kind,
     * `permission-denied` for a field the session may not fill or a signature locked, and
     * `not-found` for a field the form doesn't have. [setButtonImage] is the engine's verb for
     * any push button.
     */
    public suspend fun setFieldImage(field: FormFieldRef, image: ByteArray?): FormField =
        viewer.callCancellable { token -> handle.setFieldImage(field, image, token) }

    /**
     * What [validate] finds, and every value of yours one of its field's own rules refuses. With
     * PDF JavaScript on, the keystroke and validate scripts run in a script realm of their own.
     * Without it, only dates and times are checked.
     * @sample com.embedpdf.samples.checkAndExportValues
     */
    public suspend fun validateValues(): FormValuesValidation =
        viewer.callCancellable { token -> handle.validateValues(token) }

    /** Fills in the session's own empty fields whose purpose the app has a value for, as one change. */
    public suspend fun prefill(): FormPrefillResult = viewer.callCancellable { token -> handle.prefill(token) }

    /** The purposes the form plugin knows, each with its label in the viewer's language. */
    public suspend fun purposes(): List<FormPurpose> = viewer.call { handle.purposes() }

    /** Whether the form is in design mode: its widgets are lent under a form design tool. */
    public suspend fun isDesigning(): Boolean = viewer.call { handle.isDesigning() }

    /** What the form layer does now. */
    public suspend fun layerMode(): FormLayerMode = viewer.call { handle.layerMode() }

    /**
     * One field's value, in the shape [setValue] takes, so you can write it back as it is.
     *
     * @param ref the field to read.
     * @return the value, or `null` for a field the form doesn't have or one with no value to read.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun value(ref: FormFieldRef): FormValueInput? = viewer.call { handle.value(ref) }

    /**
     * The values by full name, as plain data, JSON (`exportValues()`). A field with no stored value
     * isn't in it, nor is a dropdown or list box that was cleared.
     */
    public suspend fun exportValues(): String = viewer.call { handle.exportValues() }

    /** One control per widget on a page: what a native form overlay draws. */
    public suspend fun widgets(page: PageRef): List<FormFillItem> = viewer.call { handle.widgets(page) }

    /** Every page's widgets come with the form: resolves once it is read. */
    public suspend fun ensureLoaded(page: PageRef) {
        viewer.callCancellable { token -> handle.ensureLoaded(page, token) }
    }

    /**
     * The widget under a point on a page, for a press or a hover your own view handles.
     *
     * @param point the point in page space, in PDF points, top-left origin, y down.
     * @param page the page the point is on.
     * @return the widget and its field, or `null` when no widget is there or the document has no
     *   such page.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun widget(point: Point, page: PageRef): FormWidgetHit? = viewer.call { handle.widgetAt(page, point.x, point.y) }

    /**
     * A page's box for placing fields: origin `(0, 0)`, and the page's width and height in PDF
     * points.
     *
     * @param page the page to measure.
     * @return the box, or `null` for a page the document doesn't have.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun pageBox(page: PageRef): Rect? = viewer.call { handle.pageBox(page) }

    /**
     * Writes one field. A text field, a radio group (by a button's export
     * value) and a dropdown take a [FormValueInputValue], a checkbox a
     * [FormValueInputChecked] or a [FormValueInputValue] with a box's export
     * value, and a list box a [FormValueInputSelectedValues].
     */
    public suspend fun setValue(value: FormValueInput, ref: FormFieldRef): FormSetValueResult =
        viewer.callCancellable { token -> handle.setValue(ref, value, token) }

    /**
     * Writes several fields as one change and one step to undo, with the form's calculations run
     * once after them.
     *
     * Each field's own keystroke and validation scripts don't run, as when a script sets a field's
     * value. An entry for a field the form doesn't have, one the session may not fill in, or a
     * value its field can't take fails on its own. The accepted entries are written together. If
     * the engine refuses that write, all accepted entries go into `failed` in the [FormBatchResult].
     * When the form hasn't been read yet, it waits for the read first. Cancelling the caller throws
     * its `CancellationException`. A write that started still lands.
     *
     * @param entries the fields and their values, in the order to write them.
     * @return the fields written and the entries that failed, each with its error. `skipped` is
     *   always empty here.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed, or the read's error when the form couldn't be read.
     */
    public suspend fun setValues(entries: List<FormValueEntry>): FormBatchResult =
        viewer.callCancellable { token -> handle.setValues(entries, token) }

    /** Plain values by full name, as JSON (what [exportValues] gives). */
    public suspend fun importValues(valuesJson: String): FormBatchResult =
        viewer.callCancellable { token -> handle.importValues(valuesJson, token) }

    /**
     * Each field's default, for the [fields] given, or every field you may
     * fill in. Resolves the fields it changed.
     */
    public suspend fun reset(fields: List<FormFieldRef>? = null): List<FormField> =
        viewer.callCancellable { token -> handle.reset(fields, token) }

    /** Family-specific panel descriptors and current values, resolved by Rust. */
    public suspend fun fieldSettings(ref: FormFieldRef): FormFieldPanelSettings? = viewer.call { handle.fieldSettings(ref) }

    /**
     * [draftJson] is the engine's `FormFieldDraft`, including family options
     * and actions or scripts: the way to set what [FormCreateFieldInput]
     * doesn't cover.
     */
    public suspend fun create(draftJson: String): FormField =
        viewer.callCancellable { token -> handle.createDraft(draftJson, token) }

    /**
     * [patchJson] is the engine's `FormFieldPatch`. Omission preserves a
     * value; `null` clears it.
     */
    public suspend fun update(ref: FormFieldRef, patchJson: String): FormField =
        viewer.callCancellable { token -> handle.updatePatch(ref, patchJson, token) }

    /** [placementJson] is the engine's widget placement, with its widget options and actions. */
    public suspend fun addWidget(field: FormFieldRef, placementJson: String): FormWidgetAdded =
        viewer.callCancellable { token -> handle.addWidgetPlacement(field, placementJson, token) }

    /**
     * Creates a field with one widget, as one change and one step to undo.
     *
     * Cancelling the caller throws its `CancellationException`. A cancel that comes after the
     * engine took the change still throws, but the field stays in the form: read the fields again,
     * or undo.
     *
     * @param input the field's family, full name, page, box and starting settings.
     * @return the new field as the engine wrote it.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the session may not
     *   design the form or put a field in the group or assignment you give,
     *   [PdfException.Code.INVALID_INPUT] for a setting the field can't take (see
     *   [FormCreateFieldInput]), [PdfException.Code.NOT_FOUND] for a page the document doesn't have,
     *   or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun create(input: FormCreateFieldInput): FormField =
        viewer.callCancellable { token -> handle.create(input, token) }

    /** The field in one more place (`addWidget`). */
    public suspend fun addWidget(field: FormFieldRef, placement: FormWidgetPlacement): FormWidgetAdded =
        viewer.callCancellable { token -> handle.addWidget(field, placement, token) }

    /**
     * Changes a field's settings, as one change and one step to undo.
     *
     * Giving a field back its own group or assignment is no change, and needs no more than the
     * right to design the form. Cancelling the caller throws its `CancellationException`; a change
     * that started still lands.
     *
     * @param ref the field to change.
     * @param patch the settings to set or clear; a `null` member leaves that setting as it is.
     * @return the field as it is now.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the session may not
     *   design the form, may not put a field in the group or give the assignment the patch names, or
     *   the field is one a signature locked, [PdfException.Code.INVALID_INPUT] for a patch the field
     *   can't take (see [FormFieldPatch]),
     *   [PdfException.Code.NOT_FOUND] for a field the form doesn't have, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun update(ref: FormFieldRef, patch: FormFieldPatch): FormField =
        viewer.callCancellable { token -> handle.update(ref, patch, token) }

    /**
     * Deletes a field and every widget of it from their pages, as one change and one step to undo.
     * The field leaves the calculation order too.
     *
     * Cancelling the caller throws its `CancellationException`; a deletion that started still
     * lands.
     *
     * @param ref the field to delete.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the session may not
     *   design the form or a signature locked the field, [PdfException.Code.NOT_FOUND] for a field
     *   the form doesn't have, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun delete(ref: FormFieldRef) {
        viewer.callCancellable { token -> handle.delete(ref, token) }
    }

    /** One widget out of a field: it stays on its page, in no field. */
    public suspend fun removeWidget(widget: AnnotationRef, field: FormFieldRef): FormField =
        viewer.callCancellable { token -> handle.removeWidget(field, widget, token) }

    /** Fields out as a bundle (`FormBundle`), JSON: every field, or the ones named. */
    public suspend fun export(fields: List<FormFieldRef>? = null): String =
        viewer.callCancellable { token -> handle.export(fields, token) }

    /** A bundle's fields copied into this document. [optionsJson] is `FormImportOptions`. */
    public suspend fun import(bundleJson: String, optionsJson: String = "{}"): FormImportResult =
        viewer.callCancellable { token -> handle.import(bundleJson, optionsJson, token) }

    /**
     * Copies whole fields, each a new field with its original's settings,
     * scripts, default value and widgets, named after it with the next free
     * number (`email` becomes `email_2`). A copy has no value unless
     * [uniffi.epdf_plugin_form.FormDuplicateOptions.values] is set, and a signature never comes
     * along. [uniffi.epdf_plugin_form.FormDuplicateOptions.offset] moves each copied widget, in page
     * points (`x` to the right, `y` down). One step to undo.
     *
     * Throws `permission-denied` without `doc.forms.modify`, `not-found` for
     * a field the form doesn't have, and `invalid-input` for an offset that
     * is NaN or an infinity. A copy that started lands even when the caller
     * is cancelled, as every change here does.
     */
    public suspend fun duplicate(fields: List<FormFieldRef>, options: FormDuplicateOptions = FormDuplicateOptions()): FormDuplicateResult =
        viewer.callCancellable { token -> handle.duplicate(fields, options, token) }

    /**
     * Copies widgets as Duplicate does in a form designer. A radio button's
     * copy is another button of its group; any other widget's copy is a new
     * field, and widgets of one field copied together become one new field.
     * The result's widgets are in the order of [widgets]. One step to undo.
     *
     * Throws `permission-denied` without `doc.forms.modify`, `not-found` for
     * a widget the form doesn't show, and `invalid-input` for an offset that
     * is NaN or an infinity. A copy that started lands even when the caller
     * is cancelled, as every change here does.
     */
    public suspend fun duplicateWidgets(
        widgets: List<AnnotationRef>,
        options: FormDuplicateOptions = FormDuplicateOptions(),
    ): FormDuplicateResult = viewer.callCancellable { token -> handle.duplicateWidgets(widgets, options, token) }

    /**
     * Shows [field] at the same place on more pages, as one step to undo: as
     * [uniffi.epdf_plugin_form.FormRepeatAs.BOXES] one more widget of the field on each page, as
     * [uniffi.epdf_plugin_form.FormRepeatAs.FIELDS] a new field of its own on each, named as a copy
     * is and with no value. Without [uniffi.epdf_plugin_form.FormRepeatOptions.repeatAs], what the
     * field holds says which. As boxes, a page the field already shows on is
     * left alone. As fields, only the page of its first box is, so a second call adds a second
     * set. When no page gets anything nothing changes.
     *
     * Throws `permission-denied` without `doc.forms.modify`, `not-found` for
     * a field or page the document lacks, and `invalid-input` for a signature
     * field or a field on no page. Cancelling the caller throws its
     * `CancellationException`. A cancel that comes after the engine took the
     * change still throws, but the copies stay in the form: read the fields
     * again, or undo.
     */
    public suspend fun repeat(field: FormFieldRef, options: FormRepeatOptions): FormRepeatResult =
        viewer.callCancellable { token -> handle.repeat(field, options, token) }

    /**
     * Whether [repeat] takes [field]: `doc.forms.modify`, and the field shows
     * on a page and is no signature field. `false` for a field the form
     * doesn't have.
     */
    public suspend fun canRepeat(field: FormFieldRef): Boolean = viewer.call { handle.canRepeat(field) }

    /**
     * Fixes a form other apps read differently. Resolves the repair's result
     * as JSON (`FormRepairResult`).
     */
    public suspend fun repair(bakeAppearances: Boolean = false): String =
        viewer.callCancellable { token -> handle.repair(bakeAppearances, token) }

    /**
     * Runs the widget's action, as a click on it does: its activation
     * action, or the field's scripts when it has none. Writes no value, so
     * it toggles no checkbox; a tap on a checkbox or radio is [setValue] and
     * then this.
     */
    public suspend fun activate(widget: AnnotationRef): FormActivationResult =
        viewer.callCancellable { token -> handle.activateWidget(widget, token) }

    /**
     * The document's groups: the ones [setGroups] named, in that order, then
     * the other groups the form's fields are in.
     */
    public suspend fun groups(): List<FormGroup> = viewer.call { handle.groups() }

    /**
     * Says who this document's groups are, the whole list; an empty list
     * clears it. Emits [FormEventGroupsChanged]; the same list again changes
     * nothing. Session state: nothing is written into the PDF.
     */
    public suspend fun setGroups(groups: List<FormGroupInput>) {
        viewer.call { handle.setGroups(groups) }
    }

    /** The group fields placed with a tool go in, or `null` for none, where it starts. */
    public suspend fun designGroup(): String? = viewer.call { handle.designGroup() }

    /**
     * Fields placed with a tool go into [groupId]; `null` names none. Emits
     * [FormEventDesignGroupChanged]. Throws `permission-denied` for a group
     * the session may not put a field in.
     */
    public suspend fun setDesignGroup(groupId: String?) {
        viewer.call { handle.setDesignGroup(groupId) }
    }

    /** Whether the session may design the form and put a field in [groupId]. */
    public suspend fun canSetGroup(groupId: String): Boolean = viewer.call { handle.canSetGroup(groupId) }

    /** Who fields placed with a tool are for: [FormFieldAssignmentUnassigned] where it starts. */
    public suspend fun designAssignment(): FormFieldAssignment = viewer.call { handle.designAssignment() }

    /**
     * A field placed with a tool gets [assignment]. Emits [FormEventDesignGroupChanged]. Throws
     * `permission-denied` for one the session may not give.
     */
    public suspend fun setDesignAssignment(assignment: FormFieldAssignment) {
        viewer.call { handle.setDesignAssignment(assignment) }
    }

    /** Whether the session may design the form and give a field [assignment]. */
    public suspend fun canAssign(assignment: FormFieldAssignment): Boolean = viewer.call { handle.canAssign(assignment) }

    /**
     * Says who [fields] are for, as one step to undo; answers the fields as they are now, in the
     * order given. Throws `permission-denied` for an assignment the session may not give,
     * `invalid-input` for anyone on a field that can't be anyone's, and `not-found` for a field
     * the form doesn't have. Nothing changes when it throws.
     */
    public suspend fun assign(fields: List<FormFieldRef>, assignment: FormFieldAssignment): List<FormField> =
        viewer.callCancellable { token -> handle.assign(fields, assignment, token) }

    /**
     * Puts [fields] in a group, or with `null` takes them out of theirs, as
     * one step to undo; answers the fields as they are now, in the order
     * given. Throws `permission-denied` without `doc.forms.modify` or for a
     * group the session may not put a field in, `not-found` for a field the
     * form doesn't have.
     */
    public suspend fun moveToGroup(fields: List<FormFieldRef>, groupId: String?): List<FormField> =
        viewer.callCancellable { token -> handle.moveToGroup(fields, groupId, token) }

    /** Every field with a selected widget in design mode, in the selection's order, each once. */
    public suspend fun selectedFields(): List<FormField> = viewer.call { handle.selectedFields() }

    /** Where UI attaches to one box of a field; `null` for a box that isn't there or shows nowhere. */
    public suspend fun widgetAnchor(widget: AnnotationRef): FormWidgetAnchor? = viewer.call { handle.widgetAnchor(widget) }

    /** Whether the cursor is in this box. */
    public suspend fun isWidgetFocused(widget: AnnotationRef): Boolean = viewer.call { handle.isWidgetFocused(widget) }

    /**
     * Whether the session has `doc.forms.read`. Without it the form is never read, and its status
     * is forbidden.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canRead(): Boolean = viewer.call { handle.canRead() }

    /**
     * Whether the session's permissions let it fill in this field, by who the field is for:
     * `doc.forms.fill`, or the right to fill the field's group. The `fillable` setting doesn't
     * change the answer.
     *
     * @param ref the field to ask about.
     * @return `false` for a field the form doesn't have, and for one a signed signature locked.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canFill(ref: FormFieldRef): Boolean = viewer.call { handle.canFill(ref) }

    /**
     * Whether the session has `doc.forms.modify`, which creating, changing and deleting fields needs.
     * Moving or restyling a field's box needs `doc.annotate.modify` too, which this doesn't check.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canDesign(): Boolean = viewer.call { handle.canDesign() }

    /**
     * Confirmed changes. Completes when the document closes (at once if it
     * already has) or the viewer is destroyed. Each collection is a new
     * subscription.
     */
    public fun observeEvents(): Flow<FormEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : FormEventListener {
                override fun onEvent(event: FormEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }

    /**
     * The submits of this document's form. Completes when the document closes (at once if it
     * already has) or the viewer is destroyed. Each collection is a new subscription.
     *
     * While you collect it, a submit counts as taken. With nobody collecting and no submit handler
     * ([ActionsCapability.setSubmitHandler]), it's reported as one that nobody took. The collector is
     * only told: a submit handler may take the same submit after it, and may fail. The `submitForm`
     * row of the actions policy decides which submits arrive.
     */
    public fun observeSubmits(): Flow<FormSubmission> = viewer.registry.stream { channel ->
        handle.subscribeSubmits(
            object : FormSubmitListener {
                override fun onSubmitted(submission: FormSubmission) {
                    channel.trySend(submission)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The form as a button, an action or a script of the document submitted it: its `entries`, the
 * address the document asks to send them to (`url`, `null` for none), the HTTP `method` and the
 * `format`, `html`, `fdf`, `xfdf` or `pdf`. Nothing was sent yet.
 *
 * The PDF's author wrote the address. Check it before you send anything there.
 */
public typealias FormSubmission = uniffi.epdf_plugin_form.FormSubmission

/**
 * The form capability for [document]. Throws `unsupported` when the viewer was
 * built without the form plugin, whatever the document's state.
 */
public suspend fun PdfViewer.form(document: DocumentInfo): FormCapability =
    FormCapability(call { host.form(document.id) }, this)
