// Validate a signed PDF's signatures against your own trust anchors.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Signed.pdf"))
let rootCertificateDER = Data()
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))

// Without anchors a good signature reads as valid but untrusted. The root
// vouches for signatures only, and verdicts name it "Our root".
viewer.setTrust(try TrustAnchors(der: [rootCertificateDER], name: "Our root", uses: [.signatures]))
try await viewer.start()
let document = try await viewer.open(data)

let signatures = try await viewer.signatures(for: document)
for verdict in try await signatures.validate() {
  print(verdict.signature.fieldName, verdict.summary, verdict.trustedThrough as Any)
}
if let whole = try await signatures.documentVerdict() {
  print("document:", whole.summary)
}

try await viewer.destroy()
