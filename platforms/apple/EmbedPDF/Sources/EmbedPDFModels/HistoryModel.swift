import EmbedPDF
import Foundation
import Observation

/// An observable model of a document's undo and redo, which undo and redo
/// buttons read and drive.
///
/// The state is a snapshot of `HistoryCapability`, read again after each
/// state revision and history event while ``task()`` runs. A snapshot is one
/// revision behind the kernel until its refresh lands. A refresh that started
/// earlier never overwrites one that started later. The model is main-actor
/// isolated.
///
/// ``undo()`` and ``redo()`` return once the step is submitted. The engine
/// confirms or refuses it later through the history events, which set
/// ``notice`` or ``error``.
///
/// Observe history in a task you cancel when the view disappears.
///
/// @Snippet(path: "EmbedPDF/Snippets/Reference/ModelExamples", slice: "history")
@MainActor
@Observable
public final class HistoryModel {
  /// Whether there's something to undo, counting a change that's still being
  /// typed. `false` after a refresh fails.
  public private(set) var canUndo = false
  /// Whether there's something to redo. `false` while a change is still being
  /// typed and after a refresh fails.
  public private(set) var canRedo = false
  /// What undo would undo, as an i18n key and its values, or `nil` when
  /// there's nothing to undo.
  public private(set) var undoLabel: HistoryChangeLabel?
  /// What redo would redo, as an i18n key and its values, or `nil` when
  /// there's nothing to redo.
  public private(set) var redoLabel: HistoryChangeLabel?
  /// A title for the undo button: the localized "Undo", followed by the
  /// translated ``undoLabel`` when the model has a translator and a label.
  public private(set) var undoTitle = String(localized: "Undo")
  /// A title for the redo button: the localized "Redo", followed by the
  /// translated ``redoLabel`` when the model has a translator and a label.
  public private(set) var redoTitle = String(localized: "Redo")
  /// `true` while ``undo()`` or ``redo()`` is submitting. Calls made meanwhile
  /// do nothing.
  public private(set) var submitting = false
  /// A localized message when the engine applied an undo or redo but left
  /// some of its parts alone, because someone changed them since. `nil`
  /// otherwise. The next ``undo()`` or ``redo()`` clears it.
  public private(set) var notice: String?
  /// The last failure: an undo or redo that the engine refused or that
  /// couldn't be submitted, or a failed read.
  ///
  /// The next ``undo()`` or ``redo()`` clears it, and so does the event of an
  /// undo or redo the engine applies. A refresh that succeeds doesn't.
  public private(set) var error: PDFError?
  @ObservationIgnored private let viewer: PDFViewer
  @ObservationIgnored private let history: HistoryCapability
  @ObservationIgnored private let translator: I18nCapability?
  @ObservationIgnored private let snapshots = SnapshotRefresh()
  @ObservationIgnored private var observation: UInt64 = 0

  /// Creates a model over a document's history capability.
  ///
  /// Nothing is read until ``task()`` or ``refresh()`` runs.
  ///
  /// - Parameters:
  ///   - viewer: The viewer that opened the document. The model follows its
  ///     state revisions.
  ///   - history: The capability to read and drive, from
  ///     `PDFViewer.history(for:)`.
  ///   - translator: Translates the step labels into ``undoTitle`` and
  ///     ``redoTitle``. Without one, the titles stay "Undo" and "Redo". A
  ///     label whose key has no string in your language packs reads "change".
  public init(viewer: PDFViewer, history: HistoryCapability, translator: I18nCapability? = nil) {
    self.viewer = viewer
    self.history = history
    self.translator = translator
  }

  /// Keeps the model current until the document closes, the viewer is
  /// destroyed or the calling task is cancelled. After a close, the final
  /// refresh fails with `instanceClosed`.
  ///
  /// Run it from a view's `.task` modifier, so SwiftUI cancels it when the view
  /// goes away. It refreshes at once, after every state revision and history
  /// event, and once more as it returns.
  public func task() async {
    observation &+= 1
    let session = observation
    defer { if observation == session { snapshots.invalidate() } }
    await observeCapability(
      viewer: viewer, events: history.events,
      initial: { if self.observation == session { await self.refresh() } },
      refresh: { if self.observation == session { await self.refresh() } },
      receive: { if self.observation == session { await self.receive($0) } })
    if observation == session { await refresh() }
  }

  /// Reads the flags, labels and titles from the capability now and applies
  /// the values that changed.
  ///
  /// The result is dropped when a later refresh started meanwhile or when the
  /// calling task is cancelled. A failed read sets ``canUndo`` and ``canRedo``
  /// to `false` and stores the failure in ``error``; this method doesn't
  /// throw.
  public func refresh() async {
    await snapshots.run(load: {
      let canUndo = try await self.history.canUndo()
      let canRedo = try await self.history.canRedo()
      let undo = try await self.history.undoLabel()
      let redo = try await self.history.redoLabel()
      let undoTitle = try await self.title(for: undo, redo: false)
      let redoTitle = try await self.title(for: redo, redo: true)
      return (canUndo, canRedo, undo, redo, undoTitle, redoTitle)
    }, apply: { snapshot in
      // Most revisions are a scroll or a zoom: write only what changed, so
      // the controls reading these fields stay valid.
      if self.canUndo != snapshot.0 { self.canUndo = snapshot.0 }
      if self.canRedo != snapshot.1 { self.canRedo = snapshot.1 }
      if self.undoLabel != snapshot.2 { self.undoLabel = snapshot.2 }
      if self.redoLabel != snapshot.3 { self.redoLabel = snapshot.3 }
      if self.undoTitle != snapshot.4 { self.undoTitle = snapshot.4 }
      if self.redoTitle != snapshot.5 { self.redoTitle = snapshot.5 }
    }, failure: {
      self.canUndo = false
      self.canRedo = false
      self.error = controlError($0)
    })
  }

  /// Undoes the last step, and returns once the undo is submitted.
  ///
  /// The document shows most changes undone at once. With nothing to undo, the engine
  /// does nothing. A refusal arrives later as a history event and lands in
  /// ``error``.
  public func undo() async { await submit { try await self.history.undo() } }
  /// Redoes the last step undone, the way ``undo()`` undoes one.
  public func redo() async { await submit { try await self.history.redo() } }

  func receive(_ event: HistoryEvent) async {
    switch event {
    case let .undoFailed(_, _, _, failure):
      error = PDFError(name: "PluginError", code: PDFError.Code(rawValue: failure.code), detail: failure.message)
      notice = nil
    case let .undone(_, redo, skipped):
      error = nil
      notice = skipped == 0 ? nil : redo
        ? String(localized: "Some changes could not be redone.")
        : String(localized: "Some changes could not be undone.")
    case .settingsChanged: break
    }
    await refresh()
  }

  private func submit(_ action: () async throws -> Void) async {
    guard !submitting else { return }
    submitting = true
    error = nil
    notice = nil
    defer { submitting = false }
    do { try await action() } catch { self.error = controlError(error) }
    await refresh()
  }

  private func title(for label: HistoryChangeLabel?, redo: Bool) async throws -> String {
    let verb = redo ? String(localized: "Redo") : String(localized: "Undo")
    guard let label, let translator else { return verb }
    let params = label.values.mapValues { value -> I18nParam in
      switch value {
      case let .text(value): .text(value: value)
      case let .number(value): .number(value: value)
      }
    }
    let description = try await translator.t(label.key, params: params, fallback: String(localized: "change"))
    return "\(verb) \(description)"
  }
}
