// Take one command out everywhere, and show the ones a user may not run as disabled.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().scope(["doc.open", "doc.render", "doc.annotate.read"])
    .interaction().annotation().commands().standardCommands([.annotation, .interaction, .document]))
try await viewer.start()
let document = try await viewer.open(data)
// snippet.show
let commands = try await viewer.commands()
try await commands.disableCommand("tool:square")
try await commands.updateSettings(CommandsSettingsPatch(notAllowed: .disable))

for id in ["tool:square", "document:download"] {
  if let refusal = try await commands.refusal(id, document: document) {
    print("\(id): \(refusal.reason), \(refusal.message)")
  }
}
// snippet.hide
try await viewer.destroy()
