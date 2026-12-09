// Show a PDF in a SwiftUI reader with search, text selection, tools and links.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()

  var body: some View {
    PDFReaderView(model: model)
      .task { await model.open(url) }
  }
}
