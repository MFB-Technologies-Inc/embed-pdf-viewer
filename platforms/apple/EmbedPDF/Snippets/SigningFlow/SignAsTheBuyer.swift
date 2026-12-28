// Open a contract as its buyer, fill in and sign the buyer's fields, and nothing else.

// snippet.hide
import EmbedPDF
import Foundation

let contract = try Data(contentsOf: URL(fileURLWithPath: "Contract.pdf"))
let markBytes = try Data(contentsOf: URL(fileURLWithPath: "Mark.pdf"))
let privateKey = try KeychainSigner.privateKey(
  pkcs8PEM: String(contentsOfFile: "Key.pem", encoding: .utf8))
let certificates = [
  try KeychainSigner.certificate(pem: String(contentsOfFile: "Certificate.pem", encoding: .utf8))
]
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder()
    .scope([
      "doc.open", "doc.render", "doc.forms.read", "doc.download",
      "fields:fill:group=buyer", "fields:sign:group=buyer",
    ])
    .identity(SyncIdentity(userId: "u_381", displayName: "Dana Smith"))
    .interaction().form(FormConfig()).signature(SignatureConfig(mode: .finish)))
viewer.setSigner(try KeychainSigner(privateKey: privateKey, certificates: certificates))
try await viewer.start()
let document = try await viewer.open(contract)
let form = try await viewer.form(for: document)
let signatures = try await viewer.signatures(for: document)
try await form.refresh()
_ = try await signatures.refresh()

// Writes the name and today's date into the buyer's own empty fields.
try await form.prefill()
print("left:", try await form.validate().missing.map(\.name))

_ = try await form.setValue(.value(value: "Delft"), for: .fqn(name: "buyer.city"))
do {
  _ = try await form.setValue(.value(value: "x"), for: .fqn(name: "seller.city"))
} catch PDFError.Code.permissionDenied {
  print("the seller's fields aren't the buyer's to fill in")
}

// Draws the mark in. Nothing is sealed until `finish`.
_ = try await signatures.place(
  .source(bytes: markBytes), at: .field(field: .fqn(name: "buyer.signature")))

switch try await signatures.finish() {
case .incomplete(let missing, let invalid):
  print("missing:", missing.map(\.name), "invalid:", invalid.map(\.field.name))
case .signed(_, let result):
  print("signed", result.signature.fieldName)
  let signed = try await viewer.save(document)
  print("\(signed.count) bytes for the seller")
}
print("more to sign:", try await signatures.canFinish())

try await viewer.destroy()
