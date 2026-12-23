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
  /// The annotations and form values at the last save.
  private var saved: [String] = []

  // Run it in one task for as long as the document is open.
  func observe(_ session: PDFReaderModel.Session) async throws {
    let (viewer, document) = (session.viewer, session.document)
    let annotations = try await viewer.annotations(for: document).events
    let form = try await viewer.form(for: document).events
    let documents = viewer.documentEvents
    try await viewer.annotations(for: document).refresh()
    try await viewer.form(for: document).refresh()
    saved = try await contents(of: session)
    async let annotationChanges: Void = watch(annotations) { event in
      switch event {
      case .created, .updated, .deleted, .reordered: true
      default: false
      }
    }
    async let formChanges: Void = watch(form) { event in
      switch event {
      case .valueChanged, .fieldCreated, .fieldUpdated, .fieldDeleted, .groupsChanged: true
      default: false
      }
    }
    async let pageChanges: Void = watch(documents) { event in
      if case .pagesChanged(document.id) = event { true } else { false }
    }
    _ = await (annotationChanges, formChanges, pageChanges)
  }

  private func watch<Event: Sendable>(
    _ events: AsyncStream<Event>, isChange: @Sendable (Event) -> Bool
  ) async {
    for await event in events where isChange(event) { hasChanges = true }
  }

  /// Finishes what's still being typed or drawn, which no event has reported yet, and looks again.
  func needsSaving(_ session: PDFReaderModel.Session) async throws -> Bool {
    if hasChanges { return true }
    await session.form?.commitDrafts()
    // The bytes aren't used. A save waits for the last pen stroke and the text of a text box.
    _ = try await session.viewer.save(session.document)
    if try await isUnfinished(session) { return true }
    return try await contents(of: session) != saved
  }

  /// `false` when the file is written without something: text the form refuses, or a callout or
  /// distance line that waits for its next click. Tell the user before you close.
  func save(_ session: PDFReaderModel.Session, to url: URL) async throws -> Bool {
    // A save leaves out the text in an open form field and a polygon still being clicked.
    await session.form?.commitDrafts()
    _ = try? await session.viewer.annotations(for: session.document).drafts.finishCreationDraft()
    let hadChanges = hasChanges
    // Cleared first, so a change made while the save runs sets it again.
    hasChanges = false
    do {
      try await session.viewer.save(session.document).write(to: url, options: .atomic)
      saved = try await contents(of: session)
    } catch {
      hasChanges = hasChanges || hadChanges
      throw error
    }
    return try await !isUnfinished(session)
  }

  private func isUnfinished(_ session: PDFReaderModel.Session) async throws -> Bool {
    if let form = session.form,
      session.pages.flatMap({ form.items(on: $0.page) }).contains(where: { form.draft(for: $0) != nil })
    {
      return true
    }
    return try await session.viewer.annotations(for: session.document).drafts.hasCreationAwaitingClick()
  }

  private func contents(of session: PDFReaderModel.Session) async throws -> [String] {
    let annotations = try await session.viewer.annotations(for: session.document).list()
    let form = try await session.viewer.form(for: session.document)
    return try await annotations.map(\.fieldsJSON) + [form.exportValues()]
  }
}
