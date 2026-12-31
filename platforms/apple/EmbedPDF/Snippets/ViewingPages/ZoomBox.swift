import EmbedPDF
import EmbedPDFUI
import SwiftUI

/// Place over the stage for as long as box zoom is active.
struct ZoomBox: View {
  let session: PDFReaderModel.Session

  var body: some View {
    ZoomGesture(stage: session.reader.stage).id(ObjectIdentifier(session.reader))
  }
}

private struct ZoomGesture: View {
  let stage: StageCapability
  private enum Input { case begin(CGPoint), move(CGPoint), end, cancel }
  @State private var input: AsyncStream<Input>.Continuation?
  @GestureState private var dragging = false
  @State private var started = false
  @State private var box: Rect?
  @State private var problem: String?

  var body: some View {
    ZStack(alignment: .topLeading) {
      Color.clear.contentShape(Rectangle())
      if let box {
        Rectangle().fill(.tint.opacity(0.08)).strokeBorder(.tint, style: StrokeStyle(lineWidth: 1, dash: [4]))
          .frame(width: box.width, height: box.height)
          .offset(x: box.x, y: box.y)
          .allowsHitTesting(false)
      }
      if let problem { Text(problem).background(.bar) }
    }
    .gesture(
      DragGesture(minimumDistance: 0)
        .updating($dragging) { _, active, _ in active = true }
        .onChanged { value in
          guard let input else { return }
          if !started {
            started = true
            input.yield(.begin(value.startLocation))
          }
          input.yield(.move(value.location))
        }
        .onEnded { value in
          guard started else { return }
          started = false
          input?.yield(.move(value.location))
          input?.yield(.end)
        })
    .task(id: dragging) {
      guard !dragging else { return }
      // Give onEnded its turn before treating a reset as an interruption.
      await Task.yield()
      guard !Task.isCancelled, !dragging, started else { return }
      started = false
      input?.yield(.cancel)
    }
    .task { await followDrag() }
  }

  private func followDrag() async {
    let stream = AsyncStream<Input>.makeStream()
    input = stream.continuation
    problem = nil
    var accepting = false

    for await event in stream.stream {
      guard !Task.isCancelled else { break }

      do {
        switch event {
        case .begin(let p):
          problem = nil
          try await stage.beginZoomDrag(at: Point(x: p.x, y: p.y))
          accepting = true

        case .move(let p):
          guard accepting else { continue }
          try await stage.moveZoomDrag(to: Point(x: p.x, y: p.y))

        case .end:
          guard accepting else { continue }
          try await stage.endZoomDrag()
          accepting = false

        case .cancel:
          try await stage.cancelZoomDrag()
          accepting = false
        }

        guard !Task.isCancelled else { break }
        let current = try await stage.zoomBox()
        guard !Task.isCancelled else { break }
        box = current
      } catch {
        accepting = false
        box = nil
        guard !Task.isCancelled else { break }
        problem = error.localizedDescription
        try? await stage.cancelZoomDrag()
      }
    }
    stream.continuation.finish()
    input = nil
    started = false
    box = nil
    // Only cleanup runs outside the cancelled view task. Wait for it to finish.
    _ = await Task { try? await stage.cancelZoomDrag() }.value
  }
}
