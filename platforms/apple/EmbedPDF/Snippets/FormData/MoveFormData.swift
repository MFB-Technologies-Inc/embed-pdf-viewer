import EmbedPDF
import EmbedPDFModels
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

@MainActor
func resetName(in model: PDFReaderModel, confirm: (FormField) async -> Bool) async throws -> [FormField] {
  guard case let .ready(original) = model.phase else { throw ResetError.unavailable }
  let form = try await original.viewer.form(for: original.document)
  try await form.refresh()
  guard try await form.status() == .ready,
    let confirmed = try await form.field(.fqn(name: "billing.name")),
    case let .text(_, fallback, _, _, false, _) = confirmed.detail,
    await confirm(confirmed) else { throw ResetError.unavailable }
  try await form.refresh()
  guard try await form.status() == .ready, try await form.field(confirmed.fieldRef) == confirmed,
    case let .ready(current) = model.phase, current.viewer === original.viewer,
    current.document.id == original.document.id else { throw ResetError.unavailable }
  try Task.checkCancellation()
  let changed = try await form.reset([confirmed.fieldRef])
  try await form.refresh()
  guard try await form.status() == .ready, let field = try await form.field(confirmed.fieldRef),
    case let .text(value, _, _, _, _, _) = field.detail, value == fallback
  else { throw ResetError.mismatch }
  return changed
}
// snippet.end

// snippet.documents
@MainActor
func transferDesign(from old: PDFReaderModel.Session, to new: PDFReaderModel.Session) async throws -> FormField {
  let source = try await old.viewer.form(for: old.document)
  let target = try await new.viewer.form(for: new.document)
  return try await copyDesign(from: source, to: target)
}
// snippet.end

// snippet.design
enum DesignError: Error { case unavailable, partial }

func copyDesign(from source: FormCapability, to target: FormCapability) async throws -> FormField {
  let ref = FormFieldRef.fqn(name: "billing.name")
  try await source.refresh()
  try await target.refresh()
  guard try await source.status() == .ready, try await target.status() == .ready,
    let customer = try await source.field(ref), try await target.field(ref) == nil,
    case .text("", _, _, _, false, _) = customer.detail, !customer.widgets.isEmpty
  else { throw DesignError.unavailable }
  let bundle = try await source.export([customer.fieldRef])
  try Task.checkCancellation()
  let imported = try await target.import(
    bundle, optionsJSON: #"{"pages":"same","attribution":"stamp","values":false}"#)
  guard imported.droppedJson == "[]", imported.fields.count == 1,
    let copy = imported.fields.first, copy.name == customer.name, copy.family == customer.family,
    copy.widgets.count == customer.widgets.count else { throw DesignError.partial }
  try await target.refresh()
  guard try await target.status() == .ready, let actual = try await target.field(ref),
    actual == copy, actual.detail == customer.detail, actual.format == customer.format,
    actual.assignment == customer.assignment, actual.purpose == customer.purpose,
    actual.required == customer.required, actual.readOnly == customer.readOnly,
    actual.noExport == customer.noExport, actual.placeholder == customer.placeholder,
    actual.alternateName == customer.alternateName, actual.mappingName == customer.mappingName
  else { throw DesignError.partial }
  let before = try await source.widgets(of: customer.fieldRef)
  let after = try await target.widgets(of: actual.fieldRef)
  guard before.count == customer.widgets.count, after.count == before.count else { throw DesignError.partial }
  for (a, b) in zip(before, after) {
    guard a.page == b.page, a.bounds == b.bounds, a.layout == b.layout else { throw DesignError.partial }
  }
  return actual
}
// snippet.end
