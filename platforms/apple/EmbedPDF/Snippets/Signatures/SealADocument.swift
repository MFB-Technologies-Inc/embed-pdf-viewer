// Seal a whole document with your organization's key, without a field of its own.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let key = try KeychainSigner(
  privateKey: KeychainSigner.privateKey(pkcs8PEM: String(contentsOfFile: "Key.pem", encoding: .utf8)),
  certificates: [KeychainSigner.certificate(pem: String(contentsOfFile: "Certificate.pem", encoding: .utf8))])
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
try await viewer.start()
let document = try await viewer.open(data)
// snippet.show
let signatures = try await viewer.signatures(for: document)
let seal = try await signatures.sign(
  SignatureSignInput(signer: SignatureSignerInput(reason: "Issued")), with: key)
print("Sealed in", seal.signature.fieldName)
let sealed = try await viewer.save(document)
// snippet.hide
print(sealed.count)
try await viewer.destroy()
