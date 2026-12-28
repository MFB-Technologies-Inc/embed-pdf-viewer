// Pin a reply count to each annotation, and show an annotation's comment under the pointer.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.badge
struct PinnedReplyCount: Identifiable {
  let id: String
  let page: PageRef
  let rect: Rect
  let replies: Int
}

struct ReaderWithReplyCounts: View {
  let model: PDFReaderModel
  @State private var counts: [PinnedReplyCount] = []

  var body: some View {
    PDFReaderView(model: model) { page, session in
      if let info = session.pageInfo(for: page) {
        ForEach(counts.filter { $0.page == page.page }) { count in
          let frame = page.localRect(count.rect, info: info)
          Text("\(count.replies)")
            .font(.caption2.bold())
            .padding(5)
            .background(.yellow, in: .circle)
            .position(x: frame.maxX, y: frame.minY)
            .accessibilityLabel("\(count.replies) replies")
        }
      }
    }
    .task(id: session?.document.id) { await follow() }
  }

  private func follow() async {
    counts = []
    guard let session,
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    let events = annotations.events
    try? await annotations.refresh()
    counts = await replyCounts(annotations)
    for await event in events {
      switch event {
      case .created, .updated, .deleted, .resynced, .threadChanged:
        counts = await replyCounts(annotations)
      default: break
      }
    }
  }

  private func replyCounts(_ annotations: AnnotationCapability) async -> [PinnedReplyCount] {
    var counts: [PinnedReplyCount] = []
    for thread in (try? await annotations.threads.threads()) ?? [] where !thread.replies.isEmpty {
      guard let root = try? await annotations.get(thread.root.annotationRef) else { continue }
      counts.append(
        PinnedReplyCount(
          id: "\(root.id)", page: root.page, rect: root.rect, replies: thread.replies.count))
    }
    return counts
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
// snippet.end

// snippet.hover
struct ReaderWithHoverCards: View {
  let session: PDFReaderModel.Session
  @State private var pointer: CGPoint?
  @State private var hovered: AnnotationInfo?

  var body: some View {
    StageReaderView(model: session.reader) { page in
      if let hovered, hovered.page == page.page, let text = hovered.contents, !text.isEmpty,
        let info = session.pageInfo(for: page)
      {
        let frame = page.localRect(hovered.rect, info: info)
        Text(text)
          .padding(8)
          .background(.regularMaterial, in: .rect(cornerRadius: 8))
          .frame(maxWidth: 240, alignment: .leading)
          .fixedSize(horizontal: false, vertical: true)
          .offset(x: frame.minX, y: frame.maxY + 4)
          .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
          .allowsHitTesting(false)
      }
    }
    .onContinuousHover { phase in
      if case let .active(location) = phase { pointer = location } else { pointer = nil }
    }
    // A new position cancels the lookup for the last one.
    .task(id: pointer) { await lookUp() }
  }

  private func lookUp() async {
    guard let pointer else { return hovered = nil }
    guard let hit = try? await session.reader.stage.page(at: Point(pointer)),
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return hovered = nil }
    let found = try? await annotations.hitTest(at: hit.point, on: hit.page)
    if !Task.isCancelled { hovered = found }
  }
}
// snippet.end
