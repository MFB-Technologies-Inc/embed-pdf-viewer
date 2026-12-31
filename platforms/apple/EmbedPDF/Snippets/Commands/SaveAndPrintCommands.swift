import EmbedPDF

func replaceFileCommands(
  in viewer: PDFViewer,
  save: @escaping @Sendable (DocumentInfo) async throws -> Bool,
  printDocument: @escaping @Sendable (DocumentInfo) async throws -> Void
) async throws -> [Registration] {
  let commands = try await viewer.commands()
  @Sendable func target(_ context: CommandContext) async throws -> DocumentInfo {
    guard let id = context.documentId, let document = try await viewer.document(id: id),
      document.status == .ready else {
      throw PDFError(.notFound, detail: "No document to use")
    }
    return document
  }

  let download = CommandDefinition(
    id: "document:download", labelKey: "Save to my files", icon: "folder", shortcuts: ["Mod+S"],
    handler: CommandHandler(
      run: { context in
        let document = try await target(context)
        guard try await viewer.canDownload(document) else {
          throw PDFError(.permissionDenied, detail: "Download is unavailable")
        }
        guard try await save(document) else {
          throw PDFError(.operationFailed, detail: "Check for outstanding edits before closing")
        }
      }, enabled: { $0.documentId != nil }))
  let printCommand = CommandDefinition(
    id: "document:print", labelKey: "Print", icon: "printer", shortcuts: ["Mod+P"],
    handler: CommandHandler(
      run: { context in
        let document = try await target(context)
        guard try await viewer.allows(.print, in: document) else {
          throw PDFError(.permissionDenied, detail: "Printing is unavailable")
        }
        try await printDocument(document)
      }, enabled: { $0.documentId != nil }))

  let first = try await commands.register(download, replace: true)
  do {
    return [first, try await commands.register(printCommand, replace: true)]
  } catch {
    first.unregister()
    throw error
  }
}
