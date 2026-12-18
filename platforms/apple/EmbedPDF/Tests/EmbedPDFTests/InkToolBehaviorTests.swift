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
      try await o.annotations.drafts.finishInkDraft()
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
      let read1 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read1,
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false))
      let read2 = try await tools.inkBehavior(for: .inkHighlight)
      expectNoDifference(read2,
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: true))
      let read3 = try await tools.inkBehavior(for: .square)
      expectNoDifference(read3, nil)
      let read4 = try await tools.inkBehavior(for: "no-such-tool")
      expectNoDifference(read4, nil)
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
      let read5 = try await o.annotations.tools.inkBehavior(for: .ink)
      expectNoDifference(read5,
        InkToolBehavior(joinWindow: .zero, straightens: false))
    }

    @Test func aHighlighterStraightensANearlyStraightStrokeUnlessTurnedOff() async throws {
      let wobble: [(Double, Double)] = [
        (100, 100), (140, 103), (180, 99), (220, 102), (260, 100),
      ]
      let on = try await opened()
      try await on.interaction.activateTool(.inkHighlight)
      try await stroke(on, wobble)
      let read6 = try await inks(on).first?.inkList.first?.count
      expectNoDifference(read6, 2)

      let off = try await opened()
      try await off.annotations.tools.setInkBehavior(
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false), for: .inkHighlight)
      try await off.interaction.activateTool(.inkHighlight)
      try await stroke(off, wobble)
      let read7 = try await inks(off).first?.inkList.first

      // As drawn: the same points the plain ink tool, which never
      // straightens, keeps for the same stroke.
      let plain = try await opened()
      try await plain.interaction.activateTool(.ink)
      try await stroke(plain, wobble)
      let drawn = try await inks(plain).first?.inkList.first
      #expect((drawn?.count ?? 0) > 2)
      expectNoDifference(read7, drawn)
    }

    @Test func removingTheRegistrationRestoresThePreviousBehavior() async throws {
      let o = try await opened()
      let tools = o.annotations.tools
      let registration = try await tools.setInkBehavior(
        InkToolBehavior(joinWindow: .zero, straightens: false), for: .ink)
      registration.unregister()
      let read8 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read8,
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false))
    }

    @Test func callingTheSetterTwiceStacksTheRegistrations() async throws {
      let o = try await opened()
      let tools = o.annotations.tools
      let first = try await tools.setInkBehavior(
        InkToolBehavior(joinWindow: .zero, straightens: false), for: .ink)
      let second = try await tools.setInkBehavior(
        InkToolBehavior(joinWindow: .milliseconds(300), straightens: true), for: .ink)
      let read9 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read9,
        InkToolBehavior(joinWindow: .milliseconds(300), straightens: true))
      second.unregister()
      let read10 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read10,
        InkToolBehavior(joinWindow: .zero, straightens: false))
      first.unregister()
      let read11 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read11,
        InkToolBehavior(joinWindow: .milliseconds(800), straightens: false))

      // Removed oldest first, the tool still ends where it began.
      let a = try await tools.setInkBehavior(InkToolBehavior(joinWindow: .zero, straightens: false), for: .ink)
      let b = try await tools.setInkBehavior(InkToolBehavior(joinWindow: .seconds(2), straightens: false), for: .ink)
      a.unregister()
      let read12 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read12,
        InkToolBehavior(joinWindow: .seconds(2), straightens: false))
      b.unregister()
      let read13 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read13,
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
      let read14 = try await tools.inkBehavior(for: .ink)
      expectNoDifference(read14,
        InkToolBehavior(joinWindow: .milliseconds(50), straightens: false))
      registration.unregister()
      await #expect {
        try await tools.register(toolJSON: "not json")
      } throws: { ($0 as? PDFError)?.code == .invalidInput }
    }
  }
}
