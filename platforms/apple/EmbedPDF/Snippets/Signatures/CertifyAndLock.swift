// Configure SignatureConfig(allowCertify: true) and set the viewer's signer first.
import EmbedPDF

func certifyInvoice(_ field: FormFieldRef, in signatures: SignatureCapability)
  async throws -> SignatureCompletion
{
  guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
    try await signatures.status() == .ready,
    !snapshot.signatures.contains(where: { $0.signed }),
    snapshot.signatures.contains(where: { $0.field == field }),
    try await signatures.canSign(field), try await signatures.canCertify()
  else { throw PDFError(.notReady, detail: "Check the field and certification permissions.") }

  try Task.checkCancellation()
  let result = try await signatures.sign(
    SignatureSignInput(
      field: field, certify: 2,
      lock: SignatureFieldLock(action: .include, fields: ["invoice"])))
  return result
}
