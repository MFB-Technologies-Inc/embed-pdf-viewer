// Read sample data and check a batch on a fresh test form.

// snippet.hide
import EmbedPDF

// snippet.show
// snippet.errors
enum ExampleError: Error { case unavailable, reviewAnswers }
// snippet.end
// snippet.hide

func example(_ form: FormCapability) async throws {
  try await form.refresh()
  guard try await form.status() == .ready else { throw ExampleError.unavailable }
  // snippet.show

  // snippet.read
  for field in try await form.fields() {
    switch field.detail {
    case let .text(value, _, _, _, password, _): print(field.name, password ? "hidden" : value)
    case .checkbox:
      // A field can have several boxes, such as "Yes" and "No".
      let chosen = field.widgets.compactMap(\.toggle).filter(\.checked).map(\.exportValue)
      print(field.name, "checked:", chosen)
    case let .radio(value, _, _, _): print(field.name, "chosen:", value)  // "Off" for none
    case let .combobox(value, _, _, options): print(field.name, value, "of", options.map(\.value))
    case let .listbox(selected, _, options): print(field.name, selected, "of", options.map(\.value))
    case let .signature(signed): print(field.name, "signed:", signed)
    case let .pushbutton(hasImage, _): print(field.name, "picture:", hasImage)
    case .unknown: print(field.name, "unsupported")
    }
  }
  // snippet.end

  // snippet.write
  let entries = [
    FormValueEntry(fieldRef: .fqn(name: "subscribe"), value: .checked(checked: false)),
    FormValueEntry(fieldRef: .fqn(name: "country"), value: .value(value: "DE")),
    FormValueEntry(fieldRef: .fqn(name: "languages"), value: .selectedValues(values: ["en", "fr"])),
  ]
  try Task.checkCancellation()
  let batch = try await form.setValues(entries)
  for failure in batch.failed { print(failure.error.code, failure.error.message) }
  guard batch.failed.isEmpty, batch.skipped.isEmpty, batch.applied.count == entries.count
  else { throw ExampleError.reviewAnswers }
  try await form.refresh()
  guard try await form.status() == .ready else { throw ExampleError.unavailable }
  for entry in entries {
    guard try await form.value(of: entry.fieldRef) == entry.value
    else { throw ExampleError.reviewAnswers }
  }
  // snippet.end

  // snippet.validate
  try Task.checkCancellation()
  guard try await form.status() == .ready else { throw ExampleError.unavailable }
  let check = try await form.validate()
  print("\(check.required.count - check.missing.count) of \(check.required.count) filled in")

  let values = try await form.validateValues()
  for field in values.missing { print(field.name, "is missing") }
  for invalid in values.invalid { print(invalid.field.name, invalid.message ?? "isn't valid") }
  guard values.valid else { throw ExampleError.reviewAnswers }
  // snippet.end
}
