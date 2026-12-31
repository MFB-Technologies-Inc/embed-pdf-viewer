// Look at a document's opening action, ask the policy about it, and run it.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(
  ViewerConfigBuilder().stage(StageConfig()).interaction()
    .actions(ActionsConfig(openSequence: .off)))  // or the viewer runs it a second time
try await viewer.start()
let document = try await viewer.open(data)
let actions = try await viewer.actions(for: document)

// Call this from a Next Page button.
func nextPage(using actions: ActionsCapability) async throws {
  if try await actions.canExecuteNamed("NextPage") {
    let result = try await actions.executeNamed("NextPage")
    print(result.status)
  }
}

if let tree = try await actions.actionTree(for: .document(event: .open)) {
  print("starts with", tree.rootType() ?? "nothing")
  let context = ActionContext(origin: .lifecycle, source: .document, event: .document(event: .open))
  if try await actions.canExecute(tree, context: context) {
    let result = try await actions.execute(tree, context: context)
    print(result.status, result.nodes.map { "\($0.nodeType): \($0.status)" })
  }
}
// snippet.hide
try await viewer.destroy()
