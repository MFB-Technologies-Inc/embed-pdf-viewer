// Show page thumbnails beside the reader, with the current page outlined.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PagesReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()

  var body: some View {
    HStack(spacing: 0) {
      if case let .ready(session) = model.phase {
        ReaderThumbnails(session: session)
          .id(ObjectIdentifier(session.reader))
      }
      PDFReaderView(model: model)
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}

private struct ReaderThumbnails: View {
  let session: PDFReaderModel.Session
  @State private var thumbnails: ThumbnailModel?
  @State private var navigating = false
  @State private var failure: String?

  var body: some View {
    VStack {
      if let failure { Text(failure) }
      if let thumbnails {
        if thumbnails.error != nil { Text("Thumbnail unavailable.") }
        let index = session.reader.pageIndex
        let current = session.pages.indices.contains(index)
          ? session.pages[index].page : nil

        ThumbnailStrip(
          model: thumbnails,
          pages: session.pages,
          current: current,
          axis: .vertical
        ) { page in
          guard !navigating else { return }
          navigating = true
          Task {
            defer { navigating = false }
            do {
              try await session.reader.stage.goToPage(page.page)
              failure = nil
            } catch {
              failure = "Can’t go to that page."
            }
          }
        }
      }
    }
    .frame(width: 120)
    .task {
      guard thumbnails == nil else { return }
      do {
        let render = try await session.viewer.render(for: session.document)
        try Task.checkCancellation()
        thumbnails = ThumbnailModel(render: render, pages: session.pages)
        failure = nil
      } catch {
        if !Task.isCancelled { failure = "Can’t load thumbnails." }
      }
    }
  }
}
