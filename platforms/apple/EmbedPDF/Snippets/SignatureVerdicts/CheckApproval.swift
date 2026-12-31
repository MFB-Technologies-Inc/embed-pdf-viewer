import EmbedPDF
import Foundation

func approvalLabel(
  viewer: PDFViewer, document: DocumentInfo, expectedCertificate: Data
) async throws -> String {
  try Task.checkCancellation()
  let signatures = try await viewer.signatures(for: document)
  guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
    try await signatures.status() == .ready
  else { return "Approval unknown" }

  let matches = snapshot.signatures.filter { $0.fieldName == "approval" }
  guard matches.count == 1, let approval = matches.first,
    approval.signed, approval.kind == .signature,
    !approval.catalogCertification, approval.docMdp == nil
  else { return "Approval unknown" }

  let request = SignatureValidateRequest(validationTime: .now)
  let verdict = try await signatures.validate(approval.field, request)
  guard try await signatures.status() == .ready,
    try await !signatures.hasValidationFailed(),
    try await !signatures.hasPendingVerdicts(),
    try await signatures.verdict(approval.field) == verdict,
    verdict.signature == approval
  else { return "Approval unknown" }

  try Task.checkCancellation()
  if verdict.invalidationPredicted { return "Saving would invalidate the approval" }
  if verdict.shownSummary == .invalid { return "Invalid approval" }
  if verdict.revocation == .revoked { return "Certificate revoked" }
  guard verdict.summary == .valid, verdict.persistedSummary == .valid,
    verdict.modifications.verdict == .unchanged, verdict.modifications.laterRevisions == nil,
    verdict.trustGaps.isEmpty, verdict.revocation == .good, verdict.revocationAnswered,
    let certificate = verdict.path?.first
  else { return "Approval unknown" }

  return certificate == expectedCertificate
    ? "Approval matches the expected certificate"
    : "Different approval certificate"
}
