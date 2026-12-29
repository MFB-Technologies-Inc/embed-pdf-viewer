// Keep a list of what was drawn, changed and deleted since the document was opened, with each annotation's author.

import EmbedPDF
import SwiftUI

struct ActivityList: View {
  let annotations: AnnotationCapability
  @State private var entries: [String] = []

  var body: some View {
    List(entries.indices, id: \.self) { Text(entries[$0]) }
      .task { await follow() }
  }

  private func follow() async {
    // `.deleted` names refs only, so remember what each one was.
    var known: [AnnotationRef: String] = [:]
    let events = annotations.events
    try? await annotations.whenSynced()
    for info in (try? await annotations.list()) ?? [] { known[info.annotationRef] = title(of: info) }

    for await event in events {
      switch event {
      case let .created(event):
        let title = title(of: event.annotationInfo)
        known[event.annotationInfo.annotationRef] = title
        entries.append("Added: \(title)")
      case let .updated(event):
        entries.append("Changed: \(title(of: event.annotationInfo))")
      case let .deleted(event):
        // The deleted annotation comes first, then the replies and the popup that went with it.
        guard let ref = event.refs.first else { continue }
        entries.append("Deleted: \(known[ref] ?? "an annotation")")
      default: break
      }
    }
  }

  private func title(of info: AnnotationInfo) -> String {
    "\(info.subtype.rawValue) by \(info.author ?? "someone")"
  }
}
