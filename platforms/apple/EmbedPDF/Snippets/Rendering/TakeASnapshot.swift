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
  @State private var observation = 0

  var body: some View {
    Button("Snapshot", systemImage: "camera.viewfinder") {
      Task { await tools.buttonTapped(.snapshot) }
    }
    .disabled(tools.isDisabled(.snapshot) || !canSnapshot)
    .task { await tools.task() }
    .task { await follow(session) }
    if let picture, canSnapshot {
      ShareLink(
        item: Image(decorative: picture, scale: 2),
        preview: SharePreview("Snapshot", image: Image(decorative: picture, scale: 2)))
    }
  }

  private func follow(_ session: PDFReaderModel.Session) async {
    observation &+= 1
    let mine = observation
    picture = nil
    canSnapshot = false

    guard let render = try? await session.viewer.render(
      for: session.document
    ) else { return }

    let changes = render.snapshotChanges
    guard (try? await render.canSnapshot()) == true,
      !Task.isCancelled, observation == mine
    else { return }

    canSnapshot = true
    defer {
      if observation == mine {
        picture = nil
        canSnapshot = false
      }
    }

    await refresh(render, observation: mine)
    for await _ in changes {
      guard !Task.isCancelled, observation == mine else { return }
      await refresh(render, observation: mine)
    }
  }

  private func refresh(
    _ render: RenderCapability, observation mine: Int
  ) async {
    guard !Task.isCancelled, observation == mine else { return }
    picture = nil
    let snapshot = try? await render.snapshot()
    let image = try? await snapshot?.image().image
    guard !Task.isCancelled, observation == mine else { return }
    picture = image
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
