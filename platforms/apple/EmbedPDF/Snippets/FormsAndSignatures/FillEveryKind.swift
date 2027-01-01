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
  let answers = try await form.fields().map { field -> (name: String, values: [String]) in
    let values: [String]
    switch field.detail {
    case let .text(value, _, _, _, password, _):
      values = password ? [] : [value]
    case .checkbox:
      values = field.widgets.compactMap(\.toggle)
        .filter(\.checked).map(\.exportValue)
    case let .radio(value, _, _, _):
      values = value == "Off" ? [] : [value]
    case let .combobox(value, _, _, _):
      values = [value]
    case let .listbox(selected, _, _):
      values = selected
    case let .signature(signed):
      values = [signed ? "Signed" : "Unsigned"]
    case let .pushbutton(hasImage, _):
      values = [hasImage ? "Has picture" : "No picture"]
    case .unknown:
      values = []
    }
    return (field.name, values)
  }
  print("Fields read:", answers.count)
  // snippet.end

  // snippet.write
  let entries = [
    FormValueEntry(fieldRef: .fqn(name: "subscribe"), value: .checked(checked: false)),
    FormValueEntry(fieldRef: .fqn(name: "country"), value: .value(value: "DE")),
    FormValueEntry(fieldRef: .fqn(name: "languages"), value: .selectedValues(values: ["en", "fr"])),
  ]
  try Task.checkCancellation()
  let batch = try await form.setValues(entries)
  for failure in batch.failed { print(failure.error.code) }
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
  print("Missing:", values.missing.count, "invalid:", values.invalid.count)
  guard values.valid else { throw ExampleError.reviewAnswers }
  // snippet.end
}
