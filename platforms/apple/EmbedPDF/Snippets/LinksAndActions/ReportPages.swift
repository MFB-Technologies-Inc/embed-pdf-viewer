// Run a document's page actions in an app that draws the pages itself, without the stage plugin.

import EmbedPDF
import Foundation

/// Call it when another page becomes the one on screen. `old` is `nil` for the first page.
func pageChanged(from old: PageRef?, to new: PageRef, in actions: ActionsCapability) async throws {
  var triggers: [ActionTrigger] = []
  if let old {
    triggers += [.page(event: .close, page: old), .page(event: .invisible, page: old)]
  }
  triggers += [.page(event: .visible, page: new), .page(event: .open, page: new)]

  for trigger in triggers {
    // Never throws for an action that failed: the result says so.
    let result = try await actions.dispatch(trigger)
    for step in result.steps { print("ran a page action:", step.result.status) }
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().actions(ActionsConfig(openSequence: .off)))
try await viewer.start()
let document = try await viewer.open(data)
let actions = try await viewer.actions(for: document)
let pages = try await viewer.pages(of: document).map(\.page)
try await pageChanged(from: nil, to: pages[0], in: actions)
if pages.count > 1 { try await pageChanged(from: pages[0], to: pages[1], in: actions) }
try await viewer.destroy()
