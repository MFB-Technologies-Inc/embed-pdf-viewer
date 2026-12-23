// Keep an unsaved-changes flag from the document's change events.

import EmbedPDF
import EmbedPDFModels
import Foundation
import Observation

@MainActor
@Observable
final class UnsavedChanges {
  /// Whether a change was reported since the last save. Before closing, ask `needsSaving(_:)`.
  private(set) var hasChanges = false

  // Run it in one task for as long as the document is open.
  func observe(_ session: PDFReaderModel.Session) async throws {
    let (viewer, document) = (session.viewer, session.document)
    let annotations = try await viewer.annotations(for: document).events
    let form = try await viewer.form(for: document).events
    let documents = viewer.documentEvents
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

  /// Counts what no event has reported yet too: typing in a form field, and a shape that waits for
  /// its next click.
  func needsSaving(_ session: PDFReaderModel.Session) async -> Bool {
    if hasChanges { return true }
    if let form = session.form,
      session.pages.flatMap({ form.items(on: $0.page) }).contains(where: { form.draft(for: $0) != nil })
    {
      return true
    }
    let annotations = try? await session.viewer.annotations(for: session.document)
    return (try? await annotations?.drafts.hasCreationAwaitingClick()) ?? false
  }

  func save(_ session: PDFReaderModel.Session, to url: URL) async throws {
    // A save leaves out the text in an open form field unless it's committed first.
    await session.form?.commitDrafts()
    let hadChanges = hasChanges
    // Cleared first, so a change made while the save runs sets it again.
    hasChanges = false
    do {
      try await session.viewer.save(session.document).write(to: url, options: .atomic)
    } catch {
      hasChanges = hasChanges || hadChanges
      throw error
    }
  }
}
