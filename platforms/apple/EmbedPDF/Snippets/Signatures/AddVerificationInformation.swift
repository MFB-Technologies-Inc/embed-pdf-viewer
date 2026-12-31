import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct VerificationInformation: View {
  let session: PDFReaderModel.Session
  let field: FormFieldRef
  let current: SignatureVerdict?
  let canAdd: Bool

  var body: some View {
    EvidenceAction(session: session, field: field, current: current, canAdd: canAdd)
      .id(field).id(session.document.id).id(ObjectIdentifier(session.viewer))
  }
}

private struct EvidenceAction: View {
  let session: PDFReaderModel.Session
  let field: FormFieldRef
  let current: SignatureVerdict?
  let canAdd: Bool
  @State private var adding = false
  @State private var message = ""

  var body: some View {
    VStack {
      if let current, current.signature.field == field {
        if !current.longTerm.missing.isEmpty {
          Text("Missing evidence: \(current.longTerm.missing.map { String(describing: $0.reason) }.formatted())")
        }
        if canAdd, !current.longTerm.enabled, current.longTerm.provenAt != nil {
          Button("Add verification information") {
            guard !adding else { return }
            adding = true
          }.disabled(adding)
        }
      } else { Text("Evidence status unknown") }
      Text(message)
    }
    .task(id: adding) { [adding] in
      guard adding else { return }
      defer { self.adding = false }
      do {
        let signatures = try await session.viewer.signatures(for: session.document)
        guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
          try await signatures.status() == .ready,
          snapshot.signatures.contains(where: { $0.field == field && $0.signed })
        else { message = "Check the signed field."; return }
        let before = try await signatures.validate(field)
        guard !before.longTerm.enabled, before.longTerm.provenAt != nil,
          try await session.viewer.canDownload(session.document),
          try await signatures.canAddValidationInfo(), try await !signatures.isBusy()
        else { message = "Check coverage, access and settings."; return }
        try Task.checkCancellation()
        do {
          let info = try await signatures.addValidationInfo(field)
          let n = info.added
          message = "New certificates: \(n.certificates), OCSP replies: \(n.ocspResponses), lists: \(n.crls). "
          message += info.documentTimestamp == nil ? "No new timestamp." : "New document timestamp."
          message += " Save any changes."
        } catch {
          message = "Check for stored evidence before retrying. \(error)"
        }
        guard !Task.isCancelled else { return }
        do {
          let check = try await signatures.validate(field).longTerm
          message += " Enabled: \(check.enabled). Missing: \(check.missing.count)."
          if let time = check.documentTimestampedAt { message += " Covered at \(time)." }
        } catch { message += " Recheck failed: \(error)" }
      } catch { message = "Can't check the signature. \(error)" }
    }
    .onDisappear { adding = false }
  }
}
