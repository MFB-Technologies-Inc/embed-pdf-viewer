// Let the buyer fill the buyer's fields and nobody else's.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Form.pdf"))
// snippet.show
// Once, by whoever prepares the form: give the field to a group.
let author = try PDFViewer(ViewerConfigBuilder().interaction().annotation().form(FormConfig()))
try await author.start()
let template = try await author.open(data)
let form = try await author.form(for: template)
try await form.refresh()
let fields = try await form.fields()
if let field = fields.first {
  try await form.assign([field.fieldRef], to: .group(groupId: "buyer"))
}
let prepared = try await author.save(template)
try await author.destroy()

// For each person who fills it in.
let buyer = try PDFViewer(
  ViewerConfigBuilder()
    .scope(["doc.open", "doc.render", "doc.download", "fields:fill:group=buyer"])
    .identity(SyncIdentity(userId: "sam", groupId: "buyer"))
    .interaction().annotation().form(FormConfig()))
try await buyer.start()
let copy = try await buyer.open(prepared)
let buyerForm = try await buyer.form(for: copy)
try await buyerForm.refresh()
for field in try await buyerForm.fields() {
  print("\(field.name): \(try await buyerForm.canFill(field.fieldRef))")
}
try await buyer.destroy()
