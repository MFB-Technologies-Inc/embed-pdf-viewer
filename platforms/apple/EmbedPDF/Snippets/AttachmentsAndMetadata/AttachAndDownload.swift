// Count document attachments, add a CSV and export it without overwriting a file.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
let folder = URL.temporaryDirectory
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().attachment())
try await viewer.start()
let document = try await viewer.open(data)
guard document.status == .ready else { throw PDFError(.notReady, detail: "PDF isn't ready") }
let attachments = try await viewer.attachments(for: document)
try await attachments.ensureLoaded()

guard try await attachments.status() == .ready else { throw FileError.unavailable }
print(try await attachments.files().count, "document attachments listed")

if try await attachments.canAdd() {
  let added = try await attachments.add([
    AttachmentFileSource(
      data: Data("region,total\nnorth,42\n".utf8), name: "figures.csv", mimeType: "text/csv",
      description: "Numbers behind the report")
  ])

  for file in added where try await attachments.canDownload() {
    let content = try await attachments.download(file)
    var number = 1
    while true {
      try Task.checkCancellation()
      let name = number == 1 ? "figures.csv" : "figures (\(number)).csv"
      do {
        try content.data.write(to: folder.appending(path: name), options: .withoutOverwriting)
        break
      } catch CocoaError.fileWriteFileExists {
        number += 1
      }
    }
    print("Wrote", content.data.count, "bytes")
  }
}

try await viewer.destroy()

enum FileError: Error { case unavailable }
