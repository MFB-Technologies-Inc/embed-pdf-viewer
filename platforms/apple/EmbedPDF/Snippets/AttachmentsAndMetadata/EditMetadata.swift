// Read the metadata, set and remove fields, and keep a key of your own.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().metadata())
try await viewer.start()
let document = try await viewer.open(data)
guard document.status == .ready else { throw PDFError(.notReady, detail: "PDF isn't ready") }
let metadata = try await viewer.metadata(for: document)
try await metadata.ensureLoaded()

guard try await metadata.status() == .ready, try await metadata.customStatus() == .ready,
  let current = try await metadata.snapshot()
else { throw MetadataError.unavailable }
print("Has title:", current.title != nil, "has author:", current.author != nil)

if try await metadata.canUpdate() {
  let old = current.keywords ?? ""
  let keywords = old.isEmpty ? "proposal" : old + ", proposal"
  let updated = try await metadata.update(
    MetadataPatch(
      title: "Q2 proposal", keywords: keywords,
      // Nothing sets the modified date for you.
      modifiedAt: Date.now.formatted(.iso8601),
      clear: [.subject]))
  print("Title updated:", updated.title == "Q2 proposal")

  // A value sets a key, `nil` removes it, and the others stay.
  let custom = try await metadata.updateCustom(["reviewedBy": "Lee", "draftOwner": nil])
  print("Has reviewer:", custom["reviewedBy"] != nil)
}

try await viewer.destroy()

enum MetadataError: Error { case unavailable }
