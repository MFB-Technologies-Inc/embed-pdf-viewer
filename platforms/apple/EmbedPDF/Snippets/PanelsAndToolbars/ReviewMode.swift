import EmbedPDF
import EmbedPDFModels
import Foundation

@MainActor
func registerReview(
  in session: PDFReaderModel.Session,
  enter: @escaping @MainActor @Sendable (ObjectIdentifier) async throws -> Void
) async throws -> Registration {
  let viewer = session.viewer
  let id = session.document.id
  let reader = ObjectIdentifier(session.reader)
  let commands = try await viewer.commands()
  return try await commands.register(CommandDefinition(
    id: "mode:review", labelKey: "Review",
    handler: CommandHandler(
      run: { context in
        guard context.documentId == id,
          try await viewer.document(id: id)?.status == .ready
        else { throw PDFError(.notFound, detail: "Review needs the open document") }
        try await enter(reader)
      },
      active: { context in
        let data = Data(context.appStateJson.utf8)
        let state = try? JSONDecoder().decode([String: Bool].self, from: data)
        return context.documentId == id && state?[id] == true
      },
      visible: { $0.documentId == id })))
}
