// Move a form's values, then its design, from one document to another.

// snippet.hide
import EmbedPDF
import Foundation

let arguments = Array(CommandLine.arguments.dropFirst())
let filledData = try Data(contentsOf: URL(fileURLWithPath: arguments.first ?? "Filled.pdf"))
let blankData = try Data(contentsOf: URL(fileURLWithPath: arguments.dropFirst().first ?? "Blank.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().history().form(FormConfig()))
try await viewer.start()
let filled = try await viewer.open(filledData)
let blank = try await viewer.open(blankData)
let source = try await viewer.form(for: filled)
try await source.refresh()
let target = try await viewer.form(for: blank)
try await target.refresh()
let customer = try await source.fields().first { $0.family == .text }
guard let customer else { fatalError("the form has no text field") }
// snippet.show

// snippet.design
let bundle = try await source.export([customer.fieldRef])  // or `export()` for the whole form
let imported = try await target.import(
  bundle, optionsJSON: #"{"pages": "by-position", "attribution": "stamp"}"#)
print(imported.fields.map(\.name))
print("left out:", imported.droppedJson)
// snippet.end

// snippet.values
_ = try await source.setValue(.value(value: "Ada Lovelace"), for: customer.fieldRef)
let json = try await source.exportValues()
print(json)  // {"billing.name":"Ada Lovelace", …}

let result = try await target.importValues(json)
for skip in result.skipped { print(skip.name, skip.reason) }
for failure in result.failed { print(failure.name ?? "?", failure.error.message) }
// snippet.end

// snippet.boxes
/// The form's values, with the checked box of a checkbox field that has several, such as "Yes" and "No".
func values(of form: FormCapability) async throws -> String {
  let json = try await form.exportValues()
  var values = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any] ?? [:]
  for field in try await form.fields() where field.family == .checkbox && field.widgets.count > 1 {
    if let box = field.widgets.compactMap(\.toggle).first(where: \.checked) {
      values[field.name] = box.exportValue
    }
  }
  return String(decoding: try JSONSerialization.data(withJSONObject: values), as: UTF8.self)
}

_ = try await target.importValues(try await values(of: source))
// snippet.end

// snippet.reset
let changed = try await target.reset([.fqn(name: customer.name)])
print(changed.map(\.name))
// snippet.end

try await viewer.destroy()
