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
  /// The newest save, which the next one waits for.
  private var lastSave: Task<Bool, any Error>?

  // Run it in one task for as long as the document is open.
  func observe(_ session: PDFReaderModel.Session) async throws {
    let id = session.document.id
    let (annotations, form) = await plugins(of: session)
    let (annotationEvents, formEvents) = (annotations?.events, form?.events)
    let documentEvents = session.viewer.documentEvents
    let historyEvents = try? await session.viewer.history(for: session.document).events
    try await annotations?.refresh()
    try await form?.refresh()
    saved = try await contents(of: session)
    async let annotationChanges: Void = watch(annotationEvents) { event in
      switch event {
      case .created, .updated, .deleted, .reordered: true
      default: false
      }
    }
    async let formChanges: Void = watch(formEvents) { event in
      switch event {
      case .valueChanged, .fieldCreated, .fieldUpdated, .fieldDeleted: true
      default: false
      }
    }
    async let pageChanges: Void = watch(documentEvents) { event in
      if case .pagesChanged(id) = event { true } else { false }
    }
    // An undo or redo doesn't always send the event the edit sent.
    async let undoneChanges: Void = watch(historyEvents) { event in
      if case .undone = event { true } else { false }
    }
    _ = await (annotationChanges, formChanges, pageChanges, undoneChanges)
  }

  private func watch<Event: Sendable>(
    _ events: AsyncStream<Event>?, isChange: @Sendable (Event) -> Bool
  ) async {
    guard let events else { return }
    for await event in events where isChange(event) { hasChanges = true }
  }

  /// Call it after a change that sends no change event, such as `FormCapability.repair()`.
  func noteChange() { hasChanges = true }

  /// Finishes what's still being typed or drawn, which no event has reported yet, and looks again.
  /// Throws `permissionDenied` where the document can't be saved.
  func needsSaving(_ session: PDFReaderModel.Session) async throws -> Bool {
    if hasChanges { return true }
    await session.form?.commitDrafts()
    // The bytes aren't used. A save waits for an edit that's still running, the last pen stroke and the
    // text of a text box.
    _ = try await session.viewer.save(session.document)
    if try await isUnfinished(session) { return true }
    let isSame = try await contents(of: session) == saved
    // What the save waited for can have set the flag by now, so answer with that.
    if !isSame { hasChanges = true }
    return hasChanges
  }

  /// `false` when the file is written without something: form text that didn't get in, or a callout or
  /// distance line that waits for its next click. Tell the user before you close.
  ///
  /// Saves run one after another, so an older one can't finish last and replace a newer file. One that has
  /// been asked for runs to its end, even when the task that asked is cancelled.
  func save(_ session: PDFReaderModel.Session, to url: URL) async throws -> Bool {
    let earlier = lastSave
    let save = Task {
      _ = await earlier?.result
      return try await write(session, to: url)
    }
    lastSave = save
    return try await save.value
  }

  private func write(_ session: PDFReaderModel.Session, to url: URL) async throws -> Bool {
    // A save leaves out the text in an open form field and a polygon still being clicked.
    await session.form?.commitDrafts()
    // Keep drawing paused until the save ends. Only a polygon or polyline has this anchor.
    if let drafts = await plugins(of: session).annotations?.drafts,
      let shape = try await drafts.creationDraft()
    {
      struct Shape: Decodable { let canFinish: Bool }
      let state = try JSONDecoder().decode(Shape.self, from: Data(shape.draftJson.utf8))
      if state.canFinish { _ = try await drafts.finishCreationDraft() }
    }
    let hadChanges = hasChanges
    // Cleared first, so a change made while the save runs sets it again.
    hasChanges = false
    do {
      // Read first too: a change that lands during the save may not be in the file.
      let current = try await contents(of: session)
      try await session.viewer.save(session.document).write(to: url, options: .atomic)
      saved = current
    } catch {
      hasChanges = hasChanges || hadChanges
      throw error
    }
    return try await !isUnfinished(session)
  }

  private func isUnfinished(_ session: PDFReaderModel.Session) async throws -> Bool {
    if let form = session.form {
      // Text that was refused, or whose write failed, goes back in its box. It's dropped when its page
      // has scrolled away, and then only these two still tell. `session.pages` lacks pages added since the open.
      let pages = try await session.viewer.pages(of: session.document)
      let drafts = pages.flatMap { form.items(on: $0.page) }.compactMap { form.draft(for: $0) }
      if form.lastRejection != nil || form.error != nil || !drafts.isEmpty { return true }
    }
    return try await plugins(of: session).annotations?.drafts.hasCreationAwaitingClick() ?? false
  }

  /// The whole form, not only its events: a change to a field's box or the calculation order, and an undo or
  /// redo that brings a field back, send no change event.
  private func contents(of session: PDFReaderModel.Session) async throws -> [String] {
    let (annotations, form) = await plugins(of: session)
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
  ) async -> (annotations: AnnotationCapability?, form: FormCapability?) {
    let annotations = try? await session.viewer.annotations(for: session.document)
    let form = try? await session.viewer.form(for: session.document)
    return (annotations, form)
  }
}

/// Clears the flag for `saveDocument(_:mode:)` and the `document:download` command too. Set it with
/// `setPlatform(_:)`, and set `open` back to `nil` before you close: a session holds the viewer.
@MainActor
final class TrackedSaver: ViewerFileSaver {
  var open: (session: PDFReaderModel.Session, url: URL, changes: UnsavedChanges)?

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    guard context.kind == .document, let open, context.documentId == open.session.document.id else {
      throw PDFError(.unsupported, detail: "Only the open document is saved here")
    }
    // Not `file.bytes`: a change can land after they were made and before this call, and the flag
    // couldn't tell. `save(_:to:)` looks at the document first and then makes the bytes again.
    guard try await open.changes.save(open.session, to: open.url) else {
      // The file is written, but without something the user typed or drew, so it doesn't count as saved.
      throw PDFError(.operationFailed, detail: "Saved without a drawing or some text that isn't finished")
    }
    return .saved
  }
}
// snippet.hide

let reader = PDFReaderModel(configure: {
  $0.form(FormConfig()).commands().standardCommands([.document])
})
await reader.open(try Data(contentsOf: URL(fileURLWithPath: "Form.pdf")))
guard case let .ready(session) = reader.phase else { fatalError("not open") }
let changes = UnsavedChanges()
let watching = Task { try await changes.observe(session) }
let saver = TrackedSaver()
let url = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).pdf")
saver.open = (session, url, changes)
try session.viewer.setPlatform(saver)
try await Task.sleep(for: .milliseconds(300))
let form = try await session.viewer.form(for: session.document)
guard let text = try await form.fields().first(where: { $0.name == "billing.name" }) else {
  throw PDFError(.notFound, detail: "Missing billing.name")
}
for (value, viaCommand) in [("One", false), ("Two", true)] {
  _ = try await form.setValue(.value(value: value), for: text.fieldRef)
  try await Task.sleep(for: .milliseconds(100))
  print("changed:", changes.hasChanges)
  if viaCommand {
    _ = try await session.viewer.commands().execute("document:download", document: session.document)
  } else {
    print(try await session.viewer.saveDocument(session.document))
  }
  print("after the save:", changes.hasChanges, try await changes.needsSaving(session))
}
watching.cancel()
saver.open = nil
try await session.viewer.destroy()
