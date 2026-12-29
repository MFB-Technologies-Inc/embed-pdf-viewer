// A signing screen: the contract, a count of what is left, a button to the next field, and Finish.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

struct SigningScreen: View {
  let contract: URL
  let signer: any SignatureSigner
  @State private var model = PDFReaderModel(features: [.search, .selection, .forms]) {
    $0.scope([
      "doc.open", "doc.render", "doc.forms.read", "doc.download",
      "fields:fill:group=buyer", "fields:sign:group=buyer",
    ])
    .identity(SyncIdentity(userId: "u_381", displayName: "Dana Smith"))
    .signature(SignatureConfig(mode: .finish))
  }
  @State private var isFinishing = false

  var body: some View {
    VStack {
      PDFReaderView(model: model)
        // Nobody should change an answer while it's being signed.
        .disabled(isFinishing)
      if case .ready(let session) = model.phase {
        SigningBar(session: session, signer: signer, isFinishing: $isFinishing)
      }
    }
    .task { await model.open(contract) }
  }
}

struct SigningBar: View {
  let session: PDFReaderModel.Session
  let signer: any SignatureSigner
  @Binding var isFinishing: Bool
  @State private var progress: FormValidationResult?
  @State private var canFinish = false
  @State private var isAsking = false
  @State private var message: String?
  /// The answers the form refused, by field name, each until its field takes another one.
  @State private var refused: [String: String] = [:]
  /// Whether a write ever failed. The model's `error` forgets it when a later write lands.
  @State private var writeFailed = false

  var body: some View {
    HStack {
      if let progress {
        Text("\(progress.required.count - progress.missing.count) of \(progress.required.count)")
        Button("Next") { Task { await goToNext() } }
          .disabled(progress.missing.isEmpty)
      }
      if canFinish {
        Button("Finish") { Task { await askToFinish() } }
          .disabled(isFinishing)
      }
      if let message { Text(message) }
    }
    .confirmationDialog("Sign this contract?", isPresented: $isAsking, titleVisibility: .visible) {
      Button("I agree, sign it") { Task { await finish() } }
    } message: {
      // Signing can't be undone. What didn't land is gone from a box whose page has scrolled away, and
      // nothing else says so.
      if !refused.isEmpty || writeFailed {
        Text(
          ((refused.isEmpty ? [] : ["The contract doesn't have these answers:"]) + refused.values.sorted()
            + (writeFailed ? ["Something couldn't be saved earlier. Check your answers."] : []))
            .joined(separator: "\n"))
      }
    }
    .onChange(of: session.form?.error) { if session.form?.error != nil { writeFailed = true } }
    .task(id: session.document.id) { await follow() }
    .task(id: session.document.id) { await followAnswers() }
  }

  private func follow() async {
    let viewer = session.viewer
    guard let form = try? await viewer.form(for: session.document),
      let signatures = try? await viewer.signatures(for: session.document)
    else { return }
    let revisions = viewer.observeStateRevisions()
    try? await form.refresh()
    _ = try? await signatures.refresh()
    _ = try? await form.prefill()
    progress = try? await form.validate()
    canFinish = (try? await signatures.canFinish()) ?? false
    for await _ in revisions {
      let latest = try? await form.validate()
      if latest != progress { progress = latest }
      canFinish = (try? await signatures.canFinish()) ?? false
    }
  }

  private func followAnswers() async {
    guard let form = try? await session.viewer.form(for: session.document) else { return }
    for await event in form.events {
      switch event {
      case let .validationRejected(field, messages):
        // With JavaScript on, `messages` isn't a reason to show: use only a text of your own.
        let reason = messages.first ?? "That value doesn't fit."
        refused[field.name] = "“\(field.alternateName ?? field.name)”: \(reason)"
        message = refused[field.name]
      case let .valueChanged(field, _): refused[field.name] = nil
      default: break
      }
    }
  }

  private func askToFinish() async {
    // Text in an open editor first, so the question can name what the form refuses.
    await session.form?.commitDrafts()
    message = nil
    isAsking = true
  }

  private func goToNext() async {
    guard let layer = session.form else { return }
    message = nil
    // Text in an open editor isn't in the form yet, so its field would still count as missing.
    await layer.commitDrafts()
    do {
      let form = try await session.viewer.form(for: session.document)
      if let field = try await form.validate().missing.first { await go(to: field) }
    } catch {
      message = error.localizedDescription
    }
  }

  private func go(to field: FormField) async {
    let viewer = session.viewer
    do {
      if field.family == .text {
        _ = try await viewer.form(for: session.document).focus(field.fieldRef)
        return
      }
      // Only a text box takes the cursor, so bring any other field into view.
      let widgets = try await viewer.form(for: session.document).widgets(of: field.fieldRef)
      if let widget = widgets.first {
        try await viewer.stage(for: session.document)
          .reveal(widget.page, options: StageRevealOptions(rect: widget.bounds))
      }
      if field.family == .signature {
        // The same `.targetChanged` a tap on the box sends: show your signature pad.
        try await viewer.signatures(for: session.document).setTarget(field.fieldRef)
      }
    } catch {
      message = error.localizedDescription
    }
  }

  private func finish() async {
    guard let form = session.form else { return }
    isFinishing = true
    defer { isFinishing = false }
    do {
      // Through the form model, so text still in an open editor is part of what is signed. It refuses
      // while a box holds text that didn't land. The signer has seen that and agreed, so then sign
      // what the contract does hold.
      let agreedWithout = !refused.isEmpty || writeFailed
      let result =
        agreedWithout
        ? try await session.viewer.signatures(for: session.document).finish(with: signer)
        : try await form.finish(with: signer)
      switch result {
      case .signed:
        message = "Signed. Save the document to keep it."
      case .incomplete(let missing, let invalid):
        message = "\(missing.count) missing, \(invalid.count) to correct"
        if let field = missing.first ?? invalid.first?.field { await go(to: field) }
      }
    } catch PDFError.Code.operationCancelled {
      message = "Not signed"
    } catch {
      message = error.localizedDescription
    }
  }
}
