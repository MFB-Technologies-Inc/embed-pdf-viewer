// Register a command of your own, run it, then turn it off with its category.

import EmbedPDF
import Foundation

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().stage(StageConfig()).commands().standardCommands([.stage]))
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")
guard document.status == .ready else {
  throw PDFError(.notReady, detail: "Open an unlocked PDF for this example")
}
let commands = try await viewer.commands()

do {
  // snippet.define
  // The hooks run on the viewer's kernel thread, so they answer from what they're given.
  let approve = CommandDefinition(
    id: "review:approve",
    labelKey: "Approve",
    icon: "checkmark.seal",
    shortcuts: ["Mod+Shift+A"],
    categories: ["review"],
    handler: CommandHandler(
      run: { context in
        guard let id = context.documentId, let target = try await viewer.document(id: id),
          target.status == .ready else { throw PDFError(.notFound, detail: "No document ready") }
        print("Approval requested for", target.id)
      },
      enabled: { $0.documentId != nil }))

  let registration = try await commands.register(approve)
  defer { registration.unregister() }

  switch try await commands.execute("review:approve", document: document) {
  case .executed: print("Ran")
  case let .rejected(reason): print("Refused:", reason)
  }
  // snippet.end

  // snippet.off
  try await commands.disableCategory("review")
  if let refusal = try await commands.refusal("review:approve", document: document) {
    print(refusal.reason)  // Show refusal.message in your interface.
  }
  try await commands.enableCategory("review")
  // snippet.end

  // snippet.replace
  let bigger = CommandDefinition(
    id: "zoom:in", labelKey: "Bigger", shortcuts: ["Mod+="],
    handler: CommandHandler(run: { context in
      guard let id = context.documentId, let target = try await viewer.document(id: id),
        target.status == .ready else { throw PDFError(.notFound, detail: "No document ready") }
      let zoom = try await viewer.pageZoom(for: target)
      guard try await zoom.canZoomIn() else {
        throw PDFError(.invalidInput, detail: "Already at maximum zoom")
      }
      try await zoom.zoomIn()
    }))
  let replacement = try await commands.register(bigger, replace: true)
  defer { replacement.unregister() }  // Restore the standard command on exit.
  switch try await commands.execute("zoom:in", document: document) {
  case .executed: print("Zoom command ran")
  case let .rejected(reason): print("Refused:", reason)
  }
  // snippet.end
}
// snippet.hide
try await viewer.destroy()
