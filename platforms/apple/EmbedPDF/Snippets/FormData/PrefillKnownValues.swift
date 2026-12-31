import EmbedPDF
import Foundation

enum PrefillError: Error { case checkFields }

func startForm(_ form: FormCapability, expectedName: String, expectedDate: String, email: String) async throws {
  let supplied = ["signer.email": email, "signer.company-number": "12345678"]
  var expected = ["signer.name": expectedName, "signer.date": expectedDate]
  expected.merge(supplied) { first, _ in first }
  var apply = Set<FormFieldRef>()
  var skips: [FormFieldRef: FormPrefillSkipReason] = [:]
  var entries: [FormValueEntry] = []

  try await form.refresh()
  guard try await form.status() == .ready, try await form.fields().count == expected.count else { throw PrefillError.checkFields }
  for (name, answer) in expected {
    let purpose = name == "signer.date" ? "date-signed" : String(name.dropFirst("signer.".count))
    guard let field = try await form.field(.fqn(name: name)), field.purpose == purpose,
      field.assignment != .anyone, try await form.canFill(field.fieldRef),
      case let .text(old, _, _, _, false, _) = field.detail
    else { throw PrefillError.checkFields }
    if old.isEmpty && answer.isEmpty { throw PrefillError.checkFields }
    expected[name] = old.isEmpty ? answer : old
    if !old.isEmpty {
      if name != "signer.company-number" { skips[field.fieldRef] = .filled }
    } else if supplied[name] != nil {
      if name == "signer.email" { skips[field.fieldRef] = .noValue }
      entries.append(FormValueEntry(fieldRef: field.fieldRef, value: .value(value: answer)))
    } else {
      apply.insert(field.fieldRef)
    }
  }

  // snippet.prefill
  try Task.checkCancellation()
  let result = try await form.prefill()
  guard result.failed.isEmpty, Set(result.applied) == apply, result.applied.count == apply.count,
    result.skipped.count == skips.count, Set(result.skipped.map(\.fieldRef)) == Set(skips.keys),
    result.skipped.allSatisfy({ skips[$0.fieldRef] == $0.reason })
  else { throw PrefillError.checkFields }
  try await check(["signer.name", "signer.date"])

  if !entries.isEmpty {
    try Task.checkCancellation()
    let batch = try await form.setValues(entries)
    guard batch.failed.isEmpty, batch.skipped.isEmpty,
      Set(batch.applied) == Set(entries.map(\.fieldRef)) else { throw PrefillError.checkFields }
  }
  try await check(Array(expected.keys))

  // snippet.end

  // snippet.verify
  func check(_ names: [String]) async throws {
    try await form.refresh()
    guard try await form.status() == .ready else { throw PrefillError.checkFields }
    for name in names {
      guard let wanted = expected[name], !wanted.isEmpty,
        let field = try await form.field(.fqn(name: name)),
        case let .text(actual, _, _, _, _, _) = field.detail, actual == wanted
      else { throw PrefillError.checkFields }
    }
  }
  // snippet.end
}
