import EmbedPDF

enum DeliveryWrite {
  case checkField
  case rejected
  case review(FormField)
  case stored(FormField)
}

func writeDeliveryDate(_ draft: String, to delivery: FormField, in form: FormCapability)
  async throws -> DeliveryWrite
{
  try await form.refresh()
  guard try await form.status() == .ready,
    let current = try await form.field(delivery.fieldRef), current.fieldsJson == delivery.fieldsJson,
    current.format == .date(pattern: "dd/mm/yyyy"), current.family == .text,
    !current.readOnly, try await form.canFill(current.fieldRef)
  else { return .checkField }

  // snippet.write
  try Task.checkCancellation()
  let result = try await form.setValue(.value(value: draft), for: current.fieldRef)
  switch result.status {
  case .rejected: return .rejected
  case .applied, .unchanged:
    guard result.field.fieldRef == current.fieldRef,
      case let .text(value, _, _, _, _, _) = result.field.detail,
      value == draft, result.field.format == current.format
    else { return .review(result.field) }
    return .stored(result.field)
  }
  // snippet.end
}
