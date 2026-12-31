import EmbedPDF
import EmbedPDFModels
import Foundation

enum ContractError: Error { case checkContract, checkAnswers }

@MainActor
func openForBuyer(_ contract: Data, groups: [FormGroupInput]) async throws -> PDFReaderModel {
  let model = PDFReaderModel(features: [.forms]) {
    $0.scope([
      "doc.open", "doc.render", "doc.annotate.read", "doc.forms.read", "doc.download",
      "fields:fill:group=buyer", "fields:sign:group=buyer",
    ])
    .identity(SyncIdentity(userId: "u_381", displayName: "Dana Smith"))
    .signature(SignatureConfig(mode: .finish))
  }
  await model.open(contract)
  do {
    try Task.checkCancellation()
    guard case let .ready(session) = model.phase, session.form != nil,
      try await session.viewer.allows(.annotateRead, in: session.document)
    else { throw ContractError.checkContract }
    let form = try await session.viewer.form(for: session.document)
    let signing = try await session.viewer.signatures(for: session.document)
    try await form.refresh()
    guard try await form.status() == .ready, try await signing.refresh() != nil,
      try await signing.status() == .ready, try await signing.mode() == .finish,
      try await signing.signatures().isEmpty else { throw ContractError.checkContract }
    try await form.setGroups(groups)
    let fields = try await form.fields()
    guard fields.count == 8, groups.count == 2, Set(groups.map(\.id)) == ["buyer", "seller"]
    else { throw ContractError.checkContract }
    for group in ["buyer", "seller"] {
      for key in ["name", "city", "date", "signature"] {
        guard let field = fields.first(where: { $0.name == "\(group).\(key)" }),
          field.groupId == group, field.family == (key == "signature" ? .signature : .text),
          field.required == (key != "date"), field.readOnly == (key == "date"),
          field.purpose == (key == "city" ? nil : key == "date" ? "date-signed" : key),
          field.widgets.count == 1, field.widgets.first?.annotationRef != nil else { throw ContractError.checkContract }
      }
    }
    let ref = FormFieldRef.fqn(name: "buyer.signature")
    guard let info = try await signing.signature(ref), !info.signed,
      try await signing.canSign(info.field) else { throw ContractError.checkContract }

    try Task.checkCancellation()
    let result = try await form.prefill()
    try await form.refresh()
    guard try await form.status() == .ready, result.failed.isEmpty, result.skipped.isEmpty, result.applied.count == 2,
      let day = try await form.field(.fqn(name: "buyer.date")),
      day.format == .date(pattern: "yyyy-mm-dd"),
      case let .text(date, _, _, _, _, _) = day.detail, !date.isEmpty,
      try await form.value(of: .fqn(name: "buyer.name")) == .value(value: "Dana Smith")
    else { throw ContractError.checkAnswers }
    try Task.checkCancellation()
    return model
  } catch {
    // This fresh copy hasn't been shown or edited by the buyer yet.
    await model.close()
    throw error
  }
}
