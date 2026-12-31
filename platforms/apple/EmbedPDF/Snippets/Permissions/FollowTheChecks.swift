// Show the drawing tools and the Delete button only while the person may use them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AnnotationButtons: View {
  let session: PDFReaderModel.Session
  var body: some View {
    Controls(session: session).id(ObjectIdentifier(session.reader))
  }

  private struct Controls: View {
    let session: PDFReaderModel.Session
    enum Action: Equatable { case draw(ToolID), delete(AnnotationRef) }
    @State private var tools: [ToolID] = []
    @State private var target: AnnotationRef?
    @State private var action: Action?
    @State private var failure: String?

    var body: some View {
      HStack {
        if tools.contains(.square) { Button("Square") { action = .draw(.square) } }
        if tools.contains(.ink) { Button("Draw") { action = .draw(.ink) } }
        if let target { Button("Delete", role: .destructive) { action = .delete(target) } }
        if let failure { Text(failure) }
      }
      .disabled(action != nil)
      .task {
        let revisions = session.viewer.observeStateRevisions()
        guard await read() else { return }
        for await _ in revisions {
          guard await read() else { return }
        }
      }
      .task(id: action) {
        guard let action else { return }
        await perform(action)
      }
    }

    private func read() async -> Bool {
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        let interaction = try await session.viewer.interaction(for: session.document)
        var available: [ToolID] = []
        if try await annotations.canCreate() {
          for id in [ToolID.square, .ink] {
            if try await interaction.canUseTool(id) { available.append(id) }
          }
        }
        let selection = try await annotations.selected()
        var deletable: AnnotationRef?
        if selection.count == 1, let ref = selection.first?.annotationRef,
          try await annotations.canDelete(ref) { deletable = ref }
        guard !Task.isCancelled else { return false }
        tools = available
        target = deletable
        return true
      } catch {
        if !Task.isCancelled {
          tools = []
          target = nil
          failure = "Controls unavailable."
        }
        return false
      }
    }

    private func perform(_ request: Action) async {
      defer { action = nil }
      failure = nil
      do {
        try Task.checkCancellation()
        switch request {
        case let .draw(id):
          let interaction = try await session.viewer.interaction(for: session.document)
          guard try await interaction.canUseTool(id), !Task.isCancelled else { return }
          try await interaction.activateTool(id)
          if try await interaction.activeToolID() != id { failure = "Check the active tool." }
        case let .delete(ref):
          let annotations = try await session.viewer.annotations(for: session.document)
          guard try await annotations.selected().map(\.annotationRef) == [ref],
            try await annotations.canDelete(ref), !Task.isCancelled else { return }
          try await annotations.delete(ref)
        }
      } catch {
        if !Task.isCancelled { failure = "Check the selection and active tool before retrying." }
      }
    }
  }
}
