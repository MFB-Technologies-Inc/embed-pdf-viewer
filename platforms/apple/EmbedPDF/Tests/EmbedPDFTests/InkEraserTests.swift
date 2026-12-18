import CustomDump
import EmbedPDF
import Foundation
import Testing

extension BaseSuite {
  /// The ink eraser, driven through the interaction hub as a touch screen drives it.
  @Suite
  struct InkEraserTests {
    func opened() async throws
      -> (PDFViewer, DocumentInfo, AnnotationCapability, InteractionCapability, PageRef)
    {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", history: true))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("report"))
      let annotations = try await viewer.annotations(for: document)
      try await annotations.refresh()
      let interaction = try await viewer.interaction(for: document)
      return (viewer, document, annotations, interaction, try await viewer.pages(of: document)[0].page)
    }

    /// One finger's sample at a page point.
    func touch(_ phase: PointerPhase, _ x: Double, _ y: Double, on page: PageRef) -> PointerSample {
      PointerSample(
        phase: phase, viewport: Point(x: x, y: y), page: PointerPageHit(page: page, point: Point(x: x, y: y)),
        modifiers: Modifiers(), pointerType: .touch)
    }

    /// Sends a gesture through `points`, and waits until the kernel thread has run it.
    func erase(_ points: [(Double, Double)], with interaction: InteractionCapability, on page: PageRef)
      async throws
    {
      for (index, (x, y)) in points.enumerated() {
        let phase: PointerPhase = index == 0 ? .down : index == points.count - 1 ? .up : .move
        interaction.dispatchPointer(touch(phase, x, y, on: page))
      }
      _ = try await interaction.cursor()
    }

    func paths(_ ref: AnnotationRef, in annotations: AnnotationCapability) async throws -> [[Point]]? {
      try await annotations.get(ref)?.ink?.inkList
    }

    /// Waits up to 2 seconds for `condition`.
    func eventually(_ condition: () async throws -> Bool) async throws -> Bool {
      for _ in 0..<200 {
        if try await condition() { return true }
        try await Task.sleep(for: .milliseconds(10))
      }
      return false
    }

    @Test
    func oneEraseIsOneUndoStep() async throws {
      let (viewer, document, annotations, interaction, page) = try await opened()
      let long = try await annotations.create(
        InkAnnotationDraft(inkList: [[Point(x: 100, y: 300), Point(x: 200, y: 300)]]), on: page)
      let short = try await annotations.create(
        InkAnnotationDraft(inkList: [[Point(x: 300, y: 300), Point(x: 310, y: 300)]]), on: page)
      let history = try await viewer.history(for: document)
      let before = (try await paths(long, in: annotations), try await paths(short, in: annotations))
      try await interaction.activateTool(.inkEraser)

      try await erase(
        [(150, 280), (150, 320), (305, 320), (305, 280), (305, 280)], with: interaction, on: page)

      #expect(try await eventually { try await paths(long, in: annotations)?.count == 2 })
      #expect(try await annotations.get(short) == nil)
      #expect(try await eventually { try await history.canUndo() })
      try await history.undo()
      #expect(try await eventually { try await annotations.get(short) != nil })
      let after = (try await paths(long, in: annotations), try await paths(short, in: annotations))
      expectNoDifference(after.0, before.0)
      expectNoDifference(after.1, before.1)
    }

    @Test
    func theEraserWidthIsItsStrokeWidthDefault() async throws {
      let (_, _, annotations, interaction, page) = try await opened()
      let long = try await annotations.create(
        InkAnnotationDraft(inkList: [[Point(x: 100, y: 300), Point(x: 200, y: 300)]]), on: page)
      let width = try #require(try await annotations.get(long)?.ink?.strokeWidth)
      try await annotations.tools.updateDefaults(InkAnnotationPatch(strokeWidth: 40), for: .inkEraser)
      try await interaction.activateTool(.inkEraser)

      try await erase([(150, 280), (150, 320), (150, 320)], with: interaction, on: page)

      #expect(try await eventually { try await paths(long, in: annotations)?.count == 2 })
      let cut = try #require(try await paths(long, in: annotations))
      let reach = 20 + width / 2
      let left = try #require(cut[0].last)
      let right = try #require(cut[1].first)
      #expect(abs(left.x - (150 - reach)) < 0.01, "\(cut)")
      #expect(abs(right.x - (150 + reach)) < 0.01, "\(cut)")
    }
  }
}
