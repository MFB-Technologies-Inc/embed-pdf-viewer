// Show each link target on screen without logging it.

import EmbedPDF

/// Runs until the document closes or the task is cancelled. Start it right after the open.
func reportFollowedLinks(_ link: LinkCapability, showTarget: (_ targetJSON: String) async -> Void) async {
  for await event in link.events {
    // The other case, `.loaded`, says a page's links were read.
    guard case .activated(let followed) = event else { continue }
    await showTarget(followed.targetJson)
  }
}
