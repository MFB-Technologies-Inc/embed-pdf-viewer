// Trust that comes from your own server, asked for each signature that is checked.

import EmbedPDF
import Foundation

final class DirectoryTrust: SignatureTrustProvider {
  // Every root your server vouches for, as DER. Fetch once and keep the answer.
  private let roots: @Sendable () async throws -> [Data]

  init(roots: @escaping @Sendable () async throws -> [Data]) { self.roots = roots }

  // Runs on the viewer's thread: return at once, and answer later.
  func trustAnchors(request: SignatureTrustRequest, completion: SignatureTrustCompletion) {
    let roots = roots
    Task {
      do {
        let anchors = try await roots().map { root in
          SignatureTrustAnchor(
            certificate: root,
            uses: [.signatures, .certification],
            source: .app(name: "Company directory"))
        }
        completion.finish(answer: SignatureTrustAnswer(anchors: anchors))
      } catch {
        // The check goes on without this source, and the verdict lists it in `trustGaps`.
        completion.fail(detail: "\(error)")
      }
    }
  }
}
