// Copy the reader's selected text with Command-C and a context menu on the Mac.

// snippet.hide
#if os(macOS)
// snippet.show
import AppKit
import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct MacReaderScreen: View {
  let url: URL

  var body: some View {
    MacReaderScreenContent(url: url).id(url)
  }
}

private struct MacReaderScreenContent: View {
  let url: URL
  @State private var copying = false
  @State private var model = PDFReaderModel()

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .contextMenu { copyButton }
        .toolbar { copyButton.keyboardShortcut("c", modifiers: .command) }
    }
    .task { await model.open(url) }
    .task(id: copying) {
      guard copying else { return }
      defer { copying = false }
      await copy()
    }
  }

  // Disabled with nothing selected, so Command-C is left to the search field.
  private var copyButton: some View {
    Button("Copy") { copying = true }
      .disabled(session?.selection?.rects.isEmpty ?? true)
  }

  private func copy() async {
    // Throws `permission-denied` when the document forbids copying.
    guard let session,
      let selection = try? await session.viewer.selection(for: session.document),
      let text = try? await selection.readText(), !text.isEmpty,
      !Task.isCancelled, self.session?.reader === session.reader
    else { return }
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(text, forType: .string)
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
// snippet.hide
#endif
