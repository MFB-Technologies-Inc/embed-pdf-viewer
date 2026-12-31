// Create a price field that shows a currency, and a button that clears the form.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

// snippet.price
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().form(FormConfig())
    .actions(
      .forCurrentTimeZone(
        javascript: ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory()))))
try await viewer.start()
let document = try await viewer.open(data)
let form = try await viewer.form(for: document)
try await form.refresh()
guard let page = try await viewer.pages(of: document).first?.page else {
  throw PDFError(.notFound, detail: "The document has no pages.")
}

// Two decimals, commas between the thousands, a minus sign, and `$` in front.
let price = try await form.create(
  draftJSON: """
    {"kind": "text", "name": "price",
     "actions": {"format": {"type": "javascript", "script": "AFNumber_Format(2, 0, 0, 0, '$', true);"}},
     "widgets": [{"page": {"kind": "objectNumber", "objectNumber": \(page.pageObjectNumber)},
                  "rect": {"x": 72, "y": 72, "width": 120, "height": 24}, "textAlign": "right"}]}
    """)
// The page shows $1,234.50. The value stays 1234.5.
let result = try await form.setValue(.value(value: "1234.5"), for: price.fieldRef)
guard result.status != .rejected,
  case .text("1234.5", _, _, _, _, _) = result.field.detail
else {
  throw PDFError(.invalidInput, detail: "The form refused the price.")
}
// snippet.end

// snippet.button
_ = try await form.create(
  draftJSON: """
    {"kind": "pushbutton", "name": "clear",
     "widgets": [{"page": {"kind": "objectNumber", "objectNumber": \(page.pageObjectNumber)},
                  "rect": {"x": 72, "y": 108, "width": 120, "height": 28},
                  "caption": "Clear the form", "fontSize": 11, "fontColor": "#1f2a44",
                  "color": "#6b7280", "interiorColor": "#e5e7eb",
                  "actions": {"activate": {"type": "reset-form", "fields": null, "exclude": false}}}]}
    """)
// snippet.end

for field in try await form.fields() { print(field.name, field.detail) }
// snippet.hide
if CommandLine.arguments.count > 2 {
  try await viewer.save(document).write(to: URL(fileURLWithPath: CommandLine.arguments[2]))
}
// snippet.show

try await viewer.destroy()
