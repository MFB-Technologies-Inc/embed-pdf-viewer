#if canImport(UIKit)
import EmbedPDF
import EmbedPDFUI
import Foundation
import Observation
import SwiftUI
import Testing
import UIKit

/// The page background an app gives `StageReaderView`, and the render phases
/// it reports for each page, over `report.pdf` in a window.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct StageReaderViewSlotTests {
  final class Record {
    var backgrounds: Set<UInt32> = []
    var phases: [UInt32: [PageImageView.Phase]] = [:]
  }

  @Test
  func eachPageDrawsTheBackgroundAndReportsItsPhases() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let record = Record()
    // Every render is held once it returns until the loading state was
    // checked, so the first image can't land before.
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    let release = Task { for await _ in gate { break } }
    let reader = StageReaderView(model: model)
      .pageBackground { page in
        Color.red.onAppear { record.backgrounds.insert(page.pageIndex) }
      }
      .onPagePhase { page, phase in record.phases[page.pageIndex, default: []].append(phase) }
      .environment(\.pageRenderReturned) { _ in await release.value }
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 480))
    window.rootViewController = UIHostingController(rootView: reader)
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    // Before the first image lands the background shows, with no spinner
    // over it.
    try #require(try await waitUntil { record.backgrounds.contains(0) })
    #expect(!Self.showsSpinner(window))
    #expect(record.phases[0]?.contains(.painted) != true)
    open.yield(())
    let painted = try await waitUntil { record.phases[0]?.contains(.settled) == true }
    #expect(painted)
    // Once it lands the image covers the background, which is under it.
    let covered = try await waitUntil {
      guard let page = model.visiblePages.first(where: { $0.pageIndex == 0 }) else { return false }
      let corner = CGPoint(x: page.screenX + 4, y: page.screenY + 4)
      return StageReaderViewTilesTests.pixel(at: corner, in: window).isPaper
    }
    #expect(covered)
    #expect(!Self.showsSpinner(window))
    let first = try #require(record.phases[0])
    #expect(Array(first.prefix(3)) == [.began, .painted, .settled])
    try await viewer.destroy()
  }

  /// A page's phases come with the page as the reader shows it when each
  /// is reported, not as it was when its render began: a page that moved
  /// while it rendered reports where it is now. The render is held once it
  /// returns until the page has moved, so `.painted` lands after the move.
  @Test
  func aPhaseReportsThePageWhereItIsNow() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let record = Record()
    var stale = 0
    var painted: StageVisiblePage?
    var holding = false
    let (reached, reach) = AsyncStream<Void>.makeStream()
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    let release = Task { for await _ in gate { break } }
    let reader = StageReaderView(model: model)
      .onPagePhase { page, phase in
        record.phases[page.pageIndex, default: []].append(phase)
        if phase == .painted, page.pageIndex == 0 { painted = page }
        if let shown = model.visiblePages.first(where: { $0.page == page.page }), shown != page { stale += 1 }
      }
      .environment(\.pageRenderReturned) { page in
        guard holding, page == model.visiblePages.first(where: { $0.pageIndex == 0 })?.page else { return }
        holding = false
        reach.yield(())
        await release.value
      }
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 480))
    window.rootViewController = UIHostingController(rootView: reader)
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    try #require(try await waitUntil { record.phases[0]?.contains(.settled) == true })
    record.phases = [:]
    painted = nil
    holding = true
    // A new render of page 0 starts and is held once it returns.
    try await model.stage.zoomTo(.level(level: 8), around: Point(x: 0, y: 0))
    #expect(await firstValue(of: reached, within: .seconds(30)) != nil)
    let began = try #require(model.visiblePages.first { $0.pageIndex == 0 })
    #expect(record.phases[0]?.contains(.painted) != true)
    // The page moves while the render is held.
    model.stage.panBy(dx: -40, dy: -40)
    try #require(try await waitUntil { model.visiblePages.first { $0.pageIndex == 0 } != began })
    open.yield(())
    try #require(try await waitUntil { record.phases[0]?.contains(.settled) == true })
    #expect(stale == 0)
    let reported = try #require(painted)
    #expect(reported != began)
    #expect(reported == model.visiblePages.first { $0.pageIndex == 0 })
    try await viewer.destroy()
  }

  /// Without a background the reader shows a spinner while a page renders,
  /// which ``showsSpinner(_:)`` finds. The render is held so the spinner
  /// is still there to find.
  @Test
  func withoutABackgroundAPageShowsItsSpinner() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    // Every render is held once it returns until the spinner was looked
    // for, so the first image can't land and take it away before.
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    let release = Task { for await _ in gate { break } }
    let reader = StageReaderView(model: model).environment(\.pageRenderReturned) { _ in await release.value }
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 480))
    window.rootViewController = UIHostingController(rootView: reader)
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    let spun = try await waitUntil(within: .seconds(10)) { Self.showsSpinner(window) }
    #expect(spun)
    open.yield(())
    try await viewer.destroy()
  }

  /// Whether a spinner is anywhere in `window`.
  static func showsSpinner(_ window: UIWindow) -> Bool {
    window.layoutIfNeeded()
    func search(_ view: UIView) -> Bool {
      view is UIActivityIndicatorView || view.subviews.contains(where: search)
    }
    return search(window)
  }
}
#endif
