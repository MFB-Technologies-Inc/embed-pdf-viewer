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

  var body: some View {
    VStack {
      PDFReaderView(model: model)
      if case .ready(let session) = model.phase {
        SigningBar(session: session, signer: signer)
      }
    }
    .task { await model.open(contract) }
  }
}

struct SigningBar: View {
  let session: PDFReaderModel.Session
  let signer: any SignatureSigner
  @State private var progress: FormValidationResult?
  @State private var canFinish = false
  @State private var isAsking = false
  @State private var isFinishing = false
  @State private var message: String?
  /// Why an answer was refused, by field name, until another one lands or the signer has been told.
  @State private var refused: [String: String] = [:]
  /// The failed write the signer has been told about.
  @State private var toldError: PDFError?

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
    }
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
        refused[field.name] = messages.first ?? "That value doesn't fit."
      case let .valueChanged(field, _): refused[field.name] = nil
      default: break
      }
    }
  }

  /// Signing can't be undone, so an answer that didn't get into the form is mentioned first, once.
  /// One refused on a page that has scrolled away is gone from its box, and nothing else says so.
  private func askToFinish() async {
    guard let layer = session.form else { return }
    await layer.commitDrafts()
    if let (name, reason) = refused.first {
      refused = [:]
      message = "“\(name)” is without your answer: \(reason)"
    } else if let error = layer.error, error != toldError {
      toldError = error
      message = "An answer wasn't saved. Look through the form before you sign."
    } else {
      message = nil
      isAsking = true
    }
  }

  private func goToNext() async {
    guard let layer = session.form else { return }
    // Text in an open editor isn't in the form yet, so its field would still count as missing.
    await layer.commitDrafts()
    do {
      let form = try await session.viewer.form(for: session.document)
      // Text that didn't land goes back into its box.
      let boxes = session.pages.flatMap { layer.items(on: $0.page) }
      if let box = boxes.first(where: { layer.draft(for: $0) != nil }) {
        message = "Please check “\(box.label)”"
        _ = try await form.focus(box.fieldRef)
        return
      }
      message = nil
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
      // Through the form model, so text still in an open editor is part of what is signed.
      switch try await form.finish(with: signer) {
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
