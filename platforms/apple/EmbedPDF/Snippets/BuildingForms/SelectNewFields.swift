// Select the fields and boxes your code makes, so people can drag them into place.

import EmbedPDF

// snippet.select
/// Selects each field as it's made, while the form is in design mode.
func selectNewFields(in form: FormCapability, _ annotations: AnnotationCapability) async {
  for await event in form.events {
    guard case let .fieldCreated(field, _) = event, let box = field.widgets.first?.annotationRef,
      (try? await form.isDesigning()) == true
    else { continue }
    try? await annotations.selection.select([box])
  }
}

/// One more box for a field, selected. A box added later sends no `.fieldCreated`.
func addBox(to field: FormFieldRef, _ form: FormCapability, _ annotations: AnnotationCapability) async throws {
  let added = try await form.addWidget(to: field, FormWidgetPlacement())
  if let box = added.field.widgets.last?.annotationRef { try await annotations.selection.select([box]) }
}
// snippet.end
