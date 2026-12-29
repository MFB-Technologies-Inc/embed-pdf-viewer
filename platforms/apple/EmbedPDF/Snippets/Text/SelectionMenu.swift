// Float a menu above the selected text, with Copy and Highlight.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReaderWithSelectionMenu: View {
  let model: PDFReaderModel
  let copy: (String) -> Void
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
          SelectionMenu(session: session, copy: copy)
            .position(x: frame.midX, y: max(24, frame.minY - 28))
        }
      }
    }
    .task(id: session?.selection?.rects) {
      guard let session else { return anchor = nil }
      let selection = try? await session.viewer.selection(for: session.document)
      anchor = try? await selection?.anchor()
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}

struct SelectionMenu: View {
  let session: PDFReaderModel.Session
  let copy: (String) -> Void

  var body: some View {
    HStack {
      Button("Copy") { Task { await copyText() } }
      Button("Highlight") { Task { await highlight() } }
    }
    .buttonStyle(.bordered)
    .padding(6)
    .background(.regularMaterial, in: .capsule)
    .fixedSize()
  }

  private func copyText() async {
    // Throws `permission-denied` when the document forbids copying.
    guard let selection = try? await session.viewer.selection(for: session.document),
      let text = try? await selection.readText()
    else { return }
    copy(text)
  }

  private func highlight() async {
    let annotations = try? await session.viewer.annotations(for: session.document)
    // One highlight per page the selection covers. It clears the selection afterwards.
    _ = try? await annotations?.drafts.createFromSelection(tool: .highlight)
  }
}

private struct SelectionBoundsKey: PreferenceKey {
  static var defaultValue: Anchor<CGRect>? { nil }
  static func reduce(value: inout Anchor<CGRect>?, nextValue: () -> Anchor<CGRect>?) {
    value = value ?? nextValue()
  }
}
