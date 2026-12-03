import EmbedPDF
public import EmbedPDFBindings
import Observation

/// An observable model of a document's outline (its bookmarks), which an
/// outline panel reads and drives.
///
/// The published properties are snapshots of `OutlineCapability`, read again
/// after each state revision and outline event while ``task()`` runs. A
/// snapshot is one revision behind the kernel until its refresh lands. A
/// refresh that started earlier never overwrites one that started later. The
/// model is main-actor isolated.
///
/// The actions run one at a time. While one runs, ``performing`` is `true`
/// and a second call returns at once without doing anything. Each action
/// clears ``error`` when it starts, refreshes the snapshot when it ends, and
/// stores a failure in ``error`` instead of throwing.
///
/// ```swift
/// let outline = try await viewer.outline(for: document)
/// let model = OutlineModel(viewer: viewer, outline: outline)
/// // In a view: .task { await model.task() }
/// ```
@MainActor
@Observable
public final class OutlineModel {
  /// Every item, depth first, with this session's pending changes. Empty until
  /// ``task()`` has loaded the outline, and after a refresh fails.
  public private(set) var items: [OutlineItem] = []
  /// The rows a tree view shows: every item whose parents are all expanded,
  /// depth first, with its depth. Empty after a refresh fails.
  public private(set) var rows: [OutlineRow] = []
  /// The selected items, in the order they were selected. Empty after a
  /// refresh fails.
  public private(set) var selectedItems: [OutlineItemRef] = []
  /// The item for where the main view is reading: the last item, in reading
  /// order, that goes to a place at or above the top of the view. `nil`
  /// before the first such item, without a stage, and after a refresh fails.
  public private(set) var currentItem: OutlineItemRef?
  /// Whether the outline is read: `.idle` until ``task()`` asks for it, then
  /// `.loading` and `.ready`, or `.forbidden` or `.error`. A failed refresh
  /// leaves the last value in place.
  public private(set) var status: ResourceStatus = .idle
  /// Whether part of the outline couldn't be read, such as a loop in it. The
  /// rest is still in ``items``.
  public private(set) var incomplete = false
  /// Whether this session may change the outline (`doc.outline.modify`),
  /// which ``create(_:options:)``, ``update(_:_:)``, ``move(_:to:position:)``
  /// and ``delete(_:)`` need. `false` after a refresh fails.
  public private(set) var canEdit = false
  /// `true` while an action runs. Calls made meanwhile do nothing, so you can
  /// disable controls on it.
  public private(set) var performing = false
  /// The last failure: of an action, or of a read.
  ///
  /// The next action clears it. A failed read is also cleared when ``task()``
  /// starts and its first load succeeds; a later refresh that succeeds
  /// doesn't clear it on its own.
  public private(set) var error: PDFError?
  /// What the last ``activate(_:)`` call returned, `nil` when it failed or
  /// did nothing, so a view can act on it, such as opening a web address.
  public private(set) var lastActivation: LinkActivation?
  @ObservationIgnored private var errorIsReadFailure = false
  @ObservationIgnored private let viewer: PDFViewer
  @ObservationIgnored private let outline: OutlineCapability
  @ObservationIgnored private let snapshots = SnapshotRefresh()
  @ObservationIgnored private var observation: UInt64 = 0

  /// Creates a model over a document's outline capability.
  ///
  /// Nothing is read until ``task()`` or ``refresh()`` runs.
  ///
  /// - Parameters:
  ///   - viewer: The viewer that opened the document. The model follows its
  ///     state revisions.
  ///   - outline: The capability to read and drive, from
  ///     `PDFViewer.outline(for:)`.
  public init(viewer: PDFViewer, outline: OutlineCapability) {
    self.viewer = viewer
    self.outline = outline
  }

  /// Loads the outline, then keeps the model current until the document
  /// closes, the viewer is destroyed or the calling task is cancelled. After
  /// a close, the final refresh fails with `instanceClosed`.
  ///
  /// Run it from a view's `.task` modifier, so SwiftUI cancels it when the
  /// view goes away. It first calls `OutlineCapability.ensureLoaded()`, since
  /// nothing reads the outline when a document opens; a failure of that load
  /// lands in ``error``. After that it refreshes after every state revision
  /// and outline event, and once more as it returns.
  public func task() async {
    observation &+= 1
    let session = observation
    defer { if observation == session { snapshots.invalidate() } }
    await observeCapability(viewer: viewer, events: outline.events,
      initial: {
        guard self.observation == session else { return }
        do {
          try await self.outline.ensureLoaded()
          guard self.observation == session, !Task.isCancelled else { return }
          if self.errorIsReadFailure { self.error = nil; self.errorIsReadFailure = false }
        } catch {
          guard self.observation == session, !Task.isCancelled else { return }
          self.errorIsReadFailure = true
          self.error = controlError(error)
        }
        await self.refresh()
      },
      refresh: { if self.observation == session { await self.refresh() } },
      receive: { _ in if self.observation == session { await self.refresh() } })
    if observation == session { await refresh() }
  }

  /// Reads every published property from the capability now and applies
  /// the values that changed.
  ///
  /// The result is dropped when a later refresh started meanwhile or when the
  /// calling task is cancelled. A failed read empties ``items``, ``rows`` and
  /// ``selectedItems``, clears ``currentItem``, sets ``canEdit`` to `false`
  /// and stores the failure in ``error``; this method doesn't throw.
  public func refresh() async {
    await snapshots.run(load: {
      let items = try await self.outline.list()
      let rows = try await self.outline.rows()
      let selected = try await self.outline.selectedItems()
      let current = try await self.outline.currentItem()
      let status = try await self.outline.status()
      let incomplete = try await self.outline.isIncomplete()
      let editable = try await self.outline.canEdit()
      return (items, rows, selected, current, status, incomplete, editable)
    }, apply: {
      let (items, rows, selected, current, status, incomplete, editable) = $0
      // Most revisions are a scroll or a zoom that leaves the outline as it
      // was: write only what changed, so the views reading these fields stay
      // valid. Items hold an action handle and aren't `Equatable`, so they're
      // compared field by field.
      if !items.elementsEqual(self.items, by: Self.sameItem) { self.items = items }
      if !rows.elementsEqual(self.rows, by: Self.sameRow) { self.rows = rows }
      if self.selectedItems != selected { self.selectedItems = selected }
      if self.currentItem != current { self.currentItem = current }
      if self.status != status { self.status = status }
      if self.incomplete != incomplete { self.incomplete = incomplete }
      if self.canEdit != editable { self.canEdit = editable }
    }, failure: {
      self.items = []; self.rows = []; self.selectedItems = []; self.currentItem = nil
      self.canEdit = false
      self.errorIsReadFailure = true
      self.error = controlError($0)
    })
  }

  private static func sameRow(_ a: OutlineRow, _ b: OutlineRow) -> Bool {
    a.depth == b.depth && a.hasChildren == b.hasChildren && a.expanded == b.expanded
      && sameItem(a.item, b.item)
  }

  private static func sameItem(_ a: OutlineItem, _ b: OutlineItem) -> Bool {
    guard a.itemRef == b.itemRef, a.parent == b.parent, a.title == b.title, a.target == b.target,
      a.open == b.open, a.color == b.color, a.bold == b.bold, a.italic == b.italic
    else { return false }
    // Each read lifts a new handle, so equal actions compare by their JSON.
    switch (a.action, b.action) {
    case (nil, nil): return true
    case let (a?, b?): return a === b || a.json() == b.json()
    default: return false
    }
  }

  /// Reads the outline from the engine again. You rarely need it, since
  /// ``task()`` keeps the model current.
  public func reload() async { _ = await perform { try await self.outline.refresh() } }
  /// Makes these items the selection.
  ///
  /// - Parameter refs: The items to select. An empty list clears the
  ///   selection, and refs the outline doesn't have are left out.
  public func select(_ refs: [OutlineItemRef]) async { _ = await perform { try await self.outline.select(refs) } }
  /// Shows an item's children in ``rows``.
  ///
  /// - Parameter ref: The item to expand.
  public func expand(_ ref: OutlineItemRef) async { _ = await perform { try await self.outline.expand(ref) } }
  /// Hides an item's children in ``rows``.
  ///
  /// - Parameter ref: The item to collapse.
  public func collapse(_ ref: OutlineItemRef) async { _ = await perform { try await self.outline.collapse(ref) } }
  /// Expands a collapsed item, or collapses an expanded one.
  ///
  /// - Parameter ref: The item to toggle.
  public func toggle(_ ref: OutlineItemRef) async { _ = await perform { try await self.outline.toggle(ref) } }
  /// Adds an item as one step of the history.
  ///
  /// Unlike `OutlineCapability.create(_:options:)`, the default options
  /// select the new item and expand the items it sits under, as making one in
  /// a panel does.
  ///
  /// - Parameters:
  ///   - input: The new item's fields. With no `target`, the item goes to
  ///     where the main view is; with no `title`, it takes the selected text
  ///     or a placeholder.
  ///   - options: Whether to select the new item.
  /// - Returns: The item as the engine wrote it, or `nil` when the create
  ///   fails (the failure is in ``error``) or another action is running.
  public func create(_ input: OutlineItemInput, options: OutlineCreateOptions = OutlineCreateOptions(select: true)) async -> OutlineItem? {
    await perform { try await self.outline.create(input, options: options) }
  }
  /// Changes the fields a patch names.
  ///
  /// - Parameters:
  ///   - ref: The item to change.
  ///   - patch: The fields to set, and in `clear` the ones to remove.
  /// - Returns: The item as the engine wrote it, or `nil` when the update
  ///   fails (the failure is in ``error``) or another action is running.
  public func update(_ ref: OutlineItemRef, _ patch: OutlineItemPatch) async -> OutlineItem? {
    await perform { try await self.outline.update(ref, patch) }
  }
  /// Moves items, with the items under them, together and in the order given.
  /// An empty `refs` does nothing.
  ///
  /// Fails with `invalidInput` for an item named twice or one that would go
  /// under itself.
  ///
  /// - Parameters:
  ///   - refs: The items to move.
  ///   - parent: The item they go under. `nil` is the top level.
  ///   - position: Where they go among `parent`'s children; the end by
  ///     default.
  public func move(_ refs: [OutlineItemRef], to parent: OutlineItemRef?, position: OutlinePosition = .end) async {
    _ = await perform { try await self.outline.move(refs, to: parent, position: position) }
  }
  /// Deletes items, with the items under them, as one step of the history.
  ///
  /// - Parameter refs: The items to delete.
  public func delete(_ refs: [OutlineItemRef]) async { _ = await perform { try await self.outline.delete(refs) } }
  /// Selects an item and follows it as a click does, and stores the result in
  /// ``lastActivation``.
  ///
  /// An item with an action runs it through the actions plugin; otherwise its
  /// target goes the way a link's does, so a page moves the main view.
  ///
  /// - Parameter ref: The item to follow.
  /// - Returns: What happened, or what's left for you to do, such as opening
  ///   a web address. `nil` when the activation fails (the failure is in
  ///   ``error``) or another action is running.
  public func activate(_ ref: OutlineItemRef) async -> LinkActivation? {
    let result = await perform {
      try await self.outline.select([ref])
      return try await self.outline.activate(ref)
    }
    lastActivation = result
    return result
  }

  private func perform<Value>(_ action: () async throws -> Value) async -> Value? {
    guard !performing else { return nil }
    performing = true
    errorIsReadFailure = false
    error = nil
    defer { performing = false }
    do {
      let value = try await action()
      await refresh()
      return value
    } catch {
      await refresh()
      self.errorIsReadFailure = false
      self.error = controlError(error)
      return nil
    }
  }
}
