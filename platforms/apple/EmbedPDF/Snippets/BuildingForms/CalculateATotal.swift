// Create two number fields and a total that a calculate script keeps up to date.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().form(FormConfig())
    .actions(
      .forCurrentTimeZone(
        javascript: ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory()))))
try await viewer.start()
let document = try await viewer.open(data)
let form = try await viewer.form(for: document)
try await form.refresh()

enum CalculationError: Error {
  case missingPage, scriptsUnavailable, editableTotal
  case refusedInput, unexpectedTotal
}

guard try await form.canWriteScripts() else {
  throw CalculationError.scriptsUnavailable
}
guard let page = try await viewer.pages(of: document).first?.page else {
  throw CalculationError.missingPage
}
for (row, name) in ["goods", "shipping"].enumerated() {
  _ = try await form.create(
    FormCreateFieldInput(
      family: .text, name: name, page: page,
      bounds: Rect(x: 72, y: 72 + Double(row) * 36, width: 120, height: 24)))
}

let script = "event.value = Number(this.getField('goods').value) + Number(this.getField('shipping').value);"
let totalField = try await form.create(
  draftJSON: """
    {"kind": "text", "name": "total", "readOnly": true,
     "actions": {"calculate": {"type": "javascript", "script": "\(script)"}},
     "widgets": [{"page": {"kind": "objectNumber", "objectNumber": \(page.pageObjectNumber)},
                  "rect": {"x": 72, "y": 144, "width": 120, "height": 24}}]}
    """)
guard totalField.readOnly else { throw CalculationError.editableTotal }

for (name, value) in [("goods", "40"), ("shipping", "2.5")] {
  let result = try await form.setValue(
    .value(value: value), for: .fqn(name: name))
  guard result.status != .rejected,
    case .text(value, _, _, _, _, _) = result.field.detail
  else {
    throw CalculationError.refusedInput
  }
}

guard case let .value(total)? = try await form.value(of: totalField.fieldRef),
  let total, Double(total) == 42.5
else { throw CalculationError.unexpectedTotal }
print(total)

try await viewer.destroy()
