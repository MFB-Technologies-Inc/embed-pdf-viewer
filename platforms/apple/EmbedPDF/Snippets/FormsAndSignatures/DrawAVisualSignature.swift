// Draw a picture of a signature into the field the user taps, with no certificate.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct VisualSignatureScreen: View {
  let data: Data
  // The mark to draw: the bytes of a PDF or an image.
  let mark: Data
  @State private var model = PDFReaderModel(
    features: [.all, .forms],
    configure: { $0.signature(SignatureConfig(mode: .visual)) })
  @State private var signatures: SignatureCapability?
  @State private var target: FormFieldRef?

  var body: some View {
    PDFReaderView(model: model)
      .confirmationDialog("Sign here?", isPresented: isAsking, presenting: target) { field in
        Button("Place Signature") { Task { await place(in: field) } }
      }
      .task { await model.open(data) }
      .task(id: session?.document.id) {
        signatures = nil
        guard let session else { return }
        signatures = try? await session.viewer.signatures(for: session.document)
        guard let signatures else { return }
        // A tap on a signature box makes it the target. Placing the mark clears it.
        for await event in signatures.events {
          guard case let .targetChanged(field) = event else { continue }
          if let field, await !isSignature(field, in: session) {
            // An image field: `place` would put the signature in as its picture.
            try? await signatures.setTarget(nil)
          } else {
            target = field
          }
        }
      }
  }

  private func isSignature(
    _ field: FormFieldRef, in session: PDFReaderModel.Session
  ) async -> Bool {
    let form = try? await session.viewer.form(for: session.document)
    return (try? await form?.field(field))?.family == .signature
  }

  private func place(in field: FormFieldRef) async {
    guard let signatures else { return }
    do {
      // `.filled` in `.visual` mode: the mark is drawn, and nothing is sealed.
      _ = try await signatures.place(.source(bytes: mark), at: .field(field: field))
    } catch {
      print("The mark wasn't placed: \(error)")
    }
  }

  private var isAsking: Binding<Bool> {
    Binding {
      target != nil
    } set: { isPresented in
      guard !isPresented else { return }
      target = nil
      // The engine keeps its target, and a tap on the same box again would report nothing.
      Task { try? await signatures?.setTarget(nil) }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
