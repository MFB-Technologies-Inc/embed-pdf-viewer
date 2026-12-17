#if canImport(UIKit)
import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI
import Testing
import UIKit

/// `StageReaderView` over `report.pdf` in a window: a deep zoom fills the
/// visible page's tile model through the view with tiles over the part of
/// the page on screen, zooming out drops them, and a turned page's image
/// turns with it.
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
    // The tiles the view asked for cover the part of the page on screen,
    // and not much more: the tiles a 512-pixel grid cuts around it.
    let detail = try #require(model.detailTiles[page])
    let shown = CGRect(detail.visibleRect)
    let tile = 512 / detail.deviceScale
    let covered = tileModel.tiles.map { CGRect($0.rect) }.reduce(CGRect.null) { $0.union($1) }
    #expect(covered.contains(shown.insetBy(dx: 0.5, dy: 0.5)))
    #expect(shown.insetBy(dx: -tile - 1, dy: -tile - 1).contains(covered))

    try await model.stage.zoomTo(.level(level: 1))
    let dropped = try await waitUntil { model.detailTiles.isEmpty && tileModel.tiles.isEmpty }
    #expect(dropped)
    try await viewer.destroy()
  }

  /// A page turned a quarter by the stage's view rotation shows its
  /// whole-page image turned with it, filling the page's frame, rather
  /// than fitted unturned into the frame with the background showing at
  /// its sides.
  @Test
  func aTurnedPagesImageFillsItsFrame() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let reader = StageReaderView(model: model).pageBackground { _ in Color.red }
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 480))
    window.rootViewController = UIHostingController(rootView: reader)
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    try #require(try await waitUntil { !model.visiblePages.isEmpty })
    try await model.stage.setViewRotation(90)
    try #require(try await waitUntil { model.visiblePages.first?.transform.rotation == 90 })
    // The page's left and right edges, just inside its frame, are paper.
    let filled = try await waitUntil(within: .seconds(20)) {
      guard let page = model.visiblePages.first(where: { $0.pageIndex == 0 }) else { return false }
      let middle = page.screenY + page.transform.viewHeight / 2
      let left = Self.pixel(at: CGPoint(x: page.screenX + 4, y: middle), in: window)
      let right = Self.pixel(at: CGPoint(x: page.screenX + page.transform.viewWidth - 4, y: middle), in: window)
      return left.isPaper && right.isPaper
    }
    #expect(filled)
    try await viewer.destroy()
  }

  struct RGB {
    var red: Int
    var green: Int
    var blue: Int

    /// Near white: the page, not the red background.
    var isPaper: Bool { red > 230 && green > 230 && blue > 230 }
  }

  /// The colour the window shows at `point`, one pixel per point.
  static func pixel(at point: CGPoint, in window: UIWindow) -> RGB {
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    window.layoutIfNeeded()
    let image = UIGraphicsImageRenderer(bounds: window.bounds, format: format).image { context in
      window.layer.render(in: context.cgContext)
    }
    guard let cgImage = image.cgImage, let space = CGColorSpace(name: CGColorSpace.sRGB),
      let context = CGContext(
        data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: space,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { return RGB(red: 0, green: 0, blue: 0) }
    // Draw the image so that `point` lands on the one-pixel context.
    context.draw(
      cgImage,
      in: CGRect(
        x: -point.x.rounded(.down), y: point.y.rounded(.down) - CGFloat(cgImage.height) + 1,
        width: CGFloat(cgImage.width), height: CGFloat(cgImage.height)))
    guard let data = context.data?.assumingMemoryBound(to: UInt8.self) else { return RGB(red: 0, green: 0, blue: 0) }
    return RGB(red: Int(data[0]), green: Int(data[1]), blue: Int(data[2]))
  }
}
#endif
