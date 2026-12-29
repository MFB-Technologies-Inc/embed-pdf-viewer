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
      pageInfo = Dictionary(uniqueKeysWithValues: infos.map { ($0.page, $0) })
      selection = TextSelectionModel(selection: try await viewer.selection(for: document))
      let pages = StageReaderModel(
        stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
      // The long press that starts a selection needs the pan to wait for a movement.
      pages.panBeginsOnMovement = true
      (self.viewer, self.document, self.pages) = (viewer, document, pages)
    } catch {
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
    Button("Zoom out", systemImage: "minus.magnifyingglass") { Task { try? await pages.stage.zoomOut() } }
    Button("Zoom in", systemImage: "plus.magnifyingglass") { Task { try? await pages.stage.zoomIn() } }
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
      failure = (error as? PDFError)?.detail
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
      try await viewer.save(document).write(to: url, options: .atomic)
    } catch {
      failure = (error as? PDFError)?.detail ?? error.localizedDescription
    }
  }
}
// snippet.end

// snippet.screen
struct OwnReaderScreen: View {
  let url: URL
  let copyURL: URL
  @State private var reader = OwnReader()

  var body: some View {
    NavigationStack {
      Group {
        if let pages = reader.pages {
          SelectablePages(reader: reader, pages: pages)
            .toolbar {
              ZoomButtons(pages: pages)
              Button("Highlight", systemImage: "highlighter") { Task { await reader.highlight() } }
                .disabled(reader.selection?.rects.isEmpty ?? true)
              Button("Save", systemImage: "square.and.arrow.down") {
                Task { await reader.save(to: copyURL) }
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
