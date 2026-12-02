// Fill the first writable text field and save the result.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().form(FormConfig()))
try await viewer.start()
let document = try await viewer.open(data)

let form = try await viewer.form(for: document)
try await form.refresh()

let fields = try await form.fields()
for field in fields {
  print(field.name, field.readOnly ? "(read-only)" : "")
}

if let field = fields.first(where: { !$0.readOnly && $0.family == .text }) {
  // The result holds the field and its widgets as they read after the write.
  let updated = try await form.setValue(.value(value: "Jane Appleseed"), for: field.fieldRef)
  print(updated.field.name)
}

let filled = try await viewer.save(document)
print("\(filled.count) bytes")

try await viewer.destroy()
