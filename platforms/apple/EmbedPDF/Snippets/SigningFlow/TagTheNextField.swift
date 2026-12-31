import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

@MainActor
struct TaggedReader: View {
  let model: PDFReaderModel
  let document: DocumentInfo
  let field: FormField
  let box: FormWidgetRecord
  let next: () -> Void

  var body: some View {
    PDFReaderView(model: model) { page, session in
      if session.document.id == document.id, box.page == page.page,
        field.widgets.contains(where: { $0.annotationRef == box.annotationRef }),
        let info = session.pageInfo(for: page) {
        let rect = page.localRect(box.bounds, info: info)
        Button(field.family == .signature ? "Sign here" : "Fill in", action: next)
          .font(.caption)
          .buttonStyle(.borderedProminent)
          .position(x: rect.midX, y: max(16, rect.minY - 16))
      }
    }
  }
}
