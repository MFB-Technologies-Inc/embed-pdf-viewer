// A quiet reader: facing pages, search, copy, and one small bar with the page and the zoom.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct QuietReader: View {
  let url: URL
  let copy: (String) -> Void

  var body: some View {
    QuietReaderContent(url: url, copy: copy).id(url)
  }
}

private struct QuietReaderContent: View {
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
        QuietBar(session: session, copy: copy).id(ObjectIdentifier(session.reader))
      }
    }
    .task { await model.open(url) }
  }
}

struct QuietBar: View {
  let session: PDFReaderModel.Session
  let copy: (String) -> Void
  private enum Action { case copy, zoomIn, zoomOut }
  @State private var action: Action?
  @State private var label = ""
  @State private var zoom = 1.0
  @State private var canZoomIn = false
  @State private var canZoomOut = false

  var body: some View {
    let stage = session.reader.stage
    HStack {
      Text(label).monospacedDigit()
      Spacer()
      Button("Copy") { action = .copy }
        .disabled(session.selection?.rects.isEmpty ?? true)
      Button("Zoom out", systemImage: "minus") { action = .zoomOut }
        .disabled(!canZoomOut)
      Text(zoom, format: .percent.precision(.fractionLength(0))).monospacedDigit()
      Button("Zoom in", systemImage: "plus") { action = .zoomIn }
        .disabled(!canZoomIn)
    }
    .labelStyle(.iconOnly)
    .padding(8)
    .disabled(action != nil)
    .task(id: action) {
      guard let action else { return }
      defer { self.action = nil }
      switch action {
      case .copy: await copyText()
      case .zoomIn: try? await stage.zoomIn()
      case .zoomOut: try? await stage.zoomOut()
      }
    }
    .task {
      let events = stage.events
      await read(stage)
      for await event in events {
        guard !Task.isCancelled else { return }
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
    let newLabel = "\(shown.joined(separator: "-")) of \(session.pages.count)"
    let newZoom = (try? await stage.zoomLevel()) ?? zoom
    let newCanZoomIn = (try? await stage.canZoomIn()) ?? false
    let newCanZoomOut = (try? await stage.canZoomOut()) ?? false
    guard !Task.isCancelled else { return }
    (label, zoom, canZoomIn, canZoomOut) = (newLabel, newZoom, newCanZoomIn, newCanZoomOut)
  }

  private func copyText() async {
    // Throws `permission-denied` when the document forbids copying.
    guard let selection = try? await session.viewer.selection(for: session.document),
      let text = try? await selection.readText(), !Task.isCancelled
    else { return }
    copy(text)
  }
}
