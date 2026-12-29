// Trust one company seal, and a timestamp authority for timestamps only.

import EmbedPDF
import Foundation

/// Every certificate is DER. `seals` are the company's own, the old one and its renewal, and `issuer` is
/// the public authority that issued them.
func trustOurSeal(
  _ seals: [Data], issuer: Data, timestampRoot: Data, in viewer: PDFViewer
) throws {
  viewer.setTrust(
    try trustedCertificates([
      SignatureTrustedCertificate(
        certificate: issuer, uses: [.signatures], signers: seals, name: "Acme seal"),
      SignatureTrustedCertificate(
        certificate: timestampRoot, uses: [.timestamps], name: "Timestamp authority"),
    ]))
}
