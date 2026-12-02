public import EmbedPDFBindings
public import Foundation

// `AnnotationRef`, `PdfLinkTarget` and `PdfDestination` are declared in
// Link.swift.
//
// The plugin speaks the engine's records: a record carries its ref, page,
// subtype, rect, text members and authority typed, and the rest as JSON
// (`AnnotationRecord.fieldsJson`). Reads hand it out as `AnnotationInfo`,
// which types the timestamps, the subtype and the common subtypes' members
// (AnnotationInfo.swift). Create fields, patches, tool defaults and
// selection values are the engine's field bags, passed as JSON objects;
// drafts and patches also come typed (AnnotationDraft.swift).
/// Where a polygon or polyline being drawn sits, for a Finish button: its
/// `page`, the `bounds` of its points in page space, how many points it has
/// (`pointCount`) and needs (`minPoints`: 3 for a polygon, 2 for a
/// polyline), and `canFinish`. `closed` is `true` for a polygon.
public typealias CreationDraftAnchor = EmbedPDFBindings.CreationDraftAnchor
/// An annotation as the engine reads it, untyped: its ref, page, subtype,
/// `rect`, text members, permissions, and the whole record as
/// `fieldsJson`. ``AnnotationInfo`` wraps one with typed members; its
/// `record` gives this back.
public typealias AnnotationRecord = EmbedPDFBindings.AnnotationRecord
/// The polygon or polyline being drawn: its `page`, and the draft as the
/// plugin holds it in `draftJson`.
public typealias AnnotationCreationDraft = EmbedPDFBindings.AnnotationCreationDraft
/// One control in a style panel, for a tool or the selection: the field
/// `key` it edits, the kind of `control`, its `label` and the `labelKey`
/// to translate it with. The range or options it offers are in
/// `propertyJson`.
public typealias AnnotationProperty = EmbedPDFBindings.AnnotationProperty
/// The pre-rename name of `AnnotationRecord`, kept until a future release. It
/// collides with MapKit's SwiftUI `Annotation` (iOS 17) in any file that
/// imports EmbedPDF, SwiftUI and MapKit.
@available(*, deprecated, renamed: "AnnotationRecord", message: "Annotation is removed in a future release.")
public typealias Annotation = AnnotationRecord
/// Which annotations `AnnotationCapability.list(_:)` returns: those on
/// `pages`, of `subtype` (the wire string, such as `"ink"`), or both. A
/// `nil` member doesn't filter.
public typealias AnnotationFilter = EmbedPDFBindings.AnnotationFilter
/// What a change to several annotations did, one by one: the refs it
/// `applied` and the ones that `failed`, each with its error. A failure of
/// one doesn't stop the others.
public typealias AnnotationBatchResult = EmbedPDFBindings.AnnotationBatchResult
/// One annotation a batch couldn't change, and the error the engine gave
/// for it.
public typealias AnnotationBatchFailure = EmbedPDFBindings.AnnotationBatchFailure
/// What `AnnotationCapability.import(_:optionsJSON:)` made: the copied
/// `annotations`, a `refMap` from each bundle ref to its copy's ref, and
/// what the engine left out, and why, as JSON in `droppedJson`.
public typealias AnnotationImportResult = EmbedPDFBindings.AnnotationImportResult
/// One entry of an import's ref map: the annotation in the bundle (`from`)
/// and the copy it became (`to`).
public typealias AnnotationRefMapping = EmbedPDFBindings.AnnotationRefMapping
/// How `AnnotationCapability.duplicate(_:options:)` copies: the `page` the
/// copies go on (`nil` keeps each on its original's page), an `offset` in
/// page points (`x` right, `y` down), and whether to `select` them.
public typealias AnnotationDuplicateOptions = EmbedPDFBindings.AnnotationDuplicateOptions
/// What a duplicate made: the copied `annotations`, in the order their
/// originals were named, and what it left out, and why, as JSON in
/// `droppedJson`.
public typealias AnnotationDuplicateResult = EmbedPDFBindings.AnnotationDuplicateResult
/// What `AnnotationCapability.stageRemeasure(on:to:)` did on a `page`: the
/// measurements it `updated`, the ones it `skipped` and why, and the ones
/// that `failed`. `error` is set, and nothing changed, when the
/// annotations hadn't loaded yet.
public typealias AnnotationRemeasureReport = EmbedPDFBindings.AnnotationRemeasureReport
/// A measurement a re-measure left as it was, with the reason.
public typealias AnnotationRemeasureSkip = EmbedPDFBindings.AnnotationRemeasureSkip
/// Why a re-measure left a measurement alone: `.noAuthority` (the session
/// may not change it), `.locked`, `.foreignMeasure` (its scale isn't a
/// rectilinear one), or `.unavailable` (it has no readout at the new
/// scale).
public typealias AnnotationRemeasureSkipReason = EmbedPDFBindings.AnnotationRemeasureSkipReason
/// What ``AnnotationCapability/events`` delivers.
///
/// `.created`, `.updated` and `.deleted` are confirmed changes, whoever
/// made them, and `.reordered` a page's new drawing order. `.resynced`
/// means the annotations were read again, on every page or on some.
/// `.selectionChanged`, `.draftChanged`, `.editingChanged` and
/// `.hoverChanged` follow the editing state, and `.threadChanged` a comment
/// thread. `.writeFailed` is a change the user made that the engine
/// refused; it's already gone from the view when this arrives.
public typealias AnnotationEvent = EmbedPDFBindings.AnnotationEvent
/// A created or updated annotation, as the engine confirmed it. Its
/// `annotationInfo` is the record typed.
public typealias AnnotationChangedEvent = EmbedPDFBindings.AnnotationChangedEvent
/// A confirmed delete: every annotation that went with it (replies, a
/// popup), the deleted annotation first, and their `page`.
public typealias AnnotationDeletedEvent = EmbedPDFBindings.AnnotationDeletedEvent
/// The pages a `.resynced` event read again: `.all`, or
/// `.pages(pages:)`.
public typealias AnnotationResyncedPages = EmbedPDFBindings.AnnotationResyncedPages
/// What changed in a comment thread: a `.reply`, its `.text`, its review
/// `.status`, its `.marked` state, or a member `.deleted`.
public typealias AnnotationThreadChange = EmbedPDFBindings.AnnotationThreadChange
/// What a style panel shows: the `properties` it can edit, their current
/// values as an engine field bag in `valuesJson`, and the keys whose
/// values differ across the selection in `mixed`. For a tool, `mixed` is
/// always empty.
public typealias AnnotationSelectionProps = EmbedPDFBindings.AnnotationSelectionProps
/// A text style that `AnnotationSelectionCapability.toggle(_:)` turns on
/// or off: `.bold`, `.italic` or `.underline`.
public typealias AnnotationTextFormat = EmbedPDFBindings.AnnotationTextFormat
/// One authoring tool: its `id` (pass it to
/// `InteractionCapability.activateTool(_:)`), the `subtype` it creates,
/// the `preset` its defaults are stored under, its `cursor`, the behavior
/// tags it `enables` (`annotation-draw`, `text-select`, ...), and whether it
/// turns new annotations `upright` on a rotated page. `toolJson` has every
/// member.
public typealias AnnotationTool = EmbedPDFBindings.AnnotationTool
/// An image, or a one-page PDF, to stamp. The engine reads the format from
/// the bytes, so `mimeType` is only a hint. `name` and `subject` are
/// written to the stamp.
public typealias AnnotationStampSource = EmbedPDFBindings.AnnotationStampSource
/// Where a stamp lands: its `center` on `page`, in page space, and an
/// optional `rotation` in degrees clockwise.
public typealias AnnotationStampPlacement = EmbedPDFBindings.AnnotationStampPlacement
/// A file to attach: its `bytes`, the `name` the PDF stores (`/UF`), and
/// an optional `mimeType` and `description`.
public typealias AnnotationAttachmentFile = EmbedPDFBindings.AnnotationAttachmentFile
/// The end of a run of selected text, where a caret goes: the last
/// glyph's quad and the direction the text runs, as the selection plugin's
/// JSON in `anchorJson`.
public typealias AnnotationTextEndAnchor = EmbedPDFBindings.AnnotationTextEndAnchor
/// One page's text quads for a markup preview: the `page`, and the quads
/// as the engine's `Quad[]` JSON in `quadsJson`.
public typealias AnnotationPageQuads = EmbedPDFBindings.AnnotationPageQuads
/// One comment, a thread's root or a reply: its ref, `author`, `contents`
/// and `modifiedAt` (the engine's ISO 8601 text).
public typealias AnnotationComment = EmbedPDFBindings.AnnotationComment
/// A comment thread: its `root`, the `replies`, the latest review
/// `status` anyone set (`"Accepted"`, `"Rejected"`, ...), and the users
/// who marked it (`markedBy`).
public typealias AnnotationCommentThread = EmbedPDFBindings.AnnotationCommentThread
/// What this session may do to a comment: reply, edit its text, delete it,
/// set the thread's status, and delete the whole thread.
public typealias AnnotationCommentPermissions = EmbedPDFBindings.AnnotationCommentPermissions
/// A review status from `/StateModel Review`: `.accepted`, `.rejected`,
/// `.cancelled`, `.completed`, or `.none` (no decision).
public typealias AnnotationThreadStatus = EmbedPDFBindings.AnnotationThreadStatus
/// What deleting a thread did. It's all or nothing: either every member is
/// in `deleted`, or `deleted` is empty and `failed` says what blocked it.
public typealias AnnotationThreadDeleteResult = EmbedPDFBindings.AnnotationThreadDeleteResult
/// A thread member that kept its thread from being deleted, and why.
public typealias AnnotationThreadDeleteFailure = EmbedPDFBindings.AnnotationThreadDeleteFailure
/// What a placing tool asks the file picker for: the `toolId` and
/// `subtype`, an optional MIME filter in `accept`
/// (`image/png,image/jpeg,application/pdf`), and the `page` and `point`
/// the file goes to.
public typealias AnnotationFilePromptRequest = EmbedPDFBindings.AnnotationFilePromptRequest
/// The file a picker returns: its `bytes`, and an optional `name` and
/// `mimeType`.
public typealias AnnotationPickedFile = EmbedPDFBindings.AnnotationPickedFile
/// Your file picker, which a stamp or attachment tool asks for its file.
///
/// Install one with `AnnotationCapability.setFilePicker(_:)`. The viewer
/// calls `pick(request:)` on a thread of its own and waits for the answer,
/// so hop to the main actor to show UI. Return `nil` when the user cancels:
/// the tool then places nothing.
public typealias AnnotationFilePicker = EmbedPDFBindings.AnnotationFilePicker

/// A document's annotations. Get one with `PDFViewer.annotations(for:)`;
/// the viewer needs `ViewerConfig(interaction: true, annotation: "")`
/// (the settings JSON over the defaults; `""` for the defaults). It keeps the viewer alive. After its document
/// closes, every call throws `instance-closed`.
///
/// Pointer editing goes through the interaction hub: forward samples with
/// `InteractionCapability.dispatchPointer` and the plugin's own handlers
/// draw, select and move annotations under the active tool.
public struct AnnotationCapability: Sendable {
  /// Current annotation settings, including the open per-tool engine field bags.
  public func settings() async throws(PDFError) -> String {
    try await bridged { try await handle.settings() }
  }

  /// Merge a settings JSON object using the shared Rust settings store.
  public func updateSettings(_ changesJSON: String) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(changesJson: changesJSON) }
  }

  /// Puts the settings back to what the `ViewerConfig` registered over the
  /// defaults. Tools registered at runtime stay. The settings are shared, so
  /// this reaches every open document.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: AnnotationHandle
  package let viewer: PDFViewer

  // Each sub-capability keeps the viewer alive, as this one does, so one
  // held on its own still answers. Nothing the viewer owns holds a
  // capability, so this makes no cycle; a handler the kernel keeps (a file
  // picker) that captures one does, as it would capturing this one.

  /// Select, group, rotate and restyle the selected annotations.
  public var selection: AnnotationSelectionCapability {
    AnnotationSelectionCapability(handle: handle.selection(), viewer: viewer)
  }

  /// The authoring tools, their defaults and the snap settings.
  public var tools: AnnotationToolsCapability {
    AnnotationToolsCapability(handle: handle.tools(), viewer: viewer)
  }

  /// Creation drafts, text editing, markup from text, stamps and placement.
  public var drafts: AnnotationDraftsCapability {
    AnnotationDraftsCapability(handle: handle.drafts(), viewer: viewer)
  }

  /// Comment threads and the links attached to annotations.
  public var threads: AnnotationThreadsCapability {
    AnnotationThreadsCapability(handle: handle.threads(), viewer: viewer)
  }

  /// One annotation, as the plugin holds it now.
  ///
  /// It reads what the view shows, including a change still on its way to
  /// the engine (see ``isPending(_:)``); it doesn't ask the engine.
  ///
  /// - Returns: The annotation, or `nil` when the document has none with
  ///   that ref.
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func get(_ ref: AnnotationRef) async throws(PDFError) -> AnnotationInfo? {
    try await record(ref).map(AnnotationInfo.init)
  }

  /// The document's annotations, in drawing order: on each page, the one
  /// painted first (at the bottom) comes first.
  ///
  /// A form widget the annotation plugin edits for the form plugin isn't
  /// listed.
  ///
  /// - Parameter filter: Which pages and subtype to list; `nil` lists every
  ///   annotation.
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func list(_ filter: AnnotationFilter? = nil) async throws(PDFError) -> [AnnotationInfo] {
    try await records(filter).map(AnnotationInfo.init)
  }

  /// The selected annotations. Empty when nothing is selected.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func selected() async throws(PDFError) -> [AnnotationInfo] {
    try await selectedRecords().map(AnnotationInfo.init)
  }

  /// The `AnnotationRecord` form of `get(_:)`. Read the ``AnnotationInfo``
  /// overload, whose `record` is this value.
  @available(*, deprecated, message: "Read the AnnotationInfo overload; its generated property is this record.")
  @_disfavoredOverload
  public func get(_ ref: AnnotationRef) async throws(PDFError) -> AnnotationRecord? {
    try await record(ref)
  }

  /// The `AnnotationRecord` form of `list(_:)`. Read the ``AnnotationInfo``
  /// overload, whose `record` is each of these.
  @available(*, deprecated, message: "Read the AnnotationInfo overload; each one's generated property is its record.")
  @_disfavoredOverload
  public func list(_ filter: AnnotationFilter? = nil) async throws(PDFError) -> [AnnotationRecord] {
    try await records(filter)
  }

  /// The `AnnotationRecord` form of `selected()`. Read the
  /// ``AnnotationInfo`` overload, whose `record` is each of these.
  @available(*, deprecated, message: "Read the AnnotationInfo overload; each one's generated property is its record.")
  @_disfavoredOverload
  public func selected() async throws(PDFError) -> [AnnotationRecord] {
    try await selectedRecords()
  }

  private func record(_ ref: AnnotationRef) async throws(PDFError) -> AnnotationRecord? {
    try await bridged { try await handle.get(annotationRef: ref) }
  }

  private func records(_ filter: AnnotationFilter?) async throws(PDFError) -> [AnnotationRecord] {
    try await bridged { try await handle.list(filter: filter) }
  }

  private func selectedRecords() async throws(PDFError) -> [AnnotationRecord] {
    try await bridged { try await handle.selected() }
  }

  /// A self-contained annotation bundle, including resource bytes encoded as `$bytes`.
  /// Omitting both filters selects all. Supplied pages and refs contribute their union;
  /// an empty list contributes no members and does not override the other filter.
  public func export(refs: [AnnotationRef]? = nil, pages: [PageRef]? = nil) async throws(PDFError) -> String {
    try await bridgedCancellable { token in try await handle.export(refs: refs, pages: pages, cancel: token) }
  }

  /// Copy a bundle using the engine's AnnotationImportOptions JSON vocabulary.
  public func `import`(_ bundleJSON: String, optionsJSON: String = "{}") async throws(PDFError) -> AnnotationImportResult {
    try await bridgedCancellable { token in try await handle.import(bundleJson: bundleJSON, optionsJson: optionsJSON, cancel: token) }
  }

  /// Copy `refs` as one change, one step to undo. A copy carries its
  /// original's fields, drawing, file and link under its own ref and name;
  /// the result lists the copies in the order their originals were named.
  /// `options` puts the copies on another page, moves them by an offset in
  /// page points (`x` right, `y` down), or selects them.
  ///
  /// An empty list copies nothing. Throws `permission-denied` when the
  /// session may not create annotations, even for an empty list, `not-found`
  /// for an annotation or page the document doesn't have, and
  /// `invalid-input` for an offset that is not finite or another plugin's
  /// record (a form field's box). Cancelling the task throws
  /// `operation-cancelled`. A cancel that comes after the engine took the
  /// change still throws, but the copies stay in the document: read the
  /// annotations again, or undo.
  public func duplicate(
    _ refs: [AnnotationRef], options: AnnotationDuplicateOptions = AnnotationDuplicateOptions()
  ) async throws(PDFError) -> AnnotationDuplicateResult {
    try await bridgedCancellable { token in
      try await handle.duplicate(refs: refs, options: options, cancel: token)
    }
  }

  /// Whether a person may copy `refs`: the session may create annotations,
  /// and each one is here, unlocked and copyable. `false` for an empty list.
  /// `duplicate(_:options:)` copies a locked annotation all the same.
  public func canDuplicate(_ refs: [AnnotationRef]) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canDuplicate(refs: refs) }
  }

  /// Whether people move this annotation. `false` for one that sits on
  /// text, as a highlight does, and for one the document doesn't have.
  public func isMovable(_ ref: AnnotationRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isMovable(annotationRef: ref) }
  }

  /// Returns once the annotations have loaded (a failed load retried) and
  /// every pending load has settled: the point from which
  /// `stageRemeasure(on:to:)` can update a page.
  public func whenRemeasurable() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.whenRemeasurable(cancel: token) }
  }

  /// Update every measurement on `page` to `scale`, at once. The report
  /// names the measurements it updated, the ones it skipped and why, and
  /// the ones that failed.
  ///
  /// Before the annotations load it updates nothing and answers a report
  /// with `error` set, so `await whenRemeasurable()` first. `scale` is
  /// encoded as a draft's `measure` is, and one holding a number JSON can't
  /// (NaN or an infinity) throws `invalid-input` before the engine sees it.
  /// The engine doesn't check the scale's members: one its readout can't
  /// use skips each measurement as `unavailable`.
  public func stageRemeasure(on page: PageRef, to scale: PdfMeasurement)
    async throws(PDFError) -> AnnotationRemeasureReport
  {
    let scaleJSON = try AnnotationFieldBag.json(of: WireMeasurement(scale))
    return try await bridged { try await handle.stageRemeasure(page: page, scaleJson: scaleJSON) }
  }

  /// The topmost annotation under a page-space point (`getAt`).
  public func hitTest(at point: Point, on page: PageRef) async throws(PDFError) -> AnnotationInfo? {
    try await hitRecord(at: point, on: page).map(AnnotationInfo.init)
  }

  /// The `AnnotationRecord` form of `hitTest(at:on:)`. Read the
  /// ``AnnotationInfo`` overload, whose `record` is this value.
  @available(*, deprecated, message: "Read the AnnotationInfo overload; its generated property is this record.")
  @_disfavoredOverload
  public func hitTest(at point: Point, on page: PageRef) async throws(PDFError) -> AnnotationRecord? {
    try await hitRecord(at: point, on: page)
  }

  private func hitRecord(at point: Point, on page: PageRef) async throws(PDFError) -> AnnotationRecord? {
    try await bridged { try await handle.hitTestAt(page: page, point: point) }
  }

  /// Whether a change of this annotation is still on its way to the engine.
  public func isPending(_ ref: AnnotationRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isPending(annotationRef: ref) }
  }

  /// The records mirror's status, as metadata, form and signature report
  /// it.
  public func status() async throws(PDFError) -> ResourceStatus {
    try await bridged { try await handle.status() }
  }

  /// Re-read every annotation from the engine and wait for it.
  public func refresh() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.refresh(cancel: token) }
  }

  /// Every load and page re-read in flight has settled.
  public func whenSynced() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.whenSynced(cancel: token) }
  }

  /// Resolves with the created annotation's ref once the engine confirmed
  /// it. `draft` is one of the typed drafts: `InkAnnotationDraft`,
  /// `HighlightAnnotationDraft`, `UnderlineAnnotationDraft`,
  /// `StrikeoutAnnotationDraft`, `SquigglyAnnotationDraft`,
  /// `NoteAnnotationDraft`, `FreeTextAnnotationDraft`,
  /// `SquareAnnotationDraft`, `CircleAnnotationDraft`,
  /// `LineAnnotationDraft`, `PolylineAnnotationDraft`,
  /// `PolygonAnnotationDraft`, `CaretAnnotationDraft`,
  /// `LinkAnnotationDraft` or `RedactionAnnotationDraft`. `tool` picks the
  /// tool whose defaults it starts from; `select` selects it afterwards.
  /// Throws `invalid-input` for a value the engine refuses, naming the
  /// field.
  public func create(
    _ draft: some AnnotationDraft, on page: PageRef, tool: ToolID? = nil, select: Bool = false
  ) async throws(PDFError) -> AnnotationRef {
    try await create(try draft.json(), on: page, tool: tool, engineSelect: select)
  }

  /// Resolves with the created annotation's ref once the engine confirmed
  /// it. `fieldsJSON` is the engine's field bag for the subtype
  /// (`{"subtype": "square", "box": …}`): the way to create a subtype, or
  /// set a field, the typed drafts (`create(_:on:tool:select:)` with an
  /// `AnnotationDraft`) don't cover. `tool` picks the tool whose
  /// defaults it starts from; `select` selects it afterwards, and leaving it
  /// out is `false`, as in the engine (`AnnotationHandle::create` in
  /// `crates/plugins/annotation/src/ffi/handle.rs`).
  public func create(
    _ fieldsJSON: String, on page: PageRef, tool: ToolID? = nil, select: Bool = false
  ) async throws(PDFError) -> AnnotationRef {
    try await create(fieldsJSON, on: page, tool: tool, engineSelect: select)
  }

  /// `nil` is `false`.
  @available(*, deprecated, message: "Pass a Bool: leave select out for nil, which is false.")
  public func create(
    _ fieldsJSON: String, on page: PageRef, tool: ToolID? = nil, select: Bool?
  ) async throws(PDFError) -> AnnotationRef {
    try await create(fieldsJSON, on: page, tool: tool, engineSelect: select)
  }

  /// `create(_:on:tool:select:)` with the tool named by its string ID.
  /// Pass a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func create(
    _ fieldsJSON: String, on page: PageRef, tool: String?, select: Bool = false
  ) async throws(PDFError) -> AnnotationRef {
    try await create(fieldsJSON, on: page, tool: tool.map(ToolID.init(rawValue:)), engineSelect: select)
  }

  /// `create(_:on:tool:select:)` with a string tool ID and an optional
  /// `select`, where `nil` is `false`. Pass a ``ToolID`` and a `Bool`
  /// instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func create(
    _ fieldsJSON: String, on page: PageRef, tool: String?, select: Bool?
  ) async throws(PDFError) -> AnnotationRef {
    try await create(fieldsJSON, on: page, tool: tool.map(ToolID.init(rawValue:)), engineSelect: select)
  }

  private func create(
    _ fieldsJSON: String, on page: PageRef, tool: ToolID?, engineSelect: Bool?
  ) async throws(PDFError) -> AnnotationRef {
    try await bridgedCancellable { token in
      try await handle.create(
        page: page, fieldsJson: fieldsJSON, tool: tool?.rawValue, select: engineSelect, cancel: token)
    }
  }

  /// Change an annotation with the typed patch for its subtype:
  /// `InkAnnotationPatch`, `HighlightAnnotationPatch`,
  /// `UnderlineAnnotationPatch`, `StrikeoutAnnotationPatch`,
  /// `SquigglyAnnotationPatch`, `NoteAnnotationPatch`,
  /// `FreeTextAnnotationPatch`, `SquareAnnotationPatch`,
  /// `CircleAnnotationPatch`, `LineAnnotationPatch`,
  /// `PolylineAnnotationPatch`, `PolygonAnnotationPatch`,
  /// `CaretAnnotationPatch`, `LinkAnnotationPatch`,
  /// `RedactionAnnotationPatch`, `StampAnnotationPatch` or
  /// `FileAttachmentAnnotationPatch`. Members the patch leaves `nil` keep
  /// their values. Throws `invalid-input` for a value the engine refuses,
  /// including a patch of another subtype's fields.
  public func update(_ ref: AnnotationRef, _ patch: some AnnotationPatch) async throws(PDFError) {
    try await update(ref, try patch.json())
  }

  /// `patchJSON` is the engine's field bag: the way to change a subtype, or
  /// a field, the typed patches (`update(_:_:)` with an `AnnotationPatch`)
  /// don't cover.
  public func update(_ ref: AnnotationRef, _ patchJSON: String) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.update(annotationRef: ref, patchJson: patchJSON, cancel: token)
    }
  }

  /// Deletes an annotation with everything that goes with it: its replies
  /// and theirs, grouped parts, review statuses and popups. The delete shows
  /// at once, and the call returns when the engine has taken it.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when the document has no such
  ///   annotation, ``PDFError/Code/invalidInput`` for a form widget the
  ///   form plugin lends (delete it there), or the engine's refusal, such as
  ///   ``PDFError/Code/permissionDenied`` when the document's permissions or
  ///   the session's scope don't allow it. Cancelling the task throws
  ///   ``PDFError/Code/operationCancelled``; a cancel after the engine took
  ///   the delete still throws, but the annotation is gone.
  public func delete(_ ref: AnnotationRef) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.delete(annotationRef: ref, cancel: token)
    }
  }

  /// Move `refs` together, in the order given, to `position` among their
  /// page's annotations. The annotations and the neighbour a position names
  /// must be on one page (`invalid-input` otherwise), and the neighbour must
  /// exist (`not-found`).
  public func reorder(_ refs: [AnnotationRef], to position: AnnotationPosition) async throws(PDFError) {
    try await reorder(refs, positionJSON: position.json)
  }

  /// `positionJSON` is the engine's `AnnotationPosition` JSON, as
  /// ``AnnotationPosition/json`` spells it.
  @available(*, deprecated, message: "Pass an AnnotationPosition: .end for \"end\", .before(annotation:) for {\"before\": ref}.")
  public func reorder(_ refs: [AnnotationRef], to positionJSON: String) async throws(PDFError) {
    try await reorder(refs, positionJSON: positionJSON)
  }

  private func reorder(_ refs: [AnnotationRef], positionJSON: String) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.reorder(refs: refs, positionJson: positionJSON, cancel: token)
    }
  }

  /// Whether the session may see annotations: the `doc.annotate.read`
  /// permission.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func canRead() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canRead() }
  }

  /// Whether the session may create annotations, as a create asks it.
  /// Replies and review statuses need it too.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func canCreate() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canCreate() }
  }

  /// Whether a person may move, resize or restyle the annotation now:
  /// ``AnnotationInfo/canUpdate``, asked fresh. `false` for an annotation
  /// the document doesn't have.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func canUpdate(_ ref: AnnotationRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canUpdate(annotationRef: ref) }
  }

  /// Whether ``delete(_:)`` would go through now:
  /// ``AnnotationInfo/canDelete``, asked fresh. `false` for an annotation
  /// the document doesn't have.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func canDelete(_ ref: AnnotationRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canDelete(annotationRef: ref) }
  }

  /// Install the file picker a placing tool (a stamp, an attachment) asks
  /// for its file. `nil` removes it; without one, such a tool declines the
  /// click. A file picked after the user switched tools is dropped.
  public func setFilePicker(_ picker: (any AnnotationFilePicker)?) async throws(PDFError) {
    try await bridged { try await handle.setFilePicker(picker: picker) }
  }

  /// Confirmed changes, whoever made them, and selection, draft, editing
  /// and comment-thread changes. Finishes when the document closes (at
  /// once if it already has) or the viewer is destroyed. A `.created` or
  /// `.updated` event's `annotationInfo` is its annotation as an
  /// `AnnotationInfo`. Each read is a new subscription.
  public var events: AsyncStream<AnnotationEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

/// The annotation selection of one document: what's selected, and changes
/// to all of it at once. Get it from ``AnnotationCapability/selection``.
///
/// Selecting changes no document content, so the select calls return at
/// once. The calls that change the selected annotations wait for the
/// engine, and those that report per annotation answer an
/// ``AnnotationBatchResult`` rather than throw for one that failed. Every
/// call throws ``PDFError/Code/instanceClosed`` once the document has
/// closed.
public struct AnnotationSelectionCapability: Sendable {
  let handle: AnnotationSelectionHandle
  let viewer: PDFViewer

  /// Selects `refs`.
  ///
  /// - Parameters:
  ///   - refs: The annotations to select. An empty list with `adding` left
  ///     `false` clears the selection.
  ///   - adding: `true` adds `refs` to the selection; `false` replaces it.
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func select(_ refs: [AnnotationRef], adding: Bool = false) async throws(PDFError) {
    try await bridged { try await handle.select(refs: refs, add: adding) }
  }

  /// Every annotation, or every one on `page`.
  public func selectAll(on page: PageRef? = nil) async throws(PDFError) {
    try await bridged { try await handle.selectAll(page: page) }
  }

  /// Replaces the selection with every annotation whose drawing `rect`
  /// touches on `page`, as a marquee drag selects. A group is selected
  /// whole when any member is touched.
  ///
  /// - Parameters:
  ///   - rect: The box, in page space (points from the top-left, y down).
  ///   - page: The page to select on.
  /// - Throws: ``PDFError/Code/notFound`` when the document has no such
  ///   page, or ``PDFError/Code/instanceClosed`` once it has closed.
  public func select(in rect: Rect, on page: PageRef) async throws(PDFError) {
    try await bridged { try await handle.selectInRect(page: page, rect: rect) }
  }

  /// Selects nothing.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func clear() async throws(PDFError) {
    try await bridged { try await handle.clear() }
  }

  /// The refs of the selected annotations; empty when nothing is selected.
  /// `AnnotationCapability.selected()` gives the annotations themselves.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func refs() async throws(PDFError) -> [AnnotationRef] {
    try await bridged { try await handle.refs() }
  }

  /// What a style panel for the selection shows: the properties the
  /// selected annotations can edit, their shared values, and which ones
  /// differ between them.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func props() async throws(PDFError) -> AnnotationSelectionProps {
    try await bridged { try await handle.props() }
  }

  /// `patchJSON` is the engine's field bag; each member takes the fields
  /// its kind has.
  public func update(_ patchJSON: String) async throws(PDFError) -> AnnotationBatchResult {
    try await bridgedCancellable { token in try await handle.update(patchJson: patchJSON, cancel: token) }
  }

  /// Change every selected annotation with a typed patch. Each member
  /// takes the fields its kind has, as with the JSON form.
  public func update(_ patch: some AnnotationPatch) async throws(PDFError) -> AnnotationBatchResult {
    try await update(try patch.json())
  }

  /// Deletes every selected annotation, each with what goes with it, as
  /// `AnnotationCapability.delete(_:)` does.
  ///
  /// - Returns: The refs that were selected, split into those deleted and
  ///   those that failed, with each failure's error.
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` once the document has
  ///   closed. A refused delete is a failure in the result, not a throw.
  public func delete() async throws(PDFError) -> AnnotationBatchResult {
    try await bridgedCancellable { token in try await handle.delete(cancel: token) }
  }

  /// Set or clear links using the core's selection edit and per-annotation authority.
  public func updateLink(_ target: PdfLinkTarget?) async throws(PDFError) -> AnnotationBatchResult {
    try await bridgedCancellable { token in try await handle.updateLink(target: target, cancel: token) }
  }

  /// Turns the selected annotations by `degrees`, clockwise.
  ///
  /// One annotation turns about its own middle; several turn together
  /// about the middle of the box around them. An annotation that can't
  /// turn by that angle is left as it is: a form widget turns only by
  /// quarter turns, and one that's locked or read-only doesn't turn. What
  /// turned is then moved the least that keeps it on its page.
  ///
  /// - Throws: The engine's refusal of the change, such as
  ///   ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func rotate(by degrees: Double) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.rotateBy(degrees: degrees, cancel: token) }
  }

  /// Turns the selected annotations upright again, kept on their pages as
  /// ``rotate(by:)`` keeps them. An annotation whose kind doesn't turn keeps
  /// its turn.
  ///
  /// - Throws: The engine's refusal of the change, such as
  ///   ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func resetRotation() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.resetRotation(cancel: token) }
  }

  /// Turns a text style on or off for the selected free text annotations.
  /// Other selected kinds are left as they are.
  ///
  /// The style turns on unless every selected annotation already has it.
  /// While text is being edited it applies to the selected range, or, at a
  /// bare caret, to what's typed next.
  ///
  /// - Throws: The engine's refusal of the change;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func toggle(_ format: AnnotationTextFormat) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.toggleTextFormat(format: format, cancel: token)
    }
  }

  /// Groups the selected annotations, so they select and move as one.
  ///
  /// The first in drawing order becomes the group's primary, and every
  /// other one is written as a member: a reply of type
  /// ``AnnotationReplyType/group`` to it. It does nothing when fewer than
  /// two are selected, when they're on different pages, or when one is a
  /// form widget the form plugin lends.
  ///
  /// - Throws: The engine's refusal of the change, such as
  ///   ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func group() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.group(cancel: token) }
  }

  /// Breaks up the groups the selection touches: each member's group link
  /// is removed, so every annotation stands alone again.
  ///
  /// - Throws: The engine's refusal of the change, such as
  ///   ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func ungroup() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.ungroup(cancel: token) }
  }

  /// Whether ``group()`` would make a group: at least two annotations are
  /// selected, all on one page, none of them a lent form widget, the
  /// session may update each, and they aren't already exactly one group.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func canGroup() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canGroup() }
  }

  /// Whether ``ungroup()`` has something to do: the selection touches a
  /// group, and the session may update every member it would change.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func canUngroup() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canUngroup() }
  }

  /// Copy the selection beside it and select the copies, as one step to
  /// undo. `offset` is in page points (`x` right, `y` down); `nil` is 10
  /// points right and down, or left or up where that keeps a copy on the
  /// page. Nothing selected returns no copies, but a session that may not
  /// create annotations gets `permission-denied` even then. Cancelling the
  /// task throws `operation-cancelled`. A cancel that comes after the engine
  /// took the change still throws, but the copies stay in the document:
  /// read the annotations again, or undo.
  public func duplicate(offset: Point? = nil) async throws(PDFError) -> AnnotationDuplicateResult {
    try await bridgedCancellable { token in try await handle.duplicate(offset: offset, cancel: token) }
  }

  /// Whether a person may copy the selection: something is selected, the
  /// session may create annotations, and nothing selected is locked.
  /// `duplicate(offset:)` copies a locked annotation all the same.
  public func canDuplicate() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canDuplicate() }
  }
}

/// The annotation authoring tools: what each one creates, and the defaults
/// it creates with. Get it from ``AnnotationCapability/tools``.
///
/// A tool's defaults are stored under its `preset`, so tools that share a
/// preset share their defaults. Every call throws
/// ``PDFError/Code/instanceClosed`` once the document has closed.
public struct AnnotationToolsCapability: Sendable {
  let handle: AnnotationToolsHandle
  let viewer: PDFViewer

  /// Activate one through `InteractionCapability.activateTool(_:)`.
  public func tools() async throws(PDFError) -> [AnnotationTool] {
    try await bridged { try await handle.tools() }
  }

  /// One tool, or `nil` when no tool has that ID.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func tool(_ id: ToolID) async throws(PDFError) -> AnnotationTool? {
    try await bridged { try await handle.tool(id: id.rawValue) }
  }

  /// `tool(_:)` with the ID as a string. Pass a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func tool(_ id: String) async throws(PDFError) -> AnnotationTool? {
    try await tool(ToolID(rawValue: id))
  }

  /// The engine's field bag a new annotation from this tool starts with,
  /// as JSON.
  public func defaults(for toolID: ToolID) async throws(PDFError) -> String {
    try await bridged { try await handle.defaults(toolId: toolID.rawValue) }
  }

  /// `defaults(for:)` with the ID as a string. Pass a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func defaults(for toolID: String) async throws(PDFError) -> String {
    try await defaults(for: ToolID(rawValue: toolID))
  }

  /// The tool's defaults as the patch of its subtype (`InkAnnotationPatch`
  /// for `.ink`): what `updateDefaults(_:for:)` wrote, read back typed.
  ///
  /// A default the tool doesn't set is `nil`, and one set to nothing is
  /// `.null`: the engine leaves the first out of its JSON and writes `null`
  /// for the second. A default the patch has no member for is left unread;
  /// `defaults(for:)` has every one. `common.nm` is the name the defaults
  /// hold, which only the JSON overload can put there.
  ///
  /// Throws `invalid-input` when the defaults don't read as `type`: a
  /// member of the patch holds a value of another shape, as it can after
  /// the JSON overload stored one. Asking for another subtype's patch reads
  /// only the members the two subtypes share, and throws only when a shared
  /// key holds a value of another shape.
  public func defaults<P: AnnotationPatch>(for toolID: ToolID, as type: P.Type)
    async throws(PDFError) -> P
  {
    let json = try await defaults(for: toolID)
    // Performance: the engine writes the defaults as a JSON string and this
    // parses it again, with a new `JSONDecoder`, on every call; nothing is
    // kept between calls. It bites when a view reads a tool's defaults on
    // each body evaluation, as a style panel can. Such a caller keeps the
    // typed value and reads it again when the defaults change.
    do {
      return try JSONDecoder().decode(type, from: Data(json.utf8))
    } catch {
      throw PDFError(
        name: "DecodingError", code: .invalidInput,
        detail: "the defaults of \(toolID.rawValue) don't read as \(type): \(error)")
    }
  }

  /// Merge `changes` over the tool's defaults, which every annotation the
  /// tool creates starts from. Pass the patch of the tool's subtype
  /// (`InkAnnotationPatch` for `.ink`); a create keeps only the defaults
  /// its subtype declares, and drops the rest without a word.
  ///
  /// The patch's `common` is stored too. A `reply` or `groupID` set there
  /// is the default for an annotation created with this tool: it becomes a
  /// reply to that annotation or a member of that group unless its draft
  /// sets its own value. A create without `tool:` takes no defaults.
  public func updateDefaults(_ changes: some AnnotationPatch, for toolID: ToolID)
    async throws(PDFError)
  {
    try await updateDefaults(try changes.json(), for: toolID)
  }

  /// `changesJSON` is a field bag merged over the tool's defaults: the way
  /// to set a default the typed patches (`updateDefaults(_:for:)` with an
  /// `AnnotationPatch`) don't cover.
  public func updateDefaults(_ changesJSON: String, for toolID: ToolID) async throws(PDFError) {
    try await bridged { try await handle.updateDefaults(toolId: toolID.rawValue, changesJson: changesJSON) }
  }

  /// `updateDefaults(_:for:)` with a field bag and the ID as a string.
  /// Pass a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func updateDefaults(_ changesJSON: String, for toolID: String) async throws(PDFError) {
    try await updateDefaults(changesJSON, for: ToolID(rawValue: toolID))
  }

  /// What the tool's style panel shows.
  public func properties(for toolID: ToolID) async throws(PDFError) -> AnnotationSelectionProps {
    try await bridged { try await handle.properties(toolId: toolID.rawValue) }
  }

  /// `properties(for:)` with the ID as a string. Pass a ``ToolID``
  /// instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func properties(for toolID: String) async throws(PDFError) -> AnnotationSelectionProps {
    try await properties(for: ToolID(rawValue: toolID))
  }
}

/// Annotations in the making: shapes drawn click by click, free text being
/// typed, markup over text, stamps waiting to be placed, and the previews
/// a tool shows before it places anything. Get it from
/// ``AnnotationCapability/drafts``.
///
/// Most of these feed the plugin's own pointer handlers, so a view that
/// forwards pointer samples through `InteractionCapability.dispatchPointer`
/// rarely needs them; call them to drive the same gestures from your own
/// controls. Points are in page space (points from the top-left, y down).
/// Every call throws ``PDFError/Code/instanceClosed`` once the document has
/// closed.
public struct AnnotationDraftsCapability: Sendable {
  let handle: AnnotationDraftsHandle
  let viewer: PDFViewer

  /// The polygon or polyline being drawn.
  public func creationDraft() async throws(PDFError) -> AnnotationCreationDraft? {
    try await bridged { try await handle.creationDraft() }
  }

  /// Commit the polygon or polyline being drawn. `nil` when there was
  /// nothing to finish.
  public func finishCreationDraft() async throws(PDFError) -> AnnotationRef? {
    try await bridgedCancellable { token in try await handle.finishCreationDraft(cancel: token) }
  }

  /// Makes the ink drawing that waits for its next stroke an annotation
  /// now, instead of after the tool's pause. A stroke still being drawn is
  /// left alone, and with no drawing waiting this does nothing.
  ///
  /// It returns once the annotation is shown, before the engine confirms
  /// it; the confirmed annotation arrives as a `.created` event on
  /// ``AnnotationCapability/events``.
  ///
  /// - Throws: A `PDFError` when the plugin can't stage the annotation, or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func finishInkDraft() async throws(PDFError) {
    try await bridged { try await handle.finishInkDraft() }
  }

  /// A shape made click by click waits for its next click: a polygon or
  /// polyline corner, a callout knee or box, a distance line placement.
  /// That click is the shape's, also where it lands on an existing
  /// annotation.
  public func hasCreationAwaitingClick() async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasCreationAwaitingClick() }
  }

  /// Drop every gesture in progress: drafts, ghosts, placement previews.
  public func cancel() async throws(PDFError) {
    try await bridged { try await handle.cancel() }
  }

  /// Starts typing into an annotation's text, and selects it. An
  /// annotation whose text a person can't edit (locked contents, read-only,
  /// hidden) is left as it is.
  ///
  /// What's typed goes through ``draftContents(_:of:)`` and is saved at
  /// ``endTextEdit()``.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func beginTextEdit(_ ref: AnnotationRef) async throws(PDFError) {
    try await bridged { try await handle.beginTextEdit(annotationRef: ref) }
  }

  /// Start editing the free text under a page-space point. `scale`,
  /// `rotation` and `zoom` describe the view the point came from. `false`
  /// when no free text is there.
  public func beginTextEdit(
    at point: Point, on page: PageRef, scale: Double? = nil, rotation: Double? = nil,
    zoom: Double? = nil
  ) async throws(PDFError) -> Bool {
    try await bridged {
      try await handle.beginTextEditAt(
        page: page, point: point, scale: scale, rotation: rotation, zoom: zoom)
    }
  }

  /// Send what was typed and stop editing.
  public func endTextEdit() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.endTextEdit(cancel: token) }
  }

  /// The annotation being typed into, or `nil` when no text is being
  /// edited.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func editingRef() async throws(PDFError) -> AnnotationRef? {
    try await bridged { try await handle.editingRef() }
  }

  /// Keystroke-level text, sent once typing pauses or at `endTextEdit`.
  public func draftContents(_ text: String, of ref: AnnotationRef) async throws(PDFError) {
    try await bridged { try await handle.draftContents(annotationRef: ref, text: text) }
  }

  /// `range` is in UTF-16 code units, as `NSRange` is. `nil` clears it.
  /// A range below zero or past `UInt32.max` throws `invalid-input`.
  public func setTextSelection(_ range: Range<Int>?, in ref: AnnotationRef) async throws(PDFError)
  {
    var start: UInt32?
    var end: UInt32?
    if let range {
      guard let lower = UInt32(exactly: range.lowerBound), let upper = UInt32(exactly: range.upperBound)
      else {
        throw PDFError(
          name: "RangeError", code: .invalidInput,
          detail: "text selection \(range) is outside 0..<\(UInt32.max)")
      }
      (start, end) = (lower, upper)
    }
    try await bridged {
      try await handle.setTextSelection(annotationRef: ref, start: start, end: end)
    }
  }

  /// Highlight, underline, squiggly or strikeout over text quads
  /// (`quadsJSON`, the engine's `Quad[]`). `preset` picks a tool's defaults
  /// other than the subtype's own. The new annotation arrives on
  /// `AnnotationCapability.events`.
  public func createMarkup(
    _ subtype: AnnotationSubtype, quadsJSON: String, on page: PageRef, preset: ToolID? = nil
  ) async throws(PDFError) {
    try await bridged {
      try await handle.createMarkup(
        page: page, subtype: subtype.rawValue, quadsJson: quadsJSON, preset: preset?.rawValue)
    }
  }

  /// `createMarkup(_:quadsJSON:on:preset:)` with the subtype and preset
  /// as strings. Pass an ``AnnotationSubtype`` and a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass an AnnotationSubtype: .highlight for \"highlight\", or AnnotationSubtype(_:) for a string.")
  @_disfavoredOverload
  public func createMarkup(
    _ subtype: String, quadsJSON: String, on page: PageRef, preset: String? = nil
  ) async throws(PDFError) {
    try await createMarkup(
      AnnotationSubtype(rawValue: subtype), quadsJSON: quadsJSON, on: page,
      preset: preset.map(ToolID.init(rawValue:)))
  }

  /// An insert caret at the end of a run of text.
  public func createCaret(at anchor: AnnotationTextEndAnchor, on page: PageRef)
    async throws(PDFError)
  {
    try await bridged { try await handle.createCaret(page: page, anchor: anchor) }
  }

  /// A strikeout over `quads` paired with an insert caret at `anchor`.
  public func createReplaceText(
    quadsJSON: String, caretAt anchor: AnnotationTextEndAnchor, on page: PageRef,
    preset: ToolID? = nil
  ) async throws(PDFError) {
    try await bridged {
      try await handle.createReplaceText(
        page: page, quadsJson: quadsJSON, anchor: anchor, preset: preset?.rawValue)
    }
  }

  /// `createReplaceText(quadsJSON:caretAt:on:preset:)` with the preset as
  /// a string. Pass a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func createReplaceText(
    quadsJSON: String, caretAt anchor: AnnotationTextEndAnchor, on page: PageRef,
    preset: String?
  ) async throws(PDFError) {
    try await createReplaceText(
      quadsJSON: quadsJSON, caretAt: anchor, on: page, preset: preset.map(ToolID.init(rawValue:)))
  }

  /// Shows the markup a text selection would make, before anything is
  /// created: a highlight, underline, squiggly or strikeout over each
  /// page's quads, in the tool's style. A new call replaces the preview;
  /// ``clearMarkupPreview()`` removes it.
  ///
  /// - Parameters:
  ///   - subtype: The markup to preview.
  ///   - pages: The text quads, page by page.
  ///   - preset: A tool whose defaults style the preview, other than the
  ///     subtype's own; `nil` for the subtype's.
  /// - Throws: ``PDFError/Code/invalidInput`` when a page's `quadsJson`
  ///   isn't JSON, or ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func previewMarkup(
    _ subtype: AnnotationSubtype, pages: [AnnotationPageQuads], preset: ToolID? = nil
  ) async throws(PDFError) {
    try await bridged {
      try await handle.previewMarkup(subtype: subtype.rawValue, pages: pages, preset: preset?.rawValue)
    }
  }

  /// `previewMarkup(_:pages:preset:)` with the subtype and preset as
  /// strings. Pass an ``AnnotationSubtype`` and a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass an AnnotationSubtype: .highlight for \"highlight\", or AnnotationSubtype(_:) for a string.")
  @_disfavoredOverload
  public func previewMarkup(
    _ subtype: String, pages: [AnnotationPageQuads], preset: String? = nil
  ) async throws(PDFError) {
    try await previewMarkup(
      AnnotationSubtype(rawValue: subtype), pages: pages, preset: preset.map(ToolID.init(rawValue:)))
  }

  /// Removes the preview ``previewMarkup(_:pages:preset:)`` shows. Without
  /// one, nothing changes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func clearMarkupPreview() async throws(PDFError) {
    try await bridged { try await handle.clearMarkupPreview() }
  }

  /// Mark the current text selection (needs `ViewerConfig.selection`) with
  /// a markup tool, one annotation per page. Empty when nothing is
  /// selected. `clear` drops the text selection afterwards; leaving it out
  /// is `true`, as in the engine (`AnnotationDraftsHandle::create_from_selection`
  /// in `crates/plugins/annotation/src/ffi/drafts.rs`).
  public func createFromSelection(tool toolID: ToolID, clear: Bool = true)
    async throws(PDFError) -> [AnnotationRef]
  {
    try await createFromSelection(toolID, engineClear: clear)
  }

  /// `nil` is `true`.
  @available(*, deprecated, message: "Pass a Bool: leave clear out for nil, which is true.")
  public func createFromSelection(tool toolID: ToolID, clear: Bool?)
    async throws(PDFError) -> [AnnotationRef]
  {
    try await createFromSelection(toolID, engineClear: clear)
  }

  /// `createFromSelection(tool:clear:)` with the tool ID as a string. Pass
  /// a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func createFromSelection(tool toolID: String, clear: Bool = true)
    async throws(PDFError) -> [AnnotationRef]
  {
    try await createFromSelection(ToolID(rawValue: toolID), engineClear: clear)
  }

  /// `createFromSelection(tool:clear:)` with a string tool ID and an
  /// optional `clear`, where `nil` is `true`. Pass a ``ToolID`` and a
  /// `Bool` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func createFromSelection(tool toolID: String, clear: Bool?)
    async throws(PDFError) -> [AnnotationRef]
  {
    try await createFromSelection(ToolID(rawValue: toolID), engineClear: clear)
  }

  private func createFromSelection(_ toolID: ToolID, engineClear: Bool?)
    async throws(PDFError) -> [AnnotationRef]
  {
    try await bridgedCancellable { token in
      try await handle.createFromSelection(toolId: toolID.rawValue, clear: engineClear, cancel: token)
    }
  }

  /// Arm a stamp: the next click on a page places it.
  public func armStamp(_ source: AnnotationStampSource, targetWidth: Double? = nil)
    async throws(PDFError)
  {
    try await bridgedCancellable { token in
      try await handle.armStamp(source: source, targetWidth: targetWidth, cancel: token)
    }
  }

  /// Drops the stamp ``armStamp(_:targetWidth:)`` armed, so the next click
  /// places nothing. If the stamp tool is still active, the tool that was
  /// active before the arm comes back (or the default tool, when that one
  /// is gone). With nothing armed, this does nothing.
  ///
  /// - Throws: A `PDFError` when the interaction plugin refuses the tool
  ///   change, or ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func disarmStamp() async throws(PDFError) {
    try await bridged { try await handle.disarmStamp() }
  }

  /// Whether a stamp is armed and waits for the click that places it.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func hasArmedStamp() async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasArmedStamp() }
  }

  /// Place a stamp centred on a point, without arming.
  public func placeStamp(
    _ source: AnnotationStampSource, at placement: AnnotationStampPlacement,
    targetWidth: Double? = nil
  ) async throws(PDFError) -> AnnotationRef {
    try await bridgedCancellable { token in
      try await handle.placeStamp(
        source: source, placement: placement, targetWidth: targetWidth, cancel: token)
    }
  }

  /// `false` when no stamp is armed. The new annotation arrives on
  /// `AnnotationCapability.events`.
  public func placeArmedStamp(at point: Point, on page: PageRef, displayRotation: Double? = nil)
    async throws(PDFError) -> Bool
  {
    try await bridged {
      try await handle.placeArmedStamp(page: page, point: point, displayRotation: displayRotation)
    }
  }

  /// Ask the file picker for the active tool's file and place it at
  /// `point`. `false` when the active tool takes no picked file or no
  /// picker is installed.
  public func requestStamp(at point: Point, on page: PageRef, displayRotation: Double? = nil)
    async throws(PDFError) -> Bool
  {
    try await bridged {
      try await handle.requestStampAt(page: page, point: point, displayRotation: displayRotation)
    }
  }

  /// Shows, under the pointer, a faint copy of what a click with a tool
  /// would place: a note's icon, a stamp, a click-created shape. A tool
  /// that doesn't place on click, or a page the viewer can't size, shows
  /// nothing. ``clearGhost()`` removes it.
  ///
  /// - Parameters:
  ///   - toolID: The tool whose ghost to show.
  ///   - point: The pointer, in page space.
  ///   - page: The page under the pointer.
  ///   - displayRotation: The page's total display rotation in degrees, so
  ///     an upright tool's ghost stands upright on a turned page; `nil` is
  ///     an unturned page.
  ///   - zoom: The view's zoom, for a ghost that keeps its size on screen;
  ///     `nil` is 1.
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func hoverGhost(
    tool toolID: ToolID, at point: Point, on page: PageRef, displayRotation: Double? = nil,
    zoom: Double? = nil
  ) async throws(PDFError) {
    try await bridged {
      try await handle.hoverGhostAt(
        toolId: toolID.rawValue, page: page, point: point, displayRotation: displayRotation, zoom: zoom)
    }
  }

  /// `hoverGhost(tool:at:on:displayRotation:zoom:)` with the tool ID as a
  /// string. Pass a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func hoverGhost(
    tool toolID: String, at point: Point, on page: PageRef, displayRotation: Double? = nil,
    zoom: Double? = nil
  ) async throws(PDFError) {
    try await hoverGhost(
      tool: ToolID(rawValue: toolID), at: point, on: page, displayRotation: displayRotation, zoom: zoom)
  }

  /// Removes the ghost ``hoverGhost(tool:at:on:displayRotation:zoom:)``
  /// shows, as when the pointer leaves the page.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func clearGhost() async throws(PDFError) {
    try await bridged { try await handle.clearGhost() }
  }

  /// A sibling's drag-to-place gesture with one of this plugin's tools.
  /// `displayRotation` is the page's total display rotation in degrees, so
  /// an upright tool previews on a turned page the box its commit will
  /// place; `nil` previews as on an unturned page.
  public func previewPlacement(
    tool toolID: ToolID, from: Point, to: Point, on page: PageRef, displayRotation: Double? = nil
  ) async throws(PDFError) {
    try await bridged {
      try await handle.previewPlacement(
        toolId: toolID.rawValue, page: page, from: from, to: to, displayRotation: displayRotation)
    }
  }

  /// `previewPlacement(tool:from:to:on:displayRotation:)` with the tool ID
  /// as a string, on an unturned page. Pass a ``ToolID`` instead.
  @available(*, deprecated, message: "Pass a ToolID: .highlight for \"highlight\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func previewPlacement(tool toolID: String, from: Point, to: Point, on page: PageRef)
    async throws(PDFError)
  {
    try await previewPlacement(tool: ToolID(rawValue: toolID), from: from, to: to, on: page)
  }

  /// Removes the box
  /// ``previewPlacement(tool:from:to:on:displayRotation:)`` shows, as when
  /// the drag ends or is cancelled.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func clearPlacementPreview() async throws(PDFError) {
    try await bridged { try await handle.clearPlacementPreview() }
  }

  /// Click-place with the active tool (a note, a stamp). `false` when the
  /// tool places nothing on click.
  public func place(
    at point: Point, on page: PageRef, displayRotation: Double? = nil, zoom: Double? = nil
  ) async throws(PDFError) -> Bool {
    try await bridged {
      try await handle.placeAt(page: page, point: point, displayRotation: displayRotation, zoom: zoom)
    }
  }

  /// Attaches a file to the page: a file-attachment annotation whose
  /// 24-point icon has its top-left corner at `point`, carrying the file's
  /// bytes. Returns once the engine confirmed it.
  ///
  /// - Parameters:
  ///   - file: The bytes, and the name the PDF stores for them.
  ///   - point: The icon's top-left corner, in page space.
  ///   - page: The page to attach it to.
  /// - Returns: The new annotation's ref.
  /// - Throws: The engine's refusal of the create, such as
  ///   ``PDFError/Code/permissionDenied`` when the session may not create
  ///   annotations or ``PDFError/Code/invalidInput`` for a value it can't
  ///   write; ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled; or ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func createAttachment(_ file: AnnotationAttachmentFile, at point: Point, on page: PageRef)
    async throws(PDFError) -> AnnotationRef
  {
    try await bridgedCancellable { token in
      try await handle.createAttachment(page: page, point: point, file: file, cancel: token)
    }
  }

  /// An attachment annotation's embedded bytes.
  public func readAttachment(_ ref: AnnotationRef) async throws(PDFError) -> Data {
    try await bridgedCancellable { token in
      try await handle.readAttachment(annotationRef: ref, cancel: token)
    }
  }
}

/// Comment threads, and links attached to annotations. Get it from
/// ``AnnotationCapability/threads``.
///
/// A thread is a root annotation and the notes that answer it. Replies,
/// review statuses and marks are each an annotation of their own, written
/// as a reply to the root; a status or a mark is a hidden one. A call that
/// takes a ref takes any member of the thread. Every call throws
/// ``PDFError/Code/instanceClosed`` once the document has closed.
public struct AnnotationThreadsCapability: Sendable {
  let handle: AnnotationThreadsHandle
  let viewer: PDFViewer

  /// Every comment thread in the document.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func threads() async throws(PDFError) -> [AnnotationCommentThread] {
    try await bridged { try await handle.threads() }
  }

  /// The thread any member of it belongs to.
  public func thread(_ ref: AnnotationRef) async throws(PDFError) -> AnnotationCommentThread? {
    try await bridged { try await handle.thread(annotationRef: ref) }
  }

  /// Adds a reply to the thread `ref` is in: a note annotation with the
  /// comment icon, placed at the top-left corner of the thread's root.
  ///
  /// - Parameters:
  ///   - ref: Any member of the thread.
  ///   - text: The reply's plain text.
  /// - Returns: The reply's ref, once the engine has confirmed it.
  /// - Throws: ``PDFError/Code/permissionDenied`` when the session may not
  ///   create annotations; ``PDFError/Code/operationFailed`` when `ref` is in
  ///   no thread or the engine made no reply; the engine's refusal of the
  ///   create;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func reply(to ref: AnnotationRef, _ text: String) async throws(PDFError) -> AnnotationRef
  {
    try await bridgedCancellable { token in
      try await handle.reply(annotationRef: ref, text: text, cancel: token)
    }
  }

  /// Replaces a comment's text with plain `text`.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for a measurement, whose text
  ///   is worked out from its points; ``PDFError/Code/notFound`` when the
  ///   document has no such annotation; the engine's refusal of the update,
  ///   such as ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func setText(_ text: String, of ref: AnnotationRef) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.setText(annotationRef: ref, text: text, cancel: token)
    }
  }

  /// Sets your review status on the thread `ref` is in.
  ///
  /// The status is a hidden note that answers your previous status when you
  /// set one before, and the root otherwise. The thread's `status` is the
  /// latest anyone set.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` when the session may not
  ///   create annotations; ``PDFError/Code/operationFailed`` when `ref` is in
  ///   no thread; the engine's refusal of the create;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func setStatus(_ status: AnnotationThreadStatus, of ref: AnnotationRef)
    async throws(PDFError)
  {
    try await bridgedCancellable { token in
      try await handle.setStatus(annotationRef: ref, status: status, cancel: token)
    }
  }

  /// Marks or unmarks the thread `ref` is in, as a personal check mark.
  /// It's written as a hidden note in the `marked` state model, answering
  /// the root.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` when the session may not
  ///   create annotations; ``PDFError/Code/operationFailed`` when `ref` is in
  ///   no thread; the engine's refusal of the create;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func setMarked(_ marked: Bool, _ ref: AnnotationRef) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.setMarked(annotationRef: ref, marked: marked, cancel: token)
    }
  }

  /// Deletes an annotation with everything that goes with it: its replies
  /// and theirs, grouped parts, review statuses and popups. The delete shows
  /// at once, and the call returns when the engine has taken it.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when the document has no such
  ///   annotation, ``PDFError/Code/invalidInput`` for a form widget the
  ///   form plugin lends (delete it there), or the engine's refusal, such as
  ///   ``PDFError/Code/permissionDenied`` when the document's permissions or
  ///   the session's scope don't allow it. Cancelling the task throws
  ///   ``PDFError/Code/operationCancelled``; a cancel after the engine took
  ///   the delete still throws, but the annotation is gone.
  /// Deletes one comment, with what goes with it (its own replies and
  /// popup), as `AnnotationCapability.delete(_:)` does.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when the document has no such
  ///   annotation; the engine's refusal, such as
  ///   ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func delete(_ ref: AnnotationRef) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.delete(annotationRef: ref, cancel: token)
    }
  }

  /// Deletes the whole thread `ref` is in, all or nothing.
  ///
  /// When something would block the delete (a locked member, or one the
  /// session may not delete), nothing is deleted and the result names the
  /// blockers in `failed` instead of throwing. An engine refusal comes back
  /// the same way, against the root.
  ///
  /// - Returns: Every member in `deleted`, or the reasons in `failed`.
  /// - Throws: ``PDFError/Code/operationFailed`` when `ref` is in no
  ///   thread;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func deleteThread(_ ref: AnnotationRef) async throws(PDFError)
    -> AnnotationThreadDeleteResult
  {
    try await bridgedCancellable { token in
      try await handle.deleteThread(annotationRef: ref, cancel: token)
    }
  }

  /// What this session may do to a comment now, for enabling a thread's
  /// buttons. Replying and setting a status need the right to create
  /// annotations; editing the text needs the comment's contents unlocked,
  /// and isn't allowed for a measurement.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the document has
  ///   closed.
  public func permissions(_ ref: AnnotationRef) async throws(PDFError)
    -> AnnotationCommentPermissions
  {
    try await bridged { try await handle.permissions(annotationRef: ref) }
  }

  /// The link attached to an annotation (a shape that acts as a link), as
  /// the engine's `LinkTarget` JSON.
  public func link(_ ref: AnnotationRef) async throws(PDFError) -> String? {
    try await bridged { try await handle.link(annotationRef: ref) }
  }

  /// The link attached to an annotation, or `nil` when it has none. Throws
  /// `operation-failed` for a target `AnnotationLinkTarget` can't hold
  /// (another file, a launch, a script); read those with `link(_:)`.
  public func linkTarget(_ ref: AnnotationRef) async throws(PDFError) -> AnnotationLinkTarget? {
    guard let json = try await link(ref) else { return nil }
    return try AnnotationLinkTarget(json: json)
  }

  /// `targetJSON` is the engine's `LinkTarget`.
  public func setLink(_ targetJSON: String, on ref: AnnotationRef) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.setLink(annotationRef: ref, targetJson: targetJSON, cancel: token)
    }
  }

  /// Makes an annotation act as a link to `target`, as a shape drawn over
  /// something to click does.
  ///
  /// The link is written as link annotations grouped with `ref` that cover
  /// its shape; setting a new target retargets them. It does nothing for a
  /// `link` annotation itself or for a ref the document doesn't have.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when `target` holds a number
  ///   JSON can't (NaN or an infinity); the engine's refusal of the change, such as
  ///   ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func setLink(_ target: AnnotationLinkTarget, on ref: AnnotationRef) async throws(PDFError) {
    try await setLink(try target.json(), on: ref)
  }

  /// Removes the link attached to an annotation, deleting the link
  /// annotations that carried it. With no link attached, nothing changes.
  ///
  /// - Throws: The engine's refusal of the change, such as
  ///   ``PDFError/Code/permissionDenied``;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the document has closed.
  public func clearLink(_ ref: AnnotationRef) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.clearLink(annotationRef: ref, cancel: token)
    }
  }
}

extension EventRelay: AnnotationEventListener where Event == AnnotationEvent {
  func onEvent(event: AnnotationEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The annotations of an open document.
  ///
  /// The viewer needs `ViewerConfig(interaction: true, annotation: "")`.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when the annotation plugin
  ///   isn't configured, ``PDFError/Code/notFound`` when the viewer has no
  ///   such document, ``PDFError/Code/notReady`` when it hasn't finished
  ///   opening, or ``PDFError/Code/instanceClosed`` when the viewer is
  ///   destroyed.
  public func annotations(for document: DocumentInfo) async throws(PDFError) -> AnnotationCapability
  {
    let handle = try await bridged { try await host.annotation(documentId: document.id) }
    return AnnotationCapability(handle: handle, viewer: self)
  }
}
