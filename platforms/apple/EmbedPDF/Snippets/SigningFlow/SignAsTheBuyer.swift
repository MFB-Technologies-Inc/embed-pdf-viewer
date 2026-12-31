import EmbedPDF
import EmbedPDFModels
import Foundation

enum ContractError: Error { case checkContract, checkAnswers }

enum Party: String {
  case buyer, seller
  var name: String { self == .buyer ? "Dana Smith" : "Ada Lovelace" }
  var signature: String { "\(rawValue).signature" }
  var fields: Set<String> { Set(["name", "city", "date"].map { "\(rawValue).\($0)" }) }
}

// snippet.open
@MainActor
func openContract(_ data: Data, for party: Party, buyerAnswers: [String: String] = [:])
  async throws -> PDFReaderModel
{
  let model = PDFReaderModel(features: [.forms]) {
    $0.scope([
      "doc.open", "doc.render", "doc.annotate.read", "doc.forms.read", "doc.download",
      "fields:fill:group=\(party.rawValue)", "fields:sign:group=\(party.rawValue)",
    ])
    .identity(SyncIdentity(userId: party == .buyer ? "u_381" : "u_412", displayName: party.name))
    .signature(SignatureConfig(mode: .finish))
  }
  await model.open(data)
  do {
    try Task.checkCancellation()
    guard case let .ready(session) = model.phase, session.form != nil,
      try await session.viewer.allows(.annotateRead, in: session.document)
    else { throw ContractError.checkContract }
    try await checkAndPrefill(session, party, buyerAnswers)
    return model
  } catch {
    await model.close()
    throw error
  }
}
// snippet.end

@MainActor
private func checkAndPrefill(
  _ session: PDFReaderModel.Session, _ party: Party, _ accepted: [String: String]
) async throws {
  let form = try await session.viewer.form(for: session.document)
  let signing = try await session.viewer.signatures(for: session.document)
  try await form.refresh()
  guard try await form.status() == .ready, let page = session.pages.first?.page,
    let snapshot = try await signing.refresh(), snapshot.chainValid, snapshot.signatures.count == 2,
    try await signing.status() == .ready, try await signing.mode() == .finish,
    Set(accepted.keys) == (party == .seller ? Party.buyer.fields : [])
  else { throw ContractError.checkContract }

  // snippet.roles
  guard let buyer = try await signing.signature(.fqn(name: "buyer.signature")),
    buyer.signed == (party == .seller),
    let seller = try await signing.signature(.fqn(name: "seller.signature")), !seller.signed,
    try await signing.canSign(party == .buyer ? buyer.field : seller.field)
  else { throw ContractError.checkContract }
  if party == .seller {
    guard let lock = buyer.fieldMdp, lock.action == .include, Set(lock.fields) == Party.buyer.fields
    else { throw ContractError.checkContract }
    if let own = buyer.lock {
      guard own.action == .include, Set(own.fields) == Party.buyer.fields, own.permission == nil
      else { throw ContractError.checkContract }
    }
  }
  // snippet.end

  try await form.setGroups([
    FormGroupInput(id: "buyer", label: Party.buyer.name, color: "#1f6feb"),
    FormGroupInput(id: "seller", label: Party.seller.name, color: "#16a34a"),
  ])
  let fields = try await form.fields()
  guard fields.count == 8 else { throw ContractError.checkContract }
  var expected = Set<FormFieldRef>()
  for group in [Party.buyer, .seller] {
    let info = group == .buyer ? buyer : seller
    let x = group == .buyer ? 40.0 : 300.0
    for (key, y) in [("name", 560.0), ("city", 528), ("date", 592), ("signature", 624)] {
      let name = "\(group.rawValue).\(key)"
      let date = key == "date"
      let signature = key == "signature"
      guard let field = fields.first(where: { $0.name == name }),
        field.groupId == group.rawValue, field.family == (signature ? .signature : .text),
        field.required == !date, !field.noExport,
        field.format == (date ? .date(pattern: "yyyy-mm-dd") : nil),
        field.purpose == (key == "city" ? nil : date ? "date-signed" : key),
        field.widgets.count == 1, let box = try await form.widgets(of: field.fieldRef).first,
        box.page == page, box.bounds == Rect(x: x, y: y, width: 200, height: signature ? 60 : 24)
      else { throw ContractError.checkContract }
      if signature {
        guard info.field == field.fieldRef, field.lockedBy == nil,
          info.widget?.annotation == box.annotationRef else { throw ContractError.checkContract }
        if !info.signed {
          guard !field.readOnly, info.lock == nil else { throw ContractError.checkContract }
        }
      } else {
        guard field.readOnly == (date || info.signed),
          case let .text(answer, _, _, _, false, _) = field.detail,
          answer == (accepted[name] ?? ""),
          field.lockedBy?.signatureIndex == (info.signed ? info.index : nil),
          !info.signed || !answer.isEmpty else { throw ContractError.checkAnswers }
        if group == party {
          guard try await form.canFill(field.fieldRef) else { throw ContractError.checkContract }
          if key != "city" { expected.insert(field.fieldRef) }
        }
      }
    }
  }
  let date = DateFormatter()
  date.locale = Locale(identifier: "en_US_POSIX")
  date.dateFormat = "yyyy-MM-dd"
  try Task.checkCancellation()
  let result = try await form.prefill()
  try await form.refresh()
  guard try await form.status() == .ready, result.failed.isEmpty, result.skipped.isEmpty,
    expected.count == 2, result.applied.count == 2, Set(result.applied) == expected,
    try await form.value(of: .fqn(name: "\(party.rawValue).date")) == .value(value: date.string(from: Date())),
    try await form.value(of: .fqn(name: "\(party.rawValue).name")) == .value(value: party.name),
    try await form.validate().missing.contains(where: { $0.name == party.signature })
  else { throw ContractError.checkAnswers }
  try Task.checkCancellation()
}
