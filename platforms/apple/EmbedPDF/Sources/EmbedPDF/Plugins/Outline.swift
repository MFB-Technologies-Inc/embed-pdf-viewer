public import EmbedPDFBindings

/// An outline item's identity: its PDF `objectNumber`, which stays the
/// same while the item lives, wherever it moves.
public typealias OutlineItemRef = EmbedPDFBindings.OutlineItemRef
/// One item of the outline (a bookmark).
///
/// `itemRef` identifies it and `parent` is the item it sits under, `nil` at
/// the top level. `title` is its `/Title` as written. `target` is where it
/// goes, `nil` when it goes nowhere, and `action` is its `/A` action tree,
/// when it has one. `open` says whether its children show when the document
/// opens, always `false` for a leaf. `color` is `#rrggbb` in lowercase, `nil`
/// when the file sets none, and `bold` and `italic` are its style flags.
public typealias OutlineItem = EmbedPDFBindings.OutlineItem
/// One row of a tree view: the `item`, its `depth` (0 at the top level),
/// whether it `hasChildren`, and whether it's `expanded`.
public typealias OutlineRow = EmbedPDFBindings.OutlineRow
/// The outline as ``OutlineEvent``'s `.resynced` carries it: every item,
/// depth first, and `incomplete`, `true` when part of it couldn't be read.
public typealias OutlineSnapshot = EmbedPDFBindings.OutlineSnapshot
/// Where items go among one parent's children: `.start`, `.end`, or
/// `.before(item:)` or `.after(item:)` a sibling.
public typealias OutlinePosition = EmbedPDFBindings.OutlinePosition
/// A new outline item for ``OutlineCapability/create(_:options:)``.
///
/// Every field is optional. `parent` `nil` is the top level, and `position`
/// `nil` is the end. With no `target`, the item goes to where the main view
/// is (``OutlineCapability/currentViewTarget()``); set `clearTarget` for an
/// item that goes nowhere. With no `title`, it takes the selected text, or
/// else "Untitled" in the viewer's language. `color` is `#rrggbb`.
public typealias OutlineItemInput = EmbedPDFBindings.OutlineItemInput
/// A change to an outline item for ``OutlineCapability/update(_:_:)``. A
/// `nil` field keeps its value, and a key in `clear` removes the target or
/// the colour. `open` holds only on an item with children.
public typealias OutlineItemPatch = EmbedPDFBindings.OutlineItemPatch
/// A field an ``OutlineItemPatch`` can remove: `.target` or `.color`.
public typealias OutlinePatchKey = EmbedPDFBindings.OutlinePatchKey
/// Options for ``OutlineCapability/create(_:options:)``. `select` selects
/// the new item and expands the items it sits under, as making it in a
/// panel does.
public typealias OutlineCreateOptions = EmbedPDFBindings.OutlineCreateOptions
/// What ``OutlineCapability/events`` delivers.
///
/// `.changed(kind:items:origin:)` is a confirmed change, whoever made it:
/// this session, the document's scripts or another session. `kind` is
/// `created`, `updated`, `moved`, `deleted` or `restored`, and `items` are
/// the items it touched; for a delete, the item first, then the items under
/// it. `.resynced(outline:)` means the outline was read from the engine,
/// first or again, and fires no per-item `.changed`. Before the first read
/// there's no `.changed` either, so call `ensureLoaded()` first.
public typealias OutlineEvent = EmbedPDFBindings.OutlineEvent

/// Outline reads, navigation and undoable edits for one open document.
public struct OutlineCapability: Sendable {
  let handle: OutlineHandle
  let viewer: PDFViewer

  /// Every item, depth first, with this session's pending changes shown.
  /// It's empty until the first read lands: call `ensureLoaded()`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func list() async throws(PDFError) -> [OutlineItem] {
    try await bridged { try await handle.list() }
  }

  /// One item.
  ///
  /// - Parameter ref: The item to read.
  /// - Returns: The item, or `nil` for a ref the outline doesn't have.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func item(_ ref: OutlineItemRef) async throws(PDFError) -> OutlineItem? {
    try await bridged { try await handle.item(item: ref) }
  }

  /// An item's children, in order.
  ///
  /// - Parameter parent: The item whose children you want. `nil` reads the top
  ///   level.
  /// - Returns: The children, empty for a ref the outline doesn't have.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func children(of parent: OutlineItemRef? = nil) async throws(PDFError) -> [OutlineItem] {
    try await bridged { try await handle.children(parent: parent) }
  }

  /// The rows a tree view shows: every item whose parents are all expanded,
  /// depth first, with its depth.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func rows() async throws(PDFError) -> [OutlineRow] {
    try await bridged { try await handle.rows() }
  }

  /// The item for where the main view is reading: the last item, in reading
  /// order, that goes to a place at or above the top of the view. `nil`
  /// before the first such item, and without a stage.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentItem() async throws(PDFError) -> OutlineItemRef? {
    try await bridged { try await handle.currentItem() }
  }

  /// The selected items, in the order they were selected. Items the outline
  /// no longer has drop out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func selectedItems() async throws(PDFError) -> [OutlineItemRef] {
    try await bridged { try await handle.selectedItems() }
  }

  /// Makes these items the selection.
  ///
  /// - Parameter refs: The items to select. An empty list clears the
  ///   selection, and refs the outline doesn't have are left out.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func select(_ refs: [OutlineItemRef]) async throws(PDFError) {
    try await bridged { try await handle.select(items: refs) }
  }

  /// Whether the outline is read: `.idle` until `ensureLoaded()` asks, then
  /// `.loading` and `.ready`, or `.forbidden` or `.error`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func status() async throws(PDFError) -> ResourceStatus {
    try await bridged { try await handle.status() }
  }

  /// Whether part of the outline couldn't be read, such as a loop in it or
  /// an outline past the read limits. The rest is still listed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isIncomplete() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isIncomplete() }
  }

  /// Whether an item's children show in ``rows()``.
  ///
  /// - Parameter ref: The item to check.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isExpanded(_ ref: OutlineItemRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isExpanded(item: ref) }
  }

  /// Whether this session may change the outline (`doc.outline.modify`),
  /// which every edit needs.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canEdit() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canEdit() }
  }

  /// Where the main view is: the page at its top, the point at its top-left
  /// corner, and the zoom as the reader has it. It's what a new item goes to
  /// by default. `nil` without a stage, or before a page is laid out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentViewTarget() async throws(PDFError) -> PageLinkTarget? {
    try await bridged { try await handle.currentViewTarget() }
  }

  /// Follows an item as a click does. An item with an action runs it
  /// through the actions plugin; otherwise its target goes the way a link's
  /// does, so a page moves the main view.
  ///
  /// - Parameter ref: The item to follow.
  /// - Returns: What happened, or what's left for you to do, such as opening a
  ///   web address.
  /// - Throws: ``PDFError/Code/notFound`` for a ref the outline doesn't have,
  ///   or ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activate(_ ref: OutlineItemRef) async throws(PDFError) -> LinkActivation {
    try await bridged { try await handle.activate(item: ref) }
  }

  /// Reads the outline unless it's read or being read. Nothing reads it
  /// when a document opens. It returns once the outline has landed and
  /// `.resynced` has fired; after a failure, the next call reads again.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func ensureLoaded() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.ensureLoaded(cancel: token) }
  }

  /// Reads the outline again. You rarely need it: ``events`` keeps it
  /// current.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func refresh() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.refresh(cancel: token) }
  }

  /// Adds an item. It shows at once, and ``events`` delivers `.changed`.
  ///
  /// - Parameters:
  ///   - input: The new item's fields; anything left out has a default.
  ///   - options: Whether to select the new item.
  /// - Returns: The item as the engine wrote it.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.outline.modify`, ``PDFError/Code/invalidInput`` for a field the
  ///   engine can't write, such as a colour that isn't `#rrggbb`,
  ///   ``PDFError/Code/notFound`` for a parent or a sibling that isn't there,
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func create(_ input: OutlineItemInput, options: OutlineCreateOptions = OutlineCreateOptions()) async throws(PDFError) -> OutlineItem {
    try await bridgedCancellable { token in try await handle.create(input: input, options: options, cancel: token) }
  }

  /// Changes the fields a patch names. It shows at once, and ``events``
  /// delivers `.changed`.
  ///
  /// - Parameters:
  ///   - ref: The item to change.
  ///   - patch: The fields to set or remove.
  /// - Returns: The item as the engine wrote it.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.outline.modify`, ``PDFError/Code/invalidInput`` for a field the
  ///   engine can't write, ``PDFError/Code/notFound`` for an item that isn't
  ///   there, ``PDFError/Code/operationCancelled`` when the task is cancelled,
  ///   or ``PDFError/Code/instanceClosed`` when the document is closed.
  public func update(_ ref: OutlineItemRef, _ patch: OutlineItemPatch) async throws(PDFError) -> OutlineItem {
    try await bridgedCancellable { token in try await handle.update(item: ref, patch: patch, cancel: token) }
  }

  /// Moves items, with the items under them, together and in the order
  /// given. It shows at once, and ``events`` delivers `.changed`. An empty
  /// `refs` does nothing.
  ///
  /// - Parameters:
  ///   - refs: The items to move.
  ///   - parent: The item they go under. `nil` is the top level.
  ///   - position: Where they go among `parent`'s children.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.outline.modify`, ``PDFError/Code/notFound`` for an item or a parent
  ///   that isn't there, ``PDFError/Code/invalidInput`` for an item named twice,
  ///   one that would go under itself, or one under another item that moves,
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func move(_ refs: [OutlineItemRef], to parent: OutlineItemRef?, position: OutlinePosition = .end) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.moveItems(items: refs, parent: parent, position: position, cancel: token) }
  }

  /// Deletes items, with the items under them, as one step of the history.
  /// A named item under another named item goes with it. It shows at once,
  /// and ``events`` delivers `.changed`.
  ///
  /// - Parameter refs: The items to delete.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.outline.modify`, ``PDFError/Code/notFound`` for an item that isn't
  ///   there, ``PDFError/Code/operationCancelled`` when the task is cancelled,
  ///   or ``PDFError/Code/instanceClosed`` when the document is closed.
  public func delete(_ refs: [OutlineItemRef]) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.deleteItems(items: refs, cancel: token) }
  }

  /// Shows an item's children in ``rows()``.
  ///
  /// - Parameter ref: The item to expand.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func expand(_ ref: OutlineItemRef) async throws(PDFError) {
    try await bridged { try await handle.expand(item: ref) }
  }

  /// Hides an item's children in ``rows()``.
  ///
  /// - Parameter ref: The item to collapse.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func collapse(_ ref: OutlineItemRef) async throws(PDFError) {
    try await bridged { try await handle.collapse(item: ref) }
  }

  /// Expands a collapsed item, or collapses an expanded one.
  ///
  /// - Parameter ref: The item to toggle.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func toggle(_ ref: OutlineItemRef) async throws(PDFError) {
    try await bridged { try await handle.toggle(item: ref) }
  }

  /// Expands every item `ref` sits under, so its row shows in ``rows()``.
  ///
  /// - Parameter ref: The item to bring into the tree view.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func reveal(_ ref: OutlineItemRef) async throws(PDFError) {
    try await bridged { try await handle.reveal(item: ref) }
  }

  /// Expands every item with children.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func expandAll() async throws(PDFError) {
    try await bridged { try await handle.expandAll() }
  }

  /// Collapses every item.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func collapseAll() async throws(PDFError) {
    try await bridged { try await handle.collapseAll() }
  }

  /// Each read is a new subscription.
  public var events: AsyncStream<OutlineEvent> { viewer.registry.stream { handle.subscribe(listener: $0) } }
}

extension EventRelay: OutlineEventListener where Event == OutlineEvent {
  func onEvent(event: OutlineEvent) { continuation.yield(event) }
  func onEnd() { continuation.finish() }
}

extension PDFViewer {
  /// The outline capability for an open document. The viewer needs
  /// `ViewerConfig(outline: true)`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the outline plugin, ``PDFError/Code/notFound`` for a document
  ///   the viewer doesn't hold, ``PDFError/Code/notReady`` when it hasn't
  ///   finished opening, or ``PDFError/Code/instanceClosed`` after the viewer
  ///   shuts down.
  public func outline(for document: DocumentInfo) async throws(PDFError) -> OutlineCapability {
    let handle = try await bridged { try await host.outline(documentId: document.id) }
    return OutlineCapability(handle: handle, viewer: self)
  }
}
