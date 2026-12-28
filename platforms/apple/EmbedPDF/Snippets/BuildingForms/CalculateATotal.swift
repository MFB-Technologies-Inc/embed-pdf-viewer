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

let page = try await viewer.pages(of: document)[0].page
for (row, name) in ["goods", "shipping"].enumerated() {
  _ = try await form.create(
    FormCreateFieldInput(
      family: .text, name: name, page: page,
      bounds: Rect(x: 72, y: 72 + Double(row) * 36, width: 120, height: 24)))
}

if try await form.canWriteScripts() {
  let script = "event.value = Number(this.getField('goods').value) + Number(this.getField('shipping').value);"
  _ = try await form.create(
    draftJSON: """
      {"kind": "text", "name": "total", "readOnly": true,
       "actions": {"calculate": {"type": "javascript", "script": "\(script)"}},
       "widgets": [{"page": {"kind": "objectNumber", "objectNumber": \(page.pageObjectNumber)},
                    "rect": {"x": 72, "y": 144, "width": 120, "height": 24}}]}
      """)
}

_ = try await form.setValue(.value(value: "40"), for: .fqn(name: "goods"))
_ = try await form.setValue(.value(value: "2.5"), for: .fqn(name: "shipping"))
if case let .value(total)? = try await form.value(of: .fqn(name: "total")) {
  print("total:", total ?? "none")  // 42.5
}

try await viewer.destroy()
