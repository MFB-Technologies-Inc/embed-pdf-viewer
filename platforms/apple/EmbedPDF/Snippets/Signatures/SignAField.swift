// Sign the first empty signature field with a key and its certificates, and save the signed file.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Unsigned.pdf"))
let markBytes = try Data(contentsOf: URL(fileURLWithPath: "Mark.pdf"))
let privateKey = try KeychainSigner.privateKey(
  pkcs8PEM: String(contentsOfFile: "Key.pem", encoding: .utf8))
let certificates = [
  try KeychainSigner.certificate(pem: String(contentsOfFile: "Certificate.pem", encoding: .utf8))
]
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
viewer.setSigner(try KeychainSigner(privateKey: privateKey, certificates: certificates))
try await viewer.start()
let document = try await viewer.open(data)

let signatures = try await viewer.signatures(for: document)
_ = try await signatures.refresh()

if let field = try await signatures.unsignedFields().first?.field {
  let result = try await signatures.sign(
    SignatureSignInput(
      field: field,
      mark: .source(bytes: markBytes),
      signer: SignatureSignerInput(reason: "Approved", location: "Amsterdam")))
  print("signed", result.signature.fieldName, "as", result.signature.signer.name ?? "nobody")

  // The open document is now the signed file. Save it to keep the signature.
  let signed = try await viewer.save(document)
  print("\(signed.count) bytes")
}

try await viewer.destroy()
