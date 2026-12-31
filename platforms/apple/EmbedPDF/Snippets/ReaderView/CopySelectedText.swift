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
  @State private var copyError: String?
  @State private var copying = false
  @State private var model = PDFReaderModel()

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .safeAreaInset(edge: .bottom) { if let copyError { Text(copyError) } }
        .contextMenu { copyButton }
        .toolbar { copyButton.keyboardShortcut("c", modifiers: .command) }
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
    .onDisappear { copying = false }
    .task(id: copying) {
      guard copying else { return }
      await copy()
      if !Task.isCancelled { copying = false }
    }
  }

  // Disabled with nothing selected, so Command-C is left to the search field.
  private var copyButton: some View {
    Button("Copy") { copying = true }
      .disabled(copying || (session?.selection?.rects.isEmpty ?? true))
  }

  private func copy() async {
    guard let session else { return }
    copyError = nil
    do {
      let selection = try await session.viewer.selection(for: session.document)
      let text = try await selection.readText()
      guard !Task.isCancelled, !text.isEmpty, self.session?.reader === session.reader else { return }
      let pasteboard = NSPasteboard.general
      pasteboard.clearContents()
      if !pasteboard.setString(text, forType: .string) {
        copyError = "Couldn't copy the selected text."
      }
    } catch {
      if !Task.isCancelled { copyError = error.detail }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
// snippet.hide
#endif
