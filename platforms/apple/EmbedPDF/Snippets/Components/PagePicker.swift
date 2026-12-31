// Let the user pick a page from a grid of thumbnails with a number under each.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PagePicker: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  @Binding var picked: PageRef?

  var body: some View {
    PageGrid(viewer: viewer, document: document, picked: $picked)
      .id(document.id)
      .id(ObjectIdentifier(viewer))
  }
}

private struct PageGrid: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  @Binding var picked: PageRef?
  @State private var pages: [PageInfo] = []
  @State private var thumbnails: ThumbnailModel?

  var body: some View {
    ScrollView {
      if let thumbnails {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 120))], spacing: 16) {
          ForEach(pages, id: \.page) { page in
            VStack {
              ThumbnailCell(
                model: thumbnails, page: page, isCurrent: page.page == picked, axis: .vertical, size: 120
              ) { picked = page.page }
              // VoiceOver reads the number from the cell already.
              Text("\(page.index + 1)").font(.caption).accessibilityHidden(true)
            }
          }
        }
        .padding()
      }
    }
    .task(id: document.id) {
      guard let render = try? await viewer.render(for: document),
        let pages = try? await viewer.pages(of: document), !Task.isCancelled
      else { return }
      self.pages = pages
      thumbnails = ThumbnailModel(render: render, pages: pages)
    }
  }
}
