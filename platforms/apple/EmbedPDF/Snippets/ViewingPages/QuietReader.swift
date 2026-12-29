// A quiet reader: facing pages, search, copy, and one small bar with the page and the zoom.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct QuietReader: View {
  let url: URL
  let copy: (String) -> Void
  // No `.tools`, so nothing here draws on the document.
  @State private var model = PDFReaderModel(features: [.search, .selection]) { builder in
    builder.stage(
      StageConfig(
        settings: StageSettingsPatch(
          flow: .paged, spread: .even, zoom: .mode(mode: .fitPage))))
  }

  var body: some View {
    VStack(spacing: 0) {
      PDFReaderView(model: model)
      if case let .ready(session) = model.phase {
        QuietBar(session: session, copy: copy).id(session.document.id)
      }
    }
    .task { await model.open(url) }
  }
}

struct QuietBar: View {
  let session: PDFReaderModel.Session
  let copy: (String) -> Void
  @State private var label = ""
  @State private var zoom = 1.0
  @State private var canZoomIn = false
  @State private var canZoomOut = false

  var body: some View {
    let stage = session.reader.stage
    HStack {
      Text(label).monospacedDigit()
      Spacer()
      Button("Copy") { Task { await copyText() } }
        .disabled(session.selection?.rects.isEmpty ?? true)
      Button("Zoom out", systemImage: "minus") { Task { try? await stage.zoomOut() } }
        .disabled(!canZoomOut)
      Text(zoom, format: .percent.precision(.fractionLength(0))).monospacedDigit()
      Button("Zoom in", systemImage: "plus") { Task { try? await stage.zoomIn() } }
        .disabled(!canZoomIn)
    }
    .labelStyle(.iconOnly)
    .padding(8)
    .task {
      let events = stage.events
      await read(stage)
      for await event in events {
        switch event {
        case .pageChanged, .zoomChanged, .settingsChanged, .viewportChanged: await read(stage)
        default: break
        }
      }
    }
  }

  private func read(_ stage: StageCapability) async {
    // Both pages of a spread that fits, or the current page alone.
    let shown = ((try? await stage.currentPages()) ?? []).map { "\($0.index + 1)" }
    label = "\(shown.joined(separator: "-")) of \(session.pages.count)"
    zoom = (try? await stage.zoomLevel()) ?? zoom
    canZoomIn = (try? await stage.canZoomIn()) ?? false
    canZoomOut = (try? await stage.canZoomOut()) ?? false
  }

  private func copyText() async {
    // Throws `permission-denied` when the document forbids copying.
    guard let selection = try? await session.viewer.selection(for: session.document),
      let text = try? await selection.readText()
    else { return }
    copy(text)
  }
}
