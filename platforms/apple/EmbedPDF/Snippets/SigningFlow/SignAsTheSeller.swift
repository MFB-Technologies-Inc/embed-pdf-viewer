import EmbedPDF
import Foundation

enum CheckError: Error { case unconfirmed }

// snippet.checker
func checkCopy(
  _ pdf: Data, roots: [Data], certificates: [String: Data], answers: [String: String]
) async throws {
  let viewer = try PDFViewer(
    ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
  do {
    viewer.setTrust(try TrustAnchors(der: roots, uses: [.signatures]))
    try await viewer.start()
    let document = try await viewer.open(pdf)
    guard document.status == .ready else { throw CheckError.unconfirmed }
    let form = try await viewer.form(for: document)
    let signing = try await viewer.signatures(for: document)
    try await checkSigners(signing, form, certificates, answers)
  } catch {
    try? await viewer.destroy()
    throw error
  }
  try await viewer.destroy()
}
// snippet.end

private func checkSigners(
  _ signing: SignatureCapability, _ form: FormCapability,
  _ expected: [String: Data], _ answers: [String: String]
) async throws {
  let names = Set(expected.keys)
  try await form.refresh()
  guard names == ["buyer.signature"] || names == ["buyer.signature", "seller.signature"],
    try await form.status() == .ready, try await form.fields().count == 8,
    let snapshot = try await signing.refresh(), snapshot.chainValid, snapshot.signatures.count == 2,
    try await signing.status() == .ready, try await signing.signatures().count == names.count,
    answers.count == names.count * 3 else { throw CheckError.unconfirmed }

  // snippet.verdict
  let verdicts = try await signing.validate()
  try Task.checkCancellation()
  guard verdicts.count == names.count, try await !signing.hasPendingVerdicts(),
    try await !signing.hasValidationFailed() else { throw CheckError.unconfirmed }
  for name in names {
    guard let certificate = expected[name], !certificate.isEmpty,
      let row = verdicts.first(where: { $0.signature.fieldName == name }),
      row.signature.kind == .signature, row.signature.signed, row.shownSummary == .valid,
      row.summary == .valid, row.persistedSummary == .valid, row.path?.first == certificate,
      !row.invalidationPredicted else { throw CheckError.unconfirmed }
    try await checkAnswers(form, row.signature, answers)
  }
  // snippet.end
}

private func checkAnswers(
  _ form: FormCapability, _ signature: SignatureInfo, _ answers: [String: String]
) async throws {
  let group = String(signature.fieldName.prefix(while: { $0 != "." }))
  let names = Set(["name", "city", "date"].map { "\(group).\($0)" })
  guard let lock = signature.fieldMdp, lock.action == .include, Set(lock.fields) == names
  else { throw CheckError.unconfirmed }
  if let own = signature.lock {
    guard own.action == .include, Set(own.fields) == names, own.permission == nil
    else { throw CheckError.unconfirmed }
  }
  for name in names {
    guard let field = try await form.field(.fqn(name: name)), field.groupId == group,
      field.readOnly, field.required == (name != "\(group).date"), !field.noExport,
      field.lockedBy?.signatureIndex == signature.index,
      case let .text(answer, _, _, _, false, _) = field.detail, !answer.isEmpty, answers[name] == answer
    else { throw CheckError.unconfirmed }
  }
}
