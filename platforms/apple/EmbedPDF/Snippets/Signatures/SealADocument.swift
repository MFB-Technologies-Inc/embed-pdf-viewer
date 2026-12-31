// Use the open viewer after checking download access and the document's locks.
import EmbedPDF

func sealDocument(in signatures: SignatureCapability, with key: any SignatureSigner)
  async throws -> SignatureCompletion
{
  try Task.checkCancellation()
  let seal = try await signatures.sign(
    SignatureSignInput(signer: SignatureSignerInput(reason: "Issued")), with: key)
  guard seal.signature.signed else {
    throw PDFError(.operationFailed, detail: "Check the seal before retrying.")
  }
  return seal
}
