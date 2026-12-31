import EmbedPDF
import EmbedPDFModels
import Foundation

struct ModeState: Codable {
  let documentID: String
  let reviewing: Bool

  func publish(to commands: CommandsCapability) async throws {
    try await commands.setAppState(JSONEncoder().encode(self))
  }
}

@MainActor
func registerReview(
  in session: PDFReaderModel.Session,
  enterReview: @escaping @MainActor @Sendable (ObjectIdentifier, DocumentInfo) async throws -> Void
) async throws -> Registration {
  let viewer = session.viewer
  let document = session.document
  let readerID = ObjectIdentifier(session.reader)
  let commands = try await viewer.commands()
  let definition = CommandDefinition(
    id: "mode:review", labelKey: "Review",
    handler: CommandHandler(
      run: { context in
        guard context.documentId == document.id,
          let current = try await viewer.document(id: document.id), current.status == .ready
        else { throw PDFError(.notFound, detail: "Review needs an open document") }
        try await enterReview(readerID, current)
        try await ModeState(documentID: current.id, reviewing: true).publish(to: commands)
      },
      active: { context in
        let data = Data(context.appStateJson.utf8)
        guard let state = try? JSONDecoder().decode(ModeState.self, from: data) else { return false }
        return state.documentID == context.documentId && state.reviewing
      },
      visible: { $0.documentId == document.id }))
  return try await commands.register(definition)
}
