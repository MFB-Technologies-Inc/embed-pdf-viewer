#if canImport(UIKit)
import CustomDump
import EmbedPDF
import EmbedPDFUI
import Observation
import SwiftUI
import Testing
import UIKit

/// Which revision a page image reports, and when, over `report.pdf`.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct PageImageViewTests {
  @Observable
  final class Harness {
    var revision: UInt64 = 0
    var scale = 0.5
    /// Whether revision 1 gives way to revision 2 while it renders.
    let supersedes: Bool
    @ObservationIgnored var presented: [UInt64] = []
    init(supersedes: Bool = false) { self.supersedes = supersedes }
  }

  private struct Host: View {
    let harness: Harness
    let page: PageRef
    let render: RenderCapability

    var body: some View {
      PageImageView(
        render: render, page: page, scale: harness.scale, revision: harness.revision,
        onPresented: { harness.presented.append($0) })
        // Runs after the image's own task, so revision 1's render has
        // started when revision 2 cancels it.
        .task(id: harness.revision) {
          if harness.supersedes, harness.revision == 1 { harness.revision = 2 }
        }
    }
  }

  /// Runs `body` with the first page's image in a window, once it has shown.
  private func showing(_ harness: Harness, _ body: () async throws -> Void) async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try #require(try await viewer.pages(of: document).first).page
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 320, height: 480))
    window.rootViewController = UIHostingController(
      rootView: Host(harness: harness, page: page, render: try await viewer.render(for: document)))
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    try #require(try await waitUntil { !harness.presented.isEmpty })
    expectNoDifference(harness.presented, [0])
    try await body()
    try await viewer.destroy()
  }

  @Test
  func aRenderReportsItsRevisionOncePresented() async throws {
    let harness = Harness()
    try await showing(harness) {
      harness.revision = 1
      let reported = try await waitUntil { harness.presented.count > 1 }
      #expect(reported)
      expectNoDifference(harness.presented, [0, 1])
    }
  }

  /// A zoom draws the same revision again and reports no other.
  @Test
  func aNewScaleReportsTheSameRevision() async throws {
    let harness = Harness()
    try await showing(harness) {
      harness.scale = 0.75
      let reported = try await waitUntil { harness.presented.count > 1 }
      #expect(reported)
      expectNoDifference(harness.presented, [0, 0])
    }
  }

  @Test
  func aCancelledRenderReportsNothing() async throws {
    let harness = Harness(supersedes: true)
    // Large, so the render is still running when the next revision cancels it.
    harness.scale = 4
    try await showing(harness) {
      harness.revision = 1
      let reported = try await waitUntil { harness.presented.last == 2 }
      #expect(reported)
      expectNoDifference(harness.presented, [0, 2])
    }
  }
}
#endif
