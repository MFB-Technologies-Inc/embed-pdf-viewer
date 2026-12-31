import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AskingScreen: View {
  let session: PDFReaderModel.Session
  let signer: any SignatureSigner
  let keep: (SignatureCompletion) -> Void

  var body: some View {
    Question(session: session, signer: signer, keep: keep)
      .id(session.document.id).id(ObjectIdentifier(session.viewer))
  }
}

private struct Question: View {
  let session: PDFReaderModel.Session
  let signer: any SignatureSigner
  let keep: (SignatureCompletion) -> Void
  @State private var request: (field: FormFieldRef, mark: SignatureMark)?
  private enum Answer { case sign, draw, dismiss }
  @State private var answer: Answer?
  @State private var message = ""

  var body: some View {
    VStack {
      if let request, answer == nil {
        Text("Sign field \(String(describing: request.field))?")
        Button("Sign") { if answer == nil { answer = .sign } }
        Button("Draw only") { if answer == nil { answer = .draw } }
        Button("Dismiss") { if answer == nil { answer = .dismiss } }
      }
      Text(message)
    }
    .task {
      do {
        let signatures = try await session.viewer.signatures(for: session.document)
        for await event in signatures.events {
          guard !Task.isCancelled else { return }
          if case let .signRequested(field, mark) = event, request == nil, answer == nil {
            message = ""
            request = (field, mark)
          }
        }
      } catch { message = "Can't receive requests. \(error)" }
    }
    .task(id: answer) { [answer] in
      guard let answer, let (field, mark) = request else { return }
      request = nil
      defer { self.answer = nil }
      do {
        let signatures = try await session.viewer.signatures(for: session.document)
        if answer == .dismiss {
          if try await signatures.target() == field {
            try Task.checkCancellation()
            try await signatures.setTarget(nil)
          }
          return
        }
        guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
          try await signatures.status() == .ready, try await signatures.mode() == .ask,
          let box = try await signatures.signature(field), !box.signed,
          try await !signatures.isBusy()
        else { message = "Review the field again."; return }
        if answer == .sign {
          guard let form = session.form, try await signatures.canSign(field),
            try await session.viewer.canDownload(session.document)
          else { message = "Check form, signing and download access."; return }
          try Task.checkCancellation()
          let result = try await form.sign(SignatureSignInput(field: field, mark: mark), with: signer)
          keep(result)
          guard result.signature.signed, result.signature.field == box.field, result.status == .completed
          else { message = "Review the completion before saving."; return }
          message = "Signed. Save and check the copy."
          if let failure = result.validationInfoError { message += " Check evidence: \(failure.detail)" }
        } else {
          guard try await signatures.canFill(field) else { message = "Can't fill this field."; return }
          try Task.checkCancellation()
          try await signatures.fill(field, with: mark)
          message = "Review the mark before saving."
        }
      } catch { message = "Check the field before retrying. \(error)" }
    }
    .onDisappear { request = nil; answer = nil }
  }
}
