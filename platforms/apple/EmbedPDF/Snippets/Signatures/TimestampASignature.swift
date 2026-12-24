// Sign with a timestamp, and store what a reader needs to check the signature years from now.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Unsigned.pdf"))
let rootCertificateDER = try TrustAnchors(
  pem: [String(contentsOfFile: "Root.pem", encoding: .utf8)]
).certificates[0]
let timestampRootPEM = try String(contentsOfFile: "TimestampRoot.pem", encoding: .utf8)
let privateKey = try KeychainSigner.privateKey(
  pkcs8PEM: String(contentsOfFile: "Key.pem", encoding: .utf8))
let certificates = [
  try KeychainSigner.certificate(pem: String(contentsOfFile: "Certificate.pem", encoding: .utf8))
]
// snippet.show

let configuration = SignatureConfig(
  timestampAuthority: SignatureTimestampAuthority(
    url: "https://tsa.example.com/",
    headers: [SignatureTransportHeader(name: "x-api-key", value: "your key")],
    retries: 2),
  revocation: SignatureRevocationRoute(url: "https://app.example.com/api/revocation"),
  documentTimestamp: true)

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(configuration))
viewer.setSigner(try KeychainSigner(privateKey: privateKey, certificates: certificates))
// The stored answers are for the certificates between the signer and one you trust. The authority
// needs a root here too: a timestamp from one you don't trust fails the signing.
viewer.setTrust(
  combineTrust([
    try TrustAnchors(der: [rootCertificateDER]).port(),
    try TrustAnchors(pem: [timestampRootPEM], uses: [.timestamps]).port(),
  ]))
// Without a transport, nothing goes out and the signing fails.
viewer.setSignatureTransport(URLSessionSignatureTransport())
try await viewer.start()
let document = try await viewer.open(data)

let signatures = try await viewer.signatures(for: document)
_ = try await signatures.refresh()

if let field = try await signatures.unsignedFields().first?.field {
  do {
    let result = try await signatures.sign(SignatureSignInput(field: field))
    // Signed and timestamped by now. The rest can be added later with `addValidationInfo(_:)`.
    switch (result.validationInfo, result.validationInfoError) {
    case (let info?, nil):
      print("stored \(info.added.ocspResponses) OCSP responses and \(info.added.crls) CRLs")
    case (.some, let failure?):
      print("answers stored, but the document timestamp failed:", failure.detail)
    case (nil, let failure?):
      print("answers not stored yet:", failure.detail)
    case (nil, nil):
      print("answers not stored: this person may not add them")
    }
  } catch {
    // Nothing was signed: a signature you asked a timestamp for is never made without one.
    print("not signed:", error)
  }
}

try await viewer.destroy()
