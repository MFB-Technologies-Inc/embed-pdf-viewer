// List a document's files, attach one, write it to disk and remove it.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
let folder = URL.temporaryDirectory
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().attachment())
try await viewer.start()
let document = try await viewer.open(data)
let attachments = try await viewer.attachments(for: document)
try await attachments.ensureLoaded()

for file in try await attachments.files() {
  print(file.name, file.mimeType ?? "unknown type", file.sizeBytes.map(String.init) ?? "unknown size")
}

if try await attachments.canAdd() {
  let added = try await attachments.add([
    AttachmentFileSource(
      data: Data("region,total\nnorth,42\n".utf8), name: "figures.csv", mimeType: "text/csv",
      description: "Numbers behind the report")
  ])

  for file in added where try await attachments.canDownload() {
    let content = try await attachments.download(file)
    // The PDF wrote the name, so keep only its last component and pick the folder yourself.
    let name = (content.name as NSString).lastPathComponent
    try content.data.write(to: folder.appending(path: "Attachment - \(name)"))
    print("Wrote", content.data.count, "bytes")
  }

  for file in added where try await attachments.canRemove(file) {
    try await attachments.remove(file)
  }
}

try await viewer.destroy()
