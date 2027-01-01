// Run a document's actions under a stricter policy, and handle the ones that need your app.

import EmbedPDF
import Foundation

/// Your app's own dialog goes here.
@MainActor func ask(_ message: String) { print("Show the dialog.") }
/// And your app's own printing here.
@MainActor func printDocument() { print("printing") }

/// Called on the viewer's kernel thread: hand the work to the main actor and return.
final class ActionUI: ActionUiHandler {
  func openUri(uri: String, options: ActionUriOptions) {
    // Always a whole address, with http, https, mailto or tel. The PDF still wrote it, so ask.
    guard let url = URL(string: uri) else { return }
    Task { @MainActor in ask("Open \(url)?") }
  }
  func print(context: ActionUiContext?) {
    // No context: a Print action that the `print` row let through. Otherwise a script asks, whatever
    // the row says, so check that a person set it off.
    guard context.map({ $0.origin == .user && $0.phase == .user }) ?? true else { return }
    Task { @MainActor in printDocument() }
  }
  func alert(message: String, options: ActionAlertOptions) {
    // Drop what nobody asked for, such as an alert as the document opens. In the `.boot` phase
    // it's a start-up script talking, whatever the user did to start it.
    guard options.origin == .user, options.phase == .user else { return }
    Task { @MainActor in ask(message) }
  }
  func gotoPage(page: Double, context: ActionUiContext) {}
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(
  ViewerConfigBuilder().stage(StageConfig()).interaction().link()
    .actions(
      ActionsConfig(
        // Nothing submits at all. The other rows keep their defaults: a web address or a Print action
        // needs a click. A script's own print() isn't asked here, so the handler above checks it.
        policy: ActionPolicyPatch(submitForm: PartialActionPolicyRow(user: .block)),
        openSequence: .off)))
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")

let actions = try await viewer.actions(for: document)
_ = try await actions.setUIHandler(ActionUI(), support: ActionUiSupport(gotoPage: false))

let events = actions.events
let link = try await viewer.link(for: document)
guard let page = try await viewer.pages(of: document).first?.page else {
  throw PDFError(.notReady, detail: "No page available.")
}
try await link.ensureLoaded(page)
if let item = try await link.links(on: page).last, case .dispatched = try await link.activate(item) {
  // Only a link that ran actions reports them. Any other is done when `activate` returns.
  for await event in events {
    if case let .executed(event) = event {
      for node in event.result.nodes { print(node.nodeType, node.status) }
      break
    }
  }
}

try await viewer.destroy()
