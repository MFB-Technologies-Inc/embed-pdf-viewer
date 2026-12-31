// Float a menu above the selected text, with Copy and Highlight.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class Highlights {
  let session: PDFReaderModel.Session
  private(set) var busy = false
  private(set) var message = ""

  init(session: PDFReaderModel.Session) { self.session = session }

  func highlight(in model: PDFReaderModel) {
    guard !busy else { return }
    busy = true
    message = ""
    Task {
      defer { busy = false }
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        guard try await annotations.canCreate() else { message = "Highlighting isn't allowed."; return }
        guard case let .ready(now) = model.phase, now.reader === session.reader else {
          message = "The document changed."
          return
        }
        let marks = try await annotations.drafts.createFromSelection(tool: .highlight)
        message = marks.isEmpty ? "Check the page for a highlight." : "Highlighted."
      } catch { message = error.localizedDescription }
    }
  }
}

struct ReaderWithSelectionMenu: View {
  let highlights: Highlights
  let model: PDFReaderModel
  let copy: (String) -> Void
  @State private var failure = ""
  @State private var anchor: SelectionAnchor?

  var body: some View {
    PDFReaderView(model: model) { page, session in
      // Marks where the selection is. The menu itself goes over the reader, below.
      if let anchor, anchor.page == page.page, session.selection?.isSelecting == false,
        let info = session.pageInfo(for: page)
      {
        let frame = page.localRect(anchor.bounds, info: info)
        Color.clear
          .frame(width: frame.width, height: frame.height)
          .anchorPreference(key: SelectionBoundsKey.self, value: .bounds) { $0 }
          .offset(x: frame.minX, y: frame.minY)
          .allowsHitTesting(false)
      }
    }
    // Not in the page overlay: a tap there also reaches the page, which clears the selection.
    .overlayPreferenceValue(SelectionBoundsKey.self) { bounds in
      GeometryReader { geometry in
        // Only while the selection is in view: otherwise the menu would leave the reader with it.
        if let bounds, let session, geometry.frame(in: .local).intersects(geometry[bounds]) {
          let frame = geometry[bounds]
          SelectionMenu(session: session, copy: copy, failure: $failure) {
            failure = ""
            highlights.highlight(in: model)
          }
            .position(x: frame.midX, y: max(24, frame.minY - 28))
        }
      }
    }
    .disabled(highlights.busy)
    .safeAreaInset(edge: .bottom) {
      if !failure.isEmpty { Text(failure) } else { Text(highlights.message) }
    }
    .task(id: session?.selection?.rects) {
      guard let session else { return anchor = nil }
      do {
        let next = try await session.viewer.selection(for: session.document).anchor()
        if !Task.isCancelled { anchor = next }
      } catch {
        if !Task.isCancelled { anchor = nil; failure = error.localizedDescription }
      }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase, session.reader === highlights.session.reader { session } else { nil }
  }
}

struct SelectionMenu: View {
  let session: PDFReaderModel.Session
  let copy: (String) -> Void
  @Binding var failure: String
  let highlight: () -> Void
  @State private var work: Task<Void, Never>?

  var body: some View {
    HStack {
      Button("Copy") { work = Task { await copyText() } }
      Button("Highlight", action: highlight)
    }
    .disabled(work != nil)
    .onDisappear { work?.cancel(); work = nil }
    .buttonStyle(.bordered)
    .padding(6)
    .background(.regularMaterial, in: .capsule)
    .fixedSize()
  }

  private func copyText() async {
    defer { if !Task.isCancelled { work = nil } }
    // Throws `permission-denied` when the document forbids copying.
    failure = ""
    do {
      let selection = try await session.viewer.selection(for: session.document)
      let text = try await selection.readText()
      guard !Task.isCancelled else { return }
      guard !text.isEmpty else { failure = "Select text to copy."; return }
      copy(text)
    } catch { if !Task.isCancelled { failure = error.localizedDescription } }
  }
}

private struct SelectionBoundsKey: PreferenceKey {
  static var defaultValue: Anchor<CGRect>? { nil }
  static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
    value = value ?? nextValue()
  }
}
