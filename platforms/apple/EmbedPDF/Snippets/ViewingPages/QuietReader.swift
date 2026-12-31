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
        QuietBar(model: model, session: session, copy: copy).id(ObjectIdentifier(session.reader))
      }
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}

struct QuietBar: View {
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  let copy: (String) -> Void
  @State private var copying = false
  @State private var copyError: String?
  @State private var label = ""
  @State private var zoom = 1.0
  @State private var canZoomIn = false
  @State private var canZoomOut = false

  var body: some View {
    let stage = session.reader.stage
    HStack {
      Text(label).monospacedDigit()
      Spacer()
      Button("Copy") { copying = true }
        .disabled(copying || (session.selection?.rects.isEmpty ?? true))
      Button("Zoom out", systemImage: "minus") { Task { try? await stage.zoomOut() } }
        .disabled(!canZoomOut)
      Text(zoom, format: .percent.precision(.fractionLength(0))).monospacedDigit()
      Button("Zoom in", systemImage: "plus") { Task { try? await stage.zoomIn() } }
        .disabled(!canZoomIn)
    }
    .labelStyle(.iconOnly)
    .padding(8)
    .onDisappear { copying = false }
    .task(id: copying) {
      guard copying else { return }
      await copyText()
      if !Task.isCancelled { copying = false }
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
    if let copyError { Text(copyError) }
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
    copyError = nil
    do {
      let selection = try await session.viewer.selection(for: session.document)
      let text = try await selection.readText()
      guard !Task.isCancelled, !text.isEmpty,
        case let .ready(current) = model.phase, current.reader === session.reader
      else { return }
      copy(text)
    } catch {
      if !Task.isCancelled { copyError = error.detail }
    }
  }
}
