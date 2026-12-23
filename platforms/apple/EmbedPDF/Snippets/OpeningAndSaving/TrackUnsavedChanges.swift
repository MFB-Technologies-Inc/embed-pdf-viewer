// Keep an unsaved-changes flag from the document's change events.

import EmbedPDF
import Foundation
import Observation

@MainActor
@Observable
final class UnsavedChanges {
  private(set) var hasChanges = false

  // Run it in one task for as long as the document is open.
  func observe(_ document: DocumentInfo, in viewer: PDFViewer) async throws {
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

  func save(_ document: DocumentInfo, in viewer: PDFViewer, to url: URL) async throws {
    let hadChanges = hasChanges
    // Cleared first, so a change made while the save runs sets it again.
    hasChanges = false
    do {
      try await viewer.save(document).write(to: url, options: .atomic)
    } catch {
      hasChanges = hasChanges || hadChanges
      throw error
    }
  }
}
