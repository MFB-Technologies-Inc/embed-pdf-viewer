// Show Done and Cancel while a polygon or polyline is being drawn.

import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI

struct ShapeButtons: View {
  let session: PDFReaderModel.Session
  let perform: (@escaping @MainActor (_ submit: @MainActor () throws -> Void) async -> Void) -> Void
  let report: @MainActor (String) -> Void
  @State private var revision = 0
  @State private var draft: AnnotationCreationDraft?

  private struct Details: Decodable { let canFinish: Bool }

  var body: some View {
    // snippet.buttons
    HStack {
      if let draft {
        Button("Cancel") { run(draft) { try await $0.cancel() } }
        if let details = try? JSONDecoder().decode(Details.self, from: Data(draft.draftJson.utf8)), details.canFinish {
          Button("Done") {
            run(draft) { drafts in
              if try await drafts.finishCreationDraft() == nil { report("No shape was created.") }
            }
          }
        }
      }
    }
    // snippet.end
    .task(id: ObjectIdentifier(session.reader)) { await follow() }
  }

  private func follow() async {
    draft = nil
    guard let annotations = try? await session.viewer.annotations(for: session.document) else { return }
    let events = annotations.events
    await read(annotations.drafts)
    for await event in events {
      guard !Task.isCancelled else { return }
      if case .draftChanged = event { await read(annotations.drafts) }
    }
  }

  private func read(_ drafts: AnnotationDraftsCapability) async {
    guard !Task.isCancelled else { return }
    revision += 1
    let ticket = revision
    let current = try? await drafts.creationDraft()
    guard !Task.isCancelled, ticket == revision else { return }
    draft = current
  }

  private func run(
    _ expected: AnnotationCreationDraft, _ action: @escaping @MainActor (AnnotationDraftsCapability) async throws -> Void
  ) {
    perform { submit in
      guard let drafts = try? await session.viewer.annotations(for: session.document).drafts else {
        draft = nil
        return
      }
      do {
        if try await drafts.creationDraft() == expected {
          try submit()
          try await action(drafts)
        }
      } catch {
        if !Task.isCancelled { report(error.localizedDescription) }
      }
      await read(drafts)
    }
  }
}
