// Show a PDF with search, text selection, tools and links in one SwiftUI view.

// snippet.hide
import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI
// snippet.show

struct ReaderScreen: View {
  let data: Data
  @State private var model = PDFReaderModel()
  @Environment(\.openURL) private var openURL

  var body: some View {
    PDFReaderView(
      model: model,
      onLinkActivation: { activation in
        // The reader moves to in-document links itself. Opening a web link is up to you.
        if case let .uri(uri) = activation, let url = URL(string: uri) { openURL(url) }
      }
    )
    .task { await model.open(data, name: "Sample.pdf") }
  }
}
