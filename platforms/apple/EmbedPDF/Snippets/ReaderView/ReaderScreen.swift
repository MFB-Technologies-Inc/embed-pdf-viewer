// Show a PDF with search, text selection, tools and links in one SwiftUI view.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReaderScreen: View {
  let data: Data

  var body: some View {
    ReaderScreenContent(data: data).id(data)
  }
}

private struct ReaderScreenContent: View {
  let data: Data
  @State private var model = PDFReaderModel()
  @Environment(\.openURL) private var openURL

  var body: some View {
    PDFReaderView(
      model: model,
      onLinkActivation: { activation in
        // The reader moves to in-document links itself. Opening a web link is up to you.
        // The PDF wrote the address, so open only the kinds a reader expects.
        if case let .uri(uri) = activation, let url = URL(string: uri),
          ["http", "https", "mailto", "tel"].contains(url.scheme?.lowercased())
        {
          openURL(url)
        }
      }
    )
    .task {
      guard case .idle = model.phase else { return }
      await model.open(data, name: "Sample.pdf")
    }
  }
}
