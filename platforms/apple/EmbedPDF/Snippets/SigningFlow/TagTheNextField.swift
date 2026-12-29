// Pin a tag beside the next field the signer still has to fill in.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct TaggedReader: View {
  let model: PDFReaderModel
  @State private var next: (field: FormField, box: FormWidgetRecord)?

  var body: some View {
    PDFReaderView(model: model) { page, session in
      if let next, next.box.page == page.page, let info = session.pageInfo(for: page) {
        let box = page.localRect(next.box.bounds, info: info)
        Text(next.field.family == .signature ? "Sign here" : "Fill in")
          .font(.caption).padding(.horizontal, 6)
          .background(.yellow, in: .capsule)
          .position(x: box.minX, y: box.minY)
          .allowsHitTesting(false)
      }
    }
    .task(id: session?.document.id) { await follow() }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  private func follow() async {
    next = nil
    guard let session, let form = try? await session.viewer.form(for: session.document) else { return }
    let revisions = session.viewer.observeStateRevisions()
    try? await form.refresh()
    await find(in: form)
    for await _ in revisions { await find(in: form) }
  }

  private func find(in form: FormCapability) async {
    guard let field = try? await form.validate().missing.first,
      let box = try? await form.widgets(of: field.fieldRef).first
    else { return next = nil }
    if next?.box != box { next = (field, box) }
  }
}
