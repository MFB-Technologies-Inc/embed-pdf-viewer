import EmbedPDF

enum QuestionCopy {
  case checkSource
  case made(FormField)
  case review(FormDuplicateResult)
}

func copyBelow(
  _ question: FormField, on info: PageInfo, in form: FormCapability
) async throws -> QuestionCopy {
  try await form.refresh()
  guard try await form.status() == .ready,
    let current = try await form.field(question.fieldRef), current.fieldsJson == question.fieldsJson,
    current.family == .text, current.widgets.count == 1,
    let original = current.widgets.first?.annotationRef, let page = current.widgets.first?.page,
    info.page == page, let source = try await form.widget(original), source.page == page
  else { return .checkSource }

  // snippet.place
  let shown = info.geometry.toDisplay(source.bounds)
  let target = info.geometry.toPage(
    Rect(x: shown.x, y: shown.y + 36, width: shown.width, height: shown.height))
  let offset = Point(x: target.x - source.bounds.x, y: target.y - source.bounds.y)
  try Task.checkCancellation()
  let result = try await form.duplicate(
    [question.fieldRef], options: FormDuplicateOptions(offset: offset))
  guard result.droppedJson == "[]", result.fields.count == 1,
    let copy = result.fields.first, copy.fieldRef != question.fieldRef,
    copy.family == question.family, copy.assignment == question.assignment,
    copy.required == question.required, case .text("", _, _, _, _, _) = copy.detail,
    result.widgets.count == 1, let box = result.widgets.first, box != original,
    copy.widgets.first?.page == page,
    copy.widgets.count == 1, copy.widgets.first?.annotationRef == box,
    let placed = try await form.widget(box), placed.page == page,
    abs(placed.bounds.x - target.x) <= 0.01,
    abs(placed.bounds.y - target.y) <= 0.01,
    abs(placed.bounds.width - target.width) <= 0.01,
    abs(placed.bounds.height - target.height) <= 0.01
  else { return .review(result) }
  return .made(copy)
  // snippet.end
}
