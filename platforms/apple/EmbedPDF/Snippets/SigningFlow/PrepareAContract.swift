import EmbedPDF
import Foundation

enum PreparationError: Error { case checkTemplate }

func prepareContract(_ data: Data) async throws -> Data {
  // What the sender may do, and nothing more: they can't sign.
  let sender = [
    "doc.open", "doc.render", "doc.annotate.read", "doc.download", "doc.forms.modify",
    "doc.annotate.modify",  // to move and restyle the boxes
    "fields:set-group:group=buyer", "fields:set-group:group=seller",
  ]
  let viewer = try PDFViewer(
    ViewerConfigBuilder().scope(sender).interaction().form(FormConfig()))
  let contract: Data
  do {
    contract = try await prepare(data, in: viewer)
  } catch {
    try? await viewer.destroy()
    throw error
  }
  try await viewer.destroy()
  return contract
}

private func prepare(_ data: Data, in viewer: PDFViewer) async throws -> Data {
  try await viewer.start()
  let document = try await viewer.open(data)
  guard document.status == .ready else { throw PreparationError.checkTemplate }
  let form = try await viewer.form(for: document)
  try await form.refresh()

  // Who the groups are. Your app shows these; the PDF keeps only the ids.
  try await form.setGroups([
    FormGroupInput(id: "buyer", label: "Dana Smith", color: "#1f6feb"),
    FormGroupInput(id: "seller", label: "Ada Lovelace", color: "#16a34a"),
  ])

  guard try await form.status() == .ready, try await form.canDesign(),
    try await form.fields().isEmpty, let page = try await viewer.pages(of: document).first?.page
  else { throw PreparationError.checkTemplate }
  var expected: [String: FormField] = [:]
  for (column, group) in ["buyer", "seller"].enumerated() {
    let x = 40 + Double(column) * 260
    func input(_ family: FormFieldFamily, _ name: String, y: Double, height: Double = 24)
      -> FormCreateFieldInput
    {
      FormCreateFieldInput(
        family: family, name: "\(group).\(name)", page: page,
        bounds: Rect(x: x, y: y, width: 200, height: height), groupId: group)
    }

    // snippet.fields
    let city = input(.text, "city", y: 528)
    var name = input(.text, "name", y: 560)
    name.purpose = "name"
    var day = input(.text, "date", y: 592)
    day.purpose = "date-signed"
    day.format = .date(pattern: "yyyy-mm-dd")
    var signature = input(.signature, "signature", y: 624, height: 60)
    signature.purpose = "signature"
    // snippet.end
    for draft in [name, city, signature, day] {
      try Task.checkCancellation()
      let field = try await form.create(draft)
      let date = draft.name == day.name
      let updated = try await form.update(
        field.fieldRef, FormFieldPatch(readOnly: date, required: !date))
      guard updated.groupId == group, updated.family == draft.family,
        updated.name == draft.name, updated.purpose == draft.purpose, updated.format == draft.format,
        updated.required == !date, updated.readOnly == date, updated.widgets.count == 1,
        let box = try await form.widgets(of: updated.fieldRef).first,
        box.page == page, box.bounds == draft.bounds else { throw PreparationError.checkTemplate }
      expected[updated.name] = updated
    }
  }
  try await form.refresh()
  let fields = try await form.fields()
  guard try await form.status() == .ready, fields.count == 8, expected.count == 8,
    fields.allSatisfy({ expected[$0.name] == $0 })
  else { throw PreparationError.checkTemplate }
  try Task.checkCancellation()
  return try await viewer.save(document)
}
