// Change one rule of the policy, and see what the same action does for a click and as a document opens.

// snippet.hide
import EmbedPDF
import Foundation

final class Quiet: ActionUiHandler {
  func openUri(uri: String, options: ActionUriOptions) { Swift.print("Address requested", options.origin) }
  func print(context: ActionUiContext?) { Swift.print("printed") }
  func alert(message: String, options: ActionAlertOptions) {}
  func gotoPage(page: Double, context: ActionUiContext) {}
}

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().stage(StageConfig()).interaction().actions(ActionsConfig(openSequence: .off)))
try await viewer.start()
let document = try await viewer.open(data)
let actions = try await viewer.actions(for: document)
_ = try await actions.setUIHandler(Quiet())
// snippet.show
// snippet.log
let log = Task { [events = actions.events] in
  for await event in events {
    if case let .diagnosticReported(report) = event {
      print("Didn't run:", report.action ?? "an action", report.code)
    }
  }
}
// snippet.end

// snippet.rule
try await actions.updatePolicy(ActionPolicyPatch(uri: PartialActionPolicyRow(user: .block)))

let link = try PdfActionTree.decode(
  json: #"{"root":{"type":"uri","subtype":"URI","uri":"https://example.com","isMap":false,"next":[]},"incomplete":false,"warnings":[]}"#)
for origin in [ActionOrigin.user, .lifecycle] {
  let context = ActionContext(origin: origin, source: .api, event: .activate)
  let result = try await actions.execute(link, context: context)
  print(origin, result.status, result.nodes.map(\.status), result.diagnostics.map(\.code))
}
// snippet.end
// snippet.hide
for name in ["NextPage", "Print", "GoBack"] {
  print(name, try await actions.canExecuteNamed(name), try await actions.executeNamed(name))
}
try await actions.updatePolicy(ActionPolicyPatch(uri: PartialActionPolicyRow(lifecycle: .adapter)))
print(try await actions.execute(link, context: ActionContext(origin: .lifecycle, source: .api, event: .activate)).status)
try await Task.sleep(for: .milliseconds(200))
log.cancel()
try await viewer.destroy()
