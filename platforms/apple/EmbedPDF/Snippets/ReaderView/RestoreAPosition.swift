// Save where the reader is, and return to it the next time the file opens.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReadingPosition: Codable {
  var pageIndex: Int
  // The spot on the page, as fractions of its width and height.
  var x: Double
  var y: Double
  // `nil` for a fit mode, which reopens as automatic.
  var zoom: Double?

  init(_ viewpoint: StageViewpoint) {
    pageIndex = Int(viewpoint.anchor.pageIndex)
    x = viewpoint.anchor.fx
    y = viewpoint.anchor.fy
    if case let .level(level) = viewpoint.zoom { zoom = level }
  }

  @MainActor
  func restore(in session: PDFReaderModel.Session) async throws {
    // The file can have fewer pages than when the position was saved.
    guard session.pages.indices.contains(pageIndex) else { return }
    let viewpoint = StageViewpoint(
      anchor: ViewAnchor(pageIndex: UInt32(pageIndex), fx: x, fy: y),
      zoom: zoom.map { .level(level: $0) } ?? .mode(mode: .automatic))
    let stage = try await session.viewer.stage(for: session.document)
    try await stage.goToPageIndex(
      pageIndex, options: StageGoToOptions(behavior: .instant, viewpoint: viewpoint))
  }
}

struct ResumingReaderScreen: View {
  let url: URL

  var body: some View {
    ResumingReaderScreenContent(url: url).id(url)
  }
}

private struct ResumingReaderScreenContent: View {
  let url: URL
  @State private var model = PDFReaderModel()
  @Environment(\.scenePhase) private var scenePhase
  @AppStorage private var saved: Data?

  init(url: URL) {
    self.url = url
    _saved = AppStorage("readingPosition." + url.absoluteString)
  }

  var body: some View {
    PDFReaderView(model: model)
      .task {
        await model.open(url)
        guard !Task.isCancelled, let session, let saved else { return }
        let position = try? JSONDecoder().decode(ReadingPosition.self, from: saved)
        try? await position?.restore(in: session)
      }
      .task(id: scenePhase) {
        guard scenePhase != .active else { return }
        await savePosition()
      }
  }

  private func savePosition() async {
    guard let session,
      let stage = try? await session.viewer.stage(for: session.document),
      let viewpoint = try? await stage.viewpoint(),
      !Task.isCancelled, self.session?.reader === session.reader
    else { return }
    saved = try? JSONEncoder().encode(ReadingPosition(viewpoint))
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
