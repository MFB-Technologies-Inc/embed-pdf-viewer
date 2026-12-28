// Turn on the snapshot tool, draw its box, and share the picture it takes.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SnapshotReader: View {
  let model: PDFReaderModel
  @State private var picture: CGImage?
  @State private var canSnapshot = false

  var body: some View {
    PDFReaderView(model: model) { page, session in
      SnapshotBox(session: session, page: page)
    }
    .toolbar {
      if case let .ready(session) = model.phase, let tools = session.tools {
        Button("Snapshot", systemImage: "camera.viewfinder") {
          Task { await tools.buttonTapped(.snapshot) }
        }
        .disabled(tools.isDisabled(.snapshot) || !canSnapshot)
        // Your own button runs the model, as `ToolPicker` would. Until then every tool is disabled.
        .task { await tools.task() }
        .task { await follow(session) }
      }
      if let picture {
        ShareLink(
          item: Image(decorative: picture, scale: 2),
          preview: SharePreview("Snapshot", image: Image(decorative: picture, scale: 2)))
      }
    }
  }

  private func follow(_ session: PDFReaderModel.Session) async {
    guard let render = try? await session.viewer.render(for: session.document) else { return }
    // The model doesn't check this permission.
    canSnapshot = (try? await render.canSnapshot()) ?? false
    for await snapshot in render.snapshotChanges {
      // `nil` arrives when the snapshot is cleared, as when the user picks another tool.
      picture = try? await snapshot?.image().image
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
        box = try? await render.snapshotBox(on: page.page)
      }
    }
  }
}
