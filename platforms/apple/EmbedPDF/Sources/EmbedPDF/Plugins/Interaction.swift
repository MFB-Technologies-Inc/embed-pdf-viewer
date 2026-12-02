public import EmbedPDFBindings

/// The interaction plugin's live settings: `defaultTool`, the id of the tool
/// the hub falls back to.
public typealias InteractionSettings = EmbedPDFBindings.InteractionSettings
/// A partial ``InteractionSettings`` for
/// `InteractionCapability.updateSettings(_:)`. A `nil` field leaves that
/// setting as it is.
public typealias InteractionSettingsPatch = EmbedPDFBindings.InteractionSettingsPatch

/// A tool in the hub: its `id`, its `cursor` over pages, its `gapCursor`
/// over the gaps between pages (`nil` is the arrow), the behavior tags it
/// `enables` (such as `text-select`, `scroll`, `annotation-edit`,
/// `form-fill`, `link-nav`), and what one finger does on a touch screen
/// (`touch`: `.draw` or `.tap`, `nil` reads as `.tap`).
///
/// A tool is data: the handlers registered for its tags do the work.
public typealias InteractionTool = EmbedPDFBindings.InteractionTool
/// What ``InteractionCapability/events`` delivers: `.toolChanged`,
/// `.gestureStarted`, `.gestureEnded`, `.gestureCancelled` or
/// `.cursorChanged`, each carrying its event record.
public typealias InteractionEvent = EmbedPDFBindings.InteractionEvent
/// A tool became active, `toolId`, after `previousToolId`. It fires for
/// activating the active tool again too.
public typealias InteractionToolChangedEvent = EmbedPDFBindings.InteractionToolChangedEvent
/// A gesture a handler took started, ended or was cancelled: the tool
/// active when it began, the page it began on (`nil` over a gap), and the
/// pointer kind.
public typealias InteractionGestureEvent = EmbedPDFBindings.InteractionGestureEvent
/// The resolved cursor changed, to `cursor`.
public typealias InteractionCursorChangedEvent = EmbedPDFBindings.InteractionCursorChangedEvent
/// A pointer handler you implement and register with
/// `InteractionCapability.registerHandler(_:id:priority:source:)`.
///
/// The hub offers each press to the handlers `enabledFor(tool:)` the active
/// tool, highest priority first, and the first whose `onDown(sample:)`
/// returns `true` takes the gesture: its moves, and its up or cancel, go to
/// that handler alone. An error thrown from `onDown(sample:)` is reported
/// and the gesture isn't taken.
///
/// Every member is called on the viewer's kernel thread, synchronously,
/// inside the dispatch. Return quickly and never wait on the viewer: a
/// viewer call from here queues behind the dispatch that called you.
public typealias InteractionHandler = EmbedPDFBindings.InteractionHandler
/// A registered tool's `canUse`: whether the user may use it now. Asked on
/// the viewer's kernel thread whenever `canUseTool` is read, so answer from
/// state you already hold; waiting on a viewer call inside it deadlocks.
public typealias ToolPermission = EmbedPDFBindings.ToolPermission
/// One pointer event as a native source reports it to the hub.
///
/// `viewport` is in the source's own points. `page` is the page under the
/// pointer with its page-space point, `nil` over a gap. `clickCount` is 1, 2
/// or 3 for a down, `nil` reads as 1. `pointerType` `nil` reads as
/// `.mouse`. `gesture` marks a sample synthesized from a recognized
/// gesture, such as a long press. `source` names the lens (a stage id) the
/// sample came from, and `nil` routes it to every handler.
public typealias PointerSample = EmbedPDFBindings.PointerSample
/// Where a sample is in its gesture: `.down`, `.move`, `.up`, or `.cancel`
/// for a gesture that was aborted rather than completed.
public typealias PointerPhase = EmbedPDFBindings.PointerPhase
/// What made a sample: `.mouse`, `.pen` or `.touch`.
public typealias PointerKind = EmbedPDFBindings.PointerKind
/// A gesture a sample was synthesized from rather than a raw press:
/// `.longPress`.
public typealias PointerGesture = EmbedPDFBindings.PointerGesture
/// The page under the pointer.
///
/// `point` is in page space: points from the page's top-left, y down.
/// `scale` is view points per page point, `rotation` the page's total
/// display rotation in degrees, and `zoom` the page's zoom relative to 100%.
public typealias PointerPageHit = EmbedPDFBindings.PointerPageHit
/// The modifier keys held during a sample: Shift, Option (`alt`), Control
/// and Command (`meta`). `Modifiers()` has none.
public typealias Modifiers = EmbedPDFBindings.Modifiers

/// What the hub does when a handler leaves a member out.
extension InteractionHandler {
  /// Does nothing.
  public func onMove(sample: PointerSample) {}
  /// Does nothing.
  public func onUp(sample: PointerSample) {}
  /// Treats the cancel as an up: calls `onUp(sample:)`.
  public func onCancel(sample: PointerSample) { onUp(sample: sample) }
  /// Does nothing.
  public func onHover(sample: PointerSample) {}
  /// Claims no touch: one finger scrolls.
  public func claimsTouch(sample: PointerSample) -> Bool { false }
}

/// A document's pointer hub: the active tool, the cursor, and the handlers
/// gestures route to. Get one with `PDFViewer.interaction(for:)`; the
/// viewer needs `ViewerConfig(interaction: true)`. It keeps the viewer
/// alive. After its document closes, every call throws `instance-closed`.
public struct InteractionCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> InteractionSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: InteractionSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  /// Whether a cursor claim holds the cursor: the pointer is over something
  /// a click acts on instead of the tool.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func hasCursorClaim() async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasCursorClaim() }
  }

  let handle: InteractionHandle
  package let viewer: PDFViewer

  /// The active tool. An active id that no tool has reads as a neutral tool
  /// with no tags.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activeTool() async throws(PDFError) -> InteractionTool {
    try await bridged { try await handle.activeTool() }
  }

  /// The active tool's id. ``activeTool()`` gives the whole tool.
  public func activeToolID() async throws(PDFError) -> ToolID {
    ToolID(rawValue: try await bridged { try await handle.activeToolId() })
  }

  /// The tool the hub falls back to, `pointer` unless the settings name
  /// another.
  public func defaultToolID() async throws(PDFError) -> ToolID {
    ToolID(rawValue: try await bridged { try await handle.defaultToolId() })
  }

  /// The active tool's id as a string.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Use activeToolID(), which returns a ToolID; its rawValue is this string.")
  public func activeToolId() async throws(PDFError) -> String {
    try await activeToolID().rawValue
  }

  /// The default tool's id as a string.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Use defaultToolID(), which returns a ToolID; its rawValue is this string.")
  public func defaultToolId() async throws(PDFError) -> String {
    try await defaultToolID().rawValue
  }

  /// Every registered tool.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func tools() async throws(PDFError) -> [InteractionTool] {
    try await bridged { try await handle.tools() }
  }

  /// The registered tool with this id, or `nil` when there's none.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func tool(_ id: ToolID) async throws(PDFError) -> InteractionTool? {
    try await bridged { try await handle.tool(id: id.rawValue) }
  }

  /// The registered tool with this id, taking the id as a string.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass a ToolID: .pan for \"pan\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func tool(_ id: String) async throws(PDFError) -> InteractionTool? {
    try await tool(ToolID(rawValue: id))
  }

  /// Whether a tool with this id is registered.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func hasTool(_ id: ToolID) async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasTool(id: id.rawValue) }
  }

  /// Whether a tool with this id is registered, taking the id as a string.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass a ToolID: .pan for \"pan\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func hasTool(_ id: String) async throws(PDFError) -> Bool {
    try await hasTool(ToolID(rawValue: id))
  }

  /// Whether the active tool enables a behavior tag, such as
  /// `"text-select"` or `"link-nav"`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activeToolEnables(_ behavior: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.activeToolEnables(behavior: behavior) }
  }

  /// Throws `not-found` for an id nobody registered.
  public func activateTool(_ id: ToolID) async throws(PDFError) {
    try await bridged { try await handle.activateTool(id: id.rawValue) }
  }

  /// Makes a tool active, taking the id as a string.
  ///
  /// - Throws: ``PDFError/Code/notFound`` for an id nobody registered, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass a ToolID: .pan for \"pan\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func activateTool(_ id: String) async throws(PDFError) {
    try await activateTool(ToolID(rawValue: id))
  }

  /// Makes the default tool active, and fires `.toolChanged` on ``events``.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when no tool has the default id, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activateDefaultTool() async throws(PDFError) {
    try await bridged { try await handle.activateDefaultTool() }
  }

  /// Makes a tool active for a moment, remembering the active one for
  /// ``popTool()``: hold Space to pan, for example.
  ///
  /// - Throws: ``PDFError/Code/notFound`` for an id nobody registered, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pushTool(_ id: ToolID) async throws(PDFError) {
    try await bridged { try await handle.pushTool(id: id.rawValue) }
  }

  /// Makes a tool active for a moment, taking the id as a string.
  ///
  /// - Throws: ``PDFError/Code/notFound`` for an id nobody registered, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass a ToolID: .pan for \"pan\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func pushTool(_ id: String) async throws(PDFError) {
    try await pushTool(ToolID(rawValue: id))
  }

  /// Goes back to the tool that was active before the last `pushTool(_:)`.
  /// With nothing pushed, it does nothing.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when that tool was removed since,
  ///   or ``PDFError/Code/instanceClosed`` when the document is closed.
  public func popTool() async throws(PDFError) {
    try await bridged { try await handle.popTool() }
  }

  /// Replace a tool's cursors by name; `nil` brings the tool's own back.
  public func setToolCursor(_ id: ToolID, cursors: [String: String]?) async throws(PDFError) {
    try await bridged { try await handle.setToolCursor(id: id.rawValue, cursors: cursors) }
  }

  /// Replaces a tool's cursors by name, taking the id as a string. `nil`
  /// brings the tool's own back.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass a ToolID: .pan for \"pan\", or ToolID(_:) for a string.")
  @_disfavoredOverload
  public func setToolCursor(_ id: String, cursors: [String: String]?) async throws(PDFError) {
    try await setToolCursor(ToolID(rawValue: id), cursors: cursors)
  }

  /// Throws `conflict` for an id already registered unless `replace`.
  /// `permission` is the tool's `canUse`; without one the tool may always
  /// be used.
  public func registerTool(
    _ tool: InteractionTool, replace: Bool = false, permission: (any ToolPermission)? = nil
  ) async throws(PDFError) -> Registration {
    Registration(
      handle: try await bridged {
        try await handle.registerTool(tool: tool, replace: replace, permission: permission)
      })
  }

  /// Whether the user may use a tool: what its `permission` says, `true`
  /// for a tool registered without one, `false` for an id nobody
  /// registered.
  public func canUseTool(_ id: ToolID) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canUseTool(id: id.rawValue) }
  }

  /// `handler` is called on the viewer's kernel thread, synchronously,
  /// for every sample. Return quickly, and don't block waiting on the
  /// viewer from inside it.
  ///
  /// The viewer keeps `handler` until you call `unregister()` or the
  /// document closes. A handler that holds this capability or the
  /// `PDFViewer` keeps the viewer alive until then, as a closure that
  /// captures its owner does.
  public func registerHandler(
    _ handler: some InteractionHandler,
    id: String,
    priority: Double,
    source: String? = nil
  ) async throws(PDFError) -> Registration {
    Registration(
      handle: try await bridged {
        try await handle.registerHandler(id: id, priority: priority, source: source, handler: handler)
      })
  }

  /// `nil` clears the claim.
  public func claimCursor(_ token: String, cursor: String?, priority: Double = 0) async throws(PDFError) {
    try await bridged { try await handle.claimCursor(token: token, cursor: cursor, priority: priority) }
  }

  /// The resolved cursor: the highest-priority cursor claim, else the
  /// active tool's cursor over a page or its gap cursor over a gap. The
  /// replacements from `setToolCursor(_:cursors:)` apply to a claim and to
  /// the cursor over a page, not to the gap cursor.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func cursor() async throws(PDFError) -> String {
    try await bridged { try await handle.cursor() }
  }

  /// Whether any handler enabled for the active tool would take this touch
  /// as a tool gesture rather than let it scroll. It has no side effect.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func wouldClaimTouch(_ sample: PointerSample) async throws(PDFError) -> Bool {
    try await bridged { try await handle.wouldClaimTouch(sample: sample) }
  }

  /// Returns at once. Samples run in the order they were sent.
  public func dispatchPointer(_ sample: PointerSample) {
    handle.dispatchPointer(sample: sample)
  }

  /// Finishes when the document closes (at once if it already has) or the
  /// viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<InteractionEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: InteractionEventListener where Event == InteractionEvent {
  func onEvent(event: InteractionEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The pointer hub of an open document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.interaction`
  ///   isn't set, ``PDFError/Code/notFound`` when the viewer has no such
  ///   document, ``PDFError/Code/notReady`` when it hasn't finished opening,
  ///   or ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func interaction(for document: DocumentInfo) async throws(PDFError) -> InteractionCapability {
    let handle = try await bridged { try await host.interaction(documentId: document.id) }
    return InteractionCapability(handle: handle, viewer: self)
  }
}
