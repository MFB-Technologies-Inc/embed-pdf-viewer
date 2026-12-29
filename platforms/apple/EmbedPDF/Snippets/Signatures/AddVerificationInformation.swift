// Offer to store what a signature needs to stay checkable, and say why when it can't be done.

import EmbedPDF
import SwiftUI

struct VerificationInformation: View {
  let signatures: SignatureCapability
  /// The signature's verdict, from the latest `.validated` event.
  let verdict: SignatureVerdict
  @State private var canAdd = false
  @State private var isAdding = false
  @State private var message: String?

  var body: some View {
    VStack(alignment: .leading) {
      if verdict.longTerm.enabled {
        Text("Can be checked for years")
      } else if canAdd, verdict.longTerm.provenAt != nil {
        Button("Add verification information") { Task { await add() } }
          .disabled(isAdding)
      }
      if let message { Text(message) }
    }
    .task { canAdd = (try? await signatures.canAddValidationInfo()) ?? false }
  }

  private func add() async {
    isAdding = true
    defer { isAdding = false }
    do {
      _ = try await signatures.addValidationInfo(verdict.signature.field)
      message = "Added. Save the document to keep it."
    } catch {
      // `detail` is English, for a log. What people can act on is in `missing`.
      print(error.detail)
      let missing = try? await signatures.validate(verdict.signature.field).longTerm.missing
      message = switch missing?.first?.reason {
      case .noAnswer: "The certificate's issuer didn't answer. Try again later."
      case .revoked: "A certificate was withdrawn."
      case .untrusted: "A certificate doesn't lead to one you trust."
      case .noTimestamp: "The signature has no timestamp you trust."
      case nil: "That didn't work: \(error.detail)"
      }
    }
  }
}
