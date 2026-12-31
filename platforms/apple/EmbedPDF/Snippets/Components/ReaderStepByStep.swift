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
  var failure: String?

  func open(_ url: URL) async {
    do {
      let viewer = try PDFViewer(
        ViewerConfigBuilder().stage(StageConfig()).render(RenderConfig())
          .interaction().selection().annotation())
      try await viewer.start()
      let document = try await viewer.open(try Data(contentsOf: url), name: url.lastPathComponent)
      let infos = try await viewer.pages(of: document)
      let pageInfo = Dictionary(uniqueKeysWithValues: infos.map { ($0.page, $0) })
      let selection = TextSelectionModel(selection: try await viewer.selection(for: document))
      let pages = StageReaderModel(
        stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
      // The long press that starts a selection needs the pan to wait for a movement.
      try Task.checkCancellation()
      self.selection = selection
      self.pageInfo = pageInfo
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
  @State private var zoomIn: Bool?
  let pages: StageReaderModel

  var body: some View {
    HStack {
      Button("Zoom out", systemImage: "minus.magnifyingglass") { zoomIn = false }
      Button("Zoom in", systemImage: "plus.magnifyingglass") { zoomIn = true }
    }
    .disabled(zoomIn != nil)
    .task(id: zoomIn) {
      guard let zoomIn else { return }
      defer { self.zoomIn = nil }
      if zoomIn { try? await pages.stage.zoomIn() } else { try? await pages.stage.zoomOut() }
    }
  }
}
// snippet.end

// snippet.highlight
extension OwnReader {
  /// Highlights the selected text and clears the selection.
  func highlight() async {
    guard let viewer, let document else { return }
    do {
      _ = try await viewer.annotations(for: document).drafts.createFromSelection(tool: .highlight)
    } catch {
      if !Task.isCancelled { failure = error.detail }
    }
  }
}
// snippet.end

// snippet.save
extension OwnReader {
  /// The PDF with the highlights in it.
  func save(to url: URL) async {
    guard let viewer, let document else { return }
    do {
      let bytes = try await viewer.save(document)
      try Task.checkCancellation()
      try bytes.write(to: url, options: .withoutOverwriting)
    } catch {
      guard !Task.isCancelled else { return }
      failure = (error as? PDFError)?.detail ?? error.localizedDescription
    }
  }
}
// snippet.end

// snippet.screen
struct OwnReaderScreen: View {
  let url: URL
  let copyURL: URL

  var body: some View {
    OwnReaderScreenContent(url: url, copyURL: copyURL).id(url)
  }
}

private struct OwnReaderScreenContent: View {
  let url: URL
  let copyURL: URL
  private enum Action { case highlight, save }
  @State private var action: Action?
  @State private var reader = OwnReader()

  var body: some View {
    NavigationStack {
      Group {
        if let pages = reader.pages {
          SelectablePages(reader: reader, pages: pages)
            .toolbar {
              ZoomButtons(pages: pages)
              Button("Highlight", systemImage: "highlighter") { action = .highlight }
                .disabled(reader.selection?.rects.isEmpty ?? true)
              Button("Save", systemImage: "square.and.arrow.down") {
                action = .save
              }
            }
            .disabled(action != nil)
            .task(id: action) {
              guard let action else { return }
              defer { self.action = nil }
              switch action {
              case .highlight: await reader.highlight()
              case .save: await reader.save(to: copyURL)
              }
            }
        } else {
          ProgressView()
        }
      }
      .safeAreaInset(edge: .bottom) { if let failure = reader.failure { Text(failure) } }
    }
    .task { await reader.open(url) }
  }
}
// snippet.end
