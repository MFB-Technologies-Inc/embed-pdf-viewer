// Run a document's page actions in an app that draws the pages itself, without the stage plugin.

import EmbedPDF
import Foundation

/// Pass the current page and all visible pages before and after scrolling.
func pagesChanged(
  from old: PageRef?, visibleBefore: [PageRef],
  to new: PageRef?, visibleNow: [PageRef], in actions: ActionsCapability
) async throws {
  var triggers: [ActionTrigger] = []
  if old != new, let old { triggers.append(.page(event: .close, page: old)) }
  for page in visibleBefore where !visibleNow.contains(page) {
    triggers.append(.page(event: .invisible, page: page))
  }
  for page in visibleNow where !visibleBefore.contains(page) {
    triggers.append(.page(event: .visible, page: page))
  }
  if old != new, let new { triggers.append(.page(event: .open, page: new)) }

  for trigger in triggers {
    // Never throws for an action that failed: the result says so.
    let result = try await actions.dispatch(trigger)
    print("Page trigger:", result.status, result.diagnostics.map(\.code))
    for step in result.steps { print("Page action:", step.result.status, step.result.diagnostics.map(\.code)) }
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().actions(ActionsConfig(openSequence: .off)))
try await viewer.start()
let document = try await viewer.open(data)
let actions = try await viewer.actions(for: document)
let pages = try await viewer.pages(of: document).map(\.page)
try await pagesChanged(
  from: nil, visibleBefore: [], to: pages.first, visibleNow: Array(pages.prefix(2)), in: actions)

try await viewer.destroy()
