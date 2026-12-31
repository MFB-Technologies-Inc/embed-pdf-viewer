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
    guard session.pages.indices.contains(pageIndex) else {
      throw PDFError(.notFound, detail: "The saved page is no longer in this file.")
    }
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
  @State private var model = PDFReaderModel()
  @Environment(\.scenePhase) private var scenePhase
  @AppStorage private var saved: Data?
  @State private var restoredReader: ObjectIdentifier?
  @State private var restoreFailure: String?
  @State private var openingPosition: StageViewpoint?

  init(url: URL) {
    self.url = url
    _saved = AppStorage("readingPosition." + url.absoluteString)
  }

  var body: some View {
    PDFReaderView(model: model)
      .safeAreaInset(edge: .bottom) {
        if let restoreFailure { Text(restoreFailure) }
      }
      .task {
        guard case .idle = model.phase else { return }
        await model.open(url)
      }
      .task(id: session.map { ObjectIdentifier($0.reader) }) {
        guard let session else { return }
        let id = ObjectIdentifier(session.reader)
        guard restoredReader != id else { return }

        restoreFailure = nil
        openingPosition = nil
        do {
          if let saved {
            let position = try JSONDecoder().decode(
              ReadingPosition.self, from: saved)
            try await position.restore(in: session)
          }
          guard !Task.isCancelled,
            self.session?.reader === session.reader
          else { return }
          restoredReader = id
        } catch {
          if !Task.isCancelled, self.session?.reader === session.reader {
            restoreFailure = error.localizedDescription
            let initial = try? await session.reader.stage.viewpoint()
            guard !Task.isCancelled, self.session?.reader === session.reader else { return }
            openingPosition = initial
            restoredReader = id
          }
        }
      }
      .task(id: scenePhase) {
        guard scenePhase != .active else { return }
        await savePosition()
      }
  }

  private func savePosition() async {
    guard let session,
      restoredReader == ObjectIdentifier(session.reader),
      let viewpoint = try? await session.reader.stage.viewpoint(),
      let data = try? JSONEncoder().encode(ReadingPosition(viewpoint)),
      !Task.isCancelled, self.session?.reader === session.reader
    else { return }
    if restoreFailure != nil {
      // Keep the old data until the reader moves away from the opening position.
      guard let openingPosition else {
        self.openingPosition = viewpoint
        return
      }
      guard viewpoint != openingPosition else { return }
      restoreFailure = nil
    }
    saved = data
  }

  private var session: PDFReaderModel.Session? {
    // A navigation request can return before the stage places its first page.
    guard case let .ready(session) = model.phase,
      !session.reader.visiblePages.isEmpty
    else { return nil }
    return session
  }
}
