import EmbedPDF
import SwiftUI

/// Place over the stage for as long as box zoom is active.
struct ZoomBox: View {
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
    .onChange(of: dragging) { _, active in
      if !active && started {
        started = false
        input?.yield(.cancel)
      }
    }
    .task { await followDrag() }
  }

  private func followDrag() async {
    let stream = AsyncStream<Input>.makeStream()
    input = stream.continuation
    defer { input = nil; started = false; box = nil }
    do {
      for await event in stream.stream {
        try Task.checkCancellation()
        switch event {
        case .begin(let p): try await stage.beginZoomDrag(at: Point(x: p.x, y: p.y))
        case .move(let p): try await stage.moveZoomDrag(to: Point(x: p.x, y: p.y))
        case .end: try await stage.endZoomDrag()
        case .cancel: try await stage.cancelZoomDrag()
        }
        box = try await stage.zoomBox()
      }
    } catch {
      if !Task.isCancelled { problem = error.localizedDescription }
    }
    // The view's task can already be cancelled.
    _ = await Task { try? await stage.cancelZoomDrag() }.value
  }
}
