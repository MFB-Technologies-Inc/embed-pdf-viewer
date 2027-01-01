import EmbedPDF
import Foundation

// snippet.store
func storeSignedCopy(_ document: DocumentInfo, viewer: PDFViewer, at destination: URL) async throws {
  let bytes = try await viewer.save(document)
  try bytes.write(to: destination, options: .withoutOverwriting)
}
// snippet.end

// snippet.startInvoice
@MainActor
func approve(
  data: Data, markBytes: Data, signer: any SignatureSigner,
  rootDER: Data, expectedLeafDER: Data, destination: URL,
  keepOpen: (PDFViewer, DocumentInfo) -> Void,
  keepResult: (SignatureCompletion) -> Void
) async throws {
  let viewer = try PDFViewer(
    ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
  viewer.setTrust(try TrustAnchors(der: [rootDER], uses: [.signatures]))
  try await viewer.start()
  let document = try await viewer.open(data)
  keepOpen(viewer, document)
// snippet.end

  // snippet.readInvoice
  func read(_ file: DocumentInfo) async throws -> (SignatureInfo, FormField) {
    let form = try await viewer.form(for: file)
    let signatures = try await viewer.signatures(for: file)
    try await form.refresh()
    guard try await form.status() == .ready,
      let total = try await form.field(.fqn(name: "total")),
      case .text("125.00", _, _, _, _, _) = total.detail,
      let snapshot = try await signatures.refresh(), snapshot.chainValid,
      try await signatures.status() == .ready, snapshot.signatures.count == 1,
      let box = snapshot.signatures.first, box.fieldName == "approval"
    else { throw PDFError(.notReady, detail: "Check the invoice and its fields.") }
    return (box, total)
  }
  // snippet.end

  // snippet.signInvoice
  let (box, _) = try await read(document)
  let signatures = try await viewer.signatures(for: document)
  guard !box.signed, box.lock == nil, (box.seedValue?.mdp ?? 0) == 0,
    try await viewer.canDownload(document), try await signatures.canSign(box.field)
  else { throw PDFError(.notReady, detail: "Check the field, locks and access.") }

  try Task.checkCancellation()
  let result = try await signatures.sign(
    SignatureSignInput(field: box.field, mark: .source(bytes: markBytes),
      lock: SignatureFieldLock(action: .include, fields: ["total"])),
    with: signer)
  keepResult(result)
  // snippet.end

  // snippet.saveInvoice
  if let info = result.validationInfo { print(info.added, info.documentTimestamp != nil) }
  if result.validationInfoError != nil { print("Check the validation information.") }
  guard result.status == .completed, result.signature.signed,
    result.signature.field == box.field
  else { throw PDFError(.operationFailed, detail: "Inspect the open invoice.") }

  try await storeSignedCopy(document, viewer: viewer, at: destination)
  // snippet.end

  // snippet.checkInvoice
  let copy = try await viewer.open(Data(contentsOf: destination))
  let (signed, total) = try await read(copy)
  let checks = try await viewer.signatures(for: copy)
  let rows = try await checks.validate()
  guard signed.signed, signed.kind == .signature, signed.field == box.field,
    total.lockedBy?.signatureIndex == signed.index,
    rows.count == 1, let row = rows.first, row.signature.field == signed.field,
    row.summary == .valid, row.persistedSummary == .valid,
    !row.invalidationPredicted, row.path?.first == expectedLeafDER,
    result.validationInfoError == nil
  else { throw PDFError(.operationFailed, detail: "Hold the copy for review.") }
}
  // snippet.end
