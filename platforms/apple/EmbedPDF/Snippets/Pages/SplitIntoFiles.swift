// Write each page of a document to a PDF of its own.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
let folder = URL.temporaryDirectory
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().pageEdit())
try await viewer.start()
let document = try await viewer.open(data)
let pageEdit = try await viewer.pageEdit(for: document)

if try await pageEdit.canExtract() {
  for info in try await viewer.pages(of: document) {
    let bytes = try await pageEdit.extract([info.page])
    let file = folder.appending(path: "Page \(info.index + 1).pdf")
    try bytes.write(to: file)
    print(file.lastPathComponent, bytes.count, "bytes")
  }
}

try await viewer.destroy()
