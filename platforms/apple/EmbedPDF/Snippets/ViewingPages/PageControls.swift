// Show the current page and zoom beside a reader, with keys to turn pages and a number per page.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.controls
struct PageControls: View {
  let session: PDFReaderModel.Session

  var body: some View {
    PageControlsContent(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct PageControlsContent: View {
  let session: PDFReaderModel.Session
  private enum Action { case previousPage, nextPage, zoomOut, zoomIn, fitWidth }
  @State private var action: Action?
  @State private var zoom: Double?
  @State private var canGoBack = false
  @State private var canGoOn = false
  @State private var canZoomIn = false
  @State private var canZoomOut = false

  var body: some View {
    let stage = session.reader.stage
    HStack {
      Button("Previous", systemImage: "chevron.left") { action = .previousPage }
        .disabled(!canGoBack)
      Text("Page \(session.reader.pageIndex + 1) of \(session.pages.count)")
      Button("Next", systemImage: "chevron.right") { action = .nextPage }
        .disabled(!canGoOn)
      Button("Zoom out", systemImage: "minus") { action = .zoomOut }
        .keyboardShortcut("-")
        .disabled(!canZoomOut)
      if let zoom { Text(zoom, format: .percent.precision(.fractionLength(0))) }
      Button("Zoom in", systemImage: "plus") { action = .zoomIn }
        .keyboardShortcut("=")
        .disabled(!canZoomIn)
      Button("Fit width") { action = .fitWidth }
    }
    .labelStyle(.iconOnly)
    .disabled(action != nil)
    .task(id: action) {
      guard let action else { return }
      defer { self.action = nil }
      switch action {
      case .previousPage: try? await stage.previousPage()
      case .nextPage: try? await stage.nextPage()
      case .zoomOut: try? await stage.zoomOut()
      case .zoomIn: try? await stage.zoomIn()
      case .fitWidth: try? await stage.fitWidth()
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

  /// Side by side, the last page isn't the only one without a next, so ask instead of counting.
  private func read(_ stage: StageCapability) async {
    let zoom = try? await stage.zoomLevel()
    let canGoBack = await (try? stage.canGoPrevious()) ?? false
    let canGoOn = await (try? stage.canGoNext()) ?? false
    let canZoomIn = await (try? stage.canZoomIn()) ?? false
    let canZoomOut = await (try? stage.canZoomOut()) ?? false
    guard !Task.isCancelled else { return }
    self.zoom = zoom
    self.canGoBack = canGoBack
    self.canGoOn = canGoOn
    self.canZoomIn = canZoomIn
    self.canZoomOut = canZoomOut
  }
}
// snippet.end

// snippet.field
struct PageNumberField: View {
  let session: PDFReaderModel.Session

  var body: some View {
    PageNumberFieldContent(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct PageNumberFieldContent: View {
  let session: PDFReaderModel.Session
  @State private var target: Int?
  @State private var text = ""

  var body: some View {
    HStack {
      TextField("Page", text: $text)
        .frame(width: 48)
        .onSubmit {
          if let number = Int(text), number > 0, number <= session.pages.count {
            target = number - 1
          } else {
            text = "\(session.reader.pageIndex + 1)"
          }
        }
      Text("of \(session.pages.count)")
    }
    .task(id: target) {
      guard let target else { return }
      try? await session.reader.stage.goToPageIndex(target)
      if !Task.isCancelled { self.target = nil }
    }
    .onChange(of: session.reader.pageIndex, initial: true) { _, index in text = "\(index + 1)" }
  }
}
// snippet.end

// snippet.keys
struct KeyboardReader: View {
  let session: PDFReaderModel.Session
  var rightToLeft = false

  var body: some View {
    KeyboardReaderContent(session: session, rightToLeft: rightToLeft).id(ObjectIdentifier(session.reader))
  }
}

private struct KeyboardReaderContent: View {
  let session: PDFReaderModel.Session
  var rightToLeft = false
  @State private var key: KeyEquivalent?

  var body: some View {
    StageReaderView(model: session.reader)
      .focusable()
      .onKeyPress(keys: [.leftArrow, .rightArrow, .home, .end]) { press in
        key = press.key
        return .handled
      }
      .task(id: key) {
        guard let key else { return }
        let stage = session.reader.stage
        switch key {
        case .home: try? await stage.goToFirstPage()
        case .end: try? await stage.goToLastPage()
        case .rightArrow where !rightToLeft, .leftArrow where rightToLeft:
          try? await stage.nextPage()
        default: try? await stage.previousPage()
        }
        if !Task.isCancelled { self.key = nil }
      }
  }
}
// snippet.end

// snippet.numbers
struct NumberedReader: View {
  let url: URL

  var body: some View {
    NumberedReaderContent(url: url).id(url)
  }
}

private struct NumberedReaderContent: View {
  let url: URL
  @State private var model = PDFReaderModel { builder in
    builder.stage(
      StageConfig(
        settings: StageSettingsPatch(
          pageFrame: PageFrameInsets(top: 0, right: 0, bottom: 24, left: 0))))
  }

  var body: some View {
    PDFReaderView(model: model) { page, _ in
      // The overlay is the page's own frame, so step below it into the room `pageFrame` kept.
      Text("\(page.pageIndex + 1)")
        .font(.caption)
        .frame(height: 24)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
        .offset(y: 24)
        .allowsHitTesting(false)
    }
    .task { await model.open(url) }
  }
}
// snippet.end
