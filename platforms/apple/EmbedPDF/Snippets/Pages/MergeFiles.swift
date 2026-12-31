// Append other PDFs to a document, and say which ones couldn't be added.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
let others = try CommandLine.arguments.dropFirst(2).map {
  try Data(contentsOf: URL(fileURLWithPath: $0))
}
let output = URL.temporaryDirectory.appending(path: "Merged.pdf")
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().pageEdit())
try await viewer.start()
let document = try await viewer.open(data)
guard document.status == .ready else { throw PDFError(.notReady, detail: "PDF isn't ready") }
let pageEdit = try await viewer.pageEdit(for: document)

for (number, other) in others.enumerated() {
  do {
    // Every page, at the end. `pageIndexes: [0]` would take only the first.
    let insertion = try await pageEdit.insert(contentsOf: other)
    print("Added \(insertion.inserted.count) pages")
  } catch PDFError.Code.permissionDenied {
    print("File \(number + 1) has a password, or this document can't be edited")
  } catch where [.invalidInput, .operationFailed].contains(error.code) {
    // With `pageIndexes`, a file that isn't a PDF is `operationFailed`.
    print("File \(number + 1) isn't a readable PDF")
  }
}

try Task.checkCancellation()
let merged = try await viewer.save(document)
try Task.checkCancellation()
try merged.write(to: output, options: .withoutOverwriting)
try await viewer.destroy()
