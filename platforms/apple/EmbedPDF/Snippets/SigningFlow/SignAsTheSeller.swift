// Open what the buyer signed as its seller, sign the seller's part, and check who signed.

// snippet.hide
import EmbedPDF
import Foundation

let signedByBuyer = try Data(contentsOf: URL(fileURLWithPath: "SignedByBuyer.pdf"))
let markBytes = try Data(contentsOf: URL(fileURLWithPath: "Mark.pdf"))
let sellerSigner = try KeychainSigner(
  privateKey: KeychainSigner.privateKey(pkcs8PEM: String(contentsOfFile: "Key.pem", encoding: .utf8)),
  certificates: [KeychainSigner.certificate(pem: String(contentsOfFile: "Certificate.pem", encoding: .utf8))])
let rootCertificateDER = try Data(contentsOf: URL(fileURLWithPath: "Root.der"))
let expected: [String: Data] = [:]
// snippet.show

// The seller's viewer: their own scope, identity and key.
let seller = try PDFViewer(
  ViewerConfigBuilder()
    .scope([
      "doc.open", "doc.render", "doc.forms.read", "doc.download",
      "fields:fill:group=seller", "fields:sign:group=seller",
    ])
    .identity(SyncIdentity(userId: "u_412", displayName: "Ada Lovelace"))
    .interaction().form(FormConfig()).signature(SignatureConfig(mode: .finish)))
seller.setSigner(sellerSigner)
try await seller.start()
let contract = try await seller.open(signedByBuyer)
let form = try await seller.form(for: contract)
let signing = try await seller.signatures(for: contract)
try await form.refresh()
_ = try await signing.refresh()

try await form.prefill()
_ = try await form.setValue(.value(value: "Utrecht"), for: .fqn(name: "seller.city"))
_ = try await signing.place(
  .source(bytes: markBytes), at: .field(field: .fqn(name: "seller.signature")))
guard case .signed = try await signing.finish() else { fatalError("Something is missing") }
let signedByBoth = try await seller.save(contract)
try await seller.destroy()

// The last check, where you decide whom to trust, on your side and not a signer's.
let checker = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
checker.setTrust(try TrustAnchors(der: [rootCertificateDER], uses: [.signatures]))
try await checker.start()
let final = try await checker.open(signedByBoth)
let verdicts = try await checker.signatures(for: final).validate()

// `expected` has the DER certificate you know for each signer, by the name of their field.
for name in ["buyer.signature", "seller.signature"] {
  let verdict = verdicts.first { $0.signature.fieldName == name }
  let isTheirs = expected[name].map { verdict?.path?.first == $0 } ?? false
  print(name, verdict?.shownSummary as Any, isTheirs ? "signed with their certificate" : "not confirmed as theirs")
}

try await checker.destroy()
