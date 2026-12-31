// Show your own screen while nothing is open, and a second try after a failure.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PhasesScreen: View {
  let recentFiles: [URL]
  @State private var model = PDFReaderModel()
  @State private var url: URL?
  @State private var attempt = 0
  @State private var lastStarted = 0

  var body: some View {
    PDFReaderView(model: model)
      .overlay {
        if case .idle = model.phase {
          // The reader draws nothing yet.
          List(recentFiles, id: \.self) { file in
            Button(file.lastPathComponent) { open(file) }
          }
        }
      }
      .overlay(alignment: .bottom) {
        if case .failed = model.phase, let url {
          Button("Try again") { open(url) }.padding()
        }
      }
      .task(id: attempt) {
        guard !Task.isCancelled, let url, attempt != lastStarted else { return }
        lastStarted = attempt
        switch model.phase {
        case .idle, .failed:
          await model.open(url)
        default:
          break
        }
      }
  }

  private func open(_ url: URL) {
    self.url = url
    attempt += 1
  }
}
