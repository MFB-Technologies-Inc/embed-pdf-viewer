import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// snippet.bar
@MainActor
struct SigningBar: View {
  let progress: FormValidationResult
  let canFinish: Bool
  let next: () -> Void
  let review: () -> Void

  var body: some View {
    HStack {
      Text("\(progress.required.count - progress.missing.count) of \(progress.required.count)")
      Button("Next", action: next).disabled(progress.missing.isEmpty)
      if canFinish { Button("Finish", action: review) }
    }
  }
}

enum NavigationProblem: Error { case checkForm }

@MainActor
func nextMissing(in session: PDFReaderModel.Session) async throws -> String {
  guard let layer = session.form else { throw NavigationProblem.checkForm }
  await layer.commitDrafts()
  guard layer.error == nil, layer.lastRejection == nil else { throw NavigationProblem.checkForm }
  let form = try await session.viewer.form(for: session.document)
  try await form.refresh()
  guard try await form.status() == .ready else { throw NavigationProblem.checkForm }
  guard let field = try await form.validate().missing.first else { return "Review your answers." }
  guard let box = try await form.widgets(of: field.fieldRef).first else { throw NavigationProblem.checkForm }
  try Task.checkCancellation()
  let stage = try await session.viewer.stage(for: session.document)
  try await stage.reveal(box.page, options: StageRevealOptions(rect: box.bounds))
  if field.family == .text, try await form.focus(field.fieldRef),
    try await form.focusedField()?.fieldRef == field.fieldRef { return field.name }
  return "Tap \(field.name)."
}
// snippet.end

// snippet.mark
enum MarkProblem: Error { case checkMark }

@MainActor
func placeMark(_ bytes: Data, for field: FormFieldRef, in session: PDFReaderModel.Session) async throws {
  let signing = try await session.viewer.signatures(for: session.document)
  let form = try await session.viewer.form(for: session.document)
  try await form.refresh()
  guard try await form.status() == .ready, let box = try await form.field(field),
    box.family == .signature, !box.readOnly, try await signing.refresh() != nil,
    try await signing.status() == .ready, let info = try await signing.signature(field),
    !info.signed, try await signing.canFill(field), try await signing.mode() == .finish,
    try await signing.target() == field else { throw MarkProblem.checkMark }
  try Task.checkCancellation()
  guard case let .filled(placed) = try await signing.place(
    .source(bytes: bytes), at: .field(field: field)), placed == field
  else { throw MarkProblem.checkMark }
}
// snippet.end

// snippet.finish
enum SigningProblem: Error { case checkForm, checkSignature }

struct Incomplete: Error {
  let missing: [FormField]
  let invalid: [FormInvalidValue]
}

@MainActor
func finishReviewedContract(
  in session: PDFReaderModel.Session, field: FormFieldRef, signer: any SignatureSigner,
  reviewed: FormSnapshot
) async throws -> SignatureCompletion {
  guard let layer = session.form else { throw SigningProblem.checkForm }
  await layer.commitDrafts()
  let form = try await session.viewer.form(for: session.document)
  let signing = try await session.viewer.signatures(for: session.document)
  try await form.refresh()
  guard try await form.status() == .ready, try await signing.refresh() != nil,
    try await signing.status() == .ready, try await signing.canFinish(),
    try await !signing.isBusy(), try await signing.pending() == nil,
    let info = try await signing.signature(field), !info.signed,
    try await signing.canSign(field), try await session.viewer.canDownload(session.document),
    let target = try await form.field(field), target.family == .signature, !target.readOnly,
    try await form.validateValues().valid, try await form.snapshot() == reviewed,
    layer.lastRejection == nil, layer.error == nil
  else { throw SigningProblem.checkForm }
  try Task.checkCancellation()
  let result = try await layer.finish(SignatureFinishOptions(field: field), with: signer)
  switch result {
  case let .incomplete(missing, invalid):
    throw Incomplete(missing: missing, invalid: invalid)
  case let .signed(actual, completion):
    guard actual == field, completion.signature.field == field, completion.signature.signed
    else { throw SigningProblem.checkSignature }
    return completion
  }
}

@MainActor
func saveSignedContract(
  _ completion: SignatureCompletion, field: FormFieldRef, in session: PDFReaderModel.Session
) async throws -> Data {
  guard completion.signature.field == field, completion.signature.signed
  else { throw SigningProblem.checkSignature }
  let signing = try await session.viewer.signatures(for: session.document)
  guard try await signing.refresh() != nil, try await signing.status() == .ready,
    try await signing.signature(field)?.signed == true else { throw SigningProblem.checkSignature }
  return try await session.viewer.save(session.document)
}
// snippet.end
