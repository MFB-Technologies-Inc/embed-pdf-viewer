// Apply to the focused reader for one ready session, with .id(ObjectIdentifier(session.reader)).
import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SpaceToPan: ViewModifier {
  let session: PDFReaderModel.Session
  @FocusState private var focused: Bool
  @State private var send: AsyncStream<Bool>.Continuation?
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
      .overlay(alignment: .bottom) { if failure { Text("Check the active tool.") } }
      .task {
        do {
          let tools = try await session.viewer.interaction(for: session.document)
          try Task.checkCancellation()
          let (keys, sender) = AsyncStream.makeStream(of: Bool.self)
          send = sender
          defer { sender.finish(); send = nil }
          focused = true
          var pushed = false
          for await down in keys {
            if Task.isCancelled { break }
            if down && !pushed && focused {
              guard try await tools.canUseTool(.pan) else { failure = true; continue }
              try await tools.pushTool(.pan)
              pushed = true
            } else if !down && pushed {
              try await tools.popTool()
              pushed = false
            }
          }
          if pushed { try await tools.popTool() }
        } catch {
          if !Task.isCancelled { failure = true }
        }
      }
  }
}
