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
}
#endif
