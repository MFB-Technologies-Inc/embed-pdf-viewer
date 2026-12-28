// Fill in the fields the app already knows the answer to.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().form(FormConfig())
    .identity(SyncIdentity(userId: "user-17", displayName: "Ada Lovelace")))
try await viewer.start()
let document = try await viewer.open(data)
let form = try await viewer.form(for: document)
try await form.refresh()
// snippet.hide
let page = try await viewer.pages(of: document)[0].page
for (row, purpose) in ["name", "date-signed", "email", "company-number"].enumerated() {
  _ = try await form.create(
    FormCreateFieldInput(
      family: .text, name: "signer.\(purpose)", page: page,
      bounds: Rect(x: 72, y: 72 + Double(row) * 36, width: 160, height: 24), purpose: purpose))
}
// snippet.show

let prefilled = try await form.prefill()  // names and signing dates
print(prefilled.applied.count, "filled in")

// Everything else the app knows, by purpose, into the boxes still empty.
let known = ["email": "ada@example.com", "company-number": "12345678"]
let entries = try await form.fields().compactMap { field -> FormValueEntry? in
  guard case let .text(value, _, _, _, _, _) = field.detail, value.isEmpty,
    let purpose = field.purpose, let answer = known[purpose]
  else { return nil }
  return FormValueEntry(fieldRef: field.fieldRef, value: .value(value: answer))
}
let batch = try await form.setValues(entries)
print(batch.applied.count, "more")

try await viewer.destroy()
