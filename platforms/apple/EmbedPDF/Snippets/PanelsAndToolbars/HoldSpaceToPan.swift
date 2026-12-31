// Apply to the focused reader for one ready session, with .id(ObjectIdentifier(session.reader)).
import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SpaceToPan: ViewModifier {
  let session: PDFReaderModel.Session
  @FocusState private var focused: Bool
  @State private var send: AsyncStream<Bool>.Continuation?
  @State private var worker: Task<Void, Never>?
  @State private var pushed = false
  @State private var failure = false

  func body(content: Content) -> some View {
    content
      .focusable()
      .focused($focused)
      .onKeyPress(.space, phases: .all) { press in
        guard let send else { return .ignored }
        if press.phase != .repeat { send.yield(press.phase == .down) }
        return .handled
      }
      .onChange(of: focused) { if !focused { send?.yield(false) } }
      .overlay(alignment: .bottom) {
        if failure {
          Button("Retry Space to pan") { start() }
        }
      }
      .onAppear { start() }
      .onDisappear { worker?.cancel() }
  }

  private func start() {
    let previous = worker
    previous?.cancel()
    worker = Task {
      await previous?.value
      await observe()
    }
  }

  private func restore(_ tools: InteractionCapability) async throws {
    guard pushed else { return }
    try await tools.popTool()
    pushed = false
  }

  private func observe() async {
    do {
      let tools = try await session.viewer.interaction(for: session.document)
      try Task.checkCancellation()
      try await restore(tools)
      try Task.checkCancellation()
      failure = false
      let (keys, sender) = AsyncStream.makeStream(of: Bool.self)
      send = sender
      defer { sender.finish(); send = nil }
      focused = true
      for await down in keys {
        if Task.isCancelled { break }
        if down && !pushed && focused {
          guard try await tools.canUseTool(.pan) else { failure = true; continue }
          guard !Task.isCancelled, focused else { continue }
          try await tools.pushTool(.pan)
          pushed = true
        } else if !down {
          try await restore(tools)
        }
      }
      try await restore(tools)
    } catch {
      if pushed || !Task.isCancelled { failure = true }
    }
  }
}
