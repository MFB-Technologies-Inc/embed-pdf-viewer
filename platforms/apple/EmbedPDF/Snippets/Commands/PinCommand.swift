import EmbedPDF
import EmbedPDFModels
import Foundation

private struct PinState: Codable {
  let document: String
  let available: Bool
  let allowed: Bool
  let selected: Bool

  static func read(_ context: CommandContext) -> Self? {
    let data = Data(context.appStateJson.utf8)
    guard let state = try? JSONDecoder().decode(Self.self, from: data),
      state.document == context.documentId else { return nil }
    return state
  }
}

@MainActor
func followPin(
  in session: PDFReaderModel.Session,
  activate: @escaping @MainActor @Sendable () async throws -> Void
) async throws {
  let viewer = session.viewer
  let document = session.document
  let commands = try await viewer.commands()
  let tools = try await viewer.interaction(for: document)
  let definition = CommandDefinition(
    id: "tool:pin", labelKey: "Pin", shortcuts: ["Mod+Shift+K"], categories: ["tool"],
    handler: CommandHandler(
      run: { context in
        guard context.documentId == document.id else {
          throw PDFError(.permissionDenied, detail: "Pin is unavailable here")
        }
        try await activate()
      },
      enabled: { PinState.read($0)?.allowed == true },
      active: { PinState.read($0)?.selected == true },
      visible: { PinState.read($0)?.available == true }))

  func refresh() async throws {
    let state = try await PinState(
      document: document.id, available: tools.hasTool("pin"),
      allowed: tools.canUseTool("pin"), selected: tools.activeToolID() == "pin")
    try Task.checkCancellation()
    try await commands.setAppState(JSONEncoder().encode(state))
  }

  try Task.checkCancellation()
  let events = tools.events
  try await refresh()
  try Task.checkCancellation()
  let registration = try await commands.register(definition)
  defer { registration.unregister() }
  for await event in events {
    if case .toolChanged = event { try await refresh() }
  }
}
