import EmbedPDF

enum QuestionCopy {
  case checkSource
  case made(FormField)
  case review(FormDuplicateResult)
}

func copyBelow(_ question: FormField, in form: FormCapability) async throws -> QuestionCopy {
  try await form.refresh()
  guard try await form.status() == .ready,
    let current = try await form.field(question.fieldRef), current.fieldsJson == question.fieldsJson,
    current.family == .text, current.widgets.count == 1,
    let original = current.widgets.first?.annotationRef, let page = current.widgets.first?.page
  else { return .checkSource }

  try Task.checkCancellation()
  let result = try await form.duplicate(
    [question.fieldRef], options: FormDuplicateOptions(offset: Point(x: 0, y: 36)))
  guard result.droppedJson == "[]", result.fields.count == 1,
    let copy = result.fields.first, copy.fieldRef != question.fieldRef,
    copy.family == question.family, copy.assignment == question.assignment,
    copy.required == question.required, case .text("", _, _, _, _, _) = copy.detail,
    result.widgets.count == 1, let box = result.widgets.first, box != original,
    copy.widgets.first?.page == page,
    copy.widgets.count == 1, copy.widgets.first?.annotationRef == box
  else { return .review(result) }
  return .made(copy)
}
