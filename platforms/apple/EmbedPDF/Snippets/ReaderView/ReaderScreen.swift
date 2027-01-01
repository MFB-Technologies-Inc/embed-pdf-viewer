// Show a PDF with search, text selection, tools and links in one SwiftUI view.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ConfirmingReader: View {
  let data: Data
  @Environment(\.openURL) private var openURL
  @State private var destination: URL?

  var body: some View {
    DataReaderScreen(data: data, askToOpen: { destination = $0 })
      .sheet(isPresented: Binding(
        get: { destination != nil }, set: { if !$0 { destination = nil } }
      )) {
        if let url = destination {
          VStack {
            ScrollView {
              if let host = url.host(percentEncoded: true) { Text(verbatim: host) }
              Text(verbatim: url.absoluteString)
            }
            Button("Cancel", role: .cancel) { destination = nil }
            Button("Open") {
              destination = nil
              openURL(url)
            }
          }
          .padding()
        }
      }
  }
}

struct DataReaderScreen: View {
  let data: Data
  let askToOpen: (URL) -> Void

  var body: some View {
    ReaderScreenContent(data: data, askToOpen: askToOpen).id(data)
  }
}

private struct ReaderScreenContent: View {
  let data: Data
  let askToOpen: (URL) -> Void
  @State private var model = PDFReaderModel()

  var body: some View {
    PDFReaderView(
      model: model,
      onLinkActivation: { activation in
        // The reader moves to in-document links itself. Opening a web link is up to you.
        // The PDF wrote the address, so open only the kinds a reader expects.
        if case let .uri(uri) = activation, let url = URL(string: uri),
          ["http", "https", "mailto", "tel"].contains(url.scheme?.lowercased())
        {
          askToOpen(url)
        }
      }
    )
    .task {
      guard case .idle = model.phase else { return }
      await model.open(data, name: "Sample.pdf")
    }
  }
}
