// Follow an outline item, and do the parts that are left to your app.

import EmbedPDF
import Foundation

@MainActor
func follow(
  _ item: OutlineItemRef, in outline: OutlineCapability, pages: PageNavigator,
  askToOpen: (URL) -> Void
) async throws {
  switch try await outline.activate(item) {
  case .revealed, .dispatched, .openedUri, .none:
    break  // The view moved, an action was dispatched, an address was queued or there's no target.
  case let .uri(uri):
    // The PDF wrote this address, so open only the kinds a reader expects.
    if let url = URL(string: uri), ["http", "https", "mailto"].contains(url.scheme?.lowercased()) {
      askToOpen(url)
    }
  case .named("NextPage"): try await pages.nextPage()
  case .named("PrevPage"): try await pages.previousPage()
  case .named("FirstPage"): try await pages.goToFirstPage()
  case .named("LastPage"): try await pages.goToLastPage()
  case .named, .destination, .reported:
    print("This item can't be followed here")
  }
}
