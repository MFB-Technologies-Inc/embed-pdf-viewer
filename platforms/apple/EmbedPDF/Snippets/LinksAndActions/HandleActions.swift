// Run a document's actions under a stricter policy, and handle the ones that need your app.

import EmbedPDF
import Foundation

/// Your app's own dialog goes here.
@MainActor func ask(_ message: String) { print(message) }

/// Called on the viewer's kernel thread: hand the work to the main actor and return.
final class ActionUI: ActionUiHandler {
  func openUri(uri: String, options: ActionUriOptions) {
    // Checked against http, https, mailto and tel already, except that an address
    // with no scheme, such as `example.com/page`, comes through as it is.
    let schemes = ["http", "https", "mailto", "tel"]
    var address = uri
    if !schemes.contains(where: { uri.lowercased().hasPrefix("\($0):") }) {
      address = uri.hasPrefix("//") ? "https:\(uri)" : "https://\(uri)"
    }
    guard let url = URL(string: address) else { return }
    Task { @MainActor in ask("Open \(url)?") }
  }
  func print(context: ActionUiContext?) {}
  func alert(message: String, options: ActionAlertOptions) {
    // Drop what nobody asked for, such as an alert as the document opens.
    guard options.origin == .user else { return }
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
        // Nothing opens or prints without a click, and nothing submits at all.
        policy: ActionPolicyPatch(submitForm: PartialActionPolicyRow(user: .block)),
        openSequence: .off)))
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")

let actions = try await viewer.actions(for: document)
_ = try await actions.setUIHandler(ActionUI(), support: ActionUiSupport(gotoPage: false))

let events = actions.events
let link = try await viewer.link(for: document)
let page = try await viewer.pages(of: document)[0].page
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
