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
    let reader = StageReaderView(model: model)
      .pageBackground { page in
        Color.white.onAppear { record.backgrounds.insert(page.pageIndex) }
      }
      .onPagePhase { page, phase in record.phases[page.pageIndex, default: []].append(phase) }
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 480))
    window.rootViewController = UIHostingController(rootView: reader)
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    let painted = try await waitUntil { record.phases[0]?.contains(.settled) == true }
    #expect(painted)
    #expect(record.backgrounds.contains(0))
    let first = try #require(record.phases[0])
    #expect(Array(first.prefix(3)) == [.began, .painted, .settled])
    try await viewer.destroy()
  }

  /// A page's phases come with the page as the reader shows it when each
  /// is reported, not as it was when its render began: a page that moved
  /// while it rendered reports where it is now.
  @Test
  func aPhaseReportsThePageWhereItIsNow() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let record = Record()
    var stale = 0
    let reader = StageReaderView(model: model)
      .onPagePhase { page, phase in
        record.phases[page.pageIndex, default: []].append(phase)
        if let shown = model.visiblePages.first(where: { $0.page == page.page }), shown != page { stale += 1 }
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
    // A new render of page 0 starts, and the page moves while it runs.
    try await model.stage.zoomTo(.level(level: 8), around: Point(x: 0, y: 0))
    try #require(try await waitUntil { record.phases[0]?.contains(.began) == true })
    model.stage.panBy(dx: -40, dy: -40)
    try #require(try await waitUntil { record.phases[0]?.contains(.settled) == true })
    #expect(stale == 0)
    try await viewer.destroy()
  }
}
#endif
