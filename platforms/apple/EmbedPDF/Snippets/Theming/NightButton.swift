// Switch the reader's controls between light and dark, whatever the system does.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct NightReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()
  @AppStorage("isNight") private var isNight = false

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        // Behind the pages. The pages themselves keep the colors of the file.
        .background(isNight ? Color.black : Color(white: 0.92))
        .toolbar { Toggle("Night", systemImage: "moon", isOn: $isNight) }
    }
    .preferredColorScheme(isNight ? .dark : .light)
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}
