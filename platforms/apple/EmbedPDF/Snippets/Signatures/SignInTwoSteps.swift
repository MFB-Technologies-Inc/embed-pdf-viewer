// Prepare a signature, have a service sign the digest, and seal the document with what it returns.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Unsigned.pdf"))
// snippet.show

/// Your signing service: a digest goes out, a detached CMS signature comes back.
protocol SigningService: Sendable {
  func sign(digest: Data, algorithm: String) async throws -> Data
}

func sign(
  _ field: FormFieldRef, in signatures: SignatureCapability, with service: some SigningService
) async throws -> SignatureCompletion {
  let prepared = try await signatures.prepareSignature(
    SignaturePrepareInput(
      field: field,
      signer: SignatureSignerInput(name: "Ada Lovelace", reason: "Approved"),
      // Room for the largest signature your service returns.
      contentsSizeBytes: 16384))
  do {
    // The document takes no change until you complete or cancel, however long this takes.
    let cms = try await service.sign(digest: prepared.digest, algorithm: prepared.algorithm)
    return try await signatures.completeSignature(prepared.signingId, cms: cms)
  } catch {
    // In a task of its own, since a cancelled one can't cancel the signing either, and the document
    // would stay read-only.
    try? await Task { try await signatures.cancelPending() }.value
    throw error
  }
}
// snippet.hide

struct Offline: SigningService {
  func sign(digest: Data, algorithm: String) async throws -> Data {
    print("asked to sign \(digest.count) bytes of \(algorithm)")
    throw URLError(.notConnectedToInternet)
  }
}

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let signatures = try await viewer.signatures(for: document)
_ = try await signatures.refresh()
if let field = try await signatures.unsignedFields().first?.field {
  do { _ = try await sign(field, in: signatures, with: Offline()) } catch { print("not signed") }
  print("pending:", try await signatures.pending() as Any)
}
try await viewer.destroy()
