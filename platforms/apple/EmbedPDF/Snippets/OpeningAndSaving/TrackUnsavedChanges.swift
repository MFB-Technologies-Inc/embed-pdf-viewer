// Keep an unsaved-changes flag from the document's change events.

import EmbedPDF
import EmbedPDFModels
import Foundation
import Observation

@MainActor
@Observable
final class UnsavedChanges {
  /// Whether a change was reported since the last save, for a dot in the title bar. Before closing,
  /// ask `needsSaving(_:)`.
  private(set) var hasChanges = false
  /// The pages, annotations and form at the last save.
  private var saved: [String] = []
  private var pending: Task<Bool, Error>?
  private let session: PDFReaderModel.Session
  private var observing = false
  private var waiting: [CheckedContinuation<Void, Never>] = []
  private(set) var ready = false
  private var revision = 0
  private(set) var writeFailed = false

  init(session: PDFReaderModel.Session) { self.session = session }

  // Run it in one task for as long as the document is open.
  func observe() async throws {
    try Task.checkCancellation()
    while observing {
      await withCheckedContinuation { waiting.append($0) }
      try Task.checkCancellation()
    }
    observing = true
    defer {
      ready = false
      hasChanges = true
      observing = false
      let next = waiting
      waiting.removeAll()
      for waiter in next { waiter.resume() }
    }
    _ = await pending?.result
    try Task.checkCancellation()
    let id = session.document.id
    let (annotations, form) = try await plugins(of: session)
    let (annotationEvents, formEvents) = (annotations?.events, form?.events)
    let documentEvents = session.viewer.documentEvents
    let history: HistoryCapability?
    do { history = try await session.viewer.history(for: session.document) }
    catch PDFError.Code.unsupported { history = nil }
    let historyEvents = history?.events
    try await annotations?.refresh()
    try await form?.refresh()
    let baseline = try await contents(of: session)
    try Task.checkCancellation()
    if saved.isEmpty { saved = baseline }
    ready = true
    async let annotationChanges: Void = watch(annotationEvents) { [self] event in
      switch event {
      case .created, .updated, .deleted, .reordered: return true
      case .writeFailed:
        writeFailed = true
        return true
      default: return false
      }
    }
    async let formChanges: Void = watch(formEvents) { event in
      switch event {
      case .valueChanged, .fieldCreated, .fieldUpdated, .fieldDeleted: true
      default: false
      }
    }
    // An undo or redo doesn't always send the event the edit sent.
    async let undoneChanges: Void = watch(historyEvents) { event in
      if case .undone = event { true } else { false }
    }
    for await event in documentEvents {
      if case .closed(id) = event { return }
      if case .pagesChanged(id) = event { noteChange() }
    }
    _ = await (annotationChanges, formChanges, undoneChanges)
  }

  private func watch<Event: Sendable>(
    _ events: AsyncStream<Event>?, isChange: @MainActor @Sendable (Event) -> Bool
  ) async {
    guard let events else { return }
    for await event in events where isChange(event) { noteChange() }
  }

  /// Call it after a change that sends no change event, such as `FormCapability.repair()`.
  func noteChange() {
    revision += 1
    hasChanges = true
  }

  /// Call only after the editor has stopped accepting input and pending writes have settled.
  func needsSaving(_ session: PDFReaderModel.Session) async throws -> Bool {
    if !ready || self.session.reader !== session.reader || pending != nil || hasChanges || writeFailed { return true }
    if try await isUnfinished(session) { return true }
    if try await contents(of: session) != saved { hasChanges = true }
    return hasChanges || !ready || pending != nil
  }

  /// Pause editing until this returns. Only this path can clear the change indicator.
  func save(_ session: PDFReaderModel.Session, mode: SaveMode = .incremental) async throws -> Bool {
    guard ready, self.session.reader === session.reader, pending == nil, !writeFailed else { return false }
    try Task.checkCancellation()
    let task = Task { try await self.write(mode) }
    pending = task
    defer { pending = nil }
    return try await task.value
  }

  private func write(_ mode: SaveMode) async throws -> Bool {
    guard try await session.viewer.hasDocument(id: session.document.id) else { return false }
    // Keep the flag set until both the write and the final checks succeed.
    hasChanges = true
    let startingRevision = revision
    try Task.checkCancellation()

    await session.form?.commitDrafts()
    if let drafts = try await plugins(of: session).annotations?.drafts,
      let shape = try await drafts.creationDraft()
    {
      struct Shape: Decodable { let canFinish: Bool }
      let state = try JSONDecoder().decode(Shape.self, from: Data(shape.draftJson.utf8))
      guard state.canFinish, try await drafts.finishCreationDraft() != nil else { return false }
    }
    guard try await !isUnfinished(session), !writeFailed else { return false }
    let before = try await contents(of: session)
    try Task.checkCancellation()
    guard try await session.viewer.hasDocument(id: session.document.id),
      case .saved = try await session.viewer.saveDocument(session.document, mode: mode),
      try await !isUnfinished(session),
      try await contents(of: session) == before,
      ready, revision == startingRevision,
      !writeFailed, !Task.isCancelled
    else { return false }
    saved = before
    hasChanges = false
    return true
  }

  private func isUnfinished(_ session: PDFReaderModel.Session) async throws -> Bool {
    if writeFailed { return true }
    if let form = session.form {
      // A scrolled-off draft may leave only a rejection or error. Include newly added pages.
      let pages = try await session.viewer.pages(of: session.document)
      let drafts = pages.flatMap { form.items(on: $0.page) }.compactMap { form.draft(for: $0) }
      if form.lastRejection != nil || form.error != nil || !drafts.isEmpty { return true }
    }
    return try await plugins(of: session).annotations?.drafts.hasCreationAwaitingClick() ?? false
  }

  /// The whole form, not only its events: a change to a field's box or the calculation order, and an undo or
  /// redo that brings a field back, send no change event.
  private func contents(of session: PDFReaderModel.Session) async throws -> [String] {
    let (annotations, form) = try await plugins(of: session)
    if let annotations, try await annotations.status() != .ready {
      throw PDFError(.operationFailed, detail: "Annotations unavailable.")
    }
    if let form, try await form.status() != .ready {
      throw PDFError(.operationFailed, detail: "Form unavailable.")
    }
    let snapshot = try await form?.snapshot()
    let fields = (snapshot?.fields.map(\.fieldsJson) ?? []) + [snapshot?.widgetsJson ?? ""]
    let order = snapshot?.calculationOrder.map { String(describing: $0) } ?? []
    let pages = try await session.viewer.pages(of: session.document).map { "\($0)" }
    return try await pages + (annotations?.list() ?? []).map(\.fieldsJSON) + fields + order
      + [form?.exportValues() ?? ""]
  }

  /// `nil` for a plugin that isn't installed.
  private func plugins(
    of session: PDFReaderModel.Session
  ) async throws -> (annotations: AnnotationCapability?, form: FormCapability?) {
    let annotations: AnnotationCapability?
    let form: FormCapability?
    do { annotations = try await session.viewer.annotations(for: session.document) }
    catch PDFError.Code.unsupported { annotations = nil }
    do { form = try await session.viewer.form(for: session.document) }
    catch PDFError.Code.unsupported { form = nil }

    return (annotations, form)
  }
}

/// For one document and one destination. Writes the supplied PDF unchanged.
/// The standard download command supplies an incremental PDF.
/// Only UnsavedChanges.save can clear the app's change indicator.
struct TrackedSaver: ViewerFileSaver {
  let documentID: String
  let destination: URL

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    guard context.kind == .document, context.documentId == documentID else {
      throw PDFError(.unsupported, detail: "Expected this document")
    }
    try file.bytes.write(to: destination, options: .atomic)
    return .saved
  }
}
