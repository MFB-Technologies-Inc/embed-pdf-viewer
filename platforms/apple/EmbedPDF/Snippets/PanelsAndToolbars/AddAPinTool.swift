// Add a tool of your own: a tap while it's active reports where a pin goes.

import EmbedPDF
import Foundation

/// Gets every pointer sample while a tool that enables `pin` is active.
///
/// The hub calls it on the viewer's kernel thread only, which is what makes `@unchecked` safe here.
final class PinHandler: InteractionHandler, @unchecked Sendable {
  private let pins: AsyncStream<PointerPageHit>.Continuation
  private var start: PointerSample?
  private var last: (at: Point, when: ContinuousClock.Instant)?
  init(pins: AsyncStream<PointerPageHit>.Continuation) { self.pins = pins }

  func enabledFor(tool: InteractionTool) -> Bool { tool.enables.contains("pin") }

  // `true` takes the gesture, so no other handler sees it.
  func onDown(sample: PointerSample) -> Bool {
    start = sample.page == nil ? nil : sample
    return start != nil
  }

  // A drag places no pin.
  func onMove(sample: PointerSample) {
    if let start, !isNear(start.viewport, sample.viewport) { self.start = nil }
  }

  // Wait for the up, because a pinch starts with a down too and is then cancelled.
  func onUp(sample: PointerSample) {
    defer { start = nil }
    guard let start, let hit = start.page, isNear(start.viewport, sample.viewport) else { return }
    // The reader can deliver one quick tap twice.
    let now = ContinuousClock.now
    if let last, isNear(last.at, start.viewport), now - last.when < .milliseconds(500) { return }
    last = (start.viewport, now)
    pins.yield(hit)
  }

  // Left out, a cancel would count as an up.
  func onCancel(sample: PointerSample) { start = nil }

  private func isNear(_ a: Point, _ b: Point) -> Bool { hypot(a.x - b.x, a.y - b.y) < 8 }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().interaction())
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")
guard document.status == .ready else {
  throw PDFError(.notReady, detail: "Open an unlocked PDF for this example")
}
let interaction = try await viewer.interaction(for: document)

let (pins, continuation) = AsyncStream.makeStream(of: PointerPageHit.self)
let tool = try await interaction.registerTool(
  InteractionTool(id: "pin", cursor: "crosshair", enables: ["pin"]))
let handler = try await interaction.registerHandler(
  PinHandler(pins: continuation), id: "app.pin", priority: 10)
try await interaction.activateTool("pin")

// snippet.hide
guard let page = try await viewer.pages(of: document).first?.page else {
  throw PDFError(.notFound, detail: "No page for the pin")
}
for phase in [PointerPhase.down, .up] {
  interaction.dispatchPointer(
    PointerSample(
      phase: phase, viewport: Point(x: 10, y: 10),
      page: PointerPageHit(page: page, point: Point(x: 100, y: 145)), modifiers: Modifiers()))
}
// snippet.show
for await pin in pins {
  // `point` is in page points, from the top left of the unrotated page.
  print("Pin at", pin.point)
  break
}

try await interaction.activateDefaultTool()
handler.unregister()
tool.unregister()
// snippet.hide
try await viewer.destroy()
