// Hear every link the user follows, for your analytics.

import EmbedPDF

/// Runs until the document closes or the task is cancelled. Start it right after the open.
func reportFollowedLinks(_ link: LinkCapability, record: (_ targetJSON: String) async -> Void) async {
  for await event in link.events {
    // The other case, `.loaded`, says a page's links were read.
    guard case .activated(let followed) = event else { continue }
    await record(followed.targetJson)
  }
}
