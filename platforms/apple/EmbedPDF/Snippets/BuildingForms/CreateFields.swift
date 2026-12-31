// Create a text field, a dropdown, a radio group, a date and an image button.

// snippet.hide
import EmbedPDF
import Foundation

let arguments = Array(CommandLine.arguments.dropFirst())
let data = try Data(contentsOf: URL(fileURLWithPath: arguments.first ?? "Sample.pdf"))
let logo = try Data(contentsOf: URL(fileURLWithPath: arguments.dropFirst().first ?? "Logo.png"))
// snippet.show

// snippet.text
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().history().form(FormConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let form = try await viewer.form(for: document)
try await form.refresh()

enum ExampleError: Error {
  case missingPage, unexpectedDefault, unexpectedSettings
  case missingButton, rejectedValue, missingImage
}
guard let page = try await viewer.pages(of: document).first?.page else {
  throw ExampleError.missingPage
}
let name = try await form.create(
  FormCreateFieldInput(
    family: .text, name: "customer.name", page: page,
    bounds: Rect(x: 72, y: 72, width: 200, height: 24)))
guard name.widgets.count == 1, name.widgets.first?.page == page,
  name.widgets.first?.annotationRef != nil
else { throw ExampleError.unexpectedSettings }
// Set the remaining properties in a patch.
let customer = try await form.update(
  name.fieldRef,
  FormFieldPatch(required: true, alternateName: "Your name", maxLength: 60))
guard customer.required, customer.alternateName == "Your name",
  case .text(_, _, 60, _, _, _) = customer.detail
else { throw ExampleError.unexpectedSettings }
// snippet.end

// snippet.dropdown
let country = try await form.create(
  FormCreateFieldInput(
    family: .combobox, name: "country", page: page,
    bounds: Rect(x: 72, y: 108, width: 200, height: 24),
    options: [
      FormChoiceOptionInput(label: "Germany", value: "DE"),
      FormChoiceOptionInput(label: "France", value: "FR"),
    ]))
let updated = try await form.update(country.fieldRef, FormFieldPatch(defaultValue: "DE"))
guard case .combobox(_, "DE", _, _) = updated.detail else {
  throw ExampleError.unexpectedDefault
}
// snippet.end

// snippet.radio
let plan = try await form.create(
  FormCreateFieldInput(
    family: .radio, name: "plan", page: page,
    bounds: Rect(x: 72, y: 144, width: 18, height: 18), exportValue: "monthly"))
// Without a place of its own, the next button lands under the last one.
let added = try await form.addWidget(
  to: plan.fieldRef, FormWidgetPlacement(exportValue: "yearly"))
guard added.field.widgets.contains(where: {
  $0.toggle?.exportValue == "yearly"
}) else { throw ExampleError.missingButton }

let choice = try await form.setValue(
  .value(value: "yearly"), for: plan.fieldRef)
guard choice.status != .rejected,
  case .radio("yearly", _, _, _) = choice.field.detail
else { throw ExampleError.rejectedValue }
// snippet.end

// snippet.date
let delivery = try await form.create(
  FormCreateFieldInput(
    family: .text, name: "delivery", page: page,
    bounds: Rect(x: 72, y: 204, width: 120, height: 24),
    format: .date(pattern: "yyyy-mm-dd"), placeholder: "Delivery date"))
guard delivery.format == .date(pattern: "yyyy-mm-dd"), delivery.placeholder == "Delivery date"
else { throw ExampleError.unexpectedSettings }
// snippet.end

// snippet.image
let picture = try await form.create(
  FormCreateFieldInput(
    family: .pushbutton, name: "logo", page: page,
    bounds: Rect(x: 400, y: 72, width: 120, height: 90), takesImage: true, layout: .image))
let pictured = try await form.setFieldImage(picture.fieldRef, image: logo)
guard case .pushbutton(true, true) = pictured.detail else {
  throw ExampleError.missingImage
}
// snippet.end

for field in try await form.fields() { print(field.name, field.family, field.widgets.count) }

try await viewer.destroy()
