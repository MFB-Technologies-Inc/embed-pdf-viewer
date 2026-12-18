import CoreGraphics
import EmbedPDF

/// The detail tiles `StageReaderView` lays over one page: the scale they
/// render at and the part of the page they cover.
///
/// A page gets them once the stage wants it sharper than the whole-page
/// image may render (``StageReaderModel/maxPagePixels``). The whole-page
/// image stays underneath at its capped scale, and the tiles cover only the
/// page's visible rect, in the page's own frame, so they move and scale with
/// the page and its overlays through a pinch.
package struct StageDetailTiles: Hashable, Sendable {
  /// Device pixels per PDF point: the stage's own `renderScale`, uncapped.
  package let deviceScale: Double
  /// The part of the page on screen, in unrotated page points, y-down, cut
  /// to the page.
  package let visibleRect: Rect

  package init(deviceScale: Double, visibleRect: Rect) {
    self.deviceScale = deviceScale
    self.visibleRect = visibleRect
  }
}

extension StageReaderModel {
  /// The scale to render `page`'s whole-page image at:
  /// ``renderScale(_:contentWidth:contentHeight:zooming:)`` over the page's
  /// size in its own points. The stage's `contentWidth` and
  /// `contentHeight` are in view points, so this divides them by the view
  /// scale first; a page the stage has not scaled yet is taken as is.
  ///
  /// A page with `onScreen` false is capped to ``maxOffScreenPagePixels``
  /// in place of ``maxPagePixels``.
  package nonisolated static func renderScale(
    for page: StageVisiblePage, zooming: Bool = false, onScreen: Bool = true
  ) -> Double {
    let size = pointSize(of: page)
    return renderScale(
      page.transform.renderScale, contentWidth: size.width, contentHeight: size.height, zooming: zooming,
      maxPixels: onScreen ? maxPagePixels : maxOffScreenPagePixels)
  }

  /// The detail tiles `page` wants at rest: the stage's scale over its
  /// visible rect, or `nil` when the whole-page image renders at that scale
  /// itself or none of the page is on screen.
  package nonisolated static func detailTiles(for page: StageVisiblePage) -> StageDetailTiles? {
    let wanted = page.transform.renderScale
    let size = pointSize(of: page)
    // Against the exact cap, not the rounded raster `cappedScale` picks,
    // which can fall a little short of it: not worth a tile.
    guard wanted > 0, wanted * wanted * size.width * size.height > maxPagePixels else { return nil }
    let rect = page.visibleRect
    let left = max(rect.x, 0)
    let top = max(rect.y, 0)
    let right = min(rect.x + rect.width, size.width)
    let bottom = min(rect.y + rect.height, size.height)
    guard right > left, bottom > top else { return nil }
    return StageDetailTiles(
      deviceScale: wanted, visibleRect: Rect(x: left, y: top, width: right - left, height: bottom - top))
  }

  /// The detail tiles of each of `pages`. At rest each page gets
  /// ``detailTiles(for:)``. While zooming a page keeps what `held` has for
  /// it, so a pinch changes no tile demand and restarts no tile render; a
  /// page that comes into view during the zoom gets its tiles once the zoom
  /// settles. Pages not in `pages` are dropped either way.
  package nonisolated static func detailTiles(
    for pages: [StageVisiblePage], zooming: Bool, held: [PageRef: StageDetailTiles]
  ) -> [PageRef: StageDetailTiles] {
    var tiles: [PageRef: StageDetailTiles] = [:]
    for page in pages {
      tiles[page.page] = zooming ? held[page.page] : detailTiles(for: page)
    }
    return tiles
  }

  /// `page`'s unrotated size in PDF points, from its world layout box,
  /// which the zoom doesn't change. The stage rounds a page's height in
  /// device pixels apart from its width, so `contentHeight` over
  /// `viewScale` drifts a little with each zoom, and a cap worked out from
  /// it would restart the whole-page render at each step of a pinch. A page
  /// without a content scale falls back to that size, or to its content
  /// size in view points when it has no view scale either.
  ///
  /// The layout box is the page's size times the content scale, so
  /// dividing it back can land a float step off the page's own: 800 points
  /// at a content scale of 96/72 come back 799.9999999999999. The engine
  /// counts its own 800, for the whole-page cap and for the tile rung a
  /// demand takes, so each side comes back as the engine's size where that
  /// can be told (``enginePoints(_:)``).
  package nonisolated static func pointSize(of page: StageVisiblePage) -> CGSize {
    guard page.contentScale > 0, page.width > 0, page.height > 0 else {
      let transform = page.transform
      let scale = transform.viewScale > 0 ? transform.viewScale : 1
      return CGSize(width: transform.contentWidth / scale, height: transform.contentHeight / scale)
    }
    // The layout box is the page as shown, turned.
    let quarter: Bool =
      switch RenderRotation(degrees: page.transform.rotation) {
      case .clockwise90, .clockwise270: true
      case .none, .clockwise180: false
      }
    let width = (quarter ? page.height : page.width) / page.contentScale
    let height = (quarter ? page.width : page.height) / page.contentScale
    return CGSize(width: enginePoints(width), height: enginePoints(height))
  }

  /// The page side the engine holds for `reconstructed`, a side worked out
  /// of the layout box. PDFium gives a page's size as `Float`s, and a
  /// multiply and a divide move a side by a float step or two at most, far
  /// less than the step between two `Float`s, so the one `Float` within four
  /// steps is the engine's side. A side no `Float` holds, such as the width
  /// of a box whose corner is off the origin, which the engine works out as
  /// the difference of two `Float`s, has none there and stays as worked out,
  /// still a float step or two off.
  nonisolated static func enginePoints(_ reconstructed: Double) -> Double {
    guard reconstructed.isFinite, reconstructed > 0 else { return reconstructed }
    var side = reconstructed
    for _ in 0..<4 { side = side.nextDown }
    for _ in 0...8 {
      if Double(Float(side)) == side { return side }
      side = side.nextUp
    }
    return reconstructed
  }
}
