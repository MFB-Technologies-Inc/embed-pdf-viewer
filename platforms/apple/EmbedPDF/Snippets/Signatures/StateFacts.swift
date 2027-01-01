// State facts in a signature with the key that signs it, and read them back.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Unsigned.pdf"))
let key = try KeychainSigner(
  privateKey: KeychainSigner.privateKey(pkcs8PEM: String(contentsOfFile: "Key.pem", encoding: .utf8)),
  certificates: [KeychainSigner.certificate(pem: String(contentsOfFile: "Certificate.pem", encoding: .utf8))])
// snippet.show
/// Your own kind of fact. Make the number once, from a UUID, and use it from then on.
let department = "2.25.329800735698586629295641978511506172918"

func sign(_ field: FormFieldRef, in signatures: SignatureCapability, with key: any SignatureSigner)
  async throws -> SignatureCompletion
{
  try await signatures.sign(
    SignatureSignInput(field: field), with: key,
    claims: SignatureClaims([
      .emailAddress("ada@example.com"),
      .text("Finance", oid: department),
    ]))
}

/// What to show beside a signature. These are the signer's own words, and nobody verified them.
func statedFacts(in verdict: SignatureVerdict) -> [String] {
  if verdict.claimedAttributesProblem != nil { return ["The signer's facts can't be read"] }
  return verdict.claimedAttributes.compactMap { fact in
    guard let text = fact.text else { return nil }
    switch fact.oid {
    case SignatureClaimedAttribute.emailAddressOID: return "The signer states the email address \(text)"
    case department: return "The signer states the department \(text)"
    default: return nil
    }
  }
}
// snippet.hide

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let signatures = try await viewer.signatures(for: document)
_ = try await signatures.refresh()
if let field = try await signatures.unsignedFields().first?.field {
  _ = try await sign(field, in: signatures, with: key)
  for verdict in try await signatures.validate() { print(verdict.summary, statedFacts(in: verdict).count) }
}
try await viewer.destroy()
