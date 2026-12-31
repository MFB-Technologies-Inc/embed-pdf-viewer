// Draw a scrollbar beside the pages, with a thumb to drag.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReaderWithScrollbar: View {
  let reader: StageReaderModel

  var body: some View {
    StageReaderView(model: reader)
      .overlay(alignment: .trailing) { PageScrollbar(stage: reader.stage) }
      .id(ObjectIdentifier(reader))
  }
}

struct PageScrollbar: View {
  let stage: StageCapability
  @State private var metrics: StageScrollMetrics?
  @State private var isShown = false
  @State private var offsets: AsyncStream<Double>.Continuation?
  @State private var dragStart: Double?

  var body: some View {
    GeometryReader { track in
      if let metrics, metrics.scrollableY, metrics.scrollHeight > metrics.clientHeight {
        let range = metrics.scrollHeight - metrics.clientHeight
        // In a long document the true size would be too small to grab.
        let thumb = min(
          track.size.height,
          max(36, track.size.height * metrics.clientHeight / metrics.scrollHeight)
        )
        let travel = track.size.height - thumb
        let top = travel * metrics.scrollTop / range
        ZStack(alignment: .top) {
          Color.clear.contentShape(.rect)
            .onTapGesture { press in
              // Above or below the thumb: one view up or down.
              let step = press.y < top ? -metrics.clientHeight : metrics.clientHeight
              stage.scrollBy(StageScrollToOptions(top: step))
            }
          Capsule().fill(.secondary).frame(width: 8, height: thumb)
            .offset(y: top)
            .gesture(
              DragGesture(coordinateSpace: .global)
                .onChanged { drag in
                  guard travel > 0, range > 0 else { return }
                  let start = dragStart ?? metrics.scrollTop
                  dragStart = start
                  offsets?.yield(start + drag.translation.height / travel * range)
                }
                .onEnded { _ in dragStart = nil })
        }
      }
    }
    .frame(width: 16)
    .opacity(isShown ? 1 : 0)
    .allowsHitTesting(isShown)
    .accessibilityHidden(true)
    .task { await follow() }
    .task {
      let stream = AsyncStream<Double>.makeStream(bufferingPolicy: .bufferingNewest(1))
      offsets = stream.continuation
      dragStart = nil
      for await offset in stream.stream {
        guard !Task.isCancelled else { break }
        try? await stage.scrollTo(StageScrollToOptions(top: offset))
      }
      stream.continuation.finish()
    }
    // Again when a drag ends, so the bar doesn't stay after a thumb that was held still.
    .task(id: [metrics?.scrollTop, dragStart]) {
      isShown = true
      try? await Task.sleep(for: .seconds(1.5))
      if !Task.isCancelled, dragStart == nil { isShown = false }
    }
  }

  private func refresh() async {
    let value = try? await stage.scrollMetrics()
    if !Task.isCancelled { metrics = value }
  }

  private func follow() async {
    let events = stage.events
    await refresh()
    for await event in events {
      guard !Task.isCancelled else { return }
      switch event {
      case .cameraChanged, .settingsChanged, .viewportChanged:
        await refresh()
      default: break
      }
    }
  }
}
