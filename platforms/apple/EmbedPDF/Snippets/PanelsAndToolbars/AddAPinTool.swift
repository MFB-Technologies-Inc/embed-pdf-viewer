// Add a tool of your own: a tap while it's active reports where a pin goes.

import EmbedPDF
import Foundation

/// Gets every pointer sample while a tool that enables `pin` is active.
final class PinHandler: InteractionHandler {
  let pins: AsyncStream<PointerPageHit>.Continuation
  init(pins: AsyncStream<PointerPageHit>.Continuation) { self.pins = pins }

  func enabledFor(tool: InteractionTool) -> Bool { tool.enables.contains("pin") }

  // Runs on the viewer's kernel thread, so hand the point over and return.
  // `true` takes the gesture, so no other handler sees it.
  func onDown(sample: PointerSample) -> Bool {
    guard let hit = sample.page else { return false }
    pins.yield(hit)
    return true
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().interaction())
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")
let interaction = try await viewer.interaction(for: document)

let (pins, continuation) = AsyncStream.makeStream(of: PointerPageHit.self)
let tool = try await interaction.registerTool(
  InteractionTool(id: "pin", cursor: "crosshair", enables: ["pin"]))
let handler = try await interaction.registerHandler(
  PinHandler(pins: continuation), id: "app.pin", priority: 10)
try await interaction.activateTool("pin")

// snippet.hide
let page = try await viewer.pages(of: document)[0].page
interaction.dispatchPointer(
  PointerSample(
    phase: .down, viewport: Point(x: 10, y: 10),
    page: PointerPageHit(page: page, point: Point(x: 100, y: 145)), modifiers: Modifiers()))
// snippet.show
for await pin in pins {
  // `point` is in page points, from the top left of the unrotated page.
  print("Pin at", pin.point)
  break
}

handler.unregister()
tool.unregister()
// snippet.hide
try await viewer.destroy()
