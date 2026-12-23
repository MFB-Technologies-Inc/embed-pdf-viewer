// Certify a document so only form filling and signing may follow, and lock some of its fields.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Unsigned.pdf"))
let privateKey = try KeychainSigner.privateKey(
  pkcs8PEM: String(contentsOfFile: "Key.pem", encoding: .utf8))
let certificates = [
  try KeychainSigner.certificate(pem: String(contentsOfFile: "Certificate.pem", encoding: .utf8))
]
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig())
    .signature(SignatureConfig(allowCertify: true)))
viewer.setSigner(try KeychainSigner(privateKey: privateKey, certificates: certificates))
try await viewer.start()
let document = try await viewer.open(data)

let signatures = try await viewer.signatures(for: document)
_ = try await signatures.refresh()

if let field = try await signatures.unsignedFields().first?.field,
  try await signatures.canSign(field),
  try await signatures.canCertify(),
  // Only the first signature can certify.
  try await signatures.signatures().isEmpty
{
  let result = try await signatures.sign(
    SignatureSignInput(
      field: field,
      certify: 2,
      // "invoice" covers every field under it, such as "invoice.total".
      lock: SignatureFieldLock(action: .include, fields: ["invoice"])))
  print("level", result.protection.certification?.permission as Any)
  print("locks", result.protection.fieldLocks.map(\.spec.fields))
}

// The certification took this away from everyone.
print("may add fields:", try await viewer.allows(.formsModify, in: document))

try await viewer.destroy()
