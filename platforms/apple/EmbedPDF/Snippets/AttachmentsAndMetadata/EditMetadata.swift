// Read the metadata, set and remove fields, and keep a key of your own.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().metadata())
try await viewer.start()
let document = try await viewer.open(data)
let metadata = try await viewer.metadata(for: document)
try await metadata.ensureLoaded()

if let current = try await metadata.snapshot() {
  print(current.title ?? "no title", current.author ?? "no author")
}

if try await metadata.canUpdate() {
  let updated = try await metadata.update(
    MetadataPatch(
      title: "Q2 proposal",
      // Nothing sets the modified date for you.
      modifiedAt: Date.now.formatted(.iso8601),
      clear: [.subject]))
  print(updated.title ?? "no title", updated.modifiedAt ?? "no date")

  // A value sets a key, `nil` removes it, and the others stay.
  let custom = try await metadata.updateCustom(["reviewedBy": "Lee", "draftOwner": nil])
  print(custom["reviewedBy"] ?? "not reviewed")
}

try await viewer.destroy()
