// Use a field from this open document's signature snapshot.
import EmbedPDF
import Foundation

func signField(
  _ field: FormFieldRef, markBytes: Data, with signer: any SignatureSigner,
  in document: DocumentInfo, viewer: PDFViewer
) async throws -> SignatureCompletion {
  let signatures = try await viewer.signatures(for: document)
  let form = try await viewer.form(for: document)
  try await form.refresh()
  guard try await form.status() == .ready else {
    throw PDFError(.notReady, detail: "Check the form before signing.")
  }
  guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
    try await signatures.status() == .ready,
    snapshot.signatures.contains(where: { $0.field == field && !$0.signed })
  else { throw PDFError(.notReady, detail: "Check the selected signature field.") }

  guard try await viewer.canDownload(document), try await signatures.canSign(field) else {
    throw PDFError(.permissionDenied, detail: "Check signing and download access.")
  }
  try Task.checkCancellation()
  let result = try await signatures.sign(
    SignatureSignInput(
      field: field, mark: .source(bytes: markBytes),
      signer: SignatureSignerInput(reason: "Approved", location: "Amsterdam")),
    with: signer)
  guard result.signature.signed, result.signature.field == field else {
    throw PDFError(.operationFailed, detail: "Refresh and check the signing result.")
  }
  return result
}

// Retry this step separately if the save or write fails. Use a new destination.
func storeSignedCopy(_ document: DocumentInfo, viewer: PDFViewer, at destination: URL) async throws {
  let bytes = try await viewer.save(document)
  try bytes.write(to: destination, options: .withoutOverwriting)
}
