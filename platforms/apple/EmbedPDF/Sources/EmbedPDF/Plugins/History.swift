public import EmbedPDFBindings

/// What a step is called, for a tooltip such as "Undo move of 3
/// annotations": `key`, an i18n key, and the `values` its message takes.
public typealias HistoryChangeLabel = EmbedPDFBindings.HistoryChangeLabel
/// One value in a ``HistoryChangeLabel``: `.text(value:)` or
/// `.number(value:)`.
public typealias HistoryLabelValue = EmbedPDFBindings.HistoryLabelValue
/// The history settings as they stand: `limit`, how many steps undo can go
/// back (100 by default). The oldest steps go first. They're shared by every
/// document the viewer opens.
public typealias HistorySettings = EmbedPDFBindings.HistorySettings
/// A change to ``HistorySettings``. A `nil` `limit` keeps its value.
public typealias HistorySettingsPatch = EmbedPDFBindings.HistorySettingsPatch
/// Why an undo or a redo was refused. `.unavailable`: it can't be undone
/// any more, and the history forgot it and every step before it.
/// `.refused`: the engine refused it for another reason (the event's `error`
/// says which), and the history kept it, so you can try again.
public typealias HistoryUndoFailure = EmbedPDFBindings.HistoryUndoFailure
/// What ``HistoryCapability/events`` delivers.
///
/// `.undone(label:redo:skipped:)` is an undo, or a redo when `redo` is
/// `true`, that the engine applied. `skipped` counts its parts that were
/// left alone, in whole or in part, because someone changed them since; `0`
/// means everything was undone. `.undoFailed(label:redo:reason:error:)` is
/// one the engine refused. `.settingsChanged(settings:changed:)` names the
/// settings that changed.
public typealias HistoryEvent = EmbedPDFBindings.HistoryEvent

/// Document history. Undo and redo return when submitted; events report confirmation or refusal.
public struct HistoryCapability: Sendable {
  let handle: HistoryHandle
  let viewer: PDFViewer

  /// Whether there's something to undo, counting a change that's still being
  /// typed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canUndo() async throws(PDFError) -> Bool { try await bridged { try await handle.canUndo() } }
  /// Whether there's something to redo. It's `false` while a change is still
  /// being typed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canRedo() async throws(PDFError) -> Bool { try await bridged { try await handle.canRedo() } }
  /// What undo would undo, or `nil` when there's nothing to undo.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func undoLabel() async throws(PDFError) -> HistoryChangeLabel? { try await bridged { try await handle.undoLabel() } }
  /// What redo would redo, or `nil` when there's nothing to redo.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func redoLabel() async throws(PDFError) -> HistoryChangeLabel? { try await bridged { try await handle.redoLabel() } }
  /// Undoes the last step. The document shows most changes undone at once;
  /// what an import or a page edit brought or took along follows later. The
  /// engine is asked after everything staged before it. This returns once
  /// the undo is submitted: ``events`` delivers `.undone` when the engine
  /// applies it, or `.undoFailed` when it refuses. With nothing to undo, it
  /// does nothing.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed, or
  ///   ``PDFError/Code/invalidInput`` if a change group is open and a step needs staging.
  ///   In either case there's no completion event.
  public func undo() async throws(PDFError) { try await bridged { try await handle.undo() } }
  /// Redoes the last step undone, the way `undo()` undoes one. With nothing
  /// to redo, it does nothing.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed, or
  ///   ``PDFError/Code/invalidInput`` if a change group is open and a step needs staging.
  ///   In either case there's no completion event.
  public func redo() async throws(PDFError) { try await bridged { try await handle.redo() } }
  /// Forgets every step: nothing can be undone or redone until the next
  /// change.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func clear() async throws(PDFError) { try await bridged { try await handle.clear() } }
  /// The history settings shared by every document the viewer opens.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func settings() async throws(PDFError) -> HistorySettings { try await bridged { try await handle.settings() } }
  /// Merges the patch's fields into the settings, for every document. A new
  /// `limit` trims the history at the next change recorded, and a limit below
  /// 1 counts as 1.
  ///
  /// - Parameter patch: The fields to change.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func updateSettings(_ patch: HistorySettingsPatch) async throws(PDFError) { try await bridged { try await handle.updateSettings(patch: patch) } }
  /// Restores the settings the plugin was registered with.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func resetSettings() async throws(PDFError) { try await bridged { try await handle.resetSettings() } }
  /// Each read is a new subscription.
  public var events: AsyncStream<HistoryEvent> { viewer.registry.stream { handle.subscribe(listener: $0) } }
}

extension EventRelay: HistoryEventListener where Event == HistoryEvent {
  func onEvent(event: HistoryEvent) { continuation.yield(event) }
  func onEnd() { continuation.finish() }
}

extension PDFViewer {
  /// The history capability for an open document. The viewer needs
  /// `ViewerConfig(history: true)`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the history plugin, ``PDFError/Code/notFound`` for a document
  ///   the viewer doesn't hold, ``PDFError/Code/notReady`` when it hasn't
  ///   finished opening, or ``PDFError/Code/instanceClosed`` after the viewer
  ///   shuts down.
  public func history(for document: DocumentInfo) async throws(PDFError) -> HistoryCapability {
    let handle = try await bridged { try await host.history(documentId: document.id) }
    return HistoryCapability(handle: handle, viewer: self)
  }
}
