import EmbedPDF
import Foundation

// snippet.values
enum TransferError: Error { case unavailable, partial, mismatch }

func copyName(from source: FormCapability, to target: FormCapability) async throws {
  let name = "billing.name"
  let ref = FormFieldRef.fqn(name: name)
  try await source.refresh()
  try await target.refresh()
  guard try await source.status() == .ready, try await target.status() == .ready,
    let customer = try await source.field(ref), !customer.noExport,
    case let .text(answer, _, _, _, false, _) = customer.detail, !answer.isEmpty,
    let destination = try await target.field(ref),
    case .text("", _, _, _, false, _) = destination.detail, !destination.readOnly
  else { throw TransferError.unavailable }

  let json = try await source.exportValues()
  let values = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any]
  guard values?[name] as? String == answer else { throw TransferError.mismatch }
  let payload = try JSONEncoder().encode([name: answer])
  try Task.checkCancellation()
  let result = try await target.importValues(String(decoding: payload, as: UTF8.self))
  guard result.failed.isEmpty, result.skipped.isEmpty, result.applied == [destination.fieldRef]
  else { throw TransferError.partial }
  try await target.refresh()
  guard try await target.status() == .ready, let updated = try await target.field(ref),
    case let .text(actual, _, _, _, _, _) = updated.detail, actual == answer,
    try await target.validateValues().valid else { throw TransferError.mismatch }
}
// snippet.end

// snippet.boxes
enum CheckboxError: Error { case unavailable, mismatch }

func values(of form: FormCapability) async throws -> String {
  try await form.refresh()
  guard try await form.status() == .ready else { throw CheckboxError.unavailable }
  let json = try await form.exportValues()
  guard var values = try JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any]
  else { throw CheckboxError.unavailable }
  for field in try await form.fields() where field.family == .checkbox && field.widgets.count > 1 {
    let boxes = field.widgets.compactMap(\.toggle)
    let checked = boxes.filter(\.checked)
    guard boxes.count == field.widgets.count, case let .checkbox(on, _, _) = field.detail,
      checked.count == (on ? 1 : 0) else { throw CheckboxError.mismatch }
    if let box = checked.first { values[field.name] = box.exportValue }
  }
  return String(decoding: try JSONSerialization.data(withJSONObject: values), as: UTF8.self)
}
// snippet.end

// snippet.reset
enum ResetError: Error { case unavailable, mismatch }

func resetName(in form: FormCapability, confirmed: FormField) async throws -> [FormField] {
  try await form.refresh()
  guard try await form.status() == .ready, confirmed.name == "billing.name",
    try await form.field(confirmed.fieldRef) == confirmed,
    case let .text(_, fallback, _, _, _, _) = confirmed.detail
  else { throw ResetError.unavailable }
  try Task.checkCancellation()
  let changed = try await form.reset([confirmed.fieldRef])
  try await form.refresh()
  guard try await form.status() == .ready, let field = try await form.field(confirmed.fieldRef),
    case let .text(value, _, _, _, _, _) = field.detail, value == fallback
  else { throw ResetError.mismatch }
  return changed
}
// snippet.end

// snippet.design
enum DesignError: Error { case unavailable, partial }

func copyDesign(from source: FormCapability, to target: FormCapability) async throws -> FormField {
  let ref = FormFieldRef.fqn(name: "billing.name")
  try await source.refresh()
  try await target.refresh()
  guard try await source.status() == .ready, try await target.status() == .ready,
    let customer = try await source.field(ref), try await target.field(ref) == nil
  else { throw DesignError.unavailable }
  let bundle = try await source.export([customer.fieldRef])
  try Task.checkCancellation()
  let imported = try await target.import(
    bundle, optionsJSON: #"{"pages":"by-position","attribution":"stamp","values":false}"#)
  guard imported.droppedJson == "[]", imported.fields.count == 1,
    let copy = imported.fields.first, copy.name == customer.name, copy.family == customer.family,
    copy.widgets.count == customer.widgets.count else { throw DesignError.partial }
  return copy
}
// snippet.end
