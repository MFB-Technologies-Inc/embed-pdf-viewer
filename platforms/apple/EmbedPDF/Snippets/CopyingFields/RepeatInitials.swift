import EmbedPDF

enum InitialsBatch {
  case checkRequest
  case review(FormRepeatResult)
  case made([FormField])
}

func repeatInitials(_ initials: FormField, on pages: [PageRef], in form: FormCapability)
  async throws -> InitialsBatch
{
  try await form.refresh()
  guard try await form.status() == .ready,
    let current = try await form.field(initials.fieldRef), current.fieldsJson == initials.fieldsJson,
    case .pushbutton(_, true) = current.detail, current.widgets.count == 1,
    let home = current.widgets.first?.page, !pages.contains(home),
    (1...2_000).contains(pages.count), Set(pages).count == pages.count,
    try await form.canRepeat(current.fieldRef)
  else { return .checkRequest }

  try Task.checkCancellation()
  let result = try await form.repeat(
    current.fieldRef, options: FormRepeatOptions(pages: .pages(pages: pages), repeatAs: .fields))
  guard result.droppedJson == "[]", result.fields.count == pages.count,
    result.widgets.count == pages.count,
    Set(result.widgets).count == pages.count, Set(result.fields.map(\.fieldRef)).count == pages.count
  else { return .review(result) }
  for (index, copy) in result.fields.enumerated() {
    guard copy.fieldRef != current.fieldRef, case .pushbutton(false, true) = copy.detail,
      copy.assignment == current.assignment, copy.required == current.required,
      copy.widgets.count == 1, copy.widgets.first?.page == pages[index],
      copy.widgets.first?.annotationRef == result.widgets[index]
    else { return .review(result) }
  }
  return .made(result.fields)
}
