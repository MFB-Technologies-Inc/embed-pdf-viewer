// Restyle a field's box, copy it, and show an initials field on every page.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().history().form(FormConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let form = try await viewer.form(for: document)
try await form.refresh()
guard let page = try await viewer.pages(of: document).first?.page else {
  throw PDFError(.notFound, detail: "The document has no pages.")
}
let field = try await form.create(
  FormCreateFieldInput(
    family: .text, name: "reference", page: page,
    bounds: Rect(x: 72, y: 72, width: 200, height: 24)))
// snippet.show

// snippet.restyle
guard let widget = field.widgets.first?.annotationRef else {
  throw PDFError(.notFound, detail: "The field has no box on the page.")
}
let restyled = try await form.updateWidget(
  widget,
  """
  {"rect": {"x": 72, "y": 72, "width": 240, "height": 28},
   "color": "#1f6feb", "interiorColor": "#f6f8fa", "strokeWidth": 1,
   "fontFamily": "courier", "fontSize": 11, "textAlign": "right"}
  """)
guard restyled.bounds == Rect(x: 72, y: 72, width: 240, height: 28) else {
  throw PDFError(.operationFailed, detail: "Check the box's size and position.")
}
let updatedStyle = restyled.fieldsJson
print("Style available:", !updatedStyle.isEmpty)
// snippet.end

// snippet.repeat
let initials = try await form.create(
  FormCreateFieldInput(
    family: .pushbutton, name: "initials", page: page,
    bounds: Rect(x: 480, y: 740, width: 72, height: 36),
    purpose: "initials", takesImage: true, layout: .image))
guard try await form.canRepeat(initials.fieldRef) else {
  throw PDFError(.invalidInput, detail: "These initials can't be repeated.")
}
let destinations = try await viewer.pages(of: document).count - 1
let copies = try await form.repeat(
  initials.fieldRef, options: FormRepeatOptions(pages: .all))
print("Fields made:", copies.fields.count)
print("Boxes made:", copies.widgets.count)
guard copies.droppedJson == "[]", copies.fields.count == destinations,
  copies.widgets.count == destinations
else { throw PDFError(.operationFailed, detail: "Check the repeats. Left out: \(copies.droppedJson)") }
// snippet.end

// snippet.duplicate
let copy = try await form.duplicate(
  [field.fieldRef], options: FormDuplicateOptions(offset: Point(x: 0, y: 36)))
print("Fields made:", copy.fields.count)
print("Boxes made:", copy.widgets.count)
guard copy.droppedJson == "[]", copy.fields.count == 1, copy.widgets.count == 1 else {
  throw PDFError(.operationFailed, detail: "Check the copy. Left out: \(copy.droppedJson)")
}
// snippet.end

try await viewer.destroy()
