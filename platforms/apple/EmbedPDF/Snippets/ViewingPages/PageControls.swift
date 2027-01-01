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
  @State private var zoom: Double?
  @State private var canGoBack = false
  @State private var canGoOn = false
  @State private var canZoomIn = false
  @State private var canZoomOut = false

  var body: some View {
    let stage = session.reader.stage
    HStack {
      Button("Previous", systemImage: "chevron.left") {
        Task { try? await stage.previousPage() }
      }
      .disabled(!canGoBack)
      Text("Page \(session.reader.pageIndex + 1) of \(session.pages.count)")
      Button("Next", systemImage: "chevron.right") {
        Task { try? await stage.nextPage() }
      }
      .disabled(!canGoOn)
      Button("Zoom out", systemImage: "minus") {
        Task { try? await stage.zoomOut() }
      }
      .keyboardShortcut("-")
      .disabled(!canZoomOut)
      if let zoom { Text(zoom, format: .percent.precision(.fractionLength(0))) }
      Button("Zoom in", systemImage: "plus") {
        Task { try? await stage.zoomIn() }
      }
      .keyboardShortcut("=")
      .disabled(!canZoomIn)
      Button("Fit width") {
        Task { try? await stage.fitWidth() }
      }
    }
    .labelStyle(.iconOnly)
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
  @Binding var draft: String?
  @State private var failure: String?
  @State private var navigating = false

  var body: some View {
    VStack(alignment: .leading) {
      HStack {
        TextField("Page", text: Binding(
          get: { draft ?? String(session.reader.pageIndex + 1) },
          set: {
            draft = $0
            failure = nil
          }))
          .frame(width: 48)
          .disabled(navigating)
          .onSubmit { navigate() }

        Text("of \(session.pages.count)")
        if draft != nil {
          Button("Show current page") {
            draft = nil
            failure = nil
          }
        }
      }
      if draft != nil {
        Text("Current page: \(session.reader.pageIndex + 1)")
      }
      if let failure { Text(failure) }
    }
    .id(ObjectIdentifier(session.reader))
  }

  private func navigate() {
    guard !navigating, let submitted = draft else { return }
    guard let number = Int(submitted),
      number > 0, number <= session.pages.count else {
      failure = "Enter a page from 1 to \(session.pages.count)."
      return
    }
    failure = nil
    navigating = true
    Task {
      defer { navigating = false }
      do {
        try await session.reader.stage.goToPageIndex(number - 1)
        if draft == submitted { draft = nil }
      } catch {
        if draft == submitted {
          failure = "Couldn't go to that page. Try again."
        }
      }
    }
  }
}
// snippet.end

// snippet.keys
struct KeyboardReader: View {
  let session: PDFReaderModel.Session
  var rightToLeft = false

  var body: some View {
    StageReaderView(model: session.reader)
      .focusable()
      .onKeyPress(keys: [.leftArrow, .rightArrow, .home, .end]) { press in
        let stage = session.reader.stage
        let key = press.key
        Task {
          switch key {
          case .home:
            try? await stage.goToFirstPage()
          case .end:
            try? await stage.goToLastPage()
          case .rightArrow where !rightToLeft,
               .leftArrow where rightToLeft:
            try? await stage.nextPage()
          default:
            try? await stage.previousPage()
          }
        }
        return .handled
      }
      .id(ObjectIdentifier(session.reader))
  }
}
// snippet.end

// snippet.numbers
struct NumberedReader: View {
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
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}
// snippet.end
