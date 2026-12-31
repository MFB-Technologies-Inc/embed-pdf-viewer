// Show the scale of a page, and say when it's only the default.

import EmbedPDF
import SwiftUI

struct ScaleBadge: View {
  let measurement: MeasurementCapability
  let history: HistoryCapability
  let page: PageRef
  @State private var text = ""

  var body: some View {
    Text(text)
      .task(id: page) { await follow() }
      .task(id: page) { await followUndo() }
  }

  private func follow() async {
    let events = measurement.events
    await read()
    for await event in events {
      if case let .scaleChanged(changed, _) = event, changed == page { await read() }
    }
  }

  /// An undo or a redo of a scale sends no `.scaleChanged`.
  private func followUndo() async {
    for await event in history.events {
      if case .undone = event { await read() }
    }
  }

  private func read() async {
    let scale = try? await measurement.pageScale(page)
    guard !Task.isCancelled else { return }
    guard let scale else {
      text = "Unknown scale"
      return
    }
    let ratio = scale.measure?.ratio ?? "Unknown scale"
    text = scale.source == .default ? "\(ratio) (not set)" : ratio
  }
}
