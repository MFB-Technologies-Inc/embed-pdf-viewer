// Render previews of your own again when their pages change.

import EmbedPDF
import Observation

@MainActor
@Observable
final class PagePreviews {
  private(set) var images: [PageRef: RenderedPage] = [:]
  @ObservationIgnored private let render: RenderCapability

  init(render: RenderCapability) { self.render = render }

  /// Run it in a task for as long as the previews show.
  func follow(_ pages: [PageRef]) async {
    // Subscribed first, so a change during the first renders isn't missed.
    let events = render.events
    for page in pages { await draw(page) }
    for await event in events {
      // The scope says whether the page, its annotations or its fields changed.
      guard case let .invalidated(changed, _) = event else { continue }
      for page in changed where pages.contains(page) { await draw(page) }
    }
  }

  private func draw(_ page: PageRef) async {
    // The old image stays until the new one is there.
    if let image = try? await render.renderPage(page, options: RenderPageOptions(width: 400)) {
      images[page] = image
    }
  }
}
