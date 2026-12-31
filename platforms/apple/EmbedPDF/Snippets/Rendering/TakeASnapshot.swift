// Turn on the snapshot tool, draw its box, and share the picture it takes.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SnapshotReader: View {
  let model: PDFReaderModel

  var body: some View {
    PDFReaderView(model: model) { page, session in
      SnapshotBox(session: session, page: page)
        .id(ObjectIdentifier(session.reader))
    }
    .toolbar {
      if case let .ready(session) = model.phase, let tools = session.tools {
        SnapshotControls(session: session, tools: tools)
          .id(ObjectIdentifier(session.reader))
      }
    }
  }
}

private struct SnapshotControls: View {
  let session: PDFReaderModel.Session
  let tools: ToolModel
  @State private var picture: CGImage?
  @State private var canSnapshot = false
  @State private var activating = false

  var body: some View {
    Button("Snapshot", systemImage: "camera.viewfinder") { activating = true }
      .disabled(tools.isDisabled(.snapshot) || !canSnapshot || activating)
      .task { await tools.task() }
      .task { await follow(session) }
      .task(id: activating) {
        guard activating else { return }
        defer { activating = false }
        if canSnapshot { await tools.buttonTapped(.snapshot) }
      }
    if let picture, canSnapshot {
      ShareLink(
        item: Image(decorative: picture, scale: 2),
        preview: SharePreview("Snapshot", image: Image(decorative: picture, scale: 2)))
    }
  }

  private func follow(_ session: PDFReaderModel.Session) async {
    picture = nil
    canSnapshot = false

    guard let render = try? await session.viewer.render(
      for: session.document
    ) else { return }

    let changes = render.snapshotChanges
    let allowed = (try? await render.canSnapshot()) ?? false
    guard !Task.isCancelled, allowed else { return }

    canSnapshot = true
    defer {
      picture = nil
      canSnapshot = false
    }

    for await snapshot in changes {
      guard !Task.isCancelled else { return }
      picture = nil
      let image = try? await snapshot?.image().image
      guard !Task.isCancelled else { return }
      picture = image
    }
  }
}

// The reader draws no box for the tool, so follow the one it holds.
struct SnapshotBox: View {
  let session: PDFReaderModel.Session
  let page: StageVisiblePage
  @State private var box: Rect?

  var body: some View {
    ZStack(alignment: .topLeading) {
      Color.clear
      if let box, let info = session.pageInfo(for: page) {
        let frame = page.localRect(box, info: info)
        Rectangle()
          .fill(.tint.opacity(0.08))
          .strokeBorder(.tint, style: StrokeStyle(lineWidth: 1, dash: [4]))
          .frame(width: frame.width, height: frame.height)
          .offset(x: frame.minX, y: frame.minY)
      }
    }
    .allowsHitTesting(false)
    .task(id: page.page) {
      guard let render = try? await session.viewer.render(for: session.document) else { return }
      for await _ in session.viewer.observeStateRevisions() {
        let current = try? await render.snapshotBox(on: page.page)
        guard !Task.isCancelled else { return }
        box = current
      }
    }
  }
}
