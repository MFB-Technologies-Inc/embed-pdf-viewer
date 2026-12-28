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
let page = try await viewer.pages(of: document)[0].page
let field = try await form.create(
  FormCreateFieldInput(
    family: .text, name: "reference", page: page,
    bounds: Rect(x: 72, y: 72, width: 200, height: 24)))
// snippet.show

// snippet.restyle
if let widget = field.widgets.first?.annotationRef {
  let restyled = try await form.updateWidget(
    widget,
    """
    {"rect": {"x": 72, "y": 72, "width": 240, "height": 28},
     "color": "#1f6feb", "interiorColor": "#f6f8fa", "strokeWidth": 1,
     "fontFamily": "courier", "fontSize": 11, "textAlign": "right"}
    """)
  print(restyled.bounds)
}
// snippet.end

// snippet.repeat
let initials = try await form.create(
  FormCreateFieldInput(
    family: .pushbutton, name: "initials", page: page,
    bounds: Rect(x: 480, y: 740, width: 72, height: 36),
    purpose: "initials", takesImage: true, layout: .image))
if try await form.canRepeat(initials.fieldRef) {
  let copies = try await form.repeat(initials.fieldRef, options: FormRepeatOptions(pages: .all))
  print(copies.fields.map(\.name))  // initials_2, initials_3, …
}
// snippet.end

// snippet.duplicate
let copy = try await form.duplicate(
  [field.fieldRef], options: FormDuplicateOptions(offset: Point(x: 0, y: 36)))
print(copy.fields.map(\.name))  // reference_2
// snippet.end

try await viewer.destroy()
