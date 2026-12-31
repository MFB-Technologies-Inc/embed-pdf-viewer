// Show Done and Cancel while a polygon or polyline is being drawn.

import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI

struct ShapeButtons: View {
  let session: PDFReaderModel.Session
  @State private var draft: AnnotationCreationDraft?

  private struct Details: Decodable { let canFinish: Bool }

  var body: some View {
    HStack {
      if let draft {
        Button("Cancel") { run(draft) { try await $0.cancel() } }
        if let details = try? JSONDecoder().decode(Details.self, from: Data(draft.draftJson.utf8)), details.canFinish {
          Button("Done") {
            run(draft) { drafts in
              if try await drafts.finishCreationDraft() == nil { print("No shape created") }
            }
          }
        }
      }
    }
    .task(id: session.document.id) { await follow() }
  }

  private func follow() async {
    draft = nil
    guard let annotations = try? await session.viewer.annotations(for: session.document) else { return }
    let events = annotations.events
    let current = try? await annotations.drafts.creationDraft()
    guard !Task.isCancelled else { return }
    draft = current
    for await event in events {
      if case let .draftChanged(next) = event { draft = next }
    }
  }

  private func run(
    _ expected: AnnotationCreationDraft, _ action: @escaping (AnnotationDraftsCapability) async throws -> Void
  ) {
    Task {
      do {
        let drafts = try await session.viewer.annotations(for: session.document).drafts
        guard try await drafts.creationDraft() == expected else { return }
        try await action(drafts)
      } catch {
        print("The shape wasn't finished:", error)
      }
    }
  }
}
