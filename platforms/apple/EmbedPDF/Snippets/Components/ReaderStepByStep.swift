// The small reader with text selection, zoom buttons, a highlighter button and saving.

import EmbedPDF
import EmbedPDFUI
import Observation
import SwiftUI

// snippet.selectionModel
@MainActor
@Observable
final class OwnReader {
  private(set) var viewer: PDFViewer?
  private(set) var document: DocumentInfo?
  private(set) var pages: StageReaderModel?
  private(set) var selection: TextSelectionModel?
  /// The size and rotation of each page, which an overlay needs.
  private(set) var pageInfo: [PageRef: PageInfo] = [:]
  private(set) var failure: String?
  private(set) var operation: Task<Void, Never>?
  private(set) var savedURL: URL?
  private(set) var markCount: Int?

  private func perform(_ work: @escaping @MainActor () async -> Void) {
    guard operation == nil, pages != nil else { return }
    failure = nil
    savedURL = nil
    markCount = nil
    operation = Task {
      defer { self.operation = nil }
      await work()
    }
  }

  private var opening: Task<Void, Never>?

  func open(_ url: URL) async {
    guard pages == nil, failure == nil else { return }
    if let opening {
      await opening.value
      return
    }
    let task = Task { await self.load(url) }
    opening = task
    await task.value
    opening = nil
  }

  private func load(_ url: URL) async {
    do {
      let viewer = try PDFViewer(
        ViewerConfigBuilder().stage(StageConfig()).render(RenderConfig())
          .interaction().selection().annotation())
      try await viewer.start()
      let document = try await viewer.open(try Data(contentsOf: url), name: url.lastPathComponent)
      guard document.status == .ready else {
        if !Task.isCancelled { failure = "Open an unlocked PDF." }
        return
      }
      let infos = try await viewer.pages(of: document)
      let pageInfo = Dictionary(uniqueKeysWithValues: infos.map { ($0.page, $0) })
      let selection = TextSelectionModel(selection: try await viewer.selection(for: document))
      let pages = StageReaderModel(
        stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
      try Task.checkCancellation()
      self.selection = selection
      self.pageInfo = pageInfo
      // Let a long press start a selection before the page pans.
      pages.panBeginsOnMovement = true
      (self.viewer, self.document, self.pages) = (viewer, document, pages)
    } catch {
      guard !Task.isCancelled else { return }
      failure = (error as? PDFError)?.detail ?? error.localizedDescription
    }
  }
}
// snippet.end

// snippet.selectionView
struct SelectablePages: View {
  let reader: OwnReader
  let pages: StageReaderModel

  var body: some View {
    StageReaderView(model: pages) { page in
      if let selection = reader.selection, let info = reader.pageInfo[page.page] {
        TextSelectionOverlay(model: selection, visiblePage: page, info: info, activation: .longPress)
      }
    }
  }
}
// snippet.end

// snippet.zoom
struct ZoomButtons: View {
  let pages: StageReaderModel

  var body: some View {
    HStack {
      Button("Zoom out", systemImage: "minus.magnifyingglass") {
        Task { try? await pages.stage.zoomOut() }
      }
      Button("Zoom in", systemImage: "plus.magnifyingglass") {
        Task { try? await pages.stage.zoomIn() }
      }
    }
  }
}
// snippet.end

// snippet.highlight
extension OwnReader {
  func highlight() {
    guard let viewer, let document else { return }
    perform { [self] in
      do throws(PDFError) {
        let annotations = try await viewer.annotations(for: document)
        guard try await annotations.canCreate() else {
          failure = "This document doesn't allow highlights."
          return
        }

        let marks = try await annotations.drafts
          .createFromSelection(tool: .highlight, clear: false)

        guard !marks.isEmpty else {
          failure = "No highlight was confirmed. Check the selection."
          return
        }
        markCount = marks.count
        await selection?.clear()
      } catch {
        failure = error.detail
      }
    }
  }
}
// snippet.end

// snippet.save
extension OwnReader {
  func save(to url: URL) {
    guard let viewer, let document else { return }
    perform { [self] in
      do {
        let bytes = try await viewer.save(document)
        try bytes.write(to: url, options: .withoutOverwriting)
        savedURL = url
      } catch {
        failure = (error as? PDFError)?.detail
          ?? error.localizedDescription
      }
    }
  }
}
// snippet.end

// snippet.screen
struct OwnReaderScreen: View {
  let url: URL
  let copyURL: URL
  let reader: OwnReader

  var body: some View {
    NavigationStack {
      VStack {
        if let pages = reader.pages {
          SelectablePages(reader: reader, pages: pages)
            .toolbar {
              ZoomButtons(pages: pages)
              Button("Highlight", systemImage: "highlighter") { reader.highlight() }
                .disabled(reader.operation != nil || (reader.selection?.rects.isEmpty ?? true))
              Button("Save", systemImage: "square.and.arrow.down") { reader.save(to: copyURL) }
                .disabled(reader.operation != nil)
            }
            .disabled(reader.operation != nil)
        } else if reader.failure == nil {
          ProgressView()
        }
      }
      .safeAreaInset(edge: .bottom) {
        if reader.operation != nil {
          ProgressView()
        } else if let failure = reader.failure {
          Text(failure)
        } else if let url = reader.savedURL {
          Text("Saved \(url.lastPathComponent)")
        } else if let count = reader.markCount {
          Text("Highlights confirmed: \(count)")
        }
      }
    }
    .task { await reader.open(url) }
  }
}
// snippet.end
