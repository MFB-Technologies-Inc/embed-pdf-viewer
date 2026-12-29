// Ask in a dialog of your own before a mark placed in a signature field signs anything.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AskingScreen: View {
  let contract: URL
  let signer: any SignatureSigner
  @State private var model = PDFReaderModel(features: [.search, .selection, .forms]) {
    $0.signature(SignatureConfig(mode: .ask))
  }
  /// The field and the mark the person placed there.
  @State private var request: (field: FormFieldRef, mark: SignatureMark)?
  @State private var isAsking = false
  @State private var message: String?

  var body: some View {
    VStack {
      PDFReaderView(model: model)
      if let message { Text(message) }
    }
    .task { await model.open(contract) }
    .task(id: session?.document.id) { await follow() }
    .confirmationDialog("Sign this document?", isPresented: $isAsking, titleVisibility: .visible) {
      Button("Sign") { answer(signs: true) }
      Button("Only draw it in") { answer(signs: false) }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  private func follow() async {
    guard let session,
      let signatures = try? await session.viewer.signatures(for: session.document)
    else { return }
    for await event in signatures.events {
      guard case let .signRequested(field, mark) = event else { continue }
      request = (field, mark)
      isAsking = true
    }
  }

  private func answer(signs: Bool) {
    guard let session, let form = session.form, let (field, mark) = request else { return }
    Task {
      message = nil
      do {
        if signs {
          // Through the form model, so text still in an open editor is part of what is signed.
          _ = try await form.sign(SignatureSignInput(field: field, mark: mark), with: signer)
          message = "Signed. Save the document to keep it."
        } else {
          try await session.viewer.signatures(for: session.document).fill(field, with: mark)
        }
      } catch {
        message = error.localizedDescription
      }
    }
  }
}
