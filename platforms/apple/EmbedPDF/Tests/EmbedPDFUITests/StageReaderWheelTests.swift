import EmbedPDF
import EmbedPDFModels
import Foundation
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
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
}
