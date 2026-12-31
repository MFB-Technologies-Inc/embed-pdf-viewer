// Keep the prepared result with its document until completion or cancellation.
import EmbedPDF
import Foundation

protocol SigningService: Sendable {
  func sign(digest: Data, algorithm: String) async throws -> Data
}

func prepare(_ field: FormFieldRef, in signatures: SignatureCapability) async throws -> SignaturePrepared {
  try Task.checkCancellation()
  return try await signatures.prepareSignature(
    SignaturePrepareInput(
      field: field, signer: SignatureSignerInput(reason: "Approved"),
      contentsSizeBytes: 16384))
}

// Call after reviewing the read-only document. Retain the CMS for a possible retry.
func requestCMS(_ prepared: SignaturePrepared, from service: some SigningService) async throws -> Data {
  try Task.checkCancellation()
  return try await service.sign(digest: prepared.digest, algorithm: prepared.algorithm)
}

func complete(_ prepared: SignaturePrepared, cms: Data, in signatures: SignatureCapability)
  async throws -> SignatureCompletion
{
  guard try await signatures.pending()?.signingId == prepared.signingId else {
    throw PDFError(.conflict, detail: "Check which signing is pending.")
  }
  try Task.checkCancellation()
  return try await signatures.completeSignature(prepared.signingId, cms: cms)
}
