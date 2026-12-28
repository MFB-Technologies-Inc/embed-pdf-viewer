// Read a form, write a value into each kind of field, then clear and check them.

// snippet.hide
import EmbedPDF
import Foundation

// A PDF whose form has the fields named below.
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Form.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().form(FormConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let form = try await viewer.form(for: document)
try await form.refresh()
// snippet.show

// snippet.read
for field in try await form.fields() {
  switch field.detail {
  case let .text(value, _, _, _, _, _): print(field.name, "text:", value)
  case .checkbox:
    // A field can have several boxes, such as "Yes" and "No".
    let chosen = field.widgets.compactMap(\.toggle).filter(\.checked).map(\.exportValue)
    print(field.name, "checked:", chosen)
  case let .radio(value, _, _, _): print(field.name, "chosen:", value)  // "Off" for none
  case let .combobox(value, _, _, options): print(field.name, value, "of", options.map(\.value))
  case let .listbox(selected, _, options): print(field.name, selected, "of", options.map(\.value))
  case let .signature(signed): print(field.name, "signed:", signed)
  case .pushbutton, .unknown: print(field.name, "holds no value")
  }
}
// snippet.end

// snippet.write
let result = try await form.setValue(
  .value(value: "Ada Lovelace"), for: .fqn(name: "billing.name"))
switch result.status {
case .applied: print("written")
case .unchanged: print("it already had this value")
case .rejected: print("the field's own rule refused it, and the old value stands")
}

let batch = try await form.setValues([
  FormValueEntry(fieldRef: .fqn(name: "subscribe"), value: .checked(checked: false)),
  FormValueEntry(fieldRef: .fqn(name: "country"), value: .value(value: "DE")),
  FormValueEntry(fieldRef: .fqn(name: "languages"), value: .selectedValues(values: ["en", "fr"])),
])
for failure in batch.failed { print(failure.error.code, failure.error.message) }
// snippet.end

// snippet.clear
_ = try await form.setValue(.value(value: nil), for: .fqn(name: "country"))
_ = try await form.setValue(.selectedValues(values: []), for: .fqn(name: "languages"))
// snippet.end

// snippet.validate
let check = try await form.validate()
print("\(check.required.count - check.missing.count) of \(check.required.count) filled in")

let values = try await form.validateValues()
for invalid in values.invalid { print(invalid.field.name, invalid.message ?? "isn't valid") }
// snippet.end

try await viewer.destroy()
