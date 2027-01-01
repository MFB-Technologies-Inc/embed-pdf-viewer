// Add a tool of your own: a tap while it's active reports where a pin goes.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.handler
/// Gets every pointer sample while a tool that enables `pin` is active.
///
/// The hub calls it on the viewer's kernel thread only, which is what makes `@unchecked` safe here.
final class PinHandler: InteractionHandler, @unchecked Sendable {
  private var start: PointerSample?
  private var lastDrag: (hit: PointerPageHit, when: ContinuousClock.Instant)?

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
    // A forwarded gesture can be followed by a synthesized tap.
    let now = ContinuousClock.now
    if start.clickCount == nil {
      lastDrag = (hit, now)
    } else {
      defer { lastDrag = nil }
      if let lastDrag, lastDrag.hit.page == hit.page,
        lastDrag.hit.point == hit.point,
        now - lastDrag.when < .milliseconds(500) { return }
    }
    Task { @MainActor in print("Pin at", hit.page, hit.point) }
  }

  // Left out, a cancel would count as an up.
  func onCancel(sample: PointerSample) { start = nil }

  private func isNear(_ a: Point, _ b: Point) -> Bool { hypot(a.x - b.x, a.y - b.y) < 8 }
}

// snippet.end

// snippet.controls
@MainActor @Observable
final class PinTool {
  fileprivate var worker: Task<Void, Never>?
  private var tool: Registration?
  private(set) var handler: Registration?
  private(set) var change: Task<Void, Error>?
  private var interaction: InteractionCapability?

  func install(in session: PDFReaderModel.Session) async throws {
    let hub = try await session.viewer.interaction(for: session.document)
    tool = try await hub.registerTool(
      InteractionTool(id: "pin", cursor: "crosshair", enables: ["pin"]))
    interaction = hub
    handler = try await hub.registerHandler(PinHandler(), id: "app.pin", priority: 10)
  }

  func select(_ pin: Bool) async throws {
    guard let interaction, handler != nil, change == nil else {
      throw PDFError(.conflict, detail: "Pin unavailable or switching")
    }
    let task = Task {
      if pin {
        guard try await interaction.canUseTool("pin") else {
          throw PDFError(.permissionDenied, detail: "Pin unavailable")
        }
        if try await interaction.activeToolID() != "pin" {
          try await interaction.activateTool("pin")
        }
      } else {
        try await Self.leave(interaction)
      }
    }
    change = task
    defer { change = nil }
    try await task.value
  }

  private static func leave(_ hub: InteractionCapability) async throws {
    guard try await hub.activeToolID() == "pin" else { return }
    let preferred = try await hub.defaultToolID()
    if preferred != "pin", try await hub.canUseTool(preferred) {
      try await hub.activateTool(preferred)
    } else {
      guard try await hub.canUseTool(.pointer) else {
        throw PDFError(.operationFailed, detail: "No return tool available")
      }
      try await hub.activateTool(.pointer)
    }
    guard try await hub.activeToolID() != "pin" else {
      throw PDFError(.operationFailed, detail: "Pin is still active")
    }
  }

  func remove() async throws {
    guard let hub = interaction else { return }
    interaction = nil
    _ = await change?.result  // The caller of select handles the result.
    do {
      try await Self.leave(hub)
    } catch let error as PDFError where error.code == .instanceClosed {
      // Closing the document already removed its tools.
    } catch {
      interaction = hub
      throw error
    }
    handler?.unregister()
    tool?.unregister()
    handler = nil
    tool = nil
  }
}

struct PinControls: View {
  let session: PDFReaderModel.Session
  var follow: @MainActor (
    PDFReaderModel.Session, @escaping @MainActor @Sendable () async throws -> Void
  ) async throws -> Void = { session, _ in
    let hub = try await session.viewer.interaction(for: session.document)
    for await _ in hub.events { }
  }
  let pin: PinTool
  @State private var worker: Task<Void, Never>?
  @State private var failed = false

  var body: some View {
    HStack {
      Group {
        Button("Pin") { select(true) }
        Button("Cancel Pin") { select(false) }
      }
      .disabled(pin.handler == nil || pin.change != nil)
      if failed { Text("Check the active tool and default.") }
    }
    .onAppear {
      let previous = pin.worker
      previous?.cancel()
      worker = Task {
        await previous?.value
        do {
          try await pin.remove()
          try Task.checkCancellation()
          try await pin.install(in: session)
          try Task.checkCancellation()
          failed = false
          try await follow(session) { try await pin.select(true) }
        } catch {
          if !Task.isCancelled { failed = true }
        }
        do { try await pin.remove() } catch { failed = true }
      }
      pin.worker = worker
    }
    .onDisappear { worker?.cancel() }
  }

  private func select(_ active: Bool) {
    Task {
      do {
        try await pin.select(active)
        failed = false
      } catch { failed = true }
    }
  }
}
// snippet.end
