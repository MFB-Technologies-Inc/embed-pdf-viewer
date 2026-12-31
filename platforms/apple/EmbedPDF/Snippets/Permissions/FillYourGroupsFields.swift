// Give one field to the buyer and check who may fill it.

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
enum AssignmentCheck: Error { case unconfirmed }
guard try await form.status() == .ready,
  let field = try await form.fields().first(where: { $0.family != .signature }),
  try await form.canAssign(.group(groupId: "buyer")) else { throw AssignmentCheck.unconfirmed }
let assigned = try await form.assign([field.fieldRef], to: .group(groupId: "buyer"))
guard assigned.count == 1, assigned.first?.fieldRef == field.fieldRef,
  assigned.first?.groupId == "buyer" else { throw AssignmentCheck.unconfirmed }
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
guard try await buyerForm.status() == .ready,
  let savedField = try await buyerForm.field(field.fieldRef), savedField.groupId == "buyer"
else { throw AssignmentCheck.unconfirmed }
for row in try await buyerForm.fields() where row.family != .signature {
  let permitted = try await buyerForm.canFill(row.fieldRef)
  print("\(row.name): fill permission \(permitted)")
}
try await buyer.destroy()
