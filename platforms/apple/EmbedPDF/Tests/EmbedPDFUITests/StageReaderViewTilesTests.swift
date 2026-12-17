#if canImport(UIKit)
import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI
import Testing
import UIKit

/// `StageReaderView` over `report.pdf` in a window: a deep zoom fills the
/// visible page's tile model through the view, and zooming out drops it.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct StageReaderViewTilesTests {
  @Test
  func aDeepZoomFillsTheVisiblePagesTiles() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 480))
    window.rootViewController = UIHostingController(rootView: StageReaderView(model: model))
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    try #require(try await waitUntil { !model.visiblePages.isEmpty })
    try await model.stage.zoomTo(.level(level: 8))
    let tiled = try await waitUntil {
      model.detailTiles.keys.contains { model.tiledPageModel(for: $0)?.tiles.isEmpty == false }
    }
    #expect(tiled)
    let page = try #require(model.detailTiles.keys.first { model.tiledPageModel(for: $0)?.tiles.isEmpty == false })
    let tileModel = try #require(model.tiledPageModel(for: page))

    try await model.stage.zoomTo(.level(level: 1))
    let dropped = try await waitUntil { model.detailTiles.isEmpty && tileModel.tiles.isEmpty }
    #expect(dropped)
    try await viewer.destroy()
  }
}
#endif
