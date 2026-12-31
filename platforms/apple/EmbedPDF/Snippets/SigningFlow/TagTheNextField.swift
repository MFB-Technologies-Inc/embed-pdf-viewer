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
      if session.reader === owner.reader,
        let (field, box) = tag, box.page == page.page,
        let info = session.pageInfo(for: page) {
        let rect = page.localRect(box.bounds, info: info)
        Button(field.family == .signature ? "Sign here" : "Fill in") {
          guard case let .ready(current) = model.phase, current.reader === owner.reader else { return }
          goToField(field.fieldRef)
        }
        .font(.caption)
        .buttonStyle(.borderedProminent)
        .position(x: rect.midX, y: max(16, rect.minY - 16))
      }
    }
    .task(id: ObjectIdentifier(owner.reader)) { await follow() }
  }
  // snippet.end

  private func follow() async {
    tag = nil
    let changes = owner.viewer.observeStateRevisions()
    await update()
    for await _ in changes {
      if Task.isCancelled { return }
      await update()
    }
    if !Task.isCancelled { tag = nil }
  }

  private func update() async {
    do {
      let form = try await owner.viewer.form(for: owner.document)
      guard try await form.status() == .ready,
        let field = try await form.validate().missing.first,
        let box = try await form.widgets(of: field.fieldRef).first,
        field.widgets.contains(where: { $0.annotationRef == box.annotationRef })
      else {
        if !Task.isCancelled { tag = nil }
        return
      }
      try Task.checkCancellation()
      tag = (field, box)
    } catch { if !Task.isCancelled { tag = nil } }
  }
}
