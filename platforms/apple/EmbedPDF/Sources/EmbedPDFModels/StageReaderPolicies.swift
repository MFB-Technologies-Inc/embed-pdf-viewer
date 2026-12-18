import CoreGraphics
import Foundation
import EmbedPDF

extension StageReaderModel {
  /// What a double tap on the reader does (``StageReaderModel/doubleTapZoom``).
  public enum DoubleTapZoom: Equatable, Hashable, Sendable {
    /// Steps the stage's own ladder around the tapped point: automatic, fit
    /// width, then 2.5 times automatic, and around again, animated by the
    /// stage. The default.
    case stage
    /// Toggles between two zoom levels around the tapped point. A zoom
    /// within 10% of a level, either way, sits on it, and the tap goes to the
    /// other level; from any other zoom the tap goes back to the first. The
    /// band is the one the stage's ladder uses to tell whether the zoom sits
    /// on a rung. Levels within about 21% of each other have overlapping
    /// bands, so a zoom can sit on both; it counts as on the nearer level by
    /// ratio, and as on the first at an exact tie, so `.toggle(1, 1.05)`
    /// still goes back and forth.
    ///
    /// Taps that overlap take turns: each reads the zoom the one before it
    /// wrote, so two quick taps from the first level go there and back.
    ///
    /// The levels are the stage's zoom levels, as `Camera.zoom` reports them
    /// and `StageZoomTarget.level` takes them: screen points per world unit,
    /// where 1 shows the pages at the stage's 100% and 2 at 200%. The
    /// stage's zoom limits clamp a level outside them, so pick levels
    /// inside the limits: a first level the limits move by more than 10% is
    /// never reached, and every tap goes to it again.
    ///
    /// The zoom jumps to the level. The stage animates only its own ladder,
    /// and has no call that animates to a level.
    case toggle(Double, Double)
    /// A double tap does nothing. `StageReaderView` does not even start a
    /// zoom, so an app turns this on while a drawing tool is active.
    case off

    /// The zoom a double tap from `zoom` goes to under a ``toggle(_:_:)``,
    /// `nil` under any other policy.
    @_spi(Testing)
    public func target(from zoom: Double) -> Double? {
      guard case let .toggle(first, second) = self else { return nil }
      // The stage's ladder band, `crates/plugins/stage/src/navigation/zoom.rs`.
      func near(_ level: Double) -> Bool { zoom > level / 1.1 && zoom < level * 1.1 }
      // How far the zoom sits from a level, as a ratio, either way.
      func distance(_ level: Double) -> Double { abs(log(zoom / level)) }
      guard near(first) || near(second) else { return first }
      // In a band: leave the nearer level. Levels closer than the bands
      // overlap, so a zoom can sit in both; a tie counts as on the first.
      return distance(second) < distance(first) ? first : second
    }
  }

  /// How ``StageReaderModel/pageIndex`` picks the current page
  /// (``StageReaderModel/currentPageRule``).
  ///
  /// The rule is the reader model's only. `StageCapability.currentPageIndex()`,
  /// the stage's `pageChanged` events and the stage's navigation, such as
  /// `nextPage()`, keep the stage's own rule, so under
  /// ``viewportFraction(_:)`` the model's page can differ from the stage's.
  public enum CurrentPageRule: Equatable, Hashable, Sendable {
    /// The stage's current page: the page that fills most of the view. The
    /// default.
    case stage
    /// The page under a horizontal line at this fraction of the viewport's
    /// height from its top: 0.25 is the top quarter, so the page changes as
    /// soon as the next page scrolls past that line. The fraction is
    /// clamped to 0 through 1, and NaN reads as 0. The page is picked from
    /// ``StageReaderModel/visiblePages`` and the size last passed to
    /// ``StageReaderModel/sizeChanged(_:displayScale:)``; before both are
    /// known, the stage's page stands.
    ///
    /// Only pages that overlap the viewport count: the stage lists every
    /// page of a spread it shows, even one panned wholly off screen.
    ///
    /// Where the line crosses more than one page, as across a spread or a
    /// horizontal strip, the page that shows the longest stretch of the line
    /// on screen wins, and a tie goes to the lower display index: a spread
    /// shown whole reports its first page, and in a horizontal layout the
    /// rule reads as the page with the most width on screen. Where the line
    /// falls in the gap between pages, the nearest page above it wins, so
    /// the page changes only once the next page reaches the line. With no
    /// page above the line, the nearest page below it wins.
    case viewportFraction(Double)

    /// The display index this rule picks from `pages` in a viewport of
    /// `viewportSize`, or `nil` when the stage's page stands: under
    /// ``stage``, with no page that overlaps the viewport, or with a viewport
    /// that has no area.
    @_spi(Testing)
    public func pageIndex(in pages: [StageVisiblePage], viewportSize: CGSize) -> Int? {
      guard case let .viewportFraction(fraction) = self, viewportSize.width > 0, viewportSize.height > 0
      else { return nil }
      // The stage lists every page of a spread it shows, so a spread panned
      // sideways can list a page wholly off screen. Only pages that overlap
      // the viewport take part; one that only touches an edge does not.
      let pages = pages.filter { page in
        page.screenX < viewportSize.width && page.screenX + page.transform.viewWidth > 0
          && page.screenY < viewportSize.height && page.screenY + page.transform.viewHeight > 0
      }
      guard !pages.isEmpty else { return nil }
      let clamped = fraction.isNaN ? 0 : min(max(fraction, 0), 1)
      let line = clamped * viewportSize.height
      func top(_ page: StageVisiblePage) -> Double { page.screenY }
      func bottom(_ page: StageVisiblePage) -> Double { page.screenY + page.transform.viewHeight }
      // The pages the line crosses; else the row nearest above it; else the
      // row nearest below it. A row is the pages that share that edge, within
      // half a point.
      var row = pages.filter { top($0) <= line && line < bottom($0) }
      if row.isEmpty {
        let above = pages.filter { bottom($0) <= line }
        if let edge = above.map(bottom).max() {
          row = above.filter { edge - bottom($0) < 0.5 }
        } else if let edge = pages.map(top).min() {
          row = pages.filter { top($0) - edge < 0.5 }
        }
      }
      func stretch(_ page: StageVisiblePage) -> Double {
        let left = max(page.screenX, 0)
        let right = min(page.screenX + page.transform.viewWidth, viewportSize.width)
        return max(right - left, 0)
      }
      let best = row.min { lhs, rhs in
        let left = stretch(lhs)
        let right = stretch(rhs)
        return left != right ? left > right : lhs.pageIndex < rhs.pageIndex
      }
      return best.map { Int($0.pageIndex) }
    }
  }
}
