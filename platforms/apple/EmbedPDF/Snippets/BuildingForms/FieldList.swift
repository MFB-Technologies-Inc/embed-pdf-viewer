// List the document's fields by page, and take the designer to the one they tap.

import EmbedPDF
import EmbedPDFModels
import SwiftUI

// snippet.list
/// Beside the reader, in design mode. A field with boxes on two pages is listed on both.
struct FieldList: View {
  let session: PDFReaderModel.Session
  @State private var pages: [(number: Int, boxes: [Box])] = []

  struct Box: Identifiable {
    let name: String
    let widget: AnnotationRef
    var id: AnnotationRef { widget }
  }

  var body: some View {
    List {
      ForEach(pages, id: \.number) { page in
        Section("Page \(page.number)") {
          ForEach(page.boxes) { box in
            Button(box.name) { Task { try? await show(box) } }
          }
        }
      }
    }
    .task(id: session.document.id) { try? await follow() }
  }

  private func follow() async throws {
    let form = try await session.viewer.form(for: session.document)
    let annotations = try await session.viewer.annotations(for: session.document)
    // Unlike the form's events, this also reports an added box and an undone delete.
    let changes = annotations.drafts.overlayChanges
    try await load(form)
    for await _ in changes { try await load(form) }
  }

  private func load(_ form: FormCapability) async throws {
    let boxes = try await form.fields().flatMap { field in
      field.widgets.map { (field.name, $0.page, $0.annotationRef) }
    }
    pages = try await session.viewer.pages(of: session.document).enumerated().compactMap { index, info in
      let here = boxes.compactMap { name, page, widget in
        page == info.page ? widget.map { Box(name: name, widget: $0) } : nil
      }
      return here.isEmpty ? nil : (index + 1, here)
    }
  }

  private func show(_ box: Box) async throws {
    // Fields select in design mode only.
    if session.form?.mode != .design { await session.tools?.activate(.formEdit) }
    let annotations = try await session.viewer.annotations(for: session.document)
    try await annotations.selection.select([box.widget])
    let form = try await session.viewer.form(for: session.document)
    if let anchor = try await form.widgetAnchor(box.widget) {
      let stage = try await session.viewer.stage(for: session.document)
      try await stage.reveal(anchor.page, options: StageRevealOptions(rect: anchor.bounds))
    }
  }
}
// snippet.end
