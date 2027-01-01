public import EmbedPDFBindings
public import Foundation

/// The form plugin's live settings, shared by every document: whether
/// writes run the form's scripts (`validation`), the cursor ring's color
/// (`focus`), how fields look (`fields`), which families take input
/// (`fillable`), and the app's field tools as JSON (`toolsJson`).
///
/// > Note: `toolsJson` is read when a document opens, so a change to it
/// > reaches the next document you open, not the ones already open.
public typealias FormSettings = EmbedPDFBindings.FormSettings
/// A partial ``FormSettings`` for `FormCapability.updateSettings(_:)`.
///
/// A `nil` member leaves that setting as it is. `toolsJson` replaces the
/// whole tool list, and anything other than a JSON array throws
/// `invalid-input`.
public typealias FormSettingsPatch = EmbedPDFBindings.FormSettingsPatch
/// The color of the ring around the field the cursor is in, a CSS color.
/// `nil` uses the viewer's accent.
public typealias FormFocusSettings = EmbedPDFBindings.FormFocusSettings
/// A change to ``FormFocusSettings``: `color` sets the ring's color, and
/// `clearColor` sets it back to `nil`.
public typealias FormFocusSettingsPatch = EmbedPDFBindings.FormFocusSettingsPatch
/// How the viewer paints fields over the PDF's own look, as CSS colors:
/// the edge of a field with no border of its own and no tint (`border`),
/// the fill of one with no background (`background`), its text and check
/// mark where it has no color (`color`), the tint of
/// the user's fields and how strongly it shows (`tint`, 0 to 1), the
/// placeholder's color, and the edge of a required field that's still
/// empty (`required`, `nil` for none). None of it is written into the PDF.
public typealias FormFieldSettings = EmbedPDFBindings.FormFieldSettings
/// A change to ``FormFieldSettings``. A `nil` member leaves that setting
/// as it is; each `clear` flag sets its nullable color back to `nil` and
/// wins over a value given beside it. A `tint` that isn't finite throws
/// `invalid-input`.
public typealias FormFieldSettingsPatch = EmbedPDFBindings.FormFieldSettingsPatch
/// Which fields take input: `.all`, `.none`, or only the families in
/// `.kinds(families:)`. It's for the people using your app: a field it
/// leaves out draws as a read-only field does and takes no input, but your
/// code can still fill it in with `FormCapability.setValue(_:for:)`.
///
/// > Note: Write `FormFillable.none` in full. In a ``FormSettingsPatch`` a
/// > bare `.none` is `Optional.none`, which changes nothing.
public typealias FormFillable = EmbedPDFBindings.FormFillable

/// A field's settings panel, as `FormCapability.fieldSettings(_:)` gives
/// it: the controls for its family (`properties`) and their current
/// values as one JSON object (`valuesJson`), keyed by each control's `key`.
public typealias FormFieldPanelSettings = EmbedPDFBindings.FormFieldPanelSettings
/// One control of a field's settings panel: the `key` its value goes
/// under, the kind of control, its label in the viewer's language, and
/// the limits and choices the control needs (`min`, `options`,
/// `maxLength`, `assignments`, the date and time patterns). A member that
/// doesn't apply to the control is `nil`.
public typealias FormSettingProperty = EmbedPDFBindings.FormSettingProperty
/// The kind of control a settings-panel property draws: free text, an
/// on/off flag, a number, an options list, one choice or several, who
/// fills the field in (`.assignment`), or a date or time format
/// (`.format`).
public typealias FormSettingControl = EmbedPDFBindings.FormSettingControl
/// What `FormCapability.validate()` found, from what the form shows now.
///
/// `required` is every required field the user fills in, empty or not, in
/// page order, and `missing` the empty ones among them. `valid` is `true`
/// when `missing` is empty. A field a signature locked, another signer's
/// field and a `date-signed` field are in neither list.
public typealias FormValidationResult = EmbedPDFBindings.FormValidationResult
/// How a field is addressed: `.objectNumber(fieldObjectNumber:)`, or
/// `.fqn(name:)` with its fully qualified name, such as `billing.name`,
/// for a field the PDF stores as a direct object or one you know by name.
public typealias FormFieldRef = EmbedPDFBindings.FormFieldRef
/// What kind of control a field is: text, checkbox, radio, combobox
/// (dropdown), listbox, push button, signature, or `.unknown` for a field
/// type this build doesn't model.
public typealias FormFieldFamily = EmbedPDFBindings.FormFieldFamily
/// Installs the form plugin: `ViewerConfig(interaction: true, form:
/// FormConfig())`. `validation` sets whether writes run the form's scripts;
/// `nil` is `.scripts`.
public typealias FormConfig = EmbedPDFBindings.FormConfig
/// `.scripts` runs applicable keystroke, validation, calculation and format
/// scripts or built-in date and time checks.
/// `.none` skips these checks. Permissions, value types and field limits still apply.
///
/// > Note: `.scripts` needs the actions plugin with JavaScript on. Without
/// > it, only date and time formats are checked.
///
/// > Note: Write `FormValidation.none` in full. In a ``FormConfig`` or a
/// > ``FormSettingsPatch`` a bare `.none` is `Optional.none`, which means
/// > the default or no change.
public typealias FormValidation = EmbedPDFBindings.FormValidation
/// The kind of form a document holds: `.none`, `.acroform`, or `.xfa`.
public typealias FormKind = EmbedPDFBindings.FormKind
/// The whole form at once: its kind, whether the PDF asks viewers to draw
/// field appearances (`needsAppearances`), every field, the calculation
/// order (`/CO`), and every widget's row as JSON.
///
/// A `nil` in `calculationOrder` keeps the place of an entry that names a
/// field the form doesn't have.
public typealias FormSnapshot = EmbedPDFBindings.FormSnapshot
/// One field of the form: its ref and full name, its family and flags,
/// who fills it in, the signature that locked it, its purpose and format,
/// the family's own state in `detail`, and its widgets.
///
/// `fieldsJson` is the engine's whole field record as JSON, for the
/// members this record doesn't type, such as its actions.
public typealias FormField = EmbedPDFBindings.FormField
/// A text field's or a dropdown's format: a date or a time with its
/// pattern, or `.other` (read, never written).
public typealias FormFieldFormat = EmbedPDFBindings.FormFieldFormat
/// One of the document's groups as people see them: its id, label and the
/// CSS color its fields show in.
public typealias FormGroup = EmbedPDFBindings.FormGroup
/// One of the document's groups as the app names it with
/// `FormCapability.setGroups(_:)`.
public typealias FormGroupInput = EmbedPDFBindings.FormGroupInput
/// Where a radio button comes among its group's buttons in Tab's order.
public typealias FormGroupPosition = EmbedPDFBindings.FormGroupPosition
/// Where UI attaches to one box of a field: its page and where the box
/// stands.
public typealias FormWidgetAnchor = EmbedPDFBindings.FormWidgetAnchor
/// Who fills a field in: one group's signers (`.group(groupId:)`), every
/// signer (`.anyone`), or no one in particular (`.unassigned`).
public typealias FormFieldAssignment = EmbedPDFBindings.FormFieldAssignment
/// The signed signature that locked a field, and which of its locks covers
/// it.
public typealias FormFieldSignatureLock = EmbedPDFBindings.FormFieldSignatureLock
/// Which lock of a signature covers a field: the signature's field lock
/// (FieldMDP, `.fieldMdp`), or the `/Lock` of the signature field it
/// signed (`.lock`).
public typealias FormFieldLockSource = EmbedPDFBindings.FormFieldLockSource
/// What `FormCapability.validateValues()` found: the required fields, and
/// the values a rule refuses.
public typealias FormValuesValidation = EmbedPDFBindings.FormValuesValidation
/// A field whose value one of its own rules refuses, with what the rule
/// says: its script's alert, or the plugin's own date or time check.
/// `message` is `nil` for a rule that refuses without a word.
public typealias FormInvalidValue = EmbedPDFBindings.FormInvalidValue
/// What `FormCapability.prefill()` did, and why it left each field it left.
public typealias FormPrefillResult = EmbedPDFBindings.FormPrefillResult
/// A field `FormCapability.prefill()` left alone, and why.
public typealias FormPrefillSkip = EmbedPDFBindings.FormPrefillSkip
/// Why `FormCapability.prefill()` left a field: it already holds a value
/// (`.filled`), the app has nothing for its purpose (`.noValue`), or anyone
/// fills it in (`.forAnyone`), so it isn't one signer's name or address.
public typealias FormPrefillSkipReason = EmbedPDFBindings.FormPrefillSkipReason
/// A purpose the form plugin knows, with its label in the viewer's
/// language.
public typealias FormPurpose = EmbedPDFBindings.FormPurpose
/// What the form layer does now: fill, design or show.
public typealias FormLayerMode = EmbedPDFBindings.FormLayerMode
/// Where a placeholder sits across its box.
public typealias FormPlaceholderAlign = EmbedPDFBindings.FormPlaceholderAlign
/// What a lent record shows while it holds nothing (an empty form widget's
/// placeholder); never written into the PDF.
public typealias RecordPlaceholder = EmbedPDFBindings.RecordPlaceholder
/// A lent record's edge when it has no border and no accent (a form widget
/// in design mode); never written into the PDF.
public typealias RecordOutline = EmbedPDFBindings.RecordOutline
/// A record's tint and how strongly it shows; never written into the PDF.
public typealias RecordAccent = EmbedPDFBindings.RecordAccent
/// The family's own half of a ``FormField``: a text field's value and
/// flags, a checkbox's or radio group's state, a dropdown's or list's
/// options and choice, whether a push button holds a picture or takes one
/// (an image field), whether a signature field is signed, or the raw value
/// of a field type this build doesn't model.
public typealias FormFieldDetail = EmbedPDFBindings.FormFieldDetail
/// One place a field shows, as the field lists it: its annotation ref and
/// page, and a checkbox's or radio button's on-state in `toggle`.
///
/// `annotationRef` and `page` are `nil` for a widget on no page, and
/// `annotationRef` too for one the PDF stores as a direct object.
public typealias FormWidget = EmbedPDFBindings.FormWidget
/// A widget's annotation row: its ref, its page, where it stands in page
/// space (`bounds`), a push button's caption and picture layout, and the
/// whole row as JSON (`fieldsJson`).
public typealias FormWidgetRecord = EmbedPDFBindings.FormWidgetRecord
/// How a push button's widget lays out its caption and its picture
/// (`/MK /TP`): the seven layouts of ISO 32000-2 Table 192.
/// `FormWidgetRecord.layout` is `nil` for every other widget.
public typealias FormWidgetLayout = EmbedPDFBindings.FormWidgetLayout
/// What `FormCapability.setButtonImage(_:image:)` wrote: the field now, and
/// the widgets it drew again.
public typealias FormFieldUpdateResult = EmbedPDFBindings.FormFieldUpdateResult
/// Where `FormCapability.reorderCalculations(_:to:)` puts fields in the
/// calculation order: at the `.start` or the `.end`, or `.before` or
/// `.after` a field that isn't one of the fields that move. A position
/// names a neighbor, never an index that another change could shift.
public typealias FormCalculationPosition = EmbedPDFBindings.FormCalculationPosition
/// A checkbox's or radio button's checked appearance name, export value and
/// current state. `FormCapability.setValue(_:for:)` takes the export value
/// for a radio group. The PDF can store a different appearance name.
public typealias FormToggleWidget = EmbedPDFBindings.FormToggleWidget
/// One option of a dropdown or a list: what people see (`label`), what the
/// form data holds when it's chosen (`value`), and whether it's chosen.
public typealias FormChoiceOption = EmbedPDFBindings.FormChoiceOption
/// An option you give a dropdown or a list when you create or update its
/// field: what people see (`label`) and what the form data holds (`value`).
public typealias FormChoiceOptionInput = EmbedPDFBindings.FormChoiceOptionInput
/// A value to write, and the shape `FormCapability.value(of:)` reads one
/// in.
///
/// `.value(value:)` is a text field's text, or a radio group's, a
/// dropdown's or a checkbox's choice by export value; `nil` clears it.
/// `.checked(checked:)` turns a checkbox on or off. `.selectedValues(values:)`
/// is a list's chosen option values.
public typealias FormValueInput = EmbedPDFBindings.FormValueInput
/// One field and the value to write into it, for
/// `FormCapability.setValues(_:)`.
public typealias FormValueEntry = EmbedPDFBindings.FormValueEntry
/// One widget as a fill control draws it. `frame` is upstream's `box`, the
/// frame the contents are laid out in; `bounds` is where the widget stands
/// on its page, and `rotation` the quarter turn between them.
public typealias FormFillItem = EmbedPDFBindings.FormFillItem
/// The control a ``FormFillItem`` draws: a text box with its value and
/// flags, a checkbox or radio button (`.toggle`, with a radio button's
/// place in its group), a dropdown or list (`.choice`), a push button, a
/// signature box, or an image field's box (`.image`).
public typealias FormFillControl = EmbedPDFBindings.FormFillControl
/// The widget under a point; `frame` and `rotation` as on `FormFillItem`.
public typealias FormWidgetHit = EmbedPDFBindings.FormWidgetHit
/// Where a field's new widget goes, for
/// `FormCapability.addWidget(to:_:)`: a page, a box in page space, a
/// checkbox's or radio button's export value, and a push button's layout.
///
/// `page` defaults to the last widget's page. Without `bounds`, placement
/// follows this field's widgets on the chosen page, which must have at
/// least one. Only push buttons accept `layout`.
public typealias FormWidgetPlacement = EmbedPDFBindings.FormWidgetPlacement
/// What an `addWidget` call made: the field as it is now, and its new
/// widget's row as the engine wrote it, as JSON (`widgetJson`).
public typealias FormWidgetAdded = EmbedPDFBindings.FormWidgetAdded
/// What a write through the form's scripts did: `.applied`, `.unchanged`,
/// `.rejected` when a script refused the value, or `.failed` when a script
/// failed while it ran.
public typealias FormCommitStatus = EmbedPDFBindings.FormCommitStatus
/// A write through the document's scripts: its status, whether any script
/// ran (`scripted`), what the scripts said (`diagnostics`), and the error
/// message of a script that failed.
public typealias FormCommitResult = EmbedPDFBindings.FormCommitResult
/// What `FormCapability.setValue(_:for:)` did: `.applied`, `.unchanged`
/// when the write changed nothing in the document, or `.rejected` when the form's
/// own validation refused it.
public typealias FormSetValueStatus = EmbedPDFBindings.FormSetValueStatus
/// What `FormCapability.setValue(_:for:)` resolves: the field as it is now,
/// and what the write did.
///
/// A refused value is a result, not an error: `status` is `.rejected`, the
/// field keeps its old value, and the form's events stream sends
/// `.validationRejected`. With JavaScript on, its messages are technical
/// notes, if any: a script shows its own through `ActionUiHandler`.
public typealias FormSetValueResult = EmbedPDFBindings.FormSetValueResult
/// `applied` lists accepted fields, including unchanged values. `skipped`
/// lists names passed over by `FormCapability.importValues(_:)`. `failed`
/// lists entries with their errors.
///
/// One entry failing doesn't stop the rest. When the engine refuses the
/// whole write, every entry it would have written is in `failed`.
public typealias FormBatchResult = EmbedPDFBindings.FormBatchResult
/// A batch entry that failed, with its error. `fieldRef` names the entry
/// for `FormCapability.setValues(_:)`; `name` names it for
/// `FormCapability.importValues(_:)`, which addresses fields by full name.
public typealias FormBatchFailure = EmbedPDFBindings.FormBatchFailure
/// A name `FormCapability.importValues(_:)` passed over, and a sentence
/// saying why: the form has no such field, the session may not fill it
/// in, or the field can't take the value.
public typealias FormBatchSkip = EmbedPDFBindings.FormBatchSkip
/// Which fields `FormCapability.fields(_:)` returns: those of one family,
/// with a widget on one page, or with one full name. A `nil` member
/// matches every field, and a field must match every member you give.
public typealias FormFilter = EmbedPDFBindings.FormFilter
/// A new field with one widget, for `FormCapability.create(_:)`: its
/// family, full name, page and box in page space, and the settings the
/// field starts with.
///
/// Give `groupId` or `assignment`, not both: both throw `invalid-input`,
/// and so do `.anyone` on a signature field and a blank `placeholder`.
/// `takesImage` and `layout` are refused for a field that isn't a push
/// button. For the engine's whole draft, with scripts and actions, use
/// `FormCapability.create(draftJSON:)`.
public typealias FormCreateFieldInput = EmbedPDFBindings.FormCreateFieldInput
/// A change to a field, for `FormCapability.update(_:_:)`. A `nil` member
/// leaves that setting as it is, and a key in `clear` removes it.
///
/// Setting and clearing the same member throws `invalid-input`, and so do
/// `assignment` beside `groupId` or a `.groupId` clear, and `.anyone` on a
/// signature field. `name` renames only the field's own segment of its
/// dotted name.
public typealias FormFieldPatch = EmbedPDFBindings.FormFieldPatch
/// A field setting a ``FormFieldPatch`` removes through its `clear` list.
/// Clearing `.format` also removes the two scripts the format is made of,
/// and clearing `.groupId` puts the field in no group.
public typealias FormFieldPatchKey = EmbedPDFBindings.FormFieldPatchKey
/// What `FormCapability.import(_:optionsJSON:)` did: the fields it made,
/// each imported field's ref in the bundle and in this document
/// (`refMapJson`), and what it left out and why (`droppedJson`), both as
/// JSON.
public typealias FormImportResult = EmbedPDFBindings.FormImportResult
/// How `FormCapability.duplicate(_:options:)` and
/// `FormCapability.duplicateWidgets(_:options:)` copy: the page the copies
/// go on (`nil` keeps each on its original's page), how far they move in
/// page points (`x` right, `y` down), and whether a new field gets its
/// original's value (`false` starts it empty).
public typealias FormDuplicateOptions = EmbedPDFBindings.FormDuplicateOptions
/// What a duplicate made: the new fields, and each field that got a new
/// radio button, as they are now; the new widgets, and their rows as JSON
/// in the same order; and what was left out and why, as JSON.
public typealias FormDuplicateResult = EmbedPDFBindings.FormDuplicateResult
/// How to repeat a field (`repeat`'s options): the pages, and what each page
/// gets. `repeatAs` is upstream's `as`, which no binding may take for a member.
public typealias FormRepeatOptions = EmbedPDFBindings.FormRepeatOptions
/// The pages a field is repeated onto: every page, or these, in this order.
public typealias FormRepeatPages = EmbedPDFBindings.FormRepeatPages
/// What each page gets: one more box of the field, or a new field of its own.
public typealias FormRepeatAs = EmbedPDFBindings.FormRepeatAs
/// What `FormCapability.repeat(_:options:)` made. As `.boxes`, `fields`
/// holds the field as it is now; as `.fields`, the new fields, page by
/// page. `fields` is empty when no page got anything. Widget refs and JSON
/// rows follow destination order. After a split, the original widget's
/// replacement comes first. `droppedJson` says what was left out and why.
public typealias FormRepeatResult = EmbedPDFBindings.FormRepeatResult
/// What `FormCapability.activate(_:)` ran: the widget's own action
/// (`.dispatched`), or the field's scripts (`.form(result:)`) for a widget
/// with no activation action.
public typealias FormActivationResult = EmbedPDFBindings.FormActivationResult
/// A confirmed change to the form, from `FormCapability.events`.
///
/// `.valueChanged`, `.fieldCreated`, `.fieldUpdated` and `.fieldDeleted`
/// carry the field and who made the change (`originJson`, as JSON).
/// `.focusChanged` says which field and box the cursor is in now, `nil`
/// when it left the form. `.validationRejected` names the field
/// whose value was refused; without JavaScript its messages say why, and
/// with it they hold technical notes, if any. `.resynced` says the whole form was read
/// again. `.designGroupChanged` and `.groupsChanged` follow
/// `FormCapability.setDesignGroup(_:)`,
/// `FormCapability.setDesignAssignment(_:)` and
/// `FormCapability.setGroups(_:)`.
public typealias FormEvent = EmbedPDFBindings.FormEvent
/// A form that was submitted, from `FormCapability.submissions`: the values by
/// field name (`entries`), the address the PDF names (`url`, `nil` when it names
/// none), the `method` (`post` or `get`) and the `format` (`html`, `fdf`, `xfdf`
/// or `pdf`).
///
/// > Important: The PDF's author wrote the address. Check it before you send
/// > anything there.
public typealias FormSubmission = EmbedPDFBindings.FormSubmission
/// How `FormCapability.focus(_:options:)` puts the cursor in a field:
/// `select` selects a text box's text, so typing replaces it, and `widget`
/// picks one box of a field that shows in several places. `nil` is the
/// field's first box that takes the cursor, in Tab's order.
public typealias FormFocusOptions = EmbedPDFBindings.FormFocusOptions
/// How `FormCapability.focusNext(_:)` moves, as Tab does: `backward`, to
/// `empty` fields only, `wrap` round from the last field to the first, and
/// `from` a field you name instead of the one the cursor is in.
public typealias FormFocusNextOptions = EmbedPDFBindings.FormFocusNextOptions
/// A mounted control's cursor target, lent to
/// `FormCapability.attachFocusTarget(_:target:)`. Both calls come on the
/// viewer's kernel thread: answer at once, and never wait there.
/// `takesCursor()` is asked each time the cursor is about to move; `false`,
/// for a box that holds nothing to focus (a signature field nobody here can
/// sign), makes focus and Tab pass over its field. It answers `true` unless
/// the target says otherwise. `focus(select:)` arranges the cursor move on
/// the main actor and answers `false` when nothing will take it, and the
/// cursor passes over the box.
public typealias FormFocusTarget = EmbedPDFBindings.FormFocusTarget

extension FormFocusTarget {
  /// Every box takes the cursor unless its target says otherwise.
  public func takesCursor() -> Bool { true }
}
/// A pointer or focus event on a widget, for
/// `FormCapability.notifyWidgetEvent(_:widget:event:)`: the pointer
/// entering or leaving it, a press going down or coming up, and the box
/// taking or losing focus. Each runs the widget's matching `/AA` action.
public typealias FormWidgetEvent = EmbedPDFBindings.FormWidgetEvent

/// A document's AcroForm. Get one with `PDFViewer.form(for:)`; the viewer
/// needs `ViewerConfig(interaction: true, form: FormConfig())`. It keeps the
/// viewer alive. After its document closes, every call throws
/// `instance-closed`.
public struct FormCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> FormSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: FormSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  /// The required fields the user fills in, and the ones still empty, from
  /// what the form shows now.
  ///
  /// It answers at once and runs no script: a value that came in through
  /// `importValues(_:)` or `setValues(_:)` isn't checked against its
  /// field's rules. Use `validateValues()` for that before you submit.
  ///
  /// Focus the first required field that still needs a value.
  ///
  /// @Snippet(path: "EmbedPDF/Snippets/Reference/ViewerExamples", slice: "requiredFields")
  ///
  /// - Returns: The required fields in page order, and the empty ones
  ///   among them; see ``FormValidationResult``.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func validate() async throws(PDFError) -> FormValidationResult {
    try await bridged { try await handle.validate() }
  }

  /// Whether the session has `doc.forms.import`: an import that keeps who
  /// created each field (`"attribution": "restore"`, the default in
  /// `import(_:optionsJSON:)`) needs it beside `doc.forms.modify`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canRestoreAttribution() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canRestoreAttribution() }
  }

  /// Whether the session has `doc.forms.script`. Writing JavaScript, submit-form
  /// or URI actions requires it alongside `doc.forms.modify`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canWriteScripts() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canWriteScripts() }
  }

  let handle: FormHandle
  package let viewer: PDFViewer

  /// Reveal a fillable field and ask its mounted control for the cursor.
  public func focus(_ field: FormFieldRef, options: FormFocusOptions? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await handle.focus(field: field, options: options) }
  }

  /// Moves the cursor to the next field, as Tab does, bringing it into view
  /// on whatever page it is.
  ///
  /// It goes on from the field `options.from` names, the box the cursor is
  /// in, or the one it was in last. Fields the user can't fill in are
  /// passed over, and a radio group is one stop.
  ///
  /// - Parameter options: The direction, whether to stop only at empty
  ///   fields, whether to wrap round at the end, and where to start. `nil`
  ///   moves forward from the cursor without wrapping.
  /// - Returns: `true` if a control took focus or the form is waiting for
  ///   one to appear. That wait can expire after two seconds. `false` means
  ///   the move wasn't accepted and doesn't move focus out of the form.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func focusNext(_ options: FormFocusNextOptions? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await handle.focusNext(options: options) }
  }

  /// The field the cursor is in, or `nil` when it's in none.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func focusedField() async throws(PDFError) -> FormField? {
    try await bridged { try await handle.focusedField() }
  }

  /// Moves the cursor to the next or previous button of a radio group, as
  /// the arrow keys do, and chooses it.
  ///
  /// The buttons go round in Tab's order. As a click does, it writes the
  /// button's export value first, then runs the button's action. The write
  /// and the action happen after this returns: their errors don't reach
  /// you here.
  ///
  /// - Parameters:
  ///   - widget: The radio button the cursor is on now.
  ///   - backward: `true` moves to the previous button, as the up and left
  ///     arrows do.
  /// - Returns: `false` when `widget` isn't a radio button that takes
  ///   input, its group has fewer than two buttons, or the next button's
  ///   control didn't take the cursor.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func moveInGroup(_ widget: AnnotationRef, backward: Bool = false) async throws(PDFError) -> Bool {
    try await bridged { try await handle.moveInGroup(widget: widget, backward: backward) }
  }

  /// The target runs on the kernel thread. Arrange the control update without waiting there.
  public func attachFocusTarget(_ widget: AnnotationRef, target: any FormFocusTarget) async throws(PDFError) -> Registration {
    Registration(handle: try await bridged { try await handle.attachFocusTarget(widget: widget, target: target) })
  }

  /// Tells the form that a control of yours saw a pointer or focus event
  /// on a widget, so the widget's own `/AA` action for it runs.
  ///
  /// `.focus` and `.blur` also tell the form where the cursor is, and the
  /// first `.focus` starts the form's script engine. When the cursor goes from
  /// one control to another, tell the `.blur` first and wait for it. After the
  /// other's `.focus`, the form takes that blur for one the user made, also
  /// when a script moved the cursor. The action runs after
  /// this returns: its results come through the actions plugin's events,
  /// never as an error here. Without the actions plugin, only the focus
  /// is noted.
  ///
  /// - Parameters:
  ///   - field: The field the widget belongs to.
  ///   - widget: The widget the event happened on.
  ///   - event: What happened.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func notifyWidgetEvent(_ field: FormFieldRef, widget: AnnotationRef, event: FormWidgetEvent) async throws(PDFError) {
    try await bridged { try await handle.notifyWidgetEvent(field: field, widget: widget, event: event) }
  }

  /// The whole form at once, or `nil` before it's first read and while the
  /// session may not read it.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func snapshot() async throws(PDFError) -> FormSnapshot? {
    try await bridged { try await handle.snapshot() }
  }

  /// Whether the form is read: idle, loading, ready, forbidden (the
  /// session may not read it), or in error after a read failed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func status() async throws(PDFError) -> ResourceStatus {
    try await bridged { try await handle.status() }
  }

  /// Reads the whole form again from the engine, and returns once it's
  /// read. The form's events stream sends `.resynced`.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, ``PDFError/Code/instanceClosed`` when the document is
  ///   closed, or the error of the read when it fails.
  public func refresh() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.refresh(cancel: token) }
  }

  /// One field as the form holds it now, or `nil` for a field the form
  /// doesn't have or before the form is read.
  ///
  /// - Parameter ref: The field, by object number or full name.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func field(_ ref: FormFieldRef) async throws(PDFError) -> FormField? {
    try await bridged { try await handle.field(fieldRef: ref) }
  }

  /// The field a widget belongs to, or `nil` for an annotation that's no
  /// widget of this form.
  ///
  /// - Parameter widget: The widget annotation, as the annotation plugin or
  ///   a ``FormFillItem`` names it.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func field(forWidget widget: AnnotationRef) async throws(PDFError) -> FormField? {
    try await bridged { try await handle.fieldForWidget(widget: widget) }
  }

  /// Every field of the form, or the ones that match `filter`, in the
  /// form's order. Empty before the form is read.
  ///
  /// - Parameter filter: A family, a page or a full name to match; every
  ///   member you give must match. A page the document doesn't have matches
  ///   no field. `nil` returns every field.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fields(_ filter: FormFilter? = nil) async throws(PDFError) -> [FormField] {
    try await bridged { try await handle.fields(filter: filter) }
  }

  /// One widget's annotation row, or `nil` for an annotation that's no
  /// widget of this form.
  ///
  /// - Parameter ref: The widget annotation.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func widget(_ ref: AnnotationRef) async throws(PDFError) -> FormWidgetRecord? {
    try await bridged { try await handle.widget(widget: ref) }
  }

  /// The field's widget annotation rows, in the field's order.
  public func widgets(of field: FormFieldRef) async throws(PDFError) -> [FormWidgetRecord] {
    try await bridged { try await handle.fieldWidgets(fieldRef: field) }
  }

  /// The field shared by all selected widgets in annotation design mode.
  /// Returns `nil` for an empty or mixed selection.
  public func selectedField() async throws(PDFError) -> FormField? {
    try await bridged { try await handle.selectedField() }
  }

  /// Moves fields together, in the order given, to a new place in the
  /// calculation order (`/CO`), the order the form's calculate scripts run
  /// in. It's one change and one step to undo.
  ///
  /// A cancel that comes after the engine took the change still throws,
  /// but the order stays changed: read it again, or undo.
  ///
  /// - Parameters:
  ///   - fields: The fields to move. Each must already be in the
  ///     calculation order, and none may be named twice.
  ///   - position: Where they go: the start, the end, or beside a field
  ///     that isn't one of `fields`.
  /// - Returns: The whole calculation order after the move. A `nil` keeps
  ///   the place of an entry that names a field the form doesn't have.
  /// - Throws: ``PDFError/Code/permissionDenied`` when the session may not
  ///   design the form, ``PDFError/Code/notFound`` for a field the form or
  ///   its calculation order doesn't have, ``PDFError/Code/invalidInput``
  ///   for a field named twice or a neighbor that's one of `fields`,
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  @discardableResult
  /// Cancellation ends the wait; Rust still reconciles a change already admitted by the kernel.
  public func reorderCalculations(_ fields: [FormFieldRef], to position: FormCalculationPosition) async throws(PDFError) -> [FormFieldRef?] {
    try await bridgedCancellable { token in try await handle.reorderCalculations(fields: fields, position: position, cancel: token) }
  }

  /// The engine's open FormWidgetPatch JSON payload.
  @discardableResult
  public func updateWidget(_ widget: AnnotationRef, _ patchJSON: String) async throws(PDFError) -> FormWidgetRecord {
    try await bridgedCancellable { token in try await handle.updateWidget(widget: widget, patchJson: patchJSON, cancel: token) }
  }

  /// Delete a widget from its page and field; a detached widget has no remaining field.
  @discardableResult
  public func deleteWidget(_ widget: AnnotationRef) async throws(PDFError) -> FormField? {
    try await bridgedCancellable { token in try await handle.deleteWidget(widget: widget, cancel: token) }
  }

  /// Puts `image` in every widget of a push button, or with `nil` takes it
  /// out (the engine's `doc.forms.setButtonImage`): a PNG, a JPEG or a
  /// one-page PDF, fitted whole inside each widget's border and shown as each
  /// widget's `FormWidgetRecord.layout` says. It goes straight to the engine
  /// as one change, outside the history's undo (`HistoryCapability.undo()`),
  /// so an undo after it steps back over the change before it, not the
  /// picture. The form hears it as an update. It is filling in, gated by the
  /// fill permission or the field's group. Throws `invalid-input` for a field
  /// of another family, `permission-denied` for one a signature locked or the
  /// session may not fill, `not-found` for one the form doesn't have.
  @discardableResult
  public func setButtonImage(_ field: FormFieldRef, image: Data?) async throws(PDFError) -> FormFieldUpdateResult {
    try await bridgedCancellable { token in
      try await handle.setButtonImage(fieldRef: field, image: image, cancel: token)
    }
  }

  /// Puts `image` (a PNG, a JPEG or a one-page PDF) into an image field, or
  /// with `nil` takes it out: the plugin's `setButtonImage`. It is filling
  /// in: one change, one step to undo, gated by the right to fill the field
  /// in. Throws `invalid-input` for a push button that takes no image
  /// (`.pushbutton(takesImage: false, ...)`) and any other family,
  /// `permission-denied` for a field the session may not fill or a signature
  /// locked, `not-found` for one the form doesn't have.
  /// `setButtonImage(_:image:)` is the engine's verb for any push button.
  @discardableResult
  public func setFieldImage(_ field: FormFieldRef, image: Data?) async throws(PDFError) -> FormField {
    try await bridgedCancellable { token in
      try await handle.setFieldImage(fieldRef: field, image: image, cancel: token)
    }
  }

  /// What `validate()` finds, plus invalid nonempty values in fields this
  /// session may fill, excluding signing dates. Text keystroke and validation
  /// rules run in a separate script realm. Without a script engine,
  /// recognized date and time checks still apply.
  public func validateValues() async throws(PDFError) -> FormValuesValidation {
    try await bridgedCancellable { token in try await handle.validateValues(cancel: token) }
  }

  /// Fills in the session's own empty fields whose purpose the app has a
  /// value for, as one change and one step to undo.
  @discardableResult
  public func prefill() async throws(PDFError) -> FormPrefillResult {
    try await bridgedCancellable { token in try await handle.prefill(cancel: token) }
  }

  /// The purposes the form plugin knows, each with its label in the
  /// viewer's language.
  public func purposes() async throws(PDFError) -> [FormPurpose] {
    try await bridged { try await handle.purposes() }
  }

  /// Whether the form is in design mode: its widgets are lent to the
  /// annotation plugin under a form design tool.
  public func isDesigning() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isDesigning() }
  }

  /// What the form layer does now.
  public func layerMode() async throws(PDFError) -> FormLayerMode {
    try await bridged { try await handle.layerMode() }
  }

  /// One field's value, in the shape `setValue(_:for:)` takes, so you can
  /// write it back as it is.
  ///
  /// > Warning: A checkbox field with several boxes reads as checked or not,
  /// > and writing that back checks its first box. Read each widget's
  /// > `toggle` for the box that's checked.
  ///
  /// - Parameter ref: The field to read.
  /// - Returns: The value, or `nil` for a field the form doesn't have or
  ///   one with no value to read.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func value(of ref: FormFieldRef) async throws(PDFError) -> FormValueInput? {
    try await bridged { try await handle.value(fieldRef: ref) }
  }

  /// Every value by full name, as plain data, JSON (`exportValues()`).
  public func exportValues() async throws(PDFError) -> String {
    try await bridged { try await handle.exportValues() }
  }

  /// One control per widget on a page: what a native form overlay draws.
  public func widgets(on page: PageRef) async throws(PDFError) -> [FormFillItem] {
    try await bridged { try await handle.widgets(page: page) }
  }

  /// Every page's widgets come with the form: resolves once it is read.
  public func ensureLoaded(_ page: PageRef) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.ensureLoaded(page: page, cancel: token) }
  }

  /// The widget under a point on a page, for a press or a hover your own
  /// view handles.
  ///
  /// - Parameters:
  ///   - point: The point in page space, in PDF points.
  ///   - page: The page the point is on.
  /// - Returns: The widget and its field, or `nil` when no widget is there
  ///   or the document has no such page.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func widget(at point: Point, on page: PageRef) async throws(PDFError) -> FormWidgetHit? {
    try await bridged { try await handle.widgetAt(page: page, x: point.x, y: point.y) }
  }

  /// A page's box for placing fields: origin `(0, 0)`, and the page's
  /// width and height in PDF points.
  ///
  /// - Parameter page: The page to measure.
  /// - Returns: The box, or `nil` for a page the document doesn't have.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pageBox(_ page: PageRef) async throws(PDFError) -> Rect? {
    try await bridged { try await handle.pageBox(page: page) }
  }

  /// A text value (`.value`), a checkbox (`.checked`), a radio's export
  /// value (`.value`) or a choice (`.selectedValues`).
  public func setValue(_ value: FormValueInput, for ref: FormFieldRef) async throws(PDFError)
    -> FormSetValueResult
  {
    try await bridgedCancellable { token in try await handle.setValue(fieldRef: ref, value: value, cancel: token) }
  }

  /// Writes several fields as one change and one step to undo, with the
  /// form's calculations run once after them.
  ///
  /// Each field's own keystroke and validation scripts don't run, as when
  /// a script sets a field's value. An entry for a field the form doesn't
  /// have, one the session may not fill in, or a value its field can't
  /// take fails on its own, in `failed`; the rest are written together. A
  /// field the PDF stores inside another object fails every entry.
  /// When the form hasn't been read yet, it waits for the read first.
  ///
  /// - Parameter entries: The fields and their values, in the order to
  ///   write them.
  /// - Returns: The fields written and the entries that failed, each with
  ///   its error. `skipped` is always empty here.
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, ``PDFError/Code/instanceClosed`` when the document is
  ///   closed, or the read's error when the form couldn't be read.
  public func setValues(_ entries: [FormValueEntry]) async throws(PDFError) -> FormBatchResult {
    try await bridgedCancellable { token in try await handle.setValues(entries: entries, cancel: token) }
  }

  /// Plain values by full name, as JSON (what `exportValues()` gives).
  public func importValues(_ valuesJSON: String) async throws(PDFError) -> FormBatchResult {
    try await bridgedCancellable { token in try await handle.importValues(valuesJson: valuesJSON, cancel: token) }
  }

  /// Each field's default, for the fields given, or every field you may
  /// fill in. Resolves the fields it changed.
  @discardableResult
  public func reset(_ fields: [FormFieldRef]? = nil) async throws(PDFError) -> [FormField] {
    try await bridgedCancellable { token in try await handle.reset(fields: fields, cancel: token) }
  }

  /// Family-specific panel descriptors and current values, resolved by Rust.
  public func fieldSettings(_ ref: FormFieldRef) async throws(PDFError) -> FormFieldPanelSettings? {
    try await bridged { try await handle.fieldSettings(fieldRef: ref) }
  }

  /// The engine's FormFieldDraft, including family options and actions/scripts.
  public func create(draftJSON: String) async throws(PDFError) -> FormField {
    try await bridgedCancellable { token in try await handle.createDraft(draftJson: draftJSON, cancel: token) }
  }

  /// The engine's FormFieldPatch. Omission preserves a value; null clears it.
  @discardableResult
  public func update(_ ref: FormFieldRef, patchJSON: String) async throws(PDFError) -> FormField {
    try await bridgedCancellable { token in try await handle.updatePatch(fieldRef: ref, patchJson: patchJSON, cancel: token) }
  }

  /// Shows a field in one more place, from the engine's whole widget
  /// placement as JSON, with the appearance and action data the typed
  /// ``FormWidgetPlacement`` leaves out. It's one change and one step to
  /// undo.
  ///
  /// - Parameters:
  ///   - ref: The field that gets the widget.
  ///   - placementJSON: A JSON object in the engine's `WidgetPlacement`
  ///     shape. `page` defaults to the last widget's page. Without `rect`
  ///     or `box`, placement follows this field's widgets on the chosen page,
  ///     which must have at least one.
  /// - Returns: The field as it is now, and the new widget's row as JSON.
  /// - Throws: ``PDFError/Code/invalidInput`` when `placementJSON` isn't a
  ///   JSON object, there's no page or placement can't be inferred,
  ///   ``PDFError/Code/permissionDenied`` without design permission or
  ///   a required script grant (see ``canWriteScripts()``),
  ///   ``PDFError/Code/notFound`` for a field the form
  ///   doesn't have, ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func addWidget(to ref: FormFieldRef, placementJSON: String) async throws(PDFError) -> FormWidgetAdded {
    try await bridgedCancellable { token in try await handle.addWidgetPlacement(fieldRef: ref, placementJson: placementJSON, cancel: token) }
  }

  /// Creates a field with one widget, as one change and one step to undo.
  ///
  /// A cancel that comes after the engine took the change still throws,
  /// but the field stays in the form: read the fields again, or undo.
  ///
  /// - Parameter input: The field's family, full name, page, box and
  ///   starting settings.
  /// - Returns: The new field as the engine wrote it.
  /// - Throws: ``PDFError/Code/permissionDenied`` when the session may not
  ///   design the form or put a field in the group or assignment you give,
  ///   ``PDFError/Code/invalidInput`` for a setting the field can't take
  ///   (see ``FormCreateFieldInput``),
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func create(_ input: FormCreateFieldInput) async throws(PDFError) -> FormField {
    try await bridgedCancellable { token in try await handle.create(input: input, cancel: token) }
  }

  /// The field in one more place (`addWidget`).
  public func addWidget(to ref: FormFieldRef, _ placement: FormWidgetPlacement) async throws(PDFError)
    -> FormWidgetAdded
  {
    try await bridgedCancellable { token in
      try await handle.addWidget(fieldRef: ref, placement: placement, cancel: token)
    }
  }

  /// Changes a field's settings, as one change and one step to undo.
  ///
  /// Giving a field back its own group or assignment is no change, and
  /// needs no more than the right to design the form.
  ///
  /// - Parameters:
  ///   - ref: The field to change.
  ///   - patch: The settings to set or clear; a `nil` member leaves that
  ///     setting as it is.
  /// - Returns: The field as it is now.
  /// - Throws: ``PDFError/Code/permissionDenied`` when the session may not
  ///   design the form, may not put a field in the group or give the
  ///   assignment the patch names, or the field is one a signature locked,
  ///   ``PDFError/Code/invalidInput`` for a patch the field can't take
  ///   (see ``FormFieldPatch``) or a field the PDF stores as a direct
  ///   object, ``PDFError/Code/notFound`` for a field the
  ///   form doesn't have, ``PDFError/Code/operationCancelled`` when the
  ///   task is cancelled, or ``PDFError/Code/instanceClosed`` when the
  ///   document is closed.
  @discardableResult
  public func update(_ ref: FormFieldRef, _ patch: FormFieldPatch) async throws(PDFError) -> FormField {
    try await bridgedCancellable { token in try await handle.update(fieldRef: ref, patch: patch, cancel: token) }
  }

  /// Deletes a field and every widget of it from their pages, as one
  /// change and one step to undo. The field leaves the calculation order
  /// too.
  ///
  /// - Parameter ref: The field to delete.
  /// - Throws: ``PDFError/Code/permissionDenied`` when the session may not
  ///   design the form or a signature locked the field,
  ///   ``PDFError/Code/invalidInput`` for a field the PDF stores as a
  ///   direct object, ``PDFError/Code/notFound`` for a field the form
  ///   doesn't have,
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func delete(_ ref: FormFieldRef) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.delete(fieldRef: ref, cancel: token) }
  }

  /// One widget out of a field: it stays on its page, in no field.
  @discardableResult
  public func removeWidget(_ widget: AnnotationRef, from ref: FormFieldRef) async throws(PDFError)
    -> FormField
  {
    try await bridgedCancellable { token in
      try await handle.removeWidget(fieldRef: ref, widget: widget, cancel: token)
    }
  }

  /// Fields out as a bundle (`FormBundle`), JSON: every field, or the ones
  /// named.
  public func export(_ fields: [FormFieldRef]? = nil) async throws(PDFError) -> String {
    try await bridgedCancellable { token in try await handle.export(fields: fields, cancel: token) }
  }

  /// A bundle's fields copied into this document. `optionsJSON` is
  /// `FormImportOptions`.
  public func `import`(_ bundleJSON: String, optionsJSON: String = "{}") async throws(PDFError)
    -> FormImportResult
  {
    try await bridgedCancellable { token in
      try await handle.import(bundleJson: bundleJSON, optionsJson: optionsJSON, cancel: token)
    }
  }

  /// Copy whole fields as one change, one step to undo. Each copy is a new
  /// field named after its original (`email` becomes `email_2`), with its
  /// settings, scripts and widgets. `options` puts the copied widgets on
  /// another page, moves them by an offset in page points (`x` right, `y`
  /// down), or keeps the originals' values; a copy starts empty otherwise.
  ///
  /// Throws `permission-denied` when the session may not change the form,
  /// `not-found` for a field the form doesn't have, and `invalid-input` for
  /// an offset that is not finite. Cancelling the task throws
  /// `operation-cancelled`. A cancel that comes after the engine took the
  /// change still throws, but the copies stay in the form: read the fields
  /// again, or undo.
  public func duplicate(
    _ fields: [FormFieldRef], options: FormDuplicateOptions = FormDuplicateOptions()
  ) async throws(PDFError) -> FormDuplicateResult {
    try await bridgedCancellable { token in
      try await handle.duplicate(fields: fields, options: options, cancel: token)
    }
  }

  /// Copy widgets as a form designer's Duplicate does, as one step to undo:
  /// a radio button's copy joins its group, and any other widget's copy is a
  /// new field. The result lists the new widgets in the order of `widgets`.
  /// `options` is read as `duplicate(_:options:)` reads it.
  ///
  /// Throws `permission-denied` when the session may not change the form,
  /// `not-found` for a widget the form doesn't show, and `invalid-input` for
  /// an offset that is not finite. Cancelling the task throws
  /// `operation-cancelled`. A cancel that comes after the engine took the
  /// change still throws, but the copies stay in the form: read the fields
  /// again, or undo.
  public func duplicateWidgets(
    _ widgets: [AnnotationRef], options: FormDuplicateOptions = FormDuplicateOptions()
  ) async throws(PDFError) -> FormDuplicateResult {
    try await bridgedCancellable { token in
      try await handle.duplicateWidgets(widgets: widgets, options: options, cancel: token)
    }
  }

  /// Repeats the widgets it can find on the first available widget's page.
  /// Check that every widget is present before you repeat the field.
  /// Specify the destination pages in `options`. Each eligible page gets
  /// one copy, in the same visible positions where they fit. The copies
  /// form one undo step. No copies means no step.
  /// `.boxes` shares the value and skips pages already showing the field.
  /// `.fields` creates independent fields and skips only the source page.
  /// Image fields default to `.fields`, other eligible fields to `.boxes`.
  ///
  /// Throws `permission-denied` when the session may not change the form,
  /// `not-found` for a field or page the document lacks, and `invalid-input`
  /// for a signature field, an unknown kind or a field on no page. Cancelling throws
  /// `operation-cancelled`. A cancel that comes after the engine took the
  /// change still throws, but the copies stay in the form: read the fields
  /// again, or undo.
  @discardableResult
  public func `repeat`(
    _ field: FormFieldRef, options: FormRepeatOptions
  ) async throws(PDFError) -> FormRepeatResult {
    try await bridgedCancellable { token in
      try await handle.repeat(field: field, options: options, cancel: token)
    }
  }

  /// Whether `repeat(_:options:)` would take this field: the session may
  /// change the form and the field has a widget on a page. Missing fields,
  /// signature fields and unknown kinds return `false`.
  public func canRepeat(_ field: FormFieldRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canRepeat(field: field) }
  }

  /// Fix a form other apps read differently. Resolves the repair's result as
  /// JSON (`FormRepairResult`). It can't be undone, and it clears the undo
  /// history.
  @discardableResult
  public func repair(bakeAppearances: Bool = false) async throws(PDFError) -> String {
    try await bridgedCancellable { token in try await handle.repair(bakeAppearances: bakeAppearances, cancel: token) }
  }

  /// Runs the widget's action, as a click on it does: its activation
  /// action, or the field's scripts when it has none. Writes no value, so it
  /// toggles no checkbox; a tap on a checkbox or radio is
  /// ``setValue(_:for:)`` and then this.
  public func activate(_ widget: AnnotationRef) async throws(PDFError) -> FormActivationResult {
    try await bridgedCancellable { token in try await handle.activateWidget(widget: widget, cancel: token) }
  }

  /// The document's groups: the ones `setGroups(_:)` named, in that order,
  /// then the other groups the form's fields are in.
  public func groups() async throws(PDFError) -> [FormGroup] {
    try await bridged { try await handle.groups() }
  }

  /// Says who this document's groups are, the whole list; an empty list
  /// clears it. Emits `.groupsChanged`; the same list again changes
  /// nothing. Session state: nothing is written into the PDF.
  public func setGroups(_ groups: [FormGroupInput]) async throws(PDFError) {
    try await bridged { try await handle.setGroups(groups: groups) }
  }

  /// The group fields placed with a tool go in, or `nil` for none, where it
  /// starts.
  public func designGroup() async throws(PDFError) -> String? {
    try await bridged { try await handle.designGroup() }
  }

  /// Fields placed with a tool go into `groupID`; `nil` names none. Emits
  /// `.designGroupChanged`. Throws `permission-denied` for a group the
  /// session may not put a field in.
  public func setDesignGroup(_ groupID: String?) async throws(PDFError) {
    try await bridged { try await handle.setDesignGroup(groupId: groupID) }
  }

  /// Whether the session may design the form and put a field in `groupID`.
  public func canSetGroup(_ groupID: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canSetGroup(groupId: groupID) }
  }

  /// Who fields placed with a tool are for: `.unassigned` where it starts.
  public func designAssignment() async throws(PDFError) -> FormFieldAssignment {
    try await bridged { try await handle.designAssignment() }
  }

  /// A field placed with a tool gets `assignment`. Emits
  /// `.designGroupChanged`. Throws `permission-denied` for one the session
  /// may not give.
  public func setDesignAssignment(_ assignment: FormFieldAssignment) async throws(PDFError) {
    try await bridged { try await handle.setDesignAssignment(assignment: assignment) }
  }

  /// Whether the session may design the form and give a field
  /// `assignment`.
  public func canAssign(_ assignment: FormFieldAssignment) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canAssign(assignment: assignment) }
  }

  /// Says who `fields` are for, as one step to undo; answers the fields as
  /// they are now, in the order given. Throws `permission-denied` for an
  /// assignment the session may not give, `invalid-input` for `.anyone` on
  /// a field that can't be anyone's, `not-found` for a field the form
  /// doesn't have. Cancellation can end the wait after the change is staged.
  @discardableResult
  public func assign(_ fields: [FormFieldRef], to assignment: FormFieldAssignment) async throws(PDFError)
    -> [FormField]
  {
    try await bridgedCancellable { token in
      try await handle.assign(fields: fields, assignment: assignment, cancel: token)
    }
  }

  /// Puts `fields` in a group, or with `nil` takes them out of theirs, as
  /// one step to undo; answers the fields as they are now, in the order
  /// given. Throws `permission-denied` without `doc.forms.modify` or for a
  /// group the session may not put a field in, `not-found` for a field the
  /// form doesn't have.
  @discardableResult
  public func moveToGroup(_ fields: [FormFieldRef], groupID: String?) async throws(PDFError) -> [FormField] {
    try await bridgedCancellable { token in
      try await handle.moveToGroup(fields: fields, groupId: groupID, cancel: token)
    }
  }

  /// Every field with a selected widget in design mode, in the selection's
  /// order, each once.
  public func selectedFields() async throws(PDFError) -> [FormField] {
    try await bridged { try await handle.selectedFields() }
  }

  /// Where UI attaches to one box of a field; `nil` for a box that isn't
  /// there or shows nowhere.
  public func widgetAnchor(_ widget: AnnotationRef) async throws(PDFError) -> FormWidgetAnchor? {
    try await bridged { try await handle.widgetAnchor(widget: widget) }
  }

  /// Whether the cursor is in this box.
  public func isWidgetFocused(_ widget: AnnotationRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isWidgetFocused(widget: widget) }
  }

  /// Whether the session has `doc.forms.read`. Without it the form is
  /// never read, and its status is `.forbidden`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canRead() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canRead() }
  }

  /// Whether the session's permissions let it fill in this field, by who
  /// the field is for: `doc.forms.fill`, or the right to fill the field's
  /// group. The `fillable` setting doesn't change the answer.
  ///
  /// - Parameter ref: The field to ask about.
  /// - Returns: `false` for a missing field or one locked by a signature.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canFill(_ ref: FormFieldRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canFill(fieldRef: ref) }
  }

  /// Whether the session has `doc.forms.modify`, which creating, changing
  /// and deleting fields needs. Moving or restyling a widget also requires
  /// annotation update permission for that widget, which this doesn't check.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canDesign() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canDesign() }
  }

  /// Confirmed changes. Finishes when the document closes (at once if it
  /// already has) or the viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<FormEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }

  /// The submits of this document's form, by a button, an action or a script.
  /// Finishes when the document closes (at once if it already has) or the
  /// viewer is destroyed. Each read is a new subscription.
  ///
  /// The viewer sends nothing: the values are yours to send. The `submitForm`
  /// row of the actions policy decides which submits arrive.
  ///
  /// > Important: With a listener alone, the Submit node ends `.executed`
  /// > without a `noSubmitSink` diagnostic even if you send nothing. If you
  /// > also set an ``ActionSubmitHandler``, the stream gets the values first.
  /// > If the handler throws, the node ends `.failed`. Send from only one.
  public var submissions: AsyncStream<FormSubmission> {
    viewer.registry.stream { handle.subscribeSubmits(listener: $0) }
  }
}

extension EventRelay: FormSubmitListener where Event == FormSubmission {
  func onSubmitted(submission: FormSubmission) {
    continuation.yield(submission)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension EventRelay: FormEventListener where Event == FormEvent {
  func onEvent(event: FormEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The form capability for an open document.
  ///
  /// The form plugin needs the interaction plugin:
  /// `ViewerConfig(interaction: true, form: FormConfig())`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer
  ///   alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the form plugin, ``PDFError/Code/notFound`` for a
  ///   document the viewer doesn't hold, ``PDFError/Code/notReady`` when
  ///   it hasn't finished opening, or ``PDFError/Code/instanceClosed``
  ///   after the viewer shuts down.
  public func form(for document: DocumentInfo) async throws(PDFError) -> FormCapability {
    let handle = try await bridged { try await host.form(documentId: document.id) }
    return FormCapability(handle: handle, viewer: self)
  }
}
