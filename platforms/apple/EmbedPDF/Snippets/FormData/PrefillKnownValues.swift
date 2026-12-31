import EmbedPDF
import Foundation

enum PrefillError: Error { case checkFields }

func startForm(_ form: FormCapability, email: String) async throws {
  try await form.refresh()
  guard try await form.status() == .ready else { throw PrefillError.checkFields }
  try Task.checkCancellation()
  let result = try await form.prefill()
  guard result.failed.isEmpty, try await form.status() == .ready else { throw PrefillError.checkFields }
  for ref in result.applied {
    guard let field = try await form.field(ref),
      case let .text(value, _, _, _, _, _) = field.detail, !value.isEmpty
    else { throw PrefillError.checkFields }
  }
  for skip in result.skipped {
    guard skip.reason == .filled || skip.reason == .noValue else { throw PrefillError.checkFields }
  }

  // Only this user's known fields on this template.
  let known = ["email": email, "company-number": "12345678"]
  var entries: [FormValueEntry] = []
  for (purpose, answer) in known {
    guard let field = try await form.field(.fqn(name: "signer.\(purpose)")),
      field.purpose == purpose, field.assignment != .anyone, try await form.canFill(field.fieldRef),
      case let .text(value, _, _, _, false, _) = field.detail
    else { throw PrefillError.checkFields }
    if value.isEmpty {
      entries.append(FormValueEntry(fieldRef: field.fieldRef, value: .value(value: answer)))
    }
  }
  try Task.checkCancellation()
  let batch = try await form.setValues(entries)
  guard batch.failed.isEmpty, batch.skipped.isEmpty, batch.applied.count == entries.count
  else { throw PrefillError.checkFields }
  try await form.refresh()
  guard try await form.status() == .ready else { throw PrefillError.checkFields }
  for entry in entries {
    guard try await form.value(of: entry.fieldRef) == entry.value else { throw PrefillError.checkFields }
  }
}
