import EmbedPDF
import EmbedPDFModels
import Foundation
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct StageReaderWheelTests {
  func model() async throws -> (StageReaderModel, Task<Void, Never>) {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let url = try #require(Bundle.module.url(forResource: "report", withExtension: "pdf", subdirectory: "Fixtures"))
    let document = try await viewer.open(try Data(contentsOf: url))
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let task = Task { await model.task() }
    return (model, task)
  }

  @Test func aWheelScrollsTheReader() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let before = try await model.stage.camera()
    #expect(await model.wheelScrolled(dx: 0, dy: -40, timeMs: 0))
    #expect(await model.wheelScrolled(dx: 0, dy: -40, timeMs: 16))
    while try await model.stage.isMoving() { try await Task.sleep(for: .milliseconds(10)) }
    #expect(try await model.stage.camera().y != before.y)
  }

  /// scrollChaining is on by default: a wheel that starts at the top edge
  /// pushing up is the parent's.
  @Test func aWheelPastTheTopIsLeftToTheParent() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    #expect(await model.wheelScrolled(dx: 0, dy: 40, timeMs: 0) == false)
  }

  @Test func aWheelScrollsWithPanDisabled() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    model.isPanEnabled = false
    #expect(await model.wheelScrolled(dx: 0, dy: -40, timeMs: 0))
  }

  /// A wheel step stops a zoom's settle animation without the stage's
  /// motion end, so the reader checks the motion itself after the step: the
  /// zoom has ended once the step returns. The animation here is a long
  /// fling under a pinch's end, so the wheel lands while it still runs; a
  /// double tap's 240 ms tween ends the same way.
  @Test func aWheelThatStopsASettlingZoomEndsIt() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await model.stage.fling(velocityX: 0, velocityY: -4000)
    await model.magnifyEnded()
    try #require(model.isZooming)
    #expect(await model.wheelScrolled(dx: 0, dy: -40, timeMs: 0))
    #expect(!model.isZooming)
    #expect(try await !model.stage.isMoving())
  }
}
