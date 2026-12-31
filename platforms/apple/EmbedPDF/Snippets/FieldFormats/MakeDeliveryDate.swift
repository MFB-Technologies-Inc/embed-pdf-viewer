import EmbedPDF

enum DeliveryError: Error { case checkField }

func makeDeliveryDate(on page: PageRef, in form: FormCapability) async throws -> FormField {
  let format = FormFieldFormat.date(pattern: "dd/mm/yyyy")
  try await form.refresh()
  guard try await form.status() == .ready, let snapshot = try await form.snapshot(),
    !snapshot.fields.contains(where: { $0.name == "delivery" })
  else { throw DeliveryError.checkField }

  try Task.checkCancellation()
  let field = try await form.create(
    FormCreateFieldInput(
      family: .text, name: "delivery", page: page,
      bounds: Rect(x: 72, y: 204, width: 120, height: 24),
      format: format, placeholder: "05/03/2026"))
  guard field.family == .text, field.name == "delivery",
    field.format == format, field.placeholder == "05/03/2026", field.widgets.count == 1,
    field.widgets.first?.page == page, field.widgets.first?.annotationRef != nil
  else { throw DeliveryError.checkField }
  return field
}
