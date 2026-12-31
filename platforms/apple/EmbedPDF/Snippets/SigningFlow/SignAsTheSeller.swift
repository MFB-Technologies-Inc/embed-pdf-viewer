import EmbedPDF
import EmbedPDFModels
import Foundation

@MainActor
func sellerReader() -> PDFReaderModel {
  PDFReaderModel(features: [.forms]) {
    $0.scope([
      "doc.open", "doc.render", "doc.annotate.read", "doc.forms.read", "doc.download",
      "fields:fill:group=seller", "fields:sign:group=seller",
    ])
    .identity(SyncIdentity(userId: "u_412", displayName: "Ada Lovelace"))
    .signature(SignatureConfig(mode: .finish))
  }
}

// On a separate viewer with your trust anchors, open the returned bytes for checking.
enum CheckError: Error { case unconfirmed }

func checkSigners(
  _ signatures: SignatureCapability, expected: [String: Data]
) async throws {
  let names: Set<String> = ["buyer.signature", "seller.signature"]
  guard Set(expected.keys) == names, try await signatures.refresh() != nil,
    try await signatures.status() == .ready else { throw CheckError.unconfirmed }
  let verdicts = try await signatures.validate()
  try Task.checkCancellation()
  let approvals = verdicts.filter { $0.signature.kind == .signature }
  guard verdicts.allSatisfy({ $0.shownSummary == .valid }),
    approvals.count == names.count, try await !signatures.hasPendingVerdicts(),
    try await !signatures.hasValidationFailed() else { throw CheckError.unconfirmed }
  for name in names {
    guard let certificate = expected[name], !certificate.isEmpty,
      let verdict = approvals.first(where: { $0.signature.fieldName == name }),
      verdict.signature.signed, verdict.shownSummary == .valid, verdict.summary == .valid,
      verdict.persistedSummary == .valid, verdict.path?.first == certificate
    else { throw CheckError.unconfirmed }
  }
}
