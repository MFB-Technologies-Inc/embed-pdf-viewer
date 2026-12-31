// Select the fields and boxes your code makes, so people can drag them into place.

import EmbedPDF
import EmbedPDFModels
import SwiftUI

// snippet.select
struct SelectCreatedBoxes: ViewModifier {
  let session: PDFReaderModel.Session
  @Binding var problem: String?

  func body(content: Content) -> some View {
    content.task(id: ObjectIdentifier(session.reader)) {
      do {
        let form = try await session.viewer.form(for: session.document)
        let annotations = try await session.viewer.annotations(for: session.document)
        try await selectNewFields(in: form, annotations)
      } catch {
        if !Task.isCancelled { problem = error.localizedDescription }
      }
    }
  }
}

/// Selects each field as it's made, while the form is in design mode.
func selectNewFields(in form: FormCapability, _ annotations: AnnotationCapability) async throws {
  for await event in form.events {
    guard case let .fieldCreated(field, _) = event, try await form.isDesigning() else { continue }
    try await selectBox(field.widgets.first?.annotationRef, in: annotations)
  }
}

/// One more box for a field, selected. A box added later sends no .fieldCreated.
func addBox(to field: FormFieldRef, _ form: FormCapability, _ annotations: AnnotationCapability) async throws {
  guard try await form.isDesigning() else {
    throw PDFError(.invalidInput, detail: "Enter design mode first.")
  }
  try Task.checkCancellation()
  let added = try await form.addWidget(to: field, FormWidgetPlacement())
  try await selectBox(added.field.widgets.last?.annotationRef, in: annotations)
}

private func selectBox(_ ref: AnnotationRef?, in annotations: AnnotationCapability) async throws {
  guard let ref else {
    throw PDFError(.notFound, detail: "Couldn't locate the new box.")
  }
  try Task.checkCancellation()
  try await annotations.selection.select([ref])
  guard try await annotations.selected().contains(where: { $0.annotationRef == ref }) else {
    throw PDFError(.operationFailed, detail: "The box was added but wasn't selected.")
  }
}
// snippet.end
