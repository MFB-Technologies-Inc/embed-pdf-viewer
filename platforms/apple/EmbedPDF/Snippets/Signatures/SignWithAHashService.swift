// A signer whose key stays in a service that signs a hash and returns the bare signature.

import CryptoKit
import EmbedPDF
import Foundation

final class HashServiceSigner: SignatureSigner {
  // DER, the signer's certificate first.
  private let certificates: [Data]
  private let signHash: @Sendable (Data) async throws -> Data

  init(certificates: [Data], signHash: @escaping @Sendable (Data) async throws -> Data) {
    self.certificates = certificates
    self.signHash = signHash
  }

  // These three run on the viewer's thread, so they answer from memory.
  func certificateChain() throws -> [Data] { certificates }
  func algorithm() -> SignatureKeyAlgorithm { .ecdsa }
  func digest() -> SignatureDigest { .sha256 }

  // `message` is the bytes to sign, not a hash of them.
  func sign(message: Data, completion: SignatureSignCompletion) {
    let signHash = signHash
    Task {
      do {
        let der = try await signHash(Data(SHA256.hash(data: message)))
        // Most services answer DER. The engine takes r and s side by side.
        let signature = try P256.Signing.ECDSASignature(derRepresentation: der)
        completion.finish(signature: signature.rawRepresentation)
      } catch {
        completion.fail(error)
      }
    }
  }
}
