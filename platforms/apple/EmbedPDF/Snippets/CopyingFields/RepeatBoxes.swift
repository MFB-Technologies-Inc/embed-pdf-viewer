import EmbedPDF

enum BoxRepeat {
  case checkSource
  case review(FormRepeatResult)
  case shared(original: AnnotationRef, added: AnnotationRef)
}

func shareText(_ field: FormField, on page: PageRef, in form: FormCapability) async throws -> BoxRepeat {
  try await form.refresh()
  guard try await form.status() == .ready,
    let current = try await form.field(field.fieldRef), current.fieldsJson == field.fieldsJson,
    current.family == .text, current.widgets.count == 1,
    let home = current.widgets.first?.page, home != page,
    let old = current.widgets.first?.annotationRef, try await form.widget(old)?.page == home,
    try await form.canRepeat(current.fieldRef)
  else { return .checkSource }

  // snippet.boxes
  try Task.checkCancellation()
  let result = try await form.repeat(
    current.fieldRef, options: FormRepeatOptions(pages: .pages(pages: [page]), repeatAs: .boxes))
  guard result.droppedJson == "[]", result.fields.count == 1,
    let updated = result.fields.first, updated.fieldRef == current.fieldRef,
    updated.detail == current.detail, updated.widgets.count == 2,
    let original = updated.widgets.first(where: { $0.page == home })?.annotationRef,
    let added = updated.widgets.first(where: { $0.page == page })?.annotationRef,
    added != original, added != old,
    result.widgets == (original == old ? [added] : [original, added]),
    try await form.widget(original)?.page == home, try await form.widget(added)?.page == page
  else { return .review(result) }
  return .shared(original: original, added: added)
  // snippet.end
}
