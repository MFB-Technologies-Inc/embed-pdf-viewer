import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

@MainActor
struct TaggedReader: View {
  let model: PDFReaderModel
  let owner: PDFReaderModel.Session
  let goToField: (FormFieldRef) -> Void
  @State private var tag: (FormField, FormWidgetRecord)?

  // snippet.tag
  var body: some View {
    PDFReaderView(model: model) { page, session in
      if session.viewer === owner.viewer, session.document.id == owner.document.id,
        let (field, box) = tag, box.page == page.page,
        let info = session.pageInfo(for: page) {
        let rect = page.localRect(box.bounds, info: info)
        Button(field.family == .signature ? "Sign here" : "Fill in") {
          goToField(field.fieldRef)
        }
        .font(.caption)
        .buttonStyle(.borderedProminent)
        .position(x: rect.midX, y: max(16, rect.minY - 16))
      }
    }
    .task { await follow() }
  }
  // snippet.end

  private func follow() async {
    let changes = owner.viewer.observeStateRevisions()
    await update()
    for await _ in changes {
      if Task.isCancelled { return }
      await update()
    }
    tag = nil
  }

  private func update() async {
    do {
      let form = try await owner.viewer.form(for: owner.document)
      guard try await form.status() == .ready,
        let field = try await form.validate().missing.first,
        let box = try await form.widgets(of: field.fieldRef).first,
        field.widgets.contains(where: { $0.annotationRef == box.annotationRef })
      else { tag = nil; return }
      try Task.checkCancellation()
      tag = (field, box)
    } catch { tag = nil }
  }
}
