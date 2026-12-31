// Apply a change as the person who sent it, and see what their scope left out.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
struct Sender {
  var userID: String
  var name: String
  var scope: [String]
}

/// `sender` comes from your authenticated session, never from the change.
func apply(_ text: String, from sender: Sender, to sync: ClientDocumentSync) async throws -> [SyncDrop] {
  let author = SyncAuthor(
    identity: SyncIdentity(userId: sender.userID, displayName: sender.name),
    scope: sender.scope,
    // The annotationNamePrefix this person opened the document with.
    namePrefix: "\(sender.userID):")
  let result = try await sync.apply(DocumentSync.parseChange(text), author: author)
  return result.dropped
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().identity(SyncIdentity(userId: "alex")))
try await viewer.start()
let mine = try await viewer.open(data, sync: .client, annotationNamePrefix: "alex:")
let theirs = try await viewer.open(data, sync: .client)
let changes = try await viewer.clientSync(for: mine).observeChanges()
let page = try await viewer.pages(of: mine)[0].page
let square = #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#
_ = try await viewer.annotations(for: mine).create(square, on: page)
try await viewer.close(mine)
for await change in changes {
  let text = try DocumentSync.stringifyChange(change)
  let target = viewer.clientSync(for: theirs)
  let refused = try await apply(text, from: Sender(userID: "alex", name: "Alex", scope: ["doc.annotate.read"]), to: target)
  let annotations = try await viewer.annotations(for: theirs)
  func count() async throws -> Int {
    try await annotations.whenSynced()
    guard try await annotations.status() == .ready else {
      throw PDFError(.notReady, detail: "Annotations didn't load.")
    }
    return try await annotations.list().count
  }
  print("refusals:", refused.count, try await count())
  let drops = try await apply(
    text, from: Sender(userID: "alex", name: "Alex", scope: ["annotations:create:self"]), to: target)
  print("remaining drops:", drops.count, try await count())
  break
}
try await viewer.destroy()
