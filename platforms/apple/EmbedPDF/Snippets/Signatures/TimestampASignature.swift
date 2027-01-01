// Create the viewer before opening the document.
import EmbedPDF
import Foundation

func timestampViewer(
  signer: any SignatureSigner, rootCertificateDER: Data, timestampRootPEM: String,
  transport: any SignatureTransport
) throws -> PDFViewer {
  let configuration = SignatureConfig(
    timestampAuthority: SignatureTimestampAuthority(
      url: "https://app.example.com/api/timestamp",
      retries: 2),
    revocation: SignatureRevocationRoute(url: "https://app.example.com/api/revocation"),
    documentTimestamp: true)

  let viewer = try PDFViewer(
    ViewerConfigBuilder().interaction().form(FormConfig()).signature(configuration))
  viewer.setSigner(signer)
  // The stored answers are for the certificates between the signer and one you trust. The authority
  // needs a root here too: a timestamp from one you don't trust fails the signing.
  viewer.setTrust(
    combineTrust([
      try TrustAnchors(der: [rootCertificateDER], uses: [.signatures]).port(),
      try TrustAnchors(pem: [timestampRootPEM], uses: [.timestamps]).port(),
    ]))
  // Accept only the two HTTPS endpoints above and refuse redirects.
  viewer.setSignatureTransport(transport)
  return viewer
}

func reportEvidence(_ result: SignatureCompletion) {
  guard result.signature.signed else {
    print("Check the signature field before continuing.")
    return
  }
  if let info = result.validationInfo {
    print("New certificates", info.added.certificates)
    print("New OCSP responses", info.added.ocspResponses, "new lists", info.added.crls)
    if info.documentTimestamp != nil {
      print("New document timestamp")
    } else {
      print("Check coverage. No new document timestamp reported.")
    }
  } else {
    print("No evidence counts reported. Check permissions and validate again.")
  }
  if result.validationInfoError != nil { print("Check the validation information.") }
}
