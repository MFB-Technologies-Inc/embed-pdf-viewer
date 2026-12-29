// Place one signer's fields on a contract, for two signers.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

// What the sender may do, and nothing more: they can't sign.
let sender = [
  "doc.open", "doc.render", "doc.download", "doc.forms.modify",
  "doc.annotate.modify",  // to move and restyle the boxes
  "fields:set-group:group=buyer", "fields:set-group:group=seller",
]
let viewer = try PDFViewer(
  ViewerConfigBuilder().scope(sender).interaction().form(FormConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let form = try await viewer.form(for: document)
try await form.refresh()

// Who the groups are. Your app shows these; the PDF keeps only the ids.
try await form.setGroups([
  FormGroupInput(id: "buyer", label: "Dana Smith", color: "#1f6feb"),
  FormGroupInput(id: "seller", label: "Ada Lovelace", color: "#16a34a"),
])

if let page = try await viewer.pages(of: document).first?.page {
  for (column, group) in ["buyer", "seller"].enumerated() {
    let x = 40 + Double(column) * 260
    func input(_ family: FormFieldFamily, _ name: String, y: Double, height: Double = 24)
      -> FormCreateFieldInput
    {
      FormCreateFieldInput(
        family: family, name: "\(group).\(name)", page: page,
        bounds: Rect(x: x, y: y, width: 200, height: height), groupId: group)
    }

    var name = input(.text, "name", y: 560)
    name.purpose = "name"
    var day = input(.text, "date", y: 592)
    day.purpose = "date-signed"
    day.format = .date(pattern: "yyyy-mm-dd")
    var signature = input(.signature, "signature", y: 624, height: 60)
    signature.purpose = "signature"

    // Everything but the day of signing has to be filled in before the signer can finish.
    for required in [name, input(.text, "city", y: 528), signature] {
      let field = try await form.create(required)
      try await form.update(field.fieldRef, FormFieldPatch(required: true))
    }
    _ = try await form.create(day)
  }
}

for field in try await form.fields() where field.groupId != nil {
  print(field.name, field.assignment, field.required ? "required" : "")
}
let contract = try await viewer.save(document)
print("\(contract.count) bytes")
// snippet.hide
if CommandLine.arguments.count > 1 {
  try contract.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
}
// snippet.show

try await viewer.destroy()
