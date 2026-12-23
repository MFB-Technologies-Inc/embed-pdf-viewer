// Show page thumbnails beside the reader, with the current page outlined.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PagesReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()
  @State private var thumbnails: ThumbnailModel?

  var body: some View {
    HStack(spacing: 0) {
      if let session, let thumbnails {
        ThumbnailStrip(
          model: thumbnails, pages: session.pages, current: currentPage(in: session), axis: .vertical
        ) { page in
          Task { try? await session.viewer.pageNavigator(for: session.document).goToPage(page.page) }
        }
        .frame(width: 120)
      }
      PDFReaderView(model: model)
    }
    .task { await model.open(url) }
    // One thumbnail model per document, made once its session is ready.
    .task(id: session?.document.id) {
      thumbnails = nil
      guard let session,
        let render = try? await session.viewer.render(for: session.document)
      else { return }
      thumbnails = ThumbnailModel(render: render, pages: session.pages)
    }
  }

  private func currentPage(in session: PDFReaderModel.Session) -> PageRef? {
    let index = session.reader.pageIndex
    return session.pages.indices.contains(index) ? session.pages[index].page : nil
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
