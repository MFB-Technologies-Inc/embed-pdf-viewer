// Replace the standard Download and Print commands with your own label, icon and work.

import EmbedPDF
import Foundation

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().commands().standardCommands([.document]))
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")

@Sendable func store(_ bytes: Data) async throws { print("stored", bytes.count) }
@Sendable func printDocument() async throws { print("printed") }
// snippet.show
// `store` and `printDocument` are your app's own functions.
let commands = try await viewer.commands()
let registration = try await commands.register(
  [
    CommandDefinition(
      id: "document:download", labelKey: "Save to my files", icon: "folder", shortcuts: ["Mod+S"],
      handler: CommandHandler(
        run: { context in
          guard let id = context.documentId, let document = try await viewer.document(id: id) else { return }
          try await store(viewer.save(document))
        },
        enabled: { $0.documentId != nil })),
    CommandDefinition(
      id: "document:print", labelKey: "Print", icon: "printer", shortcuts: ["Mod+P"],
      handler: CommandHandler(
        run: { context in
          // The standard command hides when the user may not print. This one has to ask.
          guard let id = context.documentId, let document = try await viewer.document(id: id),
            try await viewer.allows(.print, in: document)
          else { return }
          try await printDocument()
        },
        enabled: { $0.documentId != nil })),
  ], replace: true)
// snippet.hide
for id in ["document:download", "document:print"] {
  let command = try await commands.resolve(id)
  print(command?.label ?? "", command?.visible ?? false, try await commands.execute(id))
}
registration.unregister()
print(try await commands.resolve("document:download")?.label ?? "")
try await viewer.destroy()
