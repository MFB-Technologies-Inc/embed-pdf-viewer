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

  var body: some View {
    if case let .ready(session) = model.phase {
      ReplyCounts(model: model, session: session).id(ObjectIdentifier(session.reader))
    } else {
      PDFReaderView(model: model)
    }
  }
}

private struct ReplyCounts: View {
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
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
    .task(id: ObjectIdentifier(session.reader)) { await follow() }
  }

  private func follow() async {
    counts = []
    guard let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    let events = annotations.events
    try? await annotations.refresh()
    await refresh(annotations)
    for await event in events {
      guard !Task.isCancelled else { return }
      switch event {
      case .created, .updated, .deleted, .resynced, .threadChanged:
        await refresh(annotations)
      default: break
      }
    }
  }

  private func refresh(_ annotations: AnnotationCapability) async {
    var counts: [PinnedReplyCount] = []
    for thread in (try? await annotations.threads.threads()) ?? [] where !thread.replies.isEmpty {
      guard !Task.isCancelled else { return }
      guard let root = try? await annotations.get(thread.root.annotationRef) else { continue }
      counts.append(
        PinnedReplyCount(
          id: "\(root.id)", page: root.page, rect: root.rect, replies: thread.replies.count))
    }
    if !Task.isCancelled { self.counts = counts }
  }
}
// snippet.end

// snippet.hover
struct ReaderWithHoverCards: View {
  let session: PDFReaderModel.Session

  var body: some View {
    ReaderWithHoverCardsContent(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct ReaderWithHoverCardsContent: View {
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
    else {
      if !Task.isCancelled { hovered = nil }
      return
    }
    let found = try? await annotations.hitTest(at: hit.point, on: hit.page)
    if !Task.isCancelled { hovered = found }
  }
}
// snippet.end

// snippet.author
/// Shows who placed a stamp while the pointer is on it. The card stays while the pointer moves onto it.
struct ReaderWithStampAuthors: View {
  let session: PDFReaderModel.Session
  let ask: (AnnotationInfo) -> Void

  var body: some View {
    ReaderWithStampAuthorsContent(session: session, ask: ask).id(ObjectIdentifier(session.reader))
  }
}

private struct ReaderWithStampAuthorsContent: View {
  let session: PDFReaderModel.Session
  let ask: (AnnotationInfo) -> Void
  @State private var pointer: CGPoint?
  @State private var hovered: AnnotationInfo?
  @State private var isOnCard = false

  var body: some View {
    StageReaderView(
      model: session.reader,
      pageOverlay: { page in
        if let hovered, hovered.page == page.page, let info = session.pageInfo(for: page) {
          let frame = page.localRect(hovered.rect, info: info)
          HStack {
            Text(hovered.author ?? "Unknown")
            Button("Ask") { ask(hovered) }
          }
          .padding(8)
          .background(.regularMaterial, in: .rect(cornerRadius: 8))
          .fixedSize()
          .onHover { isOnCard = $0 }
          .offset(x: frame.minX, y: frame.maxY + 4)
          .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
      },
      // The card has a button, so its taps mustn't reach the page.
      overlayTakesTap: { _, _ in isOnCard }
    )
    .onContinuousHover { phase in
      if case let .active(location) = phase { pointer = location } else { pointer = nil }
    }
    .task(id: pointer) { await lookUp() }
  }

  private func lookUp() async {
    guard !isOnCard else { return }
    if let found = await stamp(at: pointer), !Task.isCancelled { return hovered = found }
    // Time to reach the card. A new position cancels the wait, and `isOnCard` keeps the card up.
    try? await Task.sleep(for: .milliseconds(300))
    if !Task.isCancelled, !isOnCard { hovered = nil }
  }

  private func stamp(at pointer: CGPoint?) async -> AnnotationInfo? {
    guard let pointer, let hit = try? await session.reader.stage.page(at: Point(pointer)),
      let annotations = try? await session.viewer.annotations(for: session.document),
      let found = try? await annotations.hitTest(at: hit.point, on: hit.page), found.subtype == .stamp
    else { return nil }
    return found
  }
}
// snippet.end

// snippet.button
/// A check button over each stamp. It takes taps while the pointer tool is active, and none while
/// another tool edits.
struct ReaderWithCheckableStamps: View {
  let session: PDFReaderModel.Session
  /// Read them with `list(_:)`, and again on the annotation events.
  let stamps: [AnnotationInfo]
  var body: some View {
    CheckableStamps(session: session, stamps: stamps).id(ObjectIdentifier(session.reader))
  }
}

private struct CheckableStamps: View {
  let session: PDFReaderModel.Session
  let stamps: [AnnotationInfo]
  @State private var checked: Set<AnnotationRef> = []

  var body: some View {
    StageReaderView(
      model: session.reader,
      pageOverlay: { page in
        ForEach(stamps.filter { $0.page == page.page }, id: \.annotationRef) { stamp in
          if let frame = frame(of: stamp, on: page) {
            let isChecked = checked.contains(stamp.annotationRef)
            Button {
              checked.formSymmetricDifference([stamp.annotationRef])
            } label: {
              Image(systemName: isChecked ? "checkmark.square.fill" : "square")
                .frame(width: frame.width, height: frame.height)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .position(x: frame.midX, y: frame.midY)
            .allowsHitTesting(isReading)
          }
        }
      },
      overlayTakesTap: { page, point in
        isReading
          && stamps.contains { $0.page == page.page && frame(of: $0, on: page)?.contains(point) == true }
      })
  }

  private var isReading: Bool { session.reader.activeToolID.map { $0 == .pointer } ?? true }

  private func frame(of stamp: AnnotationInfo, on page: StageVisiblePage) -> CGRect? {
    session.pageInfo(for: page).map { page.localRect(stamp.rect, info: $0) }
  }
}
// snippet.end
