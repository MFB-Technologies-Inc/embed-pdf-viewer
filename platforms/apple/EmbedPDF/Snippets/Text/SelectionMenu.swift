// Float a menu above the selected text, with Copy and Highlight.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReaderWithSelectionMenu: View {
  let model: PDFReaderModel
  let copy: (String) -> Void

  var body: some View {
    PDFReaderView(model: model) { page, session in
      SelectionMenu(session: session, page: page, copy: copy)
    }
  }
}

struct SelectionMenu: View {
  let session: PDFReaderModel.Session
  let page: StageVisiblePage
  let copy: (String) -> Void
  @State private var anchor: SelectionAnchor?

  var body: some View {
    ZStack {
      if let anchor, anchor.page == page.page, session.selection?.isSelecting == false,
        let info = session.pageInfo(for: page)
      {
        let frame = page.localRect(anchor.bounds, info: info)
        HStack {
          Button("Copy") { Task { await copyText() } }
          Button("Highlight") { Task { await highlight() } }
        }
        .buttonStyle(.bordered)
        .padding(6)
        .background(.regularMaterial, in: .capsule)
        .fixedSize()
        .position(x: frame.midX, y: frame.minY - 28)
      }
    }
    .task(id: session.selection?.rects) {
      let selection = try? await session.viewer.selection(for: session.document)
      anchor = try? await selection?.anchor()
    }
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
