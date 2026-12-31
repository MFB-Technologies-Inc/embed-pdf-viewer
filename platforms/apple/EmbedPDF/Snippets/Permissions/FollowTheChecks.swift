// Show the drawing tools and the Delete button only while the person may use them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class AnnotationActions {
  let session: PDFReaderModel.Session
  var busy = false
  var result: String?

  init(session: PDFReaderModel.Session) { self.session = session }
}

struct AnnotationButtons: View {
  let actions: AnnotationActions
  var body: some View {
    Controls(actions: actions).id(ObjectIdentifier(actions.session.reader))
  }

  private struct Controls: View {
    let actions: AnnotationActions
    var session: PDFReaderModel.Session { actions.session }
    enum Action: Equatable { case draw(ToolID), delete(AnnotationRef) }
    @State private var tools: [ToolID] = []
    @State private var target: AnnotationRef?
    @State private var failure: String?

    var body: some View {
      HStack {
        if tools.contains(.square) { Button("Square") { start(.draw(.square)) } }
        if tools.contains(.ink) { Button("Draw") { start(.draw(.ink)) } }
        if let target { Button("Delete", role: .destructive) { start(.delete(target)) } }
        if let message = failure ?? actions.result { Text(message) }
      }
      .disabled(actions.busy)
      .task {
        let revisions = session.viewer.observeStateRevisions()
        guard await read() else { return }
        for await _ in revisions {
          guard await read() else { return }
        }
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
        failure = nil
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

    private func start(_ request: Action) {
      guard !actions.busy else { return }
      actions.busy = true
      actions.result = nil
      Task { await perform(request) }
    }

    private func perform(_ request: Action) async {
      defer { actions.busy = false }
      failure = nil
      do {
        try Task.checkCancellation()
        switch request {
        case let .draw(id):
          let interaction = try await session.viewer.interaction(for: session.document)
          guard try await interaction.canUseTool(id), !Task.isCancelled else { throw CancellationError() }
          try await interaction.activateTool(id)
          if try await interaction.activeToolID() != id { actions.result = "Check the active tool." }
        case let .delete(ref):
          let annotations = try await session.viewer.annotations(for: session.document)
          guard try await annotations.selected().map(\.annotationRef) == [ref],
            try await annotations.canDelete(ref), try await session.viewer.hasDocument(id: session.document.id)
          else { throw CancellationError() }
          try await annotations.delete(ref)
          actions.result = "Check the selection after deletion."
        }
      } catch {
        actions.result = "Check the selection and active tool before retrying."
      }
    }
  }
}
