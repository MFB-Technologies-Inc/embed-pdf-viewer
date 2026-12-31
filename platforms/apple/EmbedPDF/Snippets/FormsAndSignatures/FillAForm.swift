// Fill a known text field in a fresh copy of a form.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
// snippet.fill
enum FillError: Error { case unavailable, reviewAnswer }

func fill(_ data: Data, using viewer: PDFViewer) async throws -> Data {
  let document = try await viewer.open(data)
  guard document.status == .ready else { throw FillError.unavailable }
  let form = try await viewer.form(for: document)
  try await form.refresh()
  guard try await form.status() == .ready,
    let name = try await form.field(.fqn(name: "billing.name")),
    case let .text(value, _, _, _, password, _) = name.detail, value.isEmpty,
    !password, !name.readOnly, name.purpose != "date-signed", try await form.canFill(name.fieldRef)
  else { throw FillError.unavailable }

  try Task.checkCancellation()
  let answer = "Jane Appleseed"
  let result = try await form.setValue(.value(value: answer), for: name.fieldRef)
  guard result.status != .rejected, try await form.status() == .ready,
    try await form.value(of: name.fieldRef) == .value(value: answer)
  else { throw FillError.reviewAnswer }

  try Task.checkCancellation()
  return try await viewer.save(document)
}
// snippet.end

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().form(FormConfig()))
do {
  try await viewer.start()
  let bytes = try await fill(data, using: viewer)
  print("\(bytes.count) bytes to review")
} catch {
  try await viewer.destroy()
  throw error
}
try await viewer.destroy()
