// Compose reader views from the models for one open document.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

// snippet.exportAttachment
struct SaveAttachment: View {
  @Binding var content: AttachmentContent?
  @State private var exporting = false

  var body: some View {
    Button("Save copy") { exporting = true }
      .disabled(content == nil)
      .fileExporter(
        isPresented: $exporting,
        document: content.map { AttachmentExportDocument(data: $0.data) },
        contentType: .data,
        defaultFilename: content?.name ?? "Attachment"
      ) { _ in content = nil }
  }
}
// snippet.end

// snippet.attachmentPanel
struct AttachmentsSheet: View {
  let model: AttachmentModel

  var body: some View {
    AttachmentPanel(model: model)
  }
}
// snippet.end

// snippet.forms
struct FormReader: View {
  let session: PDFReaderModel.Session
  let form: FormLayerModel

  var body: some View {
    StageReaderView(
      model: session.reader,
      pageOverlay: { page in
        if let info = session.pageInfo(for: page) {
          FormLayer(
            drawnRevision: session.reader.presentedRevision(for: page.page), info: info, model: form,
            passesTouches: false, visiblePage: page)
        }
      },
      overlayTakesTap: { page, point in
        guard let info = session.pageInfo(for: page) else { return false }
        return FormLayer.takesTap(
          at: point, on: page, info: info, model: form, passesTouches: false)
      }
    )
    .task { await form.start() }
  }
}
// snippet.end

// snippet.historyControls
struct ReaderWithHistory: View {
  let session: PDFReaderModel.Session
  let history: HistoryModel

  var body: some View {
    StageReaderView(model: session.reader)
      .toolbar {
        ToolbarItem { HistoryControls(model: history) }
      }
  }
}
// snippet.end

// snippet.outlinePanel
struct BookmarksSheet: View {
  let model: OutlineModel
  /// Show the destination and ask before opening it.
  let askToOpen: (URL) -> Void

  var body: some View {
    OutlinePanel(model: model) { activation in
      // The PDF wrote this address, so open only the kinds a reader expects.
      if case let .uri(uri) = activation, let url = URL(string: uri),
        ["http", "https", "mailto", "tel"].contains(url.scheme?.lowercased())
      {
        askToOpen(url)
      }
    }
  }
}
// snippet.end

// snippet.pageImage
struct VisiblePageImage: View {
  let render: RenderCapability
  let info: PageInfo
  @State private var isOnScreen = true

  var body: some View {
    PageImageView(render: render, page: info.page, scale: 2, isOnScreen: isOnScreen)
      .trackingScrollVisibility($isOnScreen)
  }
}
// snippet.end

// snippet.searchHighlights
struct SearchResultsReader: View {
  let session: PDFReaderModel.Session
  let search: SearchModel

  var body: some View {
    StageReaderView(model: session.reader) { page in
      if let info = session.pageInfo(for: page) {
        SearchHighlightOverlay(model: search, visiblePage: page, info: info)
      }
    }
  }
}
// snippet.end

// snippet.links
struct ReaderWithLinks: View {
  let session: PDFReaderModel.Session
  /// Show the destination and ask before opening it.
  let askToOpen: (URL) -> Void

  var body: some View {
    StageReaderView(model: session.reader, onLinkActivation: { activation in
      // The PDF wrote this address, so open only the kinds a reader expects.
      if case let .uri(uri) = activation, let url = URL(string: uri),
        ["http", "https", "mailto", "tel"].contains(url.scheme?.lowercased())
      {
        askToOpen(url)
      }
    })
  }
}
// snippet.end

// snippet.textSelection
struct SelectionReader: View {
  let session: PDFReaderModel.Session
  let selection: TextSelectionModel

  var body: some View {
    StageReaderView(model: session.reader) { page in
      if let info = session.pageInfo(for: page) {
        TextSelectionOverlay(model: selection, visiblePage: page, info: info, activation: .longPress)
      }
    }
  }
}
// snippet.end

// snippet.tiledPage
@MainActor
func tiledPage(render: RenderCapability, info: PageInfo) async throws -> (TiledPageImage, RenderViewDemand) {
  let demand = try await render.viewDemand("reader")
  let model = TiledPageModel(render: render, demand: demand, page: info.page)

  let image = TiledPageImage(
    model: model, unrotatedSize: CGSize(width: info.width, height: info.height),
    deviceScale: 2, visibleRect: nil)
  // Dispose of this demand when the surface goes away.
  return (image, demand)
}
// snippet.end
