import CustomDump
import EmbedPDF
import Foundation
import Testing

extension BaseSuite {
  @Suite struct InkToolBehaviorTests {
    struct Opened {
      let interaction: InteractionCapability
      let annotations: AnnotationCapability
      let page: PageRef
    }

    func opened() async throws -> Opened {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: ""))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("report"))
      let annotations = try await viewer.annotations(for: document)
      try await annotations.refresh()
      let page = try await viewer.pages(of: document)[0].page
      return Opened(
        interaction: try await viewer.interaction(for: document), annotations: annotations, page: page)
    }

    func point(_ phase: PointerPhase, _ x: Double, _ y: Double, page: PageRef) -> PointerSample {
      PointerSample(
        phase: phase, viewport: Point(x: x, y: y),
        page: PointerPageHit(page: page, point: Point(x: x, y: y)),
        modifiers: Modifiers(), pointerType: .touch)
    }

    /// One stroke through `points`, then the queue is flushed.
    func stroke(_ o: Opened, _ points: [(Double, Double)]) async throws {
      for (i, p) in points.enumerated() {
        let phase: PointerPhase = i == 0 ? .down : (i == points.count - 1 ? .up : .move)
        o.interaction.dispatchPointer(point(phase, p.0, p.1, page: o.page))
      }
      _ = try await o.interaction.cursor()
    }

    func inks(_ o: Opened) async throws -> [AnnotationInfo.Ink] {
      try await o.annotations.finishInkDraft()
      try await o.annotations.whenSynced()
      return try await o.annotations.list().compactMap(\.ink)
    }

    func twoStrokes(_ o: Opened) async throws {
      try await stroke(o, [(100, 100), (140, 120), (180, 160)])
      try await stroke(o, [(100, 300), (140, 320), (180, 360)])
    }

    @Test func theDefaultsAreTheDocumentedOnes() async throws {
      let o = try await opened()
      let tools = o.annotations.tools
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false))
      expectNoDifference(
        try await tools.inkBehavior(for: .inkHighlight),
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: true))
      expectNoDifference(try await tools.inkBehavior(for: .square), nil)
      expectNoDifference(try await tools.inkBehavior(for: "no-such-tool"), nil)
    }

    @Test func twoQuickStrokesJoinByDefault() async throws {
      let o = try await opened()
      try await o.interaction.activateTool(.ink)
      try await twoStrokes(o)
      let found = try await inks(o)
      expectNoDifference(found.count, 1)
      expectNoDifference(found.first?.inkList.count, 2)
    }

    @Test func aZeroJoinWindowMakesEachStrokeItsOwnAnnotation() async throws {
      let o = try await opened()
      try await o.annotations.tools.setInkBehavior(
        InkToolBehavior(joinWindow: .zero, straightens: false), for: .ink)
      try await o.interaction.activateTool(.ink)
      try await twoStrokes(o)
      let found = try await inks(o)
      expectNoDifference(found.count, 2)
      expectNoDifference(
        try await o.annotations.tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .zero, straightens: false))
    }

    @Test func aHighlighterStraightensANearlyStraightStrokeUnlessTurnedOff() async throws {
      let wobble: [(Double, Double)] = [
        (100, 100), (140, 103), (180, 99), (220, 102), (260, 100),
      ]
      let on = try await opened()
      try await on.interaction.activateTool(.inkHighlight)
      try await stroke(on, wobble)
      expectNoDifference(try await inks(on).first?.inkList.first?.count, 2)

      let off = try await opened()
      try await off.annotations.tools.setInkBehavior(
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false), for: .inkHighlight)
      try await off.interaction.activateTool(.inkHighlight)
      try await stroke(off, wobble)
      expectNoDifference(try await inks(off).first?.inkList.first?.count, 5)
    }

    @Test func removingTheRegistrationRestoresThePreviousBehavior() async throws {
      let o = try await opened()
      let tools = o.annotations.tools
      let registration = try await tools.setInkBehavior(
        InkToolBehavior(joinWindow: .zero, straightens: false), for: .ink)
      registration.unregister()
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false))
    }

    @Test func callingTheSetterTwiceStacksTheRegistrations() async throws {
      let o = try await opened()
      let tools = o.annotations.tools
      let first = try await tools.setInkBehavior(
        InkToolBehavior(joinWindow: .zero, straightens: false), for: .ink)
      let second = try await tools.setInkBehavior(
        InkToolBehavior(joinWindow: .milliseconds(300), straightens: true), for: .ink)
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .milliseconds(300), straightens: true))
      second.unregister()
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .zero, straightens: false))
      first.unregister()
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false))

      // Removed oldest first, the tool still ends where it began.
      let a = try await tools.setInkBehavior(InkToolBehavior(joinWindow: .zero, straightens: false), for: .ink)
      let b = try await tools.setInkBehavior(InkToolBehavior(joinWindow: .seconds(2), straightens: false), for: .ink)
      a.unregister()
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .seconds(2), straightens: false))
      b.unregister()
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false))
    }

    @Test func aNegativeJoinWindowIsRefused() async throws {
      let o = try await opened()
      await #expect {
        try await o.annotations.tools.setInkBehavior(
          InkToolBehavior(joinWindow: .milliseconds(-1), straightens: false), for: .ink)
      } throws: { ($0 as? PDFError)?.code == .invalidInput }
    }

    @Test func registeringRawJSONChangesATool() async throws {
      let o = try await opened()
      let tools = o.annotations.tools
      let registration = try await tools.register(toolJSON: #"{"id":"ink","ink":{"groupStrokesMs":50}}"#)
      expectNoDifference(
        try await tools.inkBehavior(for: .ink),
        InkToolBehavior(joinWindow: .milliseconds(50), straightens: false))
      registration.unregister()
      await #expect {
        try await tools.register(toolJSON: "not json")
      } throws: { ($0 as? PDFError)?.code == .invalidInput }
    }
  }
}
