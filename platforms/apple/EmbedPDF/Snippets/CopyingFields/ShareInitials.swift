import EmbedPDF

enum InitialsProblem: Error { case checkSource, checkPlacement }

func shareInitials(_ initials: FormField, on page: PageRef, in form: FormCapability) async throws
  -> FormField
{
  try await form.refresh()
  guard try await form.status() == .ready,
    let current = try await form.field(initials.fieldRef), current.fieldsJson == initials.fieldsJson,
    case let .pushbutton(hasImage, true) = current.detail, current.widgets.count == 1,
    let home = current.widgets.first?.page, home != page
  else { throw InitialsProblem.checkSource }

  let bounds = Rect(x: 72, y: 680, width: 72, height: 36)
  try Task.checkCancellation()
  let added = try await form.addWidget(
    to: current.fieldRef, FormWidgetPlacement(page: page, bounds: bounds, layout: .image))
  guard added.field.fieldRef == current.fieldRef, added.field.widgets.count == 2,
    case let .pushbutton(stillHasImage, true) = added.field.detail, stillHasImage == hasImage,
    let ref = added.field.widgets.first(where: { $0.page == page })?.annotationRef,
    let box = try await form.widget(ref), try await form.status() == .ready,
    box.layout == .image, box.bounds == bounds
  else { throw InitialsProblem.checkPlacement }
  return added.field
}
